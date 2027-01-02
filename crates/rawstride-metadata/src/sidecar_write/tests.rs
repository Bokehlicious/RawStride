//! Tests of RawStride's own writing of a sidecar.
//!
//! Most need ExifTool on PATH (or `PW_EXIFTOOL_PL`) and fail with an explanation without it
//! (docs/TESTING.md §4.5). [`own_write`] makes the whole write on Windows. Elsewhere the Windows file
//! operations are missing, and the steps between the journal's entry and the replace are the real
//! ones ([`crate::safe_write::meanwhile_tests::run_by_hand`]). The tests in [`whole`] run on Windows only.

use std::cell::{Cell, RefCell};
use std::path::PathBuf;

use serde_json::json;

use super::*;
use crate::edit::{Edit, PositionEdit, apply_edits};
use crate::properties::{Occurrence, PropertyDef};
use crate::safe_write::meanwhile_tests::{
    Folder, Step, block_entry, no_hooks, no_room, on_copy, on_each, stop_exiftool,
};
use crate::safe_write::{Meanwhile, NoImageCheck, OriginalState, Stage};
use crate::sidecar_build::new_sidecar;
use crate::sidecar_build::tests::{exiftool, read_with_exiftool};
use crate::sidecar_changes::SidecarChanges;
use crate::sidecar_entries::{EntryNumber, FieldOrigin, Numbers};
use crate::sidecar_settle::LeftReason;
use crate::value::{LangAlt, StructValue, Value};
use crate::write_plan::{WriteSettings, plan};

/// A step of the engine's part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Engine {
    Read,
    Settle,
}

type ChangeBytes = Box<dyn Fn(Vec<u8>) -> Vec<u8>>;

thread_local! {
    static PANIC: Cell<Option<Engine>> = const { Cell::new(None) };
    static BYTES: RefCell<Option<ChangeBytes>> = const { RefCell::new(None) };
}

/// The engine panics at `step` from now on.
pub(super) fn panic_at(step: Option<Engine>) {
    PANIC.set(step);
}

/// Called by the engine's part: panics where this thread's test wants it.
pub(super) fn at(step: Engine) {
    if PANIC.get() == Some(step) {
        panic!("a fault in the engine");
    }
}

/// The engine's bytes as this thread's test wants them.
pub(super) fn engines_bytes(bytes: Vec<u8>) -> Vec<u8> {
    BYTES.with_borrow(|change| match change {
        Some(change) => change(bytes),
        None => bytes,
    })
}

/// The engine makes other bytes than it should, until [`right_engine`].
pub(super) fn wrong_engine(change: impl Fn(Vec<u8>) -> Vec<u8> + 'static) {
    BYTES.set(Some(Box::new(change)));
}

pub(super) fn right_engine() {
    BYTES.set(None);
}

/// These bytes, with no change to compare.
pub(crate) fn finished(bytes: Vec<u8>) -> Finished {
    Finished {
        bytes,
        changes: Vec::new(),
        old: None,
    }
}

const START: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
<rdf:Description rdf:about='' xmlns:Iptc4xmpCore='http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/' \
xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/' \
xmlns:exif='http://ns.adobe.com/exif/1.0/' xmlns:plus='http://ns.useplus.org/ldf/xmp/1.0/' \
xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' \
xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/' xmlns:z='http://example.com/z/' \
xmlns:y='http://example.com/y/'>";
const END: &str = "</rdf:Description></rdf:RDF></x:xmpmeta>";

pub(super) const CREATED: &str = "Iptc4xmpExt:LocationCreated";
pub(super) const SHOWN: &str = "Iptc4xmpExt:LocationShown";
pub(super) const ARTWORKS: &str = "Iptc4xmpExt:ArtworkOrObject";
pub(super) const CITY: &str = "Iptc4xmpExt:City";
pub(super) const TOP_CITY: &str = "photoshop:City";
const REGIONS: &str = "Iptc4xmpExt:ImageRegion";
pub(super) const AT: &str = "<exif:GPSLatitude>1,30.0N</exif:GPSLatitude>\
<exif:GPSLongitude>2,30.0E</exif:GPSLongitude>";

pub(super) fn sidecar(body: &str) -> String {
    format!("{START}{body}{END}")
}

pub(super) fn list(id: &str, entries: &[&str]) -> String {
    let entry = |body: &&str| format!("<rdf:li rdf:parseType='Resource'>{body}</rdf:li>");
    let entries: String = entries.iter().map(entry).collect();
    format!("<{id}><rdf:Bag>{entries}</rdf:Bag></{id}>")
}

pub(super) fn place(city: &str, seat: &str) -> String {
    format!("<Iptc4xmpExt:City>{city}</Iptc4xmpExt:City><z:Seat>{seat}</z:Seat>")
}

pub(super) fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

pub(super) fn texts(items: &[&str]) -> Value {
    Value::List(items.iter().map(|item| (*item).to_owned()).collect())
}

fn number(text: &str) -> Value {
    Value::Number(text.to_owned())
}

fn date(xmp: &str) -> Value {
    Value::Date(IptcDate::parse_xmp(xmp).unwrap())
}

pub(super) fn languages(entries: &[(&str, &str)]) -> Value {
    let owned = |(language, text): &(&str, &str)| ((*language).to_owned(), (*text).to_owned());
    Value::LangAlt(LangAlt::from_entries(entries.iter().map(owned).collect()))
}

pub(super) fn city(name: &str) -> StructValue {
    StructValue {
        fields: vec![(CITY.to_owned(), text(name))],
    }
}

/// An edit of a whole property.
pub(super) fn whole_property(id: &str, value: Value) -> Edit {
    match value {
        Value::StructList(entries) if id == CREATED => Edit::Locations { entries },
        value => Edit::Set {
            property: id.to_owned(),
            field: None,
            value,
        },
    }
}

pub(super) fn clear(id: &str) -> Edit {
    Edit::Clear {
        property: id.to_owned(),
        field: None,
    }
}

pub(super) fn position(latitude: &str, longitude: &str, altitude: Option<&str>) -> Edit {
    Edit::Position {
        position: Some(PositionEdit {
            latitude: latitude.to_owned(),
            longitude: longitude.to_owned(),
            altitude: altitude.map(str::to_owned),
        }),
        keep_other: false,
    }
}

pub(super) fn top_city(name: &str) -> Edit {
    whole_property(TOP_CITY, text(name))
}

/// The places of `window`, a sidecar as it was when the edit was begun, are these now, each from the
/// old one with the number.
pub(super) fn numbered(
    window: &Metadata,
    id: &str,
    entries: Vec<(StructValue, Option<usize>)>,
) -> Edit {
    let mut origin = window.list_origin(id);
    origin.numbers = Some(Numbers {
        entries: entries
            .iter()
            .map(|(_, from)| EntryNumber {
                from: *from,
                fields: Vec::<(String, FieldOrigin)>::new(),
            })
            .collect(),
        removed: Vec::new(),
    });
    let entries = entries.into_iter().map(|(entry, _)| entry).collect();
    Edit::Numbered {
        edit: Box::new(whole_property(id, Value::StructList(entries))),
        origin,
    }
}

/// The write as the app is to make it: the whole of it on Windows, else what can be made.
fn own_write(
    tool: &mut ExifTool,
    folder: &Folder,
    before: &Before,
    plan: &WritePlan,
    metadata: &Metadata,
) -> Result<OwnReport, OwnWriteError> {
    let (raw, journal) = (&folder.raw, &folder.journal);
    tool.write_own_from(before, raw, plan, metadata, &NoImageCheck, journal)
}

fn before_of(folder: &Folder) -> Before {
    Before::take(&folder.raw).unwrap().unwrap()
}

/// The plan of a change of what the sidecar has now, and the metadata it was made from.
pub(super) fn planned(
    tool: &mut ExifTool,
    folder: &Folder,
    change: impl FnOnce(&mut Metadata),
) -> (WritePlan, Metadata) {
    let read = tool
        .read_metadata(&folder.raw, crate::iim::Fallback::default())
        .unwrap();
    let mut metadata = read.reconciled.metadata;
    change(&mut metadata);
    let plan = plan(&metadata, &read.state, WriteSettings::default()).unwrap();
    (plan, metadata)
}

fn edited(
    tool: &mut ExifTool,
    folder: &Folder,
    edits: &[Edit],
) -> Result<OwnReport, OwnWriteError> {
    let before = before_of(folder);
    let (plan, metadata) = planned(tool, folder, |metadata| {
        apply_edits(metadata, edits).unwrap();
    });
    own_write(tool, folder, &before, &plan, &metadata)
}

pub(super) fn put(folder: &Folder, start: Option<&[u8]>) {
    let _ = std::fs::remove_file(&folder.sidecar);
    if let Some(bytes) = start {
        std::fs::write(&folder.sidecar, bytes).unwrap();
    }
}

/// The sidecar's bytes; `None` when there is no sidecar.
pub(super) fn bytes_of(folder: &Folder) -> Option<Vec<u8>> {
    std::fs::read(&folder.sidecar).ok()
}

/// The sidecar has these bytes, the folder nothing but the RAW, the sidecar and the journal's
/// folder, and the journal no entry.
#[track_caller]
fn assert_only(folder: &Folder, sidecar: Option<&[u8]>, what: &str) {
    assert!(
        bytes_of(folder).as_deref() == sidecar,
        "{what}: the sidecar"
    );
    folder.assert_clean(what);
    let mut files: Vec<_> = std::fs::read_dir(&folder.dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    let mut expected = vec!["TN0001.ARW", "TN0001.xmp", "journal"];
    expected.retain(|name| sidecar.is_some() || *name != "TN0001.xmp");
    assert_eq!(files, expected, "{what}");
    assert_eq!(
        std::fs::read(&folder.raw).unwrap(),
        b"not really a raw file",
        "{what}"
    );
}

#[track_caller]
fn refusal(result: Result<OwnReport, OwnWriteError>, what: &str) -> Refusal {
    match result {
        Err(OwnWriteError::Refused(refusal)) => *refusal,
        other => panic!("{what}: no refusal: {other:?}"),
    }
}

/// The reason for which the copy was not accepted.
#[track_caller]
fn refused_copy(result: Result<OwnReport, OwnWriteError>, what: &str) -> String {
    match refusal(result, what).reason {
        RefusalReason::Copy(reason) => reason,
        other => panic!("{what}: {other:?}"),
    }
}

#[track_caller]
fn failure(result: Result<OwnReport, OwnWriteError>, what: &str) -> SafeWriteError {
    match result {
        Err(OwnWriteError::Failed(error)) => *error,
        other => panic!("{what}: no failure: {other:?}"),
    }
}

#[track_caller]
fn assert_written(result: Result<OwnReport, OwnWriteError>, folder: &Folder, what: &str) -> Report {
    let report = result.unwrap_or_else(|error| panic!("{what}: {error}: {error:?}"));
    let target = folder.sidecar.clone();
    assert_eq!(report.write, WriteReport::Written { target }, "{what}");
    folder.assert_clean(what);
    report.entries
}

/// A value of the kind the table gives, with characters that are written in another way in XML.
fn value_for(def: &PropertyDef) -> Value {
    match (def.kind, def.occurrence) {
        (ValueKind::Struct(name), Occurrence::Single) => Value::Struct(whole_entry(name)),
        (ValueKind::Struct(name), Occurrence::Multi) => {
            let first = whole_entry(name);
            let second = StructValue {
                fields: first.fields.iter().take(1).cloned().collect(),
            };
            let mut entries = vec![first, second];
            entries.truncate(properties::max_entries(def.xmp_id).unwrap_or(2));
            Value::StructList(entries)
        }
        (ValueKind::Integer, Occurrence::Multi) => texts(&["35", "7"]),
        (_, Occurrence::Multi) => texts(&["a\\n, [b]|", "x\ny", def.xmp_id]),
        (ValueKind::LangAlt, _) => languages(&[("x-default", "å = \"b\"\nc\\d")]),
        (ValueKind::Date, _) => date("2026-05-17T10:20:30.25+02:00"),
        (ValueKind::Integer | ValueKind::Number, _) => number("4"),
        (ValueKind::Uri, _) if PLUS_PROPERTIES.contains(&def.xmp_id) => text(match def.xmp_id {
            "plus:ModelReleaseStatus" => "MR-UMR",
            "plus:PropertyReleaseStatus" => "PR-LPR",
            "plus:MinorModelAgeDisclosure" => "AG-A25",
            _ => "DMI-PROHIBITED",
        }),
        (ValueKind::Uri | ValueKind::Url, _) => text("https://example.com/a?b=c&d=%7C"),
        _ if def.xmp_id == "xmpRights:Marked" => text("True"),
        _ => text("[a] {b} | c\\ <&>"),
    }
}

/// A structure with a value in every field that ExifTool has a name for.
fn whole_entry(name: &str) -> StructValue {
    let fields = properties::struct_def(name).unwrap().fields.iter();
    let value = |field: &FieldDef| match (field.xmp_id, field.kind, field.occurrence) {
        (GPS_LATITUDE, ..) => number("-59.325"),
        (GPS_LONGITUDE, ..) => number("18.0541666667"),
        (GPS_ALTITUDE, ..) => number("28.5"),
        (GPS_ALTITUDE_REF, ..) => number("1"),
        (LICENSOR_TELEPHONE_TYPE_1, ..) => text("cell"),
        (LICENSOR_TELEPHONE_TYPE_2, ..) => text("pager"),
        (_, ValueKind::Struct(name), Occurrence::Single) => Value::Struct(whole_entry(name)),
        (_, ValueKind::Struct(name), Occurrence::Multi) => {
            Value::StructList(vec![whole_entry(name)])
        }
        (_, ValueKind::Integer | ValueKind::Number, _) => number("1"),
        (_, ValueKind::Date, _) => date("2026-05-17T10:20:30+02:00"),
        (_, ValueKind::LangAlt, _) => languages(&[
            ("x-default", "[å], {b}|\n\\c"),
            ("sv", " ö"),
            ("en-US", "o=o"),
        ]),
        (_, _, Occurrence::Multi) => texts(&["[a], b", "c|d}", field.xmp_id]),
        (_, ValueKind::Uri | ValueKind::Url, _) => text("https://example.com/a,b?c={d}|e"),
        _ => text(" {a}, [b]|\\ \"c\"\n<&>"),
    };
    StructValue {
        fields: fields
            .filter(|field| field.et_tag.is_some_and(|tag| !tag.is_empty()))
            .map(|field| (field.xmp_id.to_owned(), value(field)))
            .collect(),
    }
}

/// The properties that can be edited and that RawStride writes.
fn table() -> impl Iterator<Item = &'static PropertyDef> {
    properties::properties()
        .filter(|def| !properties::is_deprecated_iim(def.xmp_id) && def.xmp_id != REGIONS)
}

const GOLDEN: &[u8] = include_bytes!("../../tests/golden/raw.xmp");

/// Values as attributes, an entry with a detail RawStride does not know, and `\r\n`.
const ATTRIBUTES: &str = "<?xpacket begin='\u{feff}' id='W5M0MpCehiHzreSzNTczkc9d'?>\r\n\
<x:xmpmeta xmlns:x='adobe:ns:meta/'>\r\n\
 <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\r\n\
  <rdf:Description rdf:about=''\r\n\
    xmlns:xmp='http://ns.adobe.com/xap/1.0/'\r\n\
    xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/'\r\n\
    xmlns:dc='http://purl.org/dc/elements/1.1/'\r\n\
    xmlns:z='http://example.com/z/'\r\n\
   xmp:Rating='2'\r\n\
   xmp:MetadataDate='2026-05-17T10:20:30Z'\r\n\
   photoshop:City='Ume&#xe5;'\r\n\
   z:Exposure='+0.35'>\r\n\
   <dc:title><rdf:Alt><rdf:li xml:lang='x-default'>Old</rdf:li>\
<rdf:li xml:lang='sv'>Gammal</rdf:li></rdf:Alt></dc:title>\r\n\
   <z:Curve><rdf:Seq><rdf:li>0, 0</rdf:li><rdf:li>255, 255</rdf:li></rdf:Seq></z:Curve>\r\n\
  </rdf:Description>\r\n </rdf:RDF>\r\n</x:xmpmeta>\r\n<?xpacket end='w'?>";

fn utf16(text: &str) -> Vec<u8> {
    let units = std::iter::once(0xfeff).chain(text.encode_utf16());
    units.flat_map(u16::to_le_bytes).collect()
}

/// What a write starts from.
fn starts() -> Vec<(&'static str, Option<Vec<u8>>)> {
    let mut all = Metadata::new();
    for def in table() {
        all.set(def.xmp_id, value_for(def)).unwrap();
    }
    let state = crate::write_plan::FileState {
        kind: crate::reconcile::FileKind::Raw,
        iim_present: false,
        iim_charset: crate::iim::CodedCharset::Absent,
        iim_values: Vec::new(),
        digest: crate::reconcile::IimDigest::Missing,
        exif_present: Default::default(),
        xmp_present: Default::default(),
    };
    let changes = plan(&all, &state, WriteSettings::default())
        .unwrap()
        .sidecar;
    let SidecarChanges::Given(changes) = changes else {
        panic!("{changes:?}")
    };
    let changes: Vec<_> = changes.iter().map(SidecarChange::as_change).collect();
    vec![
        ("no sidecar", None),
        ("nothing in it", Some(sidecar("").into_bytes())),
        ("golden", Some(GOLDEN.to_vec())),
        ("attributes", Some(ATTRIBUTES.as_bytes().to_vec())),
        ("UTF-16", Some(utf16(ATTRIBUTES))),
        ("everything", new_sidecar(&changes).unwrap()),
    ]
}

/// Every kind of change of single values and whole properties.
fn all_edits() -> Vec<(String, Vec<Edit>)> {
    let mut all: Vec<(String, Vec<Edit>)> = Vec::new();
    for def in table() {
        let id = def.xmp_id;
        all.push((
            format!("set {id}"),
            vec![whole_property(id, value_for(def))],
        ));
        all.push((format!("clear {id}"), vec![clear(id)]));
    }
    let created = "photoshop:DateCreated";
    let keywords = |items: &[&str]| whole_property("dc:subject", texts(items));
    let one_language = |id: &str| whole_property(id, languages(&[("x-default", " New ")]));
    for (name, edit) in [
        (
            "north, west",
            position("59.3251172", "-18.0710935", Some("28.5")),
        ),
        ("below the sea", position("-33.5", "151.25", Some("-3.25"))),
        ("-0 and +5", position("-0", "+5", None)),
        (
            "many decimals",
            position(
                "10.9999999999999998",
                "-0.0166666666666666",
                Some("8.1234567891"),
            ),
        ),
        (
            "no position",
            Edit::Position {
                position: None,
                keep_other: false,
            },
        ),
        ("line breaks", top_city("a\nb\\n\r\nc")),
        ("spaces at the ends", top_city("  a ")),
        ("line breaks at the ends", top_city("\na\n")),
        ("tabs at the ends", top_city("\ta\t")),
        ("only a tab", top_city("\t")),
        ("a bracket", top_city("[a]")),
        ("a coded text", top_city("base64:QQ==")),
        ("other line ends", top_city("a\u{85}b\u{2028}c")),
        ("a number as text", top_city("007")),
        ("a word like a truth value", top_city("true")),
        ("one keyword", keywords(&["a"])),
        ("numbers as keywords", keywords(&["007", "1.50"])),
        ("blank keywords", keywords(&["a", "", " b ", "  ", "\t"])),
        ("one language", one_language("dc:title")),
        (
            "one language of a description",
            one_language("dc:description"),
        ),
        (
            "a rating with a sign",
            whole_property("xmp:Rating", number("+5")),
        ),
        (
            "a rating with decimals",
            whole_property("xmp:Rating", number("2.50")),
        ),
        (
            "a prefix already there",
            whole_property(
                "plus:DataMining",
                text(&format!("{PLUS_PREFIX}DMI-ALLOWED")),
            ),
        ),
        ("a year", whole_property(created, date("2026"))),
        ("a month", whole_property(created, date("2026-05"))),
        ("a day", whole_property(created, date("2026-05-17"))),
        ("minutes", whole_property(created, date("2026-05-17T10:20"))),
        (
            "UTC",
            whole_property(created, date("2026-05-17T10:20:30.0250Z")),
        ),
    ] {
        all.push((name.to_owned(), vec![edit]));
    }
    all
}

/// Every right copy is accepted, and the sidecar has the engine's bytes.
#[test]
fn right_copies_are_accepted() {
    let mut tool = exiftool();
    let folder = Folder::new("own-right");
    let (mut written, mut unchanged) = (0, Vec::new());
    for (start, bytes) in starts() {
        for (name, edits) in all_edits() {
            let what = format!("{start}, {name}");
            put(&folder, bytes.as_deref());
            let result = edited(&mut tool, &folder, &edits);
            if let Ok(OwnReport {
                write: WriteReport::Unchanged,
                ..
            }) = result
            {
                assert_only(&folder, bytes.as_deref(), &what);
                unchanged.push(what);
                continue;
            }
            assert_written(result, &folder, &what);
            assert_ne!(bytes_of(&folder), bytes, "{what}");
            written += 1;
        }
    }
    // Only what was not there is cleared without a write, or what is set to what it was.
    unchanged.retain(|what| {
        !what.contains(", clear ")
            && !what.contains(", no position")
            && !what.starts_with("everything, set ")
    });
    assert_eq!(unchanged, Vec::<String>::new());
    println!("{written} copies accepted");
    assert!(written > 500, "{written}");
}

/// Entries with something that RawStride does not know or cannot read, and lists that are left.
#[test]
fn right_copies_with_kept_details_are_accepted() {
    let mut tool = exiftool();
    let folder = Folder::new("own-kept");
    let seat = "<z:Seat>1</z:Seat>";
    let (a, b) = (place("A", "1"), place("B", "2"));
    let created = |entries: &[&str]| sidecar(&list(CREATED, entries));
    let nested = "<z:Row rdf:parseType='Resource'><z:a>1</z:a><y:b>2</y:b></z:Row>";
    let in_languages = "<z:Note><rdf:Alt><rdf:li xml:lang='x-default'>n</rdf:li>\
                        <rdf:li xml:lang='sv'>m</rdf:li></rdf:Alt></z:Note>";
    let empty = "<Iptc4xmpExt:Sublocation></Iptc4xmpExt:Sublocation>";
    let bad_date = "<Iptc4xmpExt:AODateCreated>1880-1890</Iptc4xmpExt:AODateCreated>\
                    <Iptc4xmpExt:AOSource>s</Iptc4xmpExt:AOSource>";
    let art = StructValue {
        fields: vec![
            (
                "Iptc4xmpExt:AOTitle".to_owned(),
                languages(&[("x-default", "T")]),
            ),
            ("Iptc4xmpExt:AOSource".to_owned(), text("new")),
        ],
    };
    let at = position("3", "4", Some("-5.5"));
    // The first entry gets the city X, from the old one with the number.
    let changed = |from| vec![(city("X"), Some(from))];
    type Numbers = Vec<(StructValue, Option<usize>)>;
    type Case<'a> = (&'a str, String, Option<(&'a str, Numbers)>, Vec<Edit>);
    let cases: Vec<Case> = vec![
        (
            "only details in the first place, position",
            created(&[seat, &a]),
            None,
            vec![at.clone()],
        ),
        (
            "only details in the last place, position",
            created(&[&a, seat]),
            None,
            vec![at.clone()],
        ),
        (
            "only details, text",
            created(&[seat, &a]),
            Some((CREATED, changed(1))),
            vec![],
        ),
        (
            "a position in the second place",
            created(&[&a, &format!("{b}{AT}")]),
            None,
            vec![at.clone()],
        ),
        (
            "an empty field",
            created(&[&format!("{a}{empty}")]),
            Some((CREATED, changed(0))),
            vec![],
        ),
        (
            "a detail inside a detail",
            created(&[&format!("{a}{nested}")]),
            Some((CREATED, changed(0))),
            vec![],
        ),
        (
            "a detail in languages",
            created(&[&format!("{a}{in_languages}")]),
            Some((CREATED, changed(0))),
            vec![],
        ),
        (
            "another order, one new",
            sidecar(&list(SHOWN, &[&a, &b])),
            Some((
                SHOWN,
                vec![
                    (city("B"), Some(1)),
                    (city("New"), None),
                    (city("A2"), Some(0)),
                ],
            )),
            vec![],
        ),
        (
            "an unreadable date",
            sidecar(&list(ARTWORKS, &[bad_date])),
            Some((ARTWORKS, vec![(art, Some(0))])),
            vec![],
        ),
        (
            "Licensor's list type",
            sidecar(&list(
                "plus:Licensor",
                &["<plus:LicensorName>N</plus:LicensorName>"],
            )),
            None,
            vec![top_city("X")],
        ),
        (
            "a list and a position",
            created(&[&a, &b]),
            Some((CREATED, vec![(city("A"), Some(0)), (city("B2"), Some(1))])),
            vec![at],
        ),
    ];
    for (name, start, numbers, mut edits) in cases {
        put(&folder, Some(start.as_bytes()));
        if let Some((id, entries)) = numbers {
            let (_, window) = planned(&mut tool, &folder, |_| {});
            edits.insert(0, numbered(&window, id, entries));
        }
        let result = edited(&mut tool, &folder, &edits);
        let report = assert_written(result, &folder, name);
        assert_eq!(report.left, [], "{name}");
        let now = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
        assert_ne!(now, start, "{name}");
        assert_eq!(
            now.matches("Seat>").count(),
            start.matches("Seat>").count(),
            "{name}"
        );
    }
}

/// ExifTool gives either one of two details with the same name, so the comparison of everything else
/// in the sidecar ([`crate::verify::verify_copy`]) may refuse a right copy. Then nothing is written.
#[test]
fn a_detail_that_is_there_twice_is_written_or_refused() {
    let mut tool = exiftool();
    let folder = Folder::new("own-twice");
    let details = format!("{}<y:Seat>2</y:Seat>", place("A", "1"));
    let start = sidecar(&list(CREATED, &[&details]));
    put(&folder, Some(start.as_bytes()));
    let (_, window) = planned(&mut tool, &folder, |_| {});
    let edit = numbered(&window, CREATED, vec![(city("X"), Some(0))]);
    for _ in 0..5 {
        put(&folder, Some(start.as_bytes()));
        match edited(&mut tool, &folder, std::slice::from_ref(&edit)) {
            Err(error) => {
                let told = refused_copy(Err(error), "twice");
                assert!(told.contains("LocationCreatedSeat"), "{told}");
                assert_only(&folder, Some(start.as_bytes()), "twice");
            }
            written => {
                assert_written(written, &folder, "twice");
                let now = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
                assert_eq!(now, start.replace(">A<", ">X<"));
            }
        }
    }
}

/// A list that another program changed after the edit was begun is left, and the rest is written.
#[test]
fn a_list_that_is_left_stays_and_the_rest_is_written() {
    let mut tool = exiftool();
    let folder = Folder::new("own-left");
    let old = sidecar(&list(CREATED, &[&place("A", "1")]));
    put(&folder, Some(old.as_bytes()));
    let (_, window) = planned(&mut tool, &folder, |_| {});
    let edit = numbered(&window, CREATED, vec![(city("X"), Some(0))]);
    let theirs = sidecar(&list(CREATED, &[&place("Theirs", "1")]));
    let is_left = |report: &Report| {
        matches!(&report.left[..], [left] if left.property == CREATED
            && left.reason == LeftReason::Changed)
    };

    put(&folder, Some(theirs.as_bytes()));
    let result = edited(&mut tool, &folder, &[edit.clone(), top_city("X")]);
    assert!(is_left(&assert_written(result, &folder, "another field")));
    let now = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
    assert!(
        now.contains(&list(CREATED, &[&place("Theirs", "1")])),
        "{now}"
    );
    assert!(now.contains("<photoshop:City>X</photoshop:City>"), "{now}");

    put(&folder, Some(theirs.as_bytes()));
    let result = edited(
        &mut tool,
        &folder,
        &[edit.clone(), position("3", "4", None)],
    );
    assert!(is_left(&assert_written(result, &folder, "a position")));
    let now = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
    assert!(now.contains(&place("Theirs", "1")), "{now}");
    assert_eq!(now.matches("<exif:GPSLatitude>3,0").count(), 2, "{now}");

    // All that was asked is left: no copy is made, and the report still says it.
    put(&folder, Some(theirs.as_bytes()));
    on_copy(Step::Begun, |_| panic!("a copy"));
    let report = edited(&mut tool, &folder, std::slice::from_ref(&edit)).unwrap();
    assert_eq!(report.write, WriteReport::Unchanged);
    assert!(is_left(&report.entries));
    assert_only(&folder, Some(theirs.as_bytes()), "all left");
    no_hooks();

    // The copy is refused after the list was left: whoever writes instead is told of the list.
    wrong_engine(|bytes| replaced(bytes, ">X<", ">Y<"));
    let result = edited(&mut tool, &folder, &[edit, top_city("X")]);
    right_engine();
    let refusal = refusal(result, "left and refused");
    assert_eq!(refusal.left, [CREATED]);
    assert!(is_left(&refusal.report));
    assert_only(&folder, Some(theirs.as_bytes()), "left and refused");
}

/// The camera has a title in two languages, which the plan's metadata has too; the sidecar gets the
/// changed one only.
#[test]
fn a_title_that_the_camera_has_in_more_languages_is_accepted() {
    let mut tool = exiftool();
    let folder = Folder::new("own-camera");
    let camera = json!({"XMP-dc:Title": "Cam", "XMP-dc:Title-sv": "Kam"});
    let in_swedish = "<dc:title><rdf:Alt><rdf:li xml:lang='sv'>S</rdf:li>\
                      <rdf:li xml:lang='en'>E</rdf:li></rdf:Alt></dc:title>";
    for start in [None, Some(sidecar("")), Some(sidecar(in_swedish))] {
        put(&folder, start.as_deref().map(str::as_bytes));
        let read = match &start {
            Some(_) => Json::Object(read_with_exiftool(&mut tool, &folder.sidecar).unwrap()),
            None => Json::Null,
        };
        let mut metadata = crate::read::raw_metadata(&camera, &read).metadata;
        let title = languages(&[("x-default", "New")]);
        apply_edits(&mut metadata, &[whole_property("dc:title", title)]).unwrap();
        let now = tool.read_metadata(&folder.raw, crate::iim::Fallback::default());
        let plan = plan(&metadata, &now.unwrap().state, WriteSettings::default()).unwrap();
        let before = before_of(&folder);
        let result = own_write(&mut tool, &folder, &before, &plan, &metadata);
        let what = format!("{start:?}");
        assert_written(result, &folder, &what);
        let now = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
        assert!(now.contains("New") && !now.contains("Kam"), "{now}");
        let has_others = now.contains(">S<") && now.contains(">E<");
        assert_eq!(has_others, start.is_some_and(|start| start.contains(">S<")));
    }
}

/// The five kinds of write: ExifTool reads the same from RawStride's copy as from the one it makes
/// itself of the plan's arguments. Rotation and capture time have no metadata.
#[test]
fn the_five_writes_are_read_as_exiftools_own() {
    use crate::template::{Mode, Template, TemplateField, apply};
    let mut tool = exiftool();
    let folder = Folder::new("own-five");
    let own = Folder::new("exiftools-own");
    let edits = [
        whole_property("dc:title", languages(&[("x-default", "New")])),
        whole_property("dc:creator", texts(&["Test Testsson"])),
        clear("photoshop:Headline"),
        whole_property(CREATED, Value::StructList(vec![city("Lund")])),
        position("59.5", "-18.25", Some("28.5")),
    ];
    let field = |property: &str, mode, value| TemplateField {
        property: property.to_owned(),
        field: None,
        mode,
        value: Some(value),
    };
    let template = Template {
        fields: vec![
            field("dc:subject", Mode::Append, texts(&["from a template"])),
            field("xmpRights:Marked", Mode::Replace, text("False")),
            field(TOP_CITY, Mode::Replace, text("Lund")),
        ],
    };
    let mut compared = 0;
    for (start, bytes) in starts() {
        put(&folder, bytes.as_deref());
        let mut plans = vec![
            (
                "rating",
                planned(&mut tool, &folder, |metadata| {
                    metadata.set("xmp:Rating", number("4")).unwrap();
                    metadata.set("xmp:Label", text("Röd")).unwrap();
                }),
            ),
            (
                "edits",
                planned(&mut tool, &folder, |metadata| {
                    apply_edits(metadata, &edits).unwrap();
                }),
            ),
            (
                "template",
                planned(&mut tool, &folder, |metadata| {
                    apply(&template, metadata).unwrap();
                }),
            ),
            (
                "rotation",
                (crate::edit::tests::raw_orientation_plan(8), Metadata::new()),
            ),
        ];
        let times = crate::capture_time::tests::raw_plans();
        plans.extend(times.map(|(name, plan)| (name, (plan, Metadata::new()))));
        for (name, (plan, metadata)) in plans {
            let what = format!("{start}, {name}");
            put(&folder, bytes.as_deref());
            put(&own, bytes.as_deref());
            let before = before_of(&folder);
            let result = own_write(&mut tool, &folder, &before, &plan, &metadata);
            assert_written(result, &folder, &what);
            let mut args = plan.options.clone();
            args.push("-overwrite_original".to_owned());
            args.extend(plan.args.iter().cloned());
            args.push(own.sidecar.to_string_lossy().into_owned());
            let answer = tool.execute(&args).unwrap();
            assert!(answer.contains("1 image files"), "{what}: {answer}");
            let mut read = |folder: &Folder| {
                let mut read = read_with_exiftool(&mut tool, &folder.sidecar).unwrap();
                read.remove("SourceFile");
                read.remove("XMP-x:XMPToolkit");
                read
            };
            let (ours, theirs) = (read(&folder), read(&own));
            assert_same(&Json::Object(ours), &Json::Object(theirs), &what);
            compared += 1;
        }
    }
    assert_eq!(compared, 6 * 7);
}

/// The same but for the last decimals of a position.
#[track_caller]
fn assert_same(ours: &Json, theirs: &Json, what: &str) {
    match (ours, theirs) {
        (Json::Object(ours), Json::Object(theirs)) => {
            let keys = |object: &Object| {
                let mut keys: Vec<_> = object.keys().cloned().collect();
                keys.sort();
                keys
            };
            assert_eq!(keys(ours), keys(theirs), "{what}");
            for (key, ours) in ours {
                assert_same(ours, &theirs[key], &format!("{what}, {key}"));
            }
        }
        (Json::Array(ours), Json::Array(theirs)) => {
            assert_eq!(ours.len(), theirs.len(), "{what}");
            for (ours, theirs) in ours.iter().zip(theirs) {
                assert_same(ours, theirs, what);
            }
        }
        _ if what.contains("GPS") => {
            let number = |json| scalar_text(json).unwrap().parse::<f64>().unwrap();
            assert!((number(ours) - number(theirs)).abs() <= DEGREES, "{what}");
        }
        _ => assert_eq!(ours, theirs, "{what}"),
    }
}

/// `text` is in the bytes once, and is this instead.
#[track_caller]
fn replaced(bytes: Vec<u8>, old: &str, new: &str) -> Vec<u8> {
    let text = String::from_utf8(bytes).unwrap();
    assert_eq!(text.matches(old).count(), 1, "{old} in {text}");
    text.replace(old, new).into_bytes()
}

/// The sidecar for the wrong copies.
fn many_things() -> String {
    let places = list(
        CREATED,
        &[
            &format!(
                "{}<Iptc4xmpExt:Sublocation></Iptc4xmpExt:Sublocation>",
                place("A", "1")
            ),
            &place("B", "2"),
        ],
    );
    sidecar(&format!(
        "{places}<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>T</rdf:li>\
         <rdf:li xml:lang='sv'>S</rdf:li></rdf:Alt></dc:title>\
         <photoshop:City>Old</photoshop:City><photoshop:Credit>neighbour</photoshop:Credit>\
         <photoshop:Headline>goes</photoshop:Headline>"
    ))
}

/// The edits of [`many_things`].
fn many_edits(tool: &mut ExifTool, folder: &Folder) -> Vec<Edit> {
    let (_, window) = planned(tool, folder, |_| {});
    vec![
        numbered(
            &window,
            CREATED,
            vec![(city("A2"), Some(0)), (city("B2"), Some(1))],
        ),
        whole_property("dc:title", languages(&[("x-default", "New")])),
        top_city("Q"),
        clear("photoshop:Headline"),
    ]
}

/// A copy with something else in it than what was asked is refused and the sidecar is untouched.
#[test]
fn wrong_copies_are_refused() {
    let mut tool = exiftool();
    let folder = Folder::new("own-wrong");
    let start = many_things();
    put(&folder, Some(start.as_bytes()));
    let edits = many_edits(&mut tool, &folder);
    let result = edited(&mut tool, &folder, &edits);
    assert_written(result, &folder, "the right copy");
    let good = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();

    let (seats, first) = (
        "<z:Seat>1</z:Seat>",
        "<Iptc4xmpExt:City>A2</Iptc4xmpExt:City>",
    );
    let second = "<Iptc4xmpExt:City>B2</Iptc4xmpExt:City>";
    let empty = "<Iptc4xmpExt:Sublocation></Iptc4xmpExt:Sublocation>";
    let city = "<photoshop:City>Q</photoshop:City>";
    let swedish = "<rdf:li xml:lang='sv'>S</rdf:li>";
    let credit = "<photoshop:Credit>neighbour</photoshop:Credit>";
    let swap = |a: &str, b: &str| good.replace(a, "\u{1}").replace(b, a).replace('\u{1}', b);
    let read = |id| format!("ExifTool does not read {id} from it as it was to be written");
    let (places, title, top) = (read(CREATED), read("dc:title"), read(TOP_CITY));
    let mut seen = Vec::new();
    for (name, bad, reason) in [
        ("a wrong value", good.replace(">Q<", ">q<"), &top[..]),
        ("white space at the end", good.replace(">Q<", ">Q <"), &top),
        ("a missing value", good.replace(city, ""), &top),
        ("an empty value", good.replace(">Q<", "><"), &top),
        ("a wrong value in an entry", good.replace(">B2<", ">B<"), &places),
        ("a missing value in an entry", good.replace(second, ""), &places),
        ("a wrong language", good.replace("'x-default'>New", "'en'>New"), &title),
        ("another language's text", good.replace(">S<", ">Z<"), &title),
        ("another language lost", good.replace(swedish, ""), &title),
        (
            "another language more",
            good.replace(swedish, &format!("{swedish}<rdf:li xml:lang='de'>N</rdf:li>")),
            &title,
        ),
        ("the cities of two entries swapped", swap(first, second), &places),
        ("a detail lost", good.replace(seats, ""), &places),
        ("a detail changed", good.replace(seats, "<z:Seat>3</z:Seat>"), &places),
        ("the details of two entries swapped", swap("Seat>1<", "Seat>2<"), &places),
        (
            "a detail moved to another entry",
            good.replace(seats, "").replace(second, &format!("{second}<z:Row>1</z:Row>")),
            &places,
        ),
        ("a kept field lost", good.replace(empty, ""), &places),
        ("a kept field changed", good.replace(empty, &empty.replace("><", ">x<")), &places),
        (
            "a value more in an entry",
            good.replace(second, &format!("{second}<Iptc4xmpExt:CountryName>x</Iptc4xmpExt:CountryName>")),
            &places,
        ),
        (
            "an entry more",
            good.replace("</rdf:li></rdf:Bag></Iptc4xmpExt:LocationCreated>",
                &format!("</rdf:li><rdf:li rdf:parseType='Resource'>{second}</rdf:li></rdf:Bag></Iptc4xmpExt:LocationCreated>")),
            &places,
        ),
        (
            "a value in another property",
            good.replace(city, "<photoshop:State>Q</photoshop:State>"),
            "",
        ),
        ("a neighbour removed", good.replace(credit, ""), ""),
        ("a neighbour changed", good.replace("neighbour", "other"), ""),
        (
            "a removed property still there",
            good.replace(credit, &format!("{credit}<photoshop:Headline>goes</photoshop:Headline>")),
            "ExifTool does not read photoshop:Headline from it as it was to be written",
        ),
        ("cut off", good[..good.len() - 60].to_owned(), ""),
        ("nothing", String::new(), ""),
        ("no XMP", "no XMP".to_owned(), ""),
    ] {
        assert_ne!(bad, good, "{name}");
        put(&folder, Some(start.as_bytes()));
        wrong_engine(move |_| bad.clone().into_bytes());
        let result = edited(&mut tool, &folder, &edits);
        right_engine();
        let told = refused_copy(result, name);
        assert!(told.contains(reason) && !told.is_empty(), "{name}: {told}");
        assert_only(&folder, Some(start.as_bytes()), name);
        assert!(!seen.contains(&name));
        seen.push(name);
    }
}

/// The same for a new sidecar, where ExifTool must also have nothing at all to remark.
#[test]
fn a_wrong_new_sidecar_is_refused() {
    let mut tool = exiftool();
    let folder = Folder::new("own-wrong-new");
    let edits = [
        top_city("Q"),
        whole_property("dc:subject", texts(&["a", "b"])),
    ];
    put(&folder, None);
    assert_written(
        edited(&mut tool, &folder, &edits),
        &folder,
        "the right copy",
    );
    let good = String::from_utf8(bytes_of(&folder).unwrap()).unwrap();
    let cut_before = |tag: &str| good[..good.find(tag).unwrap()].to_owned();
    let swapped = good.replace(">a<", ">c<").replace(">b<", ">a<");
    let more = "<photoshop:State>x</photoshop:State><photoshop:City>";
    for (name, bad, reason) in [
        (
            "a wrong value",
            good.replace(">Q<", ">q<"),
            "photoshop:City",
        ),
        ("two swapped", swapped.replace(">c<", ">b<"), "dc:subject"),
        (
            "a value more",
            good.replace("<photoshop:City>", more),
            "State",
        ),
        // ExifTool reads all values of this one, and has a remark.
        ("cut off", cut_before("</x:xmpmeta>"), "validation check"),
        ("cut off sooner", cut_before("</rdf:RDF>"), ""),
        ("nothing", String::new(), ""),
    ] {
        assert_ne!(bad, good, "{name}");
        put(&folder, None);
        wrong_engine(move |_| bad.clone().into_bytes());
        let result = edited(&mut tool, &folder, &edits);
        right_engine();
        let told = refused_copy(result, name);
        assert!(told.contains(reason), "{name}: {told}");
        assert_only(&folder, None, name);
    }
}

/// A copy that is not there any more, or has other bytes than were written, is a failure: also when
/// ExifTool would accept it, and when it would refuse it.
#[test]
fn a_copy_that_changes_on_the_disk_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-disk");
    let start = many_things();
    type Act = fn(&Path);
    let acts: [(&str, Act, &str); 4] = [
        (
            "changed",
            |copy| {
                let bytes = std::fs::read(copy).unwrap();
                std::fs::write(copy, replaced(bytes, ">Q<", ">q<")).unwrap();
            },
            "does not have the bytes that were written",
        ),
        (
            "a byte more",
            |copy| {
                let mut bytes = std::fs::read(copy).unwrap();
                bytes.push(b'\n');
                std::fs::write(copy, bytes).unwrap();
            },
            "does not have the bytes that were written",
        ),
        (
            "cut off",
            |copy| {
                let bytes = std::fs::read(copy).unwrap();
                std::fs::write(copy, &bytes[..bytes.len() / 2]).unwrap();
            },
            "does not have the bytes that were written",
        ),
        (
            "gone",
            |copy| std::fs::remove_file(copy).unwrap(),
            "could not be read back",
        ),
    ];
    for old in [Some(start.as_bytes()), None] {
        put(&folder, Some(start.as_bytes()));
        let mut edits = many_edits(&mut tool, &folder);
        if old.is_none() {
            edits = vec![top_city("Q")];
        }
        for step in [Step::Written, Step::ReadBack, Step::Checked] {
            for (name, act, reason) in acts {
                for is_refused in [false, true] {
                    let what = format!("{name} at {step:?}, {is_refused}, {}", old.is_some());
                    put(&folder, old);
                    no_hooks();
                    on_copy(step, act);
                    if is_refused {
                        // Another neighbour, which only the comparison with the old one sees.
                        wrong_engine(|bytes| {
                            let more = "<xmp:Nickname xmlns:xmp='http://ns.adobe.com/xap/1.0/'>x\
                                        </xmp:Nickname></rdf:Description></rdf:RDF>";
                            let text = String::from_utf8(bytes).unwrap();
                            let end = text.rfind("</rdf:Description>").unwrap();
                            let rest = text[end..].split_once("</rdf:RDF>").unwrap().1;
                            format!("{}{more}{rest}", &text[..end]).into_bytes()
                        });
                    }
                    let result = edited(&mut tool, &folder, &edits);
                    right_engine();
                    let error = failure(result, &what);
                    assert_eq!(error.stage, Stage::Verify, "{what}");
                    assert!(error.reason.contains(reason), "{what}: {error}");
                    assert_eq!(error.original, OriginalState::Intact, "{what}");
                    assert_eq!((error.meanwhile, error.left_over), (None, false), "{what}");
                    assert_only(&folder, old, &what);
                }
            }
        }
    }
}

/// A refused copy that also changed on the disk is a failure, which is never an answer about the
/// engine.
#[test]
fn a_refused_copy_that_changed_on_the_disk_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-refused-disk");
    put(&folder, None);
    wrong_engine(|bytes| replaced(bytes, ">Q<", ">wrong<"));
    on_copy(Step::Checked, |copy| {
        let bytes = std::fs::read(copy).unwrap();
        std::fs::write(copy, replaced(bytes, ">wrong<", ">Q<")).unwrap();
    });
    let result = edited(&mut tool, &folder, &[top_city("Q")]);
    right_engine();
    let error = failure(result, "refused and changed");
    assert_eq!(error.stage, Stage::Verify);
    assert_only(&folder, None, "refused and changed");
}

/// A copy that was not written as it should be is a failure at once, also when it is right later.
#[test]
fn a_copy_that_is_wrong_when_it_is_read_back_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-back");
    put(&folder, None);
    on_each(|step, copy| {
        let text = || std::fs::read(copy).unwrap();
        match step {
            Step::Written => std::fs::write(copy, replaced(text(), ">Q<", ">q<")).unwrap(),
            Step::Checked => std::fs::write(copy, replaced(text(), ">q<", ">Q<")).unwrap(),
            _ => {}
        }
    });
    let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "back");
    assert_eq!(error.stage, Stage::Verify);
    assert_only(&folder, None, "back");
}

/// Another program's file has the copy's name: it is not deleted, now or at the next start.
#[test]
fn a_taken_name_is_a_failure_and_the_file_stays() {
    let mut tool = exiftool();
    let folder = Folder::new("own-taken");
    let taken = std::rc::Rc::new(RefCell::new(PathBuf::new()));
    for start in [None, Some(many_things())] {
        for is_left in [false, true] {
            put(&folder, start.as_deref().map(str::as_bytes));
            let name = std::rc::Rc::clone(&taken);
            let journal = folder.journal.folder().to_path_buf();
            on_copy(Step::Begun, move |copy| {
                std::fs::write(copy, "somebody else's").unwrap();
                *name.borrow_mut() = copy.to_path_buf();
                if is_left {
                    block_entry(&entries(&journal));
                }
            });
            let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "taken");
            assert_eq!(error.stage, Stage::WriteCopy);
            assert_eq!(error.original, OriginalState::Intact);
            assert_eq!((error.left_over, error.meanwhile), (is_left, None));
            let taken = taken.borrow().clone();
            assert_eq!(folder.left_over(), std::slice::from_ref(&taken));
            assert_eq!(folder.journal_entries().len(), usize::from(is_left));
            for entry in folder.journal_entries() {
                std::fs::remove_dir(entry).unwrap();
            }
            assert_eq!(folder.journal.recover().unwrap(), Vec::new());
            assert_eq!(std::fs::read(&taken).unwrap(), b"somebody else's");
            std::fs::remove_file(taken).unwrap();
            assert_only(&folder, start.as_deref().map(str::as_bytes), "taken");
        }
    }
}

fn entries(journal: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(journal)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

#[test]
fn no_room_for_the_copy_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-room");
    for start in [None, Some(many_things())] {
        let start = start.as_deref().map(str::as_bytes);
        put(&folder, start);
        no_room();
        let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "no room");
        assert_eq!(error.stage, Stage::WriteCopy);
        assert_eq!((error.left_over, error.meanwhile), (false, None));
        assert!(error.reason.contains("could not be written"), "{error}");
        assert_only(&folder, start, "no room");
    }
}

/// ExifTool has stopped: nothing is said of the copy, whether it is right or wrong.
#[test]
fn an_exiftool_that_stops_is_a_failure() {
    let folder = Folder::new("own-stopped");
    for start in [None, Some(many_things())] {
        let start = start.as_deref().map(str::as_bytes);
        for step in [Step::Begun, Step::Written, Step::ReadBack] {
            for is_wrong in [false, true] {
                let what = format!("{step:?}, {is_wrong}, {}", start.is_some());
                no_hooks();
                put(&folder, start);
                let mut tool = exiftool();
                stop_exiftool(step);
                if is_wrong {
                    wrong_engine(|bytes| replaced(bytes, ">Q<", ">q<"));
                }
                let result = edited(&mut tool, &folder, &[top_city("Q")]);
                right_engine();
                let error = failure(result, &what);
                assert!(tool.is_broken(), "{what}");
                assert_eq!(error.stage, Stage::Verify, "{what}");
                assert_eq!((error.left_over, error.meanwhile), (false, None), "{what}");
                assert_only(&folder, start, &what);
            }
        }
    }
}

/// ExifTool answers for the old sidecar and the copy, but the old one could not be read when the
/// values were to be compared: that says nothing of the copy.
#[test]
fn an_old_sidecar_that_exiftool_cannot_read_again_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-old");
    let start = many_things();
    put(&folder, Some(start.as_bytes()));
    let sidecar = folder.sidecar.clone();
    let away = folder.dir.join("away");
    on_each(move |step, _| match step {
        Step::ReadBack => std::fs::rename(&sidecar, &away).unwrap(),
        Step::Checked => std::fs::rename(&away, &sidecar).unwrap(),
        _ => {}
    });
    let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "away");
    assert_eq!((error.stage, error.meanwhile), (Stage::Verify, None));
    assert_only(&folder, Some(start.as_bytes()), "away");
}

/// What another program did to the sidecar at a step of the write.
#[derive(Clone, Copy, Debug)]
enum Theirs {
    Changed,
    Removed,
    Added,
}

/// Another program's change is the answer at every step, also when the copy would be refused, and
/// its sidecar stays.
#[test]
fn another_programs_change_is_a_failure_at_every_step() {
    let mut tool = exiftool();
    let folder = Folder::new("own-meanwhile");
    let start = many_things();
    let theirs = sidecar("<photoshop:City>Theirs</photoshop:City>");
    for step in [
        Step::Begun,
        Step::Written,
        Step::ReadBack,
        Step::Checked,
        Step::Verified,
    ] {
        for act in [Theirs::Changed, Theirs::Removed, Theirs::Added] {
            for is_wrong in [false, true] {
                // A wrong copy is given up before this step.
                if is_wrong && step == Step::Verified {
                    continue;
                }
                let what = format!("{act:?} at {step:?}, {is_wrong}");
                let old = (!matches!(act, Theirs::Added)).then_some(start.as_bytes());
                put(&folder, old);
                no_hooks();
                let (path, text) = (folder.sidecar.clone(), theirs.clone());
                on_copy(step, move |_| match act {
                    Theirs::Changed | Theirs::Added => std::fs::write(&path, &text).unwrap(),
                    Theirs::Removed => std::fs::remove_file(&path).unwrap(),
                });
                if is_wrong {
                    wrong_engine(|bytes| replaced(bytes, ">Q<", ">q<"));
                }
                let result = edited(&mut tool, &folder, &[top_city("Q")]);
                right_engine();
                let error = failure(result, &what);
                let (expected, now) = match act {
                    Theirs::Changed | Theirs::Added => {
                        (Meanwhile::Changed, Some(theirs.as_bytes()))
                    }
                    Theirs::Removed => (Meanwhile::Removed, None),
                };
                assert_eq!(error.meanwhile, Some(expected), "{what}: {error}");
                assert!(!error.left_over, "{what}");
                assert_only(&folder, now, &what);
            }
        }
    }
}

/// A refused copy whose journal entry cannot be removed, or whose sidecar cannot be read again, is a
/// failure.
#[test]
fn a_refusal_with_something_left_is_a_failure() {
    let mut tool = exiftool();
    let folder = Folder::new("own-entry");
    let start = many_things();
    put(&folder, Some(start.as_bytes()));
    let journal = folder.journal.folder().to_path_buf();
    on_copy(Step::Checked, move |_| block_entry(&entries(&journal)));
    wrong_engine(|bytes| replaced(bytes, ">Q<", ">q<"));
    let result = edited(&mut tool, &folder, &[top_city("Q")]);
    let error = failure(result, "the entry is left");
    assert!(error.left_over);
    assert_eq!(folder.left_over(), Vec::<PathBuf>::new());
    assert_eq!(bytes_of(&folder).unwrap(), start.as_bytes());
    let [entry] = &folder.journal_entries()[..] else {
        panic!("the entry is left")
    };
    std::fs::remove_dir(entry).unwrap();

    // A folder has the sidecar's name: it cannot be read as one.
    let sidecar = folder.sidecar.clone();
    on_copy(Step::Checked, move |_| {
        std::fs::remove_file(&sidecar).unwrap();
        std::fs::create_dir(&sidecar).unwrap();
    });
    let result = edited(&mut tool, &folder, &[top_city("Q")]);
    right_engine();
    failure(result, "a folder");
    folder.assert_clean("a folder");
    std::fs::remove_dir(&folder.sidecar).unwrap();
}

/// A panic in the engine is a refusal at each of its steps, before any copy.
#[test]
fn a_panic_in_the_engine_is_a_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("own-panic");
    let start = many_things();
    put(&folder, Some(start.as_bytes()));
    on_copy(Step::Begun, |_| panic!("a copy"));
    for step in [Engine::Read, Engine::Settle] {
        PANIC.set(Some(step));
        let result = edited(&mut tool, &folder, &[top_city("Q")]);
        PANIC.set(None);
        let refusal = refusal(result, "a panic");
        let text = "a fault in the engine".to_owned();
        assert_eq!(refusal.reason, RefusalReason::Panicked(text), "{step:?}");
        assert_only(&folder, Some(start.as_bytes()), "a panic");
    }
}

/// The sidecars that the engine does not take, before any copy.
#[test]
fn a_sidecar_that_the_engine_cannot_read_is_a_refusal() {
    let folder = Folder::new("own-unread");
    let raw = &folder.raw;
    let rotation = crate::edit::tests::raw_orientation_plan(6);
    for bytes in [
        &b""[..],
        b"\n",
        b"\xff\xfe",
        b"no XMP",
        &sidecar("").as_bytes()[..200],
    ] {
        put(&folder, Some(bytes));
        let before = before_of(&folder);
        let made = write_made(&before, raw, &rotation, &Metadata::new(), |_| {
            panic!("a copy")
        });
        let refusal = refusal(made, "unread");
        assert!(
            matches!(refusal.reason, RefusalReason::Unknown(_)),
            "{refusal:?}"
        );
        assert_only(&folder, Some(bytes), "unread");
    }
}

/// At the limit a sidecar is written, over it not: the old one and the new one.
#[test]
fn a_sidecar_over_the_limit_is_a_refusal() {
    let folder = Folder::new("own-limit");
    let of_size = |size: usize| {
        let text = sidecar("<photoshop:City>Old</photoshop:City>");
        let space = " ".repeat(size - text.len());
        text.replace(END, &format!("{space}{END}")).into_bytes()
    };
    let write = |bytes: Vec<u8>, name: &str| {
        let before = Before::Sidecar {
            stored: folder.sidecar.clone(),
            bytes,
        };
        let mut metadata = Metadata::new();
        apply_edits(&mut metadata, &[top_city(name)]).unwrap();
        let mut plan = WritePlan::new(true);
        plan.args.push("an argument".to_owned());
        plan.sidecar = SidecarChanges::Given(vec![SidecarChange {
            property: TOP_CITY,
            value: Some(NewValue::Text(name.to_owned())),
            origin: None,
        }]);
        write_made(&before, &folder.raw, &plan, &metadata, |finished| {
            let target = PathBuf::from(finished.bytes().len().to_string());
            Ok(WriteReport::Written { target })
        })
    };
    let limit = 8_000_000;
    let written = |size: usize| {
        let target = PathBuf::from(size.to_string());
        WriteReport::Written { target }
    };
    assert_eq!(write(of_size(limit), "New").unwrap().write, written(limit));
    assert_eq!(
        write(of_size(limit - 1), "News").unwrap().write,
        written(limit)
    );
    for (size, name, told) in [(limit + 1, "New", limit + 1), (limit, "News", limit + 1)] {
        let refusal = refusal(write(of_size(size), name), name);
        assert_eq!(refusal.reason, RefusalReason::TooLarge(told));
    }
    // Before it is read: this is no sidecar at all.
    let refusal = refusal(write(vec![b'x'; limit + 1], "New"), "no sidecar");
    assert_eq!(refusal.reason, RefusalReason::TooLarge(limit + 1));
}

/// Nothing to do is no write, whatever the file: no copy, no check of the file, and the report.
#[test]
fn nothing_to_do_changes_nothing() {
    let mut tool = crate::test_support::start_fake("normal");
    let folder = Folder::new("own-nothing");
    let raw = &folder.raw;
    let no_copy = |_: &Finished| -> Result<WriteReport, Stopped> { panic!("a copy") };
    let unchanged = OwnReport {
        write: WriteReport::Unchanged,
        entries: Report::default(),
    };
    // No arguments: not even the sidecar is read, nor the kind of the file asked.
    let empty = WritePlan::new(true);
    for before in [
        Before::NoSidecar,
        Before::Embedded,
        Before::Sidecar {
            stored: folder.sidecar.clone(),
            bytes: Vec::new(),
        },
    ] {
        let none = Metadata::new();
        let made = write_made(&before, raw, &empty, &none, no_copy);
        assert_eq!(made.as_ref(), Ok(&unchanged));
        let journal = &folder.journal;
        let made = tool.write_own_from(&before, raw, &empty, &none, &NoImageCheck, journal);
        assert_eq!(made.as_ref(), Ok(&unchanged));
    }
    // The value is there already, and one to remove is not there.
    let rotation = crate::edit::tests::raw_orientation_plan(6);
    put(&folder, Some(GOLDEN));
    let before = before_of(&folder);
    let made = write_made(&before, raw, &rotation, &Metadata::new(), no_copy);
    assert_eq!(made.as_ref(), Ok(&unchanged));
    assert_only(&folder, Some(GOLDEN), "the same value");
    let mut removal = WritePlan::new(true);
    removal.args.push("an argument".to_owned());
    removal.sidecar = SidecarChanges::Given(vec![SidecarChange {
        property: TOP_CITY,
        value: None,
        origin: None,
    }]);
    let mut metadata = Metadata::new();
    apply_edits(&mut metadata, &[clear(TOP_CITY)]).unwrap();
    let made = write_made(&before, raw, &removal, &metadata, no_copy);
    assert_eq!(made.as_ref(), Ok(&unchanged));
    assert_only(&folder, Some(GOLDEN), "nothing to remove");
    put(&folder, None);
    let made = write_made(&Before::NoSidecar, raw, &removal, &metadata, no_copy);
    assert_eq!(made.as_ref(), Ok(&unchanged));
    // The sidecar that was read is gone: that is told, and none is made (Q-E35).
    let made = write_made(&before, raw, &removal, &metadata, no_copy);
    assert_eq!(failure(made, "gone").meanwhile, Some(Meanwhile::Removed));
    assert_only(&folder, None, "nothing to remove");
}

/// A refusal that is not shown to the user still says why.
#[test]
fn a_value_that_is_not_found_is_a_refusal_of_its_own() {
    let reason = RefusalReason::NotFound("xmp:Rating");
    assert_eq!(
        reason.to_string(),
        "xmp:Rating is to be removed, and RawStride does not find it in the sidecar"
    );
    let note = WriteNote {
        writer: Some(SidecarWriter::ExifTool),
        refusal: Some(reason),
        report: Report::default(),
    };
    assert_eq!(note.to_tell(&[]), []);
}

/// Only a property that is set, that ExifTool reads from the old sidecar and that the engine does not
/// find there, would be in the copy twice.
#[test]
fn what_only_exiftool_finds_in_the_old_sidecar_is_not_set() {
    let check = |file: &str, old: Json, property, value: Option<NewValue>| {
        let finished = Finished {
            bytes: Vec::new(),
            changes: vec![SidecarChange {
                property,
                value,
                origin: None,
            }],
            old: Some(SidecarBuild::read(sidecar(file).as_bytes()).unwrap()),
        };
        finished.check_found(old.as_object().unwrap())
    };
    let five = || Some(new_text("5"));
    let rating = json!({"XMP-xmp:Rating": 3});
    let (right, wrong) = ("<xmp:Rating>3</xmp:Rating>", "<xmp:rating>3</xmp:rating>");
    assert_eq!(
        check(wrong, rating.clone(), "xmp:Rating", five()),
        Err(
            "ExifTool reads xmp:Rating from the old sidecar, where RawStride does not find it"
                .to_owned()
        )
    );
    assert_eq!(check(right, rating.clone(), "xmp:Rating", five()), Ok(()));
    assert_eq!(check(wrong, rating, "xmp:Rating", None), Ok(()));
    assert_eq!(check("", json!({}), "xmp:Rating", five()), Ok(()));
    let percent = json!({"XMP-xmp:RatingPercent": 50});
    assert_eq!(check("", percent.clone(), "xmp:Rating", five()), Ok(()));
    assert!(check("", percent, "xmp:RatingPercent", five()).is_err());
    // A text in languages may have no key with the name alone.
    let title = || Some(NewValue::Languages(Vec::new()));
    let (sv, other) = (
        json!({"XMP-dc:Title-sv": "S"}),
        json!({"XMP-dc:Titles": "S"}),
    );
    assert!(check("", sv, "dc:title", title()).is_err());
    assert_eq!(check("", other, "dc:title", title()), Ok(()));
}

/// The only property is cleared: the sidecar stays, without it.
#[test]
fn a_clear_of_the_only_property_leaves_an_empty_sidecar() {
    let mut tool = exiftool();
    let folder = Folder::new("own-only");
    let start = sidecar("<photoshop:City>Old</photoshop:City>");
    put(&folder, Some(start.as_bytes()));
    let result = edited(&mut tool, &folder, &[clear(TOP_CITY)]);
    assert_written(result, &folder, "the only property");
    assert_only(&folder, Some(sidecar("").as_bytes()), "the only property");
}

/// The write goes to the sidecar under its own name.
#[test]
fn a_sidecar_in_capitals_keeps_its_name() {
    let mut tool = exiftool();
    let folder = Folder::new("own-capitals");
    let upper = folder.dir.join("TN0001.XMP");
    std::fs::write(&upper, sidecar("")).unwrap();
    let report = edited(&mut tool, &folder, &[top_city("Q")]).unwrap();
    let target = upper.clone();
    assert_eq!(report.write, WriteReport::Written { target });
    let now = std::fs::read_to_string(&upper).unwrap();
    assert!(now.contains("<photoshop:City>Q</photoshop:City>"), "{now}");
    folder.assert_clean("capitals");
    assert_eq!(
        crate::read::plain_sidecar(&folder.raw).unwrap(),
        Some(upper)
    );
}

/// Only a manufacturer RAW's metadata is in a sidecar.
#[test]
fn another_file_is_a_refusal() {
    let folder = Folder::new("own-jpeg");
    let rotation = crate::edit::tests::raw_orientation_plan(6);
    for (name, before) in [
        ("TN0001.jpg", Before::Embedded),
        ("TN0001.ARW", Before::Embedded),
        ("TN0001.jpg", Before::NoSidecar),
        ("TN0001.dng", Before::NoSidecar),
        ("TN0001.txt", Before::NoSidecar),
    ] {
        let image = folder.dir.join(name);
        let made = write_made(&before, &image, &rotation, &Metadata::new(), |_| {
            panic!("a copy")
        });
        assert_eq!(refusal(made, name).reason, RefusalReason::NotInSidecar);
    }
}

/// What cannot be given is for ExifTool, with what is to be left; nothing is written.
#[test]
fn changes_that_cannot_be_given_are_a_refusal() {
    let mut tool = exiftool();
    let folder = Folder::new("own-given");
    // The engine does not change a value with a comment in it.
    let start = sidecar(&format!(
        "{}<photoshop:City>O<!--x-->ld</photoshop:City>",
        list(SHOWN, &[&place("A", "1")])
    ));
    put(&folder, Some(start.as_bytes()));
    on_copy(Step::Begun, |_| panic!("a copy"));
    let edits = [
        whole_property(SHOWN, Value::StructList(vec![city("B")])),
        top_city("Q"),
    ];
    let refusal = refusal(edited(&mut tool, &folder, &edits), "not given");
    assert!(
        matches!(&refusal.reason, RefusalReason::ByExifTool(reasons) if !reasons.is_empty()),
        "{refusal:?}"
    );
    assert_eq!(refusal.left, [SHOWN]);
    assert_eq!(refusal.report.left.len(), 1);
    assert_only(&folder, Some(start.as_bytes()), "not given");
}

#[test]
fn every_refusal_says_why() {
    let of = |reason| OwnWriteError::from(Refusal::new(reason)).to_string();
    let not_given = |property, reason| {
        CannotBeWritten::NotGiven(crate::sidecar_changes::NotGiven { property, reason })
    };
    for (reason, text) in [
        (
            RefusalReason::NotInSidecar,
            "The file does not keep its metadata in a sidecar",
        ),
        (
            RefusalReason::TooLarge(8_000_001),
            "The sidecar has 8000001 bytes, and RawStride writes at most 8000000",
        ),
        (
            RefusalReason::ByExifTool(Vec::new()),
            "The write was not planned for a sidecar",
        ),
        (
            RefusalReason::ByExifTool(vec![
                not_given(REGIONS, NotGivenReason::ImageRegion),
                not_given(TOP_CITY, NotGivenReason::Empty),
            ]),
            "Iptc4xmpExt:ImageRegion cannot be written to the sidecar: RawStride does not write \
             image regions; photoshop:City cannot be written to the sidecar: the new value is empty",
        ),
        (
            RefusalReason::Panicked("why".to_owned()),
            "The change of the sidecar stopped: why",
        ),
        (
            RefusalReason::Copy("why".to_owned()),
            "The new sidecar was not accepted: why",
        ),
    ] {
        assert_eq!(of(reason), text);
    }
}

/// Whether `copy` is accepted for these changes of the sidecar `old`, of which ExifTool read `read`.
fn is_accepted(
    changes: &[(&'static str, Option<NewValue>)],
    old: Option<(&str, Json)>,
    copy: &Json,
) -> bool {
    let (file, read) = old.map_or((None, None), |(file, read)| (Some(file), Some(read)));
    let finished = Finished {
        bytes: Vec::new(),
        changes: changes
            .iter()
            .map(|(property, value)| SidecarChange {
                property,
                value: value.clone(),
                origin: None,
            })
            .collect(),
        old: file.map(|file| SidecarBuild::read(sidecar(file).as_bytes()).unwrap()),
    };
    let read = read.as_ref().and_then(Json::as_object);
    finished.compare(read, copy.as_object().unwrap()).is_ok()
}

fn new_text(text: &str) -> NewValue {
    NewValue::Text(text.to_owned())
}

/// Each single value as ExifTool reads it, and what it must not be taken for.
#[test]
fn a_text_is_compared_in_its_own_way() {
    let plus = |code: &str| format!("{PLUS_PREFIX}{code}");
    let (mining, longitude) = (plus("DMI-ALLOWED"), "18,4.265610W");
    // The property, ExifTool's name, the text and what is read of it, rightly and wrongly.
    type Case<'a> = (&'static str, &'a str, &'a str, Vec<Json>, Vec<Json>);
    let cases: Vec<Case> = vec![
        (
            TOP_CITY,
            "XMP-photoshop:City",
            " a\nb ",
            vec![json!(" a\nb ")],
            vec![
                json!("a\nb "),
                json!(" a\nb"),
                json!(" a b "),
                json!(""),
                json!([" a\nb "]),
                json!(null),
            ],
        ),
        (
            TOP_CITY,
            "XMP-photoshop:City",
            "true",
            vec![json!("true")],
            vec![json!("True"), json!(1), json!(true)],
        ),
        (
            TOP_CITY,
            "XMP-photoshop:City",
            "007",
            vec![json!("007")],
            vec![json!(7), json!("7")],
        ),
        (
            "xmp:Rating",
            "XMP-xmp:Rating",
            "+5",
            vec![json!("+5")],
            vec![json!("5"), json!(4)],
        ),
        (
            "xmp:Rating",
            "XMP-xmp:Rating",
            "4",
            vec![json!(4), json!("4")],
            vec![json!("4.0"), json!(3)],
        ),
        (
            "tiff:Orientation",
            "XMP-tiff:Orientation",
            "6",
            vec![json!(6)],
            vec![json!(8)],
        ),
        (
            "xmp:RatingPercent",
            "XMP-xmp:RatingPercent",
            "75",
            vec![json!("75")],
            vec![json!("50")],
        ),
        (
            "plus:DataMining",
            "XMP-plus:DataMining",
            &mining,
            vec![json!("DMI-ALLOWED")],
            vec![json!("DMI-PROHIBITED"), json!(mining)],
        ),
        (
            GPS_LATITUDE,
            "XMP-exif:GPSLatitude",
            "59,19.5S",
            vec![json!("-59.325"), json!(-59.325), json!("-59.3250000009")],
            vec![
                json!("59.325"),
                json!("-59.32500001"),
                json!("59 deg"),
                json!("-18.0710935"),
            ],
        ),
        (
            GPS_LONGITUDE,
            "XMP-exif:GPSLongitude",
            longitude,
            vec![json!("-18.0710935")],
            vec![json!("18.0710935"), json!("-18.0710936")],
        ),
        (
            GPS_ALTITUDE,
            "XMP-exif:GPSAltitude",
            "285/10",
            vec![json!("28.5"), json!("28.5009")],
            vec![json!("28.502"), json!("285"), json!("285/10")],
        ),
        (
            GPS_ALTITUDE_REF,
            "XMP-exif:GPSAltitudeRef",
            "1",
            vec![json!("1")],
            vec![json!("0")],
        ),
        (
            "photoshop:DateCreated",
            "XMP-photoshop:DateCreated",
            "2026-05-17T10:20:30.0250Z",
            vec![json!("2026:05:17 10:20:30.0250Z")],
            vec![
                json!("2026:05:17 10:20:30.025Z"),
                json!("2026:05:17 10:20:30.0250"),
                json!("2026:05:17 10:20:30.0250+00:00"),
                json!("2026:05:17"),
                json!("then"),
            ],
        ),
        (
            "photoshop:DateCreated",
            "XMP-photoshop:DateCreated",
            "2026",
            vec![json!("2026"), json!(2026)],
            vec![json!("2026:01")],
        ),
        (
            "exif:DateTimeOriginal",
            "XMP-exif:DateTimeOriginal",
            "2026-10-28T00:28:37.043+01:00",
            vec![json!("2026:10:28 00:28:37.043+01:00")],
            vec![
                json!("2026:10:28 00:28:37.043"),
                json!("2026:10:28 00:28:37.043+02:00"),
            ],
        ),
        (
            "exif:DateTimeDigitized",
            "XMP-exif:DateTimeDigitized",
            "2026-10-28T00:28:37",
            vec![json!("2026:10:28 00:28:37")],
            vec![json!("2026:10:28 01:28:37")],
        ),
        (
            "xmp:CreateDate",
            "XMP-xmp:CreateDate",
            "2026-10-28T00:28:37",
            vec![json!("2026:10:28 00:28:37")],
            vec![json!("2026-10-28T00:28:38")],
        ),
    ];
    for (id, tag, text, right, wrong) in cases {
        let changes = [(id, Some(new_text(text)))];
        for json in right {
            assert!(
                is_accepted(&changes, None, &json!({tag: json})),
                "{id}: {json}"
            );
            let more = json!({tag: json, format!("{tag}-sv"): "x"});
            assert!(!is_accepted(&changes, None, &more), "{id}: a language");
            let elsewhere = json!({format!("{tag}x"): json});
            assert!(!is_accepted(&changes, None, &elsewhere), "{id}: elsewhere");
        }
        for json in wrong {
            assert!(
                !is_accepted(&changes, None, &json!({tag: json})),
                "{id}: {json}"
            );
        }
        assert!(!is_accepted(&changes, None, &json!({})), "{id}: nothing");
    }
}

#[test]
fn lists_languages_and_removals_are_compared() {
    let subjects = |items: &[&str]| {
        let items = items.iter().map(|item| (*item).to_owned()).collect();
        [("dc:subject", Some(NewValue::List(items)))]
    };
    let two = subjects(&["a", " b"]);
    let read = |json: Json| json!({"XMP-dc:Subject": json});
    assert!(is_accepted(&two, None, &read(json!(["a", " b"]))));
    for wrong in [
        json!([" b", "a"]),
        json!(["a", "b"]),
        json!(["a"]),
        json!(["a", " b", " b"]),
        json!("a"),
        json!([]),
    ] {
        assert!(!is_accepted(&two, None, &read(wrong.clone())), "{wrong}");
    }
    // A list of one is a list too.
    assert!(is_accepted(&subjects(&["a"]), None, &read(json!(["a"]))));
    let hierarchy = [("lr:hierarchicalSubject", two[0].1.clone())];
    let tag = "XMP-lr:HierarchicalSubject";
    assert!(is_accepted(&hierarchy, None, &json!({tag: ["a", " b"]})));
    assert!(!is_accepted(&hierarchy, None, &json!({tag: ["a"]})));

    // Languages: the given ones, and the others as they were.
    let owned = |(language, text): &(&str, &str)| ((*language).to_owned(), (*text).to_owned());
    let title = |texts: &[(&str, &str)]| {
        [(
            "dc:title",
            Some(NewValue::Languages(texts.iter().map(owned).collect())),
        )]
    };
    let new = title(&[("x-default", "N"), ("sv-SE", "Ny")]);
    let old = || {
        Some((
            "",
            json!({"XMP-dc:Title": "O", "XMP-dc:Title-sv-se": "G", "XMP-dc:Title-de": "A"}),
        ))
    };
    let (n, sv, de) = ("XMP-dc:Title", "XMP-dc:Title-sv-SE", "XMP-dc:Title-de");
    assert!(is_accepted(&new, None, &json!({sv: "Ny", n: "N"})));
    assert!(is_accepted(
        &new,
        None,
        &json!({n: "N", "XMP-dc:Title-sv-se": "Ny"})
    ));
    assert!(is_accepted(
        &new,
        old(),
        &json!({n: "N", sv: "Ny", de: "A"})
    ));
    for wrong in [
        json!({n: "N"}),
        json!({n: "N", sv: "Ny"}),
        json!({n: "N", sv: "Ny", de: "B"}),
        json!({n: "Ny", sv: "N", de: "A"}),
        json!({n: "N", sv: "Ny", "XMP-dc:Title-da": "A"}),
        json!({n: "N", sv: "Ny", de: "A", "XMP-dc:Title-da": "A"}),
        json!({n: "N", "XMP-dc:Title-sv": "Ny", de: "A"}),
        json!({n: "N ", sv: "Ny", de: "A"}),
    ] {
        assert!(!is_accepted(&new, old(), &wrong), "{wrong}");
    }

    let gone = [("dc:title", None)];
    assert!(is_accepted(&gone, old(), &json!({"XMP-dc:Titles": "x"})));
    for left in [n, sv, de] {
        assert!(!is_accepted(&gone, old(), &json!({left: ""})), "{left}");
    }

    // Every change is compared, not the first alone.
    let mut both = subjects(&["a"]).to_vec();
    both.extend(gone);
    assert!(is_accepted(&both, None, &read(json!(["a"]))));
    assert!(!is_accepted(
        &both,
        None,
        &json!({"XMP-dc:Subject": ["a"], n: "O"})
    ));
}

/// A property without a name of ExifTool's, or a value of another kind than the table's, is never
/// taken as read.
#[test]
fn a_value_without_a_comparison_is_not_accepted() {
    let languages = NewValue::Languages(vec![("x-default".to_owned(), "a".to_owned())]);
    let entries = NewValue::Structures(Vec::new());
    for (id, tag, value) in [
        ("z:Unknown", "XMP-z:Unknown", Some(new_text("a"))),
        ("z:Unknown", "XMP-z:Other", None),
        (TOP_CITY, "XMP-photoshop:City", Some(languages)),
        (TOP_CITY, "XMP-photoshop:City", Some(entries)),
        (
            TOP_CITY,
            "XMP-photoshop:City",
            Some(NewValue::Structure(Vec::new())),
        ),
        ("dc:title", "XMP-dc:Title", Some(new_text("a"))),
        (CREATED, "XMP-iptcExt:LocationCreated", Some(new_text("a"))),
        (
            CREATED,
            "XMP-iptcExt:LocationCreated",
            Some(NewValue::List(vec!["a".to_owned()])),
        ),
    ] {
        for json in [json!("a"), json!(["a"]), json!({}), json!([]), json!("")] {
            let changes = [(id, value.clone())];
            assert!(
                !is_accepted(&changes, None, &json!({tag: json})),
                "{id}: {json}"
            );
        }
    }
}

fn set(name: &str, value: NewValue) -> NewField {
    NewField {
        name: name.to_owned(),
        value: FieldValue::Set(value),
    }
}

fn kept(name: &str) -> NewField {
    NewField {
        name: name.to_owned(),
        value: FieldValue::Kept,
    }
}

#[test]
fn entries_are_compared_at_every_depth() {
    const TAG: &str = "XMP-iptcExt:LocationShown";
    let entry = |from, fields| NewEntry { from, fields };
    let shown = |entries| [(SHOWN, Some(NewValue::Structures(entries)))];
    let copy = |json: Json| json!({TAG: json});
    let old_file = list(
        SHOWN,
        &[
            "<Iptc4xmpExt:City>A</Iptc4xmpExt:City><Iptc4xmpExt:Sublocation>S</Iptc4xmpExt:Sublocation>\
             <z:Seat>1</z:Seat>",
            "<Iptc4xmpExt:City>B</Iptc4xmpExt:City><z:Seat>2</z:Seat><z:Row>3</z:Row>",
        ],
    );
    let old = || {
        let read = copy(json!([
            {"City": "A", "Sublocation": "S", "Seat": "1"},
            {"City": "B", "Seat": "2", "Row": "3"},
        ]));
        Some((&old_file[..], read))
    };
    // The second one first, with another name; then a new one; then the first one's kept field.
    let changes = shown(vec![
        entry(Some(1), vec![set(CITY, new_text("B2"))]),
        entry(
            None,
            vec![
                set(CITY, new_text("N")),
                set(GPS_LATITUDE, new_text("3,30.0N")),
            ],
        ),
        entry(Some(0), vec![kept("Iptc4xmpExt:Sublocation")]),
    ]);
    let first = json!({"City": "B2", "Seat": "2", "Row": "3"});
    let new = json!({"City": "N", "GPSLatitude": 3.5});
    let last = json!({"Sublocation": "S", "Seat": "1"});
    assert!(is_accepted(
        &changes,
        old(),
        &copy(json!([first, new, last]))
    ));
    for wrong in [
        json!([new, first, last]),
        json!([first, new]),
        json!([first, new, last, last]),
        json!(first),
        json!([{"City": "B2", "Seat": "2"}, new, last]),
        json!([{"City": "B2", "Seat": "1", "Row": "3"}, new, last]),
        json!([{"City": "B2", "Seat": "2", "Row": "3", "Place": "x"}, new, last]),
        json!([{"City": "B2", "Seat": "2", "Row": 3}, new, last]),
        json!([{"City": "B", "Seat": "2", "Row": "3"}, new, last]),
        json!([{"Seat": "2", "Row": "3"}, new, last]),
        json!([first, {"City": "N", "GPSLatitude": 3.6}, last]),
        json!([first, {"City": "N", "GPSLatitude": 3.5, "Seat": "1"}, last]),
        json!([first, new, {"Sublocation": "T", "Seat": "1"}]),
        json!([first, new, {"Seat": "1"}]),
        json!([first, new, {"Sublocation": "S", "Seat": "1", "City": "A"}]),
        json!([first, new, {"Sublocation": "S", "Sublocation-sv": "S", "Seat": "1"}]),
        json!([first, new, "S"]),
        json!([first, new, ""]),
    ] {
        assert!(
            !is_accepted(&changes, old(), &copy(wrong.clone())),
            "{wrong}"
        );
    }
    // An old entry that is not there, a kept field in a new entry and a field of another structure.
    let of_first = json!([{"Sublocation": "S", "Seat": "1"}]);
    let is_kept = |from, field| {
        is_accepted(
            &shown(vec![entry(from, vec![kept(field)])]),
            old(),
            &copy(of_first.clone()),
        )
    };
    assert!(is_kept(Some(0), "Iptc4xmpExt:Sublocation"));
    assert!(!is_kept(Some(7), "Iptc4xmpExt:Sublocation"));
    let nothing = copy(json!([""]));
    let from_none = shown(vec![entry(None, vec![kept("Iptc4xmpExt:Sublocation")])]);
    assert!(!is_accepted(&from_none, old(), &nothing));
    let other = shown(vec![entry(
        None,
        vec![set("plus:LicensorName", new_text("x"))],
    )]);
    assert!(!is_accepted(&other, old(), &nothing));
    // An entry with nothing in it is an empty text.
    assert!(is_accepted(
        &shown(vec![entry(None, vec![])]),
        old(),
        &nothing
    ));
    assert!(!is_accepted(
        &shown(vec![entry(Some(0), vec![])]),
        old(),
        &nothing
    ));
}

/// A detail that is there twice for ExifTool, and one with the name of a field.
#[test]
fn a_detail_whose_name_is_there_twice_is_left_to_the_engine() {
    const TAG: &str = "XMP-iptcExt:LocationShown";
    let from_first = |fields| {
        let entries = vec![NewEntry {
            from: Some(0),
            fields,
        }];
        [(SHOWN, Some(NewValue::Structures(entries)))]
    };
    let check = |details: &str, was: Json, now: Json, fields| {
        let file = list(SHOWN, &[details]);
        is_accepted(
            &from_first(fields),
            Some((&file, json!({TAG: [was]}))),
            &json!({TAG: [now]}),
        )
    };
    let twice = "<z:Seat>1</z:Seat><y:Seat>2</y:Seat><z:Row>3</z:Row>";
    let was = || json!({"Seat": "1", "Row": "3"});
    assert!(check(
        twice,
        was(),
        json!({"Seat": "2", "Row": "3"}),
        vec![]
    ));
    assert!(
        !check(twice, was(), json!({"Row": "3"}), vec![]),
        "it must be there"
    );
    assert!(!check(
        twice,
        was(),
        json!({"Seat": "1", "Row": "4"}),
        vec![]
    ));
    // Also in another case, and inside a detail.
    let cased = "<z:Seat>1</z:Seat><y:seat>2</y:seat>";
    assert!(check(
        cased,
        json!({"Seat": "1"}),
        json!({"Seat": "2"}),
        vec![]
    ));
    let inside = "<z:Row rdf:parseType='Resource'><z:a>1</z:a><y:a>2</y:a></z:Row>";
    let in_list = format!(
        "<z:Rows><rdf:Seq><rdf:li rdf:parseType='Resource'>{inside}</rdf:li></rdf:Seq></z:Rows>"
    );
    assert!(check(
        inside,
        json!({"Row": {"a": "1"}}),
        json!({"Row": {"a": "2"}}),
        vec![]
    ));
    let rows = |a: &str| json!({"Rows": [{"Row": {"a": a}}]});
    assert!(check(&in_list, rows("1"), rows("2"), vec![]));
    let once = "<z:Row rdf:parseType='Resource'><z:a>1</z:a><y:b>2</y:b></z:Row>";
    assert!(!check(
        once,
        json!({"Row": {"a": "1", "b": "2"}}),
        json!({"Row": {"a": "2", "b": "2"}}),
        vec![]
    ));
    // A detail in languages has a key for each.
    let note = "<z:Note><rdf:Alt><rdf:li xml:lang='x-default'>n</rdf:li></rdf:Alt></z:Note><y:Note>m</y:Note>";
    let notes = |text: &str| json!({"Note": text, "Note-sv": text});
    assert!(check(note, notes("n"), notes("m"), vec![]));

    // Another program's `City`: with the name of a field that is not given.
    let theirs = "<z:City>T</z:City>";
    assert!(check(
        theirs,
        json!({"City": "T"}),
        json!({"City": "T"}),
        vec![]
    ));
    assert!(!check(
        theirs,
        json!({"City": "T"}),
        json!({"City": "U"}),
        vec![]
    ));
    assert!(!check(theirs, json!({"City": "T"}), json!({}), vec![]));
    // The field itself, which was removed and is still there.
    let ours = "<Iptc4xmpExt:City>T</Iptc4xmpExt:City>";
    assert!(!check(
        ours,
        json!({"City": "T"}),
        json!({"City": "T"}),
        vec![]
    ));
}

/// A structure in a structure, languages in one, and a property that is one structure.
#[test]
fn values_inside_entries_are_compared() {
    let owned = |language: &str, text: &str| (language.to_owned(), text.to_owned());
    const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
    const TRAITS: &str = "Iptc4xmpExt:PersonCharacteristic";
    const TERM: &str = "Iptc4xmpExt:CvTermName";
    let term = |texts: &[(&str, &str)]| {
        let texts = texts
            .iter()
            .map(|(language, text)| owned(language, text))
            .collect();
        set(TERM, NewValue::Languages(texts))
    };
    let trait_of = |from, fields| NewEntry { from, fields };
    let person = |traits| {
        let fields = vec![set(TRAITS, NewValue::Structures(traits))];
        let entry = NewEntry {
            from: Some(0),
            fields,
        };
        [(PERSONS, Some(NewValue::Structures(vec![entry])))]
    };
    let old_term = |name: &str, detail: &str| {
        format!(
            "<Iptc4xmpExt:CvTermName><rdf:Alt><rdf:li xml:lang='x-default'>{name}</rdf:li></rdf:Alt>\
             </Iptc4xmpExt:CvTermName><z:Id>{detail}</z:Id>"
        )
    };
    let file = list(
        PERSONS,
        &[&list(TRAITS, &[&old_term("a", "1"), &old_term("b", "2")])],
    );
    let read = |traits: Json| json!({"XMP-iptcExt:PersonInImageWDetails": [{"PersonCharacteristic": traits}]});
    let old = || {
        let traits = json!([{"CvTermName": "a", "Id": "1"}, {"CvTermName": "b", "Id": "2"}]);
        Some((&file[..], read(traits)))
    };
    let changes = person(vec![
        trait_of(Some(1), vec![term(&[("x-default", "c"), ("sv", "d")])]),
        trait_of(Some(0), vec![kept(TERM)]),
    ]);
    let kept_one = json!({"CvTermName": "a", "Id": "1"});
    let right = json!({"CvTermName-sv": "d", "CvTermName": "c", "Id": "2"});
    assert!(is_accepted(
        &changes,
        old(),
        &read(json!([right, kept_one]))
    ));
    for wrong in [
        json!({"CvTermName": "c", "Id": "2"}),
        json!({"CvTermName": "c", "CvTermName-en": "d", "Id": "2"}),
        json!({"CvTermName": "c", "CvTermName-sv": "d", "CvTermName-de": "e", "Id": "2"}),
        json!({"CvTermName": "c", "CvTermName-sv": "d", "Id": "1"}),
        json!({"CvTermName": "c", "CvTermName-sv": "d"}),
    ] {
        let copy = read(json!([wrong, kept_one]));
        assert!(!is_accepted(&changes, old(), &copy), "{copy}");
    }

    // One structure, always from the old one.
    const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
    let file = "<Iptc4xmpCore:CreatorContactInfo rdf:parseType='Resource'>\
                <Iptc4xmpCore:CiAdrCity>A</Iptc4xmpCore:CiAdrCity><z:Fax>1</z:Fax>\
                </Iptc4xmpCore:CreatorContactInfo>";
    let read = |json: Json| json!({"XMP-iptcCore:CreatorContactInfo": json});
    let old = || Some((file, read(json!({"CiAdrCity": "A", "Fax": "1"}))));
    let changes = [(
        CONTACT,
        Some(NewValue::Structure(vec![set(
            "Iptc4xmpCore:CiAdrCity",
            new_text("B"),
        )])),
    )];
    assert!(is_accepted(
        &changes,
        old(),
        &read(json!({"CiAdrCity": "B", "Fax": "1"}))
    ));
    for wrong in [
        json!({"CiAdrCity": "B"}),
        json!({"CiAdrCity": "A", "Fax": "1"}),
        json!([{"CiAdrCity": "B", "Fax": "1"}]),
    ] {
        assert!(
            !is_accepted(&changes, old(), &read(wrong.clone())),
            "{wrong}"
        );
    }
    assert!(is_accepted(
        &changes,
        None,
        &read(json!({"CiAdrCity": "B"}))
    ));

    // The type of a telephone is a PLUS code in an entry.
    let telephone = [(
        "plus:Licensor",
        Some(NewValue::Structures(vec![NewEntry {
            from: None,
            fields: vec![set(
                LICENSOR_TELEPHONE_TYPE_1,
                new_text(&format!("{PLUS_PREFIX}cell")),
            )],
        }])),
    )];
    let read = |code: &str| json!({"XMP-plus:Licensor": [{"LicensorTelephoneType1": code}]});
    assert!(is_accepted(&telephone, None, &read("cell")));
    assert!(!is_accepted(&telephone, None, &read("work")));
}

/// The whole write, with the checks before the copy and the replace itself.
#[cfg(windows)]
mod whole {
    use super::*;

    /// Another program has the file open: nobody else may open it, or nobody may change or delete it.
    fn hold(file: &Path, share: u32) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(share)
            .open(file)
            .unwrap()
    }

    const NOBODY: u32 = 0;
    /// `FILE_SHARE_READ`.
    const READERS: u32 = 1;

    fn set_read_only(file: &Path, is_read_only: bool) {
        let mut permissions = std::fs::metadata(file).unwrap().permissions();
        permissions.set_readonly(is_read_only);
        std::fs::set_permissions(file, permissions).unwrap();
    }

    /// A read-only sidecar and one that another program has open are failures. With nothing to do a
    /// read-only one is left alone without a word; one that is open cannot be compared, and that is a
    /// failure too.
    #[test]
    fn a_read_only_or_locked_sidecar_is_a_failure() {
        let mut tool = exiftool();
        let folder = Folder::new("own-read-only");
        let start = sidecar("<photoshop:City>Old</photoshop:City>");
        put(&folder, Some(start.as_bytes()));
        on_copy(Step::Begun, |_| panic!("a copy"));
        let before = before_of(&folder);
        let planned = |tool: &mut ExifTool, name: &str| {
            planned(tool, &folder, |metadata| {
                apply_edits(metadata, &[top_city(name)]).unwrap();
            })
        };
        let (plan, metadata) = planned(&mut tool, "New");
        let mut same = plan.clone();
        same.sidecar = SidecarChanges::Given(vec![SidecarChange {
            property: TOP_CITY,
            value: Some(NewValue::Text("Old".to_owned())),
            origin: None,
        }]);

        set_read_only(&folder.sidecar, true);
        let result = own_write(&mut tool, &folder, &before, &plan, &metadata);
        let nothing = own_write(&mut tool, &folder, &before, &same, &metadata);
        set_read_only(&folder.sidecar, false);
        let error = failure(result, "read-only");
        assert_eq!((error.stage, error.locked), (Stage::Precheck, false));
        assert_eq!(nothing.unwrap().write, WriteReport::Unchanged);
        assert_only(&folder, Some(start.as_bytes()), "read-only");

        let held = hold(&folder.sidecar, NOBODY);
        let result = own_write(&mut tool, &folder, &before, &plan, &metadata);
        let nothing = own_write(&mut tool, &folder, &before, &same, &metadata);
        drop(held);
        let error = failure(result, "locked");
        assert_eq!((error.stage, error.locked), (Stage::Precheck, true));
        assert_eq!(error.meanwhile, None);
        let error = failure(nothing, "locked, with nothing to do");
        assert_eq!((error.stage, error.meanwhile), (Stage::Replace, None));
        assert!(error.reason.contains("open in another program"), "{error}");
        assert_only(&folder, Some(start.as_bytes()), "locked");
    }

    /// A sidecar that is locked while a wrong copy is checked cannot be compared: a failure.
    #[test]
    fn a_wrong_copy_beside_a_locked_sidecar_is_a_failure() {
        let mut tool = exiftool();
        let folder = Folder::new("own-locked-late");
        let start = many_things();
        put(&folder, Some(start.as_bytes()));
        let held = std::rc::Rc::new(RefCell::new(None));
        let (sidecar, hold_it) = (folder.sidecar.clone(), std::rc::Rc::clone(&held));
        on_copy(Step::Checked, move |_| {
            *hold_it.borrow_mut() = Some(hold(&sidecar, NOBODY));
        });
        wrong_engine(|bytes| replaced(bytes, ">Q<", ">q<"));
        let result = edited(&mut tool, &folder, &[top_city("Q")]);
        right_engine();
        drop(held.take());
        let error = failure(result, "locked late");
        assert_eq!(error.meanwhile, None);
        assert!(error.reason.contains("open in another program"), "{error}");
        assert_only(&folder, Some(start.as_bytes()), "locked late");
    }

    /// A copy that another program has open: one that cannot be read is no refusal, and neither is
    /// a wrong one that cannot be deleted.
    #[test]
    fn a_locked_copy_is_a_failure() {
        let mut tool = exiftool();
        let folder = Folder::new("own-locked-copy");
        for (step, share, is_wrong) in [
            (Step::Written, NOBODY, false),
            (Step::ReadBack, NOBODY, false),
            (Step::Checked, NOBODY, false),
            (Step::Checked, NOBODY, true),
            (Step::Checked, READERS, true),
        ] {
            let what = format!("{step:?}, {share}, {is_wrong}");
            put(&folder, None);
            no_hooks();
            let held = std::rc::Rc::new(RefCell::new(None));
            let hold_it = std::rc::Rc::clone(&held);
            on_copy(step, move |copy| {
                *hold_it.borrow_mut() = Some(hold(copy, share));
            });
            if is_wrong {
                wrong_engine(|bytes| replaced(bytes, ">Q<", ">q<"));
            }
            let result = edited(&mut tool, &folder, &[top_city("Q")]);
            right_engine();
            drop(held.take());
            let error = failure(result, &what);
            assert!(error.left_over, "{what}: {error}");
            assert_eq!(bytes_of(&folder), None, "{what}");
            // The entry is still there, so the next start removes the copy.
            assert_eq!(folder.journal_entries().len(), 1, "{what}");
            assert_eq!(folder.journal.recover().unwrap().len(), 1, "{what}");
            assert_only(&folder, None, &what);
        }
    }

    /// Another program saves, removes or makes the sidecar after the last comparison: what it saved
    /// is kept, and nothing is written over a sidecar that was not there.
    #[test]
    fn a_change_between_the_comparison_and_the_replace_is_kept() {
        let mut tool = exiftool();
        let folder = Folder::new("own-compared");
        let theirs = sidecar("<photoshop:City>Theirs</photoshop:City>");
        let act = |sidecar: &Path| {
            let (sidecar, theirs) = (sidecar.to_path_buf(), theirs.clone());
            on_copy(Step::Compared, move |_| {
                std::fs::write(&sidecar, &theirs).unwrap()
            });
        };
        put(&folder, Some(many_things().as_bytes()));
        act(&folder.sidecar);
        let report = edited(&mut tool, &folder, &[top_city("Q")]).unwrap();
        let kept = report.write.kept().expect("kept").to_path_buf();
        assert_eq!(std::fs::read(&kept).unwrap(), theirs.as_bytes());
        assert_eq!(folder.left_over(), std::slice::from_ref(&kept));
        assert_eq!(folder.journal_entries(), Vec::<PathBuf>::new());
        std::fs::remove_file(kept).unwrap();

        put(&folder, None);
        act(&folder.sidecar);
        let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "added");
        assert_eq!(error.meanwhile, Some(Meanwhile::Changed));
        assert_only(&folder, Some(theirs.as_bytes()), "added");

        let sidecar = folder.sidecar.clone();
        on_copy(Step::Compared, move |_| {
            std::fs::remove_file(&sidecar).unwrap()
        });
        let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "removed");
        assert_eq!(error.meanwhile, Some(Meanwhile::Removed));
        assert_only(&folder, None, "removed");
    }

    /// The final check fails when another program saves right after the replace; the old sidecar is
    /// the backup.
    #[test]
    fn a_save_right_after_the_replace_is_a_failure() {
        let mut tool = exiftool();
        let folder = Folder::new("own-replaced");
        let start = many_things();
        put(&folder, Some(start.as_bytes()));
        let theirs = sidecar("<photoshop:City>Theirs, longer</photoshop:City>");
        let (path, text) = (folder.sidecar.clone(), theirs.clone());
        on_copy(Step::Replaced, move |_| {
            std::fs::write(&path, &text).unwrap()
        });
        let error = failure(edited(&mut tool, &folder, &[top_city("Q")]), "after");
        assert_eq!(error.stage, Stage::FinalCheck);
        assert_eq!(error.original, OriginalState::Replaced);
        assert_eq!(bytes_of(&folder).unwrap(), theirs.as_bytes());
        let [backup] = &folder.left_over()[..] else {
            panic!("the backup is kept")
        };
        assert_eq!(std::fs::read(backup).unwrap(), start.as_bytes());
        assert_eq!(folder.journal_entries(), Vec::<PathBuf>::new());
    }

    /// ExifTool stops after the copy was accepted. The final check does not need it for a sidecar's
    /// bytes, but it asks: whatever it answers, the sidecar is the old one or the new one.
    #[test]
    fn an_exiftool_that_stops_after_the_copy_was_accepted_loses_nothing() {
        let folder = Folder::new("own-stopped-late");
        let start = many_things();
        for step in [
            Step::Checked,
            Step::Verified,
            Step::Compared,
            Step::Replaced,
        ] {
            put(&folder, Some(start.as_bytes()));
            no_hooks();
            let mut tool = exiftool();
            let copy = std::rc::Rc::new(RefCell::new(Vec::new()));
            let new = std::rc::Rc::clone(&copy);
            wrong_engine(move |bytes| {
                *new.borrow_mut() = bytes.clone();
                bytes
            });
            stop_exiftool(step);
            let result = edited(&mut tool, &folder, &[top_city("Q")]);
            right_engine();
            assert!(
                !matches!(result, Err(OwnWriteError::Refused(_))),
                "{step:?}"
            );
            let now = bytes_of(&folder).unwrap();
            assert!(now == *copy.borrow(), "{step:?}");
            for left in folder.left_over() {
                assert_eq!(std::fs::read(&left).unwrap(), start.as_bytes(), "{step:?}");
                std::fs::remove_file(left).unwrap();
            }
            assert_eq!(folder.journal_entries(), Vec::<PathBuf>::new(), "{step:?}");
        }
    }
}

/// The sidecar that is read for the comparison is the one on the disk, never one read anew for the
/// engine.
#[test]
fn the_engine_gets_the_bytes_from_before() {
    let folder = Folder::new("own-before");
    let old = sidecar("<photoshop:City>Old</photoshop:City>");
    put(&folder, Some(old.as_bytes()));
    let before = before_of(&folder);
    put(&folder, Some(sidecar("").as_bytes()));
    let rotation = crate::edit::tests::raw_orientation_plan(6);
    let mut made = Vec::new();
    write_made(&before, &folder.raw, &rotation, &Metadata::new(), |new| {
        made = new.bytes().to_vec();
        Ok(WriteReport::Unchanged)
    })
    .unwrap();
    let made = String::from_utf8(made).unwrap();
    assert!(made.contains(">Old<") && made.contains("tiff:Orientation"));
    assert_eq!(bytes_of(&folder).unwrap(), sidecar("").as_bytes());
}
