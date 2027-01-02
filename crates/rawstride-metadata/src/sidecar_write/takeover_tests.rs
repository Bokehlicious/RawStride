//! Tests of who writes a sidecar, and of ExifTool's writing after RawStride has refused (T728).
//!
//! They go through the five writes themselves and need ExifTool on PATH (or `PW_EXIFTOOL_PL`); they
//! fail with an explanation without it (docs/TESTING.md §4.5). Where the Windows file operations are
//! missing the replace is a plain move ([`crate::safe_write::meanwhile_tests::run_by_hand`]).
//! [`whole`] runs on Windows only.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::tests::*;
use super::*;
use crate::capture_time::{CaptureTimeChange, CaptureTimeReport};
use crate::edit::{Edit, EditReport, PositionEdit, apply_edits};
use crate::reconcile::FileKind;
use crate::safe_write::meanwhile_tests::{
    Folder, Step, no_hooks, no_room, on_copy, on_each, on_nothing, stop_exiftool,
};
use crate::safe_write::{Meanwhile, NoImageCheck, Stage};
use crate::sidecar_build::tests::exiftool;
use crate::sidecar_entries::EntriesRead;
use crate::template_file::TemplateFile;
use crate::value::{StructValue, Value};
use crate::write_plan::WriteNotice;
use crate::{ImageTime, ImageZone, MetadataBackend, RatingChange};

const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
const TRAITS: &str = "Iptc4xmpExt:PersonCharacteristic";
const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
const CONTACT_CITY: &str = "Iptc4xmpCore:CiAdrCity";

/// A JPEG as short as ExifTool takes: its start, a comment, one empty scan and its end.
const SMALL: &[u8] = b"\xff\xd8\xff\xfe\x00\x04ab\xff\xda\x00\x02\x00\xff\xd9";

fn options(writer: SidecarWriter) -> EditOptions {
    EditOptions {
        writer,
        ..EditOptions::default()
    }
}

fn own() -> EditOptions {
    options(SidecarWriter::RawStride)
}

/// The note, taken as the worker takes it.
fn taken(tool: &mut dyn MetadataBackend) -> Option<WriteNote> {
    tool.take_write_note()
}

/// Runs `act` in [`ImageCheck::release`], once in each attempt of either writer, with its number.
struct Other<F> {
    attempts: Cell<usize>,
    act: F,
}

impl<F: Fn(usize)> Other<F> {
    fn new(act: F) -> Self {
        Self {
            attempts: Cell::new(0),
            act,
        }
    }
}

impl<F: Fn(usize)> ImageCheck for Other<F> {
    fn release(&self, _: &Path) {
        self.attempts.set(self.attempts.get() + 1);
        (self.act)(self.attempts.get());
    }

    fn release_for_move(&self, _: &Path) {}

    fn check_copy(&self, _: &Path, _: &Path, _: FileKind) -> Result<(), String> {
        Ok(())
    }
}

/// Who made the copies of this thread's writes from now on, in their order.
fn copies() -> Rc<RefCell<Vec<SidecarWriter>>> {
    let copies = Rc::new(RefCell::new(Vec::new()));
    let seen = Rc::clone(&copies);
    on_each(move |step, _| match step {
        Step::Begun => seen.borrow_mut().push(SidecarWriter::ExifTool),
        Step::Written => *seen.borrow_mut().last_mut().unwrap() = SidecarWriter::RawStride,
        _ => {}
    });
    copies
}

/// Every way in which RawStride refuses a write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Refused {
    /// The sidecar is too large.
    TooLarge,
    /// The engine does not know how it is built.
    Unknown,
    /// The engine does not change one of the properties ([`uneditable`]).
    ByExifTool,
    Panicked,
    /// The panic came later, when the changes were settled.
    PanickedLater,
    Copy,
}

const REFUSED: [Refused; 6] = [
    Refused::TooLarge,
    Refused::Unknown,
    Refused::ByExifTool,
    Refused::Panicked,
    Refused::PanickedLater,
    Refused::Copy,
];

impl Refused {
    /// The sidecar, so that a write to it is refused; the engine too from now on, until
    /// [`all_right`].
    fn start(self, body: &str) -> String {
        let text = sidecar(body);
        match self {
            Refused::TooLarge => return format!("{text}<!--{}-->", "x".repeat(MAX_WRITTEN_BYTES)),
            Refused::Unknown => return text.replacen("rdf:about=''", "about=''", 1),
            Refused::ByExifTool => {}
            Refused::Panicked => panic_at(Some(Engine::Read)),
            Refused::PanickedLater => panic_at(Some(Engine::Settle)),
            Refused::Copy => wrong_engine(with_more),
        }
        text
    }

    #[track_caller]
    fn assert_is(self, reason: Option<&RefusalReason>, what: &str) {
        let is_same = match reason {
            Some(RefusalReason::TooLarge(_)) => self == Refused::TooLarge,
            Some(RefusalReason::Unknown(_)) => self == Refused::Unknown,
            Some(RefusalReason::ByExifTool(_)) => self == Refused::ByExifTool,
            Some(RefusalReason::Panicked(_)) => {
                matches!(self, Refused::Panicked | Refused::PanickedLater)
            }
            Some(RefusalReason::Copy(_)) => self == Refused::Copy,
            Some(RefusalReason::NotInSidecar | RefusalReason::NotFound(_)) | None => false,
        };
        assert!(is_same, "{what}: {reason:?}");
    }

    /// The writers whose copies are made: ExifTool's alone when no copy of RawStride's was.
    fn copies(self) -> Vec<SidecarWriter> {
        match self {
            Refused::Copy => vec![SidecarWriter::RawStride, SidecarWriter::ExifTool],
            _ => vec![SidecarWriter::ExifTool],
        }
    }
}

fn all_right() {
    panic_at(None);
    right_engine();
}

/// The engine's bytes with a value that nobody asked for.
fn with_more(bytes: Vec<u8>) -> Vec<u8> {
    let text = String::from_utf8(bytes).unwrap();
    let (before, after) = text.rsplit_once("</rdf:Description>").unwrap();
    let more = "<photoshop:Source xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/'>x\
                </photoshop:Source>";
    format!("{before}{more}</rdf:Description>{after}").into_bytes()
}

/// A property with a text and a comment, which the engine does not change and ExifTool does.
fn uneditable(id: &str, text: &str) -> String {
    format!("<{id}>{text}<!--x--></{id}>")
}

/// One of the app's writes; its whole answer as text.
type Write =
    fn(&mut ExifTool, &Path, &EditOptions, &dyn ImageCheck, &Journal) -> Result<String, EditError>;

/// The writes by name.
const WRITES: [(&str, Write); 6] = [
    ("rating", rating),
    ("edits", edits),
    ("position", matched),
    ("template", template),
    ("orientation", orientation),
    ("capture time", capture_time),
];

fn rating(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let change = RatingChange {
        stars: Some(Some(4)),
        label: Some(Some("Green".to_owned())),
    };
    let report = tool.write_rating_safely(image, &change, options, checks, journal)?;
    Ok(format!("{report:?}"))
}

fn edits(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let report =
        tool.write_edits_safely(image, &[top_city("Our City")], options, checks, journal)?;
    Ok(format!("{report:?}"))
}

fn matched(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let edits = [Edit::MatchedPosition {
        position: PositionEdit {
            latitude: "59.5".to_owned(),
            longitude: "-18.25".to_owned(),
            altitude: None,
        },
        capture_time: ImageTime {
            year: 2026,
            month: 5,
            day: 1,
            hour: 10,
            minute: 0,
            second: 0,
            nanosecond: 0,
            zone: ImageZone::Missing,
        },
        keep_existing: false,
    }];
    let report = tool.write_edits_safely(image, &edits, options, checks, journal)?;
    Ok(format!("{report:?}"))
}

fn template_of(fields: &[(&str, Value)]) -> TemplateFile {
    let owned = |(id, value): &(&str, Value)| ((*id).to_owned(), value.clone());
    TemplateFile::new(fields.iter().map(owned).collect(), Vec::new())
}

fn template(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let template = template_of(&[("photoshop:Credit", text("Our Credit"))]);
    let report = tool.apply_template_file_safely(image, &template, options, checks, journal)?;
    Ok(format!("{report:?}"))
}

fn orientation(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let report = tool.write_orientation_safely(image, 6, options, checks, journal)?;
    Ok(format!("{report:?}"))
}

fn capture_time(
    tool: &mut ExifTool,
    image: &Path,
    options: &EditOptions,
    checks: &dyn ImageCheck,
    journal: &Journal,
) -> Result<String, EditError> {
    let change = CaptureTimeChange {
        expected: "2026:05:01 10:00:00".to_owned(),
        shift_seconds: 3600,
        zone_minutes: Some(120),
    };
    let report = tool.write_capture_time_safely(image, &change, options, checks, journal)?;
    let is_written = matches!(
        report,
        CaptureTimeReport::Written { .. } | CaptureTimeReport::WrittenAndKept { .. }
    );
    assert!(is_written, "{report:?}");
    Ok(format!("{report:?}"))
}

/// A folder whose RAW has a capture time.
fn folder(tool: &mut ExifTool, name: &str) -> Folder {
    let folder = Folder::new(name);
    // A JPEG's bytes under the RAW's name.
    let jpeg = folder.dir.join("made.jpg");
    std::fs::write(&jpeg, SMALL).unwrap();
    let answer = tool
        .execute(&[
            "-ExifIFD:DateTimeOriginal=2026:05:01 10:00:00".to_owned(),
            "-overwrite_original".to_owned(),
            jpeg.to_string_lossy().into_owned(),
        ])
        .unwrap();
    assert!(answer.contains("1 image files updated"), "{answer}");
    std::fs::remove_file(&folder.raw).unwrap();
    std::fs::rename(&jpeg, &folder.raw).unwrap();
    folder
}

fn text_of(folder: &Folder) -> String {
    String::from_utf8(bytes_of(folder).unwrap()).unwrap()
}

/// Nothing of a write is left in the folder, and the RAW is as it was.
#[track_caller]
fn assert_tidy(folder: &Folder, raw: &[u8], what: &str) {
    folder.assert_clean(what);
    assert!(
        std::fs::read(&folder.raw).unwrap() == raw,
        "{what}: the RAW"
    );
}

const NO_REPORT: Report = Report {
    kept: Vec::new(),
    lost_positions: Vec::new(),
    left: Vec::new(),
    is_position_left: false,
};

/// Every property that [`WRITES`] change, in a form that the engine leaves to ExifTool.
fn all_uneditable() -> String {
    [
        ("xmp:Rating", "1"),
        ("photoshop:City", "Old"),
        ("exif:GPSLatitude", "1,30.0N"),
        ("exif:GPSLongitude", "2,30.0E"),
        ("photoshop:Credit", "Old"),
        ("tiff:Orientation", "1"),
        ("exif:DateTimeOriginal", "2026-05-01T10:00:00"),
    ]
    .map(|(id, text)| match id {
        "tiff:Orientation" => uneditable(id, text).replacen(
            "<tiff:Orientation>",
            "<tiff:Orientation xmlns:tiff='http://ns.adobe.com/tiff/1.0/'>",
            1,
        ),
        _ => uneditable(id, text),
    })
    .concat()
}

/// RawStride writes when it is chosen and can. What it does not change is there byte for byte; ExifTool
/// would have written the whole file in its own form.
#[test]
fn every_write_can_be_rawstrides() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-own");
    let raw = std::fs::read(&folder.raw).unwrap();
    let theirs = "<z:Own   z:a = '1' >\n<!-- theirs --></z:Own>";
    let start = sidecar(theirs);
    for (name, write) in WRITES {
        for start in [None, Some(&start)] {
            let what = format!("{name}, {}", start.is_some());
            put(&folder, start.map(String::as_bytes));
            let copies = copies();
            let answer = write(
                &mut tool,
                &folder.raw,
                &own(),
                &NoImageCheck,
                &folder.journal,
            );
            assert!(answer.unwrap().contains("Written"), "{what}");
            assert_eq!(*copies.borrow(), [SidecarWriter::RawStride], "{what}");
            let note = WriteNote {
                writer: Some(SidecarWriter::RawStride),
                refusal: None,
                report: NO_REPORT,
            };
            assert_eq!(taken(&mut tool), Some(note), "{what}");
            assert_eq!(taken(&mut tool), None, "{what}");
            assert_eq!(text_of(&folder).contains(theirs), start.is_some(), "{what}");
            assert_tidy(&folder, &raw, &what);

            // Once more: there is nothing to write, except that the time moves again.
            if name != "capture time" {
                let written = bytes_of(&folder);
                let answer = write(
                    &mut tool,
                    &folder.raw,
                    &own(),
                    &NoImageCheck,
                    &folder.journal,
                );
                assert!(answer.unwrap().contains("Unchanged"), "{what}");
                let note = taken(&mut tool).unwrap();
                assert_eq!((note.writer, note.refusal), (None, None), "{what}");
                assert!(bytes_of(&folder) == written, "{what}");
            }
        }
    }
}

/// A product with one Identifier, which ExifTool cannot write (T724), is written by RawStride and read
/// back.
#[test]
fn a_products_only_identifier_is_written() {
    const PRODUCTS: &str = "Iptc4xmpExt:ProductInImage";
    const IDENTIFIER: &str = "Iptc4xmpExt:ProductId";
    let mut tool = exiftool();
    let folder = Folder::new("takeover-identifier");
    let identifiers = |count: usize| {
        let all = ["https://example.com/1", "https://example.com/2"];
        texts(all.get(..count).unwrap())
    };
    for start in [None, Some(sidecar(""))] {
        for count in [1, 2] {
            let what = format!("{count}, {}", start.is_some());
            put(&folder, start.as_deref().map(str::as_bytes));
            let product = StructValue {
                fields: vec![
                    ("Iptc4xmpExt:ProductGTIN".to_owned(), text("7")),
                    (IDENTIFIER.to_owned(), identifiers(count)),
                ],
            };
            let edits = [whole_property(PRODUCTS, Value::StructList(vec![product]))];
            tool.write_edits_safely(&folder.raw, &edits, &own(), &NoImageCheck, &folder.journal)
                .unwrap();
            let note = taken(&mut tool).unwrap();
            assert_eq!(note.writer, Some(SidecarWriter::RawStride), "{what}");
            assert_eq!(note.refusal, None, "{what}");
            let read = tool
                .read_metadata(&folder.raw, own().fallback)
                .unwrap()
                .reconciled
                .metadata;
            let Some(Value::StructList(products)) = read.get(PRODUCTS).map(|stored| &stored.value)
            else {
                panic!("{what}: no product");
            };
            let read: Vec<_> = products
                .iter()
                .flat_map(|product| &product.fields)
                .filter(|(id, _)| id == IDENTIFIER)
                .map(|(_, value)| value.clone())
                .collect();
            assert_eq!(read, [identifiers(count)], "{what}");
        }
    }
}

/// After every refusal ExifTool makes the write, and the sidecar is byte for byte the one that it
/// makes when it is chosen; so is the answer.
#[test]
fn every_refused_write_is_made_by_exiftool() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-refused");
    let raw = std::fs::read(&folder.raw).unwrap();
    for (name, write) in WRITES {
        for refused in REFUSED {
            let bodies = match refused {
                Refused::ByExifTool => vec![Some(all_uneditable())],
                Refused::TooLarge | Refused::Unknown => vec![Some(String::new())],
                _ => vec![None, Some(all_uneditable().replace("<!--x-->", ""))],
            };
            for body in bodies {
                let what = format!("{name}, {refused:?}, {}", body.is_some());
                let start = refused.start(body.as_deref().unwrap_or_default());
                let start = body.map(|_| start.as_bytes().to_vec());
                let mut results = Vec::new();
                for writer in [SidecarWriter::ExifTool, SidecarWriter::RawStride] {
                    put(&folder, start.as_deref());
                    let copies = copies();
                    let answer = write(
                        &mut tool,
                        &folder.raw,
                        &options(writer),
                        &NoImageCheck,
                        &folder.journal,
                    );
                    let answer = answer.unwrap_or_else(|error| panic!("{what}: {error}"));
                    assert!(answer.contains("Written"), "{what}: {answer}");
                    let note = taken(&mut tool).unwrap();
                    assert_eq!(note.writer, Some(SidecarWriter::ExifTool), "{what}");
                    assert_eq!(note.report, NO_REPORT, "{what}");
                    if writer == SidecarWriter::RawStride {
                        refused.assert_is(note.refusal.as_ref(), &what);
                        assert_eq!(*copies.borrow(), refused.copies(), "{what}");
                    } else {
                        assert_eq!(note.refusal, None, "{what}");
                        assert_eq!(*copies.borrow(), [SidecarWriter::ExifTool], "{what}");
                    }
                    assert_tidy(&folder, &raw, &what);
                    results.push((answer, bytes_of(&folder)));
                }
                assert_eq!(results[0].0, results[1].0, "{what}");
                assert!(results[0].1 == results[1].1, "{what}: the sidecar");
                assert!(results[0].1 != start, "{what}");
                all_right();
            }
        }
    }
}

/// A failure is the write's answer: ExifTool makes no attempt, and nothing is noted.
#[test]
fn no_failure_is_followed_by_exiftool() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-failed");
    let raw = std::fs::read(&folder.raw).unwrap();
    let start = sidecar("");
    let start = start.as_bytes();
    for (name, write) in WRITES {
        for failure in [
            "disk",
            "stopped",
            "stopped later",
            "copy",
            "copy gone",
            "sidecar",
        ] {
            let what = format!("{name}, {failure}");
            put(&folder, Some(start));
            // A note that must not stay.
            tool.note_write(WriteNote {
                writer: Some(SidecarWriter::ExifTool),
                refusal: None,
                report: NO_REPORT,
            });
            no_hooks();
            let sidecar = folder.sidecar.clone();
            match failure {
                "disk" => no_room(),
                "stopped" => stop_exiftool(Step::ReadBack),
                "stopped later" => stop_exiftool(Step::Begun),
                "copy" => on_copy(Step::ReadBack, |copy| std::fs::write(copy, "x").unwrap()),
                "copy gone" => on_copy(Step::ReadBack, |copy| std::fs::remove_file(copy).unwrap()),
                _ => on_copy(Step::ReadBack, move |_| {
                    std::fs::remove_file(&sidecar).unwrap()
                }),
            }
            let other = Other::new(|_| {});
            let result = write(&mut tool, &folder.raw, &own(), &other, &folder.journal);
            no_hooks();
            let Err(EditError::Write(error)) = result else {
                panic!("{what}: {result:?}")
            };
            assert_eq!(other.attempts.get(), 1, "{what}: {error}");
            assert_eq!(taken(&mut tool), None, "{what}");
            assert_tidy(&folder, &raw, &what);
            let left = (failure != "sidecar").then_some(start);
            assert!(bytes_of(&folder).as_deref() == left, "{what}");
            if tool.is_broken() {
                tool = exiftool();
            }
        }
    }
}

/// ExifTool's own attempt after a refusal fails: that is the answer, and nothing is noted.
#[test]
fn both_writers_may_say_no() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-both");
    let raw = std::fs::read(&folder.raw).unwrap();
    // ExifTool warns of this list's type when the property is set, and its copy is not accepted.
    let licensor = "plus:Licensor";
    let start = Refused::Copy.start(&list(
        licensor,
        &["<plus:LicensorName>N</plus:LicensorName>"],
    ));
    put(&folder, Some(start.as_bytes()));
    let name = StructValue {
        fields: vec![("plus:LicensorName".to_owned(), text("New"))],
    };
    let copies = copies();
    let result = tool.write_edits_safely(
        &folder.raw,
        &[whole_property(licensor, Value::StructList(vec![name]))],
        &own(),
        &NoImageCheck,
        &folder.journal,
    );
    all_right();
    let Err(EditError::Write(error)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(*copies.borrow(), Refused::Copy.copies(), "{error}");
    assert_eq!(taken(&mut tool), None);
    assert!(bytes_of(&folder).as_deref() == Some(start.as_bytes()));
    assert_tidy(&folder, &raw, "a warning");

    // ExifTool stops at its own copy.
    let start = Refused::Unknown.start("");
    put(&folder, Some(start.as_bytes()));
    stop_exiftool(Step::Begun);
    let other = Other::new(|_| {});
    let result = rating(&mut tool, &folder.raw, &own(), &other, &folder.journal);
    no_hooks();
    assert!(matches!(result, Err(EditError::Write(_))), "{result:?}");
    assert_eq!(other.attempts.get(), 1);
    assert_eq!(taken(&mut tool), None);
    assert!(bytes_of(&folder).as_deref() == Some(start.as_bytes()));
    assert_tidy(&folder, &raw, "stopped");
}

/// The values of the sidecar as a write reads them.
fn now(tool: &mut ExifTool, folder: &Folder) -> Metadata {
    planned(tool, folder, |_| {}).1
}

fn entries(metadata: &Metadata, id: &str) -> EntriesRead {
    EntriesRead::clone(metadata.entries_read(id).unwrap())
}

#[track_caller]
fn edit(
    tool: &mut ExifTool,
    folder: &Folder,
    edits: &[Edit],
    what: &str,
) -> (EditReport, WriteNote) {
    let result =
        tool.write_edits_safely(&folder.raw, edits, &own(), &NoImageCheck, &folder.journal);
    let report = result.unwrap_or_else(|error| panic!("{what}: {error}"));
    folder.assert_clean(what);
    (report, taken(tool).expect(what))
}

#[track_caller]
fn assert_left(note: &WriteNote, expected: &[(&str, LeftReason)], what: &str) {
    let mut left = Vec::new();
    for list in &note.report.left {
        assert_eq!((&list.texts, list.field), (&Vec::new(), None), "{what}");
        left.push((list.property, list.reason));
    }
    assert_eq!(left, expected, "{what}");
    assert_eq!(note.report.kept, [], "{what}");
}

/// A field with a text.
fn field(id: &str, value: &str) -> StructValue {
    StructValue {
        fields: vec![(id.to_owned(), text(value))],
    }
}

/// Each property with a detail that ExifTool would lose, at every depth, and its change.
fn with_details() -> Vec<(&'static str, &'static str, String, Value)> {
    let seat = "<z:Seat>7</z:Seat>";
    let person = |inner: &str| {
        format!(
            "<Iptc4xmpExt:PersonName><rdf:Alt><rdf:li xml:lang='x-default'>P</rdf:li></rdf:Alt>\
             </Iptc4xmpExt:PersonName>{inner}"
        )
    };
    let name = StructValue {
        fields: vec![(
            "Iptc4xmpExt:PersonName".to_owned(),
            languages(&[("x-default", "New")]),
        )],
    };
    let cv = format!("<Iptc4xmpExt:CvTermId>https://example.com/a</Iptc4xmpExt:CvTermId>{seat}");
    let title = StructValue {
        fields: vec![(
            "Iptc4xmpExt:AOTitle".to_owned(),
            languages(&[("x-default", "New")]),
        )],
    };
    let places = Value::StructList(vec![city("New"), city("B")]);
    let contact = |more: &str| {
        format!(
            "<{CONTACT} rdf:parseType='Resource'><{CONTACT_CITY}>A</{CONTACT_CITY}>{more}</{CONTACT}>"
        )
    };
    let unreadable = "<Iptc4xmpExt:AODateCreated>1880-1890</Iptc4xmpExt:AODateCreated>\
                      <Iptc4xmpExt:AOSource>S</Iptc4xmpExt:AOSource>";
    vec![
        (
            "the first place",
            CREATED,
            list(
                CREATED,
                &[&place("A", "7"), "<Iptc4xmpExt:City>B</Iptc4xmpExt:City>"],
            ),
            places.clone(),
        ),
        (
            "a later place",
            SHOWN,
            list(
                SHOWN,
                &["<Iptc4xmpExt:City>A</Iptc4xmpExt:City>", &place("B", "7")],
            ),
            places,
        ),
        (
            "a person",
            PERSONS,
            list(PERSONS, &[&person(seat)]),
            Value::StructList(vec![name.clone()]),
        ),
        (
            "a list inside a person",
            PERSONS,
            list(PERSONS, &[&person(&list(TRAITS, &[&cv]))]),
            Value::StructList(vec![name]),
        ),
        (
            "an artwork",
            ARTWORKS,
            list(
                ARTWORKS,
                &[&format!(
                    "<Iptc4xmpExt:AOSource>S</Iptc4xmpExt:AOSource>{seat}"
                )],
            ),
            Value::StructList(vec![title.clone()]),
        ),
        (
            "an unreadable date in an artwork",
            ARTWORKS,
            list(ARTWORKS, &[unreadable]),
            Value::StructList(vec![title]),
        ),
        (
            "the contact info",
            CONTACT,
            contact("<z:Seat>7</z:Seat>"),
            Value::Struct(field(CONTACT_CITY, "New")),
        ),
        (
            "a structure in the contact info",
            CONTACT,
            contact("<z:Row rdf:parseType='Resource'><z:Seat>7</z:Seat></z:Row>"),
            Value::Struct(field(CONTACT_CITY, "New")),
        ),
    ]
}

/// A detail that RawStride does not know stays after every refusal, at every depth, and the rest is
/// written; when the property is cleared as a whole it goes (Q-E40).
#[test]
fn a_detail_that_exiftool_would_lose_stays_after_every_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-details");
    for (name, id, body, value) in with_details() {
        for refused in REFUSED {
            let what = format!("{name}, {refused:?}");
            let start = refused.start(&format!("{body}{}", uneditable(TOP_CITY, "Old")));
            put(&folder, Some(start.as_bytes()));
            if refused == Refused::Copy {
                // The engine changes the city there.
                put(&folder, Some(start.replace("<!--x-->", "").as_bytes()));
            }
            let window = now(&mut tool, &folder);
            let old = entries(&window, id);
            // Said to come from the old entries, so that RawStride itself would keep the detail.
            let change = match value.clone() {
                Value::StructList(entries) => {
                    let entries = entries.into_iter().enumerate();
                    numbered(
                        &window,
                        id,
                        entries.map(|(n, entry)| (entry, Some(n))).collect(),
                    )
                }
                value => whole_property(id, value),
            };
            let (report, note) = edit(&mut tool, &folder, &[change, top_city("X")], &what);
            assert!(report.report.kept().is_none(), "{what}");
            refused.assert_is(note.refusal.as_ref(), &what);
            assert_eq!(note.writer, Some(SidecarWriter::ExifTool), "{what}");
            // RawStride had looked at the changes, and the inner list was not said to be removed.
            let is_told = matches!(refused, Refused::ByExifTool | Refused::Copy);
            let reason = if is_told && name == "a list inside a person" {
                LeftReason::NoPair
            } else {
                LeftReason::WouldBeLost
            };
            assert_left(&note, &[(id, reason)], &what);
            assert!(!note.report.is_position_left, "{what}");
            let after = now(&mut tool, &folder);
            assert_eq!(entries(&after, id), old, "{what}");
            assert_eq!(after.get(TOP_CITY).unwrap().value, text("X"), "{what}");

            // Cleared as a whole; the contact info also by its last field that is shown.
            let start = bytes_of(&folder);
            let mut clears = vec![clear(id)];
            if id == CONTACT {
                clears.push(Edit::Clear {
                    property: id.to_owned(),
                    field: Some(CONTACT_CITY.to_owned()),
                });
            }
            for clear in clears {
                put(&folder, start.as_deref());
                let (_, note) = edit(&mut tool, &folder, &[clear, top_city("Y")], &what);
                assert_left(&note, &[], &what);
                let after = now(&mut tool, &folder);
                assert_eq!(after.entries_read(id), None, "{what}");
                assert_eq!(after.get(TOP_CITY).unwrap().value, text("Y"), "{what}");
            }
            all_right();
        }
    }
}

/// A known text that is only empty is nothing to lose: ExifTool writes the property.
#[test]
fn an_empty_known_text_is_no_reason_to_leave_a_list() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-empty");
    let a = "<Iptc4xmpExt:City>A</Iptc4xmpExt:City>\
             <Iptc4xmpExt:Sublocation></Iptc4xmpExt:Sublocation>";
    let art = "<Iptc4xmpExt:AOSource>S</Iptc4xmpExt:AOSource>\
               <Iptc4xmpExt:AODateCreated></Iptc4xmpExt:AODateCreated>";
    let source = field("Iptc4xmpExt:AOSource", "New");
    for (id, body, value) in [
        (SHOWN, list(SHOWN, &[a]), city("New")),
        (ARTWORKS, list(ARTWORKS, &[art]), source),
    ] {
        for refused in [Refused::Unknown, Refused::Copy] {
            let what = format!("{id}, {refused:?}");
            put(&folder, Some(refused.start(&body).as_bytes()));
            let window = now(&mut tool, &folder);
            assert!(!entries(&window, id).entries[0].empty.is_empty(), "{what}");
            let change = numbered(&window, id, vec![(value.clone(), Some(0))]);
            let (_, note) = edit(&mut tool, &folder, &[change], &what);
            all_right();
            refused.assert_is(note.refusal.as_ref(), &what);
            assert_left(&note, &[], &what);
            assert_eq!(
                entries(&now(&mut tool, &folder), id).entries[0].value,
                value
            );
        }
    }
}

/// The image's position and the first place's, as ExifTool gives them.
fn positions(tool: &mut ExifTool, folder: &Folder) -> [Option<String>; 2] {
    let file = tool.read_sidecar(&folder.sidecar).unwrap();
    let place = file
        .get("XMP-iptcExt:LocationCreated")
        .and_then(|places| places.get(0))
        .and_then(|first| first.get("GPSLatitude"));
    [file.get("XMP-exif:GPSLatitude"), place].map(|json| json.and_then(scalar_text))
}

/// When the places are left the image's position is left too, whatever refused the write: set,
/// removed, or only in the place.
#[test]
fn the_position_is_left_with_the_places() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-position");
    let seat = place("A", "7");
    let both = format!("{AT}{}", list(CREATED, &[&format!("{seat}{AT}")]));
    let in_place = list(CREATED, &[&format!("{seat}{AT}")]);
    let none = list(CREATED, &[&seat]);
    let remove = Edit::Position {
        position: None,
        keep_other: false,
    };
    let set = position("3", "4", Some("5"));
    for (name, body, change, is_asked) in [
        ("set", &both, &set, true),
        ("set in a place", &in_place, &set, true),
        ("set without one", &none, &set, true),
        ("removed", &both, &remove, true),
        ("removed from a place", &in_place, &remove, true),
    ] {
        for refused in REFUSED {
            let what = format!("{name}, {refused:?}");
            let mut start = refused.start(&format!("{body}{}", uneditable(TOP_CITY, "Old")));
            if refused == Refused::Copy {
                start = start.replace("<!--x-->", "");
            }
            put(&folder, Some(start.as_bytes()));
            let old = positions(&mut tool, &folder);
            let old_place = entries(&now(&mut tool, &folder), CREATED);
            let (_, note) = edit(&mut tool, &folder, &[change.clone(), top_city("X")], &what);
            refused.assert_is(note.refusal.as_ref(), &what);
            assert_left(&note, &[(CREATED, LeftReason::WouldBeLost)], &what);
            assert_eq!(note.report.is_position_left, is_asked, "{what}");
            assert_eq!(note.report.lost_positions, [], "{what}");
            assert_eq!(positions(&mut tool, &folder), old, "{what}");
            let after = now(&mut tool, &folder);
            assert_eq!(entries(&after, CREATED), old_place, "{what}");
            assert_eq!(after.get(TOP_CITY).unwrap().value, text("X"), "{what}");

            // The position alone: nothing is left to write, and that is still told.
            let mut start = refused.start(body);
            if refused == Refused::ByExifTool {
                let nested = "<z:Seat>7</z:Seat>";
                start = start.replace(nested, "<z:Seat>7<!--x--></z:Seat>");
                start = start.replace("1,30.0N<", "1,30.0N<!--x--><");
            }
            put(&folder, Some(start.as_bytes()));
            let (report, note) = edit(&mut tool, &folder, std::slice::from_ref(change), &what);
            all_right();
            if note.refusal.is_none() {
                // Nothing there was in a form that the engine does not change.
                assert_eq!(refused, Refused::ByExifTool, "{what}");
                continue;
            }
            assert_eq!(report.report, WriteReport::Unchanged, "{what}");
            assert_eq!(report.notices, [], "{what}");
            assert_eq!(note.writer, None, "{what}");
            assert!(note.report.is_position_left, "{what}");
            assert_left(&note, &[(CREATED, LeftReason::WouldBeLost)], &what);
            assert!(
                bytes_of(&folder).as_deref() == Some(start.as_bytes()),
                "{what}"
            );
        }
    }
}

/// A list that another program changed after the edit was begun is left by ExifTool too, and the
/// position with it, whether or not RawStride came to look at it before it refused.
#[test]
fn a_changed_list_is_left_after_every_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-changed");
    let of = |city: &str| {
        let places = list(CREATED, &[&format!("<{CITY}>{city}</{CITY}>{AT}")]);
        format!("{AT}{places}{}", uneditable(TOP_CITY, "Old"))
    };
    put(&folder, Some(sidecar(&of("A")).as_bytes()));
    let window = now(&mut tool, &folder);
    let change = numbered(&window, CREATED, vec![(city("X"), Some(0))]);
    for refused in REFUSED {
        let what = format!("{refused:?}");
        let mut start = refused.start(&of("Theirs"));
        if refused == Refused::Copy {
            start = start.replace("<!--x-->", "");
        }
        put(&folder, Some(start.as_bytes()));
        let old = entries(&now(&mut tool, &folder), CREATED);
        let at = positions(&mut tool, &folder);
        assert!(at[0].is_some() && at[0] == at[1], "{what}");
        let edits = [change.clone(), position("3", "4", None), top_city("X")];
        let (_, note) = edit(&mut tool, &folder, &edits, &what);
        all_right();
        refused.assert_is(note.refusal.as_ref(), &what);
        assert_left(&note, &[(CREATED, LeftReason::Changed)], &what);
        assert!(note.report.is_position_left, "{what}");
        let after = now(&mut tool, &folder);
        assert_eq!(entries(&after, CREATED), old, "{what}");
        assert_eq!(positions(&mut tool, &folder), at, "{what}");
        assert_eq!(after.get(TOP_CITY).unwrap().value, text("X"), "{what}");
    }
}

/// The new plan is made from the image's values without the lists that are left: the list with
/// qualifiers stays as it is and is told of, and the other changes are written.
#[test]
fn the_new_plan_has_every_other_change_and_its_notices() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-plan");
    let qualified = "<dc:subject><rdf:Bag><rdf:li rdf:parseType='Resource'>\
                     <rdf:value>one</rdf:value><z:Id>1</z:Id></rdf:li></rdf:Bag></dc:subject>";
    let body = format!(
        "{qualified}{}{}",
        list(CREATED, &[&place("A", "7")]),
        list(SHOWN, &["<Iptc4xmpExt:City>S</Iptc4xmpExt:City>"])
    );
    for refused in [Refused::Unknown, Refused::Panicked, Refused::Copy] {
        let what = format!("{refused:?}");
        put(&folder, Some(refused.start(&body).as_bytes()));
        let edits = [
            whole_property("dc:subject", texts(&["two"])),
            whole_property(CREATED, Value::StructList(vec![city("X")])),
            whole_property(SHOWN, Value::StructList(vec![city("Y")])),
            whole_property("dc:title", languages(&[("x-default", "T")])),
            top_city("X"),
        ];
        let (report, note) = edit(&mut tool, &folder, &edits, &what);
        all_right();
        refused.assert_is(note.refusal.as_ref(), &what);
        let [left] = &note.report.left[..] else {
            panic!("{what}: {note:?}")
        };
        assert_eq!(left.property, CREATED, "{what}");
        let kept = WriteNotice::QualifiersKept {
            property: "dc:subject".to_owned(),
        };
        assert_eq!(report.notices, [kept], "{what}");
        let now_there = now(&mut tool, &folder);
        assert!(text_of(&folder).contains("<z:Id>1</z:Id>"), "{what}");
        assert!(text_of(&folder).contains("<z:Seat>7</z:Seat>"), "{what}");
        assert_eq!(entries(&now_there, SHOWN).entries[0].value, city("Y"));
        assert_eq!(now_there.get(TOP_CITY).unwrap().value, text("X"), "{what}");
        assert!(now_there.get("dc:title").is_some(), "{what}");
    }
}

/// Every list with a detail to lose is left, not only one, and the image's position is written when
/// the places are not among them.
#[test]
fn several_lists_are_left_and_the_position_is_written() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-several");
    let of = |wanted: &str| {
        let mut all = with_details().into_iter();
        let (_, id, body, value) = all.find(|(name, ..)| *name == wanted).unwrap();
        (id, body, value)
    };
    let (person, artwork) = (of("a person"), of("an artwork"));
    let place = list(CREATED, &[&format!("<{CITY}>A</{CITY}>{AT}")]);
    let body = format!("{}{}{AT}{place}", person.1, artwork.1);
    for refused in [Refused::Unknown, Refused::Panicked, Refused::Copy] {
        let what = format!("{refused:?}");
        put(&folder, Some(refused.start(&body).as_bytes()));
        let old = now(&mut tool, &folder);
        let at = positions(&mut tool, &folder);
        let edits = [
            whole_property(person.0, person.2.clone()),
            whole_property(artwork.0, artwork.2.clone()),
            position("3", "4", None),
        ];
        let (_, note) = edit(&mut tool, &folder, &edits, &what);
        all_right();
        refused.assert_is(note.refusal.as_ref(), &what);
        let mut left: Vec<_> = note.report.left.iter().map(|list| list.property).collect();
        left.sort_unstable();
        let mut expected = [person.0, artwork.0];
        expected.sort_unstable();
        assert_eq!(left, expected, "{what}");
        assert!(!note.report.is_position_left, "{what}");
        let after = now(&mut tool, &folder);
        for id in expected {
            assert_eq!(entries(&after, id), entries(&old, id), "{what}");
        }
        let new = positions(&mut tool, &folder);
        assert!(new[0] != at[0] && new[0] == new[1], "{what}: {new:?}");
    }
}

/// A change after RawStride's reading, before its refusal, is one between the attempts too: ExifTool
/// compares the sidecar with the one that the values were read from.
#[test]
fn a_change_before_the_refusal_is_seen_by_exiftool() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-before");
    let theirs = sidecar("<photoshop:Headline>Theirs</photoshop:Headline>");
    for (name, write) in WRITES {
        for start in [None, Some(sidecar(""))] {
            let what = format!("{name}, {}", start.is_some());
            put(&folder, start.as_deref().map(str::as_bytes));
            let (path, text, is_first) = (folder.sidecar.clone(), theirs.clone(), Cell::new(true));
            wrong_engine(move |bytes| {
                if !is_first.replace(false) {
                    return bytes;
                }
                std::fs::write(&path, &text).unwrap();
                vec![b' '; MAX_WRITTEN_BYTES + 1]
            });
            let result = write(
                &mut tool,
                &folder.raw,
                &own(),
                &NoImageCheck,
                &folder.journal,
            );
            all_right();
            assert!(result.unwrap().contains("Written"), "{what}");
            assert!(tool.take_started_over(), "{what}");
            let note = taken(&mut tool).unwrap();
            assert_eq!(note.writer, Some(SidecarWriter::RawStride), "{what}");
            assert!(text_of(&folder).contains(">Theirs<"), "{what}");
        }
    }
}

/// ExifTool takes the positions of the later places away when it writes the places. That is told also
/// when the refusal came before RawStride looked at them, and not of an entry that was removed.
#[test]
fn a_later_places_lost_position_is_told_after_every_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-lost");
    let of = |city: &str| format!("<{CITY}>{city}</{CITY}>{AT}");
    let body = format!(
        "{}{}",
        list(CREATED, &[&of("A"), &of("B")]),
        uneditable(TOP_CITY, "Old")
    );
    for refused in REFUSED {
        // The last time the places are cleared first: what is written then is new.
        for (keeps_b, is_cleared) in [(true, false), (false, false), (true, true)] {
            let what = format!("{refused:?}, {keeps_b}, {is_cleared}");
            let mut start = refused.start(&body);
            if refused == Refused::Copy {
                start = start.replace("<!--x-->", "");
            }
            put(&folder, Some(start.as_bytes()));
            let mut places = vec![city("X")];
            if keeps_b {
                places.push(city("B"));
            }
            let edits = [
                clear(CREATED),
                whole_property(CREATED, Value::StructList(places)),
                top_city("X"),
            ];
            let edits = &edits[usize::from(!is_cleared)..];
            let (_, note) = edit(&mut tool, &folder, edits, &what);
            all_right();
            refused.assert_is(note.refusal.as_ref(), &what);
            assert_left(&note, &[], &what);
            let lost = &note.report.lost_positions;
            if keeps_b && !is_cleared {
                assert_eq!(lost.len(), 1, "{what}: {lost:?}");
                assert_eq!(lost[0].texts, ["B"], "{what}");
                assert_eq!(lost[0].details.len(), 2, "{what}");
            } else {
                assert_eq!(lost.len(), 0, "{what}: {lost:?}");
            }
            let places = entries(&now(&mut tool, &folder), CREATED);
            assert_eq!(places.entries.len(), if keeps_b { 2 } else { 1 }, "{what}");
            if keeps_b {
                assert_eq!(places.entries[1].value, city("B"), "{what}");
            }
        }
    }
}

/// A template sets the City of the first place, and a later place has only a detail that RawStride
/// does not know: RawStride keeps that place; after a refusal the places are left; ExifTool alone
/// writes as it always has.
#[test]
fn a_template_keeps_a_place_that_shows_no_text() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-template");
    let detail = "<z:Seat>7</z:Seat>";
    let body = list(CREATED, &["<Iptc4xmpExt:City>A</Iptc4xmpExt:City>", detail]);
    let template = template_of(&[
        ("photoshop:Credit", text("Us")),
        (CREATED, Value::StructList(vec![city("X")])),
    ]);
    {
        let mut apply = |options: &EditOptions| {
            let checks = &NoImageCheck;
            tool.apply_template_file_safely(
                &folder.raw,
                &template,
                options,
                checks,
                &folder.journal,
            )
            .unwrap();
            taken(&mut tool).unwrap()
        };
        let start = sidecar(&body);
        put(&folder, Some(start.as_bytes()));
        let note = apply(&own());
        assert_eq!(note.writer, Some(SidecarWriter::RawStride));
        assert!(text_of(&folder).contains(detail));
        assert_eq!(note.report.left, []);
        assert!(text_of(&folder).contains(">X<"));

        for refused in [Refused::Unknown, Refused::Panicked, Refused::Copy] {
            put(&folder, Some(refused.start(&body).as_bytes()));
            let note = apply(&own());
            all_right();
            refused.assert_is(note.refusal.as_ref(), "a template");
            assert_eq!(note.report.left.len(), 1);
            let now = text_of(&folder);
            assert!(now.contains(detail) && now.contains(">A<") && now.contains(">Us<"));
        }

        put(&folder, Some(start.as_bytes()));
        let note = apply(&EditOptions::default());
        assert_eq!(note.writer, Some(SidecarWriter::ExifTool));
        assert_eq!((note.refusal, note.report), (None, NO_REPORT));
        let now = text_of(&folder);
        assert!(!now.contains(detail) && now.contains(">X<"));
    }
}

/// Another program saves the sidecar between RawStride's attempt and ExifTool's: the write starts
/// over once, with RawStride again. Its change stays.
#[test]
fn a_change_between_the_attempts_starts_the_write_over_once() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-between");
    let raw = std::fs::read(&folder.raw).unwrap();
    let theirs = sidecar("<photoshop:Headline>Theirs</photoshop:Headline>");
    for (name, write) in WRITES {
        for start in [None, Some(sidecar(""))] {
            for is_right_then in [true, false] {
                let what = format!("{name}, {}, {is_right_then}", start.is_some());
                put(&folder, start.as_deref().map(str::as_bytes));
                wrong_engine(with_more);
                let copies = copies();
                let other = Other::new(|attempt| {
                    if attempt == 2 {
                        std::fs::write(&folder.sidecar, &theirs).unwrap();
                        if is_right_then {
                            right_engine();
                        }
                    }
                });
                let result = write(&mut tool, &folder.raw, &own(), &other, &folder.journal);
                all_right();
                assert!(result.unwrap().contains("Written"), "{what}");
                assert!(tool.take_started_over(), "{what}");
                let (r, e) = (SidecarWriter::RawStride, SidecarWriter::ExifTool);
                let expected = if is_right_then {
                    vec![r, e, r]
                } else {
                    vec![r, e, r, e]
                };
                assert_eq!(*copies.borrow(), expected, "{what}");
                let note = taken(&mut tool).unwrap();
                assert_eq!(note.writer.as_ref(), expected.last(), "{what}");
                assert_eq!(note.refusal.is_none(), is_right_then, "{what}");
                assert!(text_of(&folder).contains(">Theirs<"), "{what}");
                assert_tidy(&folder, &raw, &what);
            }

            // Between the attempts of the new start too: the sidecar is the other program's.
            let what = format!("{name}, {}, twice", start.is_some());
            put(&folder, start.as_deref().map(str::as_bytes));
            wrong_engine(with_more);
            let other = Other::new(|attempt| {
                if attempt % 2 == 0 {
                    let text = theirs.replace("Theirs", &format!("Theirs {attempt}"));
                    std::fs::write(&folder.sidecar, text).unwrap();
                }
            });
            let result = write(&mut tool, &folder.raw, &own(), &other, &folder.journal);
            all_right();
            let Err(EditError::Write(error)) = result else {
                panic!("{what}: {result:?}")
            };
            assert_eq!(error.meanwhile, Some(Meanwhile::Changed), "{what}");
            assert_eq!(other.attempts.get(), 4, "{what}");
            assert_eq!(taken(&mut tool), None, "{what}");
            assert!(text_of(&folder).contains(">Theirs 4<"), "{what}");
            assert_tidy(&folder, &raw, &what);
        }

        // Removed between the attempts: none is made.
        put(&folder, Some(sidecar("").as_bytes()));
        wrong_engine(with_more);
        let other = Other::new(|attempt| {
            if attempt == 2 {
                std::fs::remove_file(&folder.sidecar).unwrap();
            }
        });
        let result = write(&mut tool, &folder.raw, &own(), &other, &folder.journal);
        all_right();
        assert!(result.is_err(), "{name}");
        assert_eq!(other.attempts.get(), 2, "{name}");
        assert_eq!(taken(&mut tool), None, "{name}");
        assert_eq!(bytes_of(&folder), None, "{name}");
        assert_tidy(&folder, &raw, name);
    }
}

/// The new start's own reading decides what is left: the detail that another program added between
/// the attempts stays.
#[test]
fn a_detail_added_between_the_attempts_stays() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-added");
    let plain = "<Iptc4xmpExt:City>A</Iptc4xmpExt:City>";
    put(&folder, Some(sidecar(&list(SHOWN, &[plain])).as_bytes()));
    wrong_engine(with_more);
    let other = Other::new(|attempt| {
        if attempt == 2 {
            let theirs = sidecar(&list(SHOWN, &[&place("A", "7")]));
            std::fs::write(&folder.sidecar, theirs).unwrap();
        }
    });
    let edits = [
        whole_property(SHOWN, Value::StructList(vec![city("X")])),
        top_city("X"),
    ];
    tool.write_edits_safely(&folder.raw, &edits, &own(), &other, &folder.journal)
        .unwrap();
    all_right();
    assert_eq!(other.attempts.get(), 4);
    assert_left(
        &taken(&mut tool).unwrap(),
        &[(SHOWN, LeftReason::NoPair)],
        "added",
    );
    let now = text_of(&folder);
    assert!(now.contains("<z:Seat>7</z:Seat>") && now.contains(">X<"));
}

/// The sidecar keeps the name it has in the folder.
#[test]
fn a_sidecar_in_capitals_keeps_its_name_after_a_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-capitals");
    let capitals = folder.dir.join("TN0001.XMP");
    for refused in [Refused::Unknown, Refused::Copy] {
        std::fs::write(&capitals, refused.start("")).unwrap();
        let (_, note) = edit(&mut tool, &folder, &[top_city("X")], "capitals");
        all_right();
        refused.assert_is(note.refusal.as_ref(), "capitals");
        let names: Vec<_> = std::fs::read_dir(&folder.dir)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.to_lowercase().ends_with(".xmp"))
            .collect();
        assert_eq!(names, ["TN0001.XMP"]);
        assert!(std::fs::read_to_string(&capitals).unwrap().contains(">X<"));
    }
}

/// A sidecar with a value in a form that ExifTool reads and the engine does not: its name in another
/// letter case, or its namespace's address without the last slash.
struct Misspelled {
    what: String,
    start: String,
    /// The name or address as it is in the sidecar.
    wrong: &'static str,
    /// The property that has the value in RawStride's reading.
    id: &'static str,
    /// The edit that removes the value, and one that sets it.
    removal: Edit,
    new: Edit,
}

fn misspelled() -> Vec<Misspelled> {
    let keywords =
        "<dc:subject><rdf:Bag><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag></dc:subject>";
    let hierarchy = "<lr:hierarchicalSubject xmlns:lr='http://ns.adobe.com/lightroom/1.0/'><rdf:Bag>\
                     <rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag></lr:hierarchicalSubject>";
    let title = "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>T</rdf:li>\
                 <rdf:li xml:lang='sv'>S</rdf:li></rdf:Alt></dc:title>";
    let (rating, percent) = (
        "<xmp:Rating>3</xmp:Rating>",
        "<xmp:RatingPercent>50</xmp:RatingPercent>",
    );
    let altitude = "<exif:GPSAltitude>10/1</exif:GPSAltitude>\
                    <exif:GPSAltitudeRef>0</exif:GPSAltitudeRef>";
    let no_position = || Edit::Position {
        position: None,
        keep_other: false,
    };
    let stars = || {
        let five = Value::Number("5".to_owned());
        (
            "xmp:Rating",
            clear("xmp:Rating"),
            whole_property("xmp:Rating", five),
        )
    };
    let subjects = || {
        let new = whole_property("dc:subject", texts(&["c"]));
        ("dc:subject", clear("dc:subject"), new)
    };
    let titles = || {
        let new = languages(&[("x-default", "N")]);
        (
            "dc:title",
            clear("dc:title"),
            whole_property("dc:title", new),
        )
    };
    let at = || (CREATED, no_position(), position("3", "4", None));
    let xap = ("xap/1.0/'", "xap/1.0'");
    let dc = ("elements/1.1/'", "elements/1.1'");
    let mut all = Vec::new();
    for (what, body, (from, wrong), (id, removal, new)) in [
        ("a rating", rating.to_owned(), xap, stars()),
        (
            "a rating",
            rating.to_owned(),
            ("xmp:Rating", "xmp:rating"),
            stars(),
        ),
        (
            "a rating beside its percentage",
            format!("{rating}{percent}"),
            ("xmp:Rating>", "xmp:rating>"),
            stars(),
        ),
        ("keywords", keywords.to_owned(), dc, subjects()),
        (
            "keywords",
            keywords.to_owned(),
            ("dc:subject", "dc:Subject"),
            subjects(),
        ),
        (
            "keywords beside a flat hierarchy",
            format!("{keywords}{hierarchy}"),
            dc,
            subjects(),
        ),
        ("a title", title.to_owned(), dc, titles()),
        (
            "a title",
            title.to_owned(),
            ("dc:title", "dc:Title"),
            titles(),
        ),
        ("a position", AT.to_owned(), ("exif:GPS", "exif:gPS"), at()),
        (
            "a position with an altitude",
            format!("{AT}{altitude}"),
            ("exif/1.0/'", "exif/1.0'"),
            at(),
        ),
    ] {
        let right = sidecar(&body);
        assert!(right.contains(from), "{what}");
        let start = right.replace(from, wrong);
        all.push(Misspelled {
            what: format!("{what}, {wrong}"),
            start,
            wrong,
            id,
            removal,
            new,
        });
    }
    all
}

/// The write by ExifTool and the one by RawStride, both from `start`. They fail alike, and the sidecar
/// is as it was. `expected` are the copies made when RawStride is chosen.
#[track_caller]
fn assert_both_fail(
    tool: &mut ExifTool,
    folder: &Folder,
    start: Option<&str>,
    edits: &[Edit],
    expected: &[SidecarWriter],
    what: &str,
) {
    let raw = std::fs::read(&folder.raw).unwrap();
    let start = start.map(str::as_bytes);
    let mut failures = Vec::new();
    for writer in [SidecarWriter::ExifTool, SidecarWriter::RawStride] {
        put(folder, start);
        let copies = copies();
        let (checks, journal) = (&NoImageCheck, &folder.journal);
        let result = tool.write_edits_safely(&folder.raw, edits, &options(writer), checks, journal);
        let Err(EditError::Write(error)) = result else {
            panic!("{what}, {writer:?}: {result:?}")
        };
        if writer == SidecarWriter::RawStride {
            assert_eq!(*copies.borrow(), expected, "{what}");
        }
        assert!(bytes_of(folder).as_deref() == start, "{what}, {writer:?}");
        assert_eq!(taken(tool), None, "{what}, {writer:?}");
        assert_tidy(folder, &raw, what);
        failures.push((error.stage, error.original, error.meanwhile));
    }
    assert_eq!(failures[0], failures[1], "{what}");
}

/// One write by each writer, from a sidecar with a value that only ExifTool finds. ExifTool corrects
/// the form and warns of it, and the write fails for the warning. A warning that comes too late is not
/// seen, and ExifTool's sidecar is then the result. So the sidecar is as it was after a failure, or it
/// has all that the edits ask for, and the property once or not at all, as `is_set` says; RawStride's
/// own copy is never the result. `expected` are the copies made when RawStride is chosen.
#[track_caller]
fn assert_left_or_corrected(
    tool: &mut ExifTool,
    folder: &Folder,
    case: &Misspelled,
    edits: &[Edit],
    is_set: bool,
    expected: &[SidecarWriter],
) {
    let raw = std::fs::read(&folder.raw).unwrap();
    for writer in [SidecarWriter::ExifTool, SidecarWriter::RawStride] {
        let what = format!("{}, {writer:?}, {} edits", case.what, edits.len());
        put(folder, Some(case.start.as_bytes()));
        let copies = copies();
        let (checks, journal) = (&NoImageCheck, &folder.journal);
        let result = tool.write_edits_safely(&folder.raw, edits, &options(writer), checks, journal);
        if writer == SidecarWriter::RawStride {
            assert_eq!(*copies.borrow(), expected, "{what}");
        }
        let note = taken(tool);
        assert_tidy(folder, &raw, &what);
        match result {
            Err(EditError::Write(error)) => {
                assert_eq!(error.stage, Stage::WriteCopy, "{what}: {error}");
                assert_eq!(text_of(folder), case.start, "{what}");
                assert_eq!(note, None, "{what}");
            }
            Ok(EditReport {
                report: WriteReport::Written { .. },
                ..
            }) => {
                let by = note.and_then(|note| note.writer);
                assert_eq!(by, Some(SidecarWriter::ExifTool), "{what}");
                assert!(!text_of(folder).contains(case.wrong), "{what}");
                assert_has_all(tool, folder, case, edits, is_set, &what);
            }
            other => panic!("{what}: {other:?}"),
        }
    }
}

/// The sidecar has what the edits make of the case's: the case's property, the city and the position.
/// The property is there once or not at all, as `is_set` says, and no property is there twice, in
/// whatever letter case or namespace.
#[track_caller]
fn assert_has_all(
    tool: &mut ExifTool,
    folder: &Folder,
    case: &Misspelled,
    edits: &[Edit],
    is_set: bool,
    what: &str,
) {
    let build = SidecarBuild::read(&bytes_of(folder).unwrap()).unwrap();
    let names = build.properties().iter().map(|property| {
        let name = build.local_name(property.name);
        name.to_lowercase()
    });
    let mut names: Vec<String> = names.collect();
    let name = case.id.split_once(':').unwrap().1.to_lowercase();
    let count = names.iter().filter(|other| **other == name).count();
    assert_eq!(count, usize::from(is_set), "{what}");
    names.sort();
    assert!(names.is_sorted_by(|a, b| a < b), "{what}: {names:?}");

    let read = now(tool, folder);
    put(folder, Some(case.start.as_bytes()));
    let mut wanted = now(tool, folder);
    apply_edits(&mut wanted, edits).unwrap();
    let value = |metadata: &Metadata, id| metadata.get(id).map(|stored| stored.value.clone());
    assert_eq!(value(&wanted, case.id).is_some(), is_set, "{what}");
    for id in [case.id, TOP_CITY] {
        assert_eq!(value(&read, id), value(&wanted, id), "{what}: {id}");
    }
    let has_city = edits.iter().any(|edit| *edit == top_city("X"));
    assert_eq!(
        value(&read, TOP_CITY),
        has_city.then(|| text("X")),
        "{what}"
    );
    match wanted.position_change() {
        Some(PositionChange::Set(position)) => {
            assert_eq!(read.position(), Some(&**position), "{what}");
        }
        _ => assert_eq!(read.position(), None, "{what}"),
    }
}

/// A value that only ExifTool finds is not told as removed while it is still there, alone and beside
/// another change.
#[test]
fn a_clear_of_what_only_exiftool_finds_is_not_told_as_done() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-misspelled");
    let (r, e) = (SidecarWriter::RawStride, SidecarWriter::ExifTool);
    for case in misspelled() {
        // A percentage or a hierarchy beside it is found, so there is a copy.
        let alone = match case.what.contains("beside") {
            true => vec![r, e],
            false => vec![e],
        };
        let edits = [case.removal.clone(), top_city("X")];
        assert_left_or_corrected(&mut tool, &folder, &case, &edits[..1], false, &alone);
        assert_left_or_corrected(&mut tool, &folder, &case, &edits, false, &[r, e]);
    }
}

/// A value is not set beside one that only ExifTool finds: the sidecar would have it twice.
#[test]
fn a_value_is_never_set_beside_the_old_one() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-second");
    let both = [SidecarWriter::RawStride, SidecarWriter::ExifTool];
    for case in misspelled() {
        let edits = [case.new.clone()];
        assert_left_or_corrected(&mut tool, &folder, &case, &edits, true, &both);
    }
    // A list of places that is cleared and then set is not compared with the old one before.
    let wrong = "2008-02-29'";
    let places = Misspelled {
        what: "places".to_owned(),
        start: sidecar(&list(CREATED, &["<Iptc4xmpExt:City>A</Iptc4xmpExt:City>"]))
            .replace("2008-02-29/'", wrong),
        wrong,
        id: CREATED,
        removal: clear(CREATED),
        new: whole_property(CREATED, Value::StructList(vec![city("B")])),
    };
    let edits = [places.removal.clone(), places.new.clone()];
    assert_left_or_corrected(&mut tool, &folder, &places, &edits, true, &both);
}

/// The same coordinates are saved without the altitude, which only ExifTool finds: everything else is
/// in the sidecar already, and the altitude is not told as removed while it is still there.
#[test]
fn an_altitude_that_only_exiftool_finds_is_not_told_as_removed() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-altitude");
    let (r, e) = (SidecarWriter::RawStride, SidecarWriter::ExifTool);
    let (altitude, above) = ("GPSAltitude>10/1<", "GPSAltitudeRef>0<");
    let place = list(CREATED, &[AT]);
    for (what, wrong, body, copies) in [
        ("alone", "exif:gPSAltitude>", vec![altitude], vec![e]),
        ("both", "exif:gPSAltitude", vec![altitude, above], vec![e]),
        // The reference is found, so there is a copy.
        (
            "one found",
            "exif:gPSAltitude>",
            vec![altitude, above],
            vec![r, e],
        ),
    ] {
        let fields = body.iter().map(|field| {
            let name = field.split('>').next().unwrap();
            format!("<exif:{field}/exif:{name}>")
        });
        let right = sidecar(&format!("{AT}{}{place}", fields.collect::<String>()));
        let case = Misspelled {
            what: format!("altitude, {what}"),
            start: right.replace(&wrong.replace("gPS", "GPS"), wrong),
            wrong,
            id: CREATED,
            removal: clear(CREATED),
            new: position("1.5", "2.5", None),
        };
        put(&folder, Some(case.start.as_bytes()));
        let read = now(&mut tool, &folder);
        let read = read.position().unwrap();
        assert_eq!(read.altitude.as_deref(), Some("10"), "{what}: precondition");
        let edits = [case.new.clone()];
        assert_left_or_corrected(&mut tool, &folder, &case, &edits, true, &copies);
    }
}

/// The same coordinates are saved without an altitude. Without one in the sidecar there is nothing to
/// do, and that is no refusal; one that RawStride finds is removed by RawStride.
#[test]
fn a_position_without_an_altitude_is_no_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-no-altitude");
    let place = list(CREATED, &[AT]);
    // Written in another way than it is read, so that the edit is a change for the plan.
    let edits = [position("1.50", "2.50", None)];
    let compared = Rc::new(Cell::new(0));
    let count = Rc::clone(&compared);
    on_nothing(move || count.set(count.get() + 1));

    let start = sidecar(&format!("{AT}{place}"));
    put(&folder, Some(start.as_bytes()));
    let (report, note) = edit(&mut tool, &folder, &edits, "none");
    assert_eq!(report.report, WriteReport::Unchanged);
    assert_eq!((note.writer, note.refusal), (None, None));
    assert_eq!(compared.get(), 1, "the engine had nothing to change");
    assert_eq!(text_of(&folder), start);

    let altitude = "<exif:GPSAltitude>10/1</exif:GPSAltitude>";
    let with = sidecar(&format!("{AT}{altitude}{place}"));
    put(&folder, Some(with.as_bytes()));
    let (report, note) = edit(&mut tool, &folder, &edits, "found");
    let target = folder.sidecar.clone();
    assert_eq!(report.report, WriteReport::Written { target });
    assert_eq!(note.writer, Some(SidecarWriter::RawStride));
    assert_eq!(note.refusal, None);
    assert_eq!(compared.get(), 1);
    assert_eq!(text_of(&folder), start);
    no_hooks();
}

/// A folder whose RAW has stars, a creator, a copyright notice and a position from the camera.
fn folder_with_camera_values(tool: &mut ExifTool, name: &str) -> Folder {
    let folder = Folder::new(name);
    let jpeg = folder.dir.join("made.jpg");
    std::fs::write(&jpeg, SMALL).unwrap();
    let mut args: Vec<_> = [
        "-XMP-xmp:Rating=3",
        "-IFD0:Artist=C",
        "-IFD0:Copyright=R",
        "-GPS:GPSLatitude=1.5",
        "-GPS:GPSLatitudeRef=N",
        "-GPS:GPSLongitude=2.5",
        "-GPS:GPSLongitudeRef=E",
        "-overwrite_original",
    ]
    .map(str::to_owned)
    .to_vec();
    args.push(jpeg.to_string_lossy().into_owned());
    let answer = tool.execute(&args).unwrap();
    assert!(answer.contains("1 image files updated"), "{answer}");
    std::fs::remove_file(&folder.raw).unwrap();
    std::fs::rename(&jpeg, &folder.raw).unwrap();
    folder
}

/// The camera's own value cannot be removed when the sidecar has none: a failure with both writers,
/// without a sidecar and with one that lacks it. An image without a value has nothing to do, and that
/// is no failure.
#[test]
fn a_clear_of_the_cameras_own_value_is_a_failure() {
    let mut tool = exiftool();
    let bare = Folder::new("takeover-no-camera");
    let folder = folder_with_camera_values(&mut tool, "takeover-camera");
    let other = sidecar("<photoshop:City>Old</photoshop:City>");
    for start in [None, Some(&other[..])] {
        for id in ["xmp:Rating", "dc:creator", "dc:rights", CREATED] {
            let what = format!("{id}, {}", start.is_some());
            let read = {
                put(&folder, start.map(str::as_bytes));
                now(&mut tool, &folder)
            };
            assert!(read.get(id).is_some(), "{what}: precondition");
            let edits = [clear(id)];
            let copies = [SidecarWriter::ExifTool];
            assert_both_fail(&mut tool, &folder, start, &edits, &copies, &what);

            put(&bare, start.map(str::as_bytes));
            let (report, note) = edit(&mut tool, &bare, &edits, &what);
            assert_eq!(report.report, WriteReport::Unchanged, "{what}");
            assert_eq!((note.writer, note.refusal), (None, None), "{what}");
            assert!(
                bytes_of(&bare).as_deref() == start.map(str::as_bytes),
                "{what}"
            );
        }
    }
}

/// The camera's stars are cleared in a save that changes a place with a detail that RawStride does not
/// know: RawStride makes the write, since ExifTool would leave the place.
#[test]
fn a_clear_of_the_cameras_stars_beside_another_change_is_rawstrides() {
    let mut tool = exiftool();
    let folder = folder_with_camera_values(&mut tool, "takeover-camera-beside");
    let start = sidecar(&list(SHOWN, &[&place("A", "7")]));
    put(&folder, Some(start.as_bytes()));
    let window = now(&mut tool, &folder);
    let edits = [
        clear("xmp:Rating"),
        numbered(&window, SHOWN, vec![(city("B"), Some(0))]),
    ];
    let copies = copies();
    let (report, note) = edit(&mut tool, &folder, &edits, "beside");
    let target = folder.sidecar.clone();
    assert_eq!(report.report, WriteReport::Written { target });
    assert_eq!(*copies.borrow(), [SidecarWriter::RawStride]);
    assert_eq!(note.writer, Some(SidecarWriter::RawStride));
    assert_eq!((note.refusal, note.report.left), (None, Vec::new()));
    let now = text_of(&folder);
    assert!(
        now.contains("<z:Seat>7</z:Seat>") && now.contains(">B<"),
        "{now}"
    );
}

/// A position that only the four GPS properties have is removed by RawStride, also with the altitude
/// missing. The write also clears a Location Created that the sidecar never had.
#[test]
fn a_position_that_no_place_has_is_removed_without_a_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-gps-only");
    let altitude = "<exif:GPSAltitude>10/1</exif:GPSAltitude>\
                    <exif:GPSAltitudeRef>0</exif:GPSAltitudeRef>";
    let edits = [Edit::Position {
        position: None,
        keep_other: false,
    }];
    for body in [AT.to_owned(), format!("{AT}{altitude}")] {
        put(&folder, Some(sidecar(&body).as_bytes()));
        let is_shown = now(&mut tool, &folder).get(CREATED).is_some();
        assert!(is_shown, "precondition");
        let (report, note) = edit(&mut tool, &folder, &edits, &body);
        let target = folder.sidecar.clone();
        assert_eq!(report.report, WriteReport::Written { target }, "{body}");
        let by_rawstride = WriteNote {
            writer: Some(SidecarWriter::RawStride),
            refusal: None,
            report: NO_REPORT,
        };
        assert_eq!(note, by_rawstride, "{body}");
        assert_eq!(text_of(&folder), sidecar(""), "{body}");
    }
}

/// One whole write of `edits` with RawStride chosen, in which the other program acts after the sidecar
/// was taken and before its values are read. `act` gets the number of the attempt.
fn write_after(
    tool: &mut ExifTool,
    folder: &Folder,
    edits: &[Edit],
    act: impl Fn(usize),
) -> (Result<WriteReport, EditError>, usize) {
    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |tool, before| {
        attempts += 1;
        act(attempts);
        let (plan, metadata) = planned(tool, folder, |metadata| {
            apply_edits(metadata, edits).unwrap();
        });
        let (report, _) = tool.write_planned(PlannedWrite {
            before,
            image: &folder.raw,
            plan,
            metadata: &metadata,
            unedited: None,
            options: &own(),
            checks: &NoImageCheck,
            journal: &folder.journal,
        })?;
        Ok(report)
    });
    (result, attempts)
}

/// A sidecar with these stars and a headline.
fn starred(stars: &str, headline: &str) -> String {
    let stars = match stars {
        "" => String::new(),
        stars => format!("<xmp:Rating>{stars}</xmp:Rating>"),
    };
    sidecar(&format!(
        "{stars}<photoshop:Headline>{headline}</photoshop:Headline>"
    ))
}

/// Another program saves the sidecar before the values are read, so that the older bytes have what the
/// user asks for already. The write starts over, and is made on the other program's values.
#[test]
fn a_change_that_the_older_bytes_have_already_is_made_on_the_new_ones() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-older");
    let five = whole_property("xmp:Rating", Value::Number("5".to_owned()));
    let theirs = starred("3", "Theirs");
    for (what, start, edits, wanted) in [
        (
            "set",
            Some(starred("5", "Before")),
            [five],
            starred("5", "Theirs"),
        ),
        (
            "cleared",
            Some(starred("", "Before")),
            [clear("xmp:Rating")],
            starred("", "Theirs"),
        ),
        (
            "cleared, and no sidecar",
            None,
            [clear("xmp:Rating")],
            starred("", "Theirs"),
        ),
    ] {
        put(&folder, start.as_deref().map(str::as_bytes));
        let (result, attempts) = write_after(&mut tool, &folder, &edits, |attempt| {
            if attempt == 1 {
                std::fs::write(&folder.sidecar, &theirs).unwrap();
            }
        });
        let target = folder.sidecar.clone();
        let report = result.unwrap_or_else(|error| panic!("{what}: {error}"));
        assert_eq!(report, WriteReport::Written { target }, "{what}");
        assert_eq!(attempts, 2, "{what}");
        assert!(tool.take_started_over(), "{what}");
        let note = taken(&mut tool).unwrap();
        assert_eq!(note.writer, Some(SidecarWriter::RawStride), "{what}");
        assert_eq!(text_of(&folder), wanted, "{what}");
        folder.assert_clean(what);
    }
}

/// The same in the second attempt too: nothing is saved, and the sidecar is the other program's.
#[test]
fn a_second_change_with_nothing_to_write_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-older-twice");
    put(&folder, Some(starred("5", "Before").as_bytes()));
    let path = folder.sidecar.clone();
    // What the second attempt takes.
    on_nothing(move || std::fs::write(&path, starred("5", "Between")).unwrap());
    let edits = [whole_property("xmp:Rating", Value::Number("5".to_owned()))];
    let path = folder.sidecar.clone();
    let (result, attempts) = write_after(&mut tool, &folder, &edits, |attempt| {
        if attempt == 2 {
            assert_eq!(text_of(&folder), starred("5", "Between"));
            no_hooks();
        }
        std::fs::write(&path, starred("3", &format!("Theirs {attempt}"))).unwrap();
    });
    let Err(EditError::Write(error)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(error.meanwhile, Some(Meanwhile::Changed));
    assert_eq!(attempts, 2);
    assert_eq!(taken(&mut tool), None);
    assert_eq!(text_of(&folder), starred("3", "Theirs 2"));
    folder.assert_clean("twice");
}

/// A sidecar that is gone when there is nothing to write in it: a failure at once, and none is made.
#[test]
fn a_sidecar_that_goes_with_nothing_to_write_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-older-gone");
    put(&folder, Some(starred("5", "Before").as_bytes()));
    let path = folder.sidecar.clone();
    on_nothing(move || std::fs::remove_file(&path).unwrap());
    let edits = [whole_property("xmp:Rating", Value::Number("5".to_owned()))];
    let (result, attempts) = write_after(&mut tool, &folder, &edits, |_| {
        std::fs::write(&folder.sidecar, starred("3", "Theirs")).unwrap();
    });
    let Err(EditError::Write(error)) = result else {
        panic!("{result:?}")
    };
    assert_eq!(error.meanwhile, Some(Meanwhile::Removed));
    assert_eq!(attempts, 1);
    assert!(!tool.take_started_over());
    assert_eq!(taken(&mut tool), None);
    assert_eq!(bytes_of(&folder), None);
    folder.assert_clean("gone");
}

/// With RawStride chosen, ExifTool still writes a JPEG, a TIFF and a DNG, exactly as when it is
/// chosen: also over a detail that RawStride does not know.
#[test]
fn other_files_are_exiftools() {
    let mut tool = exiftool();
    let folder = Folder::new("takeover-files");
    let start = sidecar(&format!(
        "{AT}{}",
        list(CREATED, &[&format!("{}{AT}", place("A", "7"))])
    ));
    let packet = folder.dir.join("packet.xmp");
    std::fs::write(&packet, start).unwrap();
    for (name, bytes) in [
        (
            "TN0002.jpg",
            &include_bytes!("../../tests/golden/full.jpg")[..],
        ),
        ("TN0002.tif", include_bytes!("../../tests/golden/full.tif")),
        ("TN0002.dng", include_bytes!("../../tests/golden/full.dng")),
    ] {
        let image = folder.dir.join(name);
        std::fs::write(&image, bytes).unwrap();
        let answer = tool
            .execute(&[
                "-tagsFromFile".to_owned(),
                packet.to_string_lossy().into_owned(),
                "-xmp".to_owned(),
                "-IFD0:Orientation#=1".to_owned(),
                "-overwrite_original".to_owned(),
                image.to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert!(answer.contains("1 image files updated"), "{answer}");
        let bytes = std::fs::read(&image).unwrap();
        for (write, call) in WRITES.iter().filter(|(name, _)| *name != "position") {
            let what = format!("{name}, {write}");
            let mut results = Vec::new();
            for writer in [SidecarWriter::ExifTool, SidecarWriter::RawStride] {
                std::fs::write(&image, &bytes).unwrap();
                if *write == "capture time" {
                    let answer = tool
                        .execute(&[
                            "-AllDates=2026:05:01 10:00:00".to_owned(),
                            "-XMP-exif:DateTimeOriginal=2026:05:01 10:00:00".to_owned(),
                            "-overwrite_original".to_owned(),
                            image.to_string_lossy().into_owned(),
                        ])
                        .unwrap();
                    assert!(answer.contains("1 image files updated"), "{answer}");
                }
                let options = options(writer);
                let answer = call(&mut tool, &image, &options, &NoImageCheck, &folder.journal);
                let answer = answer.unwrap_or_else(|error| panic!("{what}: {error}"));
                let note = taken(&mut tool).unwrap();
                assert_eq!(note.writer, Some(SidecarWriter::ExifTool), "{what}");
                assert_eq!((note.refusal, note.report), (None, NO_REPORT), "{what}");
                results.push((answer, std::fs::read(&image).unwrap()));
            }
            assert!(results[0] == results[1], "{what}");
        }

        // The place is written, as today, and its detail lost.
        std::fs::write(&image, &bytes).unwrap();
        let edits = [position("3", "4", None)];
        tool.write_edits_safely(&image, &edits, &own(), &NoImageCheck, &folder.journal)
            .unwrap();
        assert_eq!(taken(&mut tool).unwrap().report, NO_REPORT);
        let written = tool.read_sidecar(&image).unwrap();
        assert_eq!(scalar_text(&written["XMP-exif:GPSLatitude"]).unwrap(), "3");
        std::fs::remove_file(&image).unwrap();
        folder.assert_clean(name);
        assert_eq!(bytes_of(&folder), None);
    }
}

/// With ExifTool chosen nothing is left: a detail is lost and the position is written, as today.
#[test]
fn exiftool_chosen_writes_as_before() {
    assert_eq!(EditOptions::default().writer, SidecarWriter::ExifTool);
    let mut tool = exiftool();
    let folder = Folder::new("takeover-chosen");
    let body = format!(
        "{AT}{}",
        list(CREATED, &[&format!("{}{AT}", place("A", "7"))])
    );
    put(&folder, Some(sidecar(&body).as_bytes()));
    let edits = [position("3", "4", None)];
    let copies = copies();
    let options = EditOptions::default();
    tool.write_edits_safely(
        &folder.raw,
        &edits,
        &options,
        &NoImageCheck,
        &folder.journal,
    )
    .unwrap();
    assert_eq!(*copies.borrow(), [SidecarWriter::ExifTool]);
    let note = taken(&mut tool).unwrap();
    assert_eq!(note.writer, Some(SidecarWriter::ExifTool));
    assert_eq!((note.refusal, note.report), (None, NO_REPORT));
    assert_eq!(
        positions(&mut tool, &folder),
        [Some("3".into()), Some("3".into())]
    );
    assert!(!text_of(&folder).contains("Seat"));
}

/// A write has no note but its own: one that is refused before it begins has none, nor has one that
/// stops at the capture time, or whose sidecar went before the new start.
#[test]
fn a_write_never_has_the_note_of_another() {
    let mut tool = exiftool();
    let folder = folder(&mut tool, "takeover-notes");
    let old = || WriteNote {
        writer: Some(SidecarWriter::RawStride),
        refusal: Some(RefusalReason::Copy("another image's".to_owned())),
        report: NO_REPORT,
    };
    let other_file = folder.dir.join("a.txt");
    std::fs::write(&other_file, "x").unwrap();
    for (name, write) in WRITES {
        tool.note_write(old());
        let result = write(
            &mut tool,
            &other_file,
            &own(),
            &NoImageCheck,
            &folder.journal,
        );
        assert!(matches!(result, Err(EditError::Unsupported(_))), "{name}");
        assert_eq!(taken(&mut tool), None, "{name}");
    }
    let (raw, journal, checks) = (&folder.raw, &folder.journal, &NoImageCheck);
    tool.note_write(old());
    let stars = RatingChange::of_stars(Some(9));
    let result = tool.write_rating_safely(raw, &stars, &own(), checks, journal);
    assert!(matches!(result, Err(EditError::Unsupported(_))));
    assert_eq!(taken(&mut tool), None);
    tool.note_write(old());
    let result = tool.write_orientation_safely(raw, 9, &own(), checks, journal);
    assert!(matches!(result, Err(EditError::Unsupported(_))));
    assert_eq!(taken(&mut tool), None);
    for (zone_minutes, expected) in [
        (Some(5000), "2026:05:01 10:00:00"),
        (None, "2020:01:01 01:01:01"),
    ] {
        tool.note_write(old());
        let change = CaptureTimeChange {
            expected: expected.to_owned(),
            shift_seconds: 60,
            zone_minutes,
        };
        let result = tool.write_capture_time_safely(raw, &change, &own(), checks, journal);
        match result {
            Err(EditError::Unsupported(_)) => assert!(zone_minutes.is_some()),
            result => assert!(matches!(result, Ok(CaptureTimeReport::Changed { .. }))),
        }
        assert_eq!(taken(&mut tool), None);
    }

    // The first attempt's note is not the second one's.
    put(&folder, Some(sidecar("").as_bytes()));
    let mut attempts = 0;
    let result = tool.start_over_once(raw, |tool, _| -> Result<(), _> {
        attempts += 1;
        assert_eq!(tool.take_write_note(), None);
        tool.note_write(old());
        Err(EditError::Write(SafeWriteError {
            meanwhile: Some(Meanwhile::Changed),
            ..SafeWriteError::removed(raw)
        }))
    });
    assert!(result.is_err());
    assert_eq!(attempts, 2);
}

/// Several writes at once, each with its own ExifTool and a sidecar that RawStride really refuses.
/// All of them are in ExifTool's attempt at the same time.
#[test]
fn four_refused_writes_at_once_are_each_their_own() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};
    let there = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..4)
        .map(|number| {
            let there = Arc::clone(&there);
            std::thread::spawn(move || {
                let mut tool = exiftool();
                let folder = Folder::new(&format!("takeover-four-{number}"));
                let seat = number.to_string();
                let body = list(CREATED, &[&place("A", &seat)]);
                let start = Refused::Unknown.start(&body);
                put(&folder, Some(start.as_bytes()));
                let met = Rc::new(Cell::new(false));
                let seen = Rc::clone(&met);
                on_copy(Step::Begun, move |_| {
                    there.fetch_add(1, Ordering::SeqCst);
                    let end = Instant::now() + Duration::from_secs(60);
                    while there.load(Ordering::SeqCst) < 4 && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    seen.set(there.load(Ordering::SeqCst) == 4);
                });
                let new = format!("X{number}");
                let edits = [position("3", "4", None), top_city(&new)];
                let (_, note) = edit(&mut tool, &folder, &edits, &new);
                assert!(met.get(), "the others did not come");
                Refused::Unknown.assert_is(note.refusal.as_ref(), &new);
                assert_left(&note, &[(CREATED, LeftReason::WouldBeLost)], &new);
                let now = text_of(&folder);
                assert!(now.contains(&format!("<z:Seat>{seat}</z:Seat>")), "{now}");
                assert!(now.contains(&format!(">{new}<")), "{now}");
            })
        })
        .collect();
    for thread in threads {
        thread.join().unwrap();
    }
}

/// What the user is to be told of a write (T730).
mod told {
    use super::*;
    use crate::sidecar_entries::{EntryNumber, Numbers};
    use crate::sidecar_settle::{Detail, EntryDetails, LeftList};

    fn detail(name: &str, text: &str) -> Detail {
        Detail {
            name: name.to_owned(),
            text: text.to_owned(),
            known: None,
            is_empty: text.is_empty(),
        }
    }

    fn known(id: &'static str, text: &str) -> Detail {
        Detail {
            known: Some(id),
            ..detail("Known", text)
        }
    }

    fn venue() -> Vec<Detail> {
        vec![detail("Venue", "Hall")]
    }

    fn left(property: &'static str, reason: LeftReason) -> LeftList {
        LeftList {
            property,
            texts: Vec::new(),
            field: None,
            reason,
            details: match reason {
                LeftReason::WouldBeLost => venue(),
                _ => Vec::new(),
            },
            is_unreadable: false,
            is_only_position: false,
        }
    }

    fn entry(property: &'static str, texts: &[&str], details: Vec<Detail>) -> EntryDetails {
        EntryDetails {
            property,
            texts: texts.iter().map(|text| (*text).to_owned()).collect(),
            outer_texts: 0,
            field: None,
            details,
        }
    }

    fn name(property: &'static str, texts: &[&str]) -> EntryName {
        EntryName {
            property,
            texts: texts.iter().map(|text| (*text).to_owned()).collect(),
            field: None,
        }
    }

    fn tell(writer: Option<SidecarWriter>, report: Report) -> Vec<ToTell> {
        let refusal = Some(RefusalReason::TooLarge(MAX_WRITTEN_BYTES));
        let note = WriteNote {
            writer,
            refusal,
            report,
        };
        note.to_tell(&[])
    }

    fn list_left(why: WhyLeft, is_rest_saved: bool, is_position_left: bool) -> ToTell {
        ToTell::ListLeft {
            list: name(CREATED, &[]),
            why,
            is_rest_saved,
            is_position_left,
        }
    }

    const WRITERS: [Option<SidecarWriter>; 3] = [
        None,
        Some(SidecarWriter::RawStride),
        Some(SidecarWriter::ExifTool),
    ];

    /// Each reason, with and without a new file; the position is told with the places, or alone when
    /// nothing else in them was to be changed, or not at all when it was written.
    #[test]
    fn a_left_list_and_the_position_in_it_by_reason() {
        let unreadable = |reason| LeftList {
            is_unreadable: true,
            details: Vec::new(),
            ..left(CREATED, reason)
        };
        let nothing_named = LeftList {
            details: Vec::new(),
            ..left(CREATED, LeftReason::WouldBeLost)
        };
        for (list, why) in [
            (
                left(CREATED, LeftReason::WouldBeLost),
                WhyLeft::WouldBeLost(venue()),
            ),
            (left(CREATED, LeftReason::NoPair), WhyLeft::NoPair),
            (left(CREATED, LeftReason::Changed), WhyLeft::Changed),
            (left(CREATED, LeftReason::OtherFields), WhyLeft::Unreadable),
            (unreadable(LeftReason::NoPair), WhyLeft::Unreadable),
            (unreadable(LeftReason::WouldBeLost), WhyLeft::Unreadable),
            (nothing_named, WhyLeft::Unreadable),
        ] {
            for writer in WRITERS {
                for is_position_left in [false, true] {
                    let what = format!("{list:?}, {writer:?}, {is_position_left}");
                    let report = |is_only_position| Report {
                        left: vec![LeftList {
                            is_only_position,
                            ..list.clone()
                        }],
                        is_position_left,
                        ..NO_REPORT
                    };
                    let is_rest_saved = writer.is_some() && !is_position_left;
                    assert_eq!(
                        tell(writer, report(false)),
                        [list_left(why.clone(), is_rest_saved, is_position_left)],
                        "{what}"
                    );
                    let position = ToTell::PositionLeft { why: why.clone() };
                    let expected = is_position_left.then_some(position);
                    assert_eq!(
                        tell(writer, report(true)),
                        expected.into_iter().collect::<Vec<_>>(),
                        "{what}, only the position"
                    );
                }
            }
        }
    }

    /// The other changes were not saved when another list, the position or a list with qualifiers
    /// was left too.
    #[test]
    fn the_rest_is_saved_only_when_nothing_else_was_left() {
        let is_rest_saved = |report: Report, notices: &[WriteNotice]| {
            let note = WriteNote {
                writer: Some(SidecarWriter::ExifTool),
                refusal: None,
                report,
            };
            let told = note.to_tell(notices);
            let all = told.iter().filter_map(|told| match told {
                ToTell::ListLeft { is_rest_saved, .. } => Some(*is_rest_saved),
                _ => None,
            });
            all.collect::<Vec<_>>()
        };
        let artwork = left(ARTWORKS, LeftReason::WouldBeLost);
        let report = |left: Vec<LeftList>, is_position_left| Report {
            left,
            is_position_left,
            ..NO_REPORT
        };
        let one = report(vec![artwork.clone()], false);
        assert_eq!(is_rest_saved(one.clone(), &[]), [true]);
        let cut = WriteNotice::Truncated {
            property: "dc:title".to_owned(),
        };
        assert_eq!(is_rest_saved(one.clone(), &[cut]), [true]);
        let qualifiers = WriteNotice::QualifiersKept {
            property: "dc:subject".to_owned(),
        };
        assert_eq!(is_rest_saved(one, &[qualifiers]), [false]);
        let places = left(CREATED, LeftReason::Changed);
        let two = report(vec![artwork.clone(), places.clone()], false);
        assert_eq!(is_rest_saved(two, &[]), [false, false]);
        // The places are not told as left, but the position in them is.
        let only_position = LeftList {
            is_only_position: true,
            ..places
        };
        let both = report(vec![artwork, only_position], true);
        assert_eq!(is_rest_saved(both, &[]), [false]);
    }

    /// A known field that was only empty gives no line, one that cannot be read has its own, and
    /// what was not saved stands first. Nothing is kept in a list that was left as a whole, nor
    /// without a new file, and the same is told once.
    #[test]
    fn what_was_kept_and_removed() {
        let date = "Iptc4xmpExt:AODateCreated";
        let more = vec![
            detail("Venue", "Hall"),
            known(date, "abc"),
            known(CITY, ""),
            detail("Seat", ""),
        ];
        let artwork = entry(ARTWORKS, &["Anna"], more);
        let report = Report {
            kept: vec![
                artwork.clone(),
                artwork,
                entry(ARTWORKS, &["Bo"], vec![known(date, "")]),
                entry(ARTWORKS, &[], venue()),
                entry(CONTACT, &["A"], venue()),
                entry(CREATED, &["A"], venue()),
            ],
            lost_positions: vec![
                entry(CREATED, &["Lund"], vec![known(GPS_LATITUDE, "1")]),
                entry(CREATED, &["Umea"], vec![known(GPS_LATITUDE, "")]),
            ],
            left: vec![left(CREATED, LeftReason::NoPair)],
            is_position_left: false,
        };
        let kept = |entry, details, remove| ToTell::Kept {
            entry,
            details,
            remove,
        };
        let seat = [venue(), vec![detail("Seat", "")]].concat();
        let anna = name(ARTWORKS, &["Anna"]);
        let expected = [
            list_left(WhyLeft::NoPair, true, false),
            ToTell::PositionRemoved {
                entry: name(CREATED, &["Lund"]),
            },
            kept(anna.clone(), seat, Some(HowToRemove::RemoveEntry)),
            ToTell::KeptUnreadable {
                entry: anna,
                details: vec![known(date, "abc")],
            },
            kept(name(ARTWORKS, &[]), venue(), None),
            kept(
                name(CONTACT, &["A"]),
                venue(),
                Some(HowToRemove::EmptyFields),
            ),
        ];
        for writer in [SidecarWriter::RawStride, SidecarWriter::ExifTool] {
            assert_eq!(tell(Some(writer), report.clone()), expected);
        }
        assert_eq!(
            tell(None, report),
            [list_left(WhyLeft::NoPair, false, false)]
        );
        assert!(expected[0].is_unsaved());
        assert!(!expected[1..].iter().any(ToTell::is_unsaved));
    }

    /// A list inside an entry is named after that entry's texts, and what was left inside one says
    /// nothing of what was kept in the entry itself.
    #[test]
    fn a_list_inside_an_entry() {
        let traits = |texts: &[&str]| EntryDetails {
            outer_texts: 1,
            field: Some(TRAITS),
            ..entry(PERSONS, texts, venue())
        };
        let inner = LeftList {
            texts: vec!["Anna".to_owned()],
            field: Some(TRAITS),
            ..left(PERSONS, LeftReason::NoPair)
        };
        let report = Report {
            kept: vec![
                entry(PERSONS, &["Anna"], venue()),
                traits(&["Anna", "tall"]),
                traits(&["Bo"]),
            ],
            left: vec![inner],
            ..NO_REPORT
        };
        let inside = |who: &str| EntryName {
            field: Some(TRAITS),
            ..name(PERSONS, &[who])
        };
        let kept = |entry, remove| ToTell::Kept {
            entry,
            details: venue(),
            remove,
        };
        let expected = [
            ToTell::ListLeft {
                list: inside("Anna"),
                why: WhyLeft::NoPair,
                is_rest_saved: true,
                is_position_left: false,
            },
            kept(name(PERSONS, &["Anna"]), Some(HowToRemove::RemoveEntry)),
            kept(inside("Anna"), Some(HowToRemove::RemoveEntry)),
            kept(inside("Bo"), None),
        ];
        assert_eq!(tell(Some(SidecarWriter::RawStride), report), expected);
    }

    /// Only a copy that was not accepted and a panic are told, and only when ExifTool then wrote.
    #[test]
    fn a_refusal_is_told_when_it_was_a_fault() {
        let text = || "why".to_owned();
        let copy = RefusalReason::Copy(text());
        let panicked = RefusalReason::Panicked(text());
        let stopped = panicked.to_string();
        for (refusal, reason) in [
            (copy, Some(text())),
            (panicked, Some(stopped)),
            (RefusalReason::NotInSidecar, None),
            (RefusalReason::TooLarge(MAX_WRITTEN_BYTES), None),
            (
                RefusalReason::Unknown(crate::sidecar_build::Refusal::NoRdf),
                None,
            ),
            (RefusalReason::ByExifTool(Vec::new()), None),
        ] {
            for writer in WRITERS {
                let note = WriteNote {
                    writer,
                    refusal: Some(refusal.clone()),
                    report: NO_REPORT,
                };
                let is_told = writer == Some(SidecarWriter::ExifTool);
                let reason = reason.clone().filter(|_| is_told);
                let expected = reason.map(|reason| ToTell::ByExifTool { reason });
                let expected: Vec<_> = expected.into_iter().collect();
                assert_eq!(note.to_tell(&[]), expected, "{refusal:?}, {writer:?}");
            }
        }
    }

    #[test]
    fn the_number_of_images_is_told_from_two() {
        let run = |left, failed, total| LeftInRun {
            left,
            failed,
            total,
        };
        assert_eq!(run(0, 5, 9).to_tell(), None);
        assert_eq!(run(1, 5, 9).to_tell(), None);
        assert_eq!(run(2, 0, 9).to_tell(), Some((2, 9)));
        assert_eq!(run(300, 2, 302).to_tell(), Some((302, 302)));
    }

    /// The writes of every kind on an ordinary sidecar, by either writer.
    #[test]
    fn nothing_is_told_of_an_ordinary_write() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "told-ordinary");
        let place = list(CREATED, &["<Iptc4xmpExt:City>A</Iptc4xmpExt:City>"]);
        for writer in [SidecarWriter::RawStride, SidecarWriter::ExifTool] {
            for (name, write) in WRITES {
                for start in [None, Some(sidecar(&place))] {
                    put(&folder, start.as_deref().map(str::as_bytes));
                    write(
                        &mut tool,
                        &folder.raw,
                        &options(writer),
                        &NoImageCheck,
                        &folder.journal,
                    )
                    .unwrap();
                    let note = taken(&mut tool).unwrap();
                    assert_eq!(note.writer, Some(writer), "{name}");
                    assert_eq!(note.to_tell(&[]), [], "{name}, {writer:?}");
                }
            }
        }
    }

    /// The details and the reason are what the file has, at every depth, after every refusal.
    #[test]
    fn the_details_that_exiftool_would_lose_are_told() {
        let mut tool = exiftool();
        let folder = Folder::new("told-details");
        for (name, id, body, value) in with_details() {
            for refused in [Refused::Unknown, Refused::Panicked] {
                let what = format!("{name}, {refused:?}");
                put(&folder, Some(refused.start(&body).as_bytes()));
                let edits = [whole_property(id, value.clone()), top_city("X")];
                let (report, note) = edit(&mut tool, &folder, &edits, &what);
                all_right();
                let why = match name {
                    "an unreadable date in an artwork" => WhyLeft::Unreadable,
                    "a structure in the contact info" => {
                        WhyLeft::WouldBeLost(vec![detail("Row", "Seat: 7")])
                    }
                    _ => WhyLeft::WouldBeLost(vec![detail("Seat", "7")]),
                };
                let mut told = note.to_tell(&report.notices);
                if refused == Refused::Panicked {
                    let last = told.pop();
                    assert!(matches!(last, Some(ToTell::ByExifTool { .. })), "{what}");
                }
                let expected = ToTell::ListLeft {
                    list: EntryName {
                        property: id,
                        texts: Vec::new(),
                        field: None,
                    },
                    why,
                    is_rest_saved: true,
                    is_position_left: false,
                };
                assert_eq!(told, [expected], "{what}");
            }
        }
    }

    /// The position alone, or with the places' texts, in places that ExifTool must not write.
    #[test]
    fn a_position_that_was_left_is_told_once() {
        let mut tool = exiftool();
        let folder = Folder::new("told-position");
        let body = format!(
            "{AT}{}",
            list(CREATED, &[&format!("{}{AT}", place("A", "7"))])
        );
        let start = Refused::Unknown.start(&body);
        let why = || WhyLeft::WouldBeLost(vec![detail("Seat", "7")]);
        let places = || whole_property(CREATED, Value::StructList(vec![city("X")]));
        let set = || position("3", "4", None);
        for (name, edits, expected) in [
            ("alone", vec![set()], ToTell::PositionLeft { why: why() }),
            (
                "with another text",
                vec![set(), top_city("X")],
                ToTell::PositionLeft { why: why() },
            ),
            (
                "with the places",
                vec![places(), set(), top_city("X")],
                list_left(why(), false, true),
            ),
        ] {
            put(&folder, Some(start.as_bytes()));
            let at = positions(&mut tool, &folder);
            let (_, note) = edit(&mut tool, &folder, &edits, name);
            assert!(note.is_position_left(), "{name}");
            assert_eq!(note.to_tell(&[]), [expected], "{name}");
            assert_eq!(positions(&mut tool, &folder), at, "{name}");
        }
    }

    /// RawStride writes the position in places that it leaves otherwise. Only then is nothing said of
    /// them, and never that something in them was kept.
    #[test]
    fn a_position_written_in_left_places_is_not_told() {
        let mut tool = exiftool();
        let folder = Folder::new("told-left-places");
        let window = {
            put(
                &folder,
                Some(sidecar(&list(CREATED, &[&place("A", "7")])).as_bytes()),
            );
            now(&mut tool, &folder)
        };
        let changed = || {
            let entries = vec![(city("X"), Some(0))];
            numbered(&window, CREATED, entries)
        };
        let set = || position("3", "4", None);
        let theirs = sidecar(&list(CREATED, &[&place("Theirs", "7")]));
        put(&folder, Some(theirs.as_bytes()));
        let (_, note) = edit(&mut tool, &folder, &[changed(), set()], "both");
        assert_eq!(note.writer, Some(SidecarWriter::RawStride));
        assert_eq!(
            note.to_tell(&[]),
            [list_left(WhyLeft::Changed, true, false)]
        );
        let new = positions(&mut tool, &folder);
        assert!(new[0].is_some() && new[0] == new[1], "{new:?}");

        // A detail with the name of a field, so that the places cannot be paired with the read.
        let other = "<rdf:li rdf:parseType='Resource'><Iptc4xmpExt:City>A</Iptc4xmpExt:City>\
                     <z:Sublocation>S</z:Sublocation></rdf:li>";
        let body = format!("<{CREATED}><rdf:Bag>{other}</rdf:Bag></{CREATED}>");
        put(&folder, Some(sidecar(&body).as_bytes()));
        let (_, note) = edit(&mut tool, &folder, &[set()], "only the position");
        assert_eq!(note.writer, Some(SidecarWriter::RawStride));
        assert_eq!(note.report.left.len(), 1, "{note:?}");
        assert_eq!(note.to_tell(&[]), []);
        let new = positions(&mut tool, &folder);
        assert!(new[0].is_some() && new[0] == new[1], "{new:?}");
    }

    /// What was kept is said by the entry's new texts, with the file's own names.
    #[test]
    fn what_rawstride_kept_is_told() {
        let mut tool = exiftool();
        let folder = Folder::new("told-kept");
        let of = |city: &str| format!("{}<Iptc4xmpExt:Sublocation/>", place(city, "7"));
        let start = sidecar(&list(CREATED, &[&of("A"), &of("B")]));
        put(&folder, Some(start.as_bytes()));
        let window = now(&mut tool, &folder);
        let entries = vec![(city("X"), Some(0)), (city("B"), Some(1))];
        let change = numbered(&window, CREATED, entries);
        let (_, note) = edit(&mut tool, &folder, &[change], "kept");
        assert_eq!(note.writer, Some(SidecarWriter::RawStride));
        let expected = ToTell::Kept {
            entry: name(CREATED, &["X"]),
            details: vec![detail("Seat", "7")],
            remove: Some(HowToRemove::RemoveEntry),
        };
        assert_eq!(note.to_tell(&[]), [expected]);
    }

    /// The lists without a pair: a list whose rows were shown can be emptied first; one that could
    /// not be read cannot. An old field that is only empty is not one that cannot be read.
    #[test]
    fn a_list_without_a_pair_by_what_it_holds() {
        let mut tool = exiftool();
        let folder = Folder::new("told-no-pair");
        let source = "<Iptc4xmpExt:AOSource>S</Iptc4xmpExt:AOSource>";
        let date = |text: &str| {
            format!("{source}<Iptc4xmpExt:AODateCreated>{text}</Iptc4xmpExt:AODateCreated>")
        };
        let title = StructValue {
            fields: vec![(
                "Iptc4xmpExt:AOTitle".to_owned(),
                languages(&[("x-default", "New")]),
            )],
        };
        for (name, body, why) in [
            (
                "unknown",
                format!("{source}<z:Seat>7</z:Seat>"),
                WhyLeft::NoPair,
            ),
            (
                "unknown and unreadable",
                format!("{}<z:Seat>7</z:Seat>", date("1880-1890")),
                WhyLeft::NoPair,
            ),
            ("unreadable", date("1880-1890"), WhyLeft::Unreadable),
            ("empty", date(""), WhyLeft::NoPair),
        ] {
            let start = sidecar(&list(ARTWORKS, &[&body]));
            put(&folder, Some(start.as_bytes()));
            let edits = [
                whole_property(ARTWORKS, Value::StructList(vec![title.clone()])),
                top_city("X"),
            ];
            let (_, note) = edit(&mut tool, &folder, &edits, name);
            assert_eq!(note.writer, Some(SidecarWriter::RawStride), "{name}");
            let expected = ToTell::ListLeft {
                list: EntryName {
                    property: ARTWORKS,
                    texts: Vec::new(),
                    field: None,
                },
                why,
                is_rest_saved: true,
                is_position_left: false,
            };
            assert_eq!(note.to_tell(&[]), [expected], "{name}");
        }
    }

    /// Nothing of a list whose reading is refused is shown, so nobody can remove its entries: it is
    /// told as one that cannot be read, whoever writes, and so is the position in it.
    #[test]
    fn a_list_whose_reading_is_refused_cannot_be_read() {
        let mut tool = exiftool();
        let folder = Folder::new("told-refused-list");
        let entries = "<rdf:li>a text</rdf:li>\
                       <rdf:li rdf:parseType='Resource'><Iptc4xmpExt:City>A</Iptc4xmpExt:City>\
                       <z:Seat>7</z:Seat></rdf:li>";
        for id in [CREATED, SHOWN] {
            let body = format!("<{id}><rdf:Bag>{entries}</rdf:Bag></{id}>");
            for start in [sidecar(&body), Refused::Unknown.start(&body)] {
                put(&folder, Some(start.as_bytes()));
                assert!(entries_of(&mut tool, &folder, id).is_refused);
                let edits = [
                    whole_property(id, Value::StructList(vec![city("X")])),
                    top_city("X"),
                ];
                let (_, note) = edit(&mut tool, &folder, &edits, id);
                let expected = ToTell::ListLeft {
                    list: name(id, &[]),
                    why: WhyLeft::Unreadable,
                    is_rest_saved: true,
                    is_position_left: false,
                };
                assert_eq!(note.to_tell(&[]), [expected], "{note:?}");
                assert_eq!(entries_of(&mut tool, &folder, id).entries.len(), 2);
            }
        }
    }

    fn entries_of(tool: &mut ExifTool, folder: &Folder, id: &str) -> EntriesRead {
        entries(&now(tool, folder), id)
    }

    /// The window's edit when the user has removed every old row, and perhaps added a new one: it is
    /// written after every refusal too, as when the list is cleared as a whole. Not so when a row
    /// was not removed, when an entry that shows no text holds a detail, or when another program
    /// has changed the list since.
    #[test]
    fn a_list_whose_rows_were_all_removed_is_written_after_every_refusal() {
        let mut tool = exiftool();
        let folder = Folder::new("told-removed");
        let two = [place("A", "7"), place("B", "8")];
        let hidden = [place("A", "7"), "<z:Seat>8</z:Seat>".to_owned()];
        let plain = [
            "<Iptc4xmpExt:City>A</Iptc4xmpExt:City>".to_owned(),
            place("B", "8"),
        ];
        for id in [CREATED, SHOWN] {
            for (name, olds, removed, new, theirs, is_written) in [
                ("all", &two, &[0, 1][..], None, false, true),
                ("all, and a new one", &two, &[0, 1], Some("N"), false, true),
                (
                    "not the one that is hidden",
                    &hidden,
                    &[0],
                    None,
                    false,
                    false,
                ),
                (
                    "not the one with a detail",
                    &plain,
                    &[0],
                    Some("B"),
                    false,
                    false,
                ),
                ("not the plain one", &plain, &[1], Some("A"), false, false),
                ("changed since", &two, &[0, 1], None, true, false),
            ] {
                for refused in REFUSED {
                    let what = format!("{id}, {name}, {refused:?}");
                    let of = |olds: &[String; 2]| {
                        let olds = [olds[0].as_str(), olds[1].as_str()];
                        format!("{}{}", list(id, &olds), uneditable(TOP_CITY, "Old"))
                    };
                    let start = |olds: &[String; 2]| {
                        let start = refused.start(&of(olds));
                        match refused {
                            Refused::Copy => start.replace("<!--x-->", ""),
                            _ => start,
                        }
                    };
                    put(&folder, Some(start(olds).as_bytes()));
                    let window = now(&mut tool, &folder);
                    let kept_from = (0..2).find(|number| !removed.contains(number));
                    let from = kept_from.filter(|_| {
                        name.starts_with("not the one with") || name.starts_with("not the plain")
                    });
                    let mut origin = window.list_origin(id);
                    origin.numbers = Some(Numbers {
                        entries: new
                            .iter()
                            .map(|_| EntryNumber {
                                from,
                                fields: Vec::new(),
                            })
                            .collect(),
                        removed: removed.to_vec(),
                    });
                    let entries = new.into_iter().map(city).collect();
                    let change = Edit::Numbered {
                        edit: Box::new(whole_property(id, Value::StructList(entries))),
                        origin,
                    };
                    if theirs {
                        let theirs = [place("A", "7"), place("B", "9")];
                        put(&folder, Some(start(&theirs).as_bytes()));
                    }
                    let (_, note) = edit(&mut tool, &folder, &[change, top_city("X")], &what);
                    all_right();
                    refused.assert_is(note.refusal.as_ref(), &what);
                    assert_eq!(note.writer, Some(SidecarWriter::ExifTool), "{what}");
                    let left = note.report.left.iter().map(|list| list.reason);
                    // The same whether the refusal came before this was looked at or after.
                    let expected = match (is_written, theirs) {
                        (true, _) => Vec::new(),
                        (false, true) => vec![LeftReason::Changed],
                        (false, false) => vec![LeftReason::WouldBeLost],
                    };
                    assert_eq!(left.collect::<Vec<_>>(), expected, "{what}");
                    let after = now(&mut tool, &folder);
                    let cities = after.entries_read(id).map(|read| read.entries.len());
                    let expected = if is_written { new.map(|_| 1) } else { Some(2) };
                    assert_eq!(cities, expected, "{what}");
                    assert_eq!(after.get(TOP_CITY).unwrap().value, text("X"), "{what}");
                }
            }
        }
    }
}

/// The writes in the worker's own thread and in a pool's, and the failures that need Windows.
#[cfg(windows)]
mod whole {
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    use super::*;
    use crate::write_pool::{JobAnswer, WritePool, write_key};
    use crate::{BackendFactory, ExifToolFactory, MetadataWorker, WorkerEvent, WriteSetup};

    fn factory() -> Arc<dyn BackendFactory> {
        Arc::new(match std::env::var("PW_EXIFTOOL_PL") {
            Ok(pl) => ExifToolFactory::new("perl", &[&pl]),
            Err(_) => ExifToolFactory::shipped(),
        })
    }

    /// A read-only sidecar is a failure: ExifTool makes no attempt.
    #[test]
    fn a_read_only_sidecar_is_not_given_to_exiftool() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "takeover-read-only");
        let raw = std::fs::read(&folder.raw).unwrap();
        let start = sidecar("");
        put(&folder, Some(start.as_bytes()));
        let read_only = |is_read_only| {
            let mut permissions = std::fs::metadata(&folder.sidecar).unwrap().permissions();
            permissions.set_readonly(is_read_only);
            std::fs::set_permissions(&folder.sidecar, permissions).unwrap();
        };
        read_only(true);
        for (name, write) in WRITES {
            let other = Other::new(|_| {});
            let result = write(&mut tool, &folder.raw, &own(), &other, &folder.journal);
            assert!(matches!(result, Err(EditError::Write(_))), "{name}");
            assert_eq!(other.attempts.get(), 1, "{name}");
            assert_eq!(taken(&mut tool), None, "{name}");
            assert_tidy(&folder, &raw, name);
        }
        read_only(false);
        assert_eq!(text_of(&folder), start);
    }

    /// The worker writes while a pool of the import's kind applies a template, all to sidecars that
    /// RawStride refuses.
    #[test]
    fn a_worker_and_a_pool_write_refused_sidecars_at_once() {
        let folder = Folder::new("takeover-pool");
        let body = |number: usize| list(CREATED, &[&place("A", &number.to_string())]);
        let raws: Vec<PathBuf> = (0..12)
            .map(|number| {
                let raw = folder.dir.join(format!("TN1{number:03}.ARW"));
                std::fs::write(&raw, b"not really a raw file").unwrap();
                let start = Refused::Unknown.start(&body(number));
                std::fs::write(raw.with_extension("xmp"), start).unwrap();
                raw
            })
            .collect();
        let (to_worker, to_pool) = raws.split_at(6);

        let setup = WriteSetup {
            journal: folder.journal.clone(),
            checks: Arc::new(NoImageCheck),
            options: own(),
            write_processes: 1,
        };
        let mut worker = MetadataWorker::start_with_backend(factory(), Some(setup)).unwrap();
        for raw in to_worker {
            worker
                .write_edits(raw.clone(), vec![top_city("Worker")])
                .unwrap();
        }
        let mut pool = WritePool::start_with_backend(factory(), 4).unwrap();
        for raw in to_pool {
            let (image, journal) = (raw.clone(), folder.journal.clone());
            pool.submit(
                write_key(raw),
                Box::new(move |tool: &mut dyn MetadataBackend| {
                    let template = template_of(&[
                        (TOP_CITY, text("Pool")),
                        (CREATED, Value::StructList(vec![city("X")])),
                    ]);
                    let checks = &NoImageCheck;
                    let result = tool.apply_template_file_safely(
                        &image,
                        &template,
                        &own(),
                        checks,
                        &journal,
                    );
                    (result.map_err(|error| error.to_string()), taken(tool))
                }),
            );
        }
        for _ in to_pool {
            let (_, answer) = pool.answer_timeout(Duration::from_secs(120)).unwrap();
            let JobAnswer::Done((result, Some(note))) = answer else {
                panic!("a pool's write")
            };
            result.unwrap();
            Refused::Unknown.assert_is(note.refusal.as_ref(), "a pool's write");
            assert_left(
                &note,
                &[(CREATED, LeftReason::WouldBeLost)],
                "a pool's write",
            );
        }
        let mut written = 0;
        let end = Instant::now() + Duration::from_secs(120);
        while written < to_worker.len() {
            assert!(Instant::now() < end, "the worker's writes");
            match worker.try_recv() {
                Ok(WorkerEvent::EditsWritten { result, .. }) => {
                    result.unwrap();
                    written += 1;
                }
                _ => std::thread::sleep(Duration::from_millis(5)),
            }
        }
        for (number, raw) in raws.iter().enumerate() {
            let now = std::fs::read_to_string(raw.with_extension("xmp")).unwrap();
            assert!(now.contains(&format!("<z:Seat>{number}</z:Seat>")), "{now}");
            assert!(
                now.contains(if number < 6 { ">Worker<" } else { ">Pool<" }),
                "{now}"
            );
        }
        folder.assert_clean("the worker and the pool");
    }
}
