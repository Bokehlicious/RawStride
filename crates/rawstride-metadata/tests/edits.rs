//! Integration tests of the editor's edits written through the write plan and the safe write, with
//! the write notices (ADR 0007 I10d, T97), against a real ExifTool: `exiftool` on PATH, or
//! `PW_EXIFTOOL_PL=/path/to/exiftool` (run through `perl`).
//!
//! The files are the small JPEG of `rawstride-thumbcache`'s fixture and a fake RAW (`TN0001.ARW` with a
//! few bytes, as in `tests/edit.rs`), each in its own temporary folder, with a temporary journal
//! folder and `NoImageCheck`. These tests need ExifTool and fail with an explanation when it is
//! missing, instead of returning early and being counted as passed (docs/TESTING.md §4.5). The
//! safe write uses Windows file operations, so the file is built on Windows only.
#![cfg(windows)]

use std::cell::Cell;
use std::path::{Path, PathBuf};

use rawstride_metadata::edit::{
    Edit, EditError, EditOptions, EditReport, PositionEdit, apply_edits,
};
use rawstride_metadata::iim::Fallback;
use rawstride_metadata::journal::Journal;
use rawstride_metadata::reconcile::{FileKind, IimDigest};
use rawstride_metadata::safe_write::{ImageCheck, NoImageCheck, WriteReport};
use rawstride_metadata::value::{ConflictRule, LangAlt, PositionSource, StructValue, Value};
use rawstride_metadata::variables::VariableError;
use rawstride_metadata::verify::verify_copy;
use rawstride_metadata::write_plan::{WriteNotice, WriteSettings, plan};
use rawstride_metadata::{
    ExifTool, ImagePosition, ImageTime, ImageZone, PositionOrigin, RatingChange, TimeAndPosition,
};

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
        "rawstride-metadata-edits-{name}-{}",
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

    /// Writes `edits` with the default options and `NoImageCheck`.
    fn edit(
        &self,
        et: &mut ExifTool,
        image: &Path,
        edits: &[Edit],
    ) -> Result<EditReport, EditError> {
        et.write_edits_safely(
            image,
            edits,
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

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

fn x_default(text: &str) -> Value {
    Value::LangAlt(LangAlt::from_entries(vec![(
        "x-default".to_string(),
        text.to_string(),
    )]))
}

fn set(property: &str, value: Value) -> Edit {
    Edit::Set {
        property: property.to_string(),
        field: None,
        value,
    }
}

fn clear(property: &str) -> Edit {
    Edit::Clear {
        property: property.to_string(),
        field: None,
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

/// The value `read_metadata` gives for `property` of `image`.
fn read_value(et: &mut ExifTool, image: &Path, property: &str) -> Option<Value> {
    et.read_metadata(image, Fallback::Windows1252)
        .unwrap()
        .reconciled
        .metadata
        .get(property)
        .map(|stored| stored.value.clone())
}

/// Fails the test unless `result` is an edit report with `report` and `notices`.
fn assert_edit(
    result: Result<EditReport, EditError>,
    report: WriteReport,
    notices: &[WriteNotice],
) {
    match result {
        Ok(got) => assert_eq!(
            got,
            EditReport {
                report,
                notices: notices.to_vec(),
            }
        ),
        Err(error) => panic!("expected {report:?}, got the error {error}"),
    }
}

fn written(target: &Path) -> WriteReport {
    WriteReport::Written {
        target: target.to_path_buf(),
    }
}

/// Headline and City set on a JPEG: written and read back with `read_metadata`; the same edits
/// again are unchanged and write nothing.
#[test]
fn headline_and_city_are_written_and_the_same_again_is_unchanged() {
    let mut et = exiftool();
    let s = Scratch::new("headline");
    let file = s.jpeg();
    let edits = [
        set("photoshop:Headline", text("Rubrik")),
        set("photoshop:City", text("Göteborg")),
    ];

    assert_edit(s.edit(&mut et, &file, &edits), written(&file), &[]);
    assert_eq!(
        read_value(&mut et, &file, "photoshop:Headline"),
        Some(text("Rubrik"))
    );
    assert_eq!(
        read_value(&mut et, &file, "photoshop:City"),
        Some(text("Göteborg"))
    );
    let bytes = std::fs::read(&file).unwrap();

    assert_edit(s.edit(&mut et, &file, &edits), WriteReport::Unchanged, &[]);
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    s.assert_clean();
    s.remove();
}

/// The XMP packet of `file` as ExifTool gives it (`-b -XMP`). The packet does not end with a line
/// break, so `-echo3` prints a line after it; otherwise ExifTool's `{ready}` marker would follow on
/// the same line and `execute` would wait for it forever.
fn xmp_packet(et: &mut ExifTool, file: &Path) -> String {
    et.execute(&[
        "-b".to_string(),
        "-XMP".to_string(),
        "-echo3".to_string(),
        "--end of XMP--".to_string(),
        file.to_string_lossy().into_owned(),
    ])
    .unwrap()
}

/// The choice lists' values through ExifTool (T128, point 8): a PLUS edit holds the code alone,
/// ExifTool adds the vocabulary's prefix once and removes it on read; Digital Source Type is the
/// full URI, stored once and read back unchanged.
#[test]
fn a_plus_code_and_a_digital_source_type_uri_are_stored_once_and_read_back() {
    const PLUS_PREFIX: &str = "http://ns.useplus.org/ldf/vocab/";
    const DIGITAL_CAPTURE: &str = "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture";
    let mut et = exiftool();
    let s = Scratch::new("plus-codes");
    let file = s.jpeg();
    let edits = [
        set("plus:ModelReleaseStatus", text("MR-UMR")),
        set("Iptc4xmpExt:DigitalSourceType", text(DIGITAL_CAPTURE)),
    ];

    assert_edit(s.edit(&mut et, &file, &edits), written(&file), &[]);
    let xmp = xmp_packet(&mut et, &file);
    assert_eq!(
        xmp.matches(&format!("{PLUS_PREFIX}MR-UMR")).count(),
        1,
        "{xmp}"
    );
    assert!(
        !xmp.contains(&format!("{PLUS_PREFIX}{PLUS_PREFIX}")),
        "the PLUS prefix twice: {xmp}"
    );
    assert_eq!(xmp.matches(DIGITAL_CAPTURE).count(), 1, "{xmp}");
    assert!(
        !xmp.contains("digitalsourcetype/http://"),
        "the Digital Source Type prefix twice: {xmp}"
    );
    assert_eq!(
        read_value(&mut et, &file, "plus:ModelReleaseStatus"),
        Some(text("MR-UMR"))
    );
    assert_eq!(
        read_value(&mut et, &file, "Iptc4xmpExt:DigitalSourceType"),
        Some(text(DIGITAL_CAPTURE))
    );
    s.assert_clean();
    s.remove();
}

/// A JPEG with IIM City and a matching checksum: a City of 40 bytes is written with the notice
/// that IIM was cut to 32 bytes (§5.2); XMP holds all 40.
#[test]
fn a_long_city_is_cut_in_iim_with_a_notice() {
    let mut et = exiftool();
    let s = Scratch::new("truncated");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-photoshop:City=Lund",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Lund",
            "-IPTCDigest=new",
        ],
    );
    let before = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(before.state.digest, IimDigest::Matches, "precondition");
    let long = "0123456789012345678901234567890123456789";
    assert_eq!(long.len(), 40);

    assert_edit(
        s.edit(&mut et, &file, &[set("photoshop:City", text(long))]),
        written(&file),
        &[WriteNotice::Truncated {
            property: "photoshop:City".to_string(),
        }],
    );
    assert_eq!(tag(&mut et, &file, "XMP-photoshop:City"), long);
    assert_eq!(tag(&mut et, &file, "IPTC:City"), &long[..32]);
    let after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(after.state.digest, IimDigest::Matches);
    s.assert_clean();
    s.remove();
}

/// A JPEG with City in IIM and another City in XMP and no checksum is an `Open` conflict (Q1):
/// setting the XMP value again decides it, both forms are written and no conflict is left.
#[test]
fn choosing_the_shown_value_decides_an_open_conflict() {
    let mut et = exiftool();
    let s = Scratch::new("open");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-photoshop:City=Lund",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Malmö",
        ],
    );
    let before = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(before.state.digest, IimDigest::Missing, "precondition");
    assert!(
        before
            .reconciled
            .metadata
            .conflicts()
            .iter()
            .any(|conflict| conflict.property == "photoshop:City"
                && conflict.rule == ConflictRule::Open),
        "precondition: {:?}",
        before.reconciled.metadata.conflicts()
    );
    assert_eq!(
        before
            .reconciled
            .metadata
            .get("photoshop:City")
            .map(|stored| stored.value.clone()),
        Some(text("Lund")),
        "precondition"
    );

    assert_edit(
        s.edit(&mut et, &file, &[set("photoshop:City", text("Lund"))]),
        written(&file),
        &[],
    );
    assert_eq!(tag(&mut et, &file, "XMP-photoshop:City"), "Lund");
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "Lund");
    let after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert!(
        after.reconciled.metadata.conflicts().is_empty(),
        "{:?}",
        after.reconciled.metadata.conflicts()
    );
    s.assert_clean();
    s.remove();
}

/// Clearing the Copyright Notice of a JPEG that also has `IFD0:Copyright` removes it from XMP and
/// Exif (§8: every representation; an edit may clear it, unlike a template).
#[test]
fn clearing_the_copyright_notice_removes_it_from_xmp_and_exif() {
    let mut et = exiftool();
    let s = Scratch::new("rights");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &["-XMP-dc:Rights=© Fotograf", "-IFD0:Copyright=© Fotograf"],
    );
    assert_eq!(
        read_value(&mut et, &file, "dc:rights"),
        Some(x_default("© Fotograf")),
        "precondition"
    );

    assert_edit(
        s.edit(&mut et, &file, &[clear("dc:rights")]),
        written(&file),
        &[],
    );
    assert_eq!(tag(&mut et, &file, "XMP-dc:Rights"), "-");
    assert_eq!(tag(&mut et, &file, "IFD0:Copyright"), "-");
    assert_eq!(read_value(&mut et, &file, "dc:rights"), None);
    s.assert_clean();
    s.remove();
}

/// Clear of City on a JPEG with IIM removes it from XMP and from IIM (moved from
/// `tests/template.rs`, where a template's Clear did it, T296).
///
/// The file also has a keyword in XMP, so XMP is not empty after the Clear. With City as the only
/// XMP value the write plan (T83) writes no new `IPTCDigest`, the old one is left out of date and
/// the check of the copy refuses it ("IPTCDigest is not current"); that is reported to the owner
/// separately (owner's choice, 2026-11-12, during T88).
#[test]
fn clear_removes_city_from_xmp_and_iim() {
    let mut et = exiftool();
    let s = Scratch::new("clear");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-photoshop:City=Göteborg",
            "-XMP-dc:Subject=hamn",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Göteborg",
            "-IPTCDigest=new",
        ],
    );
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "Göteborg", "precondition");

    assert_edit(
        s.edit(&mut et, &file, &[clear("photoshop:City")]),
        written(&file),
        &[],
    );

    assert_eq!(tag(&mut et, &file, "XMP-photoshop:City"), "-");
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "-");
    let after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(read_value(&mut et, &file, "photoshop:City"), None);
    assert_eq!(
        read_value(&mut et, &file, "dc:subject"),
        Some(list(&["hamn"]))
    );
    assert_eq!(after.state.digest, IimDigest::Matches);
    assert!(
        !after
            .state
            .iim_values
            .iter()
            .any(|(xmp_id, _)| xmp_id == "photoshop:City"),
        "{:?}",
        after.state.iim_values
    );
    s.assert_clean();
    s.remove();
}

/// Clear of City on a JPEG with IIM and a checksum where City is the only XMP value (no keyword):
/// no XMP is left, but the write plan writes a new `IPTCDigest` because the file has a stored one
/// (T93), so the copy check accepts it and the checksum is current (§5.2, §12). Moved from
/// `tests/template.rs` (T296).
#[test]
fn clear_of_the_only_xmp_value_keeps_the_checksum_current() {
    let mut et = exiftool();
    let s = Scratch::new("clear-only");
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
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "Göteborg", "precondition");
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "-", "precondition");

    assert_edit(
        s.edit(&mut et, &file, &[clear("photoshop:City")]),
        written(&file),
        &[],
    );

    assert_eq!(tag(&mut et, &file, "XMP-photoshop:City"), "-");
    assert_eq!(tag(&mut et, &file, "IPTC:City"), "-");
    let stored = tag(&mut et, &file, "Photoshop:IPTCDigest");
    assert_ne!(stored, "-");
    assert_eq!(stored, tag(&mut et, &file, "CurrentIPTCDigest"));
    let after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(read_value(&mut et, &file, "photoshop:City"), None);
    assert_eq!(after.state.digest, IimDigest::Matches);
    assert!(
        !after
            .state
            .iim_values
            .iter()
            .any(|(xmp_id, _)| xmp_id == "photoshop:City"),
        "{:?}",
        after.state.iim_values
    );
    s.assert_clean();
    s.remove();
}

/// A Title on the fake RAW: only the sidecar is written; the RAW's bytes are unchanged (§4.2).
#[test]
fn a_title_on_a_raw_writes_only_the_sidecar() {
    let mut et = exiftool();
    let s = Scratch::new("raw");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");

    assert_edit(
        s.edit(&mut et, &raw, &[set("dc:title", x_default("Titel"))]),
        written(&sidecar),
        &[],
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-dc:Title"), "Titel");
    assert_eq!(
        read_value(&mut et, &raw, "dc:title"),
        Some(x_default("Titel"))
    );
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// ExifTool's JSON output (`-j` and `tags`) for `file`, less the `SourceFile` key, so the same
/// output of a file before and after a write can be compared.
fn json_without_source_file(et: &mut ExifTool, file: &Path, tags: &[&str]) -> serde_json::Value {
    let mut args = vec!["-j".to_string()];
    args.extend(tags.iter().map(|tag| tag.to_string()));
    args.push(file.to_string_lossy().into_owned());
    let out = et.execute(&args).unwrap();
    let mut json: serde_json::Value = match serde_json::from_str(&out) {
        Ok(json) => json,
        Err(e) => panic!("ExifTool's -j output is not JSON ({e}): {out}"),
    };
    let objects = json.as_array_mut().unwrap();
    assert_eq!(objects.len(), 1, "{out}");
    let object = objects[0].as_object_mut().unwrap();
    assert!(object.remove("SourceFile").is_some(), "{out}");
    serde_json::Value::Object(object.clone())
}

fn list(entries: &[&str]) -> Value {
    Value::List(entries.iter().map(|entry| entry.to_string()).collect())
}

/// Hierarchical keywords in a JPEG (`lr:hierarchicalSubject` and an `mwg-kw:KeywordInfo` structure of
/// three levels) are kept unchanged when the flat keywords (`dc:subject`) are edited: ADR 0007 §12,
/// §8 (MWG §5.10 "MUST preserve all nested information").
#[test]
fn hierarchical_keywords_in_a_jpeg_are_kept_when_the_keywords_are_edited() {
    const HIERARCHY: &[&str] = &["-struct", "-XMP-lr:all", "-XMP-mwg-kw:all"];
    let mut et = exiftool();
    let s = Scratch::new("hierarchical-jpeg");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-dc:Subject=Göteborg",
            "-XMP-dc:Subject=Fåglar",
            "-XMP-lr:HierarchicalSubject=Platser|Sverige|Göteborg",
            "-XMP-lr:HierarchicalSubject=Djur|Fåglar",
            "-XMP-mwg-kw:KeywordInfo={Hierarchy=[{Keyword=Platser,Children=[{Keyword=Sverige,\
             Children=[{Keyword=Göteborg}]}]}]}",
        ],
    );
    let before = json_without_source_file(&mut et, &file, HIERARCHY);
    let text_before = before.to_string();
    assert!(
        text_before.contains("Platser|Sverige|Göteborg") && text_before.contains("Djur|Fåglar"),
        "precondition: {before}"
    );
    assert!(
        text_before.contains("\"Keyword\":\"Göteborg\""),
        "precondition: {before}"
    );

    assert_edit(
        s.edit(
            &mut et,
            &file,
            &[set("dc:subject", list(&["Göteborg", "Fåglar", "Hamn"]))],
        ),
        written(&file),
        &[],
    );
    assert_eq!(
        read_value(&mut et, &file, "dc:subject"),
        Some(list(&["Göteborg", "Fåglar", "Hamn"]))
    );
    assert_eq!(json_without_source_file(&mut et, &file, HIERARCHY), before);
    s.assert_clean();
    s.remove();
}

fn changed_list(property: &str, read: &[&str], wanted: &[&str]) -> Edit {
    Edit::ChangedList {
        property: property.to_string(),
        read: read.iter().map(|entry| entry.to_string()).collect(),
        wanted: wanted.iter().map(|entry| entry.to_string()).collect(),
    }
}

/// A JPEG and a RAW, each in a folder of its own under `name`, with the target of its metadata.
fn jpeg_and_raw(name: &str) -> [(Scratch, PathBuf, PathBuf); 2] {
    let jpeg = Scratch::new(&format!("{name}-jpeg"));
    let file = jpeg.jpeg();
    let raw = Scratch::new(&format!("{name}-raw"));
    let image = raw.raw();
    let sidecar = raw.dir.join("TN0001.xmp");
    [(jpeg, file.clone(), file), (raw, image, sidecar)]
}

/// Keywords and a creator that another program added after the read are kept beside what the user
/// changed, and what it removed does not come back (T711, U12d-Q11).
#[test]
fn a_changed_list_keeps_the_entries_another_program_added_after_the_read() {
    let mut et = exiftool();
    for (s, image, target) in jpeg_and_raw("list-kept") {
        write(
            &mut et,
            &target,
            &[
                "-XMP-dc:Subject=sol",
                "-XMP-dc:Subject=hav",
                "-XMP-dc:Creator=Anna",
            ],
        );
        let Some(Value::List(read)) = read_value(&mut et, &image, "dc:subject") else {
            panic!("precondition: a list of keywords");
        };
        // The other program: "hav" removed, "skog" added, Anna's name changed.
        write(
            &mut et,
            &target,
            &[
                "-XMP-dc:Subject=sol",
                "-XMP-dc:Subject=skog",
                "-XMP-dc:Creator=Anna Berg",
            ],
        );
        let read: Vec<&str> = read.iter().map(String::as_str).collect();
        let edits = [
            changed_list("dc:subject", &read, &["sol", "hav", "is"]),
            changed_list("dc:creator", &["Anna"], &["Anna Ek"]),
        ];
        assert_edit(s.edit(&mut et, &image, &edits), written(&target), &[]);
        assert_eq!(
            read_value(&mut et, &image, "dc:subject"),
            Some(list(&["sol", "skog", "is"])),
            "{}",
            image.display()
        );
        assert_eq!(
            read_value(&mut et, &image, "dc:creator"),
            Some(list(&["Anna Berg", "Anna Ek"]))
        );
        s.assert_clean();
        s.remove();
    }
}

/// While nobody else has changed the file, the write of a changed or an emptied list gives the
/// same bytes as the `Set` or `Clear` did, with and without IIM, also from no value (T711).
#[test]
fn a_changed_list_of_an_unchanged_file_is_written_as_a_set_or_a_clear() {
    let mut et = exiftool();
    let xmp = ["-XMP-dc:Subject=Lund, Sweden", "-XMP-dc:Subject=hav"];
    let both = [
        "-XMP-dc:Subject=Lund, Sweden",
        "-XMP-dc:Subject=hav",
        "-IPTC:CodedCharacterSet=UTF8",
        "-IPTC:Keywords=Lund, Sweden",
        "-IPTC:Keywords=hav",
    ];
    let filled = &["Lund, Sweden", "hav"][..];
    for (s, image, target) in jpeg_and_raw("list-bytes") {
        for (tags, read) in [(&xmp[..], filled), (&both, filled), (&[], &[])] {
            if tags.len() > 2 && image != target {
                continue; // A sidecar has no IIM.
            }
            for wanted in [&["hav", "Lund", "Sweden", "is"][..], &[]] {
                let as_today = if wanted.is_empty() {
                    clear("dc:subject")
                } else {
                    set("dc:subject", list(wanted))
                };
                let what = format!("{} {tags:?} {wanted:?}", image.display());
                // The same start for both: made once and put back.
                let _ = std::fs::remove_file(&target);
                if image == target {
                    s.jpeg();
                }
                if !tags.is_empty() {
                    write(&mut et, &target, tags);
                }
                let start = std::fs::read(&target).ok();
                let first = s.edit(&mut et, &image, &[as_today]).unwrap();
                let expected = std::fs::read(&target).ok();
                match &start {
                    Some(bytes) => std::fs::write(&target, bytes).unwrap(),
                    None => {
                        let _ = std::fs::remove_file(&target);
                    }
                }
                let edits = [changed_list("dc:subject", read, wanted)];
                let second = s.edit(&mut et, &image, &edits).unwrap();
                assert_eq!(second, first, "{what}");
                assert!(std::fs::read(&target).ok() == expected, "{what}");
                assert_eq!(
                    first.report == WriteReport::Unchanged,
                    read.is_empty() && wanted.is_empty(),
                    "{what}"
                );
            }
        }
        s.assert_clean();
        s.remove();
    }
}

/// A program that knows only IIM has added a keyword after the read. Without a checksum that is an
/// open conflict, although the value is still the one read: nothing is written and it is told
/// (U12d-Q12). With one, IIM is the newer and its keyword is kept (T711).
#[test]
fn a_keyword_added_only_in_iim_after_the_read_is_not_lost() {
    let mut et = exiftool();
    let s = Scratch::new("list-iim");
    let file = s.jpeg();
    let start = [
        "-XMP-dc:Subject=sol",
        "-IPTC:CodedCharacterSet=UTF8",
        "-IPTC:Keywords=sol",
    ];
    let edits = [changed_list("dc:subject", &["sol"], &["sol", "is"])];

    write(&mut et, &file, &start);
    assert_eq!(
        read_value(&mut et, &file, "dc:subject"),
        Some(list(&["sol"]))
    );
    write(&mut et, &file, &["-IPTC:Keywords+=skog"]);
    let before = std::fs::read(&file).unwrap();
    let kept = WriteNotice::ConflictKept {
        property: "dc:subject".to_string(),
    };
    assert_edit(
        s.edit(&mut et, &file, &edits),
        WriteReport::Unchanged,
        std::slice::from_ref(&kept),
    );
    assert_eq!(std::fs::read(&file).unwrap(), before);

    // Beside another edit, which is written: told once, both sides as they were.
    let beside = [set("photoshop:Headline", text("Rubrik")), edits[0].clone()];
    let report = s.edit(&mut et, &file, &beside).unwrap();
    assert_eq!(report.report, written(&file));
    assert_eq!(
        report.notices.iter().filter(|n| **n == kept).count(),
        1,
        "{:?}",
        report.notices
    );
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "sol");
    assert_eq!(tag(&mut et, &file, "IPTC:Keywords"), "sol, skog");

    // With a checksum.
    s.jpeg();
    write(&mut et, &file, &start);
    write(&mut et, &file, &["-IPTCDigest=new"]);
    write(&mut et, &file, &["-IPTC:Keywords+=skog"]);
    let read = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(read.state.digest, IimDigest::Differs, "precondition");
    assert_edit(s.edit(&mut et, &file, &edits), written(&file), &[]);
    assert_eq!(tag(&mut et, &file, "XMP-dc:Subject"), "sol, skog, is");
    assert_eq!(tag(&mut et, &file, "IPTC:Keywords"), "sol, skog, is");
    s.assert_clean();
    s.remove();
}

/// Another program that saves `text` as the sidecar once, after the write has read its values.
struct SavesOnce {
    sidecar: PathBuf,
    text: String,
    attempts: Cell<usize>,
}

impl ImageCheck for SavesOnce {
    fn release(&self, _image: &Path) {
        self.attempts.set(self.attempts.get() + 1);
        if self.attempts.get() == 1 {
            std::fs::write(&self.sidecar, &self.text).unwrap();
        }
    }

    fn release_for_move(&self, _image: &Path) {}

    fn check_copy(&self, _: &Path, _: &Path, _: FileKind) -> Result<(), String> {
        Ok(())
    }
}

/// A keyword another program saves while the window's list is written is kept: the write starts
/// over, and the list is compared again with the new values (T708, T711). Without a sidecar at the
/// read, and with one from whose two keywords the user removes "hav".
#[test]
fn a_changed_list_written_from_a_new_start_keeps_the_other_programs_keyword() {
    let packet = |keywords: &[&str]| {
        let entries: String = keywords
            .iter()
            .map(|keyword| format!("<rdf:li>{keyword}</rdf:li>"))
            .collect();
        format!(
            "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\n\
             <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\n\
             <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/'>\n\
             <dc:subject><rdf:Bag>{entries}</rdf:Bag></dc:subject>\n\
             </rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n"
        )
    };
    let mut et = exiftool();
    let s = Scratch::new("list-new-start");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    for (read, wanted, theirs, expected) in [
        (&[][..], &["is"][..], &["skog"][..], &["skog", "is"][..]),
        (
            &["sol", "hav"],
            &["sol", "is"],
            &["sol", "hav", "skog"],
            &["sol", "skog", "is"],
        ),
    ] {
        let _ = std::fs::remove_file(&sidecar);
        if !read.is_empty() {
            std::fs::write(&sidecar, packet(read)).unwrap();
        }
        let other = SavesOnce {
            sidecar: sidecar.clone(),
            text: packet(theirs),
            attempts: Cell::new(0),
        };
        let result = et.write_edits_safely(
            &raw,
            &[changed_list("dc:subject", read, wanted)],
            &EditOptions::default(),
            &other,
            &s.journal,
        );
        assert_edit(result, written(&sidecar), &[]);
        assert_eq!(other.attempts.get(), 2, "the write starts over once");
        assert_eq!(
            read_value(&mut et, &raw, "dc:subject"),
            Some(list(expected))
        );
        s.assert_clean();
    }
    s.remove();
}

/// Removes `p0test4` from the keywords of `file` and adds `p0test6`, with an Entries edit.
fn rename_keyword(et: &mut ExifTool, s: &Scratch, file: &Path) {
    assert_edit(
        s.edit(
            et,
            file,
            &[Edit::Entries {
                property: "dc:subject".to_string(),
                add: vec!["p0test6".to_string()],
                remove: vec!["p0test4".to_string()],
            }],
        ),
        written(file),
        &[],
    );
    assert_eq!(
        read_value(et, file, "dc:subject"),
        Some(list(&["sjö", "p0test6"]))
    );
}

/// A flat `lr:hierarchicalSubject` (every entry without `|`, as another program writes the
/// keywords there) follows a renamed keyword, so the old one does not come back (§8, Q15).
#[test]
fn a_flat_hierarchical_subject_follows_a_renamed_keyword() {
    let mut et = exiftool();
    let s = Scratch::new("flat-hierarchy");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-dc:Subject=p0test4",
            "-XMP-dc:Subject=sjö",
            "-XMP-lr:HierarchicalSubject=p0test4",
            "-XMP-lr:HierarchicalSubject=sjö",
        ],
    );

    rename_keyword(&mut et, &s, &file);
    assert_eq!(
        tag(&mut et, &file, "XMP-lr:HierarchicalSubject"),
        "sjö, p0test6"
    );
    s.assert_clean();
    s.remove();
}

/// An `lr:hierarchicalSubject` with a nested entry is kept as it is when the keywords change
/// (§8, Q15).
#[test]
fn a_nested_hierarchical_subject_is_kept() {
    let mut et = exiftool();
    let s = Scratch::new("nested-hierarchy");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-dc:Subject=p0test4",
            "-XMP-dc:Subject=sjö",
            "-XMP-lr:HierarchicalSubject=natur|fåglar|fiskgjuse",
        ],
    );

    rename_keyword(&mut et, &s, &file);
    assert_eq!(
        tag(&mut et, &file, "XMP-lr:HierarchicalSubject"),
        "natur|fåglar|fiskgjuse"
    );
    s.assert_clean();
    s.remove();
}

/// The keywords never create an `lr:hierarchicalSubject` (§8, Q15).
#[test]
fn no_hierarchical_subject_is_created() {
    let mut et = exiftool();
    let s = Scratch::new("no-hierarchy");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &["-XMP-dc:Subject=p0test4", "-XMP-dc:Subject=sjö"],
    );

    rename_keyword(&mut et, &s, &file);
    assert_eq!(tag(&mut et, &file, "XMP-lr:HierarchicalSubject"), "-");
    s.assert_clean();
    s.remove();
}

/// An XMP packet with Keywords and `lr:hierarchicalSubject`, each as the XML given for it.
fn xmp_keywords(keywords: &str, hierarchy: &str) -> String {
    xmp_with(&format!(
        "<dc:subject xmlns:dc='http://purl.org/dc/elements/1.1/'>{keywords}</dc:subject>\n\
         <lr:hierarchicalSubject xmlns:lr='http://ns.adobe.com/lightroom/1.0/'>{hierarchy}\
         </lr:hierarchicalSubject>"
    ))
}

/// A list as XML.
fn bag(entries: &[&str]) -> String {
    let entries: String = entries
        .iter()
        .map(|entry| format!("<rdf:li>{entry}</rdf:li>"))
        .collect();
    format!("<rdf:Bag>{entries}</rdf:Bag>")
}

/// Makes `xmp` the XMP of `target`: a sidecar, or a new copy of the small JPEG.
fn put_xmp(et: &mut ExifTool, s: &Scratch, target: &Path, xmp: &str) {
    if target
        .extension()
        .is_some_and(|extension| extension == "xmp")
    {
        std::fs::write(target, xmp).unwrap();
        return;
    }
    s.jpeg();
    let packet = s.dir.join("packet.txt");
    std::fs::write(&packet, xmp).unwrap();
    write(et, target, &[&format!("-XMP<={}", packet.display())]);
    std::fs::remove_file(&packet).unwrap();
}

/// The entries of a list as they are in the file; none without the property.
fn entries(et: &mut ExifTool, file: &Path, name: &str) -> Vec<String> {
    let json = json_without_source_file(et, file, &["-struct", &format!("-{name}")]);
    match json.as_object().unwrap().values().next() {
        Some(serde_json::Value::Array(entries)) => entries
            .iter()
            .map(|entry| entry.as_str().unwrap().to_string())
            .collect(),
        Some(serde_json::Value::String(entry)) => vec![entry.clone()],
        None => Vec::new(),
        other => panic!("{other:?}"),
    }
}

const HIERARCHY: &str = "XMP-lr:HierarchicalSubject";

fn entries_edit(add: &[&str], remove: &[&str]) -> Edit {
    let owned = |entries: &[&str]| entries.iter().map(|entry| entry.to_string()).collect();
    Edit::Entries {
        property: "dc:subject".to_string(),
        add: owned(add),
        remove: owned(remove),
    }
}

/// Writes each edit, checks both lists, and writes it again, which changes nothing.
fn assert_steps(
    et: &mut ExifTool,
    s: &Scratch,
    (image, target): (&Path, &Path),
    steps: &[(Edit, &[&str], &[&str])],
) {
    for (edit, keywords, hierarchy) in steps {
        let what = format!("{} {edit:?}", image.display());
        let report = s.edit(et, image, std::slice::from_ref(edit)).unwrap();
        assert_eq!(report.report, written(target), "{what}");
        assert_eq!(entries(et, target, "XMP-dc:Subject"), *keywords, "{what}");
        assert_eq!(entries(et, target, HIERARCHY), *hierarchy, "{what}");
        let bytes = std::fs::read(target).unwrap();
        let again = s.edit(et, image, std::slice::from_ref(edit)).unwrap();
        assert_eq!(again.report, WriteReport::Unchanged, "{what}");
        assert_eq!(std::fs::read(target).unwrap(), bytes, "{what}");
    }
}

/// An entry that another program saved only in a flat `lr:hierarchicalSubject` stays, after the
/// keywords, when a keyword is added, removed or renamed and when all are cleared; what the user
/// takes away is gone from both lists (§8, Q24, T716).
#[test]
fn an_entry_only_in_the_hierarchical_list_stays_when_the_keywords_are_written() {
    let mut et = exiftool();
    let steps: &[(Edit, &[&str], &[&str])] = &[
        (
            entries_edit(&["is"], &[]),
            &["sol", "hav", "is"],
            &["sol", "hav", "is", "älg"],
        ),
        (
            entries_edit(&[], &["hav"]),
            &["sol", "is"],
            &["sol", "is", "älg"],
        ),
        (
            entries_edit(&["måne"], &["sol"]),
            &["is", "måne"],
            &["is", "måne", "älg"],
        ),
        (clear("dc:subject"), &[], &["älg"]),
        (entries_edit(&["ny"], &[]), &["ny"], &["ny", "älg"]),
        // Added by the user it is a keyword, and goes from both lists when it is removed.
        (entries_edit(&["älg"], &[]), &["ny", "älg"], &["ny", "älg"]),
        (entries_edit(&[], &["älg"]), &["ny"], &["ny"]),
        (clear("dc:subject"), &[], &[]),
    ];
    for (s, image, target) in jpeg_and_raw("own-hierarchy") {
        for hierarchy in [
            bag(&["sol", "älg", "hav"]),
            bag(&["älg", "hav", "älg"]),
            bag(&["älg"]),
        ] {
            let xmp = xmp_keywords(&bag(&["sol", "hav"]), &hierarchy);
            put_xmp(&mut et, &s, &target, &xmp);
            assert_steps(&mut et, &s, (&image, &target), steps);
        }
        // Without Keywords, and with a line break in the entry.
        let xmp = xmp_with(&format!(
            "<lr:hierarchicalSubject xmlns:lr='http://ns.adobe.com/lightroom/1.0/'>{}\
             </lr:hierarchicalSubject>",
            bag(&["två\nrader \\n", "a, b"])
        ));
        put_xmp(&mut et, &s, &target, &xmp);
        assert_steps(
            &mut et,
            &s,
            (&image, &target),
            &[(
                entries_edit(&["a"], &[]),
                &["a"],
                &["a", "två\nrader \\n", "a, b"],
            )],
        );
        s.assert_clean();
        s.remove();
    }
}

/// A flat `lr:hierarchicalSubject` that is one text, not a list, is read as one entry, and a copy
/// made by the plan that keeps it passes the check of the copy (T716). Not through the safe write:
/// it refuses the file, since ExifTool warns about the kind of list at any write of the property.
#[test]
fn an_own_entry_stored_as_one_text_passes_the_check_of_the_copy() {
    let mut et = exiftool();
    for (s, image, target) in jpeg_and_raw("own-hierarchy-text") {
        put_xmp(&mut et, &s, &target, &xmp_keywords(&bag(&["sol"]), "älg"));
        for (edit, hierarchy) in [
            (entries_edit(&["is"], &[]), &["sol", "is", "älg"][..]),
            (clear("dc:subject"), &["älg"]),
        ] {
            let read = et.read_metadata(&image, Fallback::Windows1252).unwrap();
            assert_eq!(read.state.xmp_present.own_hierarchical_entries, ["älg"]);
            let mut metadata = read.reconciled.metadata;
            apply_edits(&mut metadata, &[edit]).unwrap();
            let plan = plan(&metadata, &read.state, WriteSettings::default()).unwrap();

            let extension = target.extension().unwrap().to_str().unwrap();
            let copy = s.dir.join(format!("copy.{extension}"));
            let mut args: Vec<String> = plan.options.iter().chain(&plan.args).cloned().collect();
            args.push("-o".to_string());
            args.extend([&copy, &target].map(|file| file.to_string_lossy().into_owned()));
            let answer = et.execute(&args).unwrap();
            assert!(answer.contains("1 image files created"), "{answer}");
            assert_eq!(entries(&mut et, &copy, HIERARCHY), hierarchy);
            let original = et.snapshot(&target).unwrap();
            let written = et.snapshot(&copy).unwrap();
            assert_eq!(verify_copy(&original, &written, &plan), Ok(()));
            std::fs::remove_file(&copy).unwrap();
        }
        s.assert_clean();
        s.remove();
    }
}

/// A list with an empty entry keeps the others when it is written, in XMP and IIM: with an empty
/// argument ExifTool would drop those before it. The empty ones go (§8, Q24, T716).
#[test]
fn the_entries_before_an_empty_one_are_not_lost() {
    let mut et = exiftool();
    for (s, image, target) in jpeg_and_raw("empty-entry") {
        for empty in ["", " ", "   "] {
            let with_empty = bag(&["a", empty, "b"]);
            let xmp = xmp_keywords(&with_empty, &bag(&["a", empty, "x", "b"]));
            put_xmp(&mut et, &s, &target, &xmp);
            assert_eq!(
                entries(&mut et, &target, "XMP-dc:Subject"),
                ["a", empty, "b"],
                "precondition"
            );
            assert_steps(
                &mut et,
                &s,
                (&image, &target),
                &[(
                    entries_edit(&["c"], &[]),
                    &["a", "b", "c"],
                    &["a", "b", "c", "x"],
                )],
            );

            if image != target {
                continue;
            }
            put_xmp(&mut et, &s, &target, &xmp);
            write(
                &mut et,
                &target,
                &["-IPTC:CodedCharacterSet=UTF8", "-IPTC:City=Lund"],
            );
            let edits = [entries_edit(&["c"], &[])];
            assert_edit(s.edit(&mut et, &image, &edits), written(&target), &[]);
            for name in ["XMP-dc:Subject", "IPTC:Keywords"] {
                assert_eq!(entries(&mut et, &target, name), ["a", "b", "c"], "{name}");
            }
            assert_eq!(entries(&mut et, &target, HIERARCHY), ["a", "b", "c", "x"]);
        }
        s.assert_clean();
        s.remove();
    }
}

/// Keywords that a write of another field brings in line from IIM: those of both forms are the
/// file's, also the full text of one that IIM holds cut to 64 bytes, and only what neither has
/// stays in the hierarchical list (T716).
#[test]
fn keywords_from_iim_leave_only_the_hierarchys_own_entries() {
    let mut et = exiftool();
    let s = Scratch::new("own-hierarchy-iim");
    let file = s.jpeg();
    let full = format!("{} och mer", "k".repeat(64));
    let cut = "k".repeat(64);
    for xmp in [None, Some("-XMP-dc:Subject=gammal")] {
        s.jpeg();
        let hierarchy = ["gammal", &full, "älg"].map(|entry| format!("-{HIERARCHY}={entry}"));
        let iim = format!("-IPTC:Keywords={cut}");
        let mut tags = vec!["-IPTC:CodedCharacterSet=UTF8", "-IPTC:Keywords=sol", &iim];
        tags.extend(hierarchy.iter().map(String::as_str));
        write(&mut et, &file, &tags);
        if let Some(xmp) = xmp {
            // A checksum of other IIM: IIM is the newer.
            write(&mut et, &file, &[xmp, "-IPTCDigest=new"]);
            write(&mut et, &file, &[&iim, "-IPTC:Keywords=is"]);
        }
        let headline = [set("photoshop:Headline", text("Rubrik"))];
        assert_edit(s.edit(&mut et, &file, &headline), written(&file), &[]);
        let expected: &[&str] = match xmp {
            // Nothing shows that "gammal" was a keyword.
            None => &["sol", &cut, "gammal", "älg"],
            Some(_) => &[&cut, "is", "älg"],
        };
        assert_eq!(entries(&mut et, &file, HIERARCHY), expected);
        s.assert_clean();
    }
    s.remove();
}

/// The camera's keywords inside a RAW, which a new list in the sidecar replaces, are not the
/// hierarchical list's own (T716).
#[test]
fn the_cameras_keywords_are_not_the_hierarchys_own() {
    let mut et = exiftool();
    let s = Scratch::new("own-hierarchy-camera");
    let jpeg = s.jpeg();
    write(&mut et, &jpeg, &["-XMP-dc:Subject=kamera"]);
    let raw = s.dir.join("TN0001.ARW");
    std::fs::rename(&jpeg, &raw).unwrap();
    let sidecar = s.dir.join("TN0001.xmp");
    let tags = ["kamera", "älg"].map(|entry| format!("-{HIERARCHY}={entry}"));
    write(&mut et, &sidecar, &tags.each_ref().map(String::as_str));
    assert_eq!(
        read_value(&mut et, &raw, "dc:subject"),
        Some(list(&["kamera"])),
        "precondition"
    );
    assert_steps(
        &mut et,
        &s,
        (&raw, &sidecar),
        &[(entries_edit(&["is"], &["kamera"]), &["is"], &["is", "älg"])],
    );
    s.assert_clean();
    s.remove();
}

/// The hierarchical list another program saves while the keywords are written keeps its own
/// entries: the write that starts over reads them again (T708, T716).
#[test]
fn a_write_that_starts_over_keeps_the_new_own_entries() {
    let mut et = exiftool();
    let s = Scratch::new("own-hierarchy-new-start");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    std::fs::write(
        &sidecar,
        xmp_keywords(&bag(&["sol"]), &bag(&["sol", "älg"])),
    )
    .unwrap();
    let other = SavesOnce {
        sidecar: sidecar.clone(),
        text: xmp_keywords(&bag(&["sol", "skog"]), &bag(&["skog", "lo", "sol"])),
        attempts: Cell::new(0),
    };
    let result = et.write_edits_safely(
        &raw,
        &[entries_edit(&["is"], &["sol"])],
        &EditOptions::default(),
        &other,
        &s.journal,
    );
    assert_edit(result, written(&sidecar), &[]);
    assert_eq!(other.attempts.get(), 2, "the write starts over once");
    assert_eq!(entries(&mut et, &sidecar, "XMP-dc:Subject"), ["skog", "is"]);
    assert_eq!(entries(&mut et, &sidecar, HIERARCHY), ["skog", "is", "lo"]);
    s.assert_clean();
    s.remove();
}

/// Hierarchical keywords (`lr:hierarchicalSubject`) in a RAW's sidecar are kept unchanged when
/// another field (the Title) is edited; the RAW's bytes are unchanged: ADR 0007 §12, §8.
#[test]
fn hierarchical_keywords_in_a_sidecar_are_kept_when_the_title_is_edited() {
    const HIERARCHY: &[&str] = &["-struct", "-XMP-lr:all"];
    let mut et = exiftool();
    let s = Scratch::new("hierarchical-sidecar");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    write(
        &mut et,
        &sidecar,
        &[
            "-XMP-dc:Subject=Göteborg",
            "-XMP-dc:Subject=Fåglar",
            "-XMP-lr:HierarchicalSubject=Platser|Sverige|Göteborg",
            "-XMP-lr:HierarchicalSubject=Djur|Fåglar",
        ],
    );
    let before = json_without_source_file(&mut et, &sidecar, HIERARCHY);
    let text_before = before.to_string();
    assert!(
        text_before.contains("Platser|Sverige|Göteborg") && text_before.contains("Djur|Fåglar"),
        "precondition: {before}"
    );

    assert_edit(
        s.edit(&mut et, &raw, &[set("dc:title", x_default("Titel"))]),
        written(&sidecar),
        &[],
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-dc:Title"), "Titel");
    assert_eq!(
        read_value(&mut et, &raw, "dc:title"),
        Some(x_default("Titel"))
    );
    assert_eq!(
        json_without_source_file(&mut et, &sidecar, HIERARCHY),
        before
    );
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// The deprecated IIM datasets Urgency, Category and Supplemental Categories, in both IIM and
/// XMP with a matching checksum, are kept unchanged when another field (the Headline) is edited and
/// both forms are written; the checksum still matches: ADR 0007 §12, §5.5.
#[test]
fn deprecated_iim_datasets_are_kept_when_the_headline_is_edited() {
    // `-G1 -a`: the IIM and XMP tags have the same names; without them ExifTool prints one of each.
    const DEPRECATED: &[&str] = &[
        "-G1",
        "-a",
        "-IPTC:Urgency",
        "-IPTC:Category",
        "-IPTC:SupplementalCategories",
        "-XMP-photoshop:Urgency",
        "-XMP-photoshop:Category",
        "-XMP-photoshop:SupplementalCategories",
    ];
    let mut et = exiftool();
    let s = Scratch::new("deprecated-iim");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:Urgency=5",
            "-IPTC:Category=SPO",
            "-IPTC:SupplementalCategories=Fotboll",
            "-IPTC:SupplementalCategories=Allsvenskan",
            "-XMP-photoshop:Urgency=5",
            "-XMP-photoshop:Category=SPO",
            "-XMP-photoshop:SupplementalCategories=Fotboll",
            "-XMP-photoshop:SupplementalCategories=Allsvenskan",
            "-IPTCDigest=new",
        ],
    );
    let read_before = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(read_before.state.digest, IimDigest::Matches, "precondition");
    let before = json_without_source_file(&mut et, &file, DEPRECATED);
    assert_eq!(
        before.as_object().map(|object| object.len()),
        Some(6),
        "precondition: {before}"
    );

    assert_edit(
        s.edit(&mut et, &file, &[set("photoshop:Headline", text("Rubrik"))]),
        written(&file),
        &[],
    );
    assert_eq!(tag(&mut et, &file, "XMP-photoshop:Headline"), "Rubrik");
    assert_eq!(tag(&mut et, &file, "IPTC:Headline"), "Rubrik");
    assert_eq!(json_without_source_file(&mut et, &file, DEPRECATED), before);
    let read_after = et.read_metadata(&file, Fallback::Windows1252).unwrap();
    assert_eq!(read_after.state.digest, IimDigest::Matches);
    s.assert_clean();
    s.remove();
}

/// An XMP packet whose `dc:subject` has one item with a qualifier (`ex:type`) and one plain item
/// (ADR 0007 §8; checked with ExifTool 13.59). Written with `std::fs::write`, because `write`
/// cannot make a qualifier.
const QUALIFIED_SUBJECT: &str = "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x='adobe:ns:meta/'>
<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>
 <rdf:Description rdf:about='' xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:ex='http://example.com/ns/'>
  <dc:subject><rdf:Bag>
   <rdf:li rdf:parseType='Resource'><rdf:value>San Francisco</rdf:value><ex:type>location</ex:type></rdf:li>
   <rdf:li>cat</rdf:li>
  </rdf:Bag></dc:subject>
 </rdf:Description>
</rdf:RDF>
</x:xmpmeta>
<?xpacket end='w'?>
";

/// The fake RAW with the sidecar [`QUALIFIED_SUBJECT`]; returns the RAW and the sidecar.
fn raw_with_qualified_subject(s: &Scratch) -> (PathBuf, PathBuf) {
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");
    std::fs::write(&sidecar, QUALIFIED_SUBJECT).unwrap();
    (raw, sidecar)
}

fn qualifiers_kept() -> WriteNotice {
    WriteNotice::QualifiersKept {
        property: "dc:subject".to_string(),
    }
}

/// A keyword edit of a list with qualifiers writes nothing and says so (ADR 0007 §8): the sidecar
/// keeps its bytes.
#[test]
fn a_keyword_edit_of_a_qualified_list_is_not_written_and_says_so() {
    let mut et = exiftool();
    let s = Scratch::new("qualified-only");
    let (raw, sidecar) = raw_with_qualified_subject(&s);
    let before = std::fs::read(&sidecar).unwrap();

    assert_edit(
        s.edit(&mut et, &raw, &[set("dc:subject", list(&["dog"]))]),
        WriteReport::Unchanged,
        &[qualifiers_kept()],
    );
    assert_eq!(std::fs::read(&sidecar).unwrap(), before);
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// The same for the window's edit of the list, with the entries read and with others (T711).
#[test]
fn a_changed_list_with_qualifiers_is_not_written_and_says_so() {
    let mut et = exiftool();
    let s = Scratch::new("qualified-changed");
    let (raw, sidecar) = raw_with_qualified_subject(&s);
    let before = std::fs::read(&sidecar).unwrap();
    for read in [&["San Francisco", "cat"][..], &["cat"]] {
        for wanted in [&["cat", "dog"][..], &[]] {
            assert_edit(
                s.edit(&mut et, &raw, &[changed_list("dc:subject", read, wanted)]),
                WriteReport::Unchanged,
                &[qualifiers_kept()],
            );
            assert_eq!(std::fs::read(&sidecar).unwrap(), before);
        }
    }
    s.assert_clean();
    s.remove();
}

/// A Headline edit beside a keyword edit of a list with qualifiers: the Headline is written, the
/// keywords and their qualifier stay as they were (no second "San Francisco"), and the notice is
/// given once (ADR 0007 §8).
#[test]
fn the_other_edits_are_written_beside_a_qualified_list() {
    let mut et = exiftool();
    let s = Scratch::new("qualified-beside");
    let (raw, sidecar) = raw_with_qualified_subject(&s);

    assert_edit(
        s.edit(
            &mut et,
            &raw,
            &[
                set("dc:subject", list(&["San Francisco", "cat", "dog"])),
                set("photoshop:Headline", text("Rubrik")),
            ],
        ),
        written(&sidecar),
        &[qualifiers_kept()],
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-photoshop:Headline"), "Rubrik");
    assert_eq!(
        read_value(&mut et, &raw, "dc:subject"),
        Some(list(&["San Francisco", "cat"]))
    );
    assert_eq!(tag(&mut et, &sidecar, "XMP-dc:SubjectType"), "location");
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

impl Scratch {
    /// Writes `orientation` with `NoImageCheck` (ADR 0024 O2, T233).
    fn turn(
        &self,
        et: &mut ExifTool,
        image: &Path,
        orientation: u16,
    ) -> Result<WriteReport, EditError> {
        et.write_orientation_safely(
            image,
            orientation,
            &EditOptions::default(),
            &NoImageCheck,
            &self.journal,
        )
    }

    /// Writes `stars` with the default options and `NoImageCheck`.
    fn star(&self, et: &mut ExifTool, image: &Path, stars: i8) -> WriteReport {
        et.write_rating_safely(
            image,
            &RatingChange::of_stars(Some(stars)),
            &EditOptions::default(),
            &NoImageCheck,
            &self.journal,
        )
        .unwrap()
    }

    /// The names of the files in the folder, sorted.
    fn names(&self) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }
}

/// An orientation on the fake RAW without a sidecar: a new sidecar holds `tiff:Orientation`, the
/// RAW is unchanged; the same value again writes nothing (ADR 0024 §2.2).
#[test]
fn a_raw_is_turned_in_a_new_sidecar() {
    let mut et = exiftool();
    let s = Scratch::new("turn-raw");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");

    assert_eq!(s.turn(&mut et, &raw, 6).unwrap(), written(&sidecar));
    assert_eq!(tag(&mut et, &sidecar, "XMP-tiff:Orientation#"), "6");
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    assert_eq!(s.turn(&mut et, &raw, 6).unwrap(), WriteReport::Unchanged);
    s.remove();
}

/// Stars, an orientation and stars again on the fake RAW: the sidecar holds both, and the
/// orientation is no conflict (ADR 0024 §2.4).
#[test]
fn a_turned_raw_keeps_its_rating_and_is_not_a_conflict() {
    let mut et = exiftool();
    let s = Scratch::new("turn-raw-rating");
    let raw = s.raw();
    let sidecar = s.dir.join("TN0001.xmp");

    assert_eq!(s.star(&mut et, &raw, 3), written(&sidecar));
    assert_eq!(s.turn(&mut et, &raw, 8).unwrap(), written(&sidecar));
    assert_eq!(s.star(&mut et, &raw, 4), written(&sidecar));
    assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "4");
    assert_eq!(tag(&mut et, &sidecar, "XMP-tiff:Orientation#"), "8");
    let read = et.read_metadata(&raw, Fallback::Windows1252).unwrap();
    assert!(
        read.reconciled.metadata.conflicts().is_empty(),
        "{:?}",
        read.reconciled.metadata.conflicts()
    );
    assert_eq!(std::fs::read(&raw).unwrap(), FAKE_RAW);
    s.assert_clean();
    s.remove();
}

/// The small JPEG has no Exif: IFD0 Orientation is created (§2.6), `tiff:Orientation` is not.
#[test]
fn a_jpeg_without_exif_gets_ifd0_orientation() {
    let mut et = exiftool();
    let s = Scratch::new("turn-jpeg");
    let file = s.jpeg();

    assert_eq!(s.turn(&mut et, &file, 6).unwrap(), written(&file));
    assert_eq!(tag(&mut et, &file, "IFD0:Orientation#"), "6");
    assert_eq!(tag(&mut et, &file, "XMP-tiff:Orientation#"), "-");
    s.assert_clean();
    assert_eq!(s.turn(&mut et, &file, 6).unwrap(), WriteReport::Unchanged);
    s.remove();
}

/// A JPEG with Exif but no orientation keeps its other Exif tags.
#[test]
fn a_jpeg_with_exif_but_no_orientation_keeps_its_exif() {
    let mut et = exiftool();
    let s = Scratch::new("turn-jpeg-exif");
    let file = s.jpeg();
    write(&mut et, &file, &["-IFD0:Make=Test"]);

    assert_eq!(s.turn(&mut et, &file, 8).unwrap(), written(&file));
    assert_eq!(tag(&mut et, &file, "IFD0:Orientation#"), "8");
    assert_eq!(tag(&mut et, &file, "IFD0:Make"), "Test");
    s.assert_clean();
    s.remove();
}

/// A JPEG with `tiff:Orientation` in its XMP: it is kept in step with IFD0.
#[test]
fn a_jpeg_with_an_xmp_orientation_is_kept_in_step() {
    let mut et = exiftool();
    let s = Scratch::new("turn-jpeg-xmp");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &["-IFD0:Orientation#=1", "-XMP-tiff:Orientation#=1"],
    );

    assert_eq!(s.turn(&mut et, &file, 3).unwrap(), written(&file));
    assert_eq!(tag(&mut et, &file, "IFD0:Orientation#"), "3");
    assert_eq!(tag(&mut et, &file, "XMP-tiff:Orientation#"), "3");
    s.assert_clean();
    s.remove();
}

/// Orientations outside 1–8 and a file kind without metadata are refused before anything is read
/// or written.
#[test]
fn bad_orientations_and_file_kinds_are_refused() {
    let mut et = exiftool();
    let s = Scratch::new("turn-refused");
    let file = s.jpeg();
    let png = s.dir.join("bild.png");

    for orientation in [0, 9] {
        match s.turn(&mut et, &file, orientation) {
            Err(EditError::Unsupported(reason)) => {
                assert_eq!(reason, format!("orientation {orientation} is outside 1..8"));
            }
            other => panic!("expected Unsupported, got {other:?}"),
        }
    }
    match s.turn(&mut et, &png, 6) {
        Err(EditError::Unsupported(reason)) => assert_eq!(
            reason,
            format!("orientation is not supported for {}", png.display())
        ),
        other => panic!("expected Unsupported, got {other:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), SMALL);
    assert_eq!(s.names(), vec!["bild ä.jpg".to_string()]);
    s.assert_clean();
    s.remove();
}

// --- Edits with variables (T288) ---

/// The capture time, make and model the tests of variables set up.
const CAMERA: [&str; 3] = [
    "-ExifIFD:DateTimeOriginal=2026:11:22 14:30:05",
    "-IFD0:Make=SONY",
    "-IFD0:Model=ILCE-1",
];
const CONTACT_INFO: &str = "Iptc4xmpCore:CreatorContactInfo";
const EMAIL: &str = "Iptc4xmpCore:CiEmailWork";
const LOCATION_SHOWN: &str = "Iptc4xmpExt:LocationShown";
const LOCATION_NAME: &str = "Iptc4xmpExt:LocationName";
const SUBLOCATION: &str = "Iptc4xmpExt:Sublocation";
const CITY: &str = "Iptc4xmpExt:City";

/// A Set of the field `field` of the single structure `property`.
fn set_field(property: &str, field: &str, value: Value) -> Edit {
    Edit::Set {
        property: property.to_string(),
        field: Some(field.to_string()),
        value,
    }
}

/// A structure of these fields, in this order.
fn structure(fields: &[(&str, Value)]) -> StructValue {
    StructValue {
        fields: fields
            .iter()
            .map(|(id, value)| (id.to_string(), value.clone()))
            .collect(),
    }
}

#[test]
fn applying_the_same_city_to_two_jpegs_does_not_store_their_camera_positions_in_xmp() {
    let mut et = exiftool();
    let edits = [Edit::Locations {
        entries: vec![structure(&[("Iptc4xmpExt:City", text("Lund"))])],
    }];
    for (name, latitude, longitude, lat_ref, lon_ref, altitude, alt_ref) in [
        ("southwest", 33.9, 151.2, "S", "W", 12.5, 0),
        ("northeast", 55.6, 13.2, "N", "E", 4.5, 1),
    ] {
        let s = Scratch::new(name);
        let file = s.jpeg();
        write(
            &mut et,
            &file,
            &[
                &format!("-GPS:GPSLatitude={latitude}"),
                &format!("-GPS:GPSLongitude={longitude}"),
                &format!("-GPS:GPSLatitudeRef={lat_ref}"),
                &format!("-GPS:GPSLongitudeRef={lon_ref}"),
                &format!("-GPS:GPSAltitude={altitude}"),
                &format!("-GPS:GPSAltitudeRef#={alt_ref}"),
            ],
        );
        let exif = |et: &mut ExifTool| {
            json_without_source_file(et, &file, &["-n", "-a", "-G1", "-GPS:all"])
        };
        let before = exif(&mut et);
        assert_eq!(before["GPS:GPSAltitudeRef"], alt_ref);
        assert_edit(
            et.write_edits_safely(
                &file,
                &edits,
                &EditOptions::default(),
                &NoImageCheck,
                &s.journal,
            ),
            written(&file),
            &[],
        );
        assert_eq!(exif(&mut et), before);
        let xmp = json_without_source_file(
            &mut et,
            &file,
            &["-n", "-struct", "-XMP-iptcExt:LocationCreated"],
        );
        let entry = &xmp["LocationCreated"][0];
        assert_eq!(entry["City"], "Lund");
        for field in GPS_FIELDS {
            assert!(entry.get(field).is_none(), "{field}: {entry}");
        }
        let read = et.read_metadata(&file, Fallback::default()).unwrap();
        let camera = read.reconciled.metadata.position().unwrap();
        assert_eq!(camera.source, PositionSource::Camera);
        assert!(!read.reconciled.metadata.has_xmp_gps());
        let expected_latitude = if lat_ref == "S" { -latitude } else { latitude };
        let expected_longitude = if lon_ref == "W" {
            -longitude
        } else {
            longitude
        };
        assert!((camera.latitude.parse::<f64>().unwrap() - expected_latitude).abs() < 1e-9);
        assert!((camera.longitude.parse::<f64>().unwrap() - expected_longitude).abs() < 1e-9);
        s.assert_clean();
        s.remove();
    }
}

const GPS_FIELDS: [&str; 4] = [
    "GPSLatitude",
    "GPSLongitude",
    "GPSAltitude",
    "GPSAltitudeRef",
];
const LOCATION_CREATED: &str = "Iptc4xmpExt:LocationCreated";

/// Minimal 1 × 1 grayscale TIFF, using the same baseline tags as the safe-write fixture.
fn tiny_tiff() -> Vec<u8> {
    let entries: [(u16, u16, u32); 9] = [
        (256, 3, 1),   // ImageWidth
        (257, 3, 1),   // ImageLength
        (258, 3, 8),   // BitsPerSample
        (259, 3, 1),   // Compression
        (262, 3, 1),   // PhotometricInterpretation
        (273, 4, 122), // StripOffsets
        (277, 3, 1),   // SamplesPerPixel
        (278, 3, 1),   // RowsPerStrip
        (279, 4, 1),   // StripByteCounts
    ];
    let mut tiff = b"II*\0".to_vec();
    tiff.extend_from_slice(&8u32.to_le_bytes());
    tiff.extend_from_slice(&9u16.to_le_bytes());
    for (tag, kind, value) in entries {
        tiff.extend_from_slice(&tag.to_le_bytes());
        tiff.extend_from_slice(&kind.to_le_bytes());
        tiff.extend_from_slice(&1u32.to_le_bytes());
        tiff.extend_from_slice(&value.to_le_bytes());
    }
    tiff.extend_from_slice(&0u32.to_le_bytes());
    tiff.extend_from_slice(&[0x80, 0]);
    tiff
}

#[test]
fn a_position_is_written_and_removed_in_a_jpeg_tiff_and_raw_sidecar() {
    let mut et = exiftool();
    for extension in ["jpg", "tif", "ARW"] {
        let s = Scratch::new(&format!("position-{extension}"));
        let (file, target) = match extension {
            "jpg" => {
                let file = s.jpeg();
                (file.clone(), file)
            }
            "tif" => {
                let file = s.dir.join("bild ä.tif");
                std::fs::write(&file, tiny_tiff()).unwrap();
                (file.clone(), file)
            }
            _ => {
                let file = s.raw();
                let target = file.with_extension("xmp");
                assert!(!target.exists());
                (file, target)
            }
        };
        let read = |et: &mut ExifTool| {
            et.read_metadata(&file, Fallback::default())
                .unwrap()
                .reconciled
                .metadata
        };
        let exif = |et: &mut ExifTool| {
            json_without_source_file(et, &file, &["-n", "-a", "-G1", "-GPS:all"])
        };
        let xmp = |et: &mut ExifTool| {
            json_without_source_file(
                et,
                &target,
                &[
                    "-n",
                    "-struct",
                    "-G1",
                    "-XMP-iptcExt:LocationCreated",
                    "-XMP-exif:GPSLatitude",
                    "-XMP-exif:GPSLongitude",
                    "-XMP-exif:GPSAltitude",
                    "-XMP-exif:GPSAltitudeRef",
                ],
            )
        };
        let camera_tags = if file == target {
            write(
                &mut et,
                &file,
                &[
                    "-GPS:GPSLatitude=55.6",
                    "-GPS:GPSLatitudeRef=N",
                    "-GPS:GPSLongitude=13.2",
                    "-GPS:GPSLongitudeRef=E",
                    "-GPS:GPSAltitude=11.2",
                    "-GPS:GPSAltitudeRef#=0",
                ],
            );
            Some(exif(&mut et))
        } else {
            None
        };
        let camera = read(&mut et).position().cloned();
        assert_eq!(
            camera.as_ref().map(|p| &p.source),
            camera_tags.as_ref().map(|_| &PositionSource::Camera)
        );
        let latitude = "-59.32932345678901";
        let longitude = "-151.244687654321";
        let set = Edit::Position {
            position: Some(PositionEdit {
                latitude: latitude.to_string(),
                longitude: longitude.to_string(),
                altitude: Some("-8.5".to_string()),
            }),
            keep_other: false,
        };
        assert_edit(s.edit(&mut et, &file, &[set]), written(&target), &[]);
        let metadata = read(&mut et);
        let position = metadata.position().unwrap();
        assert_eq!(position.source, PositionSource::Xmp);
        assert_eq!(position.altitude.as_deref(), Some("-8.5"));
        let Value::StructList(entries) = &metadata.get(LOCATION_CREATED).unwrap().value else {
            panic!("missing Location Created on {extension}");
        };
        let persisted = xmp(&mut et);
        let entry = &persisted["XMP-iptcExt:LocationCreated"][0];
        for (field, signed, expected) in [
            ("GPSLatitude", position.latitude.as_str(), latitude),
            ("GPSLongitude", position.longitude.as_str(), longitude),
            ("GPSAltitude", "8.5", "8.5"),
            ("GPSAltitudeRef", "1", "1"),
        ] {
            let signed = signed.parse::<f64>().unwrap();
            let expected = expected.parse::<f64>().unwrap();
            let top = persisted[format!("XMP-exif:{field}")].as_f64().unwrap();
            let stored = entry[field].as_f64().unwrap();
            let id = format!("exif:{field}");
            let (_, Value::Number(location)) = entries[0]
                .fields
                .iter()
                .find(|(key, _)| key == &id)
                .unwrap()
            else {
                panic!("{field} missing from the first location");
            };
            assert!((top - signed).abs() < 1e-9, "{extension}: {field}");
            assert!((top - expected).abs() < 1e-9, "{extension}: {field}");
            assert!((top - stored).abs() < 1e-9, "{extension}: {field}");
            assert!((top - location.parse::<f64>().unwrap()).abs() < 1e-9);
        }
        if let Some(before) = &camera_tags {
            assert_eq!(&exif(&mut et), before);
        }

        let remove = [Edit::Position {
            position: None,
            keep_other: false,
        }];
        assert_edit(s.edit(&mut et, &file, &remove), written(&target), &[]);
        let metadata = read(&mut et);
        assert!(!metadata.has_xmp_gps());
        assert_eq!(metadata.position(), camera.as_ref());
        assert_eq!(xmp(&mut et), serde_json::json!({}));
        if let Some(before) = camera_tags {
            assert_eq!(exif(&mut et), before);
        } else {
            assert_eq!(std::fs::read(&file).unwrap(), FAKE_RAW);
        }
        assert_edit(s.edit(&mut et, &file, &remove), WriteReport::Unchanged, &[]);
        s.assert_clean();
        s.remove();
    }
}

#[test]
fn setting_the_xmp_position_also_stores_a_location_the_reader_had_filled() {
    let mut et = exiftool();
    let s = Scratch::new("xmp-only-position");
    let file = s.jpeg();
    write(
        &mut et,
        &file,
        &[
            "-XMP-exif:GPSLatitude=-33.9",
            "-XMP-exif:GPSLongitude=-151.2",
        ],
    );
    let read = et.read_metadata(&file, Fallback::default()).unwrap();
    let position = read.reconciled.metadata.position().unwrap();
    assert_eq!(position.source, PositionSource::Xmp);
    let edits = [Edit::Position {
        position: Some(PositionEdit {
            latitude: position.latitude.clone(),
            longitude: position.longitude.clone(),
            altitude: None,
        }),
        keep_other: false,
    }];
    assert_edit(s.edit(&mut et, &file, &edits), written(&file), &[]);
    let persisted = json_without_source_file(
        &mut et,
        &file,
        &["-n", "-struct", "-XMP-iptcExt:LocationCreated"],
    );
    assert_eq!(persisted["LocationCreated"][0]["GPSLatitude"], -33.9);
    assert_eq!(persisted["LocationCreated"][0]["GPSLongitude"], -151.2);
    assert_edit(s.edit(&mut et, &file, &edits), WriteReport::Unchanged, &[]);
    s.assert_clean();
    s.remove();
}

/// A Lang Alt with `x-default` and `sv`.
fn two_languages(default: &str, swedish: &str) -> Value {
    Value::LangAlt(LangAlt::from_entries(vec![
        ("x-default".to_string(), default.to_string()),
        ("sv".to_string(), swedish.to_string()),
    ]))
}

/// The name of the folder `file` is in.
fn folder_name(file: &Path) -> String {
    file.parent()
        .and_then(Path::file_name)
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// A Set of a text, a Lang Alt and a field of Creator's Contact Info, and an Entries edit, all
/// with variables, are written with the JPEG's own values.
#[test]
fn edits_with_variables_are_written_filled() {
    let mut et = exiftool();
    let s = Scratch::new("variables-filled");
    let file = s.jpeg();
    write(&mut et, &file, &CAMERA);
    let edits = [
        set("photoshop:Headline", text("{date}")),
        set("dc:description", x_default("{name}")),
        Edit::Entries {
            property: "dc:subject".to_string(),
            add: vec!["{year}".to_string()],
            remove: Vec::new(),
        },
        set_field(CONTACT_INFO, EMAIL, text("{name}@example.com")),
    ];

    assert_edit(s.edit(&mut et, &file, &edits), written(&file), &[]);
    assert_eq!(
        read_value(&mut et, &file, "photoshop:Headline"),
        Some(text("2026-11-22"))
    );
    assert_eq!(
        read_value(&mut et, &file, "dc:description"),
        Some(x_default("bild ä"))
    );
    assert_eq!(
        read_value(&mut et, &file, "dc:subject"),
        Some(list(&["2026"]))
    );
    assert_eq!(
        read_value(&mut et, &file, CONTACT_INFO),
        Some(Value::Struct(structure(&[(
            EMAIL,
            text("bild ä@example.com")
        )])))
    );
    s.assert_clean();
    s.remove();
}

/// A Set of Headline `{make}` on a JPEG without Make is no change; a Set of keywords with `{make}`
/// and a repeated entry writes the one keyword left.
#[test]
fn a_value_emptied_by_filling_is_no_change_and_a_list_is_cleaned() {
    let mut et = exiftool();
    let s = Scratch::new("variables-empty");
    let file = s.jpeg();

    assert_edit(
        s.edit(&mut et, &file, &[set("photoshop:Headline", text("{make}"))]),
        WriteReport::Unchanged,
        &[],
    );
    assert_eq!(std::fs::read(&file).unwrap(), SMALL);

    assert_edit(
        s.edit(
            &mut et,
            &file,
            &[set("dc:subject", list(&["{make}", "x", "x"]))],
        ),
        written(&file),
        &[],
    );
    assert_eq!(read_value(&mut et, &file, "dc:subject"), Some(list(&["x"])));
    assert_eq!(read_value(&mut et, &file, "photoshop:Headline"), None);
    s.assert_clean();
    s.remove();
}

/// An unknown variable, and a date variable on a JPEG without a capture time, are errors and the
/// file is not changed.
#[test]
fn a_variable_that_cannot_be_filled_writes_nothing() {
    let mut et = exiftool();
    let s = Scratch::new("variables-errors");
    let file = s.jpeg();
    write(&mut et, &file, &["-IFD0:Make=SONY"]);
    let bytes = std::fs::read(&file).unwrap();

    match s.edit(&mut et, &file, &[set("photoshop:Headline", text("{job}"))]) {
        Err(EditError::Variable(VariableError::Unknown(name))) => assert_eq!(name, "job"),
        other => panic!("expected Unknown, got {other:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), bytes);

    let edits = [
        set("photoshop:Headline", text("{make}")),
        set("dc:title", x_default("{date}")),
    ];
    match s.edit(&mut et, &file, &edits) {
        Err(EditError::Variable(VariableError::NoCaptureTime(name))) => assert_eq!(name, "date"),
        other => panic!("expected NoCaptureTime, got {other:?}"),
    }
    assert_eq!(std::fs::read(&file).unwrap(), bytes);
    s.assert_clean();
    s.remove();
}

#[test]
fn changing_location_shown_city_preserves_altitude_below_sea_level() {
    let mut et = exiftool();
    let s = Scratch::new("location-shown-altitude");
    let file = s.jpeg();
    let shown = |city: &str| {
        Value::StructList(vec![structure(&[
            (CITY, text(city)),
            ("exif:GPSAltitude", Value::Number("8.5".to_string())),
            ("exif:GPSAltitudeRef", Value::Number("1".to_string())),
            ("exif:GPSLongitude", Value::Number("13.2".to_string())),
            ("exif:GPSLatitude", Value::Number("55.6".to_string())),
        ])])
    };
    write(
        &mut et,
        &file,
        &[
            "-XMP-iptcExt:LocationShown#=[{City=Malmö,GPSAltitude=8.5,GPSAltitudeRef=1,\
           GPSLongitude=13.2,GPSLatitude=55.6}]",
        ],
    );
    assert_eq!(
        read_value(&mut et, &file, LOCATION_SHOWN),
        Some(shown("Malmö")),
        "precondition"
    );

    assert_edit(
        s.edit(&mut et, &file, &[set(LOCATION_SHOWN, shown("Lund"))]),
        written(&file),
        &[],
    );
    assert_eq!(
        read_value(&mut et, &file, LOCATION_SHOWN),
        Some(shown("Lund"))
    );
    s.assert_clean();
    s.remove();
}

/// A Set of Location Shown with City `{folder}` in its first entry: the City is filled, the first
/// entry's Location Name keeps its `sv` and the second entry is kept as it was.
#[test]
fn a_filled_location_shown_keeps_languages_and_other_entries() {
    let mut et = exiftool();
    let s = Scratch::new("variables-location-shown");
    let file = s.jpeg();
    let shown = |city: &str| {
        Value::StructList(vec![
            structure(&[
                (LOCATION_NAME, two_languages("Harbour", "Hamnen")),
                (CITY, text(city)),
            ]),
            structure(&[(SUBLOCATION, text("Torget")), (CITY, text("Lund"))]),
        ])
    };
    assert_edit(
        s.edit(&mut et, &file, &[set(LOCATION_SHOWN, shown("Old"))]),
        written(&file),
        &[],
    );
    assert_eq!(
        read_value(&mut et, &file, LOCATION_SHOWN),
        Some(shown("Old")),
        "precondition"
    );

    assert_edit(
        s.edit(&mut et, &file, &[set(LOCATION_SHOWN, shown("{folder}"))]),
        written(&file),
        &[],
    );
    assert_eq!(
        read_value(&mut et, &file, LOCATION_SHOWN),
        Some(shown(&folder_name(&file)))
    );
    s.assert_clean();
    s.remove();
}

/// A City `{make}` on a JPEG without Make drops only the City from its entry; the entry's Location
/// Name is written with both languages.
#[test]
fn a_sub_field_emptied_by_filling_is_dropped_from_its_entry() {
    let mut et = exiftool();
    let s = Scratch::new("variables-sub-field");
    let file = s.jpeg();
    let edit = set(
        LOCATION_SHOWN,
        Value::StructList(vec![structure(&[
            (LOCATION_NAME, two_languages("Harbour", "Hamnen")),
            (CITY, text("{make}")),
        ])]),
    );

    assert_edit(s.edit(&mut et, &file, &[edit]), written(&file), &[]);
    assert_eq!(
        read_value(&mut et, &file, LOCATION_SHOWN),
        Some(Value::StructList(vec![structure(&[(
            LOCATION_NAME,
            two_languages("Harbour", "Hamnen")
        )])]))
    );
    s.assert_clean();
    s.remove();
}

// --- A position matched from a track (ADR 0028 L7, T684) ---

/// The capture time of [`matched_image`].
const MATCHED_TIME: ImageTime = ImageTime {
    year: 2026,
    month: 10,
    day: 27,
    hour: 14,
    minute: 28,
    second: 37,
    nanosecond: 250_000_000,
    zone: ImageZone::Minutes(60),
};
const MATCHED_TIME_TAGS: [&str; 3] = [
    "-ExifIFD:DateTimeOriginal=2026:10:27 14:28:37",
    "-ExifIFD:SubSecTimeOriginal=25",
    "-ExifIFD:OffsetTimeOriginal=+01:00",
];
const CAMERA_POSITION: [&str; 6] = [
    "-GPS:GPSLatitude=33.9",
    "-GPS:GPSLatitudeRef=S",
    "-GPS:GPSLongitude=151.2",
    "-GPS:GPSLongitudeRef=E",
    "-GPS:GPSAltitude=12.5",
    "-GPS:GPSAltitudeRef#=0",
];

/// An XMP packet with these elements, without ExifTool's own check of the values.
fn xmp_with(elements: &str) -> String {
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:exif="http://ns.adobe.com/exif/1.0/"
    xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/">
{elements}
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
    )
}

fn xmp_position(latitude: &str, longitude: &str) -> String {
    xmp_with(&format!(
        "<exif:GPSLatitude>{latitude}</exif:GPSLatitude>\n\
         <exif:GPSLongitude>{longitude}</exif:GPSLongitude>"
    ))
}

/// Location Created with a city, a position and an altitude.
fn xmp_location() -> String {
    xmp_with(
        r#"<Iptc4xmpExt:LocationCreated><rdf:Bag><rdf:li rdf:parseType="Resource">
        <Iptc4xmpExt:City>Lund</Iptc4xmpExt:City>
        <exif:GPSLatitude>55,42.0N</exif:GPSLatitude>
        <exif:GPSLongitude>13,12.0E</exif:GPSLongitude>
        <exif:GPSAltitude>123/1</exif:GPSAltitude>
        <exif:GPSAltitudeRef>0</exif:GPSAltitudeRef>
        </rdf:li></rdf:Bag></Iptc4xmpExt:LocationCreated>"#,
    )
}

/// An image taken at [`MATCHED_TIME`] with `tags` too: a JPEG with `xmp` in the file, or a RAW
/// (a JPEG's bytes under a RAW's name) with `xmp` as its sidecar. Also gives the file that holds
/// its XMP.
fn matched_image(
    et: &mut ExifTool,
    s: &Scratch,
    raw: bool,
    tags: &[&str],
    xmp: Option<&str>,
) -> (PathBuf, PathBuf) {
    let jpeg = s.jpeg();
    let tags: Vec<&str> = MATCHED_TIME_TAGS.iter().chain(tags).copied().collect();
    write(et, &jpeg, &tags);
    let sidecar = s.dir.join("TN0001.xmp");
    if let Some(xmp) = xmp {
        std::fs::write(&sidecar, xmp).unwrap();
    }
    if raw {
        let image = s.dir.join("TN0001.ARW");
        std::fs::rename(&jpeg, &image).unwrap();
        return (image, sidecar);
    }
    if xmp.is_some() {
        write(et, &jpeg, &[&format!("-XMP<={}", sidecar.display())]);
        std::fs::remove_file(&sidecar).unwrap();
    }
    (jpeg.clone(), jpeg)
}

/// The position of the tests, without an altitude, matched by `capture_time`.
fn matched(capture_time: ImageTime, keep_existing: bool) -> [Edit; 1] {
    [Edit::MatchedPosition {
        position: PositionEdit {
            latitude: "59.5".to_string(),
            longitude: "-18.25".to_string(),
            altitude: None,
        },
        capture_time,
        keep_existing,
    }]
}

/// What the window reads of `image`.
fn window_read(et: &mut ExifTool, image: &Path) -> TimeAndPosition {
    let mut reads = et
        .read_times_and_positions(&[image.to_path_buf()], Fallback::default())
        .unwrap();
    reads.remove(0).1.unwrap()
}

/// Every file in the test's folder with its bytes, by name.
fn files(s: &Scratch) -> Vec<(String, Vec<u8>)> {
    let mut files: Vec<_> = std::fs::read_dir(&s.dir)
        .unwrap()
        .map(|entry| {
            let path = entry.unwrap().path();
            (folder_name(&path), std::fs::read(&path).unwrap())
        })
        .collect();
    files.sort();
    files
}

/// Writes the matched position to `image`, which must leave every file in the folder as it was
/// and make none.
fn write_that_keeps(
    et: &mut ExifTool,
    s: &Scratch,
    image: &Path,
    keep_existing: bool,
) -> Result<EditReport, EditError> {
    let before = files(s);
    let result = s.edit(et, image, &matched(MATCHED_TIME, keep_existing));
    assert!(files(s) == before, "{}: a file changed", image.display());
    s.assert_clean();
    result
}

/// The matched position is in `image`, in its XMP and in Location Created, without an altitude.
fn assert_matched_position(et: &mut ExifTool, image: &Path, target: &Path) {
    let held = window_read(et, image);
    assert_eq!(held.capture_time, Some(MATCHED_TIME));
    let ImagePosition::Found {
        latitude,
        longitude,
        origin,
    } = held.position
    else {
        panic!("{}: {held:?}", image.display());
    };
    assert!((latitude - 59.5).abs() < 1e-9, "{latitude}");
    assert!((longitude + 18.25).abs() < 1e-9, "{longitude}");
    assert_eq!(origin, PositionOrigin::Added);
    let xmp = json_without_source_file(et, target, &["-n", "-struct", "-XMP:all"]);
    for holder in [&xmp, &xmp["LocationCreated"][0]] {
        assert_eq!(holder["GPSLatitude"], 59.5, "{xmp}");
        assert_eq!(holder["GPSLongitude"], -18.25, "{xmp}");
        assert!(holder.get("GPSAltitude").is_none(), "{xmp}");
        assert!(holder.get("GPSAltitudeRef").is_none(), "{xmp}");
    }
}

/// An image that is another one, or has another fraction or zone, than the one matched is not
/// written, whether or not a position there is kept (L7-Q37).
#[test]
fn a_matched_position_is_not_written_to_an_image_with_another_capture_time() {
    let mut et = exiftool();
    for raw in [false, true] {
        for (name, tags) in [
            (
                "another",
                &[
                    "-ExifIFD:DateTimeOriginal=2025:01:02 03:04:05",
                    "-IFD0:Model=X",
                ][..],
            ),
            ("no-time", &["-ExifIFD:all="]),
            ("fraction", &["-ExifIFD:SubSecTimeOriginal=26"]),
            ("no-fraction", &["-ExifIFD:SubSecTimeOriginal="]),
            ("zone", &["-ExifIFD:OffsetTimeOriginal=+02:00"]),
            ("no-zone", &["-ExifIFD:OffsetTimeOriginal="]),
        ] {
            let s = Scratch::new(&format!("matched-{name}-{raw}"));
            let (image, _) = matched_image(&mut et, &s, raw, &[], None);
            assert_eq!(
                window_read(&mut et, &image).capture_time,
                Some(MATCHED_TIME)
            );
            // Another file takes the name. ExifTool does not write a JPEG under a RAW's name.
            let other = s.jpeg();
            write(&mut et, &other, &MATCHED_TIME_TAGS);
            write(&mut et, &other, tags);
            if other != image {
                std::fs::remove_file(&image).unwrap();
                std::fs::rename(&other, &image).unwrap();
            }
            for keep_existing in [true, false] {
                let result = write_that_keeps(&mut et, &s, &image, keep_existing);
                assert!(
                    matches!(result, Err(EditError::CaptureTimeChanged)),
                    "{name} {raw} {keep_existing}: {result:?}"
                );
            }
            s.remove();
        }
    }
    // A sidecar with another time appeared.
    let s = Scratch::new("matched-sidecar-time");
    let (image, sidecar) = matched_image(&mut et, &s, true, &[], None);
    std::fs::write(
        &sidecar,
        xmp_with("<exif:DateTimeOriginal>2026-10-27T15:28:37</exif:DateTimeOriginal>"),
    )
    .unwrap();
    for keep_existing in [true, false] {
        let result = write_that_keeps(&mut et, &s, &image, keep_existing);
        assert!(
            matches!(result, Err(EditError::CaptureTimeChanged)),
            "{result:?}"
        );
    }
    s.remove();
}

/// When asked, any position is kept: one of any origin, one closer than 0.0001° to the new one,
/// and one that cannot be used (L7-Q7).
#[test]
fn a_matched_position_leaves_an_image_with_any_position_alone() {
    let mut et = exiftool();
    let near = xmp_position("59,30.003N", "18,15.0W");
    let unusable = xmp_position("95,0.0N", "10,0.0E");
    let half = xmp_with("<exif:GPSLatitude>55,30.0N</exif:GPSLatitude>");
    let location = xmp_location();
    for raw in [false, true] {
        for (name, tags, xmp, usable) in [
            ("near", &[][..], Some(near.as_str()), true),
            ("camera", &CAMERA_POSITION[..], None, true),
            ("location", &[], Some(&location), true),
            ("unusable", &[], Some(&unusable), false),
            ("half", &[], Some(&half), false),
            ("unusable-camera", &CAMERA_POSITION, Some(&unusable), false),
        ] {
            let s = Scratch::new(&format!("matched-kept-{name}-{raw}"));
            let (image, _) = matched_image(&mut et, &s, raw, tags, xmp);
            let held = window_read(&mut et, &image);
            assert_eq!(held.capture_time, Some(MATCHED_TIME));
            if usable {
                assert!(
                    matches!(held.position, ImagePosition::Found { .. }),
                    "{name} {raw}: {held:?}"
                );
            } else {
                assert_eq!(held.position, ImagePosition::Unusable, "{name} {raw}");
            }
            let result = write_that_keeps(&mut et, &s, &image, true);
            assert_edit(result, WriteReport::Unchanged, &[]);
            s.remove();
        }
    }
}

/// An image without a position, or with only blank tags, gets the matched one also when a
/// position is kept.
#[test]
fn a_matched_position_is_written_to_an_image_without_one() {
    let mut et = exiftool();
    let other = xmp_with("<exif:UserComment/>");
    let blank = xmp_position(" ", "");
    for (name, raw, xmp) in [
        ("jpeg", false, None),
        ("jpeg-blank", false, Some(blank.as_str())),
        ("raw", true, None),
        ("raw-sidecar", true, Some(&other)),
        ("raw-blank", true, Some(&blank)),
    ] {
        let s = Scratch::new(&format!("matched-written-{name}"));
        let (image, target) = matched_image(&mut et, &s, raw, &[], xmp);
        let held = window_read(&mut et, &image);
        assert_eq!(held.position, ImagePosition::Missing, "{name}");
        let before = std::fs::read(&image).unwrap();
        assert_edit(
            s.edit(&mut et, &image, &matched(MATCHED_TIME, true)),
            written(&target),
            &[],
        );
        assert_matched_position(&mut et, &image, &target);
        if raw {
            assert!(std::fs::read(&image).unwrap() == before, "{name}");
        }
        assert_eq!(files(&s).len(), if raw { 2 } else { 1 }, "{name}");
        s.assert_clean();
        // Now it has one.
        let again = write_that_keeps(&mut et, &s, &image, true);
        assert_edit(again, WriteReport::Unchanged, &[]);
        s.remove();
    }
}

/// When not asked to keep it, a position is replaced, also one that cannot be used, and its
/// altitude goes with it (L5-Q7). The camera's own tags stay.
#[test]
fn a_matched_position_replaces_another_one_and_its_altitude() {
    let mut et = exiftool();
    let altitude = "<exif:GPSAltitude>123/1</exif:GPSAltitude>\n\
                    <exif:GPSAltitudeRef>1</exif:GPSAltitudeRef>";
    let added = xmp_with(&format!(
        "<exif:GPSLatitude>55,42.0N</exif:GPSLatitude>\n\
         <exif:GPSLongitude>13,12.0E</exif:GPSLongitude>\n{altitude}"
    ));
    let unusable = xmp_with(&format!(
        "<exif:GPSLatitude>95,0.0N</exif:GPSLatitude>\n{altitude}"
    ));
    let location = xmp_location();
    for raw in [false, true] {
        for (name, tags, xmp) in [
            ("added", &[][..], Some(added.as_str())),
            ("camera", &CAMERA_POSITION[..], None),
            ("location", &[], Some(&location)),
            ("unusable", &[], Some(&unusable)),
            ("unusable-camera", &CAMERA_POSITION, Some(&unusable)),
        ] {
            let s = Scratch::new(&format!("matched-replaced-{name}-{raw}"));
            let (image, target) = matched_image(&mut et, &s, raw, tags, xmp);
            let held = window_read(&mut et, &image);
            assert_ne!(held.position, ImagePosition::Missing, "{name} {raw}");
            let camera = |et: &mut ExifTool| {
                json_without_source_file(et, &image, &["-n", "-a", "-G1", "-GPS:all"])
            };
            let camera_before = camera(&mut et);
            let before = std::fs::read(&image).unwrap();
            assert_edit(
                s.edit(&mut et, &image, &matched(MATCHED_TIME, false)),
                written(&target),
                &[],
            );
            assert_matched_position(&mut et, &image, &target);
            assert_eq!(camera(&mut et), camera_before, "{name} {raw}");
            if raw {
                assert!(std::fs::read(&image).unwrap() == before, "{name}");
            }
            if name == "location" {
                let xmp = json_without_source_file(&mut et, &target, &["-struct", "-XMP:all"]);
                assert_eq!(xmp["LocationCreated"][0]["City"], "Lund");
            }
            s.assert_clean();
            s.remove();
        }
    }
}

/// A damaged sidecar, an empty RAW and a RAW that is gone are errors, never "no position", and no
/// sidecar is made.
#[test]
fn a_matched_position_is_not_written_beside_damage_or_to_a_raw_that_is_gone() {
    let mut et = exiftool();
    let whole = xmp_with("<exif:UserComment/>");
    let cut_off = whole.split("</rdf:Description>").next().unwrap();
    for name in ["cut-off-sidecar", "empty-raw", "gone", "gone-sidecar"] {
        let s = Scratch::new(&format!("matched-damage-{name}"));
        let sidecar = (name == "gone-sidecar").then_some(whole.as_str());
        let (image, target) = matched_image(&mut et, &s, true, &[], sidecar);
        assert_eq!(
            window_read(&mut et, &image).capture_time,
            Some(MATCHED_TIME)
        );
        let reason = match name {
            "cut-off-sidecar" => {
                std::fs::write(&target, cut_off).unwrap();
                "XMP format error"
            }
            "empty-raw" => {
                std::fs::write(&image, b"").unwrap();
                "File is empty"
            }
            _ => {
                std::fs::remove_file(&image).unwrap();
                "TN0001.ARW"
            }
        };
        for keep_existing in [true, false] {
            match write_that_keeps(&mut et, &s, &image, keep_existing) {
                Err(EditError::Read(error)) => {
                    let error = error.to_string();
                    assert!(error.contains(reason), "{name}: {error}");
                }
                other => panic!("{name} {keep_existing}: {other:?}"),
            }
        }
        assert_eq!(
            target.exists(),
            name.ends_with("sidecar"),
            "{name}: the sidecar"
        );
        s.remove();
    }
}
