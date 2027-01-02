//! Integration tests of ratings and labels written through the write plan and the safe write
//! (ADR 0007 I9a, T87) against a real ExifTool: `exiftool` on PATH, or
//! `PW_EXIFTOOL_PL=/path/to/exiftool` (run through `perl`).
//!
//! The files are the small JPEG of `rawstride-thumbcache`'s fixture, a fake RAW (`TN0001.ARW` with a
//! few bytes, as in `tests/read.rs`) and a 2x2 TIFF, each in its own temporary folder, with a
//! temporary journal folder and `NoImageCheck`. These tests need ExifTool and fail with an explanation when it is
//! missing, instead of returning early and being counted as passed (docs/TESTING.md §4.5). The
//! safe write uses Windows file operations, so the file is built on Windows only.
//!
//! The real-file test is ignored by default. Run it with
//! `$env:PW_TESTDATA = "<folder>"; cargo test --workspace -- --ignored`.
#![cfg(windows)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rawstride_metadata::edit::{Edit, EditError, EditOptions};
use rawstride_metadata::iim::Fallback;
use rawstride_metadata::journal::Journal;
use rawstride_metadata::reconcile::IimDigest;
use rawstride_metadata::safe_write::{NoImageCheck, OriginalState, Stage, WriteReport};
use rawstride_metadata::value::{ConflictRule, Value};
use rawstride_metadata::write_plan::WriteNotice;
use rawstride_metadata::{ExifTool, Rating, RatingChange, SidecarWriter, WriteError};

/// The small baseline JPEG of `crates/rawstride-thumbcache/src/jpeg_fixture.rs`, copied.
const SMALL: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x01,
    0x00, 0x01, 0x00, 0x00, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x02, 0x01, 0x01, 0x01, 0x01, 0x01, 0x02,
    0x01, 0x01, 0x01, 0x02, 0x02, 0x02, 0x02, 0x02, 0x04, 0x03, 0x02, 0x02, 0x02, 0x02, 0x05, 0x04,
    0x04, 0x03, 0x04, 0x06, 0x05, 0x06, 0x06, 0x06, 0x05, 0x06, 0x06, 0x06, 0x07, 0x09, 0x08, 0x06,
    0x07, 0x09, 0x07, 0x06, 0x06, 0x08, 0x0b, 0x08, 0x09, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x06, 0x08,
    0x0b, 0x0c, 0x0b, 0x0a, 0x0c, 0x09, 0x0a, 0x0a, 0x0a, 0xff, 0xdb, 0x00, 0x43, 0x01, 0x02, 0x02,
    0x02, 0x02, 0x02, 0x02, 0x05, 0x03, 0x03, 0x05, 0x0a, 0x07, 0x06, 0x07, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a,
    0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0x0a, 0xff, 0xc0,
    0x00, 0x11, 0x08, 0x00, 0x08, 0x00, 0x10, 0x03, 0x01, 0x11, 0x00, 0x02, 0x11, 0x01, 0x03, 0x11,
    0x01, 0xff, 0xc4, 0x00, 0x1f, 0x00, 0x00, 0x01, 0x05, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09,
    0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01, 0x03, 0x03, 0x02, 0x04, 0x03, 0x05,
    0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03, 0x00, 0x04, 0x11, 0x05, 0x12, 0x21,
    0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14, 0x32, 0x81, 0x91, 0xa1, 0x08, 0x23,
    0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62, 0x72, 0x82, 0x09, 0x0a, 0x16, 0x17,
    0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a,
    0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a,
    0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a,
    0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
    0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7,
    0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5,
    0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1,
    0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xc4, 0x00, 0x1f, 0x01, 0x00, 0x03,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01,
    0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x11, 0x00,
    0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04, 0x04, 0x00, 0x01, 0x02, 0x77, 0x00,
    0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12, 0x41, 0x51, 0x07, 0x61, 0x71, 0x13,
    0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1, 0x09, 0x23, 0x33, 0x52, 0xf0, 0x15,
    0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1, 0x17, 0x18, 0x19, 0x1a, 0x26, 0x27,
    0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49,
    0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69,
    0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88,
    0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6,
    0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4,
    0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2,
    0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9,
    0xfa, 0xff, 0xda, 0x00, 0x0c, 0x03, 0x01, 0x00, 0x02, 0x11, 0x03, 0x11, 0x00, 0x3f, 0x00, 0xf9,
    0x6e, 0xbf, 0x9f, 0xcf, 0xf5, 0xf0, 0xf9, 0xce, 0xbf, 0xdf, 0xc3, 0xfc, 0x47, 0x3f, 0xff, 0xd9,
];

/// The content of the fake RAW file.
const FAKE_RAW: &[u8] = b"not really a raw file";

/// Starts ExifTool and checks that it answers. Panics (fails the test) if it is unavailable.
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

/// A new, empty temporary folder.
fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "rawstride-metadata-edit-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The folders of one test: the files, and the write journal in a folder of its own.
struct Scratch {
    dir: PathBuf,
    journal_dir: PathBuf,
    journal: Journal,
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = temp_dir(name);
        let journal_dir = temp_dir(&format!("{name}-journal"));
        let journal = Journal::open(&journal_dir).unwrap();
        Scratch {
            dir,
            journal_dir,
            journal,
        }
    }

    /// A copy of the small JPEG in the folder.
    fn jpeg(&self) -> PathBuf {
        let file = self.dir.join("bild ä.jpg");
        std::fs::write(&file, SMALL).unwrap();
        file
    }

    /// The fake RAW in the folder, without a sidecar.
    fn raw(&self) -> PathBuf {
        let file = self.dir.join("TN0001.ARW");
        std::fs::write(&file, FAKE_RAW).unwrap();
        file
    }

    /// A RAW without a sidecar, with three stars set in the camera: the small JPEG under a RAW
    /// name, with the stars in its own XMP.
    fn raw_with_camera_stars(&self, et: &mut ExifTool) -> PathBuf {
        let jpeg = self.dir.join("TN0002.jpg");
        std::fs::write(&jpeg, SMALL).unwrap();
        write(et, &jpeg, &["-XMP-xmp:Rating=3"]);
        let raw = self.dir.join("TN0002.ARW");
        std::fs::rename(&jpeg, &raw).unwrap();
        let read = et.read_metadata(&raw, Fallback::Windows1252).unwrap();
        assert_eq!(
            read.reconciled
                .metadata
                .get("xmp:Rating")
                .map(|stored| stored.value.clone()),
            Some(Value::Number("3".to_string())),
            "precondition"
        );
        raw
    }

    /// No `pwtmp`/`pwbak` file in the folder and an empty journal.
    fn assert_clean(&self) {
        let leftovers: Vec<String> = std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name.contains(".pwtmp-") || name.contains(".pwbak-"))
            .collect();
        assert_eq!(leftovers, Vec::<String>::new(), "files left over");
        let entries: Vec<PathBuf> = std::fs::read_dir(&self.journal_dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect();
        assert_eq!(entries, Vec::<PathBuf>::new(), "journal entries left over");
    }

    /// Writes both halves of `rating` with the default options and `NoImageCheck`.
    fn rate(
        &self,
        et: &mut ExifTool,
        image: &Path,
        rating: &Rating,
    ) -> Result<WriteReport, EditError> {
        self.change(et, image, &RatingChange::of_both(rating.clone()))
    }

    /// Writes `change` with the default options and `NoImageCheck`.
    fn change(
        &self,
        et: &mut ExifTool,
        image: &Path,
        change: &RatingChange,
    ) -> Result<WriteReport, EditError> {
        et.write_rating_safely(
            image,
            change,
            &EditOptions::default(),
            &NoImageCheck,
            &self.journal,
        )
    }

    fn remove(self) {
        let _ = std::fs::remove_dir_all(&self.dir);
        let _ = std::fs::remove_dir_all(&self.journal_dir);
    }
}

fn rating(stars: Option<i8>, label: Option<&str>) -> Rating {
    Rating {
        stars,
        label: label.map(str::to_string),
    }
}

/// Writes `tags` to `file` in place, to set up a test.
fn write(et: &mut ExifTool, file: &Path, tags: &[&str]) {
    let mut args = vec!["-overwrite_original".to_string()];
    args.extend(tags.iter().map(|tag| tag.to_string()));
    args.push(file.to_string_lossy().into_owned());
    let out = et.execute(&args).unwrap();
    assert!(
        out.contains("1 image files updated") || out.contains("1 image files created"),
        "ExifTool did not write {}: {out}",
        file.display()
    );
}

/// The rating `read_ratings` finds for `image` (`None` when it finds nothing).
fn read_rating(et: &mut ExifTool, image: &Path) -> Option<Rating> {
    et.read_ratings(&[image.to_path_buf()])
        .unwrap()
        .remove(image)
}

/// One tag of `file` as ExifTool prints it (`-s3 -f`): `-` when it is missing.
fn tag(et: &mut ExifTool, file: &Path, name: &str) -> String {
    et.execute(&[
        "-s3".to_string(),
        "-f".to_string(),
        format!("-{name}"),
        file.to_string_lossy().into_owned(),
    ])
    .unwrap()
    .trim()
    .to_string()
}

fn written(target: &Path) -> WriteReport {
    WriteReport::Written {
        target: target.to_path_buf(),
    }
}

/// Fails the test unless `result` is the report `expected`.
fn assert_report(result: Result<WriteReport, EditError>, expected: WriteReport) {
    match result {
        Ok(report) => assert_eq!(report, expected),
        Err(error) => panic!("expected {expected:?}, got the error {error}"),
    }
}

/// 3 stars and Red on a JPEG: written, read back by `read_ratings`, the modification time the time
/// of the write, and no `pwtmp`/`pwbak` file or journal entry left.
#[test]
fn a_rating_and_label_are_written_safely_to_a_jpeg() {
    let mut et = exiftool();
    let s = Scratch::new("jpeg");
    let file = s.jpeg();
    std::fs::File::options()
        .write(true)
        .open(&file)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_600_000_000))
        .unwrap();

    let before = SystemTime::now();
    assert_report(
        s.rate(&mut et, &file, &rating(Some(3), Some("Red"))),
        written(&file),
    );

    assert_eq!(
        read_rating(&mut et, &file),
        Some(rating(Some(3), Some("Red")))
    );
    assert!(
        std::fs::metadata(&file).unwrap().modified().unwrap() >= before - Duration::from_secs(2),
        "the modification time is the time of the write"
    );
    s.assert_clean();
    s.remove();
}

/// The rating that is already in the file writes nothing.
#[test]
fn the_same_rating_again_is_unchanged() {
    let mut et = exiftool();
    let s = Scratch::new("same");
    let file = s.jpeg();
    let three_red = rating(Some(3), Some("Red"));
    assert_report(s.rate(&mut et, &file, &three_red), written(&file));
    let bytes = std::fs::read(&file).unwrap();

    assert_report(s.rate(&mut et, &file, &three_red), WriteReport::Unchanged);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    s.assert_clean();
    s.remove();
}

/// An empty rating on a rated JPEG removes the rating and the label.
#[test]
fn an_empty_rating_clears_a_rated_jpeg() {
    let mut et = exiftool();
    let s = Scratch::new("clear");
    let file = s.jpeg();
    assert_report(
        s.rate(&mut et, &file, &rating(Some(3), Some("Red"))),
        written(&file),
    );

    assert_report(s.rate(&mut et, &file, &Rating::default()), written(&file));
    assert_eq!(read_rating(&mut et, &file), None);
    assert_eq!(tag(&mut et, &file, "XMP-xmp:Rating"), "-");
    assert_eq!(tag(&mut et, &file, "XMP-xmp:Label"), "-");
    s.assert_clean();
    s.remove();
}

/// A Rating of 0 written by another program counts as no rating (§8): an empty rating leaves it.
#[test]
fn an_empty_rating_keeps_a_zero_written_by_another_program() {
    let mut et = exiftool();
    let s = Scratch::new("zero");
    let file = s.jpeg();
    write(&mut et, &file, &["-XMP-xmp:Rating=0"]);
    let bytes = std::fs::read(&file).unwrap();

    assert_report(
        s.rate(&mut et, &file, &Rating::default()),
        WriteReport::Unchanged,
    );
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(tag(&mut et, &file, "XMP-xmp:Rating"), "0");
    s.assert_clean();
    s.remove();
}

/// Rejected (−1) is written and read back as −1.
#[test]
fn rejected_is_written_and_read_back() {
    let mut et = exiftool();
    let s = Scratch::new("rejected");
    let file = s.jpeg();

    assert_report(
        s.rate(&mut et, &file, &rating(Some(-1), None)),
        written(&file),
    );
    assert_eq!(read_rating(&mut et, &file), Some(rating(Some(-1), None)));
    s.assert_clean();
    s.remove();
}

/// 6 stars are refused with the old text before anything is read or written.
#[test]
fn six_stars_are_unsupported() {
    let mut et = exiftool();
    let s = Scratch::new("six");
    let file = s.jpeg();

    match s.rate(&mut et, &file, &rating(Some(6), None)) {
        Err(EditError::Unsupported(reason)) => assert_eq!(reason, "rating 6 is outside -1..5"),
        other => panic!("expected Unsupported, got {other:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), SMALL);
    s.assert_clean();
    s.remove();
}

/// A JPEG with IIM City and a matching checksum: after a rating the checksum still matches and
/// City is unchanged in IIM and XMP.
#[test]
fn a_rating_keeps_iim_and_its_checksum() {
    let mut et = exiftool();
    let s = Scratch::new("iim");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-photoshop:City=Göteborg",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Göteborg",
            "-IPTCDigest=new",
        ],
    );
    let before = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(before.state.digest, IimDigest::Matches, "precondition");

    assert_report(
        s.rate(&mut et, &file, &rating(Some(4), None)),
        written(&file),
    );

    let after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(after.state.digest, IimDigest::Matches);
    let city = (
        "photoshop:City".to_string(),
        Value::Text("Göteborg".to_string()),
    );
    assert!(
        after.state.iim_values.contains(&city),
        "{:?}",
        after.state.iim_values
    );
    assert_eq!(
        after
            .reconciled
            .metadata
            .get("photoshop:City")
            .map(|stored| stored.value.clone()),
        Some(city.1.clone())
    );
    assert_eq!(tag(&mut et, &file, "XMP-photoshop:City"), "Göteborg");
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "Göteborg");
    assert!(after.reconciled.metadata.conflicts().is_empty());
    assert_eq!(read_rating(&mut et, &file), Some(rating(Some(4), None)));
    s.assert_clean();
    s.remove();
}

/// A RAW without a sidecar: an empty rating makes no sidecar; 2 stars create one holding Rating 2,
/// and the RAW is not changed.
#[test]
fn a_raw_gets_a_sidecar_only_for_a_rating() {
    let mut et = exiftool();
    let s = Scratch::new("raw");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");

    assert_report(
        s.rate(&mut et, &raw, &Rating::default()),
        WriteReport::Unchanged,
    );
    assert!(!sidecar.exists());

    assert_report(
        s.rate(&mut et, &raw, &rating(Some(2), None)),
        written(&sidecar),
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "2");
    assert_eq!(read_rating(&mut et, &raw), Some(rating(Some(2), None)));
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// A RAW whose sidecar already exists: a rating writes the sidecar, which gets the time of the
/// write as its modification time (§9.4, Q14); the RAW is not written (§4.2).
#[test]
fn an_existing_sidecar_gets_the_time_of_the_write() {
    let mut et = exiftool();
    let s = Scratch::new("sidecar-time");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    write(&mut et, &sidecar, &["-XMP-xmp:Label=Red"]);
    std::fs::File::options()
        .write(true)
        .open(&sidecar)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_secs(1_600_000_000))
        .unwrap();
    let raw_modified = std::fs::metadata(&raw).unwrap().modified().unwrap();

    let before = SystemTime::now();
    assert_report(
        s.rate(&mut et, &raw, &rating(Some(2), None)),
        written(&sidecar),
    );

    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "2");
    assert!(
        std::fs::metadata(&sidecar).unwrap().modified().unwrap() >= before - Duration::from_secs(2),
        "the sidecar's modification time is the time of the write"
    );
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    assert_eq!(
        std::fs::metadata(&raw).unwrap().modified().unwrap(),
        raw_modified
    );
    s.assert_clean();
    s.remove();
}

/// The rating fields that follow a rating when they exist (§6.3, Q16).
const RATING_FIELDS: [&str; 3] = ["IFD0:Rating", "IFD0:RatingPercent", "XMP-xmp:RatingPercent"];

/// A JPEG with Exif Rating and RatingPercent and `xmp:RatingPercent` (as another program writes
/// them): 2 stars bring all three to 2 and 25; a reject then removes them and writes −1 (§6.3,
/// Q16).
#[test]
fn a_rating_brings_existing_percentages_and_exif_rating_along() {
    let mut et = exiftool();
    let s = Scratch::new("percentages");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-IFD0:Rating=5",
            "-IFD0:RatingPercent=99",
            "-XMP-xmp:Rating=5",
            "-XMP-xmp:RatingPercent=99",
        ],
    );

    assert_report(
        s.rate(&mut et, &file, &rating(Some(2), None)),
        written(&file),
    );
    assert_eq!(tag(&mut et, &file, "IFD0:Rating"), "2");
    assert_eq!(tag(&mut et, &file, "IFD0:RatingPercent"), "25");
    assert_eq!(tag(&mut et, &file, "XMP-xmp:RatingPercent"), "25");

    assert_report(
        s.rate(&mut et, &file, &rating(Some(-1), None)),
        written(&file),
    );
    for name in RATING_FIELDS {
        assert_eq!(tag(&mut et, &file, name), "-", "{name} is removed");
    }
    assert_eq!(tag(&mut et, &file, "XMP-xmp:Rating"), "-1");
    s.assert_clean();
    s.remove();
}

/// A rating never creates the percentages or Exif Rating (§6.3, Q16).
#[test]
fn a_rating_creates_no_percentage() {
    let mut et = exiftool();
    let s = Scratch::new("no-percentage");
    let file = s.jpeg();

    assert_report(
        s.rate(&mut et, &file, &rating(Some(4), None)),
        written(&file),
    );
    assert_eq!(tag(&mut et, &file, "XMP-xmp:Rating"), "4");
    for name in RATING_FIELDS {
        assert_eq!(tag(&mut et, &file, name), "-", "{name} is not created");
    }
    s.assert_clean();
    s.remove();
}

/// A RAW whose sidecar has `xmp:RatingPercent`: it follows the rating in the sidecar; the RAW is
/// not written (§4.2, §6.3).
#[test]
fn a_raw_sidecar_percentage_follows_the_rating() {
    let mut et = exiftool();
    let s = Scratch::new("raw-percentage");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    write(
        &mut et,
        &sidecar,
        &["-XMP-xmp:Rating=3", "-XMP-xmp:RatingPercent=50"],
    );

    assert_report(
        s.rate(&mut et, &raw, &rating(Some(5), None)),
        written(&sidecar),
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "5");
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:RatingPercent"), "99");
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// A read-only JPEG: the safe write fails in its check before writing; the file is unchanged.
#[test]
fn a_read_only_jpeg_fails_in_precheck() {
    let mut et = exiftool();
    let s = Scratch::new("read-only");
    let file = s.jpeg();
    let writable = std::fs::metadata(&file).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&file, read_only).unwrap();

    let result = s.rate(&mut et, &file, &rating(Some(3), None));
    std::fs::set_permissions(&file, writable).unwrap();

    match result {
        Err(EditError::Write(error)) => assert_eq!(error.stage, Stage::Precheck, "{error}"),
        other => panic!("expected a write error in Precheck, got {other:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), SMALL);
    s.assert_clean();
    s.remove();
}

/// A RAW's sidecar holds a label as well: 3 stars and Red create it, 5 stars keep the label, a
/// reject replaces both, and an empty rating clears them; the RAW is never written (moved from the
/// in-place write's tests, T211).
#[test]
fn a_raw_sidecar_holds_the_label_a_reject_and_a_clear() {
    let mut et = exiftool();
    let s = Scratch::new("raw-label");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");

    for (stars, label) in [
        (Some(3), Some("Red")),
        (Some(5), Some("Red")),
        (Some(-1), None),
    ] {
        let wanted = rating(stars, label);
        assert_report(s.rate(&mut et, &raw, &wanted), written(&sidecar));
        assert_eq!(read_rating(&mut et, &raw), Some(wanted));
        assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW, "RAW untouched");
    }

    assert_report(s.rate(&mut et, &raw, &Rating::default()), written(&sidecar));
    assert_eq!(read_rating(&mut et, &raw), None);
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "-");
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Label"), "-");
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW, "RAW untouched");
    s.assert_clean();
    s.remove();
}

fn label(label: Option<&str>) -> RatingChange {
    RatingChange::of_label(label.map(str::to_string))
}

/// A star write keeps the label another program has saved since the folder was read, also one
/// RawStride does not know, and a label write keeps the stars, in a JPEG and in a RAW's sidecar
/// (ADR 0032 Q-E34).
#[test]
fn a_change_of_one_half_keeps_what_the_file_has_in_the_other() {
    let mut et = exiftool();
    let s = Scratch::new("one-half");
    let raw = s.raw();
    let jpeg = s.jpeg();
    for (image, target) in [(&raw, &s.dir.join("TN0001.xmp")), (&jpeg, &jpeg)] {
        let both = RatingChange::of_both(rating(Some(3), Some("Red")));
        assert_report(s.change(&mut et, image, &both), written(target));

        for (new, stars) in [("Blue", Some(5)), ("Zu prüfen", None), ("Blue", Some(-1))] {
            write(&mut et, target, &[&format!("-XMP-xmp:Label={new}")]);
            assert_report(
                s.change(&mut et, image, &RatingChange::of_stars(stars)),
                written(target),
            );
            assert_eq!(read_rating(&mut et, image), Some(rating(stars, Some(new))));
        }

        for (stars, new) in [("2", Some("Green")), ("4", None), ("-1", Some("Red"))] {
            write(&mut et, target, &[&format!("-XMP-xmp:Rating={stars}")]);
            assert_report(s.change(&mut et, image, &label(new)), written(target));
            assert_eq!(
                read_rating(&mut et, image),
                Some(rating(stars.parse().ok(), new))
            );
        }
    }
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// Removing what is not there writes nothing, whatever the other half has.
#[test]
fn removing_a_half_the_file_does_not_have_is_unchanged() {
    let mut et = exiftool();
    let s = Scratch::new("remove-missing");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    let no_stars = RatingChange::of_stars(None);
    for change in [&no_stars, &label(None)] {
        assert_report(s.change(&mut et, &raw, change), WriteReport::Unchanged);
        assert!(!sidecar.exists());
    }

    write(&mut et, &sidecar, &["-XMP-xmp:Label=Red"]);
    assert_report(s.change(&mut et, &raw, &no_stars), WriteReport::Unchanged);
    assert_eq!(read_rating(&mut et, &raw), Some(rating(None, Some("Red"))));
    write(&mut et, &sidecar, &["-XMP-xmp:Label=", "-XMP-xmp:Rating=2"]);
    assert_report(
        s.change(&mut et, &raw, &label(None)),
        WriteReport::Unchanged,
    );
    assert_eq!(read_rating(&mut et, &raw), Some(rating(Some(2), None)));
    s.assert_clean();
    s.remove();
}

/// A RAW with the camera's stars in it (`known-limits.md`) and no sidecar: a label key writes the
/// label only.
#[test]
fn a_label_on_a_raw_with_the_cameras_stars_does_not_write_them() {
    let mut et = exiftool();
    let s = Scratch::new("camera-stars-label");
    let raw = s.raw_with_camera_stars(&mut et);
    let bytes = std::fs::read(&raw).unwrap();
    let sidecar = s.dir.join("TN0002.xmp");

    assert_report(
        s.change(&mut et, &raw, &label(Some("Green"))),
        written(&sidecar),
    );

    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "-");
    assert_eq!(
        read_rating(&mut et, &raw),
        Some(rating(None, Some("Green")))
    );
    assert_eq!(std::fs::read(&raw).unwrap(), bytes);
    s.assert_clean();
    s.remove();
}

/// No stars on a RAW with the camera's stars and no sidecar: the write fails, since ExifTool makes
/// no sidecar that would hold nothing. No sidecar is left, and the RAW is not changed.
#[test]
fn no_stars_on_a_raw_with_the_cameras_stars_fails_and_makes_no_sidecar() {
    let mut et = exiftool();
    let s = Scratch::new("camera-stars-zero");
    let raw = s.raw_with_camera_stars(&mut et);
    let bytes = std::fs::read(&raw).unwrap();

    match s.change(&mut et, &raw, &RatingChange::of_stars(None)) {
        Err(EditError::Write(error)) => {
            assert_eq!(error.stage, Stage::WriteCopy, "{error}");
            assert_eq!(error.original, OriginalState::Intact, "{error}");
        }
        other => panic!("expected a write error in WriteCopy, got {other:?}"),
    }

    assert!(!s.dir.join("TN0002.xmp").exists());
    assert_eq!(std::fs::read(&raw).unwrap(), bytes);
    s.assert_clean();
    s.remove();
}

/// The camera's stars cannot be removed without a sidecar or with one that has no stars, and that is
/// told whoever writes the sidecar: nothing is changed.
#[test]
fn no_stars_on_a_raw_with_the_cameras_stars_fails_alike_with_both_writers() {
    let mut et = exiftool();
    let s = Scratch::new("camera-stars-writers");
    let raw = s.raw_with_camera_stars(&mut et);
    let bytes = std::fs::read(&raw).unwrap();
    let sidecar = s.dir.join("TN0002.xmp");

    for has_sidecar in [false, true] {
        if has_sidecar {
            write(&mut et, &sidecar, &["-XMP-dc:Title=Sunset"]);
        }
        let start = std::fs::read(&sidecar).ok();
        assert_eq!(start.is_some(), has_sidecar, "precondition");
        for writer in [SidecarWriter::ExifTool, SidecarWriter::RawStride] {
            let what = format!("{writer:?}, a sidecar: {has_sidecar}");
            let options = EditOptions {
                writer,
                ..EditOptions::default()
            };
            let none = RatingChange::of_stars(None);
            match et.write_rating_safely(&raw, &none, &options, &NoImageCheck, &s.journal) {
                Err(EditError::Write(error)) => {
                    assert_eq!(error.stage, Stage::WriteCopy, "{what}: {error}");
                    assert_eq!(error.original, OriginalState::Intact, "{what}: {error}");
                }
                other => panic!("{what}: expected a write error, got {other:?}"),
            }
            assert_eq!(std::fs::read(&sidecar).ok(), start, "{what}");
            assert_eq!(std::fs::read(&raw).unwrap(), bytes, "{what}");
            s.assert_clean();
        }
    }
    s.remove();
}

/// A sidecar written by another program with a title and two keywords: a rating and label are
/// added and the rest is kept (moved from the in-place write's tests, T211).
#[test]
fn a_rating_keeps_the_other_content_of_a_sidecar() {
    let mut et = exiftool();
    let s = Scratch::new("sidecar-content");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    write(
        &mut et,
        &sidecar,
        &[
            "-XMP-dc:Title=Sunset",
            "-XMP-dc:Subject=beach",
            "-XMP-dc:Subject=sea",
        ],
    );

    assert_report(
        s.rate(&mut et, &raw, &rating(Some(4), Some("Green"))),
        written(&sidecar),
    );

    assert_eq!(tag(&mut et, &sidecar, "XMP-dc:Title"), "Sunset");
    assert_eq!(tag(&mut et, &sidecar, "XMP-dc:Subject"), "beach, sea");
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "4");
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Label"), "Green");
    s.assert_clean();
    s.remove();
}

/// A RAW with Unicode and spaces in its name, in a folder whose name has them too: its sidecar is
/// created next to it and the rating is read back (moved from the in-place write's tests, T211).
#[test]
fn a_raw_in_a_folder_with_unicode_and_spaces_gets_its_sidecar() {
    let mut et = exiftool();
    let s = Scratch::new("åäö mapp");
    let raw = s.dir.join("Bild ÅÄÖ 01.ARW");
    std::fs::write(&raw, FAKE_RAW).unwrap();
    let sidecar = s.dir.join("Bild ÅÄÖ 01.xmp");
    let two_blue = rating(Some(2), Some("Blue"));

    assert_report(s.rate(&mut et, &raw, &two_blue), written(&sidecar));

    assert!(sidecar.is_file(), "{}", sidecar.display());
    assert_eq!(read_rating(&mut et, &raw), Some(two_blue));
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// Minimal uncompressed 2x2 RGB little-endian TIFF (from `tests/sidecar.rs`, T211). Unlike the
/// old copy, BitsPerSample has three values (at offset 112): with one, ExifTool warns ("IFD0
/// BitsPerSample should have 3 values"), and the safe write refuses a copy written with a warning.
fn tiny_tiff() -> Vec<u8> {
    let entries: [(u16, u16, u32, u32); 8] = [
        (256, 3, 1, 2),   // ImageWidth
        (257, 3, 1, 2),   // ImageLength
        (258, 3, 3, 112), // BitsPerSample: three values at offset 112
        (259, 3, 1, 1),   // Compression: none
        (262, 3, 1, 2),   // Photometric: RGB
        (273, 4, 1, 200), // StripOffsets
        (277, 3, 1, 3),   // SamplesPerPixel
        (279, 4, 1, 12),  // StripByteCounts
    ];
    let mut f = vec![0u8; 212];
    f[0..4].copy_from_slice(b"II*\0");
    f[4..8].copy_from_slice(&8u32.to_le_bytes());
    f[8..10].copy_from_slice(&(entries.len() as u16).to_le_bytes());
    for (k, (tag, typ, count, val)) in entries.iter().enumerate() {
        let e = 10 + 12 * k;
        f[e..e + 2].copy_from_slice(&tag.to_le_bytes());
        f[e + 2..e + 4].copy_from_slice(&typ.to_le_bytes());
        f[e + 4..e + 8].copy_from_slice(&count.to_le_bytes());
        f[e + 8..e + 12].copy_from_slice(&val.to_le_bytes());
    }
    for (k, bits) in [8u16, 8, 8].iter().enumerate() {
        f[112 + 2 * k..114 + 2 * k].copy_from_slice(&bits.to_le_bytes());
    }
    f[200..212].copy_from_slice(&[255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]);
    f
}

/// The `ImageDataHash` of `file`; fails the test when ExifTool gives none.
fn image_hash(et: &mut ExifTool, file: &Path) -> String {
    match et.snapshot(file).unwrap().image_data_hash {
        Some(hash) if !hash.is_empty() => hash,
        other => panic!("no ImageDataHash for {}: {other:?}", file.display()),
    }
}

/// A small TIFF: 4 stars and Purple are written into the file, read back, no sidecar is made and
/// the image data is unchanged; an empty rating clears them again (moved from the in-place write's
/// tests, T211).
#[test]
fn a_rating_is_written_safely_to_a_tiff() {
    let mut et = exiftool();
    let s = Scratch::new("tiff");
    let file = s.dir.join("Scan 01.tif");
    std::fs::write(&file, tiny_tiff()).unwrap();
    let hash = image_hash(&mut et, &file);
    let four_purple = rating(Some(4), Some("Purple"));

    assert_report(s.rate(&mut et, &file, &four_purple), written(&file));
    assert_eq!(read_rating(&mut et, &file), Some(four_purple));
    assert!(!s.dir.join("Scan 01.xmp").exists(), "no sidecar for a TIFF");
    assert_eq!(image_hash(&mut et, &file), hash, "image data unchanged");

    assert_report(s.rate(&mut et, &file, &Rating::default()), written(&file));
    assert_eq!(read_rating(&mut et, &file), None);
    assert_eq!(image_hash(&mut et, &file), hash, "image data unchanged");
    s.assert_clean();
    s.remove();
}

/// A RAW whose sidecar holds 2 stars and Red and is read-only: 5 stars fail before writing, with
/// the sidecar as the file and `WriteError::ReadOnly` as the kind, and the old rating is read back
/// (moved from the in-place write's tests, T211).
#[test]
fn a_read_only_sidecar_is_read_only_and_keeps_the_old_rating() {
    let mut et = exiftool();
    let s = Scratch::new("read-only-sidecar");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    let old = rating(Some(2), Some("Red"));
    assert_report(s.rate(&mut et, &raw, &old), written(&sidecar));
    let writable = std::fs::metadata(&sidecar).unwrap().permissions();
    let mut read_only = writable.clone();
    read_only.set_readonly(true);
    std::fs::set_permissions(&sidecar, read_only).unwrap();

    let result = s.rate(&mut et, &raw, &rating(Some(5), None));
    // The kind is decided from the file's permissions, so it is taken before they are restored;
    // the restore comes before any assertion, so a failing test leaves a removable folder.
    let failed = match &result {
        Err(EditError::Write(error)) => Some((error.stage, error.file.clone())),
        _ => None,
    };
    let kind = result.map_err(WriteError::from);
    std::fs::set_permissions(&sidecar, writable).unwrap();

    assert_eq!(failed, Some((Stage::Precheck, sidecar.clone())), "{kind:?}");
    assert_eq!(kind, Err(WriteError::ReadOnly), "read-only sidecar");
    assert_eq!(
        read_rating(&mut et, &raw),
        Some(old),
        "the sidecar keeps the old rating"
    );
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// A JPEG that another program holds open for reading, sharing reading and writing but not
/// deleting (as Photo Mechanic did in the owner's check of T107, T108): the metadata is still
/// read, the editor's write is refused before writing, the error is `WriteError::Locked`, and the
/// file is unchanged. (Held open for writing as well, ExifTool cannot even read the file.)
#[test]
fn edits_to_a_jpeg_held_open_by_another_program_are_locked() {
    use std::os::windows::fs::OpenOptionsExt;
    /// `FILE_SHARE_READ | FILE_SHARE_WRITE` from `winnt.h`: no `FILE_SHARE_DELETE`.
    const SHARE_READ_WRITE: u32 = 0x1 | 0x2;

    let mut et = exiftool();
    let s = Scratch::new("locked");
    let file = s.jpeg();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_WRITE)
        .open(&file)
        .unwrap();
    let edits = [Edit::Set {
        property: "photoshop:City".to_string(),
        field: None,
        value: Value::Text("Umeå".to_string()),
    }];

    let result = et.write_edits_safely(
        &file,
        &edits,
        &EditOptions::default(),
        &NoImageCheck,
        &s.journal,
    );
    drop(held);

    match result {
        Err(error) => {
            let EditError::Write(write_error) = &error else {
                panic!("expected a write error, got {error}");
            };
            assert_eq!(write_error.stage, Stage::Precheck, "{write_error}");
            assert_eq!(WriteError::from(error), WriteError::Locked);
        }
        Ok(report) => panic!("expected Locked, the file was written: {report:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), SMALL);
    s.assert_clean();
    s.remove();
}

#[test]
#[cfg(windows)]
fn a_jpeg_rating_is_written_after_the_read_handle_is_released() {
    use std::os::windows::fs::OpenOptionsExt;
    const SHARE_READ_WRITE: u32 = 0x1 | 0x2;

    let mut et = exiftool();
    let s = Scratch::new("lock-released");
    let file = s.jpeg();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_WRITE)
        .open(&file)
        .unwrap();
    let release = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(300));
        drop(held);
    });

    let three_red = rating(Some(3), Some("Red"));
    let result = s.rate(&mut et, &file, &three_red);
    release.join().unwrap();

    assert_report(result, written(&file));
    assert_eq!(read_rating(&mut et, &file), Some(three_red));
    s.assert_clean();
    s.remove();
}

/// Keywords `sol` and `hav` in a JPEG; an `Entries` edit that adds `vinter` and removes `sol` is
/// applied to the file's own keywords: `hav` is kept and `vinter` appended (ADR 0017 U12d-Q1).
#[test]
fn keywords_are_added_to_a_jpeg_and_its_own_kept() {
    let mut et = exiftool();
    let s = Scratch::new("entries");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &["-XMP-dc:Subject=sol", "-XMP-dc:Subject=hav"],
    );
    assert_eq!(
        tag(&mut et, &file, "XMP-dc:Subject"),
        "sol, hav",
        "precondition"
    );
    let edits = [Edit::Entries {
        property: "dc:subject".to_string(),
        add: vec!["vinter".to_string()],
        remove: vec!["sol".to_string()],
    }];

    let result = et.write_edits_safely(
        &file,
        &edits,
        &EditOptions::default(),
        &NoImageCheck,
        &s.journal,
    );

    match result {
        Ok(report) => assert_eq!(report.report, written(&file)),
        Err(error) => panic!("expected the file to be written, got the error {error}"),
    }
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "hav, vinter");
    s.assert_clean();
    s.remove();
}

/// XMP keywords `sol`, `hav` and IIM Keywords `sol`, `is` without an IIM checksum: an `Open`
/// conflict on `dc:subject`. An `Entries` edit leaves it alone and the report names it once, both
/// when nothing is written and when another edit is (ADR 0017 U12d-Q6).
#[test]
fn an_open_keyword_conflict_is_left_alone_and_reported() {
    let mut et = exiftool();
    let s = Scratch::new("entries-conflict");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-dc:Subject=sol",
            "-XMP-dc:Subject=hav",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:Keywords=sol",
            "-IPTC:Keywords=is",
        ],
    );
    let before = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    let rules: Vec<_> = before
        .reconciled
        .metadata
        .conflicts()
        .iter()
        .map(|c| (c.property.as_str(), c.rule))
        .collect();
    assert_eq!(rules, [("dc:subject", ConflictRule::Open)], "precondition");
    let add_vinter = Edit::Entries {
        property: "dc:subject".to_string(),
        add: vec!["vinter".to_string()],
        remove: Vec::new(),
    };
    let kept = WriteNotice::ConflictKept {
        property: "dc:subject".to_string(),
    };

    // (a) Only the `Entries`: nothing is written, the conflict is still named.
    let bytes = std::fs::read(&file).unwrap();
    match et.write_edits_safely(
        &file,
        std::slice::from_ref(&add_vinter),
        &EditOptions::default(),
        &NoImageCheck,
        &s.journal,
    ) {
        Ok(report) => {
            assert_eq!(report.report, WriteReport::Unchanged);
            assert_eq!(report.notices, std::slice::from_ref(&kept));
        }
        Err(error) => panic!("expected Unchanged, got the error {error}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "sol, hav");
    assert_eq!(tag(&mut et, &file, "IPTC:Keywords"), "sol, is");

    // (b) With a Headline: written, the conflict named once, both keyword forms unchanged.
    let edits = [
        add_vinter,
        Edit::Set {
            property: "photoshop:Headline".to_string(),
            field: None,
            value: Value::Text("Rubrik".to_string()),
        },
    ];
    match et.write_edits_safely(
        &file,
        &edits,
        &EditOptions::default(),
        &NoImageCheck,
        &s.journal,
    ) {
        Ok(report) => {
            assert_eq!(report.report, written(&file));
            let named = report
                .notices
                .iter()
                .filter(|notice| **notice == kept)
                .count();
            assert_eq!(named, 1, "{:?}", report.notices);
        }
        Err(error) => panic!("expected the file to be written, got the error {error}"),
    }
    assert_eq!(tag(&mut et, &file, "XMP-photoshop:Headline"), "Rubrik");
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "sol, hav");
    assert_eq!(tag(&mut et, &file, "IPTC:Keywords"), "sol, is");
    s.assert_clean();
    s.remove();
}

/// Every DNG, JPEG and TIFF in `PW_TESTDATA`, copied to a temporary folder: 3 stars and Red are
/// written, the image data hash is unchanged and the rating is read back. Prints the result and
/// the time of each file (run with `--nocapture` to see it).
#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn every_real_dng_jpeg_and_tiff_is_rated_safely() {
    let Some(testdata) = std::env::var_os("PW_TESTDATA") else {
        panic!("PW_TESTDATA is not set; set it to the real camera test-data folder");
    };
    let testdata = PathBuf::from(testdata);
    let mut files: Vec<PathBuf> = std::fs::read_dir(&testdata)
        .unwrap_or_else(|e| panic!("cannot read PW_TESTDATA {}: {e}", testdata.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path.extension().is_some_and(|e| {
                    ["dng", "jpg", "jpeg", "tif", "tiff"]
                        .iter()
                        .any(|ext| e.eq_ignore_ascii_case(ext))
                })
        })
        .collect();
    files.sort();
    assert!(
        !files.is_empty(),
        "no DNG, JPEG or TIFF in PW_TESTDATA {}",
        testdata.display()
    );

    let three_red = rating(Some(3), Some("Red"));
    let mut et = exiftool();
    let s = Scratch::new("real");
    let mut failures = Vec::new();
    for source in &files {
        let name = source.file_name().unwrap().to_string_lossy().into_owned();
        let file = s.dir.join(&name);
        std::fs::copy(source, &file).unwrap();
        let before = et.snapshot(&file).unwrap();

        let started = Instant::now();
        let result = s.rate(&mut et, &file, &three_red);
        let elapsed = started.elapsed();
        let outcome = match &result {
            Ok(WriteReport::Written { target }) if *target == file => {
                let after = et.snapshot(&file).unwrap();
                if after.image_data_hash != before.image_data_hash {
                    Err("the image data hash changed".to_string())
                } else {
                    match read_rating(&mut et, &file) {
                        Some(read) if read == three_red => Ok(()),
                        other => Err(format!("read back as {other:?}")),
                    }
                }
            }
            other => Err(format!("{other:?}")),
        };
        println!(
            "{name}: {} bytes, {} ms; {}",
            before.size,
            elapsed.as_millis(),
            match &outcome {
                Ok(()) => "written, hash unchanged, rating read back".to_string(),
                Err(e) => e.clone(),
            }
        );
        if let Err(e) = outcome {
            failures.push(format!("{name}: {e}"));
        }
        std::fs::remove_file(&file).unwrap();
    }
    s.assert_clean();
    s.remove();
    assert!(failures.is_empty(), "{failures:#?}");
}
