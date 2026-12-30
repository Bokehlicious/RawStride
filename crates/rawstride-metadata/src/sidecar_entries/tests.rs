//! What the reading keeps of a sidecar's structures, and that it changes nothing that is shown.

use serde_json::{Map, json};

use super::*;
use crate::properties::{self, FieldDef, Occurrence, PropertyDef, ValueKind};
use crate::read::raw_metadata;
use crate::sidecar_build::tests::{Folder, exiftool, read_with_exiftool};
use crate::value::Metadata;

const REGIONS: &str = "Iptc4xmpExt:ImageRegion";

/// The namespaces of the table's structures, and a made-up one.
const START: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
<rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
<rdf:Description rdf:about='' xmlns:Iptc4xmpCore='http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/' \
xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/' \
xmlns:exif='http://ns.adobe.com/exif/1.0/' xmlns:plus='http://ns.useplus.org/ldf/xmp/1.0/' \
xmlns:dc='http://purl.org/dc/elements/1.1/' xmlns:xmp='http://ns.adobe.com/xap/1.0/' \
xmlns:xmpRights='http://ns.adobe.com/xap/1.0/rights/' \
xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/' xmlns:z='http://example.com/z/'>";
const END: &str = "</rdf:Description></rdf:RDF></x:xmpmeta>";

fn metadata_of(sidecar: Map<String, Json>) -> Metadata {
    raw_metadata(&json!({}), &Json::Object(sidecar)).metadata
}

fn entries(metadata: &Metadata, id: &str) -> Vec<EntryRead> {
    let read = metadata.entries_read(id).unwrap();
    assert!(!read.is_refused, "{id}");
    read.entries.clone()
}

fn owned(pairs: &[(&str, Json)]) -> Vec<(String, Json)> {
    let owned = |(name, json): &(&str, Json)| ((*name).to_owned(), json.clone());
    pairs.iter().map(owned).collect()
}

fn structures() -> impl Iterator<Item = (&'static PropertyDef, &'static str)> {
    properties::properties().filter_map(|def| match def.kind {
        ValueKind::Struct(name) if def.xmp_id != REGIONS => Some((def, name)),
        _ => None,
    })
}

/// The first field of the structure that holds one text.
fn text_field(name: &str) -> &'static FieldDef {
    let mut fields = properties::struct_def(name).unwrap().fields.iter();
    let is_text = |kind| matches!(kind, ValueKind::Text | ValueKind::LangAlt | ValueKind::Uri);
    fields
        .find(|field| is_text(field.kind) && field.occurrence == Occurrence::Single)
        .unwrap()
}

/// Every kind of structure, with ExifTool: an entry in which every known field is empty, one with
/// only unknown details, one with a text, a wrong date and a detail. In a person also a list whose
/// entries have the same.
#[test]
fn exiftool_gives_unknown_details_empty_fields_and_wrong_dates_in_every_structure() {
    let mut tool = exiftool();
    let folder = Folder::new("entries-read");
    let file = folder.0.join("image.xmp");
    let mut dates = 0;
    for (def, name) in structures() {
        let id = def.xmp_id;
        let fields = properties::struct_def(name).unwrap().fields;
        let text = text_field(name);
        let is_date = |field: &&FieldDef| field.kind == ValueKind::Date;
        // A list of texts with two items without text. Of one without items ExifTool says nothing.
        let empties: Vec<_> = fields
            .iter()
            .filter_map(|field| match (field.kind, field.occurrence) {
                // An empty one makes the reading refuse the property, see below.
                (ValueKind::Struct(_) | ValueKind::Integer | ValueKind::Number, _) => None,
                (_, Occurrence::Single) => Some((field.xmp_id, "", json!(""))),
                (_, Occurrence::Multi) => {
                    let items = "<rdf:Bag><rdf:li/><rdf:li/></rdf:Bag>";
                    Some((field.xmp_id, items, json!(["", ""])))
                }
            })
            .collect();
        let empty: String = empties
            .iter()
            .map(|(id, items, _)| format!("<{id}>{items}</{id}>"))
            .collect();
        let details = "<z:Room>12</z:Room><z:Deep rdf:parseType='Resource'><z:In>x</z:In></z:Deep>";
        let mut full = format!("<{0}>abc</{0}><z:Room>7</z:Room>", text.xmp_id);
        for field in fields.iter().filter(is_date) {
            full += &format!("<{0}>yesterday</{0}>", field.xmp_id);
            dates += 1;
        }
        let characteristic = "Iptc4xmpExt:PersonCharacteristic";
        let has_list = fields.iter().any(|field| field.xmp_id == characteristic);
        if has_list {
            full += &format!(
                "<{characteristic}><rdf:Bag><rdf:li rdf:parseType='Resource'>{details}</rdf:li>\
                 <rdf:li rdf:parseType='Resource'><Iptc4xmpExt:CvId/><Iptc4xmpExt:CvTermId>t\
                 </Iptc4xmpExt:CvTermId></rdf:li></rdf:Bag></{characteristic}>"
            );
        }
        let is_single = def.occurrence == Occurrence::Single;
        let bodies = [empty, details.to_owned(), full];
        let mut read = Vec::new();
        let texts = if is_single {
            let one = |body| format!("<{id} rdf:parseType='Resource'>{body}</{id}>");
            bodies.iter().map(one).collect()
        } else {
            let one = |body| format!("<rdf:li rdf:parseType='Resource'>{body}</rdf:li>");
            let all: String = bodies.iter().map(one).collect();
            vec![format!("<{id}><rdf:Bag>{all}</rdf:Bag></{id}>")]
        };
        for text in texts {
            std::fs::write(&file, format!("{START}{text}{END}")).unwrap();
            let metadata = metadata_of(read_with_exiftool(&mut tool, &file).unwrap());
            read.extend(entries(&metadata, id));
        }

        let [empty, details, full] = &read[..] else {
            panic!("{id}: {read:?}");
        };
        let known: Vec<_> = empties
            .into_iter()
            .map(|(id, _, json)| (id.to_owned(), json))
            .collect();
        assert_eq!(empty.empty, known, "{id}");
        assert!(empty.unknown.is_empty(), "{id}");
        assert!(!has_texts(&empty.value, false), "{id}");

        let unknown = [("Room", json!("12")), ("Deep", json!({"In": "x"}))];
        let mut found = details.unknown.clone();
        let mut unknown = owned(&unknown);
        found.sort_by(|a, b| a.0.cmp(&b.0));
        unknown.sort_by(|a, b| a.0.cmp(&b.0));
        assert_eq!(found, unknown, "{id}");
        assert!(details.empty.is_empty() && details.value.fields.is_empty());

        assert_eq!(full.unknown, owned(&[("Room", json!("7"))]), "{id}");
        assert!(full.field(text.xmp_id).is_some_and(has_content), "{id}");
        let wrong: Vec<_> = fields
            .iter()
            .filter(is_date)
            .map(|field| (field.xmp_id.to_owned(), json!("yesterday")))
            .collect();
        assert_eq!(full.empty, wrong, "{id}");
        if has_list {
            let [first, second] = full.list(characteristic) else {
                panic!("{full:?}");
            };
            assert_eq!(first.unknown.len(), 2);
            assert!(first.value.fields.is_empty());
            assert_eq!(second.empty, owned(&[("Iptc4xmpExt:CvId", json!(""))]));
            assert!(second.unknown.is_empty());
        }
    }
    assert!(dates > 0);
}

/// Entries without anything in them, as ExifTool gives them.
#[test]
fn exiftool_gives_the_entries_without_anything() {
    let mut tool = exiftool();
    let folder = Folder::new("entries-empty");
    let file = folder.0.join("image.xmp");
    let id = "Iptc4xmpExt:LocationShown";
    for (items, count, is_refused) in [
        ("<rdf:li/><rdf:li rdf:parseType='Resource'/>", 2, false),
        (
            "<rdf:li rdf:parseType='Resource'><Iptc4xmpExt:City>A</Iptc4xmpExt:City></rdf:li>\
             <rdf:li/>",
            2,
            true,
        ),
        ("", 0, false),
    ] {
        let list = format!("{START}<{id}><rdf:Bag>{items}</rdf:Bag></{id}>{END}");
        std::fs::write(&file, list).unwrap();
        let metadata = metadata_of(read_with_exiftool(&mut tool, &file).unwrap());
        assert!(metadata.get(id).is_none(), "{items}");
        let read = metadata.entries_read(id);
        assert_eq!(read.map_or(0, |read| read.entries.len()), count, "{items}");
        let refused = read.is_some_and(|read| read.is_refused);
        assert_eq!(refused, is_refused, "{items}");
        let last = read.and_then(|read| read.entries.last().cloned());
        assert_eq!(last.unwrap_or_default(), EntryRead::default());
    }
}

/// The same places with and without what the reading leaves out.
#[test]
fn what_is_shown_and_compared_is_as_before() {
    let clean = json!([{"City": "A"}, {"City": "B"}]);
    let more = json!([{"City": "A", "Seat": "1"}, {"City": "B", "Deep": {"In": "x"}}]);
    let gps = json!({"XMP-exif:GPSLatitude": "59.5", "XMP-exif:GPSLongitude": "18"});
    let camera = json!({"GPS:GPSLatitude": 59.5, "GPS:GPSLongitude": 18});
    let exif = json!({"IFD0:ImageDescription": "D", "ExifIFD:ImageEditor": "Ed"});
    for (file, sidecar) in [
        (json!({}), json!({})),
        (json!({}), gps),
        (camera, json!({})),
        (
            exif,
            json!({"XMP-iptcExt:Contributor": [{"Name": "N", "Seat": "1"}]}),
        ),
    ] {
        let with = |places: &Json| {
            let mut sidecar = sidecar.clone();
            sidecar["XMP-iptcExt:LocationCreated"] = places.clone();
            raw_metadata(&file, &sidecar)
        };
        let (mut clean, mut more) = (with(&clean), with(&more));
        let id = "Iptc4xmpExt:LocationCreated";
        assert_ne!(
            clean.metadata.entries_read(id),
            more.metadata.entries_read(id)
        );
        assert_eq!(clean.metadata, more.metadata);
        assert_eq!(clean.notices, more.notices);
        // Nor does the debug text, which the golden answers hold, say anything of it.
        assert_eq!(
            format!("{:?}", clean.metadata),
            format!("{:?}", more.metadata)
        );

        // The same after an edit.
        for metadata in [&mut clean.metadata, &mut more.metadata] {
            let entries = vec![StructValue {
                fields: vec![("Iptc4xmpExt:City".to_owned(), Value::Text("C".to_owned()))],
            }];
            let edit = edit::Edit::Locations { entries };
            edit::apply_edits(metadata, &[edit]).unwrap();
        }
        assert_eq!(clean.metadata, more.metadata);
        assert_eq!(
            format!("{:?}", clean.metadata),
            format!("{:?}", more.metadata)
        );
        let city = Value::Text("other".to_owned());
        clean.metadata.set("photoshop:City", city).unwrap();
        assert_ne!(clean.metadata, more.metadata);
    }
}

/// Only a manufacturer RAW has a sidecar whose structures are kept.
#[test]
fn without_a_sidecar_nothing_is_kept() {
    let places = json!({"XMP-iptcExt:LocationShown": [{"City": "A", "Seat": "1"}]});
    let id = "Iptc4xmpExt:LocationShown";
    let embedded = raw_metadata(&places, &Json::Null).metadata;
    assert_eq!(embedded.entries_read(id), None);
    let sidecar = raw_metadata(&places, &json!({"XMP-photoshop:City": "x"})).metadata;
    assert_eq!(sidecar.entries_read(id), None);
}

#[test]
fn a_text_where_a_structure_belongs_is_told() {
    let id = "Iptc4xmpExt:LocationShown";
    for (json, count) in [(json!("abc"), 1), (json!([{"City": "A"}, "abc"]), 2)] {
        let mut sidecar = Map::new();
        sidecar.insert("XMP-iptcExt:LocationShown".to_owned(), json);
        let metadata = metadata_of(sidecar);
        assert!(metadata.get(id).is_none());
        let read = metadata.entries_read(id).unwrap();
        assert!(read.is_refused && read.numbered().is_empty());
        assert_eq!(read.entries.len(), count);
        let last = read.entries.last().unwrap();
        assert_eq!(last.unknown, owned(&[("", json!("abc"))]));
    }
}

/// A list or a number inside a structure that is one empty text makes the reading refuse the
/// property.
#[test]
fn an_empty_field_of_a_refused_property_is_told() {
    for (tag, id, json, field) in [
        (
            "XMP-iptcExt:ArtworkOrObject",
            "Iptc4xmpExt:ArtworkOrObject",
            json!([{"AOTitle": "T", "AOCreator": ""}]),
            "Iptc4xmpExt:AOCreator",
        ),
        (
            "XMP-iptcExt:LocationShown",
            "Iptc4xmpExt:LocationShown",
            json!([{"City": "A", "GPSLatitude": ""}]),
            "exif:GPSLatitude",
        ),
    ] {
        let mut sidecar = Map::new();
        sidecar.insert(tag.to_owned(), json);
        let metadata = metadata_of(sidecar);
        let read = metadata.entries_read(id).unwrap();
        assert!(read.is_refused);
        assert_eq!(read.entries[0].empty, owned(&[(field, json!(""))]));
    }
}

#[test]
fn an_empty_text_in_languages_is_told_with_its_languages() {
    let mut sidecar = Map::new();
    let empty = json!({"LocationName": "", "LocationName-sv": " ", "LocationId": ["", " "]});
    sidecar.insert("XMP-iptcExt:LocationShown".to_owned(), json!([empty]));
    let read = entries(&metadata_of(sidecar), "Iptc4xmpExt:LocationShown");
    let mut found = read[0].empty.clone();
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let name = json!({"LocationName": "", "LocationName-sv": " "});
    let expected = [
        ("Iptc4xmpExt:LocationId", json!(["", " "])),
        ("Iptc4xmpExt:LocationName", name),
    ];
    assert_eq!(found, owned(&expected));
}
