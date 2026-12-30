//! Integration tests of the reader (ADR 0007 I6, T82) against a real ExifTool: `exiftool` on
//! PATH, or `PW_EXIFTOOL_PL=/path/to/exiftool` (run through `perl`).
//!
//! These tests need ExifTool and fail with an explanation when it is missing, instead of returning
//! early and being counted as passed (docs/TESTING.md §4.5), as `tests/sidecar.rs` does. The files
//! are written with `ExifTool::execute` (UTF-8 through `-stay_open`), never with a command line,
//! whose arguments Windows converts to the code page.
//!
//! The real-DNG test is ignored by default. Run it with
//! `$env:PW_TESTDATA = "<folder>"; cargo test --workspace -- --ignored`.

use std::path::{Path, PathBuf};

use rawstride_metadata::date::IptcDate;
use rawstride_metadata::edit::{Edit, EditError, EditOptions, PositionEdit};
use rawstride_metadata::iim::{CodedCharset, Fallback};
use rawstride_metadata::journal::Journal;
use rawstride_metadata::read::{FileNotice, MetadataRead};
use rawstride_metadata::reconcile::{FileKind, IimDigest};
use rawstride_metadata::safe_write::{NoImageCheck, WriteReport};
use rawstride_metadata::value::{ConflictRule, LangAlt, Origin, StructValue, Value};
use rawstride_metadata::write_plan::{ExifPresent, XmpPresent};
use rawstride_metadata::{
    ExifTool, FilterValues, ImagePosition, ImageTime, ImageZone, PositionOrigin,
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

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "rawstride-metadata-read-{name}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A copy of the small JPEG in a new temporary folder.
fn jpeg(name: &str) -> (PathBuf, PathBuf) {
    let dir = temp_dir(name);
    let file = dir.join("bild ä.jpg");
    std::fs::write(&file, SMALL).unwrap();
    (dir, file)
}

/// Writes `tags` to `file` (created if it is an `.xmp` that does not exist yet).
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

fn read_file(et: &mut ExifTool, file: &Path) -> MetadataRead {
    match et.read_metadata(file, Fallback::Windows1252) {
        Ok(read) => read,
        Err(e) => panic!("reading {} failed: {e}", file.display()),
    }
}

#[cfg(windows)]
#[test]
fn single_and_batch_reads_suggest_date_created_from_ifd0_or_exif_ifd() {
    let mut et = exiftool();
    let (dir, ifd0_only) = jpeg("ifd0-capture-time");
    write(
        &mut et,
        &ifd0_only,
        &["-IFD0:DateTimeOriginal=2026:10:26 08:46:28"],
    );
    let both = dir.join("both.jpg");
    std::fs::copy(&ifd0_only, &both).unwrap();
    write(
        &mut et,
        &both,
        &["-ExifIFD:DateTimeOriginal=2026:10:26 10:00:00"],
    );

    let images = [ifd0_only, both];
    let expected = ["2026-10-26T08:46:28", "2026-10-26T10:00:00"];
    let batch = et.read_metadata_many(&images, Fallback::Windows1252);
    assert_eq!(batch.len(), images.len());
    for (((path, result), image), date) in batch.into_iter().zip(&images).zip(expected) {
        assert_eq!(&path, image);
        let single = read_file(&mut et, image);
        assert_eq!(result.unwrap(), single);
        assert_eq!(
            single.reconciled.suggested_date_created.unwrap().to_xmp(),
            date
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// The value and origin of a property.
fn get(read: &MetadataRead, id: &str) -> Option<(Value, Origin)> {
    read.reconciled
        .metadata
        .get(id)
        .map(|stored| (stored.value.clone(), stored.origin))
}

fn text(text: &str) -> Value {
    Value::Text(text.to_string())
}

fn list(items: &[&str]) -> Value {
    Value::List(items.iter().map(|item| item.to_string()).collect())
}

fn lang_alt(entries: &[(&str, &str)]) -> Value {
    Value::LangAlt(LangAlt::from_entries(
        entries
            .iter()
            .map(|(language, text)| (language.to_string(), text.to_string()))
            .collect(),
    ))
}

fn structure(fields: Vec<(&str, Value)>) -> StructValue {
    StructValue {
        fields: fields
            .into_iter()
            .map(|(id, value)| (id.to_string(), value))
            .collect(),
    }
}

/// ExifTool's own view of the IIM checksum of `file`: (stored, current).
fn digests(et: &mut ExifTool, file: &Path) -> (String, String) {
    let out = et
        .execute(&[
            "-s3".into(),
            "-f".into(),
            "-Photoshop:IPTCDigest".into(),
            "-CurrentIPTCDigest".into(),
            file.to_string_lossy().into_owned(),
        ])
        .unwrap();
    let mut lines = out.lines().map(str::to_string);
    (
        lines.next().unwrap_or_default(),
        lines.next().unwrap_or_default(),
    )
}

/// XMP and IIM written together with `-IPTCDigest=new`: everything is read back exactly, the
/// checksum matches and there is no conflict. Then IIM City is changed without updating the
/// checksum: the checksum differs, so IIM wins with a conflict of rule `Iim`.
#[test]
fn a_jpeg_is_read_back_exactly_and_a_changed_iim_wins_by_its_checksum() {
    let mut et = exiftool();
    let (dir, file) = jpeg("jpeg");
    write(
        &mut et,
        &file,
        &[
            "-XMP-dc:Description=Hej",
            "-XMP-dc:Description-sv=Hej på svenska",
            "-XMP-dc:Creator=Anna Åberg",
            "-XMP-dc:Creator=Bertil",
            "-XMP-iptcCore:CreatorContactInfo={CiAdrCity=Göteborg,CiEmailWork=anna@example.com}",
            "-XMP-iptcExt:LocationCreated=[{City=Malmö,LocationName=Torget}]",
            "-XMP-xmp:Rating=2.5",
            "-XMP-photoshop:DateCreated=2026:11",
            "-XMP-photoshop:City=Göteborg",
            "-XMP-dc:Subject=k1",
            "-XMP-dc:Subject=k2",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Göteborg",
            "-IPTC:Keywords=k1",
            "-IPTC:Keywords=k2",
            "-IPTCDigest=new",
        ],
    );
    let (stored, current) = digests(&mut et, &file);
    assert_eq!(stored, current, "precondition: the checksum matches");

    let first = read_file(&mut et, &file);
    let embedded = |value: Value| Some((value, Origin::XmpEmbedded));
    assert_eq!(
        get(&first, "dc:description"),
        embedded(lang_alt(&[("x-default", "Hej"), ("sv", "Hej på svenska")]))
    );
    assert_eq!(
        get(&first, "dc:creator"),
        embedded(list(&["Anna Åberg", "Bertil"]))
    );
    assert_eq!(
        get(&first, "Iptc4xmpCore:CreatorContactInfo"),
        embedded(Value::Struct(structure(vec![
            ("Iptc4xmpCore:CiAdrCity", text("Göteborg")),
            ("Iptc4xmpCore:CiEmailWork", text("anna@example.com")),
        ])))
    );
    assert_eq!(
        get(&first, "Iptc4xmpExt:LocationCreated"),
        embedded(Value::StructList(vec![structure(vec![
            (
                "Iptc4xmpExt:LocationName",
                lang_alt(&[("x-default", "Torget")])
            ),
            ("Iptc4xmpExt:City", text("Malmö")),
        ])]))
    );
    assert_eq!(
        get(&first, "xmp:Rating"),
        embedded(Value::Number("2.5".to_string()))
    );
    assert_eq!(
        get(&first, "photoshop:DateCreated"),
        embedded(Value::Date(IptcDate::parse_xmp("2026-11").unwrap()))
    );
    assert_eq!(get(&first, "photoshop:City"), embedded(text("Göteborg")));
    assert_eq!(get(&first, "dc:subject"), embedded(list(&["k1", "k2"])));
    assert!(
        first.reconciled.metadata.conflicts().is_empty(),
        "{:?}",
        first.reconciled.metadata.conflicts()
    );
    assert!(
        first.reconciled.notices.is_empty(),
        "{:?}",
        first.reconciled.notices
    );
    assert!(first.file_notices.is_empty(), "{:?}", first.file_notices);
    assert_eq!(first.reconciled.suggested_date_created, None);

    // IIM City changed without -IPTCDigest=new: the stored checksum is now old.
    write(&mut et, &file, &["-IPTC:City=Lund"]);
    let (stored, current) = digests(&mut et, &file);
    assert_ne!(stored, current, "precondition: the checksum differs");

    let second = read_file(&mut et, &file);
    assert_eq!(
        get(&second, "photoshop:City"),
        Some((text("Lund"), Origin::Iim))
    );
    let conflicts = second.reconciled.metadata.conflicts();
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].property, "photoshop:City");
    assert_eq!(conflicts[0].rule, ConflictRule::Iim);
    assert_eq!(
        conflicts[0].values,
        [
            (Origin::XmpEmbedded, text("Göteborg")),
            (Origin::Iim, text("Lund")),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// IIM without a checksum and a different XMP City: the conflict stays open and XMP is kept.
#[test]
fn iim_without_a_checksum_gives_an_open_conflict() {
    let mut et = exiftool();
    let (dir, file) = jpeg("missing-digest");
    write(
        &mut et,
        &file,
        &[
            "-XMP-photoshop:City=Göteborg",
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Lund",
        ],
    );
    let (stored, _) = digests(&mut et, &file);
    assert_eq!(stored, "-", "precondition: no stored checksum");

    let read = read_file(&mut et, &file);
    assert_eq!(
        get(&read, "photoshop:City"),
        Some((text("Göteborg"), Origin::XmpEmbedded))
    );
    let conflicts = read.reconciled.metadata.conflicts();
    assert_eq!(conflicts.len(), 1, "{conflicts:?}");
    assert_eq!(conflicts[0].rule, ConflictRule::Open);
    assert_eq!(
        conflicts[0].values,
        [
            (Origin::XmpEmbedded, text("Göteborg")),
            (Origin::Iim, text("Lund")),
        ]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// Only Exif Artist and ImageDescription: both fill the IPTC properties.
#[test]
fn exif_artist_and_image_description_fill_creator_and_description() {
    let mut et = exiftool();
    let (dir, file) = jpeg("exif");
    write(
        &mut et,
        &file,
        &[
            "-IFD0:Artist=Anna Åberg; Bertil",
            "-IFD0:ImageDescription=Solnedgång",
        ],
    );

    let read = read_file(&mut et, &file);
    assert_eq!(
        get(&read, "dc:creator"),
        Some((list(&["Anna Åberg", "Bertil"]), Origin::Exif))
    );
    assert_eq!(
        get(&read, "dc:description"),
        Some((lang_alt(&[("x-default", "Solnedgång")]), Origin::Exif))
    );
    assert!(read.reconciled.metadata.conflicts().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Exif ImageEditor fills an absent Contributor with one content editor (ADR 0007 §6.6, T192), and
/// the file state names the tag as present.
#[test]
fn exif_image_editor_fills_contributor() {
    let mut et = exiftool();
    let (dir, file) = jpeg("exif-image-editor");
    write(&mut et, &file, &["-ExifIFD:ImageEditor=Åsa Öberg"]);

    let read = read_file(&mut et, &file);
    assert_eq!(
        get(&read, "Iptc4xmpExt:Contributor"),
        Some((
            Value::StructList(vec![structure(vec![
                ("Iptc4xmpExt:Name", lang_alt(&[("x-default", "Åsa Öberg")])),
                (
                    "Iptc4xmpExt:Role",
                    list(&["https://cv.iptc.org/newscodes/contentprodpartyrole/contentEditor"])
                ),
            ])]),
            Origin::Exif
        ))
    );
    assert!(read.reconciled.metadata.conflicts().is_empty());
    assert!(read.state.exif_present.image_editor);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The camera position 33.9 S, 151.2 W, altitude 12.5 above sea level, in the Exif GPS IFD.
const CAMERA_GPS: &[&str] = &[
    "-GPS:GPSLatitude=33.9",
    "-GPS:GPSLatitudeRef=S",
    "-GPS:GPSLongitude=151.2",
    "-GPS:GPSLongitudeRef=W",
    "-GPS:GPSAltitude=12.5",
    "-GPS:GPSAltitudeRef#=0",
];

/// The only entry of Location Created and the property's origin. Panics without exactly one.
fn only_location(read: &MetadataRead) -> (StructValue, Origin) {
    match get(read, "Iptc4xmpExt:LocationCreated") {
        Some((Value::StructList(entries), origin)) => match entries.as_slice() {
            [entry] => (entry.clone(), origin),
            other => panic!("one Location Created entry expected, got {other:?}"),
        },
        other => panic!("a Location Created list expected, got {other:?}"),
    }
}

/// The text of a Number field of a structure. Panics when it is missing or not a number.
fn number_field<'a>(entry: &'a StructValue, id: &str) -> &'a str {
    match entry.fields.iter().find(|(field, _)| field == id) {
        Some((_, Value::Number(text))) => text,
        other => panic!("{id}: a number expected, got {other:?}"),
    }
}

/// Asserts the four GPS fields of the camera position in a Location.
fn assert_camera_gps(entry: &StructValue) {
    let degrees = |id: &str| number_field(entry, id).trim().parse::<f64>().unwrap();
    assert!(
        (degrees("exif:GPSLatitude") - -33.9).abs() < 1e-9,
        "{entry:?}"
    );
    assert!(
        (degrees("exif:GPSLongitude") - -151.2).abs() < 1e-9,
        "{entry:?}"
    );
    assert!(
        (degrees("exif:GPSAltitude") - 12.5).abs() < 1e-9,
        "{entry:?}"
    );
    assert_eq!(number_field(entry, "exif:GPSAltitudeRef"), "0");
}

#[test]
fn filter_and_catalog_values_share_xmp_camera_and_absent_positions() {
    let mut et = exiftool();
    let (dir, xmp) = jpeg("filter-catalog-positions");
    let camera = dir.join("camera.jpg");
    let absent = dir.join("absent.jpg");
    std::fs::copy(&xmp, &camera).unwrap();
    std::fs::copy(&xmp, &absent).unwrap();
    write(
        &mut et,
        &xmp,
        &[
            "-XMP-exif:GPSLatitude=-33.5",
            "-XMP-exif:GPSLongitude=151.25",
        ],
    );
    write(&mut et, &camera, CAMERA_GPS);

    let images = [xmp, camera, absent];
    let positions = images
        .each_ref()
        .map(|path| FilterValues::from_metadata(&read_file(&mut et, path)).position);
    assert_eq!(positions[0], Some((-33.5, 151.25)));
    let (latitude, longitude) = positions[1].unwrap();
    assert!((latitude - -33.9).abs() < 1e-9, "{latitude}");
    assert!((longitude - -151.2).abs() < 1e-9, "{longitude}");
    assert_eq!(positions[2], None);

    let catalog: Vec<_> = et
        .read_catalog_values(&images)
        .unwrap()
        .into_iter()
        .map(|(path, result)| (path, result.unwrap().position))
        .collect();
    assert_eq!(
        catalog,
        images.into_iter().zip(positions).collect::<Vec<_>>()
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// A sidecar with `exif:DateTimeOriginal` as given, without ExifTool's own check of the value.
fn capture_time_sidecar(value: &str) -> String {
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about="" xmlns:exif="http://ns.adobe.com/exif/1.0/">
   <exif:DateTimeOriginal>{value}</exif:DateTimeOriginal>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
    )
}

/// The error, if any, of a matched position's write to `image`, whose capture time is
/// `capture_time`. It must leave `image` and its sidecar as they were.
fn matched_position_error(
    et: &mut ExifTool,
    image: &Path,
    capture_time: ImageTime,
    keep_existing: bool,
) -> Option<EditError> {
    let bytes = |image: &Path| {
        (
            std::fs::read(image).ok(),
            std::fs::read(image.with_extension("xmp")).ok(),
        )
    };
    // In the test's own folder: the tests that call this run at the same time.
    let journal_dir = image.with_file_name("matched-journal");
    let journal = Journal::open(&journal_dir).unwrap();
    let before = bytes(image);
    let result = et.write_edits_safely(
        image,
        &[Edit::MatchedPosition {
            position: PositionEdit {
                latitude: "10.5".to_string(),
                longitude: "20.5".to_string(),
                altitude: None,
            },
            capture_time,
            keep_existing,
        }],
        &EditOptions::default(),
        &NoImageCheck,
        &journal,
    );
    assert_eq!(bytes(image), before, "{}", image.display());
    let _ = std::fs::remove_dir_all(&journal_dir);
    match result {
        Ok(done) => {
            assert_eq!(done.report, WriteReport::Unchanged, "{}", image.display());
            None
        }
        Err(error) => Some(error),
    }
}

/// The capture time with fraction and zone, and the position, of JPEGs and of RAW files with a
/// sidecar (ADR 0028 L7, T677). The malformed XMP zone is written as text, not with ExifTool.
#[test]
fn times_zones_and_positions_are_read_back() {
    let mut et = exiftool();
    let dir = temp_dir("times-positions");
    let images = [
        "camera.jpg",
        "bad-zone.jpg",
        "sidecar.ARW",
        "bad-xmp-zone.ARW",
    ]
    .map(|name| dir.join(name));
    for image in &images {
        std::fs::write(image, SMALL).unwrap();
    }
    let mut tags = CAMERA_GPS.to_vec();
    tags.extend([
        "-ExifIFD:DateTimeOriginal=2026:10:27 14:28:37",
        "-ExifIFD:SubSecTimeOriginal=25",
        "-ExifIFD:OffsetTimeOriginal=+01:00",
    ]);
    write(&mut et, &images[0], &tags);
    write(
        &mut et,
        &images[1],
        &[
            "-ExifIFD:DateTimeOriginal=2026:10:27 14:28:37",
            "-ExifIFD:OffsetTimeOriginal#=abc",
        ],
    );
    write(
        &mut et,
        &dir.join("sidecar.xmp"),
        &[
            "-XMP-exif:DateTimeOriginal=2026:10:27 15:28:37.4-05:30",
            "-XMP-exif:GPSLatitude=55.5",
            "-XMP-exif:GPSLongitude=-13.25",
        ],
    );
    std::fs::write(
        dir.join("bad-xmp-zone.xmp"),
        capture_time_sidecar("2026-10-27T15:28:37.25+1:00"),
    )
    .unwrap();

    let time = |hour, nanosecond, zone| {
        Some(ImageTime {
            year: 2026,
            month: 10,
            day: 27,
            hour,
            minute: 28,
            second: 37,
            nanosecond,
            zone,
        })
    };
    let expected = [
        (
            time(14, 250_000_000, ImageZone::Minutes(60)),
            Some((-33.9, -151.2, PositionOrigin::Camera)),
        ),
        (time(14, 0, ImageZone::Unreadable), None),
        (
            time(15, 400_000_000, ImageZone::Minutes(-330)),
            Some((55.5, -13.25, PositionOrigin::Added)),
        ),
        (time(15, 250_000_000, ImageZone::Unreadable), None),
    ];
    let reads = et
        .read_times_and_positions(&images, Fallback::Windows1252)
        .unwrap();
    assert_eq!(reads.len(), images.len());
    for (((path, read), image), (capture_time, position)) in
        reads.into_iter().zip(&images).zip(expected)
    {
        assert_eq!(&path, image);
        let read = read.unwrap();
        assert_eq!(read.capture_time, capture_time, "{}", image.display());
        match (read.position, position) {
            (ImagePosition::Missing, None) => {}
            (
                ImagePosition::Found {
                    latitude,
                    longitude,
                    origin,
                },
                Some(expected),
            ) => {
                assert!((latitude - expected.0).abs() < 1e-9, "{latitude}");
                assert!((longitude - expected.1).abs() < 1e-9, "{longitude}");
                assert_eq!(origin, expected.2);
            }
            other => panic!("{}: unexpected position {other:?}", image.display()),
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// A damaged JPEG or sidecar is that image's error, and the images around it are read (T677).
#[test]
fn damaged_files_give_no_times_and_positions() {
    let mut et = exiftool();
    let dir = temp_dir("times-damaged");
    let sidecar = capture_time_sidecar("2026-10-27T15:28:37Z");
    let cut_off = sidecar.split("</rdf:Description>").next().unwrap();
    let mut images = Vec::new();
    let mut add = |name: &str, image: &[u8], sidecar: Option<&str>| {
        let path = dir.join(name);
        std::fs::write(&path, image).unwrap();
        if let Some(sidecar) = sidecar {
            std::fs::write(path.with_extension("xmp"), sidecar).unwrap();
        }
        images.push(path);
    };
    add("first.ARW", SMALL, Some(&sidecar));
    add("empty.jpg", b"", None);
    add("text.jpg", b"This is not an image.\n", None);
    add("empty-sidecar.ARW", SMALL, Some(""));
    add("text-sidecar.ARW", SMALL, Some("This is not XMP.\n"));
    add("cut-off-sidecar.ARW", SMALL, Some(cut_off));
    add("last.jpg", SMALL, None);

    let reads = et
        .read_times_and_positions(&images, Fallback::Windows1252)
        .unwrap();
    assert_eq!(reads.len(), images.len());
    for ((path, read), image) in reads.iter().zip(&images) {
        assert_eq!(path, image);
        let good = image.ends_with("first.ARW") || image.ends_with("last.jpg");
        assert_eq!(read.is_ok(), good, "{}: {read:?}", image.display());
    }
    let first = reads[0].1.as_ref().unwrap().capture_time.unwrap();
    assert_eq!((first.hour, first.zone), (15, ImageZone::Minutes(0)));
    // The write of a matched position refuses the same files, and says why (T684).
    for ((image, read), keep_existing) in reads
        .iter()
        .filter(|(_, read)| read.is_err())
        .flat_map(|read| [(read, true), (read, false)])
    {
        let error = matched_position_error(&mut et, image, first, keep_existing);
        assert!(
            matches!(error, Some(EditError::Read(_))),
            "{}: {error:?}, {read:?}",
            image.display()
        );
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// One IFD at `start`: its entries (tag, format, count, value), then the values over four bytes.
fn ifd(start: usize, entries: &[(u16, u16, u32, Vec<u8>)]) -> Vec<u8> {
    let count = u16::try_from(entries.len()).unwrap();
    let mut directory = count.to_le_bytes().to_vec();
    let mut values: Vec<u8> = Vec::new();
    let values_start = start + 2 + 12 * entries.len() + 4;
    for (tag, format, count, value) in entries {
        directory.extend(tag.to_le_bytes());
        directory.extend(format.to_le_bytes());
        directory.extend(count.to_le_bytes());
        if value.len() > 4 {
            let offset = u32::try_from(values_start + values.len()).unwrap();
            directory.extend(offset.to_le_bytes());
            values.extend(value);
        } else {
            let mut value = value.clone();
            value.resize(4, 0);
            directory.extend(value);
        }
    }
    directory.extend([0; 4]);
    directory.extend(values);
    directory
}

/// A little-endian TIFF with a capture time and a position, and where its Exif and GPS directories
/// start. `extra` entries come last in the Exif directory.
fn tiff_with_gps(extra: &[(u16, u16, u32, Vec<u8>)]) -> (Vec<u8>, usize, usize) {
    const ASCII: u16 = 2;
    const LONG: u16 = 4;
    const RATIONAL: u16 = 5;
    let long = |value: usize| u32::try_from(value).unwrap().to_le_bytes().to_vec();
    let degrees = |degrees: u32, minutes: u32| -> Vec<u8> {
        [degrees, 1, minutes, 1, 0, 1]
            .iter()
            .flat_map(|number| number.to_le_bytes())
            .collect()
    };
    let first = |exif: usize, gps: usize| {
        ifd(
            8,
            &[
                (0x0100, LONG, 1, long(1)),
                (0x0101, LONG, 1, long(1)),
                (0x010f, ASCII, 8, b"TestCam\0".to_vec()),
                (0x8769, LONG, 1, long(exif)),
                (0x8825, LONG, 1, long(gps)),
            ],
        )
    };
    let exif = 8 + first(0, 0).len();
    let mut entries = vec![(0x9003, ASCII, 20, b"2026:10:27 15:28:37\0".to_vec())];
    entries.extend_from_slice(extra);
    let exif_directory = ifd(exif, &entries);
    let gps = exif + exif_directory.len();
    let gps_directory = ifd(
        gps,
        &[
            (1, ASCII, 2, b"N\0".to_vec()),
            (2, RATIONAL, 3, degrees(59, 30)),
            (3, ASCII, 2, b"E\0".to_vec()),
            (4, RATIONAL, 3, degrees(18, 15)),
        ],
    );
    let mut tiff = b"II*\0\x08\0\0\0".to_vec();
    tiff.extend(first(exif, gps));
    tiff.extend(exif_directory);
    tiff.extend(gps_directory);
    (tiff, exif, gps)
}

/// `SMALL` with `tiff` as its Exif segment.
fn jpeg_with_exif(tiff: &[u8]) -> Vec<u8> {
    let length = u16::try_from(tiff.len() + 8).unwrap();
    let mut jpeg = vec![0xff, 0xd8, 0xff, 0xe1];
    jpeg.extend(length.to_be_bytes());
    jpeg.extend(b"Exif\0\0");
    jpeg.extend(tiff);
    jpeg.extend(&SMALL[2..]);
    jpeg
}

/// An image whose Exif or GPS directory is cut off or not where its pointer says is an error, also
/// when ExifTool warns of something else first. Other warnings do not matter (T677).
#[test]
fn damaged_directories_give_no_times_and_positions() {
    let mut et = exiftool();
    let dir = temp_dir("times-damaged-directories");
    let (tiff, exif, gps) = tiff_with_gps(&[]);
    // A UserComment beyond the end of the Exif segment.
    let comment = (0x9286, 7, 0x00ff_ff00, vec![0, 0xff, 0xff, 0]);
    let (warned, _, warned_gps) = tiff_with_gps(&[comment]);
    let with_pointer = |tiff: &[u8], from: usize| {
        let mut tiff = tiff.to_vec();
        let from = u32::try_from(from).unwrap().to_le_bytes();
        let at = tiff.windows(4).position(|bytes| bytes == from).unwrap();
        tiff[at..at + 4].copy_from_slice(&0x00ff_ff00_u32.to_le_bytes());
        tiff
    };
    let files = [
        ("good.tif", tiff.clone(), None),
        ("before-exif.tif", tiff[..exif].to_vec(), Some("ExifIFD")),
        ("in-exif.tif", tiff[..exif + 4].to_vec(), Some("ExifIFD")),
        (
            "in-exif-value.tif",
            tiff[..exif + 20].to_vec(),
            Some("DateTimeOriginal"),
        ),
        ("in-gps.tif", tiff[..gps + 4].to_vec(), Some("GPS")),
        (
            "in-gps-value.tif",
            tiff[..tiff.len() - 20].to_vec(),
            Some("GPSLongitude"),
        ),
        ("in-exif.dng", tiff[..exif + 4].to_vec(), Some("ExifIFD")),
        ("in-gps.arw", tiff[..gps + 4].to_vec(), Some("GPS")),
        (
            "bad-exif-pointer.jpg",
            jpeg_with_exif(&with_pointer(&tiff, exif)),
            Some("ExifOffset"),
        ),
        (
            "bad-gps-pointer.jpg",
            jpeg_with_exif(&with_pointer(&tiff, gps)),
            Some("GPSInfo"),
        ),
        (
            "other-warning-first.jpg",
            jpeg_with_exif(&with_pointer(&warned, warned_gps)),
            Some("GPSInfo"),
        ),
        ("other-warning.jpg", jpeg_with_exif(&warned), None),
        ("good.jpg", jpeg_with_exif(&tiff), None),
    ];
    let images: Vec<_> = files
        .iter()
        .map(|(name, bytes, _)| {
            let path = dir.join(name);
            std::fs::write(&path, bytes).unwrap();
            path
        })
        .collect();

    let reads = et
        .read_times_and_positions(&images, Fallback::Windows1252)
        .unwrap();
    assert_eq!(reads.len(), images.len());
    for ((path, read), (name, _, damage)) in reads.iter().zip(&files) {
        assert_eq!(path, &dir.join(name));
        match (read, damage) {
            (Err(error), Some(damage)) => {
                let error = error.to_string();
                assert!(error.contains(damage), "{name}: {error}");
            }
            (Ok(read), None) => {
                let time = read.capture_time.unwrap();
                assert_eq!((time.day, time.hour, time.second), (27, 15, 37), "{name}");
                let ImagePosition::Found {
                    latitude,
                    longitude,
                    origin,
                } = read.position
                else {
                    panic!("{name}: {read:?}");
                };
                assert!((latitude - 59.5).abs() < 1e-9, "{name}: {latitude}");
                assert!((longitude - 18.25).abs() < 1e-9, "{name}: {longitude}");
                assert_eq!(origin, PositionOrigin::Camera);
            }
            _ => panic!("{name}: {read:?}"),
        }
    }

    // The write of a matched position refuses the same files. The others have a position, which
    // it leaves alone when asked (T684).
    let matched = reads[0].1.as_ref().unwrap().capture_time.unwrap();
    for (name, _, damage) in &files {
        let error = matched_position_error(&mut et, &dir.join(name), matched, true);
        match (error, damage) {
            (Some(EditError::Read(error)), Some(damage)) => {
                let error = error.to_string();
                assert!(error.contains(damage), "{name}: {error}");
            }
            (None, None) => {}
            (error, _) => panic!("{name}: {error:?}"),
        }
    }

    // The other warning is there and comes first, and the read's option ended with the read.
    for name in ["other-warning-first.jpg", "other-warning.jpg"] {
        let warning = et
            .execute(&["-s3", "-Warning", &dir.join(name).to_string_lossy()].map(str::to_string))
            .unwrap();
        assert!(warning.contains("UserComment"), "{name}: {warning}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// Exif GPS fills an absent Location Created with the camera's coordinates (ADR 0007 §6.7, T196).
#[test]
fn exif_gps_fills_location_created() {
    let mut et = exiftool();
    let (dir, file) = jpeg("exif-gps");
    write(&mut et, &file, CAMERA_GPS);

    let read = read_file(&mut et, &file);
    let (entry, origin) = only_location(&read);
    assert_eq!(origin, Origin::Exif);
    assert_camera_gps(&entry);
    assert!(read.reconciled.metadata.conflicts().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Exif GPS is added to a Location Created whose only entry has a City and no coordinates; the
/// property keeps its origin and there is no conflict (ADR 0007 §6.7, T196).
#[test]
fn exif_gps_is_added_to_the_city_of_location_created() {
    let mut et = exiftool();
    let (dir, file) = jpeg("exif-gps-city");
    let mut tags = CAMERA_GPS.to_vec();
    tags.push("-XMP-iptcExt:LocationCreated={City=Lund}");
    write(&mut et, &file, &tags);

    let read = read_file(&mut et, &file);
    let (entry, origin) = only_location(&read);
    assert_eq!(origin, Origin::XmpEmbedded);
    assert!(
        entry
            .fields
            .contains(&("Iptc4xmpExt:City".to_string(), text("Lund"))),
        "{entry:?}"
    );
    assert_eq!(entry.fields.len(), 5, "{entry:?}");
    assert_camera_gps(&entry);
    assert!(read.reconciled.metadata.conflicts().is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// A manufacturer RAW reads its sidecar `<basename>.xmp` (also with the extension in another
/// case) and never `<basename>.<ext>.xmp`. The RAW file is not changed.
#[test]
fn a_raw_file_reads_its_sidecar_and_ignores_a_sidecar_with_the_extension() {
    let mut et = exiftool();
    let dir = temp_dir("raw");
    let raw = dir.join("TN0001.ARW");
    std::fs::write(&raw, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("TN0001.xmp"),
        &["-XMP-photoshop:City=Göteborg", "-XMP-xmp:Rating=4"],
    );

    let read = read_file(&mut et, &raw);
    assert_eq!(
        get(&read, "photoshop:City"),
        Some((text("Göteborg"), Origin::XmpSidecar))
    );
    assert_eq!(
        get(&read, "xmp:Rating"),
        Some((Value::Number("4".to_string()), Origin::XmpSidecar))
    );
    assert!(read.file_notices.is_empty(), "{:?}", read.file_notices);
    assert_eq!(std::fs::read(&raw).unwrap(), b"not really a raw file");

    // The sidecar's name in another case is still the sidecar.
    let raw_upper = dir.join("TN0003.ARW");
    std::fs::write(&raw_upper, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("TN0003.xmp"),
        &["-XMP-photoshop:City=Lund"],
    );
    std::fs::rename(dir.join("TN0003.xmp"), dir.join("tn0003.XMP")).unwrap();
    assert_eq!(
        get(&read_file(&mut et, &raw_upper), "photoshop:City"),
        Some((text("Lund"), Origin::XmpSidecar))
    );

    // `<basename>.<ext>.xmp` is reported and never read.
    let raw_ext = dir.join("TN0002.ARW");
    std::fs::write(&raw_ext, b"not really a raw file").unwrap();
    let ext_sidecar = dir.join("TN0002.ARW.xmp");
    write(&mut et, &ext_sidecar, &["-XMP-photoshop:City=Göteborg"]);

    let read = read_file(&mut et, &raw_ext);
    assert_eq!(get(&read, "photoshop:City"), None);
    assert_eq!(read.file_notices.len(), 1, "{:?}", read.file_notices);
    match &read.file_notices[0] {
        FileNotice::ExtSidecarIgnored(path) => {
            assert_eq!(path.file_name(), ext_sidecar.file_name());
        }
        other => panic!("expected ExtSidecarIgnored, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An XMP packet whose `dc:subject` has one item with a qualifier (`ex:type`) and one plain item
/// (ADR 0007 §8; checked with ExifTool 13.59).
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

/// The qualified item of [`QUALIFIED_SUBJECT`] and the same item without its qualifier.
const QUALIFIED_ITEM: &str = "<rdf:li rdf:parseType='Resource'><rdf:value>San Francisco</rdf:value><ex:type>location</ex:type></rdf:li>";
const PLAIN_ITEM: &str = "<rdf:li>San Francisco</rdf:li>";

/// True when `read` marks `dc:subject` and has the notice `ListWithQualifiers("dc:subject")`.
fn subject_marked(read: &MetadataRead) -> (bool, bool) {
    (
        read.reconciled.metadata.has_qualifiers("dc:subject"),
        read.file_notices
            .contains(&FileNotice::ListWithQualifiers("dc:subject".to_string())),
    )
}

/// A sidecar keyword with a qualifier marks `dc:subject` and is still read as a list (ADR 0007
/// §8); the same sidecar without the qualifier marks nothing.
#[test]
fn a_sidecar_keyword_with_a_qualifier_is_marked() {
    let mut et = exiftool();
    let dir = temp_dir("qualified-sidecar");
    let raw = dir.join("TN0001.ARW");
    std::fs::write(&raw, b"not really a raw file").unwrap();
    let sidecar = dir.join("TN0001.xmp");
    std::fs::write(&sidecar, QUALIFIED_SUBJECT).unwrap();

    let read = read_file(&mut et, &raw);
    assert_eq!(
        get(&read, "dc:subject"),
        Some((list(&["San Francisco", "cat"]), Origin::XmpSidecar))
    );
    assert_eq!(
        subject_marked(&read),
        (true, true),
        "{:?}",
        read.file_notices
    );

    std::fs::write(
        &sidecar,
        QUALIFIED_SUBJECT.replace(QUALIFIED_ITEM, PLAIN_ITEM),
    )
    .unwrap();
    let read = read_file(&mut et, &raw);
    assert_eq!(
        get(&read, "dc:subject"),
        Some((list(&["San Francisco", "cat"]), Origin::XmpSidecar))
    );
    assert_eq!(
        subject_marked(&read),
        (false, false),
        "{:?}",
        read.file_notices
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// An embedded keyword with a qualifier in a JPEG marks `dc:subject` the same way (ADR 0007 §8).
#[test]
fn an_embedded_keyword_with_a_qualifier_is_marked() {
    let mut et = exiftool();
    let (dir, file) = jpeg("qualified-jpeg");
    let packet = dir.join("packet.xmp");
    std::fs::write(&packet, QUALIFIED_SUBJECT).unwrap();
    write(
        &mut et,
        &file,
        &[&format!("-xmp<={}", packet.to_string_lossy())],
    );
    // The packet was copied as it is: the qualifier is in the file.
    let out = et
        .execute(&[
            "-j".to_string(),
            "-G1".to_string(),
            "-XMP-dc:all".to_string(),
            file.to_string_lossy().into_owned(),
        ])
        .unwrap();
    assert!(out.contains("\"XMP-dc:SubjectType\""), "{out}");

    let read = read_file(&mut et, &file);
    assert_eq!(
        get(&read, "dc:subject"),
        Some((list(&["San Francisco", "cat"]), Origin::XmpEmbedded))
    );
    assert_eq!(
        subject_marked(&read),
        (true, true),
        "{:?}",
        read.file_notices
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn batch_reads_match_individual_reads_in_a_mixed_folder() {
    let mut et = exiftool();
    let dir = temp_dir("mixed-batch");
    let images = [
        "xmp.jpg",
        "iim.jpg",
        "TN0001.ARW",
        "TN0002.ARW",
        "räv här.jpg",
    ]
    .map(|name| dir.join(name));
    for file in [&images[0], &images[1], &images[4]] {
        std::fs::write(file, SMALL).unwrap();
    }
    for file in [&images[2], &images[3]] {
        std::fs::write(file, b"not really a raw file").unwrap();
    }
    write(
        &mut et,
        &images[0],
        &[
            "-XMP-dc:Title=Morning",
            "-XMP-dc:Subject=sun",
            "-XMP-photoshop:City=Lund",
        ],
    );
    write(
        &mut et,
        &images[1],
        &[
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Malmö",
            "-IPTC:Keywords=a",
        ],
    );
    write(
        &mut et,
        &dir.join("TN0001.xmp"),
        &["-XMP-photoshop:City=Oslo"],
    );
    let batch = et.read_metadata_many(&images, Fallback::Windows1252);
    assert_eq!(batch.len(), images.len());
    for ((path, result), image) in batch.into_iter().zip(&images) {
        assert_eq!(&path, image);
        let read = result.unwrap();
        assert_eq!(read, read_file(&mut et, image));
        if image == &images[1] {
            let values = FilterValues::from_metadata(&read);
            assert_eq!(values.city, ["Malmö"]);
            assert_eq!(values.keywords, ["a"]);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn batch_reads_isolate_errors_and_preserve_duplicate_paths() {
    let mut et = exiftool();
    let (dir, first) = jpeg("batch-errors");
    let last = dir.join("last.jpg");
    std::fs::write(&last, SMALL).unwrap();
    let first_read = read_file(&mut et, &first);
    let last_read = read_file(&mut et, &last);
    let fallback = Fallback::Windows1252;
    for invalid in [dir.join("missing.jpg"), dir.join("unsupported.txt")] {
        let images = [first.clone(), invalid.clone(), last.clone()];
        let results = et.read_metadata_many(&images, fallback);
        assert_eq!(
            results.iter().map(|(path, _)| path).collect::<Vec<_>>(),
            images.iter().collect::<Vec<_>>()
        );
        assert_eq!(results[0].1.as_ref().unwrap(), &first_read);
        if invalid.ends_with("missing.jpg") {
            assert!(
                matches!(&results[1].1, Err(rawstride_metadata::Error::ExifTool(reason)) if reason.contains("missing.jpg"))
            );
        } else {
            assert!(matches!(
                &results[1].1,
                Err(rawstride_metadata::Error::Unsupported(_))
            ));
        }
        assert_eq!(results[2].1.as_ref().unwrap(), &last_read);
    }
    let missing = [dir.join("missing-one.jpg"), dir.join("missing-two.jpg")];
    let results = et.read_metadata_many(&missing, fallback);
    assert_eq!(results.len(), 2);
    for ((path, result), expected) in results.into_iter().zip(missing) {
        assert_eq!(path, expected);
        let error = result.unwrap_err().to_string();
        assert!(error.contains(expected.file_name().unwrap().to_str().unwrap()));
        assert!(!(error.contains("missing-one") && error.contains("missing-two")));
    }
    let short = dir.join("a.jpg");
    let long = dir.join("aa.jpg");
    let images = [short.clone(), first.clone(), long.clone()];
    let results = et.read_metadata_many(&images, fallback);
    assert_eq!(results.len(), images.len());
    for ((path, result), expected) in results.into_iter().zip(&images) {
        assert_eq!(&path, expected);
        if path == first {
            assert_eq!(result.unwrap(), first_read);
        } else {
            let rawstride_metadata::Error::ExifTool(message) = result.unwrap_err() else {
                panic!("expected ExifTool's missing-file message");
            };
            let message = message.replace('\\', "/").to_ascii_lowercase();
            let other = if path == short { &long } else { &short };
            assert!(message.contains("file not found"), "{message}");
            for (file, present) in [(&path, true), (other, false)] {
                let file = file
                    .to_string_lossy()
                    .replace('\\', "/")
                    .to_ascii_lowercase();
                assert_eq!(message.contains(&file), present, "{message}");
            }
        }
    }
    let repeated = et.read_metadata_many(&[first.clone(), first.clone()], fallback);
    assert_eq!(repeated.len(), 2);
    for (path, result) in repeated {
        assert_eq!(path, first);
        assert_eq!(result.unwrap(), first_read);
    }
    assert!(et.read_metadata_many(&[], fallback).is_empty());
    std::fs::remove_dir_all(dir).unwrap();
}

/// One box of an ISO base media file.
fn media_box(kind: &[u8; 4], content: &[u8]) -> Vec<u8> {
    let size = content.len() as u32 + 8;
    [&size.to_be_bytes(), kind.as_slice(), content].concat()
}

/// A made-up CR3: `ftyp` and then `boxes`.
fn cr3(boxes: &[Vec<u8>]) -> Vec<u8> {
    [
        media_box(b"ftyp", b"crx \0\0\0\x01crx isom"),
        boxes.concat(),
    ]
    .concat()
}

/// The box with an XMP packet that holds the city `city`.
fn xmp_box(city: &str) -> Vec<u8> {
    // The identifier the XMP specification (part 3) gives XMP in an ISO base media file.
    let id = [
        0xbe, 0x7a, 0xcf, 0xcb, 0x97, 0xa9, 0x42, 0xe8, 0x9c, 0x71, 0x99, 0x94, 0x91, 0xe3, 0xaf,
        0xac,
    ];
    let packet = format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/"
      photoshop:City="{city}"/>
  </rdf:RDF>
</x:xmpmeta>"#
    );
    media_box(b"uuid", &[&id, packet.as_bytes()].concat())
}

fn image_data() -> Vec<u8> {
    media_box(b"mdat", &[7; 5000])
}

/// The first is read without its image data, the others as every file: `cr3_layout.rs` tests which
/// of these forms gets the option.
#[test]
fn the_xmp_of_a_cr3_is_read_before_and_after_the_image_data() {
    let mut et = exiftool();
    let dir = temp_dir("cr3-xmp");
    let city = |city: &str| Some((text(city), Origin::XmpEmbedded));
    for (name, boxes) in [
        ("before.cr3", [xmp_box("Lund"), image_data(), Vec::new()]),
        ("after.cr3", [image_data(), xmp_box("Lund"), Vec::new()]),
        ("between.cr3", [image_data(), xmp_box("Lund"), image_data()]),
    ] {
        let file = dir.join(name);
        std::fs::write(&file, cr3(&boxes)).unwrap();
        let read = read_file(&mut et, &file);
        assert_eq!(get(&read, "photoshop:City"), city("Lund"), "{name}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_batch_split_for_its_cr3_matches_individual_reads() {
    let mut et = exiftool();
    let dir = temp_dir("cr3-batch");
    let file = |name: &str, content: &[u8]| {
        let path = dir.join(name);
        std::fs::write(&path, content).unwrap();
        path
    };
    let fast = file("fast.cr3", &cr3(&[xmp_box("Fast"), image_data()]));
    let upper = file("UPPER.CR3", &cr3(&[xmp_box("Upper"), image_data()]));
    let slow = file("slow.cr3", &cr3(&[image_data(), xmp_box("Slow")]));
    let jpeg = file("räv här.jpg", SMALL);
    let text_cr3 = file("text.cr3", b"not really a raw file");
    write(&mut et, &jpeg, &["-XMP-photoshop:City=Jpeg"]);
    write(
        &mut et,
        &dir.join("fast.xmp"),
        &["-XMP-photoshop:City=Sidecar"],
    );
    write(
        &mut et,
        &dir.join("slow.xmp"),
        &["-XMP-photoshop:Country=Norway"],
    );
    let missing = dir.join("missing.cr3");
    let images = [
        upper.clone(),
        jpeg.clone(),
        missing.clone(),
        fast.clone(),
        slow.clone(),
        upper.clone(),
        text_cr3,
        jpeg.clone(),
    ];
    let batch = et.read_metadata_many(&images, Fallback::Windows1252);
    assert_eq!(batch.len(), images.len());
    let mut cities = Vec::new();
    for ((path, result), image) in batch.into_iter().zip(&images) {
        assert_eq!(&path, image);
        if image == &missing {
            // The message of the first of the two calls is kept.
            let error = result.unwrap_err().to_string().to_ascii_lowercase();
            assert!(error.contains("file not found"), "{error}");
            assert!(error.contains("missing.cr3"), "{error}");
            continue;
        }
        let read = result.unwrap();
        assert_eq!(read, read_file(&mut et, image), "{}", image.display());
        cities.push(get(&read, "photoshop:City"));
    }
    let city = |city: &str, origin| Some((text(city), origin));
    assert_eq!(
        cities,
        [
            city("Upper", Origin::XmpEmbedded),
            city("Jpeg", Origin::XmpEmbedded),
            city("Sidecar", Origin::XmpSidecar),
            city("Slow", Origin::XmpEmbedded),
            city("Upper", Origin::XmpEmbedded),
            None,
            city("Jpeg", Origin::XmpEmbedded),
        ]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
#[ignore = "timing: set PW_FILTER_TIMING_DIR or PW_TESTDATA; run with --ignored --nocapture"]
fn the_filter_read_of_a_real_folder() {
    use std::time::{Duration, Instant};

    let folder = std::env::var_os("PW_FILTER_TIMING_DIR")
        .or_else(|| std::env::var_os("PW_TESTDATA"))
        .expect("set PW_FILTER_TIMING_DIR or PW_TESTDATA to the image folder to measure");
    let mut images: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_file() && rawstride_metadata::supports_rating(path))
        .collect();
    images.sort();
    let first: Vec<_> = images.iter().take(50).cloned().collect();
    let count = first.len() as u32;
    assert!(
        count > 0,
        "The folder selected by PW_FILTER_TIMING_DIR or PW_TESTDATA contains no supported images"
    );
    let mut et = exiftool();
    let fallback = Fallback::Windows1252;
    let mut times = [Duration::ZERO; 3];
    let mut batches = Vec::new();
    for time in &mut times {
        let start = Instant::now();
        let batch = et.read_metadata_many(&first, fallback);
        *time = start.elapsed();
        batches.push(batch);
    }
    times.sort();
    println!(
        "First {count} images, batch median of three: {:?}, {:?} per image",
        times[1],
        times[1] / count
    );
    let start = Instant::now();
    let single: Vec<_> = first
        .iter()
        .map(|path| et.read_metadata(path, fallback))
        .collect();
    let elapsed = start.elapsed();
    println!(
        "First {count} images, individual reads: {elapsed:?}, {:?} per image",
        elapsed / count
    );
    let start = Instant::now();
    let mut slowest = Duration::ZERO;
    let mut failures = Vec::new();
    for chunk in images.chunks(50) {
        let chunk_start = Instant::now();
        let batch = et.read_metadata_many(chunk, fallback);
        slowest = slowest.max(chunk_start.elapsed());
        assert_eq!(batch.len(), chunk.len());
        for (path, result) in batch {
            if let Err(error) = result {
                failures.push((path, error));
            }
        }
    }
    println!(
        "{} images in chunks of 50: {:?} total, {slowest:?} slowest chunk, {} failed",
        images.len(),
        start.elapsed(),
        failures.len()
    );
    for (path, error) in failures {
        println!("{}: {error}", path.display());
    }
    for batch in batches {
        assert_eq!(batch.len(), first.len());
        for ((path, result), (expected, read)) in batch.into_iter().zip(first.iter().zip(&single)) {
            assert_eq!(&path, expected);
            assert_eq!(
                result.as_ref().ok().map(FilterValues::from_metadata),
                read.as_ref().ok().map(FilterValues::from_metadata),
                "{}",
                path.display()
            );
        }
    }
}

/// A missing file is the error ExifTool reports; an unknown extension is `Unsupported`.
#[test]
fn a_missing_file_and_an_unknown_kind_are_errors() {
    let mut et = exiftool();
    let dir = temp_dir("errors");
    match et.read_metadata(&dir.join("missing.jpg"), Fallback::Windows1252) {
        Err(rawstride_metadata::Error::ExifTool(message)) => {
            assert!(message.contains("not found"), "{message}");
        }
        other => panic!("expected an ExifTool error, got {other:?}"),
    }
    let png = dir.join("a.png");
    std::fs::write(&png, b"png").unwrap();
    assert!(matches!(
        et.read_metadata(&png, Fallback::Windows1252),
        Err(rawstride_metadata::Error::Unsupported(_))
    ));
    assert!(!et.is_broken());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first DNG in `PW_TESTDATA`, copied, with a `<basename>.xmp` next to the copy: the sidecar
/// is reported and its value is not used (ADR 0007 §4.1, Q5).
#[test]
#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored"]
fn a_sidecar_next_to_a_real_dng_is_ignored() {
    let Some(testdata) = std::env::var_os("PW_TESTDATA") else {
        panic!("PW_TESTDATA is not set; set it to the real camera test-data folder");
    };
    let testdata = PathBuf::from(testdata);
    let mut dngs: Vec<PathBuf> = std::fs::read_dir(&testdata)
        .unwrap_or_else(|e| panic!("cannot read PW_TESTDATA {}: {e}", testdata.display()))
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|e| e.eq_ignore_ascii_case("dng"))
        })
        .collect();
    dngs.sort();
    let Some(source) = dngs.first() else {
        panic!("no DNG in PW_TESTDATA {}", testdata.display());
    };

    let mut et = exiftool();
    let dir = temp_dir("dng");
    let dng = dir.join("copy.dng");
    std::fs::copy(source, &dng).unwrap();
    let sidecar = dir.join("copy.xmp");
    write(
        &mut et,
        &sidecar,
        &["-XMP-photoshop:City=Från en främmande sidecar"],
    );

    let read = read_file(&mut et, &dng);
    assert_eq!(read.file_notices.len(), 1, "{:?}", read.file_notices);
    match &read.file_notices[0] {
        FileNotice::ForeignSidecarIgnored(path) => {
            assert_eq!(path.file_name(), sidecar.file_name());
        }
        other => panic!("expected ForeignSidecarIgnored, got {other:?}"),
    }
    assert_ne!(
        get(&read, "photoshop:City").map(|(value, _)| value),
        Some(text("Från en främmande sidecar")),
        "the sidecar's value is not used"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file state of a JPEG with IIM City and a written `IPTCDigest` (T87): IIM present, declared
/// UTF-8, the City among its values and the checksum matching.
#[test]
fn the_state_of_a_jpeg_with_iim_has_its_values_charset_and_digest() {
    let mut et = exiftool();
    let (dir, file) = jpeg("state-iim");
    write(
        &mut et,
        &file,
        &[
            "-IPTC:CodedCharacterSet=UTF8",
            "-IPTC:City=Göteborg",
            "-IPTCDigest=new",
        ],
    );

    let state = read_file(&mut et, &file).state;
    assert_eq!(state.kind, FileKind::Jpeg);
    assert!(state.iim_present);
    assert_eq!(state.iim_charset, CodedCharset::Utf8);
    assert!(
        state
            .iim_values
            .contains(&("photoshop:City".to_string(), text("Göteborg"))),
        "{:?}",
        state.iim_values
    );
    assert_eq!(state.digest, IimDigest::Matches);
    assert_eq!(state.exif_present, ExifPresent::default());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file state of a JPEG without IIM (T87): no IIM and no checksum.
#[test]
fn the_state_of_a_jpeg_without_iim_has_no_iim() {
    let mut et = exiftool();
    let (dir, file) = jpeg("state-no-iim");
    write(&mut et, &file, &["-XMP-photoshop:City=Göteborg"]);

    let state = read_file(&mut et, &file).state;
    assert_eq!(state.kind, FileKind::Jpeg);
    assert!(!state.iim_present);
    assert_eq!(state.iim_charset, CodedCharset::Absent);
    assert!(state.iim_values.is_empty(), "{:?}", state.iim_values);
    assert_eq!(state.digest, IimDigest::Missing);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file state of a JPEG with Exif ImageDescription and Artist (T87): only those two fields are
/// present.
#[test]
fn the_state_of_a_jpeg_names_only_the_exif_fields_it_has() {
    let mut et = exiftool();
    let (dir, file) = jpeg("state-exif");
    write(
        &mut et,
        &file,
        &[
            "-IFD0:ImageDescription=Solnedgång",
            "-IFD0:Artist=Anna Åberg",
        ],
    );

    let state = read_file(&mut et, &file).state;
    assert_eq!(
        state.exif_present,
        ExifPresent {
            image_description: true,
            copyright: false,
            artist: true,
            photographer: false,
            image_editor: false,
            rating: false,
            rating_percent: false,
        }
    );
    assert!(!state.iim_present);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file state of a manufacturer RAW with a sidecar (T87): kind `Raw`, no IIM and no Exif
/// fields, because the plan never writes the RAW file.
#[test]
fn the_state_of_a_raw_has_no_iim_and_no_exif() {
    let mut et = exiftool();
    let dir = temp_dir("state-raw");
    let raw = dir.join("TN0001.ARW");
    std::fs::write(&raw, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("TN0001.xmp"),
        &["-XMP-photoshop:City=Göteborg", "-XMP-xmp:Rating=4"],
    );

    let state = read_file(&mut et, &raw).state;
    assert_eq!(state.kind, FileKind::Raw);
    assert!(!state.iim_present);
    assert_eq!(state.iim_charset, CodedCharset::Absent);
    assert!(state.iim_values.is_empty(), "{:?}", state.iim_values);
    assert_eq!(state.digest, IimDigest::Missing);
    assert_eq!(state.exif_present, ExifPresent::default());
    assert_eq!(std::fs::read(&raw).unwrap(), b"not really a raw file");
    let _ = std::fs::remove_dir_all(&dir);
}

/// The file state names the Exif rating fields and, from the primary XMP, `xmp:RatingPercent` and a
/// flat `lr:hierarchicalSubject` (T205, ADR 0007 §6.3 Q16, §8 Q15); a manufacturer RAW takes them
/// from its sidecar and has no Exif fields.
#[test]
fn the_state_names_the_rating_fields_and_a_flat_hierarchy() {
    let mut et = exiftool();
    let (dir, file) = jpeg("state-rating-fields");
    write(
        &mut et,
        &file,
        &[
            "-IFD0:Rating=5",
            "-IFD0:RatingPercent=99",
            "-XMP-xmp:RatingPercent=99",
            "-XMP-lr:HierarchicalSubject=a",
        ],
    );
    let state = read_file(&mut et, &file).state;
    assert!(state.exif_present.rating);
    assert!(state.exif_present.rating_percent);
    assert_eq!(
        state.xmp_present,
        XmpPresent {
            rating_percent: true,
            flat_hierarchical_subject: true,
            // The file has no Keywords.
            own_hierarchical_entries: vec!["a".to_string()],
        }
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = temp_dir("state-rating-fields-raw");
    let raw = dir.join("TN0001.ARW");
    std::fs::write(&raw, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("TN0001.xmp"),
        &["-XMP-xmp:Rating=3", "-XMP-xmp:RatingPercent=50"],
    );
    let state = read_file(&mut et, &raw).state;
    assert!(state.xmp_present.rating_percent);
    assert!(!state.xmp_present.flat_hierarchical_subject);
    assert_eq!(state.exif_present, ExifPresent::default());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The sidecars are found whatever the case of their names, and the path reported is the name as
/// it is in the folder (T95): a DNG `img_1.dng` with `IMG_1.XMP` → `ForeignSidecarIgnored` naming
/// `IMG_1.XMP`.
#[test]
fn a_sidecar_in_another_case_next_to_a_dng_is_reported_by_its_name_in_the_folder() {
    let mut et = exiftool();
    let dir = temp_dir("case-dng");
    let dng = dir.join("img_1.dng");
    std::fs::write(&dng, b"not really a dng file").unwrap();
    write(
        &mut et,
        &dir.join("written.xmp"),
        &["-XMP-photoshop:City=Från en främmande sidecar"],
    );
    std::fs::rename(dir.join("written.xmp"), dir.join("IMG_1.XMP")).unwrap();

    let read = read_file(&mut et, &dng);
    assert_eq!(read.file_notices.len(), 1, "{:?}", read.file_notices);
    match &read.file_notices[0] {
        FileNotice::ForeignSidecarIgnored(path) => {
            assert_eq!(path.file_name(), Some(std::ffi::OsStr::new("IMG_1.XMP")));
            assert_eq!(path.parent(), Some(dir.as_path()));
        }
        other => panic!("expected ForeignSidecarIgnored, got {other:?}"),
    }
    assert_eq!(get(&read, "photoshop:City"), None);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A fake RAW `img_2.arw` reads its sidecar `IMG_2.xmp`; for `x.arw` the sidecar `x.arw.XMP` is
/// reported by its name in the folder and never read (T95).
#[test]
fn a_raw_finds_its_sidecars_whatever_the_case_of_their_names() {
    let mut et = exiftool();
    let dir = temp_dir("case-raw");
    let raw = dir.join("img_2.arw");
    std::fs::write(&raw, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("written.xmp"),
        &["-XMP-photoshop:City=Göteborg"],
    );
    std::fs::rename(dir.join("written.xmp"), dir.join("IMG_2.xmp")).unwrap();

    let read = read_file(&mut et, &raw);
    assert_eq!(
        get(&read, "photoshop:City"),
        Some((text("Göteborg"), Origin::XmpSidecar))
    );
    assert!(read.file_notices.is_empty(), "{:?}", read.file_notices);

    let raw_ext = dir.join("x.arw");
    std::fs::write(&raw_ext, b"not really a raw file").unwrap();
    write(
        &mut et,
        &dir.join("written-ext.xmp"),
        &["-XMP-photoshop:City=Lund"],
    );
    std::fs::rename(dir.join("written-ext.xmp"), dir.join("x.arw.XMP")).unwrap();

    let read = read_file(&mut et, &raw_ext);
    assert_eq!(get(&read, "photoshop:City"), None);
    assert_eq!(read.file_notices.len(), 1, "{:?}", read.file_notices);
    match &read.file_notices[0] {
        FileNotice::ExtSidecarIgnored(path) => {
            assert_eq!(path.file_name(), Some(std::ffi::OsStr::new("x.arw.XMP")));
            assert_eq!(path.parent(), Some(dir.as_path()));
        }
        other => panic!("expected ExtSidecarIgnored, got {other:?}"),
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The time of a read in a folder of 20 000 files (T95): a JPEG next to 20 000 empty files, read
/// ten times; the time per read is printed. Ignored by default (it writes 20 000 files). Run it
/// with `cargo test --workspace --test read -- --ignored --nocapture a_read_in_a_large_folder`.
#[test]
#[ignore = "timing: writes 20 000 files; run with --ignored --nocapture"]
fn a_read_in_a_large_folder() {
    let mut et = exiftool();
    let (dir, file) = jpeg("large-folder");
    for i in 0..20_000 {
        std::fs::write(dir.join(format!("empty-{i:05}.txt")), b"").unwrap();
    }
    write(&mut et, &file, &["-XMP-photoshop:City=Göteborg"]);
    let _ = read_file(&mut et, &file);

    let reads = 10;
    let start = std::time::Instant::now();
    for _ in 0..reads {
        let read = read_file(&mut et, &file);
        assert_eq!(
            get(&read, "photoshop:City"),
            Some((text("Göteborg"), Origin::XmpEmbedded))
        );
    }
    let per_read = start.elapsed() / reads;
    println!("read_metadata in a folder of 20 001 files: {per_read:?} per read ({reads} reads)");
    let _ = std::fs::remove_dir_all(&dir);
}
