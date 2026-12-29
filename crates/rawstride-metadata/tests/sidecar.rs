//! Tests of which file holds an image's metadata (`supports_sidecar`, `sidecar_path`,
//! `rating_file`), and, on Windows, integration tests of the safe write keeping a sidecar's name
//! and of the folder's batch read of ratings, XMP orientation and XMP capture time, against a real
//! ExifTool: `exiftool` on PATH, or `PW_EXIFTOOL_PL=/path/to/exiftool` (run through
//! `perl`).
//!
//! The ExifTool tests fail with an explanation when ExifTool is missing, instead of returning early
//! and being counted as passed (docs/TESTING.md §4.5). To leave them out deliberately, run e.g.
//! `cargo test --workspace --exclude rawstride-metadata`, so the omission is visible.

#[cfg(windows)]
use std::collections::HashMap;
#[cfg(windows)]
use std::path::{Path, PathBuf};

#[cfg(windows)]
use rawstride_metadata::{ExifTool, Rating, RatingChange};
use rawstride_metadata::{sidecar_path, supports_sidecar};

/// Starts ExifTool and checks that it answers. Panics (fails the test) if it is unavailable.
#[cfg(windows)]
fn exiftool() -> ExifTool {
    let (started, source) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => (
            ExifTool::start_with("perl", &[&pl]),
            format!("perl {pl} (PW_EXIFTOOL_PL)"),
        ),
        Err(_) => (ExifTool::start(), "exiftool on PATH".to_string()),
    };
    let mut et = match started {
        Ok(et) => et,
        Err(e) => panic!(
            "ExifTool is required for this test but could not be started from {source}: {e}. \
             Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
        ),
    };
    if let Err(e) = et.execute(&["-ver".to_string()]) {
        panic!("ExifTool from {source} does not answer: {e} (docs/TESTING.md §4.5)");
    }
    et
}

#[cfg(windows)]
fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("rawstride-metadata-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn which_file_holds_the_rating() {
    use std::path::Path;
    assert!(supports_sidecar(Path::new("a.ARW")) && supports_sidecar(Path::new("a.rw2")));
    assert!(supports_sidecar(Path::new("a.RAF")));
    assert_eq!(
        sidecar_path(Path::new("x/_DSF4243.RAF")),
        Path::new("x/_DSF4243.xmp")
    );
    assert!(supports_sidecar(Path::new("a.CR3")));
    assert_eq!(
        sidecar_path(Path::new("x/246A3164.CR3")),
        Path::new("x/246A3164.xmp")
    );
    for f in ["a.dng", "a.JPG", "a.jpeg", "a.tif", "a.TIFF"] {
        assert!(rawstride_metadata::supports_embedded(Path::new(f)), "{f}");
        assert_eq!(rawstride_metadata::rating_file(Path::new(f)), Path::new(f));
    }
    assert_eq!(
        rawstride_metadata::rating_file(Path::new("d/a.ARW")),
        Path::new("d/a.xmp")
    );
    assert!(!rawstride_metadata::supports_rating(Path::new("a.png")));
}

#[cfg(windows)]
#[test]
#[ignore = "requires 246A3164.CR3 in PW_TESTDATA and ExifTool"]
fn cr3_rating_and_label_are_written_only_to_the_sidecar() {
    use rawstride_metadata::edit::EditOptions;
    use rawstride_metadata::journal::Journal;
    use rawstride_metadata::safe_write::NoImageCheck;
    use std::fs;

    let data = PathBuf::from(std::env::var_os("PW_TESTDATA").expect("set PW_TESTDATA"));
    let root = temp_dir("cr3-rating");
    let dir = root.join("images");
    fs::create_dir(&dir).unwrap();
    let image = dir.join("246A3164.CR3");
    fs::copy(data.join("246A3164.CR3"), &image).unwrap();
    let before = fs::read(&image).unwrap();
    let images = std::slice::from_ref(&image);
    let mut et = exiftool();
    assert!(!dir.join("246A3164.xmp").exists());
    assert!(et.read_ratings(images).unwrap().is_empty());

    let rating = Rating {
        stars: Some(3),
        label: Some("Red".to_owned()),
    };
    et.write_rating_safely(
        &image,
        &RatingChange::of_both(rating.clone()),
        &EditOptions::default(),
        &NoImageCheck,
        &Journal::open(&root.join("journal")).unwrap(),
    )
    .unwrap();
    assert_eq!(et.read_ratings(images).unwrap().get(&image), Some(&rating));
    assert!(fs::read(&image).unwrap() == before, "CR3 bytes changed");
    let mut names: Vec<_> = fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["246A3164.CR3", "246A3164.xmp"]);
    fs::remove_dir_all(root).unwrap();
}

/// Writes a fake image `name` (any bytes) in `dir` and, when `attributes` is given, a sidecar
/// whose XMP description holds only those attributes (for example `tiff:Orientation='6'`).
/// Returns the image's path (T230).
#[cfg(windows)]
fn image_with_sidecar(dir: &Path, name: &str, attributes: Option<&str>) -> PathBuf {
    let image = dir.join(name);
    std::fs::write(&image, b"not really a raw file").unwrap();
    if let Some(attributes) = attributes {
        let packet = format!(
            "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>\n\
             <x:xmpmeta xmlns:x='adobe:ns:meta/'>\n\
             <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\n\
             <rdf:Description rdf:about=''\n \
             xmlns:xmp='http://ns.adobe.com/xap/1.0/'\n \
             xmlns:tiff='http://ns.adobe.com/tiff/1.0/'\n \
             xmlns:exif='http://ns.adobe.com/exif/1.0/'\n \
             {attributes}/>\n\
             </rdf:RDF>\n\
             </x:xmpmeta>\n\
             <?xpacket end='w'?>\n"
        );
        std::fs::write(sidecar_path(&image), packet).unwrap();
    }
    image
}

/// T418: the batch read keeps the preserved file name alongside ratings.
#[cfg(windows)]
#[test]
fn folder_values_read_the_sidecar_preserved_file_name() {
    let dir = temp_dir("folder-values-preserved-file-name");
    let named = image_with_sidecar(
        &dir,
        "named.ARW",
        Some("xmlns:xmpMM='http://ns.adobe.com/xap/1.0/mm/' xmpMM:PreservedFileName='IMG_1.ARW'"),
    );
    let rated = image_with_sidecar(&dir, "rated.RW2", Some("xmp:Rating='3'"));
    let bare = image_with_sidecar(&dir, "bare.ARW", None);
    let values = exiftool()
        .read_folder_values(&[named.clone(), rated.clone(), bare])
        .unwrap();

    assert_eq!(
        values.preserved_names,
        HashMap::from([(named, "IMG_1.ARW".to_owned())])
    );
    assert_eq!(
        values.ratings,
        HashMap::from([(
            rated,
            Rating {
                stars: Some(3),
                label: None,
            },
        )])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// T375: the batch read keeps local capture times alongside ratings and skips date-only XMP.
#[cfg(windows)]
#[test]
fn folder_values_read_the_sidecar_capture_time() {
    let dir = temp_dir("folder-values-capture-time");
    let rated = image_with_sidecar(
        &dir,
        "rated.ARW",
        Some("xmp:Rating='3' exif:DateTimeOriginal='2026-10-27T14:28:37.252+02:00'"),
    );
    let no_seconds = image_with_sidecar(
        &dir,
        "no-seconds.RW2",
        Some("exif:DateTimeOriginal='2026-10-27T14:28'"),
    );
    let date_only = image_with_sidecar(
        &dir,
        "date-only.RAF",
        Some("exif:DateTimeOriginal='2026-10-27'"),
    );
    let no_date = image_with_sidecar(&dir, "no-date.ARW", Some("tiff:Orientation='6'"));
    let values = exiftool()
        .read_folder_values(&[rated.clone(), no_seconds.clone(), date_only, no_date])
        .unwrap();

    assert_eq!(
        values.capture_times,
        HashMap::from([
            (rated.clone(), "2026:10:27 14:28:37".to_string()),
            (no_seconds, "2026:10:27 14:28:00".to_string()),
        ])
    );
    assert_eq!(
        values.ratings,
        HashMap::from([(
            rated,
            Rating {
                stars: Some(3),
                label: None,
            },
        )])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[test]
fn folder_values_reuse_a_shared_sidecar_for_both_images() {
    let dir = temp_dir("folder-values-shared-sidecar");
    let nef = image_with_sidecar(
        &dir,
        "shared.NEF",
        Some(
            "xmlns:xmpMM='http://ns.adobe.com/xap/1.0/mm/' \
             xmp:Rating='3' xmp:Label='Red' tiff:Orientation='6' \
             exif:DateTimeOriginal='2026-10-27T14:28:37+02:00' \
             xmpMM:PreservedFileName='original.NEF'",
        ),
    );
    let arw = image_with_sidecar(&dir, "shared.ARW", None);
    let rating = Rating {
        stars: Some(3),
        label: Some("Red".to_owned()),
    };
    let mut tool = exiftool();
    for images in [[nef.clone(), arw.clone()], [arw.clone(), nef.clone()]] {
        let values = tool.read_folder_values(&images).unwrap();
        assert_eq!(values.ratings.len(), images.len());
        for image in &images {
            assert_eq!(values.ratings.get(image), Some(&rating));
            assert_eq!(values.orientations.get(image), Some(&6));
            assert_eq!(
                values.capture_times.get(image).map(String::as_str),
                Some("2026:10:27 14:28:37"),
            );
            assert_eq!(
                values.preserved_names.get(image).map(String::as_str),
                Some("original.NEF"),
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// T230: the sidecars' `tiff:Orientation` of three RAW kinds is read in the batch read.
#[cfg(windows)]
#[test]
fn folder_values_read_the_sidecar_orientation() {
    let dir = temp_dir("folder-values-orientation");
    let a = image_with_sidecar(&dir, "a.ARW", Some("tiff:Orientation='6'"));
    let b = image_with_sidecar(&dir, "b.RW2", Some("tiff:Orientation='8'"));
    let c = image_with_sidecar(&dir, "c.RAF", Some("tiff:Orientation='3'"));
    let mut et = exiftool();

    let values = et
        .read_folder_values(&[a.clone(), b.clone(), c.clone()])
        .unwrap();

    assert_eq!(values.orientations, HashMap::from([(a, 6), (b, 8), (c, 3)]));
    assert!(values.ratings.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// T230: an image is in `orientations` without a rating, and in `ratings` without an orientation.
#[cfg(windows)]
#[test]
fn an_orientation_without_a_rating_and_a_rating_without_an_orientation() {
    let dir = temp_dir("folder-values-one-map");
    let turned = image_with_sidecar(&dir, "turned.ARW", Some("tiff:Orientation='6'"));
    let rated = image_with_sidecar(&dir, "rated.ARW", Some("xmp:Rating='3'"));
    let mut et = exiftool();

    let values = et
        .read_folder_values(&[turned.clone(), rated.clone()])
        .unwrap();

    assert_eq!(values.orientations, HashMap::from([(turned, 6)]));
    assert_eq!(
        values.ratings,
        HashMap::from([(
            rated,
            Rating {
                stars: Some(3),
                label: None
            }
        )])
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// T230: orientation 1 is kept (it overrides an embedded turn); 0, 9 and a missing sidecar are not.
#[cfg(windows)]
#[test]
fn orientation_1_is_kept_and_bad_values_are_left_out() {
    let dir = temp_dir("folder-values-bad-orientation");
    let one = image_with_sidecar(&dir, "one.ARW", Some("tiff:Orientation='1'"));
    let zero = image_with_sidecar(&dir, "zero.ARW", Some("tiff:Orientation='0'"));
    let nine = image_with_sidecar(&dir, "nine.ARW", Some("tiff:Orientation='9'"));
    let bare = image_with_sidecar(&dir, "bare.ARW", None);
    let mut et = exiftool();

    let values = et
        .read_folder_values(&[one.clone(), zero, nine, bare])
        .unwrap();

    assert_eq!(values.orientations, HashMap::from([(one, 1)]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// T230: `read_ratings` gives the same ratings as `read_folder_values`.
#[cfg(windows)]
#[test]
fn read_ratings_gives_what_folder_values_give() {
    let dir = temp_dir("folder-values-ratings");
    let image = image_with_sidecar(
        &dir,
        "all.ARW",
        Some("xmp:Rating='4' xmp:Label='Red' tiff:Orientation='6'"),
    );
    let images = [image.clone()];
    let mut et = exiftool();

    let values = et.read_folder_values(&images).unwrap();
    let ratings = et.read_ratings(&images).unwrap();

    assert_eq!(ratings, values.ratings);
    assert_eq!(
        ratings,
        HashMap::from([(
            image.clone(),
            Rating {
                stars: Some(4),
                label: Some("Red".to_string())
            }
        )])
    );
    assert_eq!(values.orientations, HashMap::from([(image, 6)]));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The read of one image again, asked for as the worker asks.
#[cfg(windows)]
fn read_again(
    tool: &mut dyn rawstride_metadata::MetadataBackend,
    image: &Path,
) -> rawstride_metadata::Result<rawstride_metadata::FolderValues> {
    tool.read_values_again(image)
}

/// T710: an image read again after a write gives what the folder read gives; one without a sidecar
/// has no values.
#[cfg(windows)]
#[test]
fn an_image_read_again_gives_the_values_of_its_sidecar() {
    let dir = temp_dir("read-again");
    let image = image_with_sidecar(
        &dir,
        "all.ARW",
        Some(
            "xmp:Rating='4' xmp:Label='Red' tiff:Orientation='6' \
             exif:DateTimeOriginal='2026-05-01T10:00:00'",
        ),
    );
    let empty = image_with_sidecar(&dir, "empty.ARW", Some(""));
    let bare = image_with_sidecar(&dir, "bare.ARW", None);
    let mut et = exiftool();

    let values = read_again(&mut et, &image).unwrap();
    assert_eq!(
        values,
        et.read_folder_values(std::slice::from_ref(&image)).unwrap()
    );
    assert_eq!(values.ratings[&image].stars, Some(4));
    assert_eq!(values.orientations[&image], 6);
    assert_eq!(values.capture_times[&image], "2026:05:01 10:00:00");
    for image in [empty, bare] {
        assert_eq!(
            read_again(&mut et, &image).unwrap(),
            rawstride_metadata::FolderValues::default()
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// T710: an image whose sidecar gives no row, here a folder of its name, is not one without a
/// rating when it is read again; nor is one that is not there. The folder read answers as before.
#[cfg(windows)]
#[test]
fn an_image_read_again_without_a_row_is_an_error() {
    let dir = temp_dir("read-again-no-row");
    let held = image_with_sidecar(&dir, "held.ARW", None);
    std::fs::create_dir(dir.join("held.xmp")).unwrap();
    let gone_raw = dir.join("gone.ARW");
    let gone_jpeg = dir.join("gone.jpg");
    let mut et = exiftool();

    for image in [held, gone_raw, gone_jpeg] {
        let folder = et.read_folder_values(std::slice::from_ref(&image));
        assert_eq!(
            folder.unwrap(),
            rawstride_metadata::FolderValues::default(),
            "{image:?}"
        );
        let again = read_again(&mut et, &image);
        assert!(again.is_err(), "{image:?}: {again:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A safe write keeps the sidecar's name as it is on disk (T132): a `<basename>.xmp` in any case
/// (Photo Mechanic's `.XMP`) is written under that name; only a new sidecar is named `.xmp`. The
/// safe write uses Windows file operations, so these tests are built on Windows only.
#[cfg(windows)]
mod the_sidecar_name_is_kept {
    use std::path::{Path, PathBuf};

    use rawstride_metadata::edit::{Edit, EditOptions};
    use rawstride_metadata::iim::Fallback;
    use rawstride_metadata::journal::Journal;
    use rawstride_metadata::safe_write::{NoImageCheck, WriteReport};
    use rawstride_metadata::value::Value;

    use super::{exiftool, temp_dir};

    /// A small XMP packet with a City, so the test can see that the existing file was written.
    const PACKET: &str = "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\n\
        <x:xmpmeta xmlns:x='adobe:ns:meta/'>\n\
        <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\n\
        <rdf:Description rdf:about='' \
        xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/'>\n\
        <photoshop:City>Lund</photoshop:City>\n\
        </rdf:Description>\n\
        </rdf:RDF>\n\
        </x:xmpmeta>\n\
        <?xpacket end='w'?>";

    /// The names in `dir`, sorted, byte-exact as listed.
    fn listing(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The value `read_metadata` gives for `property` of `image`.
    fn read_text(
        et: &mut rawstride_metadata::ExifTool,
        image: &Path,
        property: &str,
    ) -> Option<Value> {
        et.read_metadata(image, Fallback::Windows1252)
            .unwrap()
            .reconciled
            .metadata
            .get(property)
            .map(|stored| stored.value.clone())
    }

    /// Writes a Headline to `TN0001.ARW` in a new folder holding a sidecar named `sidecar` (or
    /// none) and checks the folder, the values, the report, the leftovers and the journal.
    /// `expected` is the sidecar's name after the write.
    fn headline_written(name: &str, sidecar: Option<&str>, expected: &str) {
        let mut et = exiftool();
        let dir = temp_dir(&format!("keep-name-{name}"));
        let journal_dir = temp_dir(&format!("keep-name-{name}-journal"));
        let journal = Journal::open(&journal_dir).unwrap();
        let raw = dir.join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").unwrap();
        if let Some(sidecar) = sidecar {
            std::fs::write(dir.join(sidecar), PACKET).unwrap();
        }

        let edits = [Edit::Set {
            property: "photoshop:Headline".to_string(),
            field: None,
            value: Value::Text("Rubrik".to_string()),
        }];
        let report = et
            .write_edits_safely(
                &raw,
                &edits,
                &EditOptions::default(),
                &NoImageCheck,
                &journal,
            )
            .unwrap();

        assert_eq!(
            listing(&dir),
            ["TN0001.ARW".to_string(), expected.to_string()],
            "the folder after the write"
        );
        match &report.report {
            WriteReport::Written { target } => {
                assert_eq!(target, &dir.join(expected));
                assert!(
                    target.to_string_lossy().ends_with(expected),
                    "the target {} ends in {expected}",
                    target.display()
                );
            }
            other => panic!("expected a write of {expected}, got {other:?}"),
        }
        assert_eq!(
            read_text(&mut et, &raw, "photoshop:Headline"),
            Some(Value::Text("Rubrik".to_string()))
        );
        if sidecar.is_some() {
            assert_eq!(
                read_text(&mut et, &raw, "photoshop:City"),
                Some(Value::Text("Lund".to_string())),
                "the existing sidecar's values are kept"
            );
        }
        assert_eq!(
            std::fs::read(&raw).unwrap(),
            b"not really a raw file",
            "RAW untouched"
        );
        let leftovers: Vec<String> = listing(&dir)
            .into_iter()
            .filter(|n| n.contains(".pwtmp-") || n.contains(".pwbak-"))
            .collect();
        assert_eq!(leftovers, Vec::<String>::new(), "files left over");
        let entries: Vec<PathBuf> = std::fs::read_dir(&journal_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(entries, Vec::<PathBuf>::new(), "journal entries left over");

        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&journal_dir);
    }

    #[test]
    fn an_upper_case_sidecar_keeps_its_name() {
        headline_written("upper", Some("TN0001.XMP"), "TN0001.XMP");
    }

    #[test]
    fn a_mixed_case_sidecar_keeps_its_name() {
        headline_written("mixed", Some("TN0001.Xmp"), "TN0001.Xmp");
    }

    #[test]
    fn a_raw_without_a_sidecar_gets_a_new_lower_case_one() {
        headline_written("new", None, "TN0001.xmp");
    }
}
