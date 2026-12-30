//! The structures of a plan: which old entry each one comes from, what is kept, and the values.

use serde_json::{Map, Value as Json, json};

use super::tests::{
    REGIONS, Said, date, is_same, lang_alt, number, plan_after, raw_plan, said_by_arguments,
    said_by_value, table, text, whole_entry,
};
use super::*;
use crate::edit::{Edit, PositionEdit, fill_edits};
use crate::read::raw_metadata;
use crate::sidecar_build::SidecarBuild;
use crate::sidecar_build::tests::{Folder, exiftool, read_with_exiftool};
use crate::template::{self, Mode, Template, TemplateField};
use crate::value::Metadata;
use crate::variables::VariableValues;
use crate::write_plan::WritePlan;

const SHOWN: &str = "Iptc4xmpExt:LocationShown";
const ARTWORKS: &str = "Iptc4xmpExt:ArtworkOrObject";
const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
const CONTRIBUTOR: &str = "Iptc4xmpExt:Contributor";
const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
const CITY: &str = "Iptc4xmpExt:City";

fn read(sidecar: &Json) -> Metadata {
    raw_metadata(&json!({}), sidecar).metadata
}

/// An image whose sidecar has only these places in Location Created.
fn created(entries: &Json) -> Metadata {
    read(&json!({"XMP-iptcExt:LocationCreated": entries}))
}

fn entry(fields: &[(&str, Value)]) -> StructValue {
    let owned = |(id, value): &(&str, Value)| ((*id).to_owned(), value.clone());
    StructValue {
        fields: fields.iter().map(owned).collect(),
    }
}

fn city(name: &str) -> StructValue {
    entry(&[(CITY, text(name))])
}

fn numbers(from: &[Option<usize>], removed: &[usize]) -> Numbers {
    let entry = |from: &Option<usize>| EntryNumber {
        from: *from,
        fields: Vec::new(),
    };
    Numbers {
        entries: from.iter().map(entry).collect(),
        removed: removed.to_vec(),
    }
}

/// An edit of the whole list that says where the entries come from.
fn numbered(metadata: &Metadata, id: &str, entries: Vec<StructValue>, numbers: Numbers) -> Edit {
    let edit = if id == LOCATION_CREATED {
        Edit::Locations { entries }
    } else {
        whole(id, entries)
    };
    Edit::Numbered {
        edit: Box::new(edit),
        origin: ListOrigin {
            read: metadata.entries_read(id).cloned(),
            numbers: Some(numbers),
            ..ListOrigin::default()
        },
    }
}

fn whole(id: &str, entries: Vec<StructValue>) -> Edit {
    set(id, None, Value::StructList(entries))
}

fn set(id: &str, field: Option<&str>, value: Value) -> Edit {
    Edit::Set {
        property: id.to_owned(),
        field: field.map(str::to_owned),
        value,
    }
}

fn clear(id: &str, field: Option<&str>) -> Edit {
    Edit::Clear {
        property: id.to_owned(),
        field: field.map(str::to_owned),
    }
}

fn position(latitude: &str, longitude: &str) -> Edit {
    Edit::Position {
        position: Some(PositionEdit {
            latitude: latitude.to_owned(),
            longitude: longitude.to_owned(),
            altitude: None,
        }),
        keep_other: false,
    }
}

const NO_POSITION: Edit = Edit::Position {
    position: None,
    keep_other: false,
};

fn use_template(metadata: &mut Metadata, id: &str, field: &str, value: Value) {
    let field = TemplateField {
        property: id.to_owned(),
        field: Some(field.to_owned()),
        mode: Mode::Replace,
        value: Some(value),
    };
    let fields = vec![field];
    template::apply(&Template { fields }, metadata).unwrap();
}

fn change<'a>(plan: &'a WritePlan, id: &str) -> &'a SidecarChange {
    let SidecarChanges::Given(changes) = &plan.sidecar else {
        panic!("{:?}", plan.sidecar);
    };
    changes.iter().find(|change| change.property == id).unwrap()
}

/// The change of a property in one line: `0{City kept, CountryCode 'SE'} new{City 'B'} - 1`, where
/// the numbers after the dash are the removed entries. `?` stands for unknown numbers.
fn shown(plan: &WritePlan, id: &str) -> String {
    let change = change(plan, id);
    let mut line = change.value.as_ref().map_or("gone".to_owned(), shown_value);
    match &change.origin.as_ref().unwrap().numbers {
        Some(numbers) => {
            if let Some(NewValue::Structures(entries)) = &change.value {
                let from = |numbers: &Numbers| -> Vec<_> {
                    numbers.entries.iter().map(|entry| entry.from).collect()
                };
                let given: Vec<_> = entries.iter().map(|entry| entry.from).collect();
                assert_eq!(given, from(numbers));
            }
            let mut removed = numbers.removed.clone();
            removed.sort_unstable();
            for (index, number) in removed.iter().enumerate() {
                line.push_str(if index == 0 { " - " } else { " " });
                line.push_str(&number.to_string());
            }
        }
        None => line.push_str(" ?"),
    }
    line
}

fn shown_value(value: &NewValue) -> String {
    match value {
        NewValue::Text(text) => format!("'{text}'"),
        NewValue::List(items) => format!("{items:?}"),
        NewValue::Languages(texts) => format!("{texts:?}"),
        NewValue::Structure(fields) => shown_fields(fields),
        NewValue::Structures(entries) => {
            let entry = |entry: &NewEntry| {
                let from = entry.from.map_or("new".to_owned(), |from| from.to_string());
                format!("{from}{}", shown_fields(&entry.fields))
            };
            entries.iter().map(entry).collect::<Vec<_>>().join(" ")
        }
    }
}

fn shown_fields(fields: &[NewField]) -> String {
    let field = |field: &NewField| {
        let name = field.name.split(':').next_back().unwrap();
        match &field.value {
            FieldValue::Set(value @ NewValue::Structures(_)) => {
                format!("{name} [{}]", shown_value(value))
            }
            FieldValue::Set(value) => format!("{name} {}", shown_value(value)),
            FieldValue::Kept => format!("{name} kept"),
        }
    };
    format!(
        "{{{}}}",
        fields.iter().map(field).collect::<Vec<_>>().join(", ")
    )
}

fn assert_not_given(plan: &WritePlan, expected: &[(&'static str, NotGivenReason)]) {
    let expected = expected.iter().map(|(property, reason)| NotGiven {
        property,
        reason: *reason,
    });
    let SidecarChanges::CannotBeGiven { reasons, .. } = &plan.sidecar else {
        panic!("{:?}", plan.sidecar);
    };
    assert_eq!(*reasons, expected.collect::<Vec<_>>());
}

/// What ExifTool gives for the entry.
fn as_json(name: &str, entry: &StructValue) -> Json {
    let mut object = Map::new();
    let fields = properties::struct_def(name).unwrap().fields;
    for (id, value) in &entry.fields {
        let field = fields.iter().find(|field| field.xmp_id == id).unwrap();
        let tag = field.et_tag.unwrap().to_owned();
        let json = match (value, field.kind) {
            (Value::StructList(entries), ValueKind::Struct(name)) => {
                entries.iter().map(|entry| as_json(name, entry)).collect()
            }
            (Value::LangAlt(texts), _) => {
                for (language, text) in texts.entries() {
                    let tag = if language == X_DEFAULT {
                        tag.clone()
                    } else {
                        format!("{tag}-{language}")
                    };
                    object.insert(tag, json!(text));
                }
                continue;
            }
            (Value::Date(_), _) => json!("2026:05:17 10:20:30+02:00"),
            (Value::List(items), _) => json!(items),
            (Value::Text(text) | Value::Number(text), _) => json!(text),
            other => panic!("{other:?}"),
        };
        object.insert(tag, json);
    }
    Json::Object(object)
}

/// Another value than the one of [`whole_entry`], and how it is given.
fn other_value(field: &FieldDef) -> (Value, String) {
    match (field.xmp_id, field.kind, field.occurrence) {
        (GPS_LATITUDE, ..) => (number("1.5e-05"), "'0,0.0009N'".to_owned()),
        (GPS_LONGITUDE, ..) => (number("-17.5"), "'17,30.0W'".to_owned()),
        (GPS_ALTITUDE, ..) => (number("12.25"), "'1225/100'".to_owned()),
        (GPS_ALTITUDE_REF, ..) => (number("0"), "'0'".to_owned()),
        (LICENSOR_TELEPHONE_TYPE_1 | LICENSOR_TELEPHONE_TYPE_2, ..) => {
            (text("work"), format!("'{PLUS_PREFIX}work'"))
        }
        (_, ValueKind::Struct(name), Occurrence::Multi) => {
            let fields = properties::struct_def(name).unwrap().fields;
            let (value, shown) = other_value(&fields[0]);
            let tag = fields[0].xmp_id.split(':').next_back().unwrap();
            let entry = entry(&[(fields[0].xmp_id, value)]);
            (
                Value::StructList(vec![entry]),
                format!("[new{{{tag} {shown}}}]"),
            )
        }
        (_, ValueKind::Integer | ValueKind::Number, Occurrence::Single) => {
            (number("7"), "'7'".to_owned())
        }
        (_, ValueKind::Date, _) => (date("2025-04"), "'2025-04'".to_owned()),
        (_, ValueKind::LangAlt, _) => (
            lang_alt(&[("x-default", "n, |"), ("sv", "ny")]),
            r#"[("x-default", "n, |"), ("sv", "ny")]"#.to_owned(),
        ),
        (_, _, Occurrence::Multi) => (super::tests::list(&["n", "m"]), r#"["n", "m"]"#.to_owned()),
        (_, ValueKind::Struct(_) | ValueKind::Any, _) => panic!("{}", field.xmp_id),
        _ => (text("n]"), "'n]'".to_owned()),
    }
}

/// The value with each kept field as the arguments say that it was.
fn with_kept(id: &str, value: &NewValue, was: &Said) -> Said {
    let Said::Entries(was) = was else {
        panic!("{was:?}");
    };
    let fields = |fields: &[NewField], from: Option<usize>| {
        let mut said: Vec<_> = fields
            .iter()
            .map(|field| {
                let old = from.map(|from| &was[from]);
                let old = old.and_then(|old| old.iter().find(|(id, _)| *id == field.name));
                let said = match &field.value {
                    FieldValue::Kept => old.unwrap().1.clone(),
                    FieldValue::Set(value @ NewValue::Structures(_)) => {
                        let none = Said::Entries(Vec::new());
                        with_kept(&field.name, value, old.map_or(&none, |old| &old.1))
                    }
                    FieldValue::Set(value) => said_by_value(&field.name, value, false),
                };
                (field.name.clone(), said)
            })
            .collect();
        said.sort_by(|a, b| a.0.cmp(&b.0));
        said
    };
    Said::Entries(match value {
        NewValue::Structure(new) => vec![fields(new, Some(0))],
        NewValue::Structures(entries) => entries
            .iter()
            .map(|entry| fields(&entry.fields, entry.from))
            .collect(),
        other => panic!("{id}: {other:?}"),
    })
}

fn argument_for(plan: &WritePlan, id: &str) -> Said {
    let mut said = said_by_arguments(plan).into_iter();
    said.find(|(property, _)| property == id).unwrap().1
}

/// Every field of every structure of the table, in a property that the sidecar has with all fields
/// and in one it lacks.
#[test]
fn every_field_set_changed_and_removed() {
    let mut fields_tried = 0;
    let structures = table().filter(|def| def.xmp_id != REGIONS);
    for (def, name) in structures.filter_map(|def| match def.kind {
        ValueKind::Struct(name) => Some((def, name)),
        _ => None,
    }) {
        let id = def.xmp_id;
        let is_single = def.occurrence == Occurrence::Single;
        let old = whole_entry(name);
        let mut json = as_json(name, &old);
        json.as_object_mut()
            .unwrap()
            .insert("Seat".into(), json!("12"));
        if !is_single {
            json = json!([json]);
        }
        let mut sidecar = Map::new();
        sidecar.insert(def.et_xmp.unwrap().to_owned(), json);
        let with = read(&Json::Object(sidecar));
        let without = read(&json!({}));
        let was = {
            let value = if is_single {
                Value::Struct(old.clone())
            } else {
                Value::StructList(vec![old.clone()])
            };
            let mut metadata = Metadata::new();
            metadata.set(id, value).unwrap();
            let plan = raw_plan(&metadata);
            let value = change(&plan, id).value.as_ref().unwrap();
            let value = said_by_value(id, value, false);
            assert!(is_same(id, &argument_for(&plan, id), &value));
            value
        };
        let edit = |metadata: &Metadata, entry: StructValue, from: Option<usize>| {
            if is_single {
                set(id, None, Value::Struct(entry))
            } else {
                let numbers = numbers(&[from], &[]);
                Edit::Numbered {
                    edit: Box::new(whole(id, vec![entry])),
                    origin: ListOrigin {
                        read: metadata.entries_read(id).cloned(),
                        numbers: Some(numbers),
                        ..ListOrigin::default()
                    },
                }
            }
        };
        let tag = |field: &FieldDef| field.xmp_id.split(':').next_back().unwrap();
        let fields = properties::struct_def(name).unwrap().fields;
        for (index, field) in fields.iter().enumerate() {
            fields_tried += 1;
            let what = format!("{id} {}", field.xmp_id);
            let check = |plan: &WritePlan, expected: &str| {
                assert_eq!(shown(plan, id), expected, "{what}");
                let value = with_kept(id, change(plan, id).value.as_ref().unwrap(), &was);
                let argument = argument_for(plan, id);
                assert!(is_same(id, &argument, &value), "{argument:?} {value:?}");
            };
            let kept = |without: Option<&str>| {
                let line = |(at, field): (usize, &FieldDef)| match without {
                    _ if at != index => Some(format!("{} kept", tag(field))),
                    Some(value) => Some(format!("{} {value}", tag(field))),
                    None => None,
                };
                let lines: Vec<_> = fields.iter().enumerate().filter_map(line).collect();
                format!(
                    "{}{{{}}}",
                    if is_single { "" } else { "0" },
                    lines.join(", ")
                )
            };
            let (value, given) = other_value(field);

            // Set where the property is not there.
            let new = entry(&[(field.xmp_id, value.clone())]);
            let mut metadata = without.clone();
            let plan = plan_after(&mut metadata, &[edit(&without, new, None)]);
            let start = if is_single { "" } else { "new" };
            check(&plan, &format!("{start}{{{} {given}}}", tag(field)));

            // Changed.
            let mut changed = old.clone();
            changed.fields[index].1 = value;
            let mut metadata = with.clone();
            let plan = plan_after(&mut metadata, &[edit(&with, changed, Some(0))]);
            check(&plan, &kept(Some(&given)));

            // Removed. The position is not taken out of a place this way in Location Created.
            let mut removed = old.clone();
            removed.fields.remove(index);
            let mut metadata = with.clone();
            let plan = plan_after(&mut metadata, &[edit(&with, removed, Some(0))]);
            check(&plan, &kept(None));
        }
    }
    assert!(fields_tried > 90, "{fields_tried}");
}

fn two_places() -> Metadata {
    created(&json!([
        {"City": "A", "CountryCode": "SE", "Seat": "1"},
        {"City": "B", "Sublocation": "b", "Seat": "2"}
    ]))
}

#[test]
fn a_place_is_removed_and_another_added_in_the_same_edit() {
    let mut metadata = two_places();
    let b = entry(&[(CITY, text("B")), ("Iptc4xmpExt:Sublocation", text("new"))]);
    let numbers = numbers(&[Some(1), None], &[0]);
    let edit = numbered(&metadata, LOCATION_CREATED, vec![b, city("C")], numbers);
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(
        shown(&plan, LOCATION_CREATED),
        "1{Sublocation 'new', City kept} new{City 'C'} - 0"
    );
    let read = change(&plan, LOCATION_CREATED).origin.as_ref().unwrap();
    let read = &read.read.as_ref().unwrap().entries;
    assert_eq!(read[1].unknown, [("Seat".to_owned(), json!("2"))]);
}

#[test]
fn two_places_with_the_same_content_and_another_order() {
    let same = json!([{"City": "A", "Seat": "1"}, {"City": "A", "Seat": "2"}, {"City": "C"}]);
    for (order, expected) in [
        ([1, 0, 2], "1{City kept} 0{City kept} 2{City kept}"),
        ([2, 0, 1], "2{City kept} 0{City kept} 1{City kept}"),
    ] {
        let sidecar = json!({"XMP-iptcExt:LocationShown": same});
        let mut metadata = read(&sidecar);
        let mut entries: Vec<_> = order.map(|at| city(["A", "A", "C"][at])).into();
        // Something else is changed too, so that the list is not as it was.
        entries.push(city("D"));
        let from = [Some(order[0]), Some(order[1]), Some(order[2]), None];
        let edit = numbered(&metadata, SHOWN, entries, numbers(&from, &[]));
        let plan = plan_after(&mut metadata, &[edit]);
        assert_eq!(shown(&plan, SHOWN), format!("{expected} new{{City 'D'}}"));
    }
    // One of the two is removed: which one is known.
    let mut metadata = read(&json!({"XMP-iptcExt:LocationShown": same}));
    let numbers = numbers(&[Some(1), Some(2)], &[0]);
    let edit = numbered(&metadata, SHOWN, vec![city("A"), city("C")], numbers);
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(shown(&plan, SHOWN), "1{City kept} 2{City kept} - 0");
}

#[test]
fn a_position_changes_the_first_place_that_is_there() {
    let mut metadata = two_places();
    let plan = plan_after(&mut metadata, &[position("59.5", "18")]);
    assert_eq!(
        shown(&plan, LOCATION_CREATED),
        "0{City kept, CountryCode kept, GPSLongitude '18,0.0E', GPSLatitude '59,30.0N'} \
         1{Sublocation kept, City kept}"
    );
    // The arguments are those of a plan that knows nothing of numbers.
    let entries = metadata.get(LOCATION_CREATED).unwrap().value.clone();
    let mut other = Metadata::new();
    other.set(LOCATION_CREATED, entries).unwrap();
    let is_places = |arg: &&String| arg.contains("LocationCreated");
    let args =
        |plan: &WritePlan| -> Vec<String> { plan.args.iter().filter(is_places).cloned().collect() };
    assert_eq!(args(&plan), args(&raw_plan(&other)));
}

const ONLY_POSITION: &str = "59.5";

/// The first place has only a position, and a detail that RawStride does not know.
fn position_first() -> Metadata {
    created(&json!([
        {"GPSLatitude": ONLY_POSITION, "GPSLongitude": "18", "Seat": "1"},
        {"City": "B", "Seat": "2"}
    ]))
}

#[test]
fn a_first_place_with_only_a_position() {
    // Another position.
    let mut metadata = position_first();
    let plan = plan_after(&mut metadata, &[position("1", "18")]);
    let expected = "0{GPSLongitude kept, GPSLatitude '1,0.0N'} 1{City kept}";
    assert_eq!(shown(&plan, LOCATION_CREATED), expected);

    // Its position alone is removed: it is kept for what RawStride does not know.
    let mut metadata = position_first();
    let plan = plan_after(&mut metadata, &[NO_POSITION]);
    assert_eq!(shown(&plan, LOCATION_CREATED), "0{} 1{City kept}");

    // The other place is removed; the position stays where it was.
    let mut metadata = position_first();
    let edit = numbered(&metadata, LOCATION_CREATED, vec![], numbers(&[], &[1]));
    let plan = plan_after(&mut metadata, &[edit]);
    let expected = "0{GPSLongitude kept, GPSLatitude kept} - 1";
    assert_eq!(shown(&plan, LOCATION_CREATED), expected);

    // The other place is changed: ExifTool's arguments put the position there, without its number.
    let mut metadata = position_first();
    let edits = [numbered(
        &metadata,
        LOCATION_CREATED,
        vec![city("C")],
        numbers(&[Some(1)], &[]),
    )];
    let plan = plan_after(&mut metadata, &edits);
    assert_eq!(
        shown(&plan, LOCATION_CREATED),
        "0{} 1{City 'C', GPSLongitude '18,0.0E', GPSLatitude '59,30.0N'}"
    );

    // Without anything unknown nothing of the first place is left to keep.
    let mut metadata = created(&json!([
        {"GPSLatitude": ONLY_POSITION, "GPSLongitude": "18"}, {"City": "B"}
    ]));
    let plan = plan_after(&mut metadata, &[NO_POSITION]);
    assert_eq!(shown(&plan, LOCATION_CREATED), "1{City kept}");

    // It is the only place.
    let only = json!([{"GPSLatitude": ONLY_POSITION, "GPSLongitude": "18", "Seat": "1"}]);
    let mut metadata = created(&only);
    let plan = plan_after(&mut metadata, &[NO_POSITION]);
    assert_eq!(shown(&plan, LOCATION_CREATED), "0{}");
    assert!(
        plan.args
            .contains(&"-XMP-iptcExt:LocationCreated=".to_owned())
    );
}

#[test]
fn a_position_from_gps_is_new_in_the_first_place() {
    // The sidecar's own GPS, and another position in the place.
    for place in [
        json!({"City": "A", "Seat": "1"}),
        json!({"City": "A", "GPSLatitude": "1", "GPSLongitude": "2"}),
    ] {
        let mut metadata = read(&json!({
            "XMP-exif:GPSLatitude": "59.5",
            "XMP-exif:GPSLongitude": "18",
            "XMP-iptcExt:LocationCreated": [place, {"City": "B"}],
        }));
        use_template(
            &mut metadata,
            LOCATION_CREATED,
            "Iptc4xmpExt:CountryCode",
            text("SE"),
        );
        assert_eq!(
            shown(&raw_plan(&metadata), LOCATION_CREATED),
            "0{City kept, CountryCode 'SE', GPSLongitude '18,0.0E', GPSLatitude '59,30.0N'} \
             1{City kept}"
        );
        // What was read is the sidecar's own.
        let read = &metadata.entries_read(LOCATION_CREATED).unwrap().entries[0];
        assert_ne!(read.field(GPS_LATITUDE), Some(&number("59.5")));
    }
    // A first place in which RawStride knows nothing gets the position.
    let mut metadata = read(&json!({
        "XMP-exif:GPSLatitude": "59.5",
        "XMP-exif:GPSLongitude": "18",
        "XMP-iptcExt:LocationCreated": [{"Seat": "1"}],
    }));
    use_template(&mut metadata, LOCATION_CREATED, CITY, text("A"));
    assert_eq!(
        shown(&raw_plan(&metadata), LOCATION_CREATED),
        "0{City 'A', GPSLongitude '18,0.0E', GPSLatitude '59,30.0N'}"
    );
}

#[test]
fn a_position_from_the_camera_is_not_given() {
    let camera = json!({"GPS:GPSLatitude": 59.5, "GPS:GPSLongitude": 18});
    let sidecar = json!({"XMP-iptcExt:LocationCreated": [{"City": "A", "Seat": "1"}]});
    let mut metadata = raw_metadata(&camera, &sidecar).metadata;
    use_template(
        &mut metadata,
        LOCATION_CREATED,
        "Iptc4xmpExt:CountryCode",
        text("SE"),
    );
    let plan = raw_plan(&metadata);
    let expected = "0{City kept, CountryCode 'SE'}";
    assert_eq!(shown(&plan, LOCATION_CREATED), expected);
    // No sidecar at all.
    let mut metadata = raw_metadata(&camera, &Json::Null).metadata;
    assert_eq!(metadata.entries_read(LOCATION_CREATED), None);
    let edit = Edit::Locations {
        entries: vec![city("A")],
    };
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(shown(&plan, LOCATION_CREATED), "new{City 'A'}");
    let origin = change(&plan, LOCATION_CREATED).origin.clone().unwrap();
    assert_eq!(origin.read, None);
}

#[test]
fn a_sidecar_without_the_property_gives_new_entries() {
    let mut metadata = read(&json!({"XMP-photoshop:City": "x"}));
    let plan = plan_after(&mut metadata, &[whole(SHOWN, vec![city("A"), city("B")])]);
    assert_eq!(shown(&plan, SHOWN), "new{City 'A'} new{City 'B'}");
    let mut metadata = read(&json!({}));
    let plan = plan_after(&mut metadata, &[position("-1", "0")]);
    assert_eq!(
        shown(&plan, LOCATION_CREATED),
        "new{GPSLongitude '0,0.0E', GPSLatitude '1,0.0S'}"
    );
}

#[test]
fn a_whole_list_without_numbers_says_nothing() {
    let mut metadata = two_places();
    let edit = whole(LOCATION_CREATED, vec![city("A"), city("C")]);
    let plan = plan_after(&mut metadata, std::slice::from_ref(&edit));
    assert_eq!(
        shown(&plan, LOCATION_CREATED),
        "new{City 'A'} new{City 'C'} ?"
    );
    let origin = change(&plan, LOCATION_CREATED).origin.clone().unwrap();
    assert_eq!(origin.read.unwrap().entries.len(), 2);

    // Neither do numbers that cannot be right.
    for (from, removed) in [
        (vec![Some(0)], vec![1]),
        (vec![Some(0), Some(0)], vec![1]),
        (vec![Some(0), Some(2)], vec![1]),
        (vec![Some(0), Some(1)], vec![1]),
        (vec![Some(0), None], vec![]),
        (vec![Some(0), None], vec![2]),
    ] {
        let mut metadata = two_places();
        let edit = Edit::Numbered {
            edit: Box::new(edit.clone()),
            origin: ListOrigin {
                read: metadata.entries_read(LOCATION_CREATED).cloned(),
                numbers: Some(numbers(&from, &removed)),
                ..ListOrigin::default()
            },
        };
        let plan = plan_after(&mut metadata, &[edit]);
        assert!(shown(&plan, LOCATION_CREATED).ends_with(" ?"), "{from:?}");
    }
    // Only a whole list of structures can have numbers.
    let mut metadata = two_places();
    for edit in [set("photoshop:City", None, text("A")), NO_POSITION] {
        let edit = Edit::Numbered {
            edit: Box::new(edit),
            origin: ListOrigin::default(),
        };
        assert!(crate::edit::apply_edits(&mut metadata, &[edit]).is_err());
    }
}

/// Empty and unreadable fields of the entry whose title is changed are kept, not given.
#[test]
fn empty_and_unreadable_fields_are_kept() {
    let sidecar = json!({"XMP-iptcExt:ArtworkOrObject": [
        {"AODateCreated": "yesterday", "AOTitle": "T", "AOTitle-sv": "Å", "AOSource": "",
         "AOCreator": ["a", "", "b"]},
        {"AODateCreated": "", "AOTitle": "U"}
    ]});
    let mut metadata = read(&sidecar);
    let Value::StructList(mut entries) = metadata.get(ARTWORKS).unwrap().value.clone() else {
        panic!();
    };
    let title = |value| ("Iptc4xmpExt:AOTitle".to_owned(), value);
    for field in &mut entries[0].fields {
        if field.0 == "Iptc4xmpExt:AOTitle" {
            // One language of two: the whole text is new.
            *field = title(lang_alt(&[("x-default", "T"), ("sv", "Ö")]));
        }
    }
    let edit = numbered(
        &metadata,
        ARTWORKS,
        entries,
        numbers(&[Some(0), Some(1)], &[]),
    );
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(
        shown(&plan, ARTWORKS),
        "0{AOCreator kept, AODateCreated kept, AOSource kept, \
         AOTitle [(\"x-default\", \"T\"), (\"sv\", \"Ö\")]} 1{AODateCreated kept, AOTitle kept}"
    );

    let contact = json!({"XMP-iptcCore:CreatorContactInfo":
        {"CiAdrCity": "Lund", "CiAdrExtadr": "", "Room": "12"}});
    let field = |name| format!("Iptc4xmpCore:{name}");
    let city = field("CiAdrCity");
    let address = field("CiAdrExtadr");
    for (edit, expected) in [
        (
            set(CONTACT, Some(&city), text("Umeå")),
            "{CiAdrExtadr kept, CiAdrCity 'Umeå'}",
        ),
        (
            set(CONTACT, Some(&address), text("Road 1")),
            "{CiAdrExtadr 'Road 1', CiAdrCity kept}",
        ),
        // The user removes the empty one.
        (clear(CONTACT, Some(&address)), "{CiAdrCity kept}"),
        // All its texts are emptied.
        (clear(CONTACT, Some(&city)), "gone - 0"),
        (clear(CONTACT, None), "gone - 0"),
    ] {
        let mut metadata = read(&contact);
        let plan = plan_after(&mut metadata, std::slice::from_ref(&edit));
        assert_eq!(shown(&plan, CONTACT), expected, "{edit:?}");
    }
    // A template's field does the same.
    let mut metadata = read(&contact);
    use_template(&mut metadata, CONTACT, &city, text("Umeå"));
    assert_eq!(
        shown(&raw_plan(&metadata), CONTACT),
        "{CiAdrExtadr kept, CiAdrCity 'Umeå'}"
    );
}

#[test]
fn an_entry_that_shows_nothing_is_kept_before_the_one_that_followed() {
    let places = json!([
        {"Seat": "0"}, {"Seat": "1"}, {"City": "A"}, {"City": "", "Seat": "3"}, {"City": "B"},
        {"Seat": "5"}
    ]);
    // The user sees A and B, removes A and puts a new one first.
    let sidecar = json!({"XMP-iptcExt:LocationShown": places});
    let mut metadata = read(&sidecar);
    let edit = numbered(
        &metadata,
        SHOWN,
        vec![city("N"), city("B")],
        numbers(&[None, Some(4)], &[2]),
    );
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(
        shown(&plan, SHOWN),
        "new{City 'N'} 0{} 1{} 3{City kept} 4{City kept} 5{} - 2"
    );
    // Both are removed. Those that the user did not see are not.
    let mut metadata = read(&sidecar);
    let edit = numbered(&metadata, SHOWN, vec![], numbers(&[], &[2, 4]));
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(shown(&plan, SHOWN), "0{} 1{} 3{City kept} 5{} - 2 4");
    // The whole property is removed.
    let mut metadata = read(&sidecar);
    let plan = plan_after(&mut metadata, &[clear(SHOWN, None)]);
    assert_eq!(shown(&plan, SHOWN), "gone - 0 1 2 3 4 5");
}

#[test]
fn an_emptied_entry_counts_as_removed() {
    let mut metadata = two_places();
    let blank = entry(&[(CITY, text(" ")), ("Iptc4xmpExt:CountryCode", text(""))]);
    let edit = numbered(
        &metadata,
        LOCATION_CREATED,
        vec![blank, city("C")],
        numbers(&[Some(0), Some(1)], &[]),
    );
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(shown(&plan, LOCATION_CREATED), "1{City 'C'} - 0");

    // The variables leave nothing in the first and an item less in the second.
    let sidecar = json!({"XMP-iptcExt:ArtworkOrObject": [
        {"AOTitle": "T", "Seat": "1"}, {"AOCreator": ["a", "", "b"], "AOSource": "s"}
    ]});
    let mut metadata = read(&sidecar);
    let title = entry(&[("Iptc4xmpExt:AOTitle", lang_alt(&[("x-default", "{make}")]))]);
    let creators = super::tests::list(&["a", "", "b"]);
    let source = |source| {
        entry(&[
            ("Iptc4xmpExt:AOCreator", creators.clone()),
            ("Iptc4xmpExt:AOSource", text(source)),
        ])
    };
    let edit = numbered(
        &metadata,
        ARTWORKS,
        vec![title, source("{{s}}")],
        numbers(&[Some(0), Some(1)], &[]),
    );
    let edits = fill_edits(&[edit], &VariableValues::default()).unwrap();
    let plan = plan_after(&mut metadata, &edits);
    assert_eq!(
        shown(&plan, ARTWORKS),
        "1{AOCreator kept, AOSource '{s}'} - 0"
    );
}

#[test]
fn a_persons_own_lists() {
    let sidecar = json!({"XMP-iptcExt:PersonInImageWDetails": [{
        "PersonName": "P",
        "PersonCharacteristic": [
            {"Odd": "q"}, {"CvId": "a", "Odd": "r"}, {"CvId": "b", "CvTermName": ""}
        ],
    }]});
    let characteristics = "Iptc4xmpExt:PersonCharacteristic";
    let term = |id| entry(&[("Iptc4xmpExt:CvId", text(id))]);
    let person = |name, terms: Vec<StructValue>| {
        entry(&[
            (characteristics, Value::StructList(terms)),
            ("Iptc4xmpExt:PersonName", lang_alt(&[("x-default", name)])),
        ])
    };
    let origin = |numbers| Numbers {
        entries: vec![EntryNumber {
            from: Some(0),
            fields: vec![(characteristics.to_owned(), FieldOrigin::List(numbers))],
        }],
        removed: Vec::new(),
    };
    let given = |entry, numbers| {
        let mut metadata = read(&sidecar);
        let edit = numbered(&metadata, PERSONS, vec![entry], numbers);
        let edits = fill_edits(&[edit], &VariableValues::default()).unwrap();
        shown(&plan_after(&mut metadata, &edits), PERSONS)
    };
    let mut metadata = read(&sidecar);
    let read_entry = metadata.entries_read(PERSONS).unwrap().entries[0].clone();
    assert_eq!(read_entry.list(characteristics).len(), 3);

    // Only the name is changed.
    let mut same = read_entry.value.clone();
    same.fields.retain(|(id, _)| id == characteristics);
    same.fields.extend(person("Q", vec![]).fields.pop());
    let expected = "0{PersonName [(\"x-default\", \"Q\")], PersonCharacteristic kept}";
    assert_eq!(given(same, numbers(&[Some(0)], &[])), expected);

    // One is removed, one changed and one added.
    assert_eq!(
        given(
            person("P", vec![term("c"), term("{make}"), term("b2")]),
            origin(numbers(&[None, Some(1), Some(2)], &[]))
        ),
        "0{PersonName kept, \
         PersonCharacteristic [new{CvId 'c'} 0{} 2{CvId 'b2', CvTermName kept}]}"
    );
    // Nothing is said of the inner list.
    assert_eq!(
        given(person("P", vec![term("c")]), numbers(&[Some(0)], &[])),
        "0{PersonName kept, PersonCharacteristic [new{CvId 'c'}]}"
    );
    let mut metadata_numbers = |inner: Option<Numbers>| {
        let fields = inner.map(|inner| (characteristics.to_owned(), FieldOrigin::List(inner)));
        let numbers = Numbers {
            entries: vec![EntryNumber {
                from: Some(0),
                fields: fields.into_iter().collect(),
            }],
            removed: Vec::new(),
        };
        let entries = vec![person("P", vec![term("c")])];
        let edit = numbered(&metadata, PERSONS, entries, numbers);
        let plan = plan_after(&mut metadata, &[edit]);
        let origin = change(&plan, PERSONS).origin.clone().unwrap();
        origin.numbers.unwrap().entries[0].fields.clone()
    };
    assert_eq!(metadata_numbers(None), []);
    let inner = numbers(&[None], &[1, 2]);
    let settled = numbers(&[None, Some(0)], &[1, 2]);
    assert_eq!(
        metadata_numbers(Some(inner)),
        [(characteristics.to_owned(), FieldOrigin::List(settled))]
    );
}

/// A place inside an artwork is a detail that RawStride does not know.
#[test]
fn a_place_inside_an_artwork_is_told() {
    let place = json!([{"City": "In", "Seat": "1"}]);
    let metadata = read(&json!({"XMP-iptcExt:ArtworkOrObject":
        [{"AOTitle": "T", "LocationCreated": place}]}));
    let read = &metadata.entries_read(ARTWORKS).unwrap().entries[0];
    assert_eq!(read.unknown, [("LocationCreated".to_owned(), place)]);
    assert!(metadata.get(LOCATION_CREATED).is_none());
}

#[test]
fn a_contributor_from_exif_is_a_new_entry() {
    let exif = json!({"IFD0:ImageEditor": "Ed", "ExifIFD:ImageEditor": "Ed"});
    for sidecar in [json!({}), json!({"XMP-iptcExt:Contributor": ["", ""]})] {
        let mut metadata = raw_metadata(&exif, &sidecar).metadata;
        let Some(stored) = metadata.get(CONTRIBUTOR) else {
            panic!("no Contributor");
        };
        let Value::StructList(mut entries) = stored.value.clone() else {
            panic!();
        };
        assert_eq!(
            metadata.list_origin(CONTRIBUTOR).numbers,
            Some(Numbers::all_new(1))
        );
        entries.push(entry(&[(
            "Iptc4xmpExt:Name",
            lang_alt(&[("x-default", "N")]),
        )]));
        let edit = numbered(&metadata, CONTRIBUTOR, entries, numbers(&[None, None], &[]));
        let plan = plan_after(&mut metadata, &[edit]);
        let line = shown(&plan, CONTRIBUTOR);
        assert!(
            line.starts_with("new{") && line.contains("\"Ed\""),
            "{line}"
        );
        assert!(
            line.contains(" new{Name [(\"x-default\", \"N\")]}"),
            "{line}"
        );
        assert!(!line.contains("kept"), "{line}");
    }
}

#[test]
fn a_refused_property_is_given_only_when_it_is_removed() {
    // ExifTool gives an entry without anything in it as a text.
    let refused = json!([{"City": "A", "Seat": "1"}, ""]);
    let read_place = created(&refused);
    assert!(read_place.get(LOCATION_CREATED).is_none());
    let places = read_place.entries_read(LOCATION_CREATED).unwrap();
    assert!(places.is_refused);
    assert_eq!(places.entries.len(), 2);
    assert_eq!(places.entries[0].value, city("A"));

    let reason = [(LOCATION_CREATED, NotGivenReason::Refused)];
    for edit in [
        whole(LOCATION_CREATED, vec![city("B")]),
        Edit::Locations {
            entries: vec![city("B")],
        },
        numbered(
            &read_place,
            LOCATION_CREATED,
            vec![city("B")],
            numbers(&[None], &[]),
        ),
    ] {
        let mut metadata = read_place.clone();
        assert_not_given(&plan_after(&mut metadata, &[edit]), &reason);
        let plan = plan_after(&mut metadata, &[clear(LOCATION_CREATED, None)]);
        assert_eq!(shown(&plan, LOCATION_CREATED), "gone");
    }
    // Another way to be refused, and a position.
    let mut metadata = created(&json!([{"City": ["A", "B"]}]));
    assert_not_given(&plan_after(&mut metadata, &[position("1", "2")]), &reason);
}

#[test]
fn values_inside_a_structure_that_cannot_be_given() {
    let latitude = |value| entry(&[(GPS_LATITUDE, number(value))]);
    for (id, value, reason) in [
        (SHOWN, city(""), NotGivenReason::Empty),
        (SHOWN, entry(&[]), NotGivenReason::Empty),
        (SHOWN, latitude("91"), NotGivenReason::Position),
        (SHOWN, latitude("9e+300"), NotGivenReason::Position),
        (
            SHOWN,
            entry(&[(GPS_ALTITUDE, number("-5"))]),
            NotGivenReason::Position,
        ),
        (
            SHOWN,
            entry(&[(GPS_ALTITUDE_REF, number("2"))]),
            NotGivenReason::Position,
        ),
        (
            "plus:Licensor",
            entry(&[(LICENSOR_TELEPHONE_TYPE_1, text("boat"))]),
            NotGivenReason::OtherKind,
        ),
        (
            ARTWORKS,
            entry(&[(
                "Iptc4xmpExt:AOTitle",
                lang_alt(&[("x-default", "a"), ("sv", "")]),
            )]),
            NotGivenReason::Empty,
        ),
        (
            ARTWORKS,
            entry(&[("Iptc4xmpExt:AOCreator", super::tests::list(&["", " "]))]),
            NotGivenReason::EmptyItem,
        ),
    ] {
        let mut metadata = Metadata::new();
        // Beside an entry that can be given, since a list without content is not set.
        let good = if id == SHOWN {
            city("A")
        } else if id == ARTWORKS {
            entry(&[("Iptc4xmpExt:AOSource", text("s"))])
        } else {
            entry(&[("plus:LicensorCity", text("A"))])
        };
        let list = Value::StructList(vec![good, value.clone()]);
        metadata.set(id, list).unwrap();
        assert_not_given(&raw_plan(&metadata), &[(id, reason)]);
    }
}

#[test]
fn exponents_are_written_out() {
    for (given, expected) in [
        ("5e-05", "0.00005"),
        ("-1.25e-3", "-0.00125"),
        ("1.5E1", "15"),
        ("1.25e+1", "12.5"),
        ("12.5e-1", "1.25"),
        ("1e0", "1"),
        ("59.5", "59.5"),
    ] {
        let found = without_exponent(given).unwrap();
        assert_eq!(
            found.trim_start_matches('0'),
            expected.trim_start_matches('0'),
            "{given}"
        );
        assert_eq!(found.parse::<f64>(), given.parse::<f64>());
    }
    for wrong in [
        "e5",
        ".e1",
        "1e",
        "1e401",
        "1e99999999999",
        "1e-401",
        "1x2e1",
        "1ee1",
    ] {
        assert!(without_exponent(wrong).is_err(), "{wrong}");
    }
}

/// The engine and the plan count alike, and the unknown details go with their entries.
#[test]
fn the_engine_keeps_the_details_of_the_numbered_entries() {
    let place = |city: &str, seat: &str| {
        format!("<rdf:li rdf:parseType='Resource'>{city}<z:Seat>{seat}</z:Seat></rdf:li>")
    };
    let places = [
        place("<Iptc4xmpExt:City>A</Iptc4xmpExt:City>", "0"),
        place("", "1"),
        place("<Iptc4xmpExt:City>B</Iptc4xmpExt:City>", "2"),
    ];
    let sidecar = format!(
        "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
         <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
         <rdf:Description rdf:about='' xmlns:z='http://example.com/z/' \
         xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/'>\
         <Iptc4xmpExt:LocationShown><rdf:Bag>{}</rdf:Bag></Iptc4xmpExt:LocationShown>\
         </rdf:Description></rdf:RDF></x:xmpmeta>",
        places.concat()
    );
    let mut tool = exiftool();
    let folder = Folder::new("numbered-entries");
    let file = folder.0.join("image.xmp");
    std::fs::write(&file, &sidecar).unwrap();
    let json = read_with_exiftool(&mut tool, &file).unwrap();
    let mut metadata = read(&Json::Object(json));
    let from = numbers(&[Some(2), None], &[0]);
    let edit = numbered(&metadata, SHOWN, vec![city("B"), city("C")], from);
    let plan = plan_after(&mut metadata, &[edit]);
    assert_eq!(shown(&plan, SHOWN), "1{} 2{City kept} new{City 'C'} - 0");
    let build = SidecarBuild::read(sidecar.as_bytes()).unwrap();
    let changed = build.change(&[change(&plan, SHOWN).as_change()]).unwrap();
    std::fs::write(&file, changed).unwrap();
    let json = read_with_exiftool(&mut tool, &file).unwrap();
    assert_eq!(
        json["XMP-iptcExt:LocationShown"],
        json!([{"Seat": "1"}, {"City": "B", "Seat": "2"}, {"City": "C"}])
    );
}

/// Small made-up random numbers, the same in every run.
struct Dice(u64);

impl Dice {
    fn below(&mut self, count: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963);
        usize::try_from(self.0 >> 33).unwrap() % count
    }
}

const PLACE: &str = "Iptc4xmpExt:Sublocation";
const STATE: &str = "Iptc4xmpExt:ProvinceState";

/// Over many lists, every way to change them. Each old place with a text has a Sublocation of its
/// own (`s3`), which no edit changes, so the test sees in the result which old place it was.
#[test]
fn numbers_and_kept_fields_follow_every_way_to_change_a_list() {
    let mut dice = Dice(1);
    let mut seen = [0_usize; 5];
    for round in 0..4000 {
        // The sidecar's list.
        let count = dice.below(5);
        let mut texts = Vec::new();
        let old: Vec<Json> = (0..count)
            .map(|at| {
                let mut place = json!({"Seat": at.to_string()});
                let has_texts = dice.below(4) > 0;
                texts.push(has_texts);
                if has_texts {
                    place["Sublocation"] = json!(format!("s{at}"));
                    if dice.below(2) == 0 {
                        // Often the same in several places.
                        place["City"] = json!(["A", "B"][dice.below(2)]);
                    }
                    if dice.below(3) == 0 {
                        place["ProvinceState"] = json!("");
                    }
                }
                if at == 0 && dice.below(3) == 0 {
                    place["GPSLatitude"] = json!("1.5");
                    place["GPSLongitude"] = json!("2.5");
                }
                place
            })
            .collect();
        let mut metadata = if count == 0 {
            read(&json!({}))
        } else {
            created(&Json::Array(old))
        };
        let olds = metadata
            .entries_read(LOCATION_CREATED)
            .map_or(Vec::new(), |read| read.entries.clone());

        // The user's edits.
        let mut removed: Vec<usize> = Vec::new();
        if dice.below(3) > 0 {
            let mut entries = Vec::new();
            let mut from = Vec::new();
            for (at, old) in olds.iter().enumerate().filter(|(at, _)| texts[*at]) {
                let mut value = old.value.clone();
                match dice.below(5) {
                    0 => {
                        removed.push(at);
                        continue;
                    }
                    1 => {
                        value.fields.retain(|(id, _)| id != CITY);
                        value
                            .fields
                            .push((CITY.to_owned(), text(&format!("c{round}"))));
                    }
                    2 => value.fields.retain(|(id, _)| id != CITY),
                    // Emptied.
                    3 if dice.below(3) == 0 => {
                        value.fields = city("").fields;
                        removed.push(at);
                    }
                    _ => {}
                }
                let place = dice.below(entries.len() + 1);
                entries.insert(place, value);
                from.insert(place, Some(at));
            }
            for new in 0..dice.below(3) {
                let place = dice.below(entries.len() + 1);
                let sublocation = text(&format!("new{new}"));
                entries.insert(place, entry(&[(PLACE, sublocation)]));
                from.insert(place, None);
            }
            let gone: Vec<_> = {
                let is_there = |at: &usize| !from.contains(&Some(*at));
                removed.iter().copied().filter(is_there).collect()
            };
            let numbers = numbers(&from, &gone);
            let edit = numbered(&metadata, LOCATION_CREATED, entries, numbers);
            let edits = if dice.below(2) == 0 {
                fill_edits(&[edit], &VariableValues::default()).unwrap()
            } else {
                vec![edit]
            };
            crate::edit::apply_edits(&mut metadata, &edits).unwrap();
            seen[0] += 1;
        }
        if dice.below(3) == 0 {
            use_template(&mut metadata, LOCATION_CREATED, STATE, text("T"));
            seen[1] += 1;
        }
        match dice.below(4) {
            0 => {
                crate::edit::apply_edits(&mut metadata, &[position("3", "4")]).unwrap();
                seen[2] += 1;
            }
            1 => {
                crate::edit::apply_edits(&mut metadata, &[NO_POSITION]).unwrap();
                seen[3] += 1;
            }
            _ => {}
        }
        if dice.below(12) == 0 {
            metadata.clear(LOCATION_CREATED).unwrap();
            removed = (0..olds.len()).collect();
            seen[4] += 1;
        }

        let plan = raw_plan(&metadata);
        let SidecarChanges::Given(changes) = &plan.sidecar else {
            panic!("{round}: {:?}", plan.sidecar);
        };
        let Some(change) = changes.iter().find(|c| c.property == LOCATION_CREATED) else {
            continue;
        };
        let what = format!("{round}: {} from {olds:?}", shown(&plan, LOCATION_CREATED));
        let given = change.origin.as_ref().unwrap().numbers.as_ref();
        let given = given.unwrap_or_else(|| panic!("{what}"));
        let entries = match &change.value {
            Some(NewValue::Structures(entries)) => &entries[..],
            None => &[],
            other => panic!("{other:?}"),
        };
        let mut gone = given.removed.clone();
        gone.sort_unstable();
        removed.sort_unstable();
        assert_eq!(gone, removed, "{what}");

        let shown_now = metadata.get(LOCATION_CREATED).map(|stored| &stored.value);
        let mut values = entries_in(shown_now).iter();
        for (index, new) in entries.iter().enumerate() {
            let old = new.from.map(|from| &olds[from]);
            // An old place that shows nothing now stands right before the next old one.
            let shows = old.is_none_or(|old| {
                has_texts(&old.value, true)
                    || new
                        .fields
                        .iter()
                        .any(|field| field.name != STATE || field.value != FieldValue::Kept)
            });
            if !shows
                && values
                    .clone()
                    .next()
                    .is_none_or(|next| !next.fields.is_empty())
            {
                let from = new.from.unwrap();
                let mut later = entries[index + 1..].iter();
                let next = later.next().and_then(|entry| entry.from);
                let first_left = (from + 1..olds.len())
                    .find(|at| entries.iter().any(|entry| entry.from == Some(*at)));
                assert_eq!(next, first_left, "{what}");
                continue;
            }
            let value = values.next().unwrap_or_else(|| panic!("{what}"));
            if let Some(Value::Text(name)) = field_of(value, PLACE) {
                let old_number = name
                    .strip_prefix('s')
                    .map(|at| at.parse::<usize>().unwrap());
                assert_eq!(new.from, old_number, "{what}");
            }
            for field in &new.fields {
                let now = field_of(value, &field.name);
                let was = old.and_then(|old| old.field(&field.name));
                match field.value {
                    FieldValue::Kept => assert_eq!(now.or(was), was, "{what}"),
                    FieldValue::Set(_) => assert!(now.is_some() && now != was, "{what}"),
                }
            }
            // Every field that is shown is in the values.
            for (id, _) in &value.fields {
                assert!(
                    new.fields.iter().any(|field| field.name == *id),
                    "{what} {id}"
                );
            }
        }
        assert_eq!(values.next(), None, "{what}");
        // Every old place is there once, or removed, or held only a position that is gone.
        for (at, old) in olds.iter().enumerate() {
            let times = entries
                .iter()
                .filter(|entry| entry.from == Some(at))
                .count();
            assert_eq!(
                times,
                usize::from(!removed.contains(&at)),
                "{what} {at} {old:?}"
            );
        }
    }
    assert!(seen.iter().all(|count| *count > 200), "{seen:?}");
}
