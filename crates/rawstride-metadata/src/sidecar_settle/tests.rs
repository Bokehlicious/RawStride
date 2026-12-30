//! The changes settled against made-up sidecars: the engine's new bytes and the report.

use serde_json::{Map, json};

use super::*;
use crate::ExifTool;
use crate::date::IptcDate;
use crate::edit::{Edit, PositionEdit, apply_edits};
use crate::iim::CodedCharset;
use crate::read::raw_metadata;
use crate::reconcile::{FileKind, IimDigest};
use crate::sidecar_build::tests::{Folder, exiftool, read_with_exiftool};
use crate::sidecar_changes::NotGivenReason;
use crate::template::{self, Mode, Template, TemplateField, x_default};
use crate::value::{GPS_LONGITUDE, LangAlt};
use crate::write_plan::{ExifPresent, FileState, WriteSettings, XmpPresent, plan};

const START: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
<rdf:Description rdf:about='' xmlns:Iptc4xmpCore='http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/' \
xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/' \
xmlns:exif='http://ns.adobe.com/exif/1.0/' xmlns:plus='http://ns.useplus.org/ldf/xmp/1.0/' \
xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' \
xmlns:xmpRights='http://ns.adobe.com/xap/1.0/rights/' \
xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/' xmlns:z='http://example.com/z/' \
xmlns:y='http://example.com/y/'>";
const END: &str = "</rdf:Description></rdf:RDF></x:xmpmeta>";

const SHOWN: &str = "Iptc4xmpExt:LocationShown";
const ARTWORKS: &str = "Iptc4xmpExt:ArtworkOrObject";
const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
const TRAITS: &str = "Iptc4xmpExt:PersonCharacteristic";
const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
const REGIONS: &str = "Iptc4xmpExt:ImageRegion";
const CITY: &str = "Iptc4xmpExt:City";
const TITLE: &str = "Iptc4xmpExt:AOTitle";
const AT: &str = "<exif:GPSLatitude>1,30.0N</exif:GPSLatitude>\
<exif:GPSLongitude>2,30.0E</exif:GPSLongitude>";
/// As the engine writes it in a place, in the property table's order.
const NEW_AT: &str = "<exif:GPSLongitude>4,0.0E</exif:GPSLongitude>\
<exif:GPSLatitude>3,0.0N</exif:GPSLatitude>";

fn sidecar(body: &str) -> String {
    format!("{START}{body}{END}")
}

/// A list of structures, each entry given as what stands in it.
fn list(id: &str, entries: &[&str]) -> String {
    let entry = |body: &&str| format!("<rdf:li rdf:parseType='Resource'>{body}</rdf:li>");
    let entries: String = entries.iter().map(entry).collect();
    format!("<{id}><rdf:Bag>{entries}</rdf:Bag></{id}>")
}

fn places(entries: &[&str]) -> String {
    list(LOCATION_CREATED, entries)
}

fn city_in(name: &str) -> String {
    format!("<Iptc4xmpExt:City>{name}</Iptc4xmpExt:City>")
}

fn seat(name: &str) -> String {
    format!("<z:Seat>{name}</z:Seat>")
}

/// What ExifTool gives for a sidecar with one `rdf:Description`, as far as these tests need it. The
/// tests with ExifTool read the same sidecars.
fn read_like_exiftool(text: &str) -> Json {
    fn json_of(build: &SidecarBuild, value: &FileValue) -> Json {
        match value {
            FileValue::Text(text) => {
                let text = build.value(*text).unwrap();
                match text
                    .strip_suffix(['N', 'S', 'E', 'W'])
                    .map(|text| text.split_once(','))
                {
                    Some(Some((degrees, minutes))) => {
                        let sign = if text.ends_with(['S', 'W']) {
                            -1.0
                        } else {
                            1.0
                        };
                        let degrees: f64 = degrees.parse().unwrap();
                        let minutes: f64 = minutes.parse().unwrap();
                        json!((sign * (degrees + minutes / 60.0)).to_string())
                    }
                    _ => json!(text),
                }
            }
            FileValue::List(list) => list
                .items
                .iter()
                .map(|item| json_of(build, &item.value))
                .collect(),
            FileValue::Structure(structure) => {
                let mut object = Map::new();
                for field in &structure.fields {
                    let name = build.local_name(field.name).to_owned();
                    let json = match &field.value {
                        FileValue::List(list) if list.kind == ArrayKind::Alt => {
                            json_of(build, &list.items[0].value)
                        }
                        value => json_of(build, value),
                    };
                    let is_ours = build.address(field.name).contains("iptc.org");
                    if is_ours || !object.contains_key(&name) {
                        object.insert(name, json);
                    }
                }
                Json::Object(object)
            }
        }
    }
    let build = SidecarBuild::read(text.as_bytes()).unwrap();
    let mut read = Map::new();
    for property in build.properties() {
        let Ok(value) = &property.value else { continue };
        let name = build.local_name(property.name);
        let known = properties::properties().find(|def| {
            let is_same = |found: &crate::sidecar_build::Property| std::ptr::eq(found, property);
            build.property_named(def.xmp_id).is_some_and(is_same)
        });
        let tag = known
            .and_then(|def| def.et_xmp)
            .map_or(format!("XMP-exif:{name}"), str::to_owned);
        read.insert(tag, json_of(&build, value));
    }
    Json::Object(read)
}

fn read(text: &str) -> Metadata {
    raw_metadata(&json!({}), &read_like_exiftool(text)).metadata
}

fn changes_after(metadata: &mut Metadata, edits: &[Edit]) -> SidecarChanges {
    apply_edits(metadata, edits).unwrap();
    changes_of(metadata)
}

fn changes_of(metadata: &Metadata) -> SidecarChanges {
    let state = FileState {
        kind: FileKind::Raw,
        iim_present: false,
        iim_charset: CodedCharset::Absent,
        iim_values: Vec::new(),
        digest: IimDigest::Missing,
        exif_present: ExifPresent::default(),
        xmp_present: XmpPresent::default(),
    };
    plan(metadata, &state, WriteSettings::default())
        .unwrap()
        .sidecar
}

/// The new sidecar and the report, when RawStride makes the write.
fn written(file: &str, settled: &Settled) -> (String, String) {
    let Settled::Given { changes, report } = settled else {
        panic!("{settled:?}");
    };
    let build = SidecarBuild::read(file.as_bytes()).unwrap();
    let changes: Vec<_> = changes.iter().map(SidecarChange::as_change).collect();
    let new = String::from_utf8(build.change(&changes).unwrap()).unwrap();
    // The engine writes what is new in it with the other sign.
    (new.replace('"', "'"), told(report))
}

fn settle_edits(file: &str, edits: &[Edit]) -> Settled {
    let mut metadata = read(file);
    let changes = changes_after(&mut metadata, edits);
    let build = SidecarBuild::read(file.as_bytes()).unwrap();
    settle(&changes, &metadata, Some(&build))
}

/// The properties of the edited sidecar are `expected`, and the report says `report`.
#[track_caller]
fn check(old: &str, edits: &[Edit], expected: &str, report: &str) {
    let file = sidecar(old);
    let (new, told) = written(&file, &settle_edits(&file, edits));
    assert_eq!(new, sidecar(expected));
    assert_eq!(told, report);
}

/// ExifTool is to make the write, without `left`.
#[track_caller]
fn check_exiftool(old: &str, edits: &[Edit], left: &[&str], report: &str) {
    let settled = settle_edits(&sidecar(old), edits);
    let Settled::ByExifTool {
        reasons,
        left: found,
        report: told_now,
    } = settled
    else {
        panic!("{settled:?}");
    };
    assert!(!reasons.is_empty());
    assert_eq!(found, left);
    assert_eq!(told(&told_now), report);
}

/// The report written out, a part on each line.
fn told(report: &Report) -> String {
    let place = |property: &str, field: Option<&str>, texts: &[String]| {
        let field = field.map_or(String::new(), |field| format!("/{}", local_name(field)));
        format!("{}{field} [{}]", local_name(property), texts.join("; "))
    };
    let entry = |what: &str, entry: &EntryDetails| {
        let details = entry.details.iter();
        let details: Vec<_> = details
            .map(|detail| format!("{}={}", detail.name, detail.text))
            .collect();
        let place = place(entry.property, entry.field, &entry.texts);
        format!("{what} {place} {}", details.join("; "))
    };
    let mut lines: Vec<_> = report.kept.iter().map(|kept| entry("kept", kept)).collect();
    lines.extend(report.lost_positions.iter().map(|lost| entry("lost", lost)));
    lines.extend(report.left.iter().map(|left| {
        let place = place(left.property, left.field, &left.texts);
        format!("left {place} {:?}", left.reason)
    }));
    lines.extend(report.is_position_left.then(|| "position left".to_owned()));
    lines.join("\n")
}

fn text(text: &str) -> Value {
    Value::Text(text.to_owned())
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

fn cities(names: &[&str]) -> Vec<StructValue> {
    names.iter().map(|name| city(name)).collect()
}

fn whole(id: &str, entries: Vec<StructValue>) -> Edit {
    if id == LOCATION_CREATED {
        return Edit::Locations { entries };
    }
    Edit::Set {
        property: id.to_owned(),
        field: None,
        value: Value::StructList(entries),
    }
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

/// An edit begun when the sidecar's properties were `window`.
fn numbered(window: &str, id: &str, entries: Vec<StructValue>, numbers: Numbers) -> Edit {
    Edit::Numbered {
        edit: Box::new(whole(id, entries)),
        origin: ListOrigin {
            read: read(&sidecar(window)).entries_read(id).cloned(),
            numbers: Some(numbers),
            is_cleared: false,
        },
    }
}

fn clear(id: &str) -> Edit {
    Edit::Clear {
        property: id.to_owned(),
        field: None,
    }
}

fn set_position() -> Edit {
    Edit::Position {
        position: Some(PositionEdit {
            latitude: "3".to_owned(),
            longitude: "4".to_owned(),
            altitude: None,
        }),
        keep_other: false,
    }
}

const NO_POSITION: Edit = Edit::Position {
    position: None,
    keep_other: false,
};

#[test]
fn a_changed_entry_keeps_its_details_and_they_are_told() {
    let details = "<z:Seat>12</z:Seat><z:Tags><rdf:Bag><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag>\
         </z:Tags><z:Deep rdf:parseType='Resource'><z:In>x</z:In><z:More rdf:parseType='Resource'>\
         <z:On>y</z:On></z:More></z:Deep><z:Name><rdf:Alt><rdf:li xml:lang='x-default'>N</rdf:li>\
         <rdf:li xml:lang='sv'>M</rdf:li></rdf:Alt></z:Name><y:Seat>13</y:Seat>\
         <Iptc4xmpExt:ProvinceState/>";
    let of = |name: &str| format!("{}{details}", city_in(name));
    let old = places(&[&of("A"), &of("B")]);
    let edit = numbered(
        &old,
        LOCATION_CREATED,
        cities(&["A2", "B"]),
        numbers(&[Some(0), Some(1)], &[]),
    );
    check(
        &old,
        &[edit],
        &places(&[&of("A2"), &of("B")]),
        "kept LocationCreated [A2] Seat=12; Tags=a, b; Deep=In: x, More: (On: y); \
         Name=N, sv: M; Seat=13; ProvinceState=",
    );
}

#[test]
fn an_unreadable_date_is_kept_unless_it_gets_a_new_one() {
    let title = |title: &str| {
        format!(
            "<{TITLE}><rdf:Alt><rdf:li xml:lang='x-default'>{title}</rdf:li></rdf:Alt></{TITLE}>"
        )
    };
    let date =
        |date: &str| format!("<Iptc4xmpExt:AODateCreated>{date}</Iptc4xmpExt:AODateCreated>");
    let of = |name: &str, day: &str| format!("{}{}", title(name), date(day));
    let old = list(ARTWORKS, &[&of("A", "circa 1880"), &of("B", "1900")]);
    let artwork = |name: &str, day: Option<&str>| {
        let mut fields = vec![(TITLE, x_default(name))];
        fields.extend(day.map(|day| {
            let day = Value::Date(IptcDate::parse_xmp(day).unwrap());
            ("Iptc4xmpExt:AODateCreated", day)
        }));
        entry(&fields)
    };
    let edit = |entries| numbered(&old, ARTWORKS, entries, numbers(&[Some(0), Some(1)], &[]));
    let b = artwork("B", Some("1900"));
    check(
        &old,
        &[edit(vec![artwork("A2", None), b.clone()])],
        &list(ARTWORKS, &[&of("A2", "circa 1880"), &of("B", "1900")]),
        "kept ArtworkOrObject [A2] AODateCreated=circa 1880",
    );
    check(
        &old,
        &[edit(vec![artwork("A", Some("1881")), b.clone()])],
        &list(ARTWORKS, &[&of("A", "1881"), &of("B", "1900")]),
        "",
    );
    // Another marked image: the whole list, without numbers. The first artwork has a pair.
    check(
        &old,
        &[whole(
            ARTWORKS,
            vec![artwork("C", None), artwork("A", None)],
        )],
        &list(ARTWORKS, &[&title("C"), &of("A", "circa 1880")]),
        "",
    );
    // It has none.
    check(
        &old,
        &[whole(ARTWORKS, vec![artwork("C", None), b])],
        &old,
        "left ArtworkOrObject [] NoPair",
    );
}

/// The window read A(1), B(2), and the user changed B to C. Another program saved since.
#[test]
fn a_list_that_another_program_changed_is_left() {
    let a = format!("{}{}", city_in("A"), seat("1"));
    let b = format!("{}{}", city_in("B"), seat("2"));
    let like_a = format!("{}{}", city_in("A"), seat("3"));
    let window = places(&[&a, &b]);
    let left = "left LocationCreated [] Changed";
    let edit = || {
        let from = numbers(&[Some(0), Some(1)], &[]);
        numbered(&window, LOCATION_CREATED, cities(&["A", "C"]), from)
    };
    let title = Edit::Set {
        property: "photoshop:City".to_owned(),
        field: None,
        value: text("T"),
    };
    let own = "<photoshop:City>S</photoshop:City>";
    for entries in [
        vec![&a[..]],
        vec![&b, &a],
        vec![&a, &b, &like_a],
        vec![&like_a, &a, &b],
        vec![&like_a, &b],
        vec![&a, &city_in("B")],
    ] {
        let now = places(&entries);
        // The rest is changed.
        check(
            &format!("{own}{now}"),
            &[edit(), title.clone()],
            &format!("<photoshop:City>T</photoshop:City>{now}"),
            left,
        );
    }
    check("", &[edit()], "", left);
    // Unchanged.
    let c = format!("{}{}", city_in("C"), seat("2"));
    let told = "kept LocationCreated [C] Seat=2";
    check(&window, &[edit()], &places(&[&a, &c]), told);
}

/// Taking away the last place is not the same as clearing the property.
#[test]
fn the_last_entry_removed_and_the_property_cleared() {
    let a = format!("{}{}", city_in("A"), seat("1"));
    for id in [LOCATION_CREATED, SHOWN] {
        let window = list(id, &[&a]);
        let last = || numbered(&window, id, Vec::new(), numbers(&[], &[0]));
        check(&window, &[last()], "", "");
        let now = list(id, &[&a, &city_in("B")]);
        let left = format!("left {} [] Changed", local_name(id));
        check(&now, &[last()], &now, &left);
        check(&now, &[clear(id)], "", "");
        // An entry that shows no text was not removed.
        let two = list(id, &[&seat("0"), &a]);
        let edit = numbered(&two, id, Vec::new(), numbers(&[], &[1]));
        check(&two, &[edit], &list(id, &[&seat("0")]), "");
        // Cleared, and then something new.
        let edits = [clear(id), whole(id, cities(&["N"]))];
        check(&now, &edits, &list(id, &[&city_in("N")]), "");
    }
    // As the metadata window clears it on the other marked images.
    let now = places(&[&format!("{a}{AT}"), &seat("0")]);
    let none = whole(LOCATION_CREATED, Vec::new());
    let longitude_first = "<exif:GPSLongitude>2,30.0E</exif:GPSLongitude>\
                           <exif:GPSLatitude>1,30.0N</exif:GPSLatitude>";
    let kept = places(&[longitude_first]);
    check(&now, std::slice::from_ref(&none), &kept, "");
    check(&now, &[none, NO_POSITION], "", "");
    // A list that cannot be read, or that has another program's field in it, goes too.
    let odd = places(&["<z:City>A</z:City>"]);
    check(&odd, &[clear(LOCATION_CREATED)], "", "");
}

/// ExifTool gives one of the two, now this and now that.
#[test]
fn two_details_with_the_same_name_do_not_count_as_a_change() {
    let two = |name: &str, first: &str, second: &str| {
        let (first, second) = (seat(first), second);
        format!("{}{first}<y:seat>{second}</y:seat>", city_in(name))
    };
    let edit = |window: &str, from: &[Option<usize>]| {
        numbered(
            window,
            LOCATION_CREATED,
            cities(&["C", "A"]),
            numbers(from, &[]),
        )
    };
    let from = [Some(0), Some(1)];
    let left = "left LocationCreated [] Changed";
    // Another value than the file has, as ExifTool gives a date.
    for value in ["2", "x"] {
        let window = places(&[&two("A", value, "3"), &city_in("A")]);
        let now = places(&[&two("A", "1", "2"), &city_in("A")]);
        let new = places(&[&two("C", "1", "2"), &city_in("A")]);
        let told = "kept LocationCreated [C] Seat=1; seat=2";
        check(&now, &[edit(&window, &from)], &new, told);
    }
    // Two places that differ in nothing else, in their order and in the other.
    let now = places(&[&two("A", "1", "2"), &two("A", "3", "4")]);
    let new = places(&[&two("C", "1", "2"), &two("A", "3", "4")]);
    let window = places(&[&two("A", "2", "1"), &two("A", "4", "3")]);
    let told = "kept LocationCreated [C] Seat=1; seat=2";
    check(&now, &[edit(&window, &from)], &new, told);
    let window = places(&[&two("A", "4", "3"), &two("A", "2", "1")]);
    check(&now, &[edit(&window, &from)], &now, left);
    // A detail that is there once counts.
    let window = places(&[&format!("{}{}", city_in("A"), seat("1")), &city_in("A")]);
    let now = places(&[&format!("{}{}", city_in("A"), seat("2")), &city_in("A")]);
    check(&now, &[edit(&window, &from)], &now, left);
}

#[test]
fn a_known_name_in_another_namespace_leaves_the_list() {
    for id in [SHOWN, LOCATION_CREATED] {
        for other in ["<z:City>A</z:City>", "<z:city>A</z:city>"] {
            for own in ["", "<Iptc4xmpExt:City>B</Iptc4xmpExt:City>"] {
                let now = list(id, &[&format!("{own}{other}"), &city_in("C")]);
                let left = format!("left {} [] OtherFields", local_name(id));
                let edit = whole(id, cities(&["D"]));
                check(&now, std::slice::from_ref(&edit), &now, &left);
                // The reason comes before that the list was changed.
                let edit = numbered(&list(id, &[]), id, cities(&["D"]), numbers(&[None], &[]));
                check(&now, &[edit], &now, &left);
            }
        }
    }
    // A language, and the same in a single structure.
    let now = list(SHOWN, &["<z:LocationName-sv>A</z:LocationName-sv>"]);
    let edit = whole(SHOWN, cities(&["D"]));
    check(&now, &[edit], &now, "left LocationShown [] OtherFields");
    let now = list(
        SHOWN,
        &[
            "<Iptc4xmpExt:LocationName><rdf:Alt><rdf:li xml:lang='x-default'>B</rdf:li></rdf:Alt>\
           </Iptc4xmpExt:LocationName><z:LocationName-sv>A</z:LocationName-sv>",
        ],
    );
    let edit = whole(SHOWN, cities(&["D"]));
    check(&now, &[edit], &now, "left LocationShown [] OtherFields");
    // The two readings do not have as many entries.
    let mut metadata = read(&sidecar(&places(&[&city_in("A")])));
    let changes = changes_after(&mut metadata, &[whole(LOCATION_CREATED, cities(&["D"]))]);
    let more = sidecar(&places(&[&city_in("A"), &city_in("B")]));
    let build = SidecarBuild::read(more.as_bytes()).unwrap();
    let (new, told) = written(&more, &settle(&changes, &metadata, Some(&build)));
    assert_eq!(new, more);
    assert_eq!(told, "left LocationCreated [] OtherFields");
    let contact = |body: &str| format!("<{CONTACT} rdf:parseType='Resource'>{body}</{CONTACT}>");
    let now = contact("<z:CiAdrCity>A</z:CiAdrCity>");
    let edit = contact_field("Iptc4xmpCore:CiAdrCtry", Some("S"));
    check(
        &now,
        &[edit],
        &now,
        "left CreatorContactInfo [] OtherFields",
    );
}

fn contact_field(field: &str, value: Option<&str>) -> Edit {
    let (property, field) = (CONTACT.to_owned(), Some(field.to_owned()));
    match value {
        Some(value) => Edit::Set {
            property,
            field,
            value: text(value),
        },
        None => Edit::Clear { property, field },
    }
}

#[test]
fn a_single_structure_keeps_its_details_until_it_is_emptied() {
    let contact = |city: &str| {
        format!(
            "<{CONTACT} rdf:parseType='Resource'><Iptc4xmpCore:CiAdrCity>{city}\
             </Iptc4xmpCore:CiAdrCity><z:Fax>1</z:Fax><Iptc4xmpCore:CiAdrExtadr/></{CONTACT}>"
        )
    };
    let field = "Iptc4xmpCore:CiAdrCity";
    check(
        &contact("A"),
        &[contact_field(field, Some("B"))],
        &contact("B"),
        "kept CreatorContactInfo [B] Fax=1; CiAdrExtadr=",
    );
    check(&contact("A"), &[contact_field(field, None)], "", "");
}

/// The whole list for another image, or from a template.
#[test]
fn without_numbers_only_the_same_content_is_a_pair() {
    let with = |name: &str, number: &str| format!("{}{}", city_in(name), seat(number));
    let (a, b) = (with("A", "1"), with("B", "2"));
    let set = |names: &[&str]| [whole(SHOWN, cities(names))];
    let shown = |entries: &[&str]| list(SHOWN, entries);
    let left = "left LocationShown [] NoPair";
    let old = shown(&[&a, &b, &city_in("C")]);
    // Another order, one that goes and a new one.
    let new = shown(&[&b, &a, &city_in("N")]);
    check(&old, &set(&["B", "A", "N"]), &new, "");
    // Each of these loses an entry with a detail.
    check(&old, &set(&["A", "C"]), &old, left);
    check(&old, &set(&["a", "B", "C"]), &old, left);
    // There twice, before or after.
    let twice = shown(&[&a, &city_in("A")]);
    check(&twice, &set(&["A", "N"]), &twice, left);
    let twice = shown(&[&city_in("A"), &a]);
    check(&twice, &set(&["A", "N"]), &twice, left);
    let once = shown(&[&a]);
    check(&once, &set(&["A", "A"]), &once, left);
    // Twice, with nothing in them that would be lost.
    let plain = shown(&[&city_in("A"), &city_in("A")]);
    let new = shown(&[&city_in("A"), &city_in("N")]);
    check(&plain, &set(&["A", "N"]), &new, "");
    // An entry without a text never has a pair, and an empty field is one of its details.
    for hidden in [seat("0"), "<Iptc4xmpExt:ProvinceState/>".to_owned()] {
        let old = shown(&[&hidden, &a]);
        check(&old, &set(&["A", "N"]), &old, left);
    }
    let empty = "<Iptc4xmpExt:City>A</Iptc4xmpExt:City><Iptc4xmpExt:ProvinceState/>";
    let new = shown(&[empty, &city_in("N")]);
    check(&shown(&[empty]), &set(&["A", "N"]), &new, "");
    check(&shown(&[empty]), &set(&["N"]), &shown(&[empty]), left);
    // The same number in another form, which stays as it is written.
    let old = shown(&["<exif:GPSLatitude>5,30.000N</exif:GPSLatitude>"]);
    let latitude = entry(&[(GPS_LATITUDE, Value::Number("+5.50".to_owned()))]);
    let new = shown(&[
        "<exif:GPSLatitude>5,30.000N</exif:GPSLatitude>",
        &city_in("N"),
    ]);
    check(&old, &[whole(SHOWN, vec![latitude, city("N")])], &new, "");
}

#[test]
fn a_list_inside_a_paired_entry() {
    let name = |name: &str| {
        format!(
            "<Iptc4xmpExt:PersonName><rdf:Alt><rdf:li xml:lang='x-default'>{name}</rdf:li>\
             </rdf:Alt></Iptc4xmpExt:PersonName>"
        )
    };
    let term =
        |id: &str, more: &str| format!("<Iptc4xmpExt:CvTermId>{id}</Iptc4xmpExt:CvTermId>{more}");
    let person = |who: &str, terms: &[&str]| format!("{}{}", name(who), list(TRAITS, terms));
    let (t1, t2) = (term("t1", &seat("1")), term("t2", ""));
    let old = list(PERSONS, &[&person("P", &[&t1, &t2])]);
    let given = |who: &str, terms: &[&str]| {
        let term = |id: &&str| entry(&[("Iptc4xmpExt:CvTermId", text(id))]);
        let terms = Value::StructList(terms.iter().map(term).collect());
        let fields = [("Iptc4xmpExt:PersonName", x_default(who)), (TRAITS, terms)];
        let from = numbers(&[Some(0)], &[]);
        numbered(&old, PERSONS, vec![entry(&fields)], from)
    };
    let new = |who: &str, terms: &[&str]| list(PERSONS, &[&person(who, terms)]);
    // The term with a detail has a pair.
    let t3 = term("t3", "");
    let expected = new("P", &[&t3, &t1]);
    check(&old, &[given("P", &["t3", "t1"])], &expected, "");
    // It has none: the terms stay, and the name is changed all the same.
    let left = "left PersonInImageWDetails/PersonCharacteristic [Q] NoPair";
    check(&old, &[given("Q", &["t2"])], &new("Q", &[&t1, &t2]), left);
    // ExifTool can only write the whole person, so it does not.
    let regions = format!("{old}{}", list(REGIONS, &[&seat("1")]));
    check_exiftool(
        &regions,
        &[given("Q", &["t2"]), clear(REGIONS)],
        &[PERSONS],
        "left PersonInImageWDetails [] NoPair",
    );
    // A changed term that says where it comes from.
    let mut edit = given("P", &["t4", "t2"]);
    if let Edit::Numbered { origin, .. } = &mut edit {
        let inner = FieldOrigin::List(numbers(&[Some(0), Some(1)], &[]));
        origin.numbers.as_mut().unwrap().entries[0].set_field(TRAITS, Some(inner));
    }
    let expected = new("P", &[&term("t4", &seat("1")), &t2]);
    let kept = "kept PersonInImageWDetails/PersonCharacteristic [P] Seat=1";
    check(&old, &[edit], &expected, kept);
}

#[test]
fn a_position_goes_in_the_first_entry_of_the_list() {
    let gps = "<exif:GPSLatitude>3,0.0N</exif:GPSLatitude>\
               <exif:GPSLongitude>4,0.0E</exif:GPSLongitude>";
    let hidden = seat("0");
    let a = city_in("A");
    let first = format!("{hidden}{NEW_AT}");
    // Only the position.
    let old = format!("{gps}{}", places(&[&hidden, &a]));
    let rename = |old: &str, from: usize, removed: &[usize]| {
        numbered(
            old,
            LOCATION_CREATED,
            cities(&["B"]),
            numbers(&[Some(from)], removed),
        )
    };
    let kept = "kept LocationCreated [] Seat=0";
    let new = format!("{gps}{}", places(&[&first, &city_in("B")]));
    check(&old, &[rename(&old, 1, &[])], &new, kept);
    // The position is in the hidden first place already, so that place is not changed.
    let held = format!("{gps}{}", places(&[&first, &a]));
    check(&held, &[rename(&held, 1, &[])], &new, "");
    // Removed from it.
    let edits = [rename(&held, 1, &[]), NO_POSITION];
    check(&held, &edits, &places(&[&hidden, &city_in("B")]), kept);
    // Only a hidden place.
    let only = places(&[&hidden]);
    let top = |entries: &str| format!("{entries}{gps}");
    let new = top(&places(&[&first]));
    check(&only, &[set_position()], &new, kept);
    // A place with only the image's position gives it to the next one.
    let old = format!("{gps}{}", places(&[NEW_AT, &a]));
    let edit = rename(&old, 1, &[]);
    let new = format!("{gps}{}", places(&[&format!("{}{NEW_AT}", city_in("B"))]));
    check(&old, &[edit], &new, "");
}

/// The position of the file's first place is changed, all four fields of it, though the list is
/// left.
#[test]
fn a_position_together_with_a_list_that_is_left() {
    let height = "<exif:GPSAltitude>5/1</exif:GPSAltitude><exif:GPSAltitudeRef>0\
                  </exif:GPSAltitudeRef>";
    let a = format!("{}{}", city_in("A"), seat("1"));
    let b = format!("{}{}", city_in("B"), seat("2"));
    let window = places(&[&a]);
    let stale = || {
        let from = numbers(&[Some(0)], &[]);
        numbered(&window, LOCATION_CREATED, cities(&["C"]), from)
    };
    let gps = "<exif:GPSLatitude>3,0.0N</exif:GPSLatitude>\
               <exif:GPSLongitude>4,0.0E</exif:GPSLongitude>";
    let left = "left LocationCreated [] Changed";
    let both = "kept LocationCreated [A] Seat=1\nleft LocationCreated [] Changed";
    let old = places(&[&format!("{a}{height}{AT}"), &format!("{b}{AT}")]);
    let set = places(&[&format!("{a}{gps}"), &format!("{b}{AT}")]);
    check(
        &old,
        &[stale(), set_position()],
        &format!("{set}{gps}"),
        both,
    );
    // Only in the place, not at the top of the sidecar.
    let removed = places(&[&a, &format!("{b}{AT}")]);
    check(&old, &[stale(), NO_POSITION], &removed, both);
    check(&old, &[NO_POSITION, stale()], &removed, both);
    check(
        &format!("{old}{gps}"),
        &[stale(), NO_POSITION],
        &removed,
        both,
    );
    // Nobody edits the position.
    check(&old, &[stale()], &old, left);
    // A first place with nothing else goes, and the property with it.
    let old = places(&[AT, &b]);
    check(&old, &[stale(), NO_POSITION], &places(&[&b]), left);
    check(&places(&[AT]), &[stale(), NO_POSITION], "", left);
    // A list without entries is left alone.
    let none = format!("<{LOCATION_CREATED}><rdf:Bag></rdf:Bag></{LOCATION_CREATED}>");
    let edits = [stale(), set_position()];
    check(&none, &edits, &format!("{none}{gps}"), left);
    // The place's position is in another namespace, which RawStride does not write.
    let odd = places(&[&format!(
        "{a}<z:GPSLatitude>1,0.0N</z:GPSLatitude><z:GPSLongitude>1,0.0E</z:GPSLongitude>"
    )]);
    let told = "left LocationCreated [] OtherFields\nposition left";
    check(&odd, &[set_position()], &odd, told);
    // A property that the engine refuses: ExifTool makes the write, without the places and the
    // position.
    let regions = list(REGIONS, &[&seat("1")]);
    for edit in [set_position(), NO_POSITION] {
        check_exiftool(
            &format!("{}{regions}", places(&[&format!("{a}{AT}"), &b])),
            &[stale(), edit, clear(REGIONS)],
            &[LOCATION_CREATED],
            "left LocationCreated [] Changed\nposition left",
        );
    }
    let old = places(&[&format!("{a}{AT}"), &b]);
    check_exiftool(
        &format!("{old}{regions}"),
        &[stale(), clear(REGIONS)],
        &[LOCATION_CREATED],
        left,
    );
}

/// Half a position, and those of the later places, which a change of the texts takes away.
#[test]
fn a_position_that_goes_with_a_change_of_the_texts_is_told() {
    let half = "<exif:GPSLatitude>1,30.0N</exif:GPSLatitude>";
    let edit = |old: &str| {
        let from = numbers(&[Some(0), Some(1)], &[]);
        numbered(old, LOCATION_CREATED, cities(&["A2", "B"]), from)
    };
    let new = places(&[&city_in("A2"), &city_in("B")]);
    let old = places(&[&format!("{}{half}", city_in("A")), &city_in("B")]);
    let lost = "lost LocationCreated [A] GPSLatitude=1.5";
    check(&old, &[edit(&old)], &new, lost);
    let names = cities(&["A2", "B"]);
    check(&old, &[whole(LOCATION_CREATED, names)], &new, "");
    let old = places(&[&city_in("A"), &format!("{}{AT}", city_in("B"))]);
    let lost = "lost LocationCreated [B] GPSLongitude=2.5; GPSLatitude=1.5";
    check(&old, &[edit(&old)], &new, lost);
    // The user removed the entry.
    let from = numbers(&[Some(0)], &[1]);
    let one = numbered(&old, LOCATION_CREATED, cities(&["A2"]), from);
    check(&old, &[one], &places(&[&city_in("A2")]), "");
    // A half in a first place with nothing else.
    let old = places(&[half, &city_in("B")]);
    let from = numbers(&[Some(1)], &[]);
    let one = numbered(&old, LOCATION_CREATED, cities(&["B2"]), from);
    let lost = "lost LocationCreated [] GPSLatitude=1.5";
    check(&old, &[one], &places(&[&city_in("B2")]), lost);
}

/// The engine does not write such a list, so ExifTool makes the write.
#[test]
fn a_list_in_a_form_that_the_engine_refuses() {
    let id = LOCATION_CREATED;
    let a = city_in("A");
    // An entry with nothing at all in it.
    let old = places(&[&a, ""]);
    let from = || numbers(&[Some(0)], &[]);
    let edit = |old: &str| numbered(old, id, cities(&["B"]), from());
    check_exiftool(&old, &[edit(&old)], &[], "");
    // A comment: the engine calls the property unchangeable, and ExifTool reads it.
    let odd = format!("{}{}", a, "<!-- c -->");
    let old = sidecar(&places(&[&odd]));
    let clean = sidecar(&places(&[&a]));
    let build = SidecarBuild::read(old.as_bytes()).unwrap();
    let settle_with = |edits: &[Edit]| {
        let mut metadata = read(&clean);
        let changes = changes_after(&mut metadata, edits);
        settle(&changes, &metadata, Some(&build))
    };
    let from_same = edit(&places(&[&a]));
    let refused = |settled: &Settled| {
        let Settled::ByExifTool { reasons, left, .. } = settled else {
            panic!("{settled:?}");
        };
        assert!(
            matches!(
                reasons[..],
                [CannotBeWritten::Refused(ChangeError::Property { ref property, .. })]
                    if property == id
            ),
            "{reasons:?}"
        );
        left.clone()
    };
    assert_eq!(refused(&settle_with(&[from_same])), [""; 0]);
    // It is left when it was changed, and then nothing is refused but its position.
    let stale = edit(&places(&[&city_in("X")]));
    let settled = settle_with(std::slice::from_ref(&stale));
    assert!(matches!(&settled, Settled::Given { changes, .. } if changes.is_empty()));
    let settled = settle_with(&[stale, set_position()]);
    assert_eq!(refused(&settled), [id]);
    let Settled::ByExifTool { report, .. } = settled else {
        panic!();
    };
    assert!(report.is_position_left);
}

/// Of a list that the reading refused nothing was shown, so none of it was removed.
#[test]
fn a_refused_list_is_left_when_something_would_be_lost() {
    let old = places(&[&format!(
        "{}<exif:GPSLatitude>abc</exif:GPSLatitude>",
        city_in("A")
    )]);
    let left = "left LocationCreated [] NoPair";
    check(&old, &[whole(LOCATION_CREATED, cities(&["B"]))], &old, left);
    let edit = numbered(
        &old,
        LOCATION_CREATED,
        cities(&["B"]),
        numbers(&[None], &[]),
    );
    check(&old, &[edit], &old, left);
    let gps = "<exif:GPSLatitude>3,0.0N</exif:GPSLatitude>\
               <exif:GPSLongitude>4,0.0E</exif:GPSLongitude>";
    let new = places(&[&format!("{}{gps}", city_in("A"))]);
    check(&old, &[set_position()], &format!("{new}{gps}"), left);
    // The window read it before it was refused.
    let edit = numbered(
        &places(&[&city_in("A")]),
        LOCATION_CREATED,
        cities(&["B"]),
        numbers(&[Some(0)], &[]),
    );
    let planned = changes_after(&mut read(&sidecar(&old)), std::slice::from_ref(&edit));
    let refused = NotGiven {
        property: LOCATION_CREATED,
        reason: NotGivenReason::Refused,
    };
    assert!(
        matches!(&planned, SidecarChanges::CannotBeGiven { reasons, .. } if *reasons == [refused])
    );
    check(&old, &[edit], &old, "left LocationCreated [] Changed");
}

#[test]
fn no_sidecar_and_a_sidecar_without_the_property() {
    let edits = [
        whole(SHOWN, cities(&["A"])),
        whole(LOCATION_CREATED, cities(&["B"])),
        set_position(),
    ];
    let mut metadata = raw_metadata(&json!({}), &Json::Null).metadata;
    let changes = changes_after(&mut metadata, &edits);
    let SidecarChanges::Given(planned) = &changes else {
        panic!("{changes:?}");
    };
    let mut planned = planned.clone();
    planned.sort_by_key(|change| change.property);
    let Settled::Given {
        mut changes,
        report,
    } = settle(&changes, &metadata, None)
    else {
        panic!();
    };
    changes.sort_by_key(|change| change.property);
    assert_eq!(changes, planned);
    assert_eq!(report, Report::default());

    let gps = "<exif:GPSLatitude>3,0.0N</exif:GPSLatitude>\
               <exif:GPSLongitude>4,0.0E</exif:GPSLongitude>";
    let file = sidecar("");
    let (new, told) = written(&file, &settle_edits(&file, &edits));
    assert_eq!(told, "");
    assert!(new.contains(gps), "{new}");
    let read = read(&new);
    let city = read.get(SHOWN).map(|stored| &stored.value);
    assert_eq!(city, Some(&Value::StructList(cities(&["A"]))));

    // The sidecar was removed after the edit was begun.
    let window = places(&[&city_in("A")]);
    let from = numbers(&[Some(0)], &[]);
    let edit = numbered(&window, LOCATION_CREATED, cities(&["B"]), from);
    let mut metadata = raw_metadata(&json!({}), &Json::Null).metadata;
    let changes = changes_after(&mut metadata, &[edit]);
    let Settled::Given { changes, report } = settle(&changes, &metadata, None) else {
        panic!();
    };
    assert!(changes.is_empty());
    assert_eq!(self::told(&report), "left LocationCreated [] Changed");
}

#[test]
fn another_order_and_the_same_place_removed_and_added() {
    let a = format!("{}{}", city_in("A"), seat("1"));
    let b = format!("{}{}", city_in("B"), seat("2"));
    let old = places(&[&a, &b]);
    let edit = |names: &[&str], from: &[Option<usize>], removed: &[usize]| {
        numbered(
            &old,
            LOCATION_CREATED,
            cities(names),
            numbers(from, removed),
        )
    };
    let swapped = edit(&["B", "A"], &[Some(1), Some(0)], &[]);
    check(&old, &[swapped], &places(&[&b, &a]), "");
    // The same texts are no change, so nothing is written.
    let again = edit(&["A", "B"], &[None, Some(1)], &[0]);
    check(&old, std::slice::from_ref(&again), &old, "");
    // One removed and another added in the same edit do not share the details.
    let other = edit(&["C", "B"], &[None, Some(1)], &[0]);
    check(&old, &[other], &places(&[&city_in("C"), &b]), "");
}

/// A template sets one field of the first place, and another program's values stay.
#[test]
fn a_template_changes_the_first_place() {
    let hidden = seat("0");
    let template = |old: &str, field: Option<&str>, value: Value| {
        let file = sidecar(old);
        let mut metadata = read(&file);
        let fields = vec![TemplateField {
            property: LOCATION_CREATED.to_owned(),
            field: field.map(str::to_owned),
            mode: Mode::Replace,
            value: Some(value),
        }];
        template::apply(&Template { fields }, &mut metadata).unwrap();
        let build = SidecarBuild::read(file.as_bytes()).unwrap();
        written(
            &file,
            &settle(&changes_of(&metadata), &metadata, Some(&build)),
        )
    };
    let a = format!("{}{}", city_in("A"), seat("1"));
    let (new, told) = template(&places(&[&a, &hidden]), Some(CITY), text("B"));
    let b = format!("{}{}", city_in("B"), seat("1"));
    assert_eq!(new, sidecar(&places(&[&b, &hidden])));
    assert_eq!(told, "kept LocationCreated [B] Seat=1");
    // A place with only a position says as little as the one that shows no text.
    let position = [
        (GPS_LONGITUDE, Value::Number("4".to_owned())),
        (GPS_LATITUDE, Value::Number("3".to_owned())),
    ];
    let position = Value::StructList(vec![entry(&position)]);
    let (new, told) = template(&places(&[&hidden]), None, position);
    assert_eq!(new, sidecar(&places(&[&format!("{hidden}{NEW_AT}")])));
    assert_eq!(told, "kept LocationCreated [] Seat=0");
    let old = places(&[&a, &city_in("X")]);
    let (new, told) = template(&old, None, Value::StructList(cities(&["B"])));
    assert_eq!(new, sidecar(&old));
    assert_eq!(told, "left LocationCreated [] NoPair");
}

/// What cannot be given is looked at like the rest, so that ExifTool does not write over it.
#[test]
fn a_plan_that_cannot_be_given_still_says_what_is_left() {
    let a = format!("{}{}", city_in("A"), seat("1"));
    let old = format!("{}{}", list(SHOWN, &[&a]), places(&[&a]));
    let wrong = Edit::Set {
        property: "xmpRights:Marked".to_owned(),
        field: None,
        value: text("perhaps"),
    };
    let edits = [
        whole(SHOWN, cities(&["B"])),
        whole(LOCATION_CREATED, cities(&["A", "B"])),
        wrong,
    ];
    let left = "left LocationShown [] NoPair";
    check_exiftool(&old, &edits, &[SHOWN], left);
    let regions = whole(REGIONS, vec![entry(&[("Iptc4xmpExt:rId", text("1"))])]);
    let settled = settle_edits(&sidecar(&old), &[regions]);
    let Settled::ByExifTool { reasons, .. } = settled else {
        panic!("{settled:?}");
    };
    let not_given = NotGiven {
        property: REGIONS,
        reason: NotGivenReason::ImageRegion,
    };
    assert_eq!(reasons, [CannotBeWritten::NotGiven(not_given)]);
    let none = settle(&SidecarChanges::NotForSidecar, &Metadata::new(), None);
    assert!(matches!(none, Settled::ByExifTool { reasons, .. } if reasons.is_empty()));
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

/// What a list needs in the test over many of them: a text that no edit changes and says which entry
/// it is, one that is changed, and a field that cannot be read or is empty.
struct Kind {
    id: &'static str,
    name: &'static str,
    changed: &'static str,
    odd: &'static str,
    odd_text: &'static str,
}

/// One made-up entry, and its number in all lists of the round.
#[derive(Clone, PartialEq)]
struct Made {
    number: usize,
    /// Without one it shows no text. Several may have the same.
    name: Option<String>,
    changed: Option<String>,
    is_odd: bool,
    has_detail: bool,
    position: usize,
}

impl Made {
    fn xml(&self, kind: &Kind) -> String {
        let field = |id: &str, text: &str| format!("<{id}>{text}</{id}>");
        let mut xml = String::new();
        if let Some(name) = &self.name {
            xml += &field(kind.name, name);
        }
        if let Some(changed) = &self.changed {
            xml += &field(kind.changed, changed);
        }
        if self.is_odd {
            xml += &field(kind.odd, kind.odd_text);
        }
        if self.has_detail {
            xml += &seat(&format!("d{}", self.number));
        }
        if self.position > 0 {
            let position = format!("{},0.0N", self.position);
            xml += &field(GPS_LATITUDE, &position);
            xml += &field(GPS_LONGITUDE, &position.replace('N', "E"));
        }
        xml
    }

    /// What must be with the entry or be told: which entry, and its texts.
    fn details(&self, kind: &Kind) -> Vec<(String, String)> {
        let mut details = Vec::new();
        if self.is_odd {
            details.push((local_name(kind.odd).to_owned(), kind.odd_text.to_owned()));
        }
        if self.has_detail {
            details.push(("Seat".to_owned(), format!("d{}", self.number)));
        }
        details
    }
}

/// The entries of a property as they stand in the file, field by field with the local names.
fn entries_in_file(text: &str, id: &str) -> Vec<Vec<(String, String)>> {
    let build = SidecarBuild::read(text.as_bytes()).unwrap();
    let file = File {
        build: Some(&build),
    };
    let entries = file.entries(id).unwrap();
    let field = |field: &crate::sidecar_build::Field| {
        (file.name(field).to_owned(), file.readable(&field.value))
    };
    entries
        .iter()
        .map(|entry| entry.unwrap().fields.iter().map(field).collect())
        .collect()
}

/// Over many lists, edits and changes by another program: every old detail and unreadable field is
/// with its entry, or its entry was removed by the user. What is kept in a changed entry, and each
/// list that is left, is told. The same is left when ExifTool is to make the write.
#[test]
fn no_detail_is_lost_or_moved_over_many_lists() {
    let kinds = [
        Kind {
            id: LOCATION_CREATED,
            name: "Iptc4xmpExt:Sublocation",
            changed: CITY,
            odd: "Iptc4xmpExt:ProvinceState",
            odd_text: "",
        },
        Kind {
            id: ARTWORKS,
            name: "Iptc4xmpExt:AOSource",
            changed: "Iptc4xmpExt:AOSourceInvNo",
            odd: "Iptc4xmpExt:AODateCreated",
            odd_text: "circa 1880",
        },
    ];
    let mut dice = Dice(7);
    let mut seen = [0_usize; 8];
    for round in 0..6000 {
        let kind = &kinds[round % 2];
        let is_created = kind.id == LOCATION_CREATED;
        let mut next = 0;
        let mut make = |dice: &mut Dice| {
            let number = next;
            next += 1;
            // Often the same in two entries.
            let name = (dice.below(5) > 0).then(|| match dice.below(4) {
                0 => "same".to_owned(),
                _ => format!("s{number}"),
            });
            let has_detail = dice.below(2) == 0;
            Made {
                number,
                changed: (name.is_some() && dice.below(2) == 0).then(|| "c".to_owned()),
                is_odd: dice.below(4) == 0,
                // An entry with nothing in it is tried on its own.
                has_detail: has_detail || name.is_none(),
                name,
                position: if is_created && dice.below(3) == 0 {
                    1 + dice.below(3)
                } else {
                    0
                },
            }
        };
        let window: Vec<Made> = (0..dice.below(5)).map(|_| make(&mut dice)).collect();
        let mut now = window.clone();
        if dice.below(4) == 0 {
            seen[0] += 1;
            for _ in 0..=dice.below(2) {
                let at = dice.below(now.len() + 1);
                match dice.below(4) {
                    0 => now.insert(at, make(&mut dice)),
                    1 if at < now.len() => drop(now.remove(at)),
                    2 if at + 1 < now.len() => now.swap(at, at + 1),
                    _ if at < now.len() => now[at].changed = Some("other".to_owned()),
                    _ => {}
                }
            }
        }
        let xml = |entries: &[Made]| {
            let entries: Vec<_> = entries.iter().map(|entry| entry.xml(kind)).collect();
            let entries: Vec<_> = entries.iter().map(String::as_str).collect();
            if entries.is_empty() {
                String::new()
            } else {
                list(kind.id, &entries)
            }
        };
        let gps = if is_created && dice.below(3) == 0 {
            "<exif:GPSLatitude>9,0.0N</exif:GPSLatitude><exif:GPSLongitude>9,0.0E</exif:GPSLongitude>"
        } else {
            ""
        };
        let file = sidecar(&format!("{}{gps}", xml(&now)));

        // The list as the user has it.
        let mut wanted = Vec::new();
        let mut from = Vec::new();
        let mut removed = Vec::new();
        for (at, old) in window.iter().enumerate() {
            let Some(name) = &old.name else { continue };
            if dice.below(4) == 0 {
                removed.push(at);
                continue;
            }
            let mut fields = vec![(kind.name, text(name))];
            match dice.below(3) {
                0 => fields.push((kind.changed, text(&format!("n{at}")))),
                1 => {}
                _ => fields.extend(old.changed.as_ref().map(|old| (kind.changed, text(old)))),
            }
            let place = dice.below(wanted.len() + 1);
            wanted.insert(place, entry(&fields));
            from.insert(place, Some(at));
        }
        for _ in 0..dice.below(3) {
            let place = dice.below(wanted.len() + 1);
            wanted.insert(place, entry(&[(kind.name, text("new"))]));
            from.insert(place, None);
        }
        let is_cleared = dice.below(10) == 0;
        let has_numbers = dice.below(2) == 0;
        let mut edits = Vec::new();
        if is_cleared {
            seen[1] += 1;
            edits.push(clear(kind.id));
        } else if has_numbers {
            seen[2] += 1;
            let numbers = numbers(&from, &removed);
            edits.push(numbered(&xml(&window), kind.id, wanted.clone(), numbers));
        } else if !wanted.is_empty() {
            seen[3] += 1;
            edits.push(whole(kind.id, wanted.clone()));
        }
        let new_position = if is_created { dice.below(4) } else { 0 };
        match new_position {
            1 => edits.push(set_position()),
            2 => edits.push(NO_POSITION),
            _ => {}
        }

        let settled = settle_edits(&file, &edits);
        let what = format!("{round}: {file}\n{edits:?}\n{settled:?}");
        let Settled::Given { report, .. } = &settled else {
            panic!("{what}");
        };
        let (new, _) = written(&file, &settled);
        let is_left = !report.left.is_empty();
        seen[4] += usize::from(is_left);
        let result = entries_in_file(&new, kind.id);
        let was = entries_in_file(&file, kind.id);
        let is_position = |name: &str| name.starts_with("GPS");
        if is_left {
            // Only the position of the first place may be another.
            let without = |entries: &[Vec<(String, String)>]| -> Vec<Vec<(String, String)>> {
                let mut entries = entries.to_vec();
                if let Some(first) = entries.first_mut() {
                    first.retain(|(name, _)| !is_position(name));
                }
                entries.retain(|entry| !entry.is_empty());
                entries
            };
            assert_eq!(without(&result), without(&was), "{what}");
            assert!(result.iter().skip(1).eq(was.iter().skip(1)), "{what}");
        }
        for old in &now {
            let details = old.details(kind);
            if details.is_empty() {
                continue;
            }
            let was_removed = has_numbers
                && window
                    .iter()
                    .position(|entry| entry == old)
                    .is_some_and(|at| removed.contains(&at));
            if is_cleared || (was_removed && !is_left) {
                if old.has_detail {
                    let detail = &details[details.len() - 1];
                    assert!(!result.iter().any(|entry| entry.contains(detail)), "{what}");
                }
                continue;
            }
            // Without a detail of its own the entry is found by its name.
            let (key, is_one) = if old.has_detail {
                (details[details.len() - 1].clone(), true)
            } else {
                let name = old.name.clone().unwrap();
                let key = (local_name(kind.name).to_owned(), name.clone());
                (key, name.starts_with('s') && name != "same")
            };
            if !is_one {
                continue;
            }
            let found: Vec<_> = result.iter().filter(|entry| entry.contains(&key)).collect();
            let [found] = found[..] else {
                panic!("{old:?} {what}", old = details);
            };
            for detail in &details {
                assert!(found.contains(detail), "{detail:?} {what}");
            }
            let name = found
                .iter()
                .find(|(name, _)| name == local_name(kind.name))
                .map(|(_, text)| text);
            assert_eq!(name, old.name.as_ref(), "{what}");
            // Told when the entry is another than it was, and only then.
            let before = was.iter().find(|entry| entry.contains(&key)).unwrap();
            let sorted = |entry: &[(String, String)]| {
                let mut entry = entry.to_vec();
                entry.sort();
                entry
            };
            let is_told = report.kept.iter().any(|kept| {
                let kept: Vec<_> = kept
                    .details
                    .iter()
                    .map(|detail| (detail.name.clone(), detail.text.clone()))
                    .collect();
                if old.has_detail {
                    sorted(&kept) == sorted(&details)
                } else {
                    kept == details
                }
            });
            if old.has_detail {
                assert_eq!(is_told, sorted(before) != sorted(found), "{what}");
                seen[5] += usize::from(is_told);
            } else if sorted(before) != sorted(found) {
                assert!(is_told, "{what}");
            }
        }
        // Every position that went without an edit of it is told.
        if is_created && !is_cleared && !is_left {
            for old in now.iter().skip(1).filter(|old| old.has_detail) {
                let detail = ("Seat".to_owned(), format!("d{}", old.number));
                let found = result.iter().find(|entry| entry.contains(&detail));
                let Some(found) = found else { continue };
                if old.position > 0 && !found.iter().any(|(name, _)| is_position(name)) {
                    seen[6] += 1;
                    let texts: Vec<_> = report.lost_positions.iter().map(|e| &e.details).collect();
                    let latitude = old.position.to_string();
                    let is_told = texts
                        .iter()
                        .any(|details| details.iter().any(|detail| detail.text == latitude));
                    assert!(is_told, "{what}");
                }
            }
        }
        // The image's position and the first place's are the same.
        if is_created {
            let at = |property: &str| {
                let build = SidecarBuild::read(new.as_bytes()).unwrap();
                let value = build.property_named(property)?.value.clone().unwrap();
                let file = File {
                    build: Some(&build),
                };
                Some(file.readable(&value))
            };
            let first = |name: &str| {
                let first = result.first()?;
                let found = first.iter().find(|(field, _)| field == name)?;
                Some(found.1.clone())
            };
            let top = at(GPS_LATITUDE);
            match new_position {
                1 => {
                    assert_eq!(top.as_deref(), Some("3,0.0N"), "{what}");
                    let place = first("GPSLatitude");
                    assert!(place == top || result.is_empty(), "{what}");
                }
                2 => {
                    assert_eq!(top, None, "{what}");
                    assert_eq!(first("GPSLatitude"), None, "{what}");
                }
                _ => {}
            }
        }

        // The same with a property that the engine refuses.
        let regions = list(REGIONS, &[&seat("1")]);
        let file = sidecar(&format!("{}{gps}{regions}", xml(&now)));
        edits.push(clear(REGIONS));
        let Settled::ByExifTool {
            left,
            report: other,
            ..
        } = settle_edits(&file, &edits)
        else {
            panic!("{what}");
        };
        let expected: Vec<_> = report.left.iter().map(|left| left.property).collect();
        assert_eq!(left, expected, "{what}");
        assert_eq!(other.left, report.left, "{what}");
        let is_position_left = is_left && (new_position == 1 || new_position == 2);
        // There may be no position to remove.
        let had_position = || now.first().is_some_and(|first| first.position > 0);
        let is_position_left =
            is_position_left && (new_position == 1 || !gps.is_empty() || had_position());
        assert_eq!(other.is_position_left, is_position_left, "{what}");
        seen[7] += usize::from(other.is_position_left);
    }
    assert!(seen.iter().all(|count| *count > 60), "{seen:?}");
}

fn read_file(tool: &mut ExifTool, file: &std::path::Path, text: &str) -> Metadata {
    std::fs::write(file, text).unwrap();
    let json = read_with_exiftool(tool, file).unwrap();
    raw_metadata(&json!({}), &Json::Object(json)).metadata
}

/// Something in every field of the structure, as other programs may write it.
fn all_fields(definition: &'static StructDef) -> String {
    let mut body = String::new();
    for field in definition.fields {
        let Some(tag) = field.et_tag.filter(|tag| !tag.is_empty()) else {
            continue;
        };
        let id = field.xmp_id;
        let one = match (id, field.kind) {
            (GPS_LATITUDE, _) => "55,42.5N".to_owned(),
            (GPS_LONGITUDE, _) => "13,7.123456W".to_owned(),
            ("exif:GPSAltitude", _) => "1/3".to_owned(),
            ("exif:GPSAltitudeRef", _) => "0".to_owned(),
            (_, ValueKind::Date) => "1880-1890".to_owned(),
            (_, ValueKind::Integer | ValueKind::Number) => "1".to_owned(),
            (_, ValueKind::Struct(name)) => all_fields(properties::struct_def(name).unwrap()),
            (_, ValueKind::LangAlt) => format!(
                "<rdf:Alt><rdf:li xml:lang='x-default'>{tag}</rdf:li><rdf:li xml:lang='EN-us'>e\
                 </rdf:li><rdf:li xml:lang='sv_SE'>s</rdf:li></rdf:Alt>"
            ),
            _ => format!("{tag} 2020-05-03T10:20:30"),
        };
        body += &match (field.kind, field.occurrence) {
            (ValueKind::Struct(_), Occurrence::Multi) => list(id, &[&one]),
            (ValueKind::Struct(_), _) => format!("<{id} rdf:parseType='Resource'>{one}</{id}>"),
            (_, Occurrence::Multi) => {
                format!("<{id}><rdf:Bag><rdf:li>{one}</rdf:li></rdf:Bag></{id}>")
            }
            _ => format!("<{id}>{one}</{id}>"),
        };
    }
    body + "<z:When>2020-05-03T10:20:30Z</z:When><z:Part>1/3</z:Part><z:Room2>7</z:Room2>\
            <z:Seat>1</z:Seat><y:Seat>2</y:Seat>"
}

/// Without the detail that is there twice, of which ExifTool gives either value.
fn without_seats(entries: &[EntryRead]) -> Vec<EntryRead> {
    let mut entries = entries.to_vec();
    for entry in &mut entries {
        entry.unknown.retain(|(name, _)| name != "Seat");
        for (_, inner) in &mut entry.lists {
            *inner = without_seats(inner);
        }
    }
    entries
}

/// With ExifTool: what nobody changed never counts as changed, for every structure of the table and
/// the forms that ExifTool gives in another way than the file has them. An edit then changes what
/// it says and nothing else.
#[test]
fn an_unchanged_sidecar_never_counts_as_changed() {
    let mut tool = exiftool();
    let mut other_tool = exiftool();
    let folder = Folder::new("settle-unchanged");
    let file = folder.0.join("image.xmp");
    let mut tried = 0;
    for (def, name) in properties::properties().filter_map(|def| structure_of(def.xmp_id)) {
        let id = def.xmp_id;
        if id == REGIONS {
            continue;
        }
        tried += 1;
        let definition = properties::struct_def(name).unwrap();
        let body = all_fields(definition);
        let is_single = def.occurrence == Occurrence::Single;
        let old = sidecar(&if is_single {
            format!("<{id} rdf:parseType='Resource'>{body}</{id}>")
        } else if properties::max_entries(id) == Some(1) {
            list(id, &[&body])
        } else {
            list(id, &[&body, &seat("3"), &body])
        });
        let window = read_file(&mut tool, &file, &old);
        let mut metadata = read_file(&mut other_tool, &file, &old);
        let read = window.entries_read(id).cloned().unwrap();
        assert!(!read.is_refused, "{id}: {read:?}");

        // Another text in the first entry.
        let naming = naming_fields(definition).next();
        let field = naming.unwrap_or(&definition.fields[0]);
        let new = match field.kind {
            ValueKind::LangAlt => {
                let texts = [("x-default", "changed"), ("en-US", "e"), ("sv-SE", "s")];
                let owned = |(language, text): (&str, &str)| (language.to_owned(), text.to_owned());
                Value::LangAlt(LangAlt::from_entries(texts.map(owned).to_vec()))
            }
            _ => text("changed"),
        };
        let mut first = read.entries[0].value.clone();
        let changed = first
            .fields
            .iter_mut()
            .find(|(known, _)| known == field.xmp_id);
        changed.unwrap().1 = new.clone();
        let edit = if is_single {
            Edit::Set {
                property: id.to_owned(),
                field: Some(field.xmp_id.to_owned()),
                value: new,
            }
        } else {
            let mut list = vec![first.clone()];
            list.extend(read.entries.get(2).map(|third| third.value.clone()));
            let from = &[Some(0), Some(2)][..list.len()];
            let from = numbers(from, &[]);
            let edit = Edit::Set {
                property: id.to_owned(),
                field: None,
                value: Value::StructList(list),
            };
            Edit::Numbered {
                edit: Box::new(edit),
                origin: ListOrigin {
                    read: Some(Arc::clone(&read)),
                    numbers: Some(from),
                    is_cleared: false,
                },
            }
        };
        let changes = changes_after(&mut metadata, &[edit]);
        let build = SidecarBuild::read(old.as_bytes()).unwrap();
        let settled = settle(&changes, &metadata, Some(&build));
        let (text, _) = written(&old, &settled);
        let Settled::Given { report, .. } = &settled else {
            panic!();
        };
        assert!(report.left.is_empty(), "{id}: {report:?}");
        let [kept] = &report.kept[..] else {
            panic!("{id}: {report:?}");
        };
        let names: Vec<_> = kept.details.iter().map(|detail| &detail.name[..]).collect();
        let dates = definition.fields.iter();
        let dates = dates.filter(|field| field.kind == ValueKind::Date);
        let mut expected: Vec<_> = dates.map(|field| local_name(field.xmp_id)).collect();
        expected.extend(["When", "Part", "Room2", "Seat", "Seat"]);
        assert_eq!(names, expected, "{id}");
        // Every other byte is as it was, and ExifTool reads the known fields as the edit has them.
        let after = read_file(&mut tool, &file, &text);
        let after = after.entries_read(id).unwrap();
        let mut entries = read.entries.clone();
        entries[0].value = first;
        assert_eq!(
            without_seats(&after.entries),
            without_seats(&entries),
            "{id}"
        );
    }
    assert!(tried > 10);

    // A latitude that is none, which refuses the list, and entries and fields with nothing in them.
    for body in [
        places(&["<exif:GPSLatitude>abc</exif:GPSLatitude>"]),
        places(&["", &seat("1")]),
        places(&["<Iptc4xmpExt:LocationId><rdf:Bag/></Iptc4xmpExt:LocationId><z:e/>"]),
    ] {
        let old = sidecar(&body);
        let window = read_file(&mut tool, &file, &old);
        let metadata = read_file(&mut other_tool, &file, &old);
        let read = window.entries_read(LOCATION_CREATED);
        assert!(read.is_some());
        assert_eq!(read, metadata.entries_read(LOCATION_CREATED), "{body}");
    }
}

/// With ExifTool: it reads the places as the edits have them, also when the list is left, and it
/// takes a name in another namespace for its own.
#[test]
fn exiftool_reads_the_settled_changes() {
    let mut tool = exiftool();
    let folder = Folder::new("settle-reads");
    let file = folder.0.join("image.xmp");
    let with = |name: &str, number: &str| format!("{}{}", city_in(name), seat(number));
    let window = places(&[&with("A", "1"), &with("B", "2")]);
    let now = places(&[
        &seat("0"),
        &format!("{}{AT}", with("A", "1")),
        &with("B", "2"),
    ]);
    let odd = places(&["<z:city>A</z:city>"]);
    let from = |from: &[Option<usize>]| numbers(from, &[]);
    for (old, edits, expected) in [
        (
            &window,
            vec![
                numbered(
                    &window,
                    LOCATION_CREATED,
                    cities(&["A", "C"]),
                    from(&[Some(0), Some(1)]),
                ),
                set_position(),
            ],
            json!([{"City": "A", "Seat": "1", "GPSLatitude": "3", "GPSLongitude": "4"},
                   {"City": "C", "Seat": "2"}]),
        ),
        (
            &now,
            vec![
                numbered(
                    &window,
                    LOCATION_CREATED,
                    cities(&["A", "C"]),
                    from(&[Some(0), Some(1)]),
                ),
                set_position(),
            ],
            json!([{"Seat": "0", "GPSLatitude": "3", "GPSLongitude": "4"},
                   {"City": "A", "Seat": "1", "GPSLatitude": "1.5", "GPSLongitude": "2.5"},
                   {"City": "B", "Seat": "2"}]),
        ),
        (
            &odd,
            vec![whole(LOCATION_CREATED, cities(&["C"]))],
            json!([{"City": "A"}]),
        ),
    ] {
        let old = sidecar(old);
        let mut metadata = read_file(&mut tool, &file, &old);
        // This module's own reading of the sidecar, which the other tests use, says the same.
        if !old.contains("z:city") {
            let same = raw_metadata(&json!({}), &read_like_exiftool(&old)).metadata;
            let entries = metadata.entries_read(LOCATION_CREATED);
            let same = same.entries_read(LOCATION_CREATED);
            assert_eq!(entries, same, "{old}");
        }
        let changes = changes_after(&mut metadata, &edits);
        let build = SidecarBuild::read(old.as_bytes()).unwrap();
        let settled = settle(&changes, &metadata, Some(&build));
        let (new, _) = written(&old, &settled);
        std::fs::write(&file, new).unwrap();
        let json = read_with_exiftool(&mut tool, &file).unwrap();
        assert_eq!(json["XMP-iptcExt:LocationCreated"], expected);
    }

    // Of a field that is there twice under one name it gives either value, so nobody can know which
    // place it is.
    let twice = sidecar(&places(&[&format!("{}<z:City>B</z:City>", city_in("A"))]));
    let mut metadata = read_file(&mut tool, &file, &twice);
    let changes = changes_after(&mut metadata, &[whole(LOCATION_CREATED, cities(&["C"]))]);
    let build = SidecarBuild::read(twice.as_bytes()).unwrap();
    let (new, told) = written(&twice, &settle(&changes, &metadata, Some(&build)));
    assert_eq!(new, twice);
    assert_eq!(told, "left LocationCreated [] OtherFields");
}
