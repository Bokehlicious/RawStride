//! Lists, texts in languages and structures. Every text here is made up. The expected files are
//! written out in full where the bytes around a change matter.

use serde_json::{Map, Value as Json};

use super::change_tests::{
    EMPTY_LIST, TOOLKIT, all_samples, checked, differences_between, golden, reason, remove,
    replaced, set,
};
use super::tests::{
    Folder, SAMPLES, add_as_exiftool, all_shown, check_places, exiftool, in_rdf, made_comparable,
    name_of, read, read_with_exiftool, with, with_other_prefixes,
};
use super::values::{Kind, field_at};
use super::*;
use crate::iim::CodedCharset;
use crate::properties::{self, ListKind, StructDef, ValueKind};
use crate::reconcile::{FileKind, IimDigest};
use crate::value::{LangAlt, Metadata, StructValue, Value as Edited};
use crate::write_plan::{ExifPresent, FileState, WriteSettings, XmpPresent, plan};

pub(super) fn text(text: &str) -> NewValue {
    NewValue::Text(text.to_owned())
}

pub(super) fn list(texts: &[&str]) -> NewValue {
    NewValue::List(texts.iter().map(|text| (*text).to_owned()).collect())
}

pub(super) fn languages(texts: &[(&str, &str)]) -> NewValue {
    let owned = |(language, text): &(&str, &str)| ((*language).to_owned(), (*text).to_owned());
    NewValue::Languages(texts.iter().map(owned).collect())
}

pub(super) fn field(name: &str, value: NewValue) -> NewField {
    NewField {
        name: name.to_owned(),
        value: FieldValue::Set(value),
    }
}

pub(super) fn kept(name: &str) -> NewField {
    NewField {
        name: name.to_owned(),
        value: FieldValue::Kept,
    }
}

pub(super) fn entry(from: Option<usize>, fields: Vec<NewField>) -> NewEntry {
    NewEntry { from, fields }
}

pub(super) fn city(name: &str) -> NewField {
    field("Iptc4xmpExt:City", text(name))
}

pub(super) fn give<'a>(property: &'a str, value: &'a NewValue) -> Change<'a> {
    Change {
        property,
        action: Action::SetValue(value),
    }
}

/// The text after the changes, with its places checked.
fn changed(text: &str, changes: &[Change<'_>]) -> String {
    let bytes = read(text)
        .change(changes)
        .unwrap_or_else(|error| panic!("{error}:\n{text}"));
    let text = String::from_utf8(bytes).unwrap();
    read(&text);
    text
}

fn refused(text: &str, property: &str, value: &NewValue) -> ChangeRefusal {
    reason(read(text).change(&[give(property, value)]), property)
}

pub(super) const KEYWORDS: &str = "dc:subject";
pub(super) const TITLE: &str = "dc:title";
pub(super) const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
pub(super) const SHOWN: &str = "Iptc4xmpExt:LocationShown";
const PERSONS: &str = "Iptc4xmpExt:PersonInImageWDetails";
pub(super) const ARTWORK: &str = "Iptc4xmpExt:ArtworkOrObject";

/// Declares the two IPTC prefixes and `exif` on the `rdf:Description`.
pub(super) const IPTC: &str = "xmlns:Iptc4xmpCore=\"http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/\" \
                    xmlns:Iptc4xmpExt=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\" \
                    xmlns:exif=\"http://ns.adobe.com/exif/1.0/\"";

fn frame(properties: &str) -> String {
    format!(
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/"
    xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/"
    xmlns:e="http://example.com/ns/1.0/">
{properties}
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
    )
}

#[test]
fn keywords_written_out() {
    let old = frame(
        r#"   <dc:subject>
    <rdf:Bag>
     <rdf:li>sjö</rdf:li>
     <rdf:li>berg &#38; dal</rdf:li>
     <rdf:li>skog</rdf:li>
     <rdf:li/>
    </rdf:Bag>
   </dc:subject>"#,
    );
    // The first goes, one keeps its way of writing, and two new ones come around the last.
    assert_eq!(
        changed(
            &old,
            &[give(
                KEYWORDS,
                &list(&["berg & dal", "å < ö", "skog", "natt"])
            )]
        ),
        frame(
            r#"   <dc:subject>
    <rdf:Bag>
     <rdf:li>berg &#38; dal</rdf:li>
     <rdf:li>å &lt; ö</rdf:li>
     <rdf:li>skog</rdf:li>
     <rdf:li>natt</rdf:li>
    </rdf:Bag>
   </dc:subject>"#
        )
    );
    // Only one left, and a new list.
    assert_eq!(
        changed(
            &old,
            &[
                give(KEYWORDS, &list(&["skog"])),
                give("dc:creator", &list(&["Test Testsson", "Exempel"]))
            ]
        ),
        frame(
            r#"   <dc:subject>
    <rdf:Bag>
     <rdf:li>skog</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <dc:creator>
    <rdf:Seq>
     <rdf:li>Test Testsson</rdf:li>
     <rdf:li>Exempel</rdf:li>
    </rdf:Seq>
   </dc:creator>"#
        )
    );
}

#[test]
fn languages_written_out() {
    let old = frame(
        r#"   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="en">Title</rdf:li>
     <rdf:li xml:lang='X-Default'>Rubrik</rdf:li>
     <rdf:li xml:lang="de">Titel</rdf:li>
    </rdf:Alt>
   </dc:title>"#,
    );
    assert_eq!(
        changed(
            &old,
            &[give(TITLE, &languages(&[("x-default", "Ny & bra")]))]
        ),
        replaced(&old, "Rubrik", "Ny &amp; bra")
    );
    assert_eq!(
        changed(
            &old,
            &[give(
                TITLE,
                &languages(&[("fr", "Titre"), ("DE", "Neu"), ("sv-SE", "Rubrik")])
            )]
        ),
        frame(
            r#"   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="en">Title</rdf:li>
     <rdf:li xml:lang='X-Default'>Rubrik</rdf:li>
     <rdf:li xml:lang="de">Neu</rdf:li>
     <rdf:li xml:lang="fr">Titre</rdf:li>
     <rdf:li xml:lang="sv-SE">Rubrik</rdf:li>
    </rdf:Alt>
   </dc:title>"#
        )
    );
    // A new `x-default` is first, whatever the order it is given in.
    let without = replaced(
        &old,
        "     <rdf:li xml:lang='X-Default'>Rubrik</rdf:li>\n",
        "",
    );
    let new = languages(&[("fr", "Titre"), ("x-default", "Ny")]);
    let added = frame(
        r#"   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Ny</rdf:li>
     <rdf:li xml:lang="en">Title</rdf:li>
     <rdf:li xml:lang="de">Titel</rdf:li>
     <rdf:li xml:lang="fr">Titre</rdf:li>
    </rdf:Alt>
   </dc:title>"#,
    );
    assert_eq!(changed(&without, &[give(TITLE, &new)]), added);
    // From nothing.
    assert_eq!(
        changed(&frame("   <e:a>1</e:a>"), &[give(TITLE, &new)]),
        frame(
            r#"   <e:a>1</e:a>
   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Ny</rdf:li>
     <rdf:li xml:lang="fr">Titre</rdf:li>
    </rdf:Alt>
   </dc:title>"#
        )
    );
}

#[test]
fn a_structure_written_out_in_each_form() {
    // The city is changed, the e-mail address goes and the country comes. The unknown stays.
    let new = NewValue::Structure(vec![
        field("Iptc4xmpCore:CiAdrCtry", text("Exempelland")),
        field("Iptc4xmpCore:CiAdrCity", text("Ny \"stad\"")),
    ]);
    let change = |old: &str| changed(&frame(old), &[give(CONTACT, &new)]);
    assert_eq!(
        change(
            r#"   <Iptc4xmpCore:CreatorContactInfo rdf:parseType="Resource">
    <Iptc4xmpCore:CiAdrCity>Exempelstad</Iptc4xmpCore:CiAdrCity>
    <e:note>x</e:note>
    <Iptc4xmpCore:CiEmailWork>test@example.com</Iptc4xmpCore:CiEmailWork>
   </Iptc4xmpCore:CreatorContactInfo>"#
        ),
        frame(
            r#"   <Iptc4xmpCore:CreatorContactInfo rdf:parseType="Resource">
    <Iptc4xmpCore:CiAdrCity>Ny "stad"</Iptc4xmpCore:CiAdrCity>
    <e:note>x</e:note>
    <Iptc4xmpCore:CiAdrCtry>Exempelland</Iptc4xmpCore:CiAdrCtry>
   </Iptc4xmpCore:CreatorContactInfo>"#
        )
    );
    assert_eq!(
        change(
            r#"   <Iptc4xmpCore:CreatorContactInfo>
    <rdf:Description
      Iptc4xmpCore:CiAdrCity="Exempelstad"
      e:note="x"
      Iptc4xmpCore:CiEmailWork="test@example.com"/>
   </Iptc4xmpCore:CreatorContactInfo>"#
        ),
        frame(
            r#"   <Iptc4xmpCore:CreatorContactInfo>
    <rdf:Description
      Iptc4xmpCore:CiAdrCity="Ny &quot;stad&quot;"
      e:note="x">
     <Iptc4xmpCore:CiAdrCtry>Exempelland</Iptc4xmpCore:CiAdrCtry>
    </rdf:Description>
   </Iptc4xmpCore:CreatorContactInfo>"#
        )
    );
    assert_eq!(
        change(
            r#"   <Iptc4xmpCore:CreatorContactInfo
    Iptc4xmpCore:CiAdrCity="Exempelstad"
    e:note="x"
    Iptc4xmpCore:CiEmailWork="test@example.com"/>"#
        ),
        frame(
            r#"   <Iptc4xmpCore:CreatorContactInfo
    Iptc4xmpCore:CiAdrCity="Ny &quot;stad&quot;"
    e:note="x"
    Iptc4xmpCore:CiAdrCtry="Exempelland"/>"#
        )
    );
}

/// Three places, each with something unknown.
const PLACES: &str = r#"   <Iptc4xmpExt:LocationShown>
    <rdf:Bag>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>A</Iptc4xmpExt:City>
      <e:note>first</e:note>
     </rdf:li>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>B</Iptc4xmpExt:City>
      <e:note>second</e:note>
     </rdf:li>
     <rdf:li Iptc4xmpExt:City="C" e:note="third"/>
    </rdf:Bag>
   </Iptc4xmpExt:LocationShown>"#;

#[test]
fn places_written_out() {
    // The first goes, the others change order, B gets another name and a country, and D is new.
    let new = NewValue::Structures(vec![
        entry(Some(2), vec![city("C")]),
        entry(
            Some(1),
            vec![city("B2"), field("Iptc4xmpExt:CountryName", text("Land"))],
        ),
        entry(None, vec![city("D")]),
    ]);
    assert_eq!(
        changed(&frame(PLACES), &[give(SHOWN, &new)]),
        frame(
            r#"   <Iptc4xmpExt:LocationShown>
    <rdf:Bag>
     <rdf:li Iptc4xmpExt:City="C" e:note="third"/>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>B2</Iptc4xmpExt:City>
      <e:note>second</e:note>
      <Iptc4xmpExt:CountryName>Land</Iptc4xmpExt:CountryName>
     </rdf:li>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>D</Iptc4xmpExt:City>
     </rdf:li>
    </rdf:Bag>
   </Iptc4xmpExt:LocationShown>"#
        )
    );
}

#[test]
fn a_new_sidecar_with_each_kind_written_out() {
    let keywords = list(&["sjö", "a & b"]);
    let title = languages(&[("en", "Title"), ("x-default", "Rubrik")]);
    let contact = NewValue::Structure(vec![field("Iptc4xmpCore:CiAdrCity", text("Exempelstad"))]);
    let places = NewValue::Structures(vec![entry(
        None,
        vec![
            field(
                "Iptc4xmpExt:LocationId",
                list(&["https://example.com/plats"]),
            ),
            field(
                "Iptc4xmpExt:LocationName",
                languages(&[("x-default", "Torget")]),
            ),
            field("exif:GPSLatitude", text("59,19.5N")),
        ],
    )]);
    let bytes = new_sidecar(&[
        give(KEYWORDS, &keywords),
        set("xmp:Rating", "3"),
        give(TITLE, &title),
        give(CONTACT, &contact),
        give(SHOWN, &places),
    ])
    .unwrap()
    .unwrap();
    let expected = r#"<?xpacket begin="BOM" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="RawStride">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/"
    xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:exif="http://ns.adobe.com/exif/1.0/"
    xmlns:xmp="http://ns.adobe.com/xap/1.0/">
   <dc:subject>
    <rdf:Bag>
     <rdf:li>sjö</rdf:li>
     <rdf:li>a &amp; b</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <xmp:Rating>3</xmp:Rating>
   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Rubrik</rdf:li>
     <rdf:li xml:lang="en">Title</rdf:li>
    </rdf:Alt>
   </dc:title>
   <Iptc4xmpCore:CreatorContactInfo rdf:parseType="Resource">
    <Iptc4xmpCore:CiAdrCity>Exempelstad</Iptc4xmpCore:CiAdrCity>
   </Iptc4xmpCore:CreatorContactInfo>
   <Iptc4xmpExt:LocationShown>
    <rdf:Bag>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:LocationId>
       <rdf:Bag>
        <rdf:li>https://example.com/plats</rdf:li>
       </rdf:Bag>
      </Iptc4xmpExt:LocationId>
      <Iptc4xmpExt:LocationName>
       <rdf:Alt>
        <rdf:li xml:lang="x-default">Torget</rdf:li>
       </rdf:Alt>
      </Iptc4xmpExt:LocationName>
      <exif:GPSLatitude>59,19.5N</exif:GPSLatitude>
     </rdf:li>
    </rdf:Bag>
   </Iptc4xmpExt:LocationShown>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
    assert_eq!(
        String::from_utf8(bytes).unwrap(),
        expected.replace("BOM", "\u{feff}")
    );
}

/// What stands in the file, as it would be given. What does not have the table's form is kept.
fn as_new(build: &SidecarBuild, kind: Kind, value: &Value) -> Option<NewValue> {
    let one = |value: &Value| match value {
        Value::Text(text) => Some(build.value(*text).unwrap().into_owned()),
        _ => None,
    };
    Some(match (kind, value) {
        (Kind::Text, value) => NewValue::Text(one(value)?),
        (Kind::List(_), Value::List(list)) => NewValue::List(
            list.items
                .iter()
                .map(|item| one(&item.value))
                .collect::<Option<_>>()?,
        ),
        (Kind::Languages, Value::List(list)) => NewValue::Languages(
            list.items
                .iter()
                .map(|item| Some((build.language(item)?.into_owned(), one(&item.value)?)))
                .collect::<Option<_>>()?,
        ),
        (Kind::Structure(definition), Value::Structure(structure)) => {
            NewValue::Structure(fields_as_new(build, definition, structure))
        }
        (Kind::Structures(definition, _), Value::List(list)) => {
            let entry_of = |(number, item): (usize, &Item)| match &item.value {
                Value::Structure(structure) => Some(entry(
                    Some(number),
                    fields_as_new(build, definition, structure),
                )),
                _ => None,
            };
            let entries = list.items.iter().enumerate().map(entry_of);
            NewValue::Structures(entries.collect::<Option<_>>()?)
        }
        _ => return None,
    })
}

fn fields_as_new(
    build: &SidecarBuild,
    definition: &'static StructDef,
    structure: &Structure,
) -> Vec<NewField> {
    let known = build.known_addresses();
    structure
        .fields
        .iter()
        .filter_map(|old| {
            let address = known.get(&old.name.address);
            let table = field_at(definition, address, build.local_name(old.name))?;
            let kind = Kind::of_field(definition, table).unwrap();
            Some(match as_new(build, kind, &old.value) {
                Some(value) => field(table.xmp_id, value),
                None => kept(table.xmp_id),
            })
        })
        .collect()
}

/// A value in which every text is there once more, with something after it.
pub(super) fn longer(value: &NewValue) -> NewValue {
    let fields = |fields: &[NewField]| {
        fields
            .iter()
            .map(|old| NewField {
                name: old.name.clone(),
                value: match &old.value {
                    FieldValue::Set(value) => FieldValue::Set(longer(value)),
                    FieldValue::Kept => FieldValue::Kept,
                },
            })
            .collect::<Vec<_>>()
    };
    match value {
        NewValue::Text(text) => NewValue::Text(format!("{text} <ny>")),
        NewValue::List(texts) => {
            let new = texts.iter().map(|text| format!("{text} <ny>"));
            NewValue::List(new.chain(texts.iter().cloned()).collect())
        }
        NewValue::Languages(texts) => {
            let new = texts
                .iter()
                .map(|(language, text)| (language.clone(), format!("{text} <ny>")));
            let more = [("fi".to_owned(), "uusi".to_owned())];
            NewValue::Languages(new.chain(more).collect())
        }
        NewValue::Structure(old) => NewValue::Structure(fields(old)),
        NewValue::Structures(old) => {
            // The other way round, and a new one last.
            let new = old
                .iter()
                .rev()
                .map(|old| entry(old.from, fields(&old.fields)));
            let more = old.first().map(|old| entry(None, fields(&old.fields)));
            NewValue::Structures(new.chain(more.map(without_old)).collect())
        }
    }
}

/// The same entry without an old one, also inside it.
fn without_old(new: NewEntry) -> NewEntry {
    let fields = new.fields.into_iter().map(|mut field| {
        if let FieldValue::Set(NewValue::Structures(entries)) = &mut field.value {
            *entries = std::mem::take(entries)
                .into_iter()
                .map(without_old)
                .collect();
        }
        field
    });
    entry(None, fields.collect())
}

/// Each property of the file that is not one text and that the table has, with its value.
pub(super) fn values_of(build: &SidecarBuild) -> Vec<(String, NewValue)> {
    build
        .properties()
        .iter()
        .filter_map(|property| {
            let id = name_of(build, property.name);
            namespace_address(id.split(':').next().unwrap())?;
            let kind = Kind::of_property(&id).unwrap();
            let value = property.value.as_ref().ok()?;
            (!matches!(kind, Kind::Text)).then(|| (id, as_new(build, kind, value).unwrap()))
        })
        .collect()
}

fn value_in(build: &SidecarBuild, id: &str) -> Option<NewValue> {
    let values = values_of(build).into_iter();
    values
        .filter(|(found, _)| found == id)
        .map(|(_, value)| value)
        .next()
}

/// The same value as it reads when it stands in a file: the entries come from themselves.
pub(super) fn as_read(value: &NewValue) -> NewValue {
    let fields = |fields: &[NewField]| {
        fields
            .iter()
            .map(|old| match &old.value {
                FieldValue::Set(value) => field(&old.name, as_read(value)),
                FieldValue::Kept => kept(&old.name),
            })
            .collect::<Vec<_>>()
    };
    match value {
        NewValue::Structure(old) => NewValue::Structure(fields(old)),
        NewValue::Structures(old) => NewValue::Structures(
            old.iter()
                .enumerate()
                .map(|(number, old)| entry(Some(number), fields(&old.fields)))
                .collect(),
        ),
        other => other.clone(),
    }
}

fn others(build: &SidecarBuild, id: &str) -> Vec<String> {
    let mut shown = all_shown(build);
    shown.retain(|line| !line.starts_with(&format!("{id} ")));
    shown
}

#[test]
fn every_value_of_every_sample_is_set_and_removed() {
    let mut count = 0;
    for (name, text) in all_samples() {
        let build = read(&text);
        for (id, value) in values_of(&build) {
            count += 1;
            assert_eq!(changed(&text, &[give(&id, &value)]), text, "{name}, {id}");

            let new = longer(&value);
            let after = changed(&text, &[give(&id, &new)]);
            assert_eq!(others(&read(&after), &id), others(&build, &id));
            assert_eq!(value_in(&read(&after), &id), Some(as_read(&new)));

            let without = changed(&text, &[remove(&id)]);
            assert_eq!(all_shown(&read(&without)), others(&build, &id));
            let plain = match &value {
                NewValue::Structures(entries) => {
                    NewValue::Structures(entries.iter().cloned().map(without_old).collect())
                }
                other => other.clone(),
            };
            let again = changed(&without, &[give(&id, &plain)]);
            assert_eq!(others(&read(&again), &id), others(&build, &id));
            assert_eq!(value_in(&read(&again), &id), Some(value), "{name}, {id}");
        }
    }
    assert!(count >= 20, "{count}");
}

/// A value of the kind with every field in it.
fn filled(kind: Kind, id: &str) -> NewValue {
    let fields = |definition: &'static StructDef| -> Vec<NewField> {
        definition
            .fields
            .iter()
            .map(|table| {
                let kind = Kind::of_field(definition, table).unwrap();
                field(table.xmp_id, filled(kind, table.xmp_id))
            })
            .collect()
    };
    match kind {
        Kind::Text => text(&format!("{id} <1>")),
        Kind::List(_) => list(&[id, "å", id]),
        Kind::Languages => languages(&[("x-default", id), ("sv", "å"), ("en-GB", "b")]),
        Kind::Structure(definition) => NewValue::Structure(fields(definition)),
        Kind::Structures(definition, _) => NewValue::Structures(vec![
            entry(None, fields(definition)),
            entry(None, fields(definition).into_iter().take(1).collect()),
        ]),
    }
}

/// The form of the value and of all in it, straight from the property table.
fn has_the_tables_form(
    build: &SidecarBuild,
    id: &str,
    kind: ValueKind,
    list: Option<ListKind>,
    value: &Value,
) {
    let array = match (list, kind) {
        (Some(ListKind::Seq), _) => ArrayKind::Seq,
        (Some(ListKind::Bag), _) => ArrayKind::Bag,
        (None, ValueKind::LangAlt) => ArrayKind::Alt,
        (None, ValueKind::Struct(name)) => {
            let Value::Structure(structure) = value else {
                panic!("{id}: {value:?}");
            };
            assert!(matches!(structure.form, StructureForm::ParseType), "{id}");
            let table = properties::struct_def(name).unwrap();
            for (field, found) in table.fields.iter().zip(&structure.fields) {
                assert_eq!(name_of(build, found.name), field.xmp_id);
                let list = properties::field_list_kind(name, field.xmp_id);
                has_the_tables_form(build, field.xmp_id, field.kind, list, &found.value);
            }
            return;
        }
        (None, _) => return assert!(matches!(value, Value::Text(_)), "{id}: {value:?}"),
    };
    let Value::List(found) = value else {
        panic!("{id}: {value:?}");
    };
    assert_eq!(found.kind, array, "{id}");
    if list.is_some() {
        for item in &found.items {
            has_the_tables_form(build, id, kind, None, &item.value);
        }
    }
}

#[test]
fn every_property_of_the_table_is_written_and_read() {
    let mut values = Vec::new();
    let mut regions = 0;
    for definition in properties::properties().filter(|definition| !definition.xmp_id.is_empty()) {
        let id = definition.xmp_id;
        match Kind::of_property(id) {
            Ok(kind) => values.push((definition, kind, filled(kind, id))),
            Err(refusal) => {
                assert_eq!(
                    (id, refusal),
                    ("Iptc4xmpExt:ImageRegion", ChangeRefusal::NotWritten)
                );
                regions += 1;
            }
        }
    }
    assert_eq!(regions, 1);
    assert!(values.len() > 60);
    let changes: Vec<_> = values
        .iter()
        .map(|(definition, _, value)| give(definition.xmp_id, value))
        .collect();
    let bytes = new_sidecar(&changes).unwrap().unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let build = read(&text);
    assert_eq!(build.properties().len(), values.len());
    for ((definition, kind, value), property) in values.iter().zip(build.properties()) {
        let id = definition.xmp_id;
        assert_eq!(name_of(&build, property.name), id);
        let found = property.value.as_ref().unwrap();
        assert_eq!(as_new(&build, *kind, found), Some(as_read(value)), "{id}");
        has_the_tables_form(
            &build,
            id,
            definition.kind,
            properties::list_kind(id),
            found,
        );
    }
    // The same is left alone.
    let same: Vec<_> = values
        .iter()
        .map(|(definition, _, value)| (definition.xmp_id, as_read(value)))
        .collect();
    let changes: Vec<_> = same.iter().map(|(id, value)| give(id, value)).collect();
    assert_eq!(changed(&text, &changes), text);
}

#[test]
fn a_value_that_does_not_fit_is_refused() {
    let old = with("", "");
    let a = || text("a");
    let places = |fields| NewValue::Structures(vec![entry(None, fields)]);
    let artwork = |fields| NewValue::Structures(vec![entry(None, fields)]);
    let person = |fields| {
        let terms = NewValue::Structures(vec![entry(None, fields)]);
        let characteristic = field("Iptc4xmpExt:PersonCharacteristic", terms);
        NewValue::Structures(vec![entry(None, vec![characteristic])])
    };
    let twice = languages(&[("en", "a"), ("EN", "b")]);
    for (id, value, expected) in [
        // Another kind.
        (KEYWORDS, a(), ChangeRefusal::List),
        (KEYWORDS, languages(&[("en", "a")]), ChangeRefusal::List),
        ("lr:hierarchicalSubject", a(), ChangeRefusal::List),
        (TITLE, list(&["a"]), ChangeRefusal::Languages),
        (CONTACT, places(vec![city("a")]), ChangeRefusal::Structure),
        (
            SHOWN,
            NewValue::Structure(vec![city("a")]),
            ChangeRefusal::Structures,
        ),
        ("xmp:Rating", list(&["1"]), ChangeRefusal::OneText),
        ("exif:Exempel", list(&["1"]), ChangeRefusal::OneText),
        (
            SHOWN,
            places(vec![field("Iptc4xmpExt:City", list(&["a"]))]),
            ChangeRefusal::OneText,
        ),
        (
            ARTWORK,
            artwork(vec![field("Iptc4xmpExt:AOTitle", a())]),
            ChangeRefusal::Languages,
        ),
        // Fields.
        (
            SHOWN,
            places(vec![field("e:City", a())]),
            ChangeRefusal::UnknownField,
        ),
        (
            SHOWN,
            places(vec![field("Iptc4xmpExt:AOTitle", a())]),
            ChangeRefusal::UnknownField,
        ),
        (
            SHOWN,
            places(vec![city("a"), city("b")]),
            ChangeRefusal::RepeatedField,
        ),
        (
            SHOWN,
            places(vec![city("a"), kept("Iptc4xmpExt:City")]),
            ChangeRefusal::RepeatedField,
        ),
        (
            SHOWN,
            places(vec![kept("Iptc4xmpExt:City")]),
            ChangeRefusal::NoKeptField,
        ),
        (
            PERSONS,
            person(vec![kept("Iptc4xmpExt:CvId")]),
            ChangeRefusal::NoKeptField,
        ),
        (
            PERSONS,
            person(vec![field("Iptc4xmpExt:City", a())]),
            ChangeRefusal::UnknownField,
        ),
        // Empty ones.
        ("xmp:Label", text(""), ChangeRefusal::EmptyText),
        (KEYWORDS, list(&[]), ChangeRefusal::EmptyList),
        (KEYWORDS, list(&["a", ""]), ChangeRefusal::EmptyText),
        (TITLE, languages(&[]), ChangeRefusal::EmptyList),
        (TITLE, languages(&[("en", "")]), ChangeRefusal::EmptyText),
        (
            SHOWN,
            NewValue::Structures(vec![]),
            ChangeRefusal::EmptyList,
        ),
        (SHOWN, places(vec![]), ChangeRefusal::EmptyStructure),
        (
            CONTACT,
            NewValue::Structure(vec![]),
            ChangeRefusal::EmptyStructure,
        ),
        (PERSONS, person(vec![]), ChangeRefusal::EmptyStructure),
        (SHOWN, places(vec![city("")]), ChangeRefusal::EmptyText),
        (
            PERSONS,
            person(vec![field("Iptc4xmpExt:CvTermName", languages(&[]))]),
            ChangeRefusal::EmptyList,
        ),
        // Texts and languages.
        (
            KEYWORDS,
            list(&["a\u{1}"]),
            ChangeRefusal::ForbiddenCharacter,
        ),
        (
            TITLE,
            languages(&[("en", "\0")]),
            ChangeRefusal::ForbiddenCharacter,
        ),
        (
            SHOWN,
            places(vec![city("\u{ffff}")]),
            ChangeRefusal::ForbiddenCharacter,
        ),
        (TITLE, languages(&[("", "a")]), ChangeRefusal::WrongLanguage),
        (
            TITLE,
            languages(&[("en_GB", "a")]),
            ChangeRefusal::WrongLanguage,
        ),
        (
            TITLE,
            languages(&[("en\"", "a")]),
            ChangeRefusal::WrongLanguage,
        ),
        (
            TITLE,
            languages(&[("å", "a")]),
            ChangeRefusal::WrongLanguage,
        ),
        (TITLE, twice.clone(), ChangeRefusal::RepeatedLanguage),
        (
            PERSONS,
            person(vec![field("Iptc4xmpExt:CvTermName", twice)]),
            ChangeRefusal::RepeatedLanguage,
        ),
        // Old entries.
        (
            SHOWN,
            NewValue::Structures(vec![entry(Some(0), vec![city("a")])]),
            ChangeRefusal::NoOldEntry,
        ),
        (
            SHOWN,
            NewValue::Structures(vec![
                entry(Some(0), vec![city("a")]),
                entry(Some(0), vec![city("b")]),
            ]),
            ChangeRefusal::RepeatedEntry,
        ),
        // Image regions.
        (
            "Iptc4xmpExt:ImageRegion",
            places(vec![field("Iptc4xmpExt:rId", a())]),
            ChangeRefusal::NotWritten,
        ),
    ] {
        assert_eq!(refused(&old, id, &value), expected, "{id} {value:?}");
        let new = new_sidecar(&[give(id, &value)]);
        assert_eq!(reason(new, id), expected, "{id} {value:?}");
    }
    let regions = "Iptc4xmpExt:ImageRegion";
    assert_eq!(
        reason(read(&old).change(&[remove(regions)]), regions),
        ChangeRefusal::NotWritten
    );
    // An old entry inside a new one, and one past the end.
    let text = frame(PLACES);
    for value in [
        NewValue::Structures(vec![entry(Some(3), vec![city("a")])]),
        NewValue::Structures(vec![
            entry(Some(0), vec![city("a")]),
            entry(Some(usize::MAX), vec![city("a")]),
        ]),
    ] {
        assert_eq!(refused(&text, SHOWN, &value), ChangeRefusal::NoOldEntry);
    }
}

#[test]
fn another_form_in_the_file_is_refused() {
    let bag = |items: &str| format!("<rdf:Bag>{items}</rdf:Bag>");
    let one = "<rdf:li>a</rdf:li>";
    let place =
        "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>a</Iptc4xmpExt:City></rdf:li>";
    let places = NewValue::Structures(vec![entry(None, vec![city("b")])]);
    let contact = NewValue::Structure(vec![field("Iptc4xmpCore:CiAdrCity", text("b"))]);
    let title = languages(&[("x-default", "b")]);
    for (id, content, value) in [
        (KEYWORDS, "a".to_owned(), list(&["b"])),
        (KEYWORDS, String::new(), list(&["b"])),
        (KEYWORDS, format!("<rdf:Alt>{one}</rdf:Alt>"), list(&["b"])),
        (KEYWORDS, bag(&format!("{one}{place}")), list(&["b"])),
        (
            KEYWORDS,
            bag(&format!("<rdf:li>{}</rdf:li>", bag(one))),
            list(&["b"]),
        ),
        (TITLE, "a".to_owned(), title.clone()),
        (TITLE, bag(one), title.clone()),
        (TITLE, format!("<rdf:Alt>{one}</rdf:Alt>"), title.clone()),
        (CONTACT, "a".to_owned(), contact.clone()),
        (CONTACT, String::new(), contact.clone()),
        (CONTACT, bag(place), contact.clone()),
        (SHOWN, bag(one), places.clone()),
        (SHOWN, bag(&format!("{place}<rdf:li/>")), places.clone()),
        (SHOWN, format!("<rdf:Alt>{place}</rdf:Alt>"), places.clone()),
    ] {
        let text = with(IPTC, &format!("<{id}>{content}</{id}>"));
        let answer = refused(&text, id, &value);
        assert_eq!(answer, ChangeRefusal::OtherForm, "{id} {content}");
        // It can be removed all the same.
        assert_eq!(changed(&text, &[remove(id)]), with(IPTC, ""));
    }
    // An attribute where the table has a list.
    let text = with("dc:subject=\"a\"", "");
    assert_eq!(
        refused(&text, KEYWORDS, &list(&["a"])),
        ChangeRefusal::OtherForm
    );
    assert_eq!(
        changed(&text, &[remove(KEYWORDS)]),
        with("", "").replace("\"\" >", "\"\">")
    );

    // Unchangeable, also when it is to be removed: a keyword with a qualifier, a comment.
    let qualified =
        "<rdf:li rdf:parseType=\"Resource\"><rdf:value>a</rdf:value><e:q>1</e:q></rdf:li>";
    for (content, expected) in [
        (qualified, Unchangeable::Qualifier),
        ("<!-- a --><rdf:li>a</rdf:li>", Unchangeable::Comment),
        ("<rdf:li xml:lang=\"en\">a</rdf:li>", Unchangeable::Language),
    ] {
        let text = with("", &format!("<dc:subject>{}</dc:subject>", bag(content)));
        let expected = ChangeRefusal::Unchangeable(expected);
        assert_eq!(refused(&text, KEYWORDS, &list(&["a"])), expected);
        assert_eq!(
            reason(read(&text).change(&[remove(KEYWORDS)]), KEYWORDS),
            expected
        );
    }

    // Deep in a structure, only for the field that gets another value.
    let text = with(
        IPTC,
        &format!(
            "<{SHOWN}><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
             <Iptc4xmpExt:LocationName>a</Iptc4xmpExt:LocationName>\
             <Iptc4xmpExt:City><rdf:Bag/></Iptc4xmpExt:City>\
             </rdf:li></rdf:Bag></{SHOWN}>"
        ),
    );
    let name = || field("Iptc4xmpExt:LocationName", languages(&[("x-default", "a")]));
    let given = |fields| NewValue::Structures(vec![entry(Some(0), fields)]);
    let answer = refused(&text, SHOWN, &given(vec![name(), kept("Iptc4xmpExt:City")]));
    assert_eq!(answer, ChangeRefusal::OtherForm);
    let answer = refused(&text, SHOWN, &given(vec![city("a")]));
    assert_eq!(answer, ChangeRefusal::NotOneText);
    assert_eq!(
        changed(
            &text,
            &[give(SHOWN, &given(vec![kept("Iptc4xmpExt:LocationName")]))]
        ),
        replaced(&text, "<Iptc4xmpExt:City><rdf:Bag/></Iptc4xmpExt:City>", "")
    );
}

#[test]
fn elements_that_close_themselves_are_opened() {
    let after = |properties: &str, id: &str, value: &NewValue| {
        let new = changed(&with(IPTC, properties), &[give(id, value)]);
        assert_eq!(changed(&new, &[give(id, &as_read(value))]), new);
        new
    };
    assert_eq!(
        after(
            "<dc:subject><rdf:Bag/></dc:subject>",
            KEYWORDS,
            &list(&["a", "b"])
        ),
        with(
            IPTC,
            "<dc:subject><rdf:Bag><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag></dc:subject>"
        )
    );
    assert_eq!(
        after(
            "<dc:subject><rdf:Bag></rdf:Bag></dc:subject>",
            KEYWORDS,
            &list(&["a"])
        ),
        with(
            IPTC,
            "<dc:subject><rdf:Bag><rdf:li>a</rdf:li></rdf:Bag></dc:subject>"
        )
    );
    assert_eq!(
        after(
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\"/></rdf:Alt></dc:title>",
            TITLE,
            &languages(&[("x-default", "a")])
        ),
        with(
            IPTC,
            "<dc:title><rdf:Alt><rdf:li xml:lang=\"x-default\">a</rdf:li></rdf:Alt></dc:title>"
        )
    );
    let contact = NewValue::Structure(vec![field("Iptc4xmpCore:CiAdrCity", text("a"))]);
    let value = "<Iptc4xmpCore:CiAdrCity>a</Iptc4xmpCore:CiAdrCity>";
    for old in [
        format!("<{CONTACT} rdf:parseType=\"Resource\"/>"),
        format!("<{CONTACT} rdf:parseType=\"Resource\"><Iptc4xmpCore:CiAdrCity/></{CONTACT}>"),
    ] {
        assert_eq!(
            after(&old, CONTACT, &contact),
            with(
                IPTC,
                &format!("<{CONTACT} rdf:parseType=\"Resource\">{value}</{CONTACT}>")
            )
        );
    }
    assert_eq!(
        after(
            &format!("<{CONTACT}><rdf:Description/></{CONTACT}>"),
            CONTACT,
            &contact
        ),
        with(
            IPTC,
            &format!("<{CONTACT}><rdf:Description>{value}</rdf:Description></{CONTACT}>")
        )
    );
}

#[test]
fn every_encoding_and_line_end_is_kept() {
    let old = frame(PLACES).replace('\n', "\r\n");
    let new = NewValue::Structures(vec![
        entry(Some(1), vec![city("𝄞 å")]),
        entry(None, vec![city("北")]),
    ]);
    let title = languages(&[("sv", "å\n𝄞")]);
    let expected = frame(
        r#"   <Iptc4xmpExt:LocationShown>
    <rdf:Bag>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>𝄞 å</Iptc4xmpExt:City>
      <e:note>second</e:note>
     </rdf:li>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:City>北</Iptc4xmpExt:City>
     </rdf:li>
    </rdf:Bag>
   </Iptc4xmpExt:LocationShown>
   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="sv">å|𝄞</rdf:li>
    </rdf:Alt>
   </dc:title>"#,
    )
    .replace('\n', "\r\n")
    .replace('|', "\n");
    for encoding in [
        Encoding::Utf8 {
            byte_order_mark: false,
        },
        Encoding::Utf8 {
            byte_order_mark: true,
        },
        Encoding::Utf16Le,
        Encoding::Utf16Be,
    ] {
        let build = SidecarBuild::read(&encoding.encode(&old)).unwrap();
        let bytes = build
            .change(&[give(SHOWN, &new), give(TITLE, &title)])
            .unwrap();
        assert!(bytes == encoding.encode(&expected), "{encoding:?}");
        check_places(&SidecarBuild::read(&bytes).unwrap(), &bytes);
    }
}

/// A place with one known field, one that may be removed, and something else between them.
fn place_with(attributes: &str, unknown: &str, last: &str) -> String {
    with(
        IPTC,
        &format!(
            "<{SHOWN}><rdf:Bag><rdf:li rdf:parseType=\"Resource\"{attributes}>\
             <Iptc4xmpExt:City>a</Iptc4xmpExt:City>{unknown}{last}</rdf:li></rdf:Bag></{SHOWN}>"
        ),
    )
}

#[test]
fn an_unknown_field_stays() {
    let gone = "<Iptc4xmpExt:WorldRegion>w</Iptc4xmpExt:WorldRegion>";
    let come = "<Iptc4xmpExt:CountryName>c</Iptc4xmpExt:CountryName>";
    let new = NewValue::Structures(vec![entry(
        Some(0),
        vec![city("a"), field("Iptc4xmpExt:CountryName", text("c"))],
    )]);
    for (attributes, unknown) in [
        ("", "<e:note>x &#38; y</e:note>"),
        ("", "<e:note/>"),
        (
            "",
            "<e:note rdf:parseType=\"Resource\"><e:a>1</e:a></e:note>",
        ),
        ("", "<e:note e:a=\"1\"/>"),
        ("", "<e:note><rdf:Seq><rdf:li>1</rdf:li></rdf:Seq></e:note>"),
        ("", "<f:note xmlns:f=\"http://example.com/f/\">1</f:note>"),
        (" xmlns:f=\"http://example.com/f/\"", "<f:note>1</f:note>"),
        // The table's name in another namespace, and a name of another structure.
        ("", "<e:City>1</e:City>"),
        ("", "<Iptc4xmpExt:AOTitle>1</Iptc4xmpExt:AOTitle>"),
    ] {
        assert_eq!(
            changed(&place_with(attributes, unknown, gone), &[give(SHOWN, &new)]),
            place_with(attributes, unknown, come),
            "{unknown}"
        );
    }
    // Declared on the list.
    let on_list = |last| {
        place_with("", "<f:note>1</f:note>", last)
            .replace("<rdf:Bag>", "<rdf:Bag xmlns:f=\"http://example.com/f/\">")
    };
    assert_eq!(changed(&on_list(gone), &[give(SHOWN, &new)]), on_list(come));

    // In a structure inside an entry, which gets another place inside its own entry too.
    let person = |terms: &str| {
        with(
            IPTC,
            &format!(
                "<{PERSONS}><rdf:Bag><rdf:li rdf:parseType=\"Resource\">\
                 <Iptc4xmpExt:PersonCharacteristic><rdf:Bag>{terms}</rdf:Bag>\
                 </Iptc4xmpExt:PersonCharacteristic></rdf:li></rdf:Bag></{PERSONS}>"
            ),
        )
    };
    let term = |id: &str, note: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><e:note>{note}</e:note>\
             <Iptc4xmpExt:CvId>{id}</Iptc4xmpExt:CvId></rdf:li>"
        )
    };
    let id = |id| vec![field("Iptc4xmpExt:CvId", text(id))];
    let terms = NewValue::Structures(vec![entry(Some(1), id("b")), entry(Some(0), id("c"))]);
    let new = NewValue::Structures(vec![entry(
        Some(0),
        vec![field("Iptc4xmpExt:PersonCharacteristic", terms)],
    )]);
    assert_eq!(
        changed(
            &person(&format!("{}{}", term("a", "1"), term("b", "2"))),
            &[give(PERSONS, &new)]
        ),
        person(&format!("{}{}", term("b", "2"), term("c", "1")))
    );
}

#[test]
fn a_structure_may_have_only_unknown_fields_left() {
    let note = "<e:note>x</e:note>";
    let old = |city: &str| {
        place_with("", note, "").replace("<Iptc4xmpExt:City>a</Iptc4xmpExt:City>", city)
    };
    let empty = NewValue::Structures(vec![entry(Some(0), vec![])]);
    let text = old("<Iptc4xmpExt:City>a</Iptc4xmpExt:City>");
    assert_eq!(changed(&text, &[give(SHOWN, &empty)]), old(""));
    assert_eq!(changed(&old(""), &[give(SHOWN, &empty)]), old(""));
    let known = place_with("", "", "");
    assert_eq!(
        refused(&known, SHOWN, &empty),
        ChangeRefusal::EmptyStructure
    );

    let person = |id: &str| {
        let fields = format!("<rdf:Description {id}>{note}</rdf:Description>");
        let item = format!("<rdf:li>{fields}</rdf:li>");
        with(
            IPTC,
            &format!("<{PERSONS}><rdf:Bag>{item}</rdf:Bag></{PERSONS}>"),
        )
    };
    let text = person("Iptc4xmpExt:PersonName=\"a\" e:a=\"1\"");
    assert_eq!(
        changed(&text, &[give(PERSONS, &empty)]),
        person("e:a=\"1\"")
    );

    let contact = |city: &str| with(IPTC, &format!("<{CONTACT} {city}e:note=\"x\"/>"));
    assert_eq!(
        changed(
            &contact("Iptc4xmpCore:CiAdrCity=\"a\" "),
            &[give(CONTACT, &NewValue::Structure(vec![]))]
        ),
        contact("")
    );
}

#[test]
fn places_that_look_the_same_keep_their_own_details() {
    let item = |note: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>a</Iptc4xmpExt:City>\
             <e:note>{note}</e:note></rdf:li>"
        )
    };
    let places = |notes: &[&str]| {
        let items: String = notes.iter().map(|note| item(note)).collect();
        with(
            IPTC,
            &format!("<{SHOWN}><rdf:Seq>{items}</rdf:Seq></{SHOWN}>"),
        )
    };
    let new = |from: &[Option<usize>]| {
        NewValue::Structures(
            from.iter()
                .map(|from| entry(*from, vec![city("a")]))
                .collect(),
        )
    };
    let old = places(&["1", "2"]);
    assert_eq!(
        changed(&old, &[give(SHOWN, &new(&[Some(1), Some(0)]))]),
        places(&["2", "1"])
    );
    assert_eq!(
        changed(&old, &[give(SHOWN, &new(&[Some(1)]))]),
        places(&["2"])
    );
    // The same known value but not said to come from the old one: the old one goes.
    let plain =
        "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>a</Iptc4xmpExt:City></rdf:li>";
    assert_eq!(
        changed(&old, &[give(SHOWN, &new(&[None, Some(1)]))]),
        replaced(&old, &item("1"), plain)
    );
}

#[test]
fn a_kept_field_stays_as_it_is() {
    let artwork = |source: &str| {
        with(
            IPTC,
            &format!(
                "<{ARTWORK}><rdf:Bag><rdf:li>\
                 <rdf:Description Iptc4xmpExt:AODateCreated=\"igår\" {source}>\
                 <Iptc4xmpExt:AOTitle>utan språk</Iptc4xmpExt:AOTitle></rdf:Description>\
                 </rdf:li></rdf:Bag></{ARTWORK}>"
            ),
        )
    };
    let new = NewValue::Structures(vec![entry(
        Some(0),
        vec![
            kept("Iptc4xmpExt:AOTitle"),
            field("Iptc4xmpExt:AOSource", text("ny")),
            kept("Iptc4xmpExt:AODateCreated"),
        ],
    )]);
    assert_eq!(
        changed(&artwork("Iptc4xmpExt:AOSource='a'"), &[give(ARTWORK, &new)]),
        artwork("Iptc4xmpExt:AOSource='ny'")
    );
    // Not there.
    let text = artwork("");
    let missing = NewValue::Structures(vec![entry(Some(0), vec![kept("Iptc4xmpExt:AOSource")])]);
    assert_eq!(
        refused(&text, ARTWORK, &missing),
        ChangeRefusal::NoKeptField
    );
}

#[test]
fn a_field_that_is_an_attribute_gets_its_prefix_declared_beside_it() {
    let ext = "xmlns:i=\"http://iptc.org/std/Iptc4xmpExt/2008-02-29/\"";
    let places = |fields: &str| {
        with(
            &format!("{ext} xmlns:exif=\"http://example.com/f/\""),
            &format!("<i:LocationShown><rdf:Bag><rdf:li {fields}/></rdf:Bag></i:LocationShown>"),
        )
    };
    let new = |more: NewField| NewValue::Structures(vec![entry(Some(0), vec![city("a"), more])]);
    // The usual prefix is taken.
    let latitude = field("exif:GPSLatitude", text("59,19.5N"));
    assert_eq!(
        changed(
            &places("i:City=\"a\" e:n=\"1\""),
            &[give(SHOWN, &new(latitude))]
        ),
        places(
            "i:City=\"a\" e:n=\"1\" xmlns:exif1=\"http://ns.adobe.com/exif/1.0/\" \
             exif1:GPSLatitude=\"59,19.5N\""
        )
    );
    // Not one text.
    let name = field("Iptc4xmpExt:LocationName", languages(&[("x-default", "a")]));
    assert_eq!(
        refused(&places("i:City=\"a\""), SHOWN, &new(name)),
        ChangeRefusal::AttributeField
    );
}

#[test]
fn inside_a_structure_the_languages_given_are_all() {
    let place = |languages: &str| {
        let name = format!(
            "<Iptc4xmpExt:LocationName><rdf:Alt>{languages}</rdf:Alt></Iptc4xmpExt:LocationName>"
        );
        place_with("", &name, "")
    };
    let li =
        |language: &str, text: &str| format!("<rdf:li xml:lang=\"{language}\">{text}</rdf:li>");
    let name = languages(&[("fr", "d"), ("x-default", "c"), ("SV", "ny")]);
    let new = NewValue::Structures(vec![entry(
        Some(0),
        vec![city("a"), field("Iptc4xmpExt:LocationName", name)],
    )]);
    assert_eq!(
        changed(
            &place(&(li("en", "a") + &li("sv", "b"))),
            &[give(SHOWN, &new)]
        ),
        place(&(li("x-default", "c") + &li("sv", "ny") + &li("fr", "d")))
    );
}

#[test]
fn a_language_from_above_stops_what_is_added() {
    let description = "<rdf:Description rdf:about=\"\" xml:lang=\"en\">\
                       <dc:subject><rdf:Bag><rdf:li>a</rdf:li></rdf:Bag></dc:subject></rdf:Description>";
    let text = in_rdf(description);
    assert_eq!(
        refused(&text, TITLE, &languages(&[("en", "a")])),
        ChangeRefusal::NoPlace
    );
    assert_eq!(
        refused(&text, KEYWORDS, &list(&["b"])),
        ChangeRefusal::Unchangeable(Unchangeable::InheritedLanguage)
    );
}

#[test]
fn only_what_must_move_is_written_anew() {
    let keywords = |texts: &[&str]| {
        let items: String = texts
            .iter()
            .map(|text| format!("\n  <rdf:li>{text}</rdf:li>"))
            .collect();
        with(
            "",
            &format!("<dc:subject><rdf:Bag>{items}\n </rdf:Bag></dc:subject>"),
        )
    };
    let old = keywords(&["a", "b", "c", "b", "d"]);
    for new in [
        &["a", "b", "c", "b", "d", "e"][..],
        &["e", "a", "b", "c", "b", "d"],
        &["a", "b", "e", "c", "b", "d"],
        &["d", "a", "b", "c", "b"],
        &["b", "b", "b"],
        &["d", "c", "b", "a"],
        &["e", "f"],
        &["c"],
    ] {
        let after = changed(&old, &[give(KEYWORDS, &list(new))]);
        assert_eq!(after, keywords(new));
        assert_eq!(changed(&after, &[give(KEYWORDS, &list(new))]), after);
    }
}

const FAULTY: &str =
    "<dc:subject><rdf:Bag><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Bag></dc:subject>";

#[test]
fn the_check_finds_a_wrong_list() {
    let old = with("", &format!("{FAULTY}<e:a>1</e:a>"));
    let new = list(&["a", "c"]);
    let answer = |to: &str| {
        let part = ("<rdf:Bag>", "<rdf:li>a</rdf:li><rdf:li>b</rdf:li>", to);
        checked(&old, &[give(KEYWORDS, &new)], &[part])
    };
    let (a, c) = ("<rdf:li>a</rdf:li>", "<rdf:li>c</rdf:li>");
    assert_eq!(answer(&format!("{a}{c}")), Ok(()));
    assert_eq!(answer(&format!("{a} {c}")), Ok(()));
    for wrong in [
        a.to_owned(),
        format!("{c}{a}"),
        format!("{a}{c}{c}"),
        format!("{a}<rdf:li>C</rdf:li>"),
        format!("{a}<!-- a -->{c}"),
        format!("{a}<rdf:li><![CDATA[c]]></rdf:li>"),
        format!("{a}<rdf:li xml:lang=\"en\">c</rdf:li>"),
        format!("{a}text{c}"),
        String::new(),
    ] {
        assert_eq!(answer(&wrong), Err(CheckFault::Value), "{wrong}");
    }
    // Another kind of list, or a declaration lost from it.
    let bag = |from, to| {
        let old = with("", &FAULTY.replace("<rdf:Bag>", "<rdf:Bag xmlns:f=\"a\">"));
        let whole = FAULTY.replace("<rdf:Bag>", "<rdf:Bag xmlns:f=\"a\">");
        let inner = whole
            .strip_prefix("<dc:subject>")
            .and_then(|inner| inner.strip_suffix("</dc:subject>"))
            .unwrap()
            .to_owned();
        let new = inner.replace("<rdf:li>b<", "<rdf:li>c<").replace(from, to);
        let changes = list(&["a", "c"]);
        checked(&old, &[give(KEYWORDS, &changes)], &[("", &inner, &new)])
    };
    assert_eq!(bag("", ""), Ok(()));
    assert_eq!(bag("rdf:Bag", "rdf:Seq"), Err(CheckFault::Detail));
    assert_eq!(bag(" xmlns:f=\"a\"", ""), Err(CheckFault::Detail));

    // A place outside the property, though the property is right.
    let right = (
        "<rdf:Bag>",
        "<rdf:li>a</rdf:li><rdf:li>b</rdf:li>",
        "<rdf:li>a</rdf:li><rdf:li>c</rdf:li>",
    );
    let changes = [give(KEYWORDS, &new)];
    assert_eq!(
        checked(&old, &changes, &[right, ("</dc:subject>", "", " ")]),
        Err(CheckFault::Place)
    );
    assert_eq!(
        checked(
            &old,
            &changes,
            &[("", FAULTY, &FAULTY.replace("<rdf:li>b", "<rdf:li>c"))]
        ),
        Err(CheckFault::Place)
    );
    assert_eq!(
        checked(&old, &changes, &[right, ("<e:a>", "1", "2")]),
        Err(CheckFault::OtherProperty)
    );
    // Not changed at all, or lost.
    assert_eq!(checked(&old, &changes, &[]), Err(CheckFault::Value));
    assert_eq!(
        checked(&old, &changes, &[("", FAULTY, "")]),
        Err(CheckFault::Value)
    );
    // An added one of the wrong kind.
    let empty = with("", "");
    for (array, expected) in [("Bag", Ok(())), ("Seq", Err(CheckFault::Value))] {
        let to = format!("<dc:subject><rdf:{array}>{a}{c}</rdf:{array}></dc:subject>");
        let part = ("<rdf:Description rdf:about=\"\" >", "", to.as_str());
        assert_eq!(checked(&empty, &changes, &[part]), expected);
    }
}

#[test]
fn the_check_finds_a_wrong_language() {
    let li =
        |language: &str, text: &str| format!("<rdf:li xml:lang=\"{language}\">{text}</rdf:li>");
    let inner = li("en", "a") + &li("sv", "b") + &li("de", "c");
    let old = with(
        "",
        &format!("<dc:title><rdf:Alt>{inner}</rdf:Alt></dc:title>"),
    );
    let new = languages(&[("sv", "ny"), ("fr", "d"), ("x-default", "e")]);
    let answer = |to: &[String]| {
        let part = ("<rdf:Alt>", inner.as_str(), &*to.concat());
        checked(&old, &[give(TITLE, &new)], &[part])
    };
    let (x, en, sv) = (li("x-default", "e"), li("en", "a"), li("sv", "ny"));
    let (de, fr) = (li("de", "c"), li("fr", "d"));
    let right = [x.clone(), en.clone(), sv.clone(), de.clone(), fr.clone()];
    assert_eq!(answer(&right), Ok(()));
    let with_one = |number: usize, other: String| {
        let mut wrong = right.clone();
        wrong[number] = other;
        wrong
    };
    // Lost, moved, changed in case, in text or in the way it is written, or not as asked for.
    for wrong in [
        with_one(1, String::new()),
        with_one(3, String::new()),
        with_one(0, String::new()),
        with_one(4, String::new()),
        [x.clone(), sv.clone(), en.clone(), de.clone(), fr.clone()],
        [x.clone(), de.clone(), sv.clone(), en.clone(), fr.clone()],
        [en.clone(), x, sv, de, fr.clone()],
        with_one(1, li("EN", "a")),
        with_one(2, li("SV", "ny")),
        with_one(1, li("en", "A")),
        with_one(1, li("en", "&#97;")),
        with_one(1, en.replace('"', "'")),
        with_one(4, fr + &li("fi", "f")),
        with_one(4, li("FR", "d")),
        with_one(2, li("sv", "b")),
    ] {
        let found = answer(&wrong);
        assert!(
            matches!(found, Err(CheckFault::Value | CheckFault::Detail)),
            "{found:?} {wrong:?}"
        );
    }
}

#[test]
fn the_check_finds_a_wrong_structure() {
    let li = |city: &str, more: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>{city}</Iptc4xmpExt:City>\
             <Iptc4xmpExt:WorldRegion>w</Iptc4xmpExt:WorldRegion>{more}</rdf:li>"
        )
    };
    let (one, two) = ("<e:note>1</e:note>", "<e:note>2</e:note>");
    let inner = li("a", one) + &li("b", two);
    let old = with(
        IPTC,
        &format!("<{SHOWN}><rdf:Bag>{inner}</rdf:Bag></{SHOWN}>"),
    );
    // They change place, the region of the first is kept, that of the second goes.
    let new = NewValue::Structures(vec![
        entry(Some(1), vec![city("b")]),
        entry(Some(0), vec![city("c"), kept("Iptc4xmpExt:WorldRegion")]),
    ]);
    let answer = |to: &str| {
        let part = ("<rdf:Bag>", inner.as_str(), to);
        checked(&old, &[give(SHOWN, &new)], &[part])
    };
    let region = "<Iptc4xmpExt:WorldRegion>w</Iptc4xmpExt:WorldRegion>";
    let first = li("b", two).replace(region, "");
    let second = li("c", one);
    let right = format!("{first}{second}");
    assert_eq!(answer(&right), Ok(()));
    for (from, to, expected) in [
        // Unknown: lost, changed, written in another way, doubled, or new.
        (two, "", CheckFault::Detail),
        (two, "<e:note>3</e:note>", CheckFault::Detail),
        (two, "<e:note>&#50;</e:note>", CheckFault::Detail),
        (
            two,
            "<e:note>2</e:note><e:more>1</e:more>",
            CheckFault::Detail,
        ),
        (two, "<e:Note>2</e:Note>", CheckFault::Detail),
        // Its prefix means something else.
        (
            "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>b",
            "<rdf:li xmlns:e=\"http://example.com/f/\" rdf:parseType=\"Resource\"><Iptc4xmpExt:City>b",
            CheckFault::Detail,
        ),
        // Kept: lost or changed.
        (region, "", CheckFault::Detail),
        (
            region,
            "<Iptc4xmpExt:WorldRegion>x</Iptc4xmpExt:WorldRegion>",
            CheckFault::Detail,
        ),
        // Known: another value, lost, or one that was to go.
        (
            "<Iptc4xmpExt:City>c",
            "<Iptc4xmpExt:City>a",
            CheckFault::Value,
        ),
        (
            "<Iptc4xmpExt:City>b</Iptc4xmpExt:City>",
            "",
            CheckFault::Detail,
        ),
        (
            "<Iptc4xmpExt:City>b</Iptc4xmpExt:City>",
            "<Iptc4xmpExt:City>b</Iptc4xmpExt:City>\
             <Iptc4xmpExt:CountryName>c</Iptc4xmpExt:CountryName>",
            CheckFault::Detail,
        ),
        (two, &format!("<!-- a -->{two}"), CheckFault::Value),
    ] {
        let wrong = replaced(&right, from, to);
        assert_eq!(answer(&wrong), Err(expected), "{from} -> {to}");
    }
    // The unknown fields change entry, the entries keep their old order, one is lost or doubled.
    let swapped = right
        .replace(two, "<x/>")
        .replace(one, two)
        .replace("<x/>", one);
    assert_eq!(answer(&swapped), Err(CheckFault::Detail));
    assert!(answer(&format!("{second}{first}")).is_err());
    assert_eq!(answer(&first), Err(CheckFault::Value));
    assert_eq!(answer(&format!("{right}{second}")), Err(CheckFault::Value));
    // Another form.
    let other = replaced(
        &right,
        &first,
        &format!(
            "<rdf:li><rdf:Description><Iptc4xmpExt:City>b</Iptc4xmpExt:City>{two}\
             </rdf:Description></rdf:li>"
        ),
    );
    assert_eq!(answer(&other), Err(CheckFault::Detail));
}

#[test]
fn the_check_finds_a_wrong_attribute_of_a_structure() {
    let contact = |attributes: &str| format!("<{CONTACT} {attributes}/>");
    let old = with(
        IPTC,
        &contact("Iptc4xmpCore:CiAdrCity=\"a\" e:n=\"1\" xmlns:f=\"a\""),
    );
    let new = NewValue::Structure(vec![field("Iptc4xmpCore:CiAdrCity", text("b"))]);
    let answer = |to: &str| {
        let from = "Iptc4xmpCore:CiAdrCity=\"a\" e:n=\"1\" xmlns:f=\"a\"";
        checked(
            &old,
            &[give(CONTACT, &new)],
            &[("CreatorContactInfo ", from, to)],
        )
    };
    let known = "Iptc4xmpCore:CiAdrCity=\"b\"";
    assert_eq!(answer(&format!("{known} e:n=\"1\" xmlns:f=\"a\"")), Ok(()));
    assert_eq!(
        answer(&format!("{known} e:n=\"1\" xmlns:f=\"a\" xmlns:g=\"b\"")),
        Ok(())
    );
    for wrong in [
        format!("{known} xmlns:f=\"a\""),
        format!("{known} e:n=\"1\""),
        format!("{known} e:n=\"1\" xmlns:f=\"b\""),
        format!("{known} e:n='1' xmlns:f=\"a\""),
        format!("{known} e:n=\"2\" xmlns:f=\"a\""),
        format!("e:n=\"1\" {known} xmlns:f=\"a\""),
        format!("{known} e:n=\"1\" xmlns:f=\"a\" xmlns:e=\"b\""),
        format!("{known} e:n=\"1\" e:m=\"1\" xmlns:f=\"a\""),
    ] {
        assert_eq!(answer(&wrong), Err(CheckFault::Detail), "{wrong}");
    }
}

#[test]
fn the_check_finds_a_wrong_removal() {
    let bag = format!("{FAULTY}<!-- a --><e:a>1</e:a>");
    let old = with("", &bag);
    assert_eq!(
        checked(&old, &[remove(KEYWORDS)], &[("", FAULTY, "")]),
        Ok(())
    );
    let more = format!("{FAULTY}<!-- a -->");
    assert_eq!(
        checked(&old, &[remove(KEYWORDS)], &[("", &more, "")]),
        Err(CheckFault::Place)
    );
    // A property that the table has as one text is not removed when it is something else.
    let label = "<xmp:Label><rdf:Bag/></xmp:Label>";
    assert_eq!(
        checked(&with("", label), &[remove("xmp:Label")], &[("", label, "")]),
        Err(CheckFault::OtherProperty)
    );
}

/// The changes compared with ExifTool, as they are given here and as RawStride's plan has them.
struct Compared {
    name: &'static str,
    ours: Vec<(&'static str, Option<NewValue>)>,
    plan: Vec<(&'static str, Option<Edited>)>,
}

const CREATED: &str = "Iptc4xmpExt:LocationCreated";
const NAMES: &str = "Iptc4xmpExt:PersonInImage";
const COMPARED: [&str; 8] = [
    KEYWORDS,
    TITLE,
    CONTACT,
    "dc:creator",
    CREATED,
    SHOWN,
    NAMES,
    PERSONS,
];

/// Seen with ExifTool 13.68 (`check.ps1` on GitHub, run 51530866475): with the arguments RawStride
/// makes today it writes every value below as it is given, also with `,`, `|`, `}` and a line break
/// in a structure, and lists it as the module reads it, in our files and in its own. In its own it
/// loses darktable's empty list, as in T693, and has its own `x:xmptk`; all else is as before.
fn compared() -> [Compared; 2] {
    let texts =
        |texts: &[&str]| Edited::List(texts.iter().map(|text| (*text).to_owned()).collect());
    let language = |entries: &[(&str, &str)]| {
        let owned = |(language, text): &(&str, &str)| ((*language).to_owned(), (*text).to_owned());
        Edited::LangAlt(LangAlt::from_entries(entries.iter().map(owned).collect()))
    };
    let fields = |fields: Vec<(&str, Edited)>| StructValue {
        fields: fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    };
    let one = |text: &str| Edited::Text(text.to_owned());

    let keywords = ["sjö", "a, b", "berg & <dal>", "北 𝄞"];
    let odd = "a, b} | [c]\n& \"d\"";
    let place_names = [("x-default", "Torget"), ("en", "The square")];
    let person = [("x-default", "Test Testsson")];
    let ours = vec![
        (KEYWORDS, list(&keywords)),
        (TITLE, languages(&[("x-default", "Ny <rubrik>")])),
        (
            CONTACT,
            NewValue::Structure(vec![
                field("Iptc4xmpCore:CiAdrCity", text("Ny stad")),
                field("Iptc4xmpCore:CiAdrCtry", text("Exempelland")),
            ]),
        ),
        ("dc:creator", list(&["Test Testsson", "Exempel"])),
        (
            CREATED,
            NewValue::Structures(vec![entry(
                None,
                vec![
                    city(odd),
                    field("exif:GPSLatitude", text("59,19.5N")),
                    field("exif:GPSLongitude", text("18,3.25W")),
                ],
            )]),
        ),
        (
            SHOWN,
            NewValue::Structures(vec![
                entry(
                    None,
                    vec![
                        field(
                            "Iptc4xmpExt:LocationId",
                            list(&["https://example.com/1", "https://example.com/2"]),
                        ),
                        field("Iptc4xmpExt:LocationName", languages(&place_names)),
                    ],
                ),
                entry(None, vec![city("B")]),
            ]),
        ),
        (NAMES, list(&["Test Testsson"])),
        (
            PERSONS,
            NewValue::Structures(vec![entry(
                None,
                vec![
                    field("Iptc4xmpExt:PersonName", languages(&person)),
                    field(
                        "Iptc4xmpExt:PersonCharacteristic",
                        NewValue::Structures(vec![entry(
                            None,
                            vec![field(
                                "Iptc4xmpExt:CvTermName",
                                languages(&[("x-default", "lång")]),
                            )],
                        )]),
                    ),
                ],
            )]),
        ),
    ];
    let plan = vec![
        (KEYWORDS, texts(&keywords)),
        (TITLE, language(&[("x-default", "Ny <rubrik>")])),
        (
            CONTACT,
            Edited::Struct(fields(vec![
                ("Iptc4xmpCore:CiAdrCity", one("Ny stad")),
                ("Iptc4xmpCore:CiAdrCtry", one("Exempelland")),
            ])),
        ),
        ("dc:creator", texts(&["Test Testsson", "Exempel"])),
        (
            CREATED,
            Edited::StructList(vec![fields(vec![
                ("Iptc4xmpExt:City", one(odd)),
                ("exif:GPSLatitude", Edited::Number("59.325".to_owned())),
                (
                    "exif:GPSLongitude",
                    Edited::Number("-18.0541666667".to_owned()),
                ),
            ])]),
        ),
        (
            SHOWN,
            Edited::StructList(vec![
                fields(vec![
                    (
                        "Iptc4xmpExt:LocationId",
                        texts(&["https://example.com/1", "https://example.com/2"]),
                    ),
                    ("Iptc4xmpExt:LocationName", language(&place_names)),
                ]),
                fields(vec![("Iptc4xmpExt:City", one("B"))]),
            ]),
        ),
        (NAMES, texts(&["Test Testsson"])),
        (
            PERSONS,
            Edited::StructList(vec![fields(vec![
                ("Iptc4xmpExt:PersonName", language(&person)),
                (
                    "Iptc4xmpExt:PersonCharacteristic",
                    Edited::StructList(vec![fields(vec![(
                        "Iptc4xmpExt:CvTermName",
                        language(&[("x-default", "lång")]),
                    )])]),
                ),
            ])]),
        ),
    ];
    [
        Compared {
            name: "set",
            ours: ours
                .into_iter()
                .map(|(id, value)| (id, Some(value)))
                .collect(),
            plan: plan
                .into_iter()
                .map(|(id, value)| (id, Some(value)))
                .collect(),
        },
        Compared {
            name: "removed",
            ours: COMPARED.map(|id| (id, None)).to_vec(),
            plan: COMPARED.map(|id| (id, None)).to_vec(),
        },
    ]
}

/// The arguments RawStride makes today for a sidecar.
fn arguments(compared: &Compared, file: &std::path::Path) -> Vec<String> {
    let mut metadata = Metadata::new();
    for (id, value) in &compared.plan {
        match value {
            Some(value) => metadata.set(id, value.clone()).unwrap(),
            None => metadata.clear(id).unwrap(),
        }
    }
    let state = FileState {
        kind: FileKind::Raw,
        iim_present: false,
        iim_charset: CodedCharset::Absent,
        iim_values: Vec::new(),
        digest: IimDigest::Missing,
        exif_present: ExifPresent::default(),
        xmp_present: XmpPresent::default(),
    };
    let plan = plan(&metadata, &state, WriteSettings::default()).unwrap();
    let mut args = plan.options;
    args.push("-overwrite_original".to_owned());
    args.extend(plan.args);
    args.push(file.to_string_lossy().into_owned());
    args
}

/// The tag's name, or a language of it.
fn is_of(tag: &str, id: &str) -> bool {
    let name = properties::property(id).unwrap().et_xmp.unwrap();
    tag.strip_prefix(name)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('-'))
}

#[test]
fn exiftool_finds_the_same_values_after_a_change() {
    let mut tool = exiftool();
    let folder = Folder::new("nested");
    let ours = folder.0.join("ours.xmp");
    let own = folder.0.join("exiftool.xmp");
    // Every sample is tried before the test fails, so that one run shows all the differences.
    let mut differences = Vec::new();
    let samples = SAMPLES.into_iter().chain([("golden", golden())]);
    for (name, old) in samples
        .map(|(name, text)| (name, Some(text)))
        .chain([("new", None)])
    {
        for compared in &compared() {
            if old.is_none() && compared.ours.iter().all(|(_, value)| value.is_none()) {
                continue;
            }
            let what = format!("{name}, {}", compared.name);
            let changes: Vec<_> = compared
                .ours
                .iter()
                .map(|(id, value)| match value {
                    Some(value) => give(id, value),
                    None => remove(id),
                })
                .collect();
            let _ = std::fs::remove_file(&own);
            let mut before = Map::new();
            let bytes = match old {
                Some(text) => {
                    std::fs::write(&own, text).unwrap();
                    match read_with_exiftool(&mut tool, &own) {
                        Ok(read) => before = read,
                        Err(error) => differences.push(format!("{what}: before: {error}")),
                    }
                    read(text).change(&changes).unwrap()
                }
                None => new_sidecar(&changes).unwrap().unwrap(),
            };
            std::fs::write(&ours, &bytes).unwrap();
            let args = arguments(compared, &own);
            match tool.execute(&args) {
                Ok(answer) if answer.contains("1 image files") => {}
                other => differences.push(format!("{what}: ExifTool wrote nothing: {other:?}")),
            }

            // What the module finds in our file is what ExifTool is to find in both; every other
            // tag is as it was before.
            let build = SidecarBuild::read(&bytes).unwrap();
            let mut expected = before.clone();
            expected.remove("SourceFile");
            expected.retain(|tag, _| !COMPARED.iter().any(|id| is_of(tag, id)));
            for property in build.properties() {
                let id = name_of(&build, property.name);
                if COMPARED.contains(&id.as_str()) {
                    let tag = properties::property(&id).unwrap().et_xmp.unwrap();
                    let value = property.value.as_ref().unwrap();
                    add_as_exiftool(&build, &mut expected, &id, tag, value);
                }
            }

            for (file, is_ours) in [(&ours, true), (&own, false)] {
                let whose = if is_ours { "ours" } else { "ExifTool's own" };
                let mut expected = expected.clone();
                let mut found = match read_with_exiftool(&mut tool, file) {
                    Ok(read) => read,
                    Err(error) => {
                        differences.push(format!("{what}, {whose}: no answer: {error}"));
                        continue;
                    }
                };
                found.remove("SourceFile");
                for (tag, value) in &mut found {
                    if COMPARED.iter().any(|id| is_of(tag, id)) {
                        *value = made_comparable("", value);
                    }
                }
                if !is_ours {
                    found.remove(TOOLKIT);
                    expected.remove(TOOLKIT);
                    // Seen in T693: an empty list is lost.
                    if name == "darktable" {
                        expected.remove(EMPTY_LIST);
                    }
                } else if old.is_none() {
                    expected.insert(TOOLKIT.to_owned(), Json::String("RawStride".to_owned()));
                }
                let lines = differences_between(&found, &expected);
                if !lines.is_empty() {
                    let written = std::fs::read(file).unwrap_or_default();
                    differences.push(format!(
                        "{what}, {whose}:\n{}\n  arguments: {args:?}\n  written:\n{}",
                        lines.join("\n"),
                        String::from_utf8_lossy(&written)
                    ));
                }
            }
        }
    }
    assert!(
        differences.is_empty(),
        "{} differences:\n{}",
        differences.len(),
        differences.join("\n")
    );
}

#[test]
fn other_prefixes_are_followed_inside_a_value() {
    let text = with_other_prefixes(&frame(PLACES));
    let new = NewValue::Structures(vec![
        entry(Some(0), vec![city("a")]),
        entry(
            None,
            vec![city("b"), field("exif:GPSLatitude", self::text("1,0N"))],
        ),
    ]);
    let after = changed(&text, &[give(SHOWN, &new)]);
    let expected = r#"     <zrdf:li zrdf:parseType="Resource">
      <zIptc4xmpExt:City>b</zIptc4xmpExt:City>
      <exif:GPSLatitude xmlns:exif="http://ns.adobe.com/exif/1.0/">1,0N</exif:GPSLatitude>
     </zrdf:li>
"#;
    assert!(after.contains(expected), "{after}");
}

/// Declares the prefixes of the other `City` fields too.
fn place_of(fields: &str) -> String {
    let photoshop = "xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\"";
    with(
        IPTC,
        &format!(
            "<{SHOWN} {photoshop}><rdf:Bag><rdf:li rdf:parseType=\"Resource\">{fields}</rdf:li>\
             </rdf:Bag></{SHOWN}>"
        ),
    )
}

#[test]
fn a_known_name_in_another_namespace_is_unknown() {
    let own = |text: &str| format!("<Iptc4xmpExt:City>{text}</Iptc4xmpExt:City>");
    for name in ["photoshop:City", "exif:City", "Iptc4xmpCore:City"] {
        let other = format!("<{name}>x</{name}>");
        for (old, given, new) in [
            // The known one changes, goes and is added.
            (
                other.clone() + &own("a"),
                vec![city("b")],
                other.clone() + &own("b"),
            ),
            (own("a") + &other, vec![city("b")], own("b") + &other),
            (other.clone() + &own("a"), vec![], other.clone()),
            (own("a") + &other, vec![], other.clone()),
            (other.clone(), vec![city("b")], other.clone() + &own("b")),
        ] {
            let text = place_of(&old);
            let value = NewValue::Structures(vec![entry(Some(0), given)]);
            let changes = [give(SHOWN, &value)];
            assert_eq!(changed(&text, &changes), place_of(&new), "{old}");

            // The check by itself, also when the other one is lost.
            let answer = |to: &str| checked(&text, &changes, &[("\"Resource\">", &old, to)]);
            assert_eq!(answer(&new), Ok(()), "{old}");
            let lost = new.replace(&other, "");
            assert_eq!(answer(&lost), Err(CheckFault::Detail), "{old} -> {lost}");
        }
    }
}

#[test]
fn a_field_that_is_a_seq_written_out() {
    let artwork = NewValue::Structures(vec![entry(
        None,
        vec![
            field("Iptc4xmpExt:AOCreator", list(&["Exempel", "Test Testsson"])),
            field("Iptc4xmpExt:AOSource", text("Museet")),
        ],
    )]);
    let expected = |array: &str| {
        format!(
            r#"   <e:a>1</e:a>
   <Iptc4xmpExt:ArtworkOrObject>
    <rdf:Bag>
     <rdf:li rdf:parseType="Resource">
      <Iptc4xmpExt:AOCreator>
       <rdf:{array}>
        <rdf:li>Exempel</rdf:li>
        <rdf:li>Test Testsson</rdf:li>
       </rdf:{array}>
      </Iptc4xmpExt:AOCreator>
      <Iptc4xmpExt:AOSource>Museet</Iptc4xmpExt:AOSource>
     </rdf:li>
    </rdf:Bag>
   </Iptc4xmpExt:ArtworkOrObject>"#
        )
    };
    let old = frame("   <e:a>1</e:a>");
    let changes = [give(ARTWORK, &artwork)];
    assert_eq!(changed(&old, &changes), frame(&expected("Seq")));
    // The check by itself.
    for (array, answer) in [("Seq", Ok(())), ("Bag", Err(CheckFault::Value))] {
        let part = expected(array).replace("   <e:a>1</e:a>\n", "") + "\n";
        assert_eq!(
            checked(&old, &changes, &[("<e:a>1</e:a>\n", "", &part)]),
            answer,
            "{array}"
        );
    }
}

#[test]
fn a_new_default_language_is_first_in_any_case() {
    let li =
        |language: &str, text: &str| format!("<rdf:li xml:lang=\"{language}\">{text}</rdf:li>");
    let title = |texts: &str| {
        with(
            "",
            &format!("<dc:title><rdf:Alt>{texts}</rdf:Alt></dc:title>"),
        )
    };
    let new = languages(&[("fr", "c"), ("X-DEFAULT", "b")]);
    let changes = [give(TITLE, &new)];
    let (old, first) = (li("en", "a"), li("X-DEFAULT", "b"));
    assert_eq!(
        changed(&title(&old), &changes),
        title(&(first.clone() + &old + &li("fr", "c")))
    );
    let after = changed(&with("", ""), &changes);
    let expected = languages(&[("X-DEFAULT", "b"), ("fr", "c")]);
    assert_eq!(value_in(&read(&after), TITLE), Some(expected));
    // The check by itself.
    let last = old.clone() + &li("fr", "c") + &first;
    let part = ("<rdf:Alt>", old.as_str(), last.as_str());
    assert_eq!(
        checked(&title(&old), &changes, &[part]),
        Err(CheckFault::Value)
    );
}

#[test]
fn a_prefix_that_means_something_else_further_in_is_not_used() {
    let exif = "http://ns.adobe.com/exif/1.0/";
    let latitude = field("exif:GPSLatitude", text("1,0N"));
    let value = NewValue::Structures(vec![entry(Some(0), vec![city("a"), latitude])]);
    // `p` is declared again on the property or on the entry.
    let other = " xmlns:p=\"http://example.com/f/\"";
    for (property, item) in [(other, ""), ("", other)] {
        let places = |outer: &str, field: &str| {
            let place = format!(
                "   <{SHOWN}{property}><rdf:Bag><rdf:li{item} rdf:parseType=\"Resource\">\
                 <Iptc4xmpExt:City>a</Iptc4xmpExt:City>{field}</rdf:li></rdf:Bag></{SHOWN}>"
            );
            frame(&place).replace(" xmlns:x=", &format!("{outer} xmlns:x="))
        };
        for (outer, field) in [
            (
                format!(" xmlns:p=\"{exif}\" xmlns:q=\"{exif}\""),
                "<q:GPSLatitude>1,0N</q:GPSLatitude>".to_owned(),
            ),
            (
                format!(" xmlns:p=\"{exif}\""),
                format!("<exif:GPSLatitude xmlns:exif=\"{exif}\">1,0N</exif:GPSLatitude>"),
            ),
        ] {
            assert_eq!(
                changed(&places(&outer, ""), &[give(SHOWN, &value)]),
                places(&outer, &field)
            );
        }
    }
}

#[test]
fn a_new_attribute_is_escaped() {
    let contact = |more: &str| {
        with(
            IPTC,
            &format!("<{CONTACT} Iptc4xmpCore:CiAdrCity=\"a\"{more}/>"),
        )
    };
    let odd = "\"b\" 'c' &\td\ne\rf";
    let value = NewValue::Structure(vec![
        field("Iptc4xmpCore:CiAdrCity", text("a")),
        field("Iptc4xmpCore:CiAdrCtry", text(odd)),
    ]);
    let after = changed(&contact(""), &[give(CONTACT, &value)]);
    assert_eq!(
        after,
        contact(" Iptc4xmpCore:CiAdrCtry=\"&quot;b&quot; 'c' &amp;&#9;d&#10;e&#13;f\"")
    );
    assert_eq!(value_in(&read(&after), CONTACT), Some(value));
}

#[test]
fn the_check_finds_a_prefix_inside_a_detail_that_means_something_else() {
    // `f` stands only inside the details, which have the same bytes and the same names after it.
    let unknown = "<e:note rdf:parseType=\"Resource\"><f:q>1</f:q></e:note>";
    let region = "<Iptc4xmpExt:WorldRegion rdf:parseType=\"Resource\"><f:q>1</f:q></Iptc4xmpExt:WorldRegion>";
    let own = "<Iptc4xmpExt:City>";
    for (detail, given) in [
        (unknown, vec![city("b")]),
        (region, vec![city("b"), kept("Iptc4xmpExt:WorldRegion")]),
    ] {
        let text = place_with("", detail, "").replace(
            "rdf:about=\"\"",
            "rdf:about=\"\" xmlns:f=\"http://example.com/f/\"",
        );
        let value = NewValue::Structures(vec![entry(Some(0), given)]);
        let changes = [give(SHOWN, &value)];
        assert_eq!(checked(&text, &changes, &[(own, "a", "b")]), Ok(()));
        let declared = (
            "xmlns:f=\"",
            "http://example.com/f/",
            "http://example.com/g/",
        );
        assert_eq!(
            checked(&text, &changes, &[declared, (own, "a", "b")]),
            Err(CheckFault::Detail)
        );
    }
}

#[test]
fn the_check_finds_a_value_asked_for_twice() {
    let li = |city: &str, note: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>{city}</Iptc4xmpExt:City>\
             <e:note>{note}</e:note></rdf:li>"
        )
    };
    let inner = li("a", "1") + &li("b", "2");
    let text = with(
        IPTC,
        &format!("<{SHOWN}><rdf:Bag>{inner}</rdf:Bag></{SHOWN}>"),
    );
    let answer = |entries: Vec<NewEntry>, to: &str| {
        let value = NewValue::Structures(entries);
        checked(&text, &[give(SHOWN, &value)], &[("<rdf:Bag>", &inner, to)])
    };
    // Two entries from the same old one.
    let entries = |second| {
        vec![
            entry(Some(0), vec![city("a")]),
            entry(Some(second), vec![city("b")]),
        ]
    };
    assert_eq!(answer(entries(1), &inner), Ok(()));
    assert_eq!(
        answer(entries(0), &(li("a", "1") + &li("b", "1"))),
        Err(CheckFault::Value)
    );
    // A field and a language with two values: neither may go unseen.
    let twice = vec![entry(Some(0), vec![city("c"), city("d")])];
    assert_eq!(answer(twice, &li("c", "1")), Err(CheckFault::Value));
    let title = |text: &str| format!("<rdf:li xml:lang=\"en\">{text}</rdf:li>");
    let old = with(
        "",
        &format!("<dc:title><rdf:Alt>{}</rdf:Alt></dc:title>", title("a")),
    );
    let value = languages(&[("en", "b"), ("EN", "c")]);
    let part = ("<rdf:li xml:lang=\"en\">", "a", "c");
    assert_eq!(
        checked(&old, &[give(TITLE, &value)], &[part]),
        Err(CheckFault::Value)
    );
}

#[test]
fn the_check_knows_the_kind_of_a_property_by_itself() {
    let regions = "Iptc4xmpExt:ImageRegion";
    let place = "<rdf:Description rdf:about=\"\" >";
    // A list, or a structure, that is set as one text, and image regions that are set or removed.
    let keyword = "<dc:subject>a</dc:subject>";
    assert_eq!(
        checked(
            &with("", ""),
            &[set(KEYWORDS, "a")],
            &[(place, "", keyword)]
        ),
        Err(CheckFault::Value)
    );
    let region = format!("<{regions}><rdf:Bag/></{regions}>");
    let text = with(IPTC, &region);
    assert_eq!(
        checked(&text, &[remove(regions)], &[("", &region, "")]),
        Err(CheckFault::Value)
    );
}
