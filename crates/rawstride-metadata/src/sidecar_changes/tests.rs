//! The values of a plan against its arguments, against values written out, in the engine's new
//! sidecar, and against ExifTool's own write.

use std::collections::BTreeMap;

use serde_json::{Map, Value as Json};

use super::*;
use crate::ExifTool;
use crate::capture_time;
use crate::date::IptcDate;
use crate::edit::{self, Edit, PositionEdit, apply_edits};
use crate::iim::CodedCharset;
use crate::properties::{self, Occurrence, ValueKind};
use crate::reconcile::{FileKind, IimDigest};
use crate::sidecar_build::tests::{Folder, exiftool, name_of, read_with_exiftool};
use crate::sidecar_build::{self, ChangeError, ChangeRefusal, SidecarBuild, new_sidecar};
use crate::template::{self, Mode, Template, TemplateField};
use crate::value::{LangAlt, Metadata, Origin, Position, PositionSource, StructValue};
use crate::write_plan::{ExifPresent, FileState, WritePlan, WriteSettings, XmpPresent, plan};

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
}

fn list(items: &[&str]) -> Value {
    Value::List(items.iter().map(|item| (*item).to_owned()).collect())
}

fn lang_alt(entries: &[(&str, &str)]) -> Value {
    let owned = |(language, text): &(&str, &str)| ((*language).to_owned(), (*text).to_owned());
    Value::LangAlt(LangAlt::from_entries(entries.iter().map(owned).collect()))
}

fn number(text: &str) -> Value {
    Value::Number(text.to_owned())
}

fn date(xmp: &str) -> Value {
    Value::Date(IptcDate::parse_xmp(xmp).unwrap())
}

fn state(kind: FileKind, xmp_present: bool) -> FileState {
    FileState {
        kind,
        iim_present: false,
        iim_charset: CodedCharset::Absent,
        iim_values: Vec::new(),
        digest: IimDigest::Missing,
        exif_present: ExifPresent::default(),
        xmp_present: XmpPresent {
            rating_percent: xmp_present,
            flat_hierarchical_subject: xmp_present,
            own_hierarchical_entries: Vec::new(),
        },
    }
}

/// The plan for a RAW file that has hierarchical keywords and a rating in percent.
fn raw_plan(metadata: &Metadata) -> WritePlan {
    plan(
        metadata,
        &state(FileKind::Raw, true),
        WriteSettings::default(),
    )
    .unwrap()
}

fn plan_of(changes: &[(&str, Option<Value>)]) -> WritePlan {
    let mut metadata = Metadata::new();
    for (id, value) in changes {
        match value {
            Some(value) => metadata.set(id, value.clone()).unwrap(),
            None => metadata.clear(id).unwrap(),
        }
    }
    raw_plan(&metadata)
}

fn plan_at(latitude: &str, longitude: &str, altitude: Option<&str>) -> WritePlan {
    let mut metadata = Metadata::new();
    metadata.set_position_change(PositionChange::Set(Box::new(Position {
        latitude: latitude.to_owned(),
        longitude: longitude.to_owned(),
        altitude: altitude.map(str::to_owned),
        source: PositionSource::Xmp,
    })));
    raw_plan(&metadata)
}

fn plan_after(metadata: &mut Metadata, edits: &[Edit]) -> WritePlan {
    apply_edits(metadata, edits).unwrap();
    raw_plan(metadata)
}

const REGIONS: &str = "Iptc4xmpExt:ImageRegion";
const PLUS: &str = "http://ns.useplus.org/ldf/vocab/";
const PLUS_IDS: [&str; 4] = [
    "plus:ModelReleaseStatus",
    "plus:PropertyReleaseStatus",
    "plus:MinorModelAgeDisclosure",
    "plus:DataMining",
];

/// A value of the kind the table gives. It holds what ExifTool's arguments escape.
fn value_for(def: &PropertyDef) -> Value {
    match (def.kind, def.occurrence) {
        (ValueKind::Struct(name), occurrence) => {
            let fields = StructValue {
                fields: properties::struct_def(name)
                    .unwrap()
                    .fields
                    .iter()
                    .find(|field| !matches!(field.kind, ValueKind::Struct(_) | ValueKind::Date))
                    .map(|field| {
                        let value = match (field.occurrence, field.kind) {
                            (Occurrence::Multi, _) => list(&["a"]),
                            (Occurrence::Single, ValueKind::LangAlt) => {
                                lang_alt(&[("x-default", "a")])
                            }
                            (Occurrence::Single, _) => text("a"),
                        };
                        (field.xmp_id.to_owned(), value)
                    })
                    .into_iter()
                    .collect(),
            };
            match occurrence {
                Occurrence::Single => Value::Struct(fields),
                Occurrence::Multi => Value::StructList(vec![fields]),
            }
        }
        (ValueKind::Integer, Occurrence::Multi) => list(&["35", "7"]),
        (_, Occurrence::Multi) => list(&["a\\n, [b]|", "x\ny", def.xmp_id]),
        (ValueKind::LangAlt, _) => lang_alt(&[("x-default", "å = \"b\"\nc\\d")]),
        (ValueKind::Date, _) => date("2026-05-17T10:20:30.25+02:00"),
        (ValueKind::Integer, _) => number("400"),
        (ValueKind::Number, _) => number("3"),
        (ValueKind::Uri, _) if PLUS_IDS.contains(&def.xmp_id) => text(vocabulary_code(def.xmp_id)),
        (ValueKind::Uri | ValueKind::Url, _) => text("https://example.com/a?b=c&d=%7C"),
        (ValueKind::Text, _) if def.xmp_id == "xmpRights:Marked" => text("True"),
        (ValueKind::Text, _) => text("[a] {b} | c\\ <&>"),
        (ValueKind::Any, _) => panic!("{}", def.xmp_id),
    }
}

fn vocabulary_code(id: &str) -> &'static str {
    match id {
        "plus:ModelReleaseStatus" => "MR-UMR",
        "plus:PropertyReleaseStatus" => "PR-LPR",
        "plus:MinorModelAgeDisclosure" => "AG-A25",
        "plus:DataMining" => "DMI-PROHIBITED",
        _ => panic!("{id}"),
    }
}

/// The properties of the table that can be edited.
fn table() -> impl Iterator<Item = &'static PropertyDef> {
    properties::properties().filter(|def| !properties::is_deprecated_iim(def.xmp_id))
}

fn is_structure(def: &PropertyDef) -> bool {
    matches!(def.kind, ValueKind::Struct(_))
}

/// Every kind of write to a sidecar whose changes can be given.
fn plans() -> Vec<(String, WritePlan)> {
    let rating = |value| ("xmp:Rating", value);
    let mut plans: Vec<(String, WritePlan)> = vec![
        ("rating", plan_of(&[rating(Some(number("4")))])),
        ("zero stars", plan_of(&[rating(Some(number("0")))])),
        ("rejected", plan_of(&[rating(Some(number("-1")))])),
        ("rating removed", plan_of(&[rating(None)])),
        ("label", plan_of(&[("xmp:Label", Some(text("Röd")))])),
        ("label removed", plan_of(&[("xmp:Label", None)])),
        ("rotation", edit::tests::raw_orientation_plan(6)),
        (
            "position",
            plan_at("59.3251172", "-18.0710935", Some("28.5")),
        ),
        ("below the sea", plan_at("-33.5", "151.25", Some("-3.25"))),
        ("no altitude", plan_at("-0", "+5", None)),
        ("edits", plan_after(&mut old_metadata(), &edits())),
        ("template", {
            let mut metadata = old_metadata();
            template::apply(&template(), &mut metadata).unwrap();
            raw_plan(&metadata)
        }),
        ("position removed", {
            let mut metadata = Metadata::new();
            metadata.insert_position(position(), true);
            let remove = Edit::Position {
                position: None,
                keep_other: false,
            };
            plan_after(&mut metadata, &[remove])
        }),
    ]
    .into_iter()
    .chain(capture_time::tests::raw_plans())
    .map(|(name, plan)| (name.to_owned(), plan))
    .collect();
    for def in table() {
        let id = def.xmp_id;
        if !is_structure(def) {
            plans.push((format!("{id} set"), plan_of(&[(id, Some(value_for(def)))])));
        }
        plans.push((format!("{id} removed"), plan_of(&[(id, None)])));
    }
    let all: Vec<_> = table().map(|def| (def.xmp_id, None)).collect();
    plans.push(("everything removed".to_owned(), plan_of(&all)));
    let all: Vec<_> = table()
        .filter(|def| !is_structure(def))
        .map(|def| (def.xmp_id, Some(value_for(def))))
        .collect();
    plans.push(("everything set".to_owned(), plan_of(&all)));
    plans
}

fn position() -> Position {
    Position {
        latitude: "1".to_owned(),
        longitude: "2".to_owned(),
        altitude: None,
        source: PositionSource::Xmp,
    }
}

/// An image with a title in two languages, keywords and a city in its sidecar.
fn old_metadata() -> Metadata {
    let mut metadata = Metadata::new();
    for (id, value) in [
        ("dc:title", lang_alt(&[("sv", "Gammal"), ("en", "Old")])),
        ("dc:subject", list(&["kept", "gone"])),
        ("photoshop:City", text("Umeå")),
    ] {
        metadata.insert_read(id, value, Origin::XmpSidecar).unwrap();
    }
    metadata
}

fn edits() -> Vec<Edit> {
    let set = |property: &str, value| Edit::Set {
        property: property.to_owned(),
        field: None,
        value,
    };
    vec![
        set("dc:title", lang_alt(&[("x-default", "New")])),
        set("dc:creator", list(&["Test Testsson"])),
        Edit::Entries {
            property: "dc:subject".to_owned(),
            add: vec!["added".to_owned()],
            remove: vec!["gone".to_owned()],
        },
        Edit::Clear {
            property: "photoshop:City".to_owned(),
            field: None,
        },
    ]
}

fn template() -> Template {
    let field = |property: &str, mode, value| TemplateField {
        property: property.to_owned(),
        field: None,
        mode,
        value: Some(value),
    };
    Template {
        fields: vec![
            field("dc:subject", Mode::Append, list(&["from a template"])),
            field("xmpRights:Marked", Mode::Replace, text("False")),
            field("photoshop:City", Mode::Replace, text("Lund")),
        ],
    }
}

/// What a plan says of one property, in the form it is compared in.
#[derive(Clone, Debug, PartialEq)]
enum Said {
    Removed,
    Text(String),
    List(Vec<String>),
    Language(String, String),
    /// A decimal number: digits, and how many of them are decimals.
    Number(i128, u32),
    Structure,
}

const OTHER_TAGS: [(&str, &str); 10] = [
    ("lr:hierarchicalSubject", "XMP-lr:HierarchicalSubject"),
    ("xmp:RatingPercent", "XMP-xmp:RatingPercent"),
    ("tiff:Orientation", "XMP-tiff:Orientation"),
    ("exif:GPSLatitude", "XMP-exif:GPSLatitude"),
    ("exif:GPSLongitude", "XMP-exif:GPSLongitude"),
    ("exif:GPSAltitude", "XMP-exif:GPSAltitude"),
    ("exif:GPSAltitudeRef", "XMP-exif:GPSAltitudeRef"),
    ("exif:DateTimeOriginal", "XMP-exif:DateTimeOriginal"),
    ("exif:DateTimeDigitized", "XMP-exif:DateTimeDigitized"),
    ("xmp:CreateDate", "XMP-xmp:CreateDate"),
];

fn is_list(id: &str) -> bool {
    id == "lr:hierarchicalSubject"
        || properties::property(id).is_some_and(|def| def.occurrence == Occurrence::Multi)
}

fn is_coordinate(id: &str) -> bool {
    matches!(
        id,
        "exif:GPSLatitude" | "exif:GPSLongitude" | "exif:GPSAltitude"
    )
}

/// The text that ExifTool's option `-ec` makes of an argument.
fn unescaped(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        out.push(match c {
            '\\' => match chars.next() {
                Some('n') => '\n',
                Some('r') => '\r',
                Some('\\') => '\\',
                other => panic!("{other:?} in {text}"),
            },
            c => c,
        });
    }
    out
}

fn decimal(text: &str) -> Said {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, text.trim_start_matches('+')),
    };
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
    let digits: i128 = format!("0{whole}{decimals}").parse().unwrap();
    Said::Number(sign * digits, u32::try_from(decimals.len()).unwrap())
}

/// What the arguments say, property by property. An argument that is not known here fails the test.
fn said_by_arguments(plan: &WritePlan) -> Vec<(String, Said)> {
    let is_escaped = match plan.options.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [] => false,
        ["-ec"] => true,
        ref other => panic!("{other:?}"),
    };
    let mut said: Vec<(String, Said)> = Vec::new();
    for arg in &plan.args {
        let arg = if is_escaped {
            unescaped(arg)
        } else {
            arg.clone()
        };
        let (name, value) = arg.strip_prefix('-').unwrap().split_once('=').unwrap();
        let name = name.strip_suffix('#').unwrap_or(name);
        let (group, tag) = name.split_once(':').unwrap();
        let (tag, language) = match tag.split_once('-') {
            Some((tag, language)) => (tag, Some(language)),
            None => (tag, None),
        };
        let name = format!("{group}:{tag}");
        let id = properties::properties()
            .find(|def| def.et_xmp == Some(&name))
            .map(|def| def.xmp_id)
            .or_else(|| {
                let mut others = OTHER_TAGS.iter();
                others.find(|(_, tag)| *tag == name).map(|(id, _)| *id)
            })
            .unwrap_or_else(|| panic!("{arg} is not known here"));
        let new = if value.is_empty() {
            Said::Removed
        } else if let Some(language) = language {
            Said::Language(language.to_owned(), value.to_owned())
        } else if properties::property(id).is_some_and(is_structure) {
            Said::Structure
        } else if is_list(id) {
            Said::List(vec![value.to_owned()])
        } else if is_coordinate(id) {
            decimal(value)
        } else {
            Said::Text(value.to_owned())
        };
        match said.iter_mut().find(|(other, _)| other == id) {
            None => said.push((id.to_owned(), new)),
            // A list is emptied and then gets its items one by one.
            Some((_, old)) => match (old, new) {
                (old @ Said::Removed, new @ Said::List(_)) => *old = new,
                (Said::List(items), Said::List(more)) => items.extend(more),
                (old, new) => panic!("{id}: {old:?} and then {new:?}"),
            },
        }
    }
    said
}

/// What the values say.
fn said_by_values(plan: &WritePlan) -> Vec<(String, Said)> {
    let changes = match &plan.sidecar {
        SidecarChanges::Given(changes) => changes,
        other => panic!("{other:?}"),
    };
    let said = |id: &str, value: &NewValue| match value {
        NewValue::Text(text) => match id {
            "exif:GPSLatitude" => degrees(text, ['N', 'S']),
            "exif:GPSLongitude" => degrees(text, ['E', 'W']),
            "exif:GPSAltitude" => {
                let (over, under) = text.split_once('/').unwrap();
                let decimals = under.strip_prefix('1').unwrap();
                assert!(decimals.bytes().all(|digit| digit == b'0'), "{text}");
                let decimals = u32::try_from(decimals.len()).unwrap();
                Said::Number(over.parse().unwrap(), decimals)
            }
            id if PLUS_IDS.contains(&id) => {
                let code = text.strip_prefix(PLUS).unwrap();
                assert!(!code.starts_with(PLUS), "{text}");
                Said::Text(code.to_owned())
            }
            _ => Said::Text(text.clone()),
        },
        NewValue::List(items) => Said::List(items.clone()),
        NewValue::Languages(texts) => match &texts[..] {
            [(language, text)] => Said::Language(language.clone(), text.clone()),
            other => panic!("{id}: {other:?}"),
        },
        NewValue::Structure(_) | NewValue::Structures(_) => Said::Structure,
    };
    changes
        .iter()
        .map(|change| {
            let id = change.property;
            let value = change.value.as_ref();
            (
                id.to_owned(),
                value.map_or(Said::Removed, |value| said(id, value)),
            )
        })
        .collect()
}

/// `59,19.5N` in degrees times sixty, so that no digit goes.
fn degrees(text: &str, directions: [char; 2]) -> Said {
    let (degrees, minutes) = text.split_once(',').unwrap();
    let direction = minutes.chars().last().unwrap();
    assert!(directions.contains(&direction), "{text}");
    let sign = if direction == directions[1] { -1 } else { 1 };
    let (whole, decimals) = minutes
        .strip_suffix(direction)
        .unwrap()
        .split_once('.')
        .unwrap();
    let whole: i128 = whole.parse().unwrap();
    assert!(whole < 60, "{text}");
    let count = u32::try_from(decimals.len()).unwrap();
    let sixtieths = (degrees.parse::<i128>().unwrap() * 60 + whole) * 10_i128.pow(count)
        + decimals.parse::<i128>().unwrap();
    Said::Number(sign * sixtieths, count)
}

/// Whether the two say the same. Coordinates are compared exactly, since the texts here have few
/// enough digits for that.
fn is_same(id: &str, argument: &Said, value: &Said) -> bool {
    match (argument, value) {
        (Said::Number(a, a_decimals), Said::Number(b, b_decimals)) => {
            let sixty = if id == "exif:GPSAltitude" { 1 } else { 60 };
            a * sixty * 10_i128.pow(*b_decimals) == b * 10_i128.pow(*a_decimals)
        }
        _ => argument == value,
    }
}

fn assert_said_the_same(name: &str, plan: &WritePlan) {
    let (arguments, values) = (said_by_arguments(plan), said_by_values(plan));
    let names = |said: &[(String, Said)]| -> Vec<String> {
        said.iter().map(|(id, _)| id.clone()).collect()
    };
    assert_eq!(names(&arguments), names(&values), "{name}: {:?}", plan.args);
    for ((id, argument), (_, value)) in arguments.iter().zip(&values) {
        assert!(
            is_same(id, argument, value),
            "{name}, {id}: the arguments say {argument:?} and the values {value:?}"
        );
    }
}

#[test]
fn the_arguments_and_the_values_say_the_same() {
    let plans = plans();
    let mut seen = BTreeMap::new();
    for (name, plan) in &plans {
        assert!(!plan.args.is_empty(), "{name}");
        assert_said_the_same(name, plan);
        for (id, said) in said_by_values(plan) {
            let (set, removed) = seen.entry(id).or_insert((0, 0));
            *if said == Said::Removed { removed } else { set } += 1;
        }
    }
    // Every property was both set and removed, except these.
    let never_set = table().filter(|def| is_structure(def));
    let never_set: Vec<_> = never_set.map(|def| def.xmp_id).collect();
    let never_removed = [
        "tiff:Orientation",
        "exif:DateTimeOriginal",
        "exif:DateTimeDigitized",
        "xmp:CreateDate",
    ];
    for id in table()
        .map(|def| def.xmp_id)
        .chain(OTHER_TAGS.iter().map(|(id, _)| *id))
    {
        let (set, removed) = seen.get(id).copied().unwrap_or_default();
        assert_eq!(set == 0, never_set.contains(&id), "{id}");
        assert_eq!(removed == 0, never_removed.contains(&id), "{id}");
    }
}

fn value(text: &str) -> Option<NewValue> {
    Some(NewValue::Text(text.to_owned()))
}

fn values(items: &[&str]) -> Option<NewValue> {
    Some(NewValue::List(
        items.iter().map(|item| (*item).to_owned()).collect(),
    ))
}

fn language(language: &str, text: &str) -> Option<NewValue> {
    let text = (language.to_owned(), text.to_owned());
    Some(NewValue::Languages(vec![text]))
}

fn assert_given(plan: &WritePlan, expected: &[(&'static str, Option<NewValue>)]) {
    let changes = expected
        .iter()
        .map(|(property, value)| SidecarChange {
            property,
            value: value.clone(),
        })
        .collect();
    assert_eq!(plan.sidecar, SidecarChanges::Given(changes));
}

#[test]
fn ratings_and_keywords_written_out() {
    for (rating, percent) in [
        ("0", Some("0")),
        ("1", Some("1")),
        ("2", Some("25")),
        ("2.5", Some("50")),
        ("4", Some("75")),
        ("5", Some("99")),
        ("-1", None),
    ] {
        assert_given(
            &plan_of(&[("xmp:Rating", Some(number(rating)))]),
            &[
                ("xmp:Rating", value(rating)),
                ("xmp:RatingPercent", percent.and_then(value)),
            ],
        );
    }
    assert_given(
        &plan_of(&[("xmp:Rating", None), ("dc:subject", None)]),
        &[
            ("dc:subject", None),
            ("lr:hierarchicalSubject", None),
            ("xmp:Rating", None),
            ("xmp:RatingPercent", None),
        ],
    );
    let keywords = [" a", "b|c", "å\nb", "\\n"];
    assert_given(
        &plan_of(&[("dc:subject", Some(list(&keywords)))]),
        &[
            ("dc:subject", values(&keywords)),
            ("lr:hierarchicalSubject", values(&keywords)),
        ],
    );
    // Neither is made where there is none.
    let mut metadata = Metadata::new();
    metadata.set("xmp:Rating", number("3")).unwrap();
    metadata.set("dc:subject", list(&["a"])).unwrap();
    let plan = plan(
        &metadata,
        &state(FileKind::Raw, false),
        WriteSettings::default(),
    );
    assert_given(
        &plan.unwrap(),
        &[("dc:subject", values(&["a"])), ("xmp:Rating", value("3"))],
    );
}

#[test]
fn a_text_is_given_before_it_is_escaped() {
    for city in [
        "två\nrader",
        "a\r\nb",
        "a|b",
        "[ruta]",
        "{a}",
        "\\",
        "\\n\n",
        " först",
        "=",
    ] {
        assert_given(
            &plan_of(&[("photoshop:City", Some(text(city)))]),
            &[("photoshop:City", value(city))],
        );
        assert_given(
            &plan_of(&[("dc:title", Some(lang_alt(&[("x-default", city)])))]),
            &[("dc:title", language("x-default", city))],
        );
    }
}

#[test]
fn only_the_written_language_is_given() {
    assert_given(
        &plan_after(&mut old_metadata(), &edits()),
        &[
            ("dc:creator", values(&["Test Testsson"])),
            ("dc:subject", values(&["kept", "added"])),
            ("lr:hierarchicalSubject", values(&["kept", "added"])),
            ("dc:title", language("x-default", "New")),
            ("photoshop:City", None),
        ],
    );
    // Without `x-default`, which no edit leaves it without, the argument names the first language.
    let def = properties::property("dc:title").unwrap();
    let title = lang_alt(&[("sv", "Ny"), ("en", "New")]);
    let mut plan = WritePlan::new(true);
    plan.write_xmp(&XmpWrite::Property {
        def,
        et_xmp: "XMP-dc:Title",
        value: Some(&title),
    });
    assert_eq!(plan.args, ["-XMP-dc:Title-sv=Ny"]);
    assert_given(&plan, &[("dc:title", language("sv", "Ny"))]);
}

#[test]
fn dates_numbers_and_addresses_written_out() {
    for day in [
        "2026",
        "2026-05",
        "2026-05-17",
        "2026-05-17T10:20",
        "2026-05-17T10:20:30Z",
        "2026-05-17T10:20:30.0250-05:30",
        "2026-05-17T10:20:30+00:00",
    ] {
        assert_given(
            &plan_of(&[("photoshop:DateCreated", Some(date(day)))]),
            &[("photoshop:DateCreated", value(day))],
        );
    }
    let source = "http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture";
    let elsewhere = format!("{PLUS}MR-NAP");
    assert_given(
        &plan_of(&[
            ("Iptc4xmpExt:DigitalSourceType", Some(text(source))),
            ("Iptc4xmpExt:MaxAvailHeight", Some(number("4000"))),
            ("xmpRights:Marked", Some(text("True"))),
            ("xmpRights:WebStatement", Some(text(&elsewhere))),
        ]),
        &[
            ("Iptc4xmpExt:DigitalSourceType", value(source)),
            ("Iptc4xmpExt:MaxAvailHeight", value("4000")),
            ("xmpRights:Marked", value("True")),
            ("xmpRights:WebStatement", value(&elsewhere)),
        ],
    );
    assert_given(
        &plan_of(&[("xmpRights:Marked", Some(text("False")))]),
        &[("xmpRights:Marked", value("False"))],
    );
}

#[test]
fn a_plus_code_has_its_prefix_once() {
    for id in PLUS_IDS {
        let code = vocabulary_code(id);
        let whole = format!("http://ns.useplus.org/ldf/vocab/{code}");
        for given in [code, &whole, &format!("{PLUS}{whole}")] {
            let def = properties::property(id).unwrap();
            assert_given(
                &plan_of(&[(id, Some(text(given)))]),
                &[(def.xmp_id, value(&whole))],
            );
        }
    }
}

#[test]
fn positions_written_out() {
    for (latitude, longitude, expected) in [
        ("59.325", "18.0541666667", ["59,19.5N", "18,3.250000002E"]),
        (
            "-33.8567844",
            "-151.2152967",
            ["33,51.407064S", "151,12.917802W"],
        ),
        ("0", "0", ["0,0.0N", "0,0.0E"]),
        ("-0", "-0.000", ["0,0.0N", "0,0.0E"]),
        ("90", "180", ["90,0.0N", "180,0.0E"]),
        ("-90.0", "-180.00", ["90,0.0S", "180,0.0W"]),
        ("+5", "5.", ["5,0.0N", "5,0.0E"]),
        (".5", "-.5", ["0,30.0N", "0,30.0W"]),
        ("-0.1", "007.10", ["0,6.0S", "7,6.0E"]),
        // The smallest step, and minutes just below sixty.
        (
            "0.00000000000000000001",
            "-10.99999999999999999999",
            ["0,0.0000000000000000006N", "10,59.9999999999999999994W"],
        ),
        (
            "10.9999999999999998333333333333333333",
            "12.123456789012345678",
            [
                "10,59.999999999999989999999999999999998N",
                "12,7.40740734074074068E",
            ],
        ),
    ] {
        assert_given(
            &plan_at(latitude, longitude, None),
            &[
                ("exif:GPSLatitude", value(expected[0])),
                ("exif:GPSLongitude", value(expected[1])),
                ("exif:GPSAltitude", None),
                ("exif:GPSAltitudeRef", None),
            ],
        );
    }
}

#[test]
fn altitudes_written_out() {
    for (altitude, fraction, reference) in [
        ("0", "0/1", "0"),
        ("-0.0", "0/10", "0"),
        ("28", "28/1", "0"),
        ("+28.", "28/1", "0"),
        ("8.5", "85/10", "0"),
        ("-3.25", "325/100", "1"),
        (".5", "5/10", "0"),
        ("-100000", "100000/1", "1"),
        // Too many decimals: rounded where they no longer fit.
        ("8.123456789", "812345679/100000000", "0"),
        ("4.294967295", "4294967295/1000000000", "0"),
        ("4.294967296", "429496730/100000000", "0"),
        ("4.2949672954", "4294967295/1000000000", "0"),
        ("4.2949672955", "429496730/100000000", "0"),
        ("0.9999999999", "1000000000/1000000000", "0"),
        ("99999.99999", "1000000000/10000", "0"),
        ("0000000000000001.5", "15/10", "0"),
    ] {
        assert_given(
            &plan_at("1", "2", Some(altitude)),
            &[
                ("exif:GPSLatitude", value("1,0.0N")),
                ("exif:GPSLongitude", value("2,0.0E")),
                ("exif:GPSAltitude", value(fraction)),
                ("exif:GPSAltitudeRef", value(reference)),
            ],
        );
    }
}

#[test]
fn a_removed_position_removes_all_four() {
    let plans = plans();
    let (_, plan) = plans
        .iter()
        .find(|(name, _)| name == "position removed")
        .unwrap();
    assert_given(
        plan,
        &[
            ("exif:GPSLatitude", None),
            ("exif:GPSLongitude", None),
            ("exif:GPSAltitude", None),
            ("exif:GPSAltitudeRef", None),
        ],
    );
}

#[test]
fn only_a_raw_file_gets_values() {
    assert_eq!(WritePlan::default().sidecar, SidecarChanges::NotForSidecar);
    let mut changed = Metadata::new();
    changed.set("photoshop:City", text("Lund")).unwrap();
    changed.set("dc:subject", list(&["a"])).unwrap();
    changed.set("xmp:Rating", number("3")).unwrap();
    changed.set_position_change(PositionChange::Set(Box::new(position())));
    for kind in [FileKind::Jpeg, FileKind::Tiff, FileKind::Dng] {
        for metadata in [&Metadata::new(), &changed] {
            let plan = plan(metadata, &state(kind, true), WriteSettings::default()).unwrap();
            assert_eq!(plan.sidecar, SidecarChanges::NotForSidecar, "{kind:?}");
        }
    }
    let nothing = raw_plan(&Metadata::new());
    assert_eq!(nothing.args, [""; 0]);
    assert_given(&nothing, &[]);
}

fn assert_not_given(plan: &WritePlan, expected: &[(&'static str, NotGivenReason)]) {
    let all = expected
        .iter()
        .map(|&(property, reason)| NotGiven { property, reason })
        .collect();
    assert_eq!(plan.sidecar, SidecarChanges::CannotBeGiven(all));
    assert!(!plan.args.is_empty());
}

#[test]
fn a_structure_with_a_value_cannot_be_given() {
    let mut structures = 0;
    for def in table().filter(|def| is_structure(def)) {
        structures += 1;
        let id = def.xmp_id;
        let reason = (id, NotGivenReason::Structure);
        assert_not_given(&plan_of(&[(id, Some(value_for(def)))]), &[reason]);
        assert_given(&plan_of(&[(id, None)]), &[(id, None)]);
        // One is enough for the whole write, wherever it stands among the others.
        let others = plan_of(&[
            ("dc:creator", Some(list(&["a"]))),
            (id, Some(value_for(def))),
            ("xmp:Rating", Some(number("3"))),
        ]);
        assert_not_given(&others, &[reason]);
    }
    assert!(structures > 5, "{structures}");

    // Setting a position also changes Location Created.
    let edit = Edit::Position {
        position: Some(PositionEdit {
            latitude: "59.325".to_owned(),
            longitude: "18.05".to_owned(),
            altitude: None,
        }),
        keep_other: false,
    };
    let created = ("Iptc4xmpExt:LocationCreated", NotGivenReason::Structure);
    assert_not_given(&plan_after(&mut Metadata::new(), &[edit]), &[created]);
}

#[test]
fn an_empty_or_unreadable_value_cannot_be_given() {
    // A plan has no empty item in a list, but a write that had one could not be given.
    let mut empty_items = WritePlan::new(true);
    for (id, items) in [
        ("dc:creator", &["a", "", "b"][..]),
        ("dc:subject", &["a", ""]),
    ] {
        let def = properties::property(id).unwrap();
        empty_items.write_xmp(&XmpWrite::Property {
            def,
            et_xmp: def.et_xmp.unwrap(),
            value: Some(&list(items)),
        });
    }
    empty_items.write_xmp(&XmpWrite::HierarchicalSubject(Some(&list(&["a", ""]))));
    let city = properties::property("photoshop:City").unwrap();
    empty_items.write_xmp(&XmpWrite::Property {
        def: city,
        et_xmp: city.et_xmp.unwrap(),
        value: Some(&text("Lund")),
    });
    assert_not_given(
        &empty_items,
        &[
            ("dc:creator", NotGivenReason::EmptyItem),
            ("dc:subject", NotGivenReason::EmptyItem),
            ("lr:hierarchicalSubject", NotGivenReason::EmptyItem),
        ],
    );
    let (latitude, longitude, altitude) = (
        ("exif:GPSLatitude", NotGivenReason::Position),
        ("exif:GPSLongitude", NotGivenReason::Position),
        ("exif:GPSAltitude", NotGivenReason::Position),
    );
    for (plan, expected) in [
        (plan_at("90.1", "0", None), latitude),
        (plan_at("-91", "0", None), latitude),
        (plan_at("", "0", None), latitude),
        (plan_at("59,325", "0", None), latitude),
        (plan_at("1e1", "0", None), latitude),
        (plan_at(".", "0", None), latitude),
        (plan_at("--1", "0", None), latitude),
        (plan_at("90", "180.0001", None), longitude),
        (plan_at("90", "180", Some("")), altitude),
        (plan_at("90", "180", Some("x")), altitude),
        (plan_at("90", "180", Some("+-5")), altitude),
        (plan_at("90", "180", Some("100000.1")), altitude),
    ] {
        assert_not_given(&plan, &[expected]);
    }
    assert_not_given(
        &plan_at("x", "x", Some("x")),
        &[latitude, longitude, altitude],
    );
}

/// The arguments leave out the empty items of a list, so the values do too.
#[test]
fn a_list_is_given_without_its_empty_items() {
    let plan = plan_of(&[
        ("dc:creator", Some(list(&["a", "", "b"]))),
        ("dc:subject", Some(list(&["a", "  "]))),
        ("Iptc4xmpExt:ModelAge", Some(list(&["\0"]))),
    ]);
    assert_given(
        &plan,
        &[
            ("Iptc4xmpExt:ModelAge", None),
            ("dc:creator", values(&["a", "b"])),
            ("dc:subject", values(&["a"])),
            ("lr:hierarchicalSubject", values(&["a"])),
        ],
    );
}

/// The plan for a RAW file whose flat hierarchical list has these entries of its own.
fn plan_with_own(own: &[&str], keywords: Option<&[&str]>) -> WritePlan {
    let mut metadata = Metadata::new();
    match keywords {
        Some(keywords) => metadata.set("dc:subject", list(keywords)).unwrap(),
        None => metadata.clear("dc:subject").unwrap(),
    }
    let mut state = state(FileKind::Raw, true);
    state.xmp_present.own_hierarchical_entries =
        own.iter().map(|entry| (*entry).to_owned()).collect();
    plan(&metadata, &state, WriteSettings::default()).unwrap()
}

#[test]
fn the_hierarchys_own_entries_are_given_after_the_keywords() {
    let own = ["x", "å\nb\\", "c, d"];
    for (keywords, subject, hierarchy) in [
        (
            Some(&["b", "x"][..]),
            values(&["b", "x"]),
            &["b", "x", "å\nb\\", "c, d"][..],
        ),
        (None, None, &own),
    ] {
        assert_given(
            &plan_with_own(&own, keywords),
            &[
                ("dc:subject", subject),
                ("lr:hierarchicalSubject", values(hierarchy)),
            ],
        );
    }

    // A template writes the keywords the same way.
    let mut metadata = old_metadata();
    template::apply(&template(), &mut metadata).unwrap();
    let mut state = state(FileKind::Raw, true);
    state.xmp_present.own_hierarchical_entries = vec!["x".to_owned()];
    let plan = plan(&metadata, &state, WriteSettings::default()).unwrap();
    let changes = given(&plan);
    let hierarchy = changes
        .iter()
        .find(|change| change.property == "lr:hierarchicalSubject")
        .unwrap();
    let expected = values(&["kept", "gone", "from a template", "x"]).unwrap();
    assert_eq!(hierarchy.action, Action::SetValue(&expected));
}

/// ExifTool makes something else of these, or refuses them.
#[test]
fn a_value_that_exiftool_changes_cannot_be_given() {
    for (id, value) in [
        ("xmpRights:Marked", text("true")),
        ("xmpRights:Marked", text("Maybe")),
        ("Iptc4xmpExt:MaxAvailHeight", number(" 5")),
        ("xmp:Rating", number("3 ")),
        ("Iptc4xmpExt:ModelAge", list(&["35", "35-40"])),
        ("Iptc4xmpExt:ModelAge", list(&["35 "])),
    ] {
        let mut metadata = Metadata::new();
        metadata.set(id, value).unwrap();
        let plan = plan(
            &metadata,
            &state(FileKind::Raw, false),
            WriteSettings::default(),
        );
        let def = properties::property(id).unwrap();
        assert_not_given(&plan.unwrap(), &[(def.xmp_id, NotGivenReason::OtherKind)]);
    }
}

/// What no edit makes, since [`Metadata::set`] refuses it.
#[test]
fn a_value_that_does_not_fit_cannot_be_given() {
    for (id, value, reason) in [
        ("photoshop:City", text(""), NotGivenReason::Empty),
        ("photoshop:City", list(&["a"]), NotGivenReason::OtherKind),
        ("dc:subject", text("a"), NotGivenReason::OtherKind),
        ("dc:subject", list(&[]), NotGivenReason::Empty),
        ("dc:title", text("a"), NotGivenReason::OtherKind),
        ("dc:title", lang_alt(&[]), NotGivenReason::Empty),
        (
            "dc:title",
            lang_alt(&[("x-default", "")]),
            NotGivenReason::Empty,
        ),
        ("xmp:Rating", text("3"), NotGivenReason::OtherKind),
        ("xmp:Rating", number("x"), NotGivenReason::OtherKind),
        ("plus:DataMining", text(""), NotGivenReason::Empty),
        ("plus:DataMining", text(PLUS), NotGivenReason::Empty),
        (
            "photoshop:DateCreated",
            text("2026"),
            NotGivenReason::OtherKind,
        ),
        (
            "Iptc4xmpExt:LocationCreated",
            text("Lund"),
            NotGivenReason::OtherKind,
        ),
    ] {
        let def = properties::property(id).unwrap();
        let mut changes = SidecarChanges::new(true);
        changes.add(&XmpWrite::Property {
            def,
            et_xmp: def.et_xmp.unwrap(),
            value: Some(&value),
        });
        let not_given = NotGiven {
            property: def.xmp_id,
            reason,
        };
        let expected = SidecarChanges::CannotBeGiven(vec![not_given]);
        assert_eq!(changes, expected, "{id}, {value:?}");
    }
    let mut changes = SidecarChanges::new(true);
    changes.add(&XmpWrite::HierarchicalSubject(Some(&text("a"))));
    let not_given = NotGiven {
        property: "lr:hierarchicalSubject",
        reason: NotGivenReason::OtherKind,
    };
    assert_eq!(changes, SidecarChanges::CannotBeGiven(vec![not_given]));
}

fn given(plan: &WritePlan) -> Vec<Change<'_>> {
    match &plan.sidecar {
        SidecarChanges::Given(changes) => changes.iter().map(SidecarChange::as_change).collect(),
        other => panic!("{other:?}"),
    }
}

/// The property as it stands in the file, as it would be given.
fn found(build: &SidecarBuild, id: &str) -> Option<NewValue> {
    let mut properties = build.properties().iter();
    let property = properties.find(|property| name_of(build, property.name) == id)?;
    let one = |value: &sidecar_build::Value| match value {
        sidecar_build::Value::Text(text) => build.value(*text).unwrap().into_owned(),
        other => panic!("{id}: {other:?}"),
    };
    Some(match property.value.as_ref().unwrap() {
        sidecar_build::Value::List(list) => {
            let items = list.items.iter();
            let texts = items.map(|item| (build.language(item), one(&item.value)));
            let is_languages = list.items.iter().any(|item| item.language.is_some());
            if is_languages {
                let named = texts.map(|(language, text)| (language.unwrap().into_owned(), text));
                NewValue::Languages(named.collect())
            } else {
                NewValue::List(texts.map(|(_, text)| text).collect())
            }
        }
        value => NewValue::Text(one(value)),
    })
}

/// A sidecar that has every property a plan can give or remove.
fn full_sidecar(plans: &[(String, WritePlan)]) -> Vec<u8> {
    let named = |name: &str| {
        let mut plans = plans.iter();
        &plans.find(|(other, _)| other == name).unwrap().1
    };
    // The capture time first: "everything set" has another Date Created.
    let mut changes = given(named("everything set"));
    for name in ["capture time", "position", "rotation"] {
        for change in given(named(name)) {
            if !changes.iter().any(|old| old.property == change.property) {
                changes.push(change);
            }
        }
    }
    new_sidecar(&changes).unwrap().unwrap()
}

#[test]
fn the_engine_takes_every_plan_that_can_be_given() {
    let plans = plans();
    let full = full_sidecar(&plans);
    let old = SidecarBuild::read(&full).unwrap();
    for (name, plan) in &plans {
        let changes = given(plan);
        // Image regions are never changed by the engine, so ExifTool removes them as today.
        if changes.iter().any(|change| change.property == REGIONS) {
            let refused = Err(ChangeError::Property {
                property: REGIONS.to_owned(),
                reason: ChangeRefusal::NotWritten,
            });
            assert_eq!(old.change(&changes), refused, "{name}");
            continue;
        }
        let new = new_sidecar(&changes).unwrap();
        let is_set = changes.iter().any(|change| change.action != Action::Remove);
        assert_eq!(new.is_some(), is_set, "{name}");
        let changed = old.change(&changes).unwrap();
        for bytes in new.iter().chain([&changed]) {
            let build = SidecarBuild::read(bytes).unwrap();
            let SidecarChanges::Given(all) = &plan.sidecar else {
                panic!("{name}");
            };
            for change in all {
                assert_eq!(found(&build, change.property), change.value, "{name}");
            }
        }
    }
}

const TOOLKIT: &str = "XMP-x:XMPToolkit";
/// How far apart, in degrees or metres, two coordinates may be read: a tenth of a millimetre on the
/// ground, and a millimetre in height.
const DEGREES: f64 = 1e-9;
const METRES: f64 = 1e-3;

/// Whether ExifTool read the same from both files.
fn reads_the_same(tag: &str, ours: Option<&Json>, own: Option<&Json>) -> bool {
    let tolerance = match tag {
        "XMP-exif:GPSLatitude" | "XMP-exif:GPSLongitude" => DEGREES,
        "XMP-exif:GPSAltitude" => METRES,
        _ => return ours == own,
    };
    let number = |json: Option<&Json>| match json {
        Some(Json::Number(number)) => number.as_f64(),
        Some(Json::String(text)) => text.parse::<f64>().ok(),
        _ => None,
    };
    match (number(ours), number(own)) {
        (Some(ours), Some(own)) => (ours - own).abs() <= tolerance,
        _ => ours.is_none() && own.is_none(),
    }
}

/// Makes the plan's arguments write `file`, as RawStride does today.
fn write_with_exiftool(tool: &mut ExifTool, plan: &WritePlan, file: &std::path::Path) -> String {
    let mut args = plan.options.clone();
    args.push("-overwrite_original".to_owned());
    args.extend(plan.args.iter().cloned());
    args.push(file.to_string_lossy().into_owned());
    match tool.execute(&args) {
        Ok(answer) => answer,
        Err(error) => error.to_string(),
    }
}

/// Every tag that ExifTool does not read the same from both files.
fn differences(tool: &mut ExifTool, ours: &std::path::Path, own: &std::path::Path) -> Vec<String> {
    let mut read = |file| -> Map<String, Json> {
        let mut read = read_with_exiftool(tool, file).unwrap_or_else(|error| {
            [("no answer".to_owned(), Json::String(error))]
                .into_iter()
                .collect()
        });
        read.remove("SourceFile");
        read.remove(TOOLKIT);
        read
    };
    let (ours, own) = (read(ours), read(own));
    let mut tags: Vec<_> = ours.keys().chain(own.keys()).collect();
    tags.sort();
    tags.dedup();
    tags.into_iter()
        .filter(|tag| !reads_the_same(tag, ours.get(*tag), own.get(*tag)))
        .map(|tag| {
            let shown = |read: &Map<String, Json>| {
                read.get(tag)
                    .map_or_else(|| "not there".to_owned(), Json::to_string)
            };
            format!("{tag}: ours {}, own {}", shown(&ours), shown(&own))
        })
        .collect()
}

/// The values against the arguments, in a new sidecar and in one that has every property. Both
/// files are read by ExifTool.
#[test]
fn exiftool_reads_the_same_from_the_values_and_the_arguments() {
    let mut tool = exiftool();
    let folder = Folder::new("changes-as-values");
    let (ours, own) = (folder.0.join("ours.xmp"), folder.0.join("exiftool.xmp"));
    let mut all = plans();
    let full = full_sidecar(&all);
    all.retain(|(name, plan)| {
        // The whole table is written at once instead of property by property.
        let is_one = name.ends_with(" set") || name.ends_with(" removed");
        (!is_one || name.starts_with("everything") || !name.contains(':'))
            && !given(plan).iter().any(|change| change.property == REGIONS)
    });
    let removed: Vec<_> = table()
        .filter(|def| def.xmp_id != REGIONS)
        .map(|def| (def.xmp_id, None))
        .collect();
    all.push(("the table removed".to_owned(), plan_of(&removed)));
    let city = |city: &str| plan_of(&[("photoshop:City", Some(text(city)))]);
    let created = |day: &str| plan_of(&[("photoshop:DateCreated", Some(date(day)))]);
    for (name, plan) in [
        ("a space first", city(" a")),
        (
            "a space first in others",
            plan_of(&[
                ("dc:subject", Some(list(&["  a", "b"]))),
                ("dc:title", Some(lang_alt(&[("x-default", " a ")]))),
            ]),
        ),
        ("a line break", city("a\nb\\n\r\nc")),
        ("odd characters", city("|a| [b] \\ {c}, d")),
        ("a bracket first", city("[a]")),
        ("the equator", plan_at("0", "-0", Some("0"))),
        ("the pole", plan_at("90", "180", Some("-0.0"))),
        ("the other pole", plan_at("-90", "-180", Some("-12.5"))),
        (
            "many decimals",
            plan_at(
                "10.9999999999999998",
                "-0.0166666666666666",
                Some("8.1234567891"),
            ),
        ),
        (
            "a prefix already there",
            plan_of(&[("plus:DataMining", Some(text(&format!("{PLUS}DMI-ALLOWED"))))]),
        ),
        ("a year", created("2026")),
        ("a month", created("2026-05")),
        ("a day", created("2026-05-17")),
        ("a time without seconds", created("2026-05-17T10:20")),
        ("a time in UTC", created("2026-05-17T10:20:30.0250Z")),
        (
            "half a star",
            plan_of(&[("xmp:Rating", Some(number("2.5")))]),
        ),
        (
            "other numbers",
            plan_of(&[
                ("Iptc4xmpExt:MaxAvailHeight", Some(number("+5"))),
                ("Iptc4xmpExt:MaxAvailWidth", Some(number("007"))),
                ("Iptc4xmpExt:ModelAge", Some(list(&["+5", "007"]))),
                ("xmp:Rating", Some(number(".5"))),
            ]),
        ),
        (
            "just over the edge",
            plan_at(
                "90.00000000000000001",
                "180.00000000000000001",
                Some("0.00000000001"),
            ),
        ),
        ("other line ends", city("a\u{85}b\u{2028}c")),
        (
            "the same keyword twice",
            plan_of(&[("dc:subject", Some(list(&["a", "a"])))]),
        ),
        (
            "empty entries",
            plan_of(&[
                ("dc:creator", Some(list(&["", "a", " ", "b", ""]))),
                ("dc:subject", Some(list(&["a", "", "b", "  ", "c"]))),
            ]),
        ),
        (
            "own hierarchical entries",
            plan_with_own(&["x", "å\nb\\", "c, d"], Some(&["a", "x"])),
        ),
        (
            "own hierarchical entries alone",
            plan_with_own(&["x", "å\nb\\"], None),
        ),
    ] {
        all.push((name.to_owned(), plan));
    }

    let mut found = Vec::new();
    for (name, plan) in &all {
        let changes = given(plan);
        for (start, bytes) in [("new", None), ("full", Some(&full))] {
            let _ = std::fs::remove_file(&own);
            let changed = match bytes {
                Some(bytes) => {
                    std::fs::write(&own, bytes).unwrap();
                    let build = SidecarBuild::read(bytes).unwrap();
                    Some(build.change(&changes).unwrap())
                }
                None => new_sidecar(&changes).unwrap(),
            };
            // Only removals: there is no new sidecar to make.
            let Some(changed) = changed else {
                continue;
            };
            std::fs::write(&ours, changed).unwrap();
            let answer = write_with_exiftool(&mut tool, plan, &own);
            let is_written = answer.contains("1 image files");
            if !is_written || answer.contains("Warning") {
                found.push(format!("{name}, {start}: ExifTool answers {answer}"));
            }
            for line in differences(&mut tool, &ours, &own) {
                found.push(format!("{name}, {start}: {line}"));
            }
        }
    }
    // All that differs. ExifTool's own write takes away one space at the start of a text, and adds
    // the prefix of a PLUS code also to one that has it.
    let mut expected: Vec<_> = [
        ("a space first", "XMP-photoshop:City", "\" a\"", "\"a\""),
        (
            "a space first in others",
            "XMP-dc:Subject",
            "[\"  a\",\"b\"]",
            "[\" a\",\"b\"]",
        ),
        (
            "a space first in others",
            "XMP-dc:Title",
            "\" a \"",
            "\"a \"",
        ),
        (
            "a space first in others",
            "XMP-lr:HierarchicalSubject",
            "[\"  a\",\"b\"]",
            "[\" a\",\"b\"]",
        ),
        (
            "a prefix already there",
            "XMP-plus:DataMining",
            "\"DMI-ALLOWED\"",
            "\"http://ns.useplus.org/ldf/vocab/DMI-ALLOWED\"",
        ),
    ]
    .iter()
    .flat_map(|(name, tag, ours, own)| {
        ["new", "full"].map(|start| format!("{name}, {start}: {tag}: ours {ours}, own {own}"))
    })
    .collect();
    found.sort();
    expected.sort();
    assert_eq!(found, expected, "{}", found.join("\n"));
}
