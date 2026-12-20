//! Real-file camera data reads through ExifTool (ADR 0023 A1, T369).
#![cfg(windows)]

use std::collections::HashSet;
use std::path::PathBuf;

use rawstride_metadata::{CameraValue, ExifTool};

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
