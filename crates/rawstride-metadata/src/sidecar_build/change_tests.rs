//! Every text here is made up. The expected files are written out in full where the bytes around a
//! change matter.

use serde_json::{Map, Value as Json};

use super::change::Changed;
use super::check::check;
use super::tests::{
    DARKTABLE, DXO, Folder, GOLDEN, LIGHTROOM, OTHER_TAGS, PHOTO_MECHANIC, SAMPLES, all_shown,
    check_places, comparable, exiftool, in_rdf, read, read_with_exiftool, with,
    with_other_prefixes,
};
use super::*;
use crate::properties::{self, Occurrence, ValueKind};

pub(super) fn set<'a>(property: &'a str, text: &'a str) -> Change<'a> {
    Change {
        property,
        action: Action::Set(text),
    }
}

pub(super) fn remove(property: &str) -> Change<'_> {
    Change {
        property,
        action: Action::Remove,
    }
}

/// The text after the changes. Its places are checked, and that each change was made.
fn changed(text: &str, changes: &[Change<'_>]) -> String {
    let bytes = read(text)
        .change(changes)
        .unwrap_or_else(|error| panic!("{error}:\n{text}"));
    let text = String::from_utf8(bytes).unwrap();
    let build = read(&text);
    for change in changes {
        let expected = match change.action {
            Action::Set(text) => Some(text.to_owned()),
            Action::SetValue(value) => panic!("{value:?}"),
            Action::Remove => None,
        };
        assert_eq!(value_of(&build, change.property), expected);
    }
    text
}

fn found<'a>(build: &'a SidecarBuild, id: &str) -> Option<&'a Property> {
    let (prefix, name) = id.split_once(':').unwrap();
    build.property(namespace_address(prefix).unwrap(), name)
}

fn value_of(build: &SidecarBuild, id: &str) -> Option<String> {
    match found(build, id)?.value.as_ref().unwrap() {
        Value::Text(text) => Some(build.value(*text).unwrap().into_owned()),
        other => panic!("{id}: {other:?}"),
    }
}

/// Why the only change is refused.
fn refused(text: &str, change: Change<'_>) -> ChangeRefusal {
    reason(read(text).change(&[change]), change.property)
}

pub(super) fn reason<T: fmt::Debug>(answer: Result<T, ChangeError>, named: &str) -> ChangeRefusal {
    match answer {
        Err(ChangeError::Property { property, reason }) => {
            assert_eq!(property, named);
            reason
        }
        other => panic!("{other:?}"),
    }
}

pub(super) fn golden() -> &'static str {
    std::str::from_utf8(GOLDEN).unwrap()
}

/// The samples, the golden file, and all of them with other prefixes.
pub(super) fn all_samples() -> Vec<(String, String)> {
    SAMPLES
        .into_iter()
        .chain([("golden", golden())])
        .flat_map(|(name, text)| {
            [
                (name.to_owned(), text.to_owned()),
                (format!("{name}, other prefixes"), with_other_prefixes(text)),
            ]
        })
        .collect()
}

/// A sidecar whose `rdf:Description` is not first on its line, so that nothing is laid out in it.
fn inline(attributes: &str, properties: &str) -> String {
    in_rdf(&format!(
        "<rdf:Description rdf:about=\"\" {attributes}>{properties}</rdf:Description>"
    ))
}

/// Two attributes on lines of their own, and one element.
const SMALL: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
   xmp:Rating="4"
   xmp:Label="Red">
   <!-- made with -->
   <xmp:CreatorTool>Exempel 1.0</xmp:CreatorTool>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;

#[test]
fn several_changes_written_out() {
    let changes = [
        set("photoshop:City", "Å & <b>"),
        remove("xmp:CreatorTool"),
        set("xmp:RatingPercent", "99"),
        remove("xmp:Label"),
        set("photoshop:Headline", "\"två\"\nrader"),
        set("xmp:Rating", "5"),
        remove("dc:source"),
    ];
    assert_eq!(
        changed(SMALL, &changes),
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
   xmp:Rating="5">
   <!-- made with -->
   <photoshop:City xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/">Å &amp; &lt;b&gt;</photoshop:City>
   <xmp:RatingPercent>99</xmp:RatingPercent>
   <photoshop:Headline xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/">"två"
rader</photoshop:Headline>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#
    );
}

#[test]
fn an_element_that_closes_itself_is_opened_written_out() {
    let text = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4" />
    <rdf:Description rdf:about="">
      <l:Label xmlns:l="http://ns.adobe.com/xap/1.0/" />
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>"#;
    let changes = [
        set("xmp:Label", "Red"),
        set("xmp:CreatorTool", "Exempel 1.0"),
    ];
    assert_eq!(
        changed(text, &changes),
        r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
  <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
    <rdf:Description rdf:about="" xmlns:xmp="http://ns.adobe.com/xap/1.0/" xmp:Rating="4" >
      <xmp:CreatorTool>Exempel 1.0</xmp:CreatorTool>
    </rdf:Description>
    <rdf:Description rdf:about="">
      <l:Label xmlns:l="http://ns.adobe.com/xap/1.0/" >Red</l:Label>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>"#
    );
}

#[test]
fn a_description_is_added_when_there_is_none_written_out() {
    let changes = [set("xmp:Rating", "3"), set("xmp:Label", "Red")];
    let added = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <r:RDF xmlns:r="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <r:Description r:about="">
   <xmp:Rating xmlns:xmp="http://ns.adobe.com/xap/1.0/">3</xmp:Rating>
   <xmp:Label xmlns:xmp="http://ns.adobe.com/xap/1.0/">Red</xmp:Label>
  </r:Description>
 </r:RDF>
</x:xmpmeta>
"#;
    let closed = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/">
 <r:RDF xmlns:r="http://www.w3.org/1999/02/22-rdf-syntax-ns#"/>
</x:xmpmeta>
"#;
    assert_eq!(changed(closed, &changes), added);
    assert_eq!(changed(&closed.replace("/>", "></r:RDF>"), &changes), added);
    assert_eq!(
        changed(&closed.replace("/>", ">\n </r:RDF>"), &changes),
        added
    );

    // The namespace has no prefix, and `rdf` stands for something else.
    let text = "<RDF xmlns=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
                xmlns:rdf=\"http://ns.adobe.com/xap/1.0/\"/>";
    assert_eq!(
        changed(text, &changes),
        "<RDF xmlns=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:rdf=\"http://ns.adobe.com/xap/1.0/\">\
         <rdf1:Description rdf1:about=\"\" \
         xmlns:rdf1=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\
         <rdf:Rating>3</rdf:Rating><rdf:Label>Red</rdf:Label>\
         </rdf1:Description></RDF>"
    );
}

#[test]
fn a_new_sidecar_written_out() {
    let changes = [
        set("xmp:Rating", "3"),
        remove("xmp:Label"),
        set("photoshop:City", "Exempelstad & 𝄞"),
        set("xmp:CreateDate", "2026-05-17T10:20:30"),
    ];
    let bytes = new_sidecar(&changes).unwrap().unwrap();
    let text = String::from_utf8(bytes).unwrap();
    let expected = r#"<?xpacket begin="BOM" id="W5M0MpCehiHzreSzNTczkc9d"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="RawStride">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/"
    xmlns:xmp="http://ns.adobe.com/xap/1.0/">
   <xmp:Rating>3</xmp:Rating>
   <photoshop:City>Exempelstad &amp; 𝄞</photoshop:City>
   <xmp:CreateDate>2026-05-17T10:20:30</xmp:CreateDate>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
<?xpacket end="w"?>"#;
    assert_eq!(text, expected.replace("BOM", "\u{feff}"));
    assert_eq!(
        read(&text).encoding(),
        Encoding::Utf8 {
            byte_order_mark: false
        }
    );
    // Every known namespace.
    for (prefix, _) in NAMESPACES {
        let id = format!("{prefix}:Exempel");
        let bytes = new_sidecar(&[set(&id, "a")]).unwrap().unwrap();
        let text = String::from_utf8(bytes).unwrap();
        assert!(text.contains(&format!("\n   <{id}>a</{id}>\n")));
    }
}

#[test]
fn a_new_sidecar_needs_something_to_hold() {
    assert_eq!(new_sidecar(&[]), Ok(None));
    assert_eq!(new_sidecar(&[remove("xmp:Label")]), Ok(None));
    assert_eq!(new_sidecar(&[remove("dc:title")]), Ok(None));
    // A wrong change is refused also then.
    assert_eq!(
        reason(new_sidecar(&[remove("crs:Version")]), "crs:Version"),
        ChangeRefusal::UnknownPrefix
    );
    assert_eq!(
        reason(new_sidecar(&[set("xmp:Label", "")]), "xmp:Label"),
        ChangeRefusal::EmptyText
    );
}

/// `text` with one part replaced, which stands there once.
pub(super) fn replaced(text: &str, from: &str, to: &str) -> String {
    assert_eq!(text.matches(from).count(), 1, "{from}");
    text.replace(from, to)
}

#[test]
fn the_samples_change_only_where_they_should() {
    assert_eq!(
        changed(LIGHTROOM, &[set("photoshop:City", "\"A\"\t'b'")]),
        replaced(
            LIGHTROOM,
            "Exempelstad &amp; omnejd",
            "&quot;A&quot;&#9;'b'"
        )
    );
    assert_eq!(
        changed(LIGHTROOM, &[remove("xmp:Rating")]),
        replaced(LIGHTROOM, "\n   xmp:Rating=\"4\"", "")
    );
    assert_eq!(
        changed(LIGHTROOM, &[set("photoshop:Headline", "Ny")]),
        replaced(
            LIGHTROOM,
            "\n  </rdf:Description>",
            "\n   <photoshop:Headline>Ny</photoshop:Headline>\n  </rdf:Description>"
        )
    );
    assert_eq!(
        changed(DXO, &[set("xmp:Rating", "3"), remove("xmp:CreatorTool")]),
        replaced(
            &replaced(DXO, "<xmp:Rating>2", "<xmp:Rating>3"),
            "         <xmp:CreatorTool>Exempelprogram 1.0</xmp:CreatorTool>\n",
            ""
        )
    );
    assert_eq!(
        changed(DARKTABLE, &[set("xmp:Label", "Red")]),
        replaced(
            DARKTABLE,
            "\n  </rdf:Description>",
            "\n   <xmp:Label>Red</xmp:Label>\n  </rdf:Description>"
        )
    );
    // CRLF, and the last `rdf:Description` is the first that knows `xmp`.
    let credit = "         <photoshop:Credit>Exempelbyrån</photoshop:Credit>\r\n";
    let city = "         <photoshop:City>B</photoshop:City>\r\n";
    let rating = "         <xmp:Rating>5</xmp:Rating>\r\n";
    assert_eq!(
        changed(
            PHOTO_MECHANIC,
            &[
                set("xmp:Label", "Red"),
                remove("photoshop:Credit"),
                set("photoshop:City", "B")
            ]
        ),
        replaced(
            &replaced(PHOTO_MECHANIC, credit, city),
            rating,
            &format!("{rating}         <xmp:Label>Red</xmp:Label>\r\n")
        )
    );
    // Single quotes.
    assert_eq!(
        changed(golden(), &[remove("xmp:Rating"), remove("xmp:Label")]),
        replaced(
            golden(),
            "  <xmp:Label>Red</xmp:Label>\n  <xmp:Rating>3</xmp:Rating>\n",
            ""
        )
    );
}

/// The ids of the properties of a sample that can be changed here.
fn changeable(text: &str) -> Vec<String> {
    let build = read(text);
    build
        .properties()
        .iter()
        .filter(|property| matches!(property.value, Ok(Value::Text(_))))
        .filter_map(|property| {
            let address = build.address(property.name);
            let (prefix, _) = NAMESPACES.iter().find(|(_, known)| *known == address)?;
            Some(format!("{prefix}:{}", build.local_name(property.name)))
        })
        .collect()
}

#[test]
fn every_property_of_every_sample_is_set_and_removed() {
    let mut forms = [0, 0];
    for (name, text) in all_samples() {
        let shown = all_shown(&read(&text));
        let ids = changeable(&text);
        assert!(!ids.is_empty(), "{name}");
        for id in &ids {
            let build = read(&text);
            let property = found(&build, id).unwrap();
            forms[usize::from(matches!(property.written, Written::Attribute(_)))] += 1;
            let before = value_of(&build, id).unwrap();
            assert_eq!(changed(&text, &[set(id, &before)]), text, "{name}, {id}");

            let new = "Ny & \"<text>\" 'här' 𝄞";
            let after = changed(&text, &[set(id, new)]);
            let line = shown
                .iter()
                .position(|line| line.starts_with(&format!("{id} ")))
                .unwrap();
            let mut expected = shown.clone();
            expected[line] = format!("{id} {new:?}");
            assert_eq!(all_shown(&read(&after)), expected, "{name}, {id}");
            assert_eq!(changed(&after, &[set(id, &before)]), text, "{name}, {id}");

            let without = changed(&text, &[remove(id)]);
            expected.remove(line);
            assert_eq!(all_shown(&read(&without)), expected, "{name}, {id}");
            let again = changed(&without, &[set(id, &before)]);
            let build = read(&again);
            assert!(
                matches!(found(&build, id).unwrap().written, Written::Element(_)),
                "{name}, {id}"
            );
        }

        // All at once, in the opposite order of the file.
        let all: Vec<_> = ids.iter().rev().map(|id| set(id, "ny")).collect();
        let after = all_shown(&read(&changed(&text, &all)));
        assert_eq!(after.len(), shown.len());
        let none: Vec<_> = ids.iter().rev().map(|id| remove(id)).collect();
        let left = changed(&text, &none);
        assert_eq!(all_shown(&read(&left)).len(), shown.len() - ids.len());
        assert_eq!(read(&text).change(&[]).unwrap(), text.as_bytes());

        // A namespace that no sample has.
        let added = changed(&text, &[set("plus:ImageSupplierImageID", "a")]);
        assert!(added.contains(
            "<plus:ImageSupplierImageID xmlns:plus=\"http://ns.useplus.org/ldf/xmp/1.0/\">a</plus:"
        ));
    }
    assert!(forms[0] > 0 && forms[1] > 0);
}

#[test]
fn every_encoding_is_kept() {
    let changes = [
        set("xmp:Label", "Å 北 𝄞"),
        remove("xmp:Rating"),
        set("photoshop:Headline", "𝄞\u{10fffd}"),
    ];
    for (name, text) in SAMPLES {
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
            let text = match encoding {
                Encoding::Utf8 { .. } => text.to_owned(),
                _ => text.replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\""),
            };
            let build = SidecarBuild::read(&encoding.encode(&text)).unwrap();
            let bytes = build.change(&changes).unwrap();
            let new = SidecarBuild::read(&bytes).unwrap();
            check_places(&new, &bytes);
            assert_eq!(new.encoding(), encoding, "{name}");
            let expected = match encoding {
                Encoding::Utf8 { .. } => changed(&text, &changes),
                // The same text, which as UTF-8 may not be declared as UTF-16.
                _ => changed(
                    &text.replace("encoding=\"UTF-16\"", "encoding=\"UTF-8\""),
                    &changes,
                )
                .replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\""),
            };
            assert!(bytes == encoding.encode(&expected), "{name}, {encoding:?}");
        }
    }
}

#[test]
fn what_is_not_one_text_is_refused() {
    let text = with("", "");
    for (id, expected) in [
        ("dc:creator", ChangeRefusal::List),
        ("lr:hierarchicalSubject", ChangeRefusal::List),
        ("dc:title", ChangeRefusal::Languages),
        ("Iptc4xmpCore:CreatorContactInfo", ChangeRefusal::Structure),
        ("crs:Version", ChangeRefusal::UnknownPrefix),
        ("rdf:value", ChangeRefusal::UnknownPrefix),
        ("xml:lang", ChangeRefusal::UnknownPrefix),
        (":Rating", ChangeRefusal::UnknownPrefix),
        ("Rating", ChangeRefusal::WrongName),
        ("", ChangeRefusal::WrongName),
        ("xmp:", ChangeRefusal::WrongName),
        ("xmp:1a", ChangeRefusal::WrongName),
        ("xmp:a b", ChangeRefusal::WrongName),
        ("xmp:a:b", ChangeRefusal::WrongName),
        ("xmp:a>b", ChangeRefusal::WrongName),
        ("xmp:a=\"\"", ChangeRefusal::WrongName),
    ] {
        assert_eq!(refused(&text, set(id, "a")), expected, "{id}");
        match expected {
            ChangeRefusal::UnknownPrefix | ChangeRefusal::WrongName => {
                assert_eq!(refused(&text, remove(id)), expected, "{id}");
            }
            // It may be removed, whatever its kind, and is not there.
            _ => assert_eq!(changed(&text, &[remove(id)]), text, "{id}"),
        }
        assert_eq!(reason(new_sidecar(&[set(id, "a")]), id), expected, "{id}");
    }
    // Each property of the table is either refused or set.
    for definition in properties::properties().filter(|definition| !definition.xmp_id.is_empty()) {
        let one_text = definition.occurrence == Occurrence::Single
            && !matches!(
                definition.kind,
                ValueKind::LangAlt | ValueKind::Struct(_) | ValueKind::Any
            );
        let answer = new_sidecar(&[set(definition.xmp_id, "a")]);
        assert_eq!(answer.is_ok(), one_text, "{}", definition.xmp_id);
    }
}

#[test]
fn a_wrong_text_is_refused() {
    let text = with("", "");
    let empty = ChangeRefusal::EmptyText;
    let forbidden = ChangeRefusal::ForbiddenCharacter;
    for (new, expected) in [
        ("", empty),
        ("a\0", forbidden),
        ("\u{1}", forbidden),
        ("\u{1f}a", forbidden),
        ("\u{b}", forbidden),
        ("\u{fffe}", forbidden),
        ("\u{ffff}", forbidden),
    ] {
        assert_eq!(refused(&text, set("xmp:Label", new)), expected, "{new:?}");
    }
    for new in [" ", "\t", "\n", "\r", "\u{7f}", "\u{feff}", "\u{fffd}"] {
        changed(&text, &[set("xmp:Label", new)]);
    }
}

#[test]
fn one_wrong_change_stops_them_all() {
    let build = read(SMALL);
    let twice = [
        set("xmp:Label", "a"),
        set("xmp:Rating", "1"),
        remove("xmp:Label"),
    ];
    assert_eq!(
        reason(build.change(&twice), "xmp:Label"),
        ChangeRefusal::RepeatedChange
    );
    let last = [set("xmp:Label", "a"), set("dc:subject", "b")];
    assert_eq!(
        reason(build.change(&last), "dc:subject"),
        ChangeRefusal::List
    );
}

#[test]
fn a_property_built_in_another_way_is_refused() {
    let list = "<xmp:Label><rdf:Bag><rdf:li>a</rdf:li></rdf:Bag></xmp:Label>";
    let structure = "<xmp:Label rdf:parseType=\"Resource\"><e:a>a</e:a></xmp:Label>";
    for (properties, expected) in [
        (list, ChangeRefusal::NotOneText),
        (structure, ChangeRefusal::NotOneText),
        (
            "<xmp:Label>a<!-- b --></xmp:Label>",
            ChangeRefusal::Unchangeable(Unchangeable::Comment),
        ),
        (
            "<xmp:Label><![CDATA[a]]></xmp:Label>",
            ChangeRefusal::Unchangeable(Unchangeable::CData),
        ),
        (
            "<xmp:Label xml:lang=\"en\">a</xmp:Label>",
            ChangeRefusal::Unchangeable(Unchangeable::Language),
        ),
        (
            "<xmp:Label rdf:resource=\"a\"/>",
            ChangeRefusal::Unchangeable(Unchangeable::Resource),
        ),
    ] {
        let text = with("", properties);
        assert_eq!(refused(&text, set("xmp:Label", "a")), expected);
        assert_eq!(refused(&text, remove("xmp:Label")), expected);
        // It is not in the way of the others, and stays as it is.
        let after = changed(&text, &[set("xmp:Rating", "1")]);
        assert_eq!(
            after,
            replaced(
                &text,
                "</rdf:Description>",
                "<xmp:Rating>1</xmp:Rating></rdf:Description>"
            )
        );
    }
}

#[test]
fn a_language_never_reaches_what_is_added() {
    let city = [set("photoshop:City", "a")];
    let photoshop = "xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\"";
    // The first one knows the prefix but has a language.
    let first = format!("<rdf:Description rdf:about=\"\" xml:lang=\"en\" {photoshop}/>");
    let second = "<rdf:Description rdf:about=\"\"/>";
    assert_eq!(
        changed(&in_rdf(&format!("{first}{second}")), &city),
        in_rdf(&format!(
            "{first}<rdf:Description rdf:about=\"\"><photoshop:City {photoshop}>a</photoshop:City>\
             </rdf:Description>"
        ))
    );

    let on_all = in_rdf(&first);
    let on_rdf = in_rdf(second).replace("<rdf:RDF ", "<rdf:RDF xml:lang=\"en\" ");
    let on_rdf_alone = in_rdf("").replace("<rdf:RDF ", "<rdf:RDF xml:lang=\"en\" ");
    let on_outermost = in_rdf(second).replace("<x:xmpmeta ", "<x:xmpmeta xml:lang=\"en\" ");
    let space = in_rdf(second).replace("<rdf:RDF ", "<rdf:RDF xml:space=\"preserve\" ");
    let empty = in_rdf(second).replace("<rdf:RDF ", "<rdf:RDF xml:lang=\"\" ");
    for text in [on_all, on_rdf, on_rdf_alone, on_outermost, space, empty] {
        assert_eq!(refused(&text, city[0]), ChangeRefusal::NoPlace, "{text}");
        assert_eq!(changed(&text, &[remove("photoshop:City")]), text);
    }

    let there = in_rdf(
        "<rdf:Description rdf:about=\"\" xml:lang=\"en\"><xmp:Label>a</xmp:Label></rdf:Description>",
    );
    for change in [set("xmp:Label", "b"), remove("xmp:Label")] {
        assert_eq!(
            refused(&there, change),
            ChangeRefusal::Unchangeable(Unchangeable::InheritedLanguage)
        );
    }
}

#[test]
fn the_description_that_knows_the_namespace_is_preferred() {
    let own = "xmlns:t=\"http://ns.adobe.com/tiff/1.0/\"";
    let content = |a: &str, b: &str, c: &str| {
        in_rdf(&format!(
            "<rdf:Description rdf:about=\"\">{a}</rdf:Description>\
             <rdf:Description rdf:about=\"\" {own}>{b}</rdf:Description>\
             <rdf:Description rdf:about=\"\" {own}>{c}</rdf:Description>"
        ))
    };
    let text = content("", "", "");
    let tiff = "http://ns.adobe.com/tiff/1.0/";
    let photoshop = "http://ns.adobe.com/photoshop/1.0/";
    assert!(text.contains(tiff));
    // `xmp` is known around all of them, `tiff` in the second and `photoshop` nowhere.
    assert_eq!(
        changed(
            &text,
            &[
                set("photoshop:City", "a"),
                set("tiff:Orientation", "1"),
                set("xmp:Rating", "2"),
            ]
        ),
        content(
            &format!(
                "<photoshop:City xmlns:photoshop=\"{photoshop}\">a</photoshop:City>\
                 <xmp:Rating>2</xmp:Rating>"
            ),
            "<t:Orientation>1</t:Orientation>",
            ""
        )
    );

    // A prefix from around that the first one uses for something else.
    let hidden = |first: &str, second: &str| {
        in_rdf(&format!(
            "<rdf:Description rdf:about=\"\" xmlns:xmp=\"http://example.com/ns/2.0/\">{first}\
             </rdf:Description><rdf:Description rdf:about=\"\">{second}</rdf:Description>"
        ))
    };
    assert_eq!(
        changed(&hidden("", ""), &[set("xmp:Rating", "1")]),
        hidden("", "<xmp:Rating>1</xmp:Rating>")
    );
}

#[test]
fn another_prefix_is_declared_when_the_usual_one_is_taken() {
    let taken = "xmlns:photoshop=\"http://example.com/ns/2.0/\" \
                 xmlns:photoshop1=\"http://example.com/ns/3.0/\"";
    assert_eq!(
        changed(&inline(taken, ""), &[set("photoshop:City", "a")]),
        inline(
            taken,
            "<photoshop2:City xmlns:photoshop2=\"http://ns.adobe.com/photoshop/1.0/\">a\
             </photoshop2:City>"
        )
    );
    // A default namespace is no prefix, and an element without one could not be told apart.
    let default = "xmlns=\"http://ns.adobe.com/photoshop/1.0/\"";
    assert_eq!(
        changed(&inline(default, ""), &[set("photoshop:City", "a")]),
        inline(
            default,
            "<photoshop:City xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\">a\
             </photoshop:City>"
        )
    );
    // The usual one is taken before another that stands for the same.
    let both = "xmlns:a=\"http://ns.adobe.com/photoshop/1.0/\" \
                xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\"";
    assert_eq!(
        changed(&inline(both, ""), &[set("photoshop:City", "a")]),
        inline(both, "<photoshop:City>a</photoshop:City>")
    );
}

#[test]
fn an_attribute_goes_with_the_space_before_it() {
    for (before, after) in [
        (
            "xmp:Rating=\"1\" xmp:Label=\"a\" e:a=\"b\"",
            "xmp:Rating=\"1\" e:a=\"b\"",
        ),
        (
            "xmp:Rating=\"1\"\n\t xmp:Label = 'a'\n e:a=\"b\"",
            "xmp:Rating=\"1\"\n e:a=\"b\"",
        ),
        ("e:a=\"b\"  xmp:Label=\"a\" ", "e:a=\"b\" "),
    ] {
        assert_eq!(
            changed(&with(before, ""), &[remove("xmp:Label")]),
            with(after, "")
        );
    }
}

#[test]
fn an_element_goes_with_its_lines_when_it_has_them_for_itself() {
    let label = "<xmp:Label>a\nb</xmp:Label>";
    for (before, after) in [
        (format!("\n  {label}\n"), "\n"),
        (format!("\r\n\t{label} \t\r\n"), "\r\n"),
        (format!("\r{label}\r"), "\r"),
        // An empty line stays.
        (format!("\n\n  {label}\n\n"), "\n\n\n"),
        // Something else is on the first or the last line.
        (format!("{label}\n"), "\n"),
        (format!("\n  {label}"), "\n  "),
        (format!("\n {label} <e:a>b</e:a>\n"), "\n  <e:a>b</e:a>\n"),
        (format!("\n <e:a>b</e:a> {label}\n"), "\n <e:a>b</e:a> \n"),
        (format!("\n <!-- a -->{label}\n"), "\n <!-- a -->\n"),
        (format!("\n {label}<!-- a -->\n"), "\n <!-- a -->\n"),
    ] {
        assert_eq!(
            changed(&with("", &before), &[remove("xmp:Label")]),
            with("", after),
            "{before:?}"
        );
    }
}

#[test]
fn an_addition_follows_the_layout() {
    let rating = "<xmp:Rating>1</xmp:Rating>";
    let label = "<xmp:Label>a</xmp:Label>";
    for (before, after) in [
        (String::new(), label.to_owned()),
        (rating.to_owned(), format!("{rating}{label}")),
        (
            format!("\n\t\t{rating}\n\t"),
            format!("\n\t\t{rating}\n\t\t{label}\n\t"),
        ),
        (
            format!("\r\n  {rating}\r\n"),
            format!("\r\n  {rating}\r\n  {label}\r\n"),
        ),
        (
            format!("\r  {rating}\r"),
            format!("\r  {rating}\r  {label}\r"),
        ),
        (format!("\n  {rating}"), format!("\n  {rating}\n  {label}")),
        (
            format!("\n  {rating}\n  <!-- a -->\n\n"),
            format!("\n  {rating}\n  <!-- a -->\n\n  {label}\n"),
        ),
    ] {
        // The `rdf:Description` is not first on its line, so it gives no indentation itself.
        let text = |properties: &str| {
            in_rdf(&format!(
                "<rdf:Description rdf:about=\"\">{properties}</rdf:Description>"
            ))
        };
        assert_eq!(
            changed(&text(&before), &[set("xmp:Label", "a")]),
            text(&after),
            "{before:?}"
        );
    }
}

#[test]
fn a_place_removed_and_a_place_added_to_may_touch() {
    let changes = [
        remove("xmp:Label"),
        set("xmp:CreatorTool", "b"),
        remove("xmp:Rating"),
    ];
    for (before, after) in [
        (
            "<xmp:Rating>1</xmp:Rating><xmp:Label>a</xmp:Label>",
            "<xmp:CreatorTool>b</xmp:CreatorTool>",
        ),
        (
            "\n <xmp:Rating>1</xmp:Rating>\n <xmp:Label>a</xmp:Label>\n",
            "\n <xmp:CreatorTool>b</xmp:CreatorTool>\n",
        ),
        // The first is on a line for itself, the second is not.
        (
            "\n <xmp:Label/>\n <xmp:Rating/>",
            "\n \n <xmp:CreatorTool>b</xmp:CreatorTool>",
        ),
    ] {
        let before = with("", before);
        let after = with("", after);
        assert_eq!(changed(&before, &changes), after);
    }
    // The attribute before the `/>` that is opened.
    let text = in_rdf("<rdf:Description rdf:about=\"\" xmp:Label=\"a\"/>");
    assert_eq!(
        changed(&text, &changes),
        in_rdf(
            "<rdf:Description rdf:about=\"\"><xmp:CreatorTool>b</xmp:CreatorTool></rdf:Description>"
        )
    );
}

#[test]
fn a_text_is_written_so_that_it_reads_the_same() {
    let new = " &<>\"' \t\n\r\n]]> &amp; å\u{85}\u{2028}𝄞 ";
    assert_eq!(
        changed(&with("xmp:Label=\"a\"", ""), &[set("xmp:Label", new)]),
        with(
            "xmp:Label=\" &amp;&lt;&gt;&quot;' &#9;&#10;&#13;&#10;]]&gt; &amp;amp; å\u{85}\u{2028}𝄞 \"",
            ""
        )
    );
    assert_eq!(
        changed(&with("xmp:Label='a'", ""), &[set("xmp:Label", new)]),
        with(
            "xmp:Label=' &amp;&lt;&gt;\"&apos; &#9;&#10;&#13;&#10;]]&gt; &amp;amp; å\u{85}\u{2028}𝄞 '",
            ""
        )
    );
    for before in ["<xmp:Label>a</xmp:Label>", ""] {
        assert_eq!(
            changed(&inline("", before), &[set("xmp:Label", new)]),
            inline(
                "",
                "<xmp:Label> &amp;&lt;&gt;\"' \t\n&#13;\n]]&gt; &amp;amp; å\u{85}\u{2028}𝄞 </xmp:Label>"
            )
        );
    }
    // Written in another way but the same text: it is left alone.
    let other = with("xmp:Label=\"&#97;&apos;\"", "");
    assert_eq!(changed(&other, &[set("xmp:Label", "a'")]), other);
}

#[test]
fn every_error_says_why() {
    let error = read(SMALL).change(&[set("dc:title", "a")]).unwrap_err();
    assert_eq!(
        error.to_string(),
        "dc:title cannot be changed in the sidecar: it is a text in languages"
    );
    assert_eq!(
        ChangeError::Check(CheckFault::Place).to_string(),
        "The changed sidecar did not pass its check: a place was changed that should not be"
    );
}

#[test]
fn a_file_that_grows_too_large_is_refused() {
    let text = "&".repeat(MAX_BYTES / 5);
    let build = read(SMALL);
    let too_large = ChangeError::Check(CheckFault::Refused(Refusal::TooLarge));
    assert_eq!(
        build.change(&[set("xmp:Label", &text)]),
        Err(too_large.clone())
    );
    assert_eq!(new_sidecar(&[set("xmp:Label", &text)]), Err(too_large));
}

/// The old text with some parts replaced, each given as what stands before it, what is replaced and
/// what comes instead.
fn made(old: &str, parts: &[(&str, &str, &str)]) -> (String, Vec<Changed>) {
    let mut new = String::new();
    let mut places = Vec::new();
    let mut end = 0;
    for (before, from, to) in parts {
        let anchor = format!("{before}{from}");
        assert_eq!(old.matches(&anchor).count(), 1, "{anchor}");
        let start = old.find(&anchor).unwrap() + before.len();
        new.push_str(&old[end..start]);
        let new_start = new.len();
        new.push_str(to);
        end = start + from.len();
        places.push(Changed {
            old: place(start, end),
            new: place(new_start, new.len()),
        });
    }
    new.push_str(&old[end..]);
    (new, places)
}

fn place(start: usize, end: usize) -> Place {
    Place {
        start: u32::try_from(start).unwrap(),
        end: u32::try_from(end).unwrap(),
    }
}

/// What the check says of a result that was not made by the writing.
pub(super) fn checked(
    old: &str,
    changes: &[Change<'_>],
    parts: &[(&str, &str, &str)],
) -> Result<(), CheckFault> {
    let (new, places) = made(old, parts);
    check(&read(old), changes, &places, new.as_bytes())
}

const TOOL: &str = "<xmp:CreatorTool>Exempel 1.0</xmp:CreatorTool>";

#[test]
fn the_check_accepts_what_is_right() {
    let tool_line = format!("   {TOOL}\n");
    assert_eq!(checked(SMALL, &[], &[]), Ok(()));
    assert_eq!(checked(SMALL, &[remove("dc:source")], &[]), Ok(()));
    assert_eq!(checked(SMALL, &[set("xmp:Rating", "4")], &[]), Ok(()));
    assert_eq!(
        checked(
            SMALL,
            &[set("xmp:Rating", "5")],
            &[("xmp:Rating=\"", "4", "5")]
        ),
        Ok(())
    );
    assert_eq!(
        checked(
            SMALL,
            &[remove("xmp:Label")],
            &[("", "\n   xmp:Label=\"Red\"", "")]
        ),
        Ok(())
    );
    for (before, from) in [("-->\n", tool_line.as_str()), ("", TOOL)] {
        assert_eq!(
            checked(SMALL, &[remove("xmp:CreatorTool")], &[(before, from, "")]),
            Ok(())
        );
    }
    assert_eq!(
        checked(
            SMALL,
            &[set("xmp:Nickname", "a")],
            &[(TOOL, "", " <xmp:Nickname>a</xmp:Nickname>")]
        ),
        Ok(())
    );
}

#[test]
fn the_check_finds_bytes_changed_elsewhere() {
    let changes = [set("xmp:Rating", "5")];
    let (new, places) = made(SMALL, &[("xmp:Rating=\"", "4", "5")]);
    let old = read(SMALL);
    let answer = |new: &str, places: &[Changed]| check(&old, &changes, places, new.as_bytes());
    assert_eq!(answer(&new, &places), Ok(()));
    for (from, to) in [
        ("made with", "made here"),
        ("made with", "made  with"),
        ("</x:xmpmeta>\n", "</x:xmpmeta>"),
        ("\"Red\"", "'Red'"),
        ("Exempel 1.0", "Exempel 1.1"),
        ("   <!--", "  <!--"),
        ("<x:xmpmeta ", "<x:xmpmeta  "),
    ] {
        assert_eq!(
            answer(&replaced(&new, from, to), &places),
            Err(CheckFault::OtherBytes),
            "{from}"
        );
    }
    // The places do not say what was changed, or are not places in order.
    assert_eq!(answer(&new, &[]), Err(CheckFault::OtherBytes));
    let twice = [places[0], places[0]];
    assert_eq!(answer(&new, &twice), Err(CheckFault::OtherBytes));
    let outside = Changed {
        old: place(SMALL.len(), SMALL.len() + 1),
        new: place(new.len(), new.len()),
    };
    assert_eq!(
        answer(&new, &[places[0], outside]),
        Err(CheckFault::OtherBytes)
    );
}

#[test]
fn the_check_finds_what_went_with_a_removal() {
    let removal = [remove("xmp:CreatorTool")];
    let line = format!("   {TOOL}\n");
    for (before, from) in [
        ("", format!("   <!-- made with -->\n{line}")),
        ("", format!("<!-- made with -->\n{line}")),
        ("", format!("\n{line}")),
        ("", format!("{line}  ")),
        ("-->\n   ", format!("{TOOL}\n")),
        ("-->\n", format!("   {TOOL}")),
    ] {
        assert_eq!(
            checked(SMALL, &removal, &[(before, &from, "")]),
            Err(CheckFault::Place),
            "{from:?}"
        );
    }
    // A comment after it, on its own line or on the same, and a blank line on either side.
    for (around, from) in [
        ("\n   T\n   <!-- a -->\n", "   T\n   <!-- a -->\n"),
        ("\n   T<!-- a -->\n", "   T<!-- a -->\n"),
        ("\n   T\n\n", "   T\n\n"),
        ("\n\n   T\n", "\n   T\n"),
        ("\r\n   T\r\n", "   T\r"),
        ("\r\n   T\r\n", "\n   T\r\n"),
        ("\r\r   T\r\r", "   T\r\r"),
    ] {
        let text = with("", &around.replace('T', TOOL));
        let from = from.replace('T', TOOL);
        assert_eq!(
            checked(&text, &removal, &[("", &from, "")]),
            Err(CheckFault::Place),
            "{around:?}"
        );
    }
    // An attribute with more space than its own, or with the declaration before it.
    for from in [
        "\n    xmlns:e2=\"a\" xmp:Label=\"a\"",
        " xmp:Label=\"a\" ",
        "xmp:Label=\"a\"",
    ] {
        let text = with("\n    xmlns:e2=\"a\" xmp:Label=\"a\" e:a=\"b\"", "");
        assert!(
            checked(&text, &[remove("xmp:Label")], &[("", from, "")]).is_err(),
            "{from:?}"
        );
    }
}

#[test]
fn the_check_finds_a_property_lost_moved_or_doubled() {
    let rating = [set("xmp:Rating", "5")];
    let set_rating = ("xmp:Rating=\"", "4", "5");
    let label = ("", "\n   xmp:Label=\"Red\"", "");
    let other = Err(CheckFault::OtherProperty);
    // Lost.
    assert_eq!(checked(SMALL, &rating, &[set_rating, label]), other);
    assert_eq!(
        checked(SMALL, &rating, &[set_rating, ("", TOOL, "")]),
        other
    );
    // Moved to another place, or written as an element.
    let moved = (TOOL, "", "<xmp:Label>Red</xmp:Label>");
    assert_eq!(checked(SMALL, &rating, &[set_rating, label, moved]), other);
    let order = with("", "<e:a>1</e:a><e:b>2</e:b>");
    assert_eq!(
        checked(
            &order,
            &[],
            &[("", "<e:a>1</e:a><e:b>2</e:b>", "<e:b>2</e:b><e:a>1</e:a>")]
        ),
        other
    );
    // The one that was set, moved.
    assert_eq!(
        checked(
            SMALL,
            &rating,
            &[
                ("", "\n   xmp:Rating=\"4\"", ""),
                (TOOL, "", "<xmp:Rating>5</xmp:Rating>")
            ]
        ),
        other
    );
    // Doubled: the reading refuses it.
    assert!(matches!(
        checked(
            SMALL,
            &rating,
            &[set_rating, (TOOL, "", "<xmp:Rating>5</xmp:Rating>")]
        ),
        Err(CheckFault::Refused(_))
    ));
    // Another one added, changed, renamed or written in another way.
    for part in [
        (TOOL, "", "<xmp:Nickname>a</xmp:Nickname>"),
        ("Exempel 1.", "0", "1"),
        ("xmp:La", "bel", "abel"),
        ("xmp:Label=", "\"Red\"", "'Red'"),
        ("<xmp:CreatorTool>E", "", "<!-- a -->"),
    ] {
        assert_eq!(checked(SMALL, &rating, &[set_rating, part]), other);
    }
    // Moved to another `rdf:Description`.
    let two = in_rdf(
        "<rdf:Description rdf:about=\"\"><e:a>1</e:a></rdf:Description>\
         <rdf:Description rdf:about=\"\"><e:b>2</e:b></rdf:Description>",
    );
    assert_eq!(checked(&two, &[], &[("", "<e:a>1</e:a>", "")]), other);
    assert_eq!(
        checked(
            &two,
            &[],
            &[
                ("", "<e:a>1</e:a>", ""),
                (
                    "</rdf:Description><rdf:Description rdf:about=\"\">",
                    "",
                    "<e:a>1</e:a>"
                )
            ]
        ),
        other
    );
    // The same text, now under another namespace.
    let declared = with("xmlns:f=\"http://example.com/f/\"", "<f:a>1</f:a>");
    assert_eq!(
        checked(&declared, &[], &[("http://example.com/", "f", "g")]),
        other
    );
    // A language that now reaches it.
    let text = with("", "<e:a>1</e:a>");
    assert_eq!(
        checked(&text, &[], &[("<rdf:Description", "", " xml:lang=\"en\"")]),
        other
    );
}

#[test]
fn the_check_finds_a_wrong_value() {
    let wrong = Err(CheckFault::Value);
    let rating = [set("xmp:Rating", "5")];
    assert_eq!(checked(SMALL, &rating, &[]), wrong);
    assert_eq!(
        checked(SMALL, &rating, &[("xmp:Rating=\"", "4", "5 ")]),
        wrong
    );
    assert_eq!(checked(SMALL, &[remove("xmp:Label")], &[]), wrong);
    assert_eq!(checked(SMALL, &[set("dc:source", "a")], &[]), wrong);
    let tool = [set("xmp:CreatorTool", "a")];
    for new in ["a<!-- b -->", "<![CDATA[a]]>", "a ", "A"] {
        assert_eq!(
            checked(SMALL, &tool, &[("<xmp:CreatorTool>", "Exempel 1.0", new)]),
            wrong
        );
    }
    // The language would make it something else than one text.
    let added = "<xmp:Nickname xml:lang=\"en\">a</xmp:Nickname>";
    assert_eq!(
        checked(SMALL, &[set("xmp:Nickname", "a")], &[(TOOL, "", added)]),
        wrong
    );
}

#[test]
fn the_check_finds_another_encoding_and_a_file_that_is_refused() {
    let old = read(SMALL);
    for encoding in [
        Encoding::Utf16Le,
        Encoding::Utf8 {
            byte_order_mark: true,
        },
    ] {
        assert_eq!(
            check(&old, &[], &[], &encoding.encode(SMALL)),
            Err(CheckFault::Encoding)
        );
    }
    assert!(matches!(
        check(&old, &[], &[], &SMALL.as_bytes()[..SMALL.len() - 5]),
        Err(CheckFault::Refused(_))
    ));
}

#[test]
fn the_check_finds_a_wrong_place() {
    let wrong = Err(CheckFault::Place);
    let tool = [set("xmp:CreatorTool", "a")];
    let new = "<xmp:CreatorTool>a</xmp:CreatorTool>";
    // The comment before the value goes, though the value is right.
    assert_eq!(
        checked(
            SMALL,
            &tool,
            &[("", &format!("<!-- made with -->\n   {TOOL}"), new)]
        ),
        wrong
    );
    // The whole element, where only its text may be replaced.
    assert_eq!(checked(SMALL, &tool, &[("", TOOL, new)]), wrong);
    // A place that no change asks for, with the same in it, or a comment alone.
    assert_eq!(checked(SMALL, &[], &[("", "Red", "Red")]), wrong);
    assert_eq!(
        checked(SMALL, &[], &[("", "<!-- made with -->", "")]),
        wrong
    );
    assert_eq!(checked(SMALL, &[], &[(TOOL, "", "<!-- a -->")]), wrong);
    assert_eq!(checked(SMALL, &[], &[(TOOL, "", " ")]), wrong);
    assert_eq!(
        checked(SMALL, &[remove("dc:source")], &[("", "made ", "")]),
        wrong
    );

    // Something else with what is added, or in place of something.
    let nickname = [set("xmp:Nickname", "a")];
    let added = "<xmp:Nickname>a</xmp:Nickname>";
    for (before, from, to) in [
        (TOOL, "", format!("{added}<!-- a -->")),
        (TOOL, "", format!("<!-- a -->{added}")),
        ("", "<!-- made with -->", added.to_owned()),
        (TOOL, "\n", added.to_owned()),
    ] {
        assert_eq!(
            checked(SMALL, &nickname, &[(before, from, &to)]),
            wrong,
            "{to}"
        );
    }
    // As an attribute.
    assert_eq!(
        checked(
            SMALL,
            &nickname,
            &[("xmp:Label=\"Red\"", "", " xmp:Nickname=\"a\"")]
        ),
        wrong
    );

    // An element that is opened, with something else beside the text.
    let closed = with("", "<xmp:Label/>");
    let label = [set("xmp:Label", "a")];
    assert_eq!(
        checked(&closed, &label, &[("<xmp:Label", "/>", ">a</xmp:Label>")]),
        Ok(())
    );
    for to in [
        " >a</xmp:Label>",
        ">a</xmp:Label >",
        ">a</xmp:Label> ",
        ">a</xmp:Label><!-- a -->",
        " xmlns:f=\"a\">a</xmp:Label>",
    ] {
        assert_eq!(
            checked(&closed, &label, &[("<xmp:Label", "/>", to)]),
            wrong,
            "{to}"
        );
    }

    // A new `rdf:Description`.
    let none = in_rdf("\n");
    let rating = [set("xmp:Rating", "1")];
    let value = "<xmp:Rating>1</xmp:Rating>";
    let about = "rdf:about=\"\"";
    for (start, end, expected) in [
        (format!("<rdf:Description {about}>"), "", Ok(())),
        (format!("<rdf:Description {about}>"), "<!-- a -->", wrong),
        (format!("<!-- a --><rdf:Description {about}>"), "", wrong),
        ("<rdf:Description rdf:about=\"a\">".to_owned(), "", wrong),
        ("<rdf:Description>".to_owned(), "", wrong),
    ] {
        let to = format!("{start}{value}</rdf:Description>{end}");
        assert_eq!(
            checked(&none, &rating, &[("ns/1.0/\">", "", &to)]),
            expected,
            "{to}"
        );
    }
    // A second one beside the first.
    let to = format!("\n  <rdf:Description {about}>{value}</rdf:Description>");
    let old = with("", "");
    assert_eq!(
        checked(&old, &rating, &[("</rdf:Description>", "", &to)]),
        Err(CheckFault::OtherProperty)
    );
}

#[test]
fn the_check_finds_more_with_a_change_than_was_asked_for() {
    let wrong = Err(CheckFault::Place);
    // A declaration that nothing uses goes with the attribute.
    let label = [remove("xmp:Label")];
    let text = with("xmlns:u=\"urn:u\" xmp:Label=\"a\" xmlns:v=\"urn:v\"", "");
    let part = " xmp:Label=\"a\"";
    assert_eq!(checked(&text, &label, &[("", part, "")]), Ok(()));
    for from in [
        " xmlns:u=\"urn:u\" xmp:Label=\"a\"",
        " xmp:Label=\"a\" xmlns:v=\"urn:v\"",
    ] {
        assert_eq!(checked(&text, &label, &[("", from, "")]), wrong, "{from}");
    }
    assert_eq!(
        checked(&text, &label, &[("", part, " xmlns:w=\"urn:w\"")]),
        wrong
    );

    // The text is right, but its element went to the other side of a comment, or got a new tag.
    let tool = [set("xmp:CreatorTool", "a")];
    let new = "<xmp:CreatorTool>a</xmp:CreatorTool>";
    assert_eq!(
        checked(SMALL, &tool, &[("\"Red\">", "", new), ("   ", TOOL, "")]),
        wrong
    );
    assert_eq!(
        checked(SMALL, &tool, &[("<xmp:CreatorTool", ">Exempel 1.0", " >a")]),
        wrong
    );

    // The text is right, but more came with it. In an element that has a text nothing can: the old
    // end tag still ends it.
    let label = [set("xmp:Label", "b")];
    let text = with("xmp:Label=\"a\"", "");
    let answer = |to: &str| checked(&text, &label, &[("xmp:Label=\"", "a", to)]);
    assert_eq!(answer("b"), Ok(()));
    assert_eq!(answer("b\" xmlns:u=\"urn:u"), wrong);
    let text = with("", "<xmp:Label/>");
    let answer = |to: &str| checked(&text, &label, &[("<xmp:Label", "/>", to)]);
    assert_eq!(answer(">b</xmp:Label>"), Ok(()));
    for more in [" xmlns:u=\"urn:u\">b</xmp:Label>", ">b</xmp:Label>\n"] {
        assert_eq!(answer(more), wrong, "{more}");
    }

    // A new `rdf:Description` with more on it.
    let none = in_rdf("\n");
    let rating = [set("xmp:Rating", "1")];
    let answer = |attributes: &str| {
        let to =
            format!("<rdf:Description{attributes}><xmp:Rating>1</xmp:Rating></rdf:Description>");
        checked(&none, &rating, &[("ns/1.0/\">", "", &to)])
    };
    assert_eq!(answer(" xmlns:u=\"urn:u\" rdf:about=\"\""), Ok(()));
    for more in ["rdf:type=\"a\"", "a=\"\""] {
        assert_eq!(
            answer(&format!(" rdf:about=\"\" {more}")),
            Err(CheckFault::OtherProperty)
        );
    }
    for (more, expected) in [
        ("xml:space=\"default\"", Err(CheckFault::Value)),
        ("xmlns=\"urn:u\"", wrong),
    ] {
        assert_eq!(
            answer(&format!(" rdf:about=\"\" {more}")),
            expected,
            "{more}"
        );
    }

    // The bytes of a property that cannot be changed are the same, but it is so for another reason.
    let text = with(
        "xmlns:q=\"http://example.com/q/\"",
        "<e:p q:resource=\"a\" rdf:ID=\"b\"/>",
    );
    let part = ("xmlns:q=\"", "http://example.com/q/", RDF);
    let reason = |text: &str| read(text).properties()[0].value.clone();
    assert_eq!(reason(&text), Err(Unchangeable::Id));
    assert_eq!(reason(&made(&text, &[part]).0), Err(Unchangeable::Resource));
    assert_eq!(checked(&text, &[], &[part]), Err(CheckFault::OtherProperty));
}

#[test]
fn the_check_takes_a_second_look() {
    // Right code never gives a result that the second look stops, so the old text is spoiled
    // after its first reading. Only the second look reads it again.
    let text = with("", "<xmp:Label>a &amp; b</xmp:Label><e:a>1</e:a>");
    let mut build = read(&text);
    let changes = [remove("xmp:Label")];
    let right = build.change(&changes).unwrap();
    assert_eq!(right, with("", "<e:a>1</e:a>").as_bytes());
    build.text = replaced(&text, "&amp;", "&amp.");
    assert_eq!(build.text.len(), text.len());
    assert_eq!(
        build.change(&changes),
        Err(ChangeError::Check(CheckFault::SecondReading))
    );
}

/// The texts compared with ExifTool. Observed with ExifTool 13.68: it reads every one of them exactly
/// as given from the file written here, in an element and in an attribute. In the file it writes
/// itself, a text that begins with a space has one space less there ([`written_by_exiftool`]).
const TEXTS: [&str; 7] = [
    "Exempelstad",
    "&<>\"' \\n \\ &amp; ]]> å 北 𝄞",
    "  a b  ",
    "   ",
    "a\nb",
    "a\r\nb\rc",
    "a\tb",
];

/// The text as it stands in the file after ExifTool's own write with [`exiftool_arguments`].
fn written_by_exiftool(text: &str) -> &str {
    text.strip_prefix(' ').unwrap_or(text)
}

/// The empty list in the darktable sample. Observed with ExifTool 13.68: it lists it as an empty
/// text, and it is gone from the file ExifTool writes itself.
pub(super) const EMPTY_LIST: &str = "XMP-darktable:Masks_history";

fn tag_of(id: &str) -> &'static str {
    properties::property(id)
        .and_then(|property| property.et_xmp)
        .or_else(|| {
            let mut others = OTHER_TAGS.iter();
            others.find(|(other, _)| *other == id).map(|(_, tag)| *tag)
        })
        .unwrap()
}

/// ExifTool's own write of the changes: values without its print conversion, C escapes for line
/// breaks.
fn exiftool_arguments(changes: &[Change<'_>], file: &std::path::Path) -> Vec<String> {
    let mut args = vec![
        "-n".to_owned(),
        "-ec".to_owned(),
        "-overwrite_original".to_owned(),
    ];
    for change in changes {
        let text = match change.action {
            Action::Set(text) => comparable(change.property, text)
                .replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\r', "\\r"),
            Action::SetValue(value) => panic!("{value:?}"),
            Action::Remove => String::new(),
        };
        args.push(format!("-{}={text}", tag_of(change.property)));
    }
    args.push(file.to_string_lossy().into_owned());
    args
}

/// ExifTool's listing in the form that is compared, without the file's name.
fn listing(mut read: Map<String, Json>, changes: &[Change<'_>]) -> Map<String, Json> {
    read.remove("SourceFile");
    for change in changes {
        if let Some(Json::String(text)) = read.get_mut(tag_of(change.property)) {
            *text = comparable(change.property, text);
        }
    }
    read
}

/// Every tag that is not the same, with both values.
pub(super) fn differences_between(
    found: &Map<String, Json>,
    expected: &Map<String, Json>,
) -> Vec<String> {
    let mut tags: Vec<_> = found.keys().chain(expected.keys()).collect();
    tags.sort();
    tags.dedup();
    tags.into_iter()
        .filter(|tag| found.get(*tag) != expected.get(*tag))
        .map(|tag| {
            let shown = |map: &Map<String, Json>| {
                map.get(tag)
                    .map_or_else(|| "not there".to_owned(), Json::to_string)
            };
            format!(
                "  {tag}: ExifTool finds {}, expected {}",
                shown(found),
                shown(expected)
            )
        })
        .collect()
}

pub(super) const TOOLKIT: &str = "XMP-x:XMPToolkit";

#[test]
fn exiftool_finds_the_same_after_a_change() {
    let mut tool = exiftool();
    let folder = Folder::new("changes");
    let ours = folder.0.join("ours.xmp");
    let own = folder.0.join("exiftool.xmp");
    // Every sample is tried before the test fails, so that one run shows all the differences.
    let mut differences = Vec::new();

    let samples = SAMPLES.into_iter().chain([("golden", golden())]);
    for (name, old) in samples
        .map(|(name, text)| (name, Some(text)))
        .chain([("new", None)])
    {
        for city_text in TEXTS {
            let what = format!("{name}, {city_text:?}");
            let changes = [
                set("xmp:Rating", "3"),
                set("photoshop:City", city_text),
                set("photoshop:Headline", "Ny rubrik"),
                set("tiff:Orientation", "6"),
                set("xmp:RatingPercent", "50"),
                set("photoshop:DateCreated", "2026-06-01T12:00:00+02:00"),
                set("exif:DateTimeOriginal", "2026-06-01T12:00:00"),
                remove("xmp:Label"),
                remove("xmp:CreatorTool"),
                remove("photoshop:Credit"),
                remove("xmpRights:WebStatement"),
            ];
            let _ = std::fs::remove_file(&own);
            let mut before = Map::new();
            let bytes = match old {
                Some(text) => {
                    std::fs::write(&own, text).unwrap();
                    match read_with_exiftool(&mut tool, &own) {
                        Ok(read) => before = listing(read, &changes),
                        Err(error) => differences.push(format!("{what}: before: {error}")),
                    }
                    read(text).change(&changes).unwrap()
                }
                None => new_sidecar(&changes).unwrap().unwrap(),
            };
            std::fs::write(&ours, &bytes).unwrap();
            match tool.execute(&exiftool_arguments(&changes, &own)) {
                Ok(answer) if answer.contains("1 image files") => {}
                other => differences.push(format!("{what}: ExifTool wrote nothing: {other:?}")),
            }

            for (file, is_ours) in [(&ours, true), (&own, false)] {
                let whose = if is_ours { "ours" } else { "ExifTool's own" };
                let bytes = std::fs::read(file).unwrap_or_default();
                // Where the city stands in this file.
                let build = SidecarBuild::read(&bytes);
                let city = build.as_ref().ok().and_then(|build| {
                    let written = found(build, "photoshop:City")?.written;
                    let whole = match written {
                        Written::Attribute(attribute) => attribute.whole(),
                        Written::Element(element) => element.whole(),
                    };
                    build.part(whole)
                });
                let mut expected = before.clone();
                for change in changes {
                    let tag = tag_of(change.property).to_owned();
                    let text = match change.action {
                        Action::Remove => {
                            expected.remove(&tag);
                            continue;
                        }
                        Action::Set(text) if change.property == "photoshop:City" && !is_ours => {
                            written_by_exiftool(text).to_owned()
                        }
                        Action::Set(text) => comparable(change.property, text),
                        Action::SetValue(value) => panic!("{value:?}"),
                    };
                    expected.insert(tag, Json::String(text));
                }
                let mut found = match read_with_exiftool(&mut tool, file) {
                    Ok(read) => listing(read, &changes),
                    Err(error) => {
                        differences.push(format!("{what}, {whose}: no answer: {error}"));
                        continue;
                    }
                };
                if !is_ours {
                    found.remove(TOOLKIT);
                    expected.remove(TOOLKIT);
                    if name == "darktable" {
                        let listed = expected.remove(EMPTY_LIST);
                        if listed != Some(Json::String(String::new())) {
                            differences.push(format!("{what}: {EMPTY_LIST} was {listed:?} before"));
                        }
                    }
                } else if old.is_none() {
                    expected.insert(TOOLKIT.to_owned(), Json::String("RawStride".to_owned()));
                }
                let lines = differences_between(&found, &expected);
                if !lines.is_empty() {
                    differences.push(format!(
                        "{what}, {whose}, where the city is written {city:?}:\n{}",
                        lines.join("\n")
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
