//! Real-file camera data reads through ExifTool (ADR 0023 A1, T369).
#![cfg(windows)]

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use rawstride_metadata::{CameraValue, ExifTool};
use serde_json::Value as Json;

fn exiftool() -> ExifTool {
    let (started, source) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => (
            ExifTool::start_with("perl", &[&pl]),
            format!("perl {pl} (PW_EXIFTOOL_PL)"),
        ),
        Err(_) => (ExifTool::start(), "exiftool on PATH".to_string()),
    };
    let mut tool = started.unwrap_or_else(|error| {
        panic!(
            "ExifTool is required for this test but could not be started from {source}: {error}. \
             Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
        )
    });
    if let Err(error) = tool.execute(&["-ver".to_string()]) {
        panic!("ExifTool from {source} does not answer: {error} (docs/TESTING.md §4.5)");
    }
    tool
}

/// One box of an ISO base media file, with its size as stated.
fn media_box(size: u32, kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
    [&size.to_be_bytes(), kind.as_slice(), content].concat()
}

/// With `-fast`, ExifTool 13.64 gives no `MediaDataSize` for image data of size 0 (to the end of
/// the file), so such a CR3 is read without it. The stated size gives it in both ways.
#[test]
fn a_cr3_gives_the_size_of_its_image_data_also_when_none_is_stated() {
    let folder = std::env::temp_dir().join(format!(
        "rawstride-metadata-camera-data-cr3-size-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let mut tool = exiftool();
    for (name, size) in [("size0.cr3", 0), ("stated.cr3", 5008)] {
        let image = folder.join(name);
        let content = [
            media_box(24, b"ftyp", b"crx \0\0\0\x01crx isom"),
            media_box(size, b"mdat", &[7; 5000]),
        ];
        std::fs::write(&image, content.concat()).unwrap();
        let data = tool.read_camera_data(&image).unwrap();
        let sizes: Vec<_> = data
            .groups
            .iter()
            .flat_map(|group| &group.tags)
            .filter(|tag| tag.name == "MediaDataSize")
            .map(|tag| &tag.value)
            .collect();
        assert_eq!(sizes, [&CameraValue::Text("5000".into())], "{name}");
    }
    std::fs::remove_dir_all(folder).unwrap();
}

/// Every tag of `image` but the time it was last opened, in ExifTool's order.
fn all_tags(tool: &mut ExifTool, image: &Path, options: &[&str]) -> Vec<(String, Json)> {
    let name = image.display();
    let args: Vec<String> = options
        .iter()
        .map(|option| option.to_string())
        .chain([image.to_string_lossy().into_owned()])
        .collect();
    let answer = tool.execute(&args).unwrap();
    // The warnings are tags of their own; a line on standard error would be another failure.
    assert!(!answer.contains("--- stderr ---"), "{name}: {answer}");
    let json: Json =
        serde_json::from_str(&answer).unwrap_or_else(|error| panic!("{name}: {error}"));
    let object = json[0].as_object().expect("one object for the file");
    object
        .iter()
        .filter(|(tag, _)| !tag.ends_with(":FileAccessDate"))
        .map(|(tag, value)| (tag.clone(), value.clone()))
        .collect()
}

/// The values of a CR3 are the same with and without `-fast`, on the camera files themselves.
#[test]
#[ignore = "needs real CR3 files: set PW_TESTDATA and run with --ignored"]
fn real_cr3_files_give_the_same_tags_without_their_image_data() {
    let folder = PathBuf::from(std::env::var_os("PW_TESTDATA").expect("set PW_TESTDATA"));
    let mut images: Vec<_> = std::fs::read_dir(&folder)
        .expect("read PW_TESTDATA")
        .map(|entry| entry.expect("read an entry in PW_TESTDATA").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension.eq_ignore_ascii_case("cr3"))
                && path.is_file()
        })
        .collect();
    assert!(!images.is_empty(), "no CR3 files in {}", folder.display());
    images.sort();

    let mut tool = exiftool();
    // As the camera data is read, and as the metadata is.
    let forms: [&[&str]; 2] = [
        &["-j", "-a", "-G0:1:4"],
        &["-j", "-a", "-G0:1:4", "-n", "-struct"],
    ];
    let mut different = Vec::new();
    for image in &images {
        let name = image.file_name().expect("file name").to_string_lossy();
        for form in forms {
            let whole = all_tags(&mut tool, image, form);
            let fast = all_tags(&mut tool, image, &[&["-fast"], form].concat());
            println!("{name}: {} tags", whole.len());
            if whole != fast {
                let lost: Vec<_> = whole.iter().filter(|tag| !fast.contains(tag)).collect();
                let other: Vec<_> = fast.iter().filter(|tag| !whole.contains(tag)).collect();
                different.push(format!("{name}: without -fast {lost:?}, with it {other:?}"));
            }
        }
    }
    assert!(different.is_empty(), "{}", different.join("\n"));
}

#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn reads_camera_data_from_real_files() {
    let folder = PathBuf::from(std::env::var_os("PW_TESTDATA").expect("set PW_TESTDATA"));
    let mut images = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("read PW_TESTDATA") {
        let path = entry.expect("read an entry in PW_TESTDATA").path();
        let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
            continue;
        };
        let extension = extension.to_ascii_lowercase();
        if matches!(
            extension.as_str(),
            "arw" | "rw2" | "raf" | "cr3" | "dng" | "jpg" | "jpeg" | "tif" | "tiff"
        ) && path.is_file()
        {
            images.push((path, extension));
        }
    }
    assert!(
        !images.is_empty(),
        "no camera files in {}",
        folder.display()
    );
    images.sort();

    let mut tool = exiftool();
    for (image, extension) in images {
        let name = image.file_name().expect("file name").to_string_lossy();
        let data = tool
            .read_camera_data(&image)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let groups: Vec<_> = data
            .groups
            .iter()
            .map(|group| group.name.as_str())
            .collect();
        let tags: usize = data.groups.iter().map(|group| group.tags.len()).sum();
        println!(
            "{name}: {} groups, {tags} tags, {}",
            groups.len(),
            groups.join(", ")
        );

        assert!(
            matches!(
                groups.as_slice(),
                ["System", ..] | ["ExifTool", "System", ..]
            ),
            "{name}: expected System at the beginning, after any ExifTool group"
        );
        assert!(groups.contains(&"File"), "{name}: no File group");
        if let Some(group) = data.groups.iter().find(|group| group.name == "ExifTool") {
            assert!(
                group
                    .tags
                    .iter()
                    .all(|tag| matches!(tag.name.as_str(), "Error" | "Warning")),
                "{name}: unexpected tag in ExifTool group"
            );
        }

        if matches!(extension.as_str(), "arw" | "rw2" | "raf" | "cr3") {
            assert!(groups.contains(&"IFD0"), "{name}: no IFD0 group");
            let exif = groups
                .iter()
                .position(|group| *group == "ExifIFD")
                .expect("ExifIFD group");
            let composite = groups
                .iter()
                .position(|group| *group == "Composite")
                .expect("Composite group");
            assert!(
                exif + 1 < composite,
                "{name}: no maker note group before Composite"
            );
            assert!(
                data.groups
                    .iter()
                    .flat_map(|group| &group.tags)
                    .any(|tag| matches!(tag.value, CameraValue::Binary(_))),
                "{name}: no binary data tag"
            );
        }
        if extension == "arw" {
            assert!(tags > 300, "{name}: expected more than 300 tags");
            assert!(
                data.groups.iter().any(|group| {
                    let mut names = HashSet::new();
                    group
                        .tags
                        .iter()
                        .any(|tag| !names.insert(tag.name.as_str()))
                }),
                "{name}: expected a repeated tag within a group"
            );
        }
    }
}
