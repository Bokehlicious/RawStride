//! Every text here is made up; no real sidecar is used. The samples are shaped as those of the
//! programs they are named after.

use serde_json::{Map, Value as Json};

use super::*;
use crate::ExifTool;
use crate::iptc_table::STRUCTS;
use crate::properties;

pub(super) const GOLDEN: &[u8] = include_bytes!("../../tests/golden/raw.xmp");

/// Properties as attributes, several namespaces on one element, no `xpacket`.
pub(super) const LIGHTROOM: &str = r#"<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="Adobe XMP Core 7.0-c000 1.000000, 0000/00/00-00:00:00        ">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:tiff="http://ns.adobe.com/tiff/1.0/"
    xmlns:exif="http://ns.adobe.com/exif/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
    xmlns:crs="http://ns.adobe.com/camera-raw-settings/1.0/"
    xmlns:Iptc4xmpCore="http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/"
   xmp:Rating="4"
   xmp:Label="Blå"
   xmp:CreateDate="2026-05-17T10:20:30.25"
   tiff:Orientation="8"
   exif:ExposureTime="1/250"
   exif:GPSLatitude="59,19.5N"
   exif:GPSLongitude="18,3.25E"
   exif:GPSAltitude="125/10"
   photoshop:DateCreated="2026-05-17T10:20:30+02:00"
   photoshop:City="Exempelstad &amp; omnejd"
   crs:Version="15.0"
   crs:HasSettings="True">
   <dc:title>
    <rdf:Alt>
     <rdf:li xml:lang="x-default">Exempel &lt;1&gt;</rdf:li>
    </rdf:Alt>
   </dc:title>
   <dc:creator>
    <rdf:Seq>
     <rdf:li>Test Testsson</rdf:li>
    </rdf:Seq>
   </dc:creator>
   <dc:subject>
    <rdf:Bag>
     <rdf:li>sjö</rdf:li>
     <rdf:li>北</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <lr:hierarchicalSubject>
    <rdf:Bag>
     <rdf:li>natur|sjö</rdf:li>
     <rdf:li>natur|berg</rdf:li>
    </rdf:Bag>
   </lr:hierarchicalSubject>
   <Iptc4xmpCore:CreatorContactInfo
    Iptc4xmpCore:CiAdrCity="Exempelstad"
    Iptc4xmpCore:CiEmailWork="test@example.com"/>
   <crs:ToneCurvePV2012>
    <rdf:Seq>
     <rdf:li>0, 0</rdf:li>
     <rdf:li>255, 255</rdf:li>
    </rdf:Seq>
   </crs:ToneCurvePV2012>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;

/// An XML declaration, attributes and a list of structures in a namespace of its own.
pub(super) const DXO: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 5.5.0">
   <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
      <rdf:Description rdf:about=""
            xmlns:xmp="http://ns.adobe.com/xap/1.0/"
            xmlns:photoshop="http://ns.adobe.com/photoshop/1.0/"
            xmlns:Iptc4xmpExt="http://iptc.org/std/Iptc4xmpExt/2008-02-29/"
            xmlns:exif="http://ns.adobe.com/exif/1.0/"
            xmlns:e="http://example.com/ns/1.0/">
         <xmp:Rating>2</xmp:Rating>
         <xmp:RatingPercent>25</xmp:RatingPercent>
         <xmp:CreatorTool>Exempelprogram 1.0</xmp:CreatorTool>
         <photoshop:Headline>En rubrik</photoshop:Headline>
         <Iptc4xmpExt:LocationCreated>
            <rdf:Bag>
               <rdf:li rdf:parseType="Resource">
                  <Iptc4xmpExt:City>Exempelstad</Iptc4xmpExt:City>
                  <Iptc4xmpExt:CountryName>Exempelland</Iptc4xmpExt:CountryName>
                  <exif:GPSLatitude>59,19.5N</exif:GPSLatitude>
                  <exif:GPSLongitude>18,3.25W</exif:GPSLongitude>
               </rdf:li>
            </rdf:Bag>
         </Iptc4xmpExt:LocationCreated>
         <e:Versions>
            <rdf:Seq>
               <rdf:li e:number="1" e:name="a"/>
               <rdf:li e:number="2" e:name="b"/>
            </rdf:Seq>
         </e:Versions>
      </rdf:Description>
   </rdf:RDF>
</x:xmpmeta>"#;

/// `xpacket` lines with padding, one `rdf:Description` for each namespace, CRLF line ends.
pub(super) const PHOTO_MECHANIC: &str =
    "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\r
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"XMP Core 6.0.0\">\r
   <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\r
      <rdf:Description rdf:about=\"\"\r
            xmlns:photoshop=\"http://ns.adobe.com/photoshop/1.0/\">\r
         <photoshop:DateCreated>2026-05-17T10:20:30+02:00</photoshop:DateCreated>\r
         <photoshop:Credit>Exempelbyrån</photoshop:Credit>\r
      </rdf:Description>\r
      <rdf:Description rdf:about=\"\"\r
            xmlns:dc=\"http://purl.org/dc/elements/1.1/\">\r
         <dc:description>\r
            <rdf:Alt>\r
               <rdf:li xml:lang=\"x-default\">Första&#xA;andra</rdf:li>\r
               <rdf:li xml:lang=\"en\">First</rdf:li>\r
            </rdf:Alt>\r
         </dc:description>\r
      </rdf:Description>\r
      <rdf:Description rdf:about=\"\"\r
            xmlns:xmpRights=\"http://ns.adobe.com/xap/1.0/rights/\"\r
            xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\">\r
         <xmpRights:WebStatement>https://example.com/rights</xmpRights:WebStatement>\r
         <xmp:Rating>5</xmp:Rating>\r
      </rdf:Description>\r
   </rdf:RDF>\r
</x:xmpmeta>\r
                                                                                \r
                                                                                \r
<?xpacket end=\"w\"?>";

/// Attributes first, then lists whose items are structures without content.
pub(super) const DARKTABLE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<x:xmpmeta xmlns:x="adobe:ns:meta/" x:xmptk="XMP Core 4.4.0-Exiv2">
 <rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">
  <rdf:Description rdf:about=""
    xmlns:exif="http://ns.adobe.com/exif/1.0/"
    xmlns:xmp="http://ns.adobe.com/xap/1.0/"
    xmlns:dc="http://purl.org/dc/elements/1.1/"
    xmlns:lr="http://ns.adobe.com/lightroom/1.0/"
    xmlns:darktable="http://darktable.sf.net/"
   exif:DateTimeOriginal="2026:05:17 10:20:30.000"
   xmp:Rating="1"
   darktable:import_timestamp="63914000000000000"
   darktable:xmp_version="5"
   darktable:auto_presets_applied="1">
   <darktable:masks_history>
    <rdf:Seq/>
   </darktable:masks_history>
   <darktable:history>
    <rdf:Seq>
     <rdf:li
      darktable:num="0"
      darktable:operation="rawprepare"
      darktable:enabled="1"/>
     <rdf:li
      darktable:num="1"
      darktable:operation="demosaic"
      darktable:enabled="1"/>
    </rdf:Seq>
   </darktable:history>
   <dc:subject>
    <rdf:Bag>
     <rdf:li>älg</rdf:li>
     <rdf:li>skog</rdf:li>
    </rdf:Bag>
   </dc:subject>
   <lr:hierarchicalSubject>
    <rdf:Bag>
     <rdf:li>djur|älg</rdf:li>
     <rdf:li>skog</rdf:li>
    </rdf:Bag>
   </lr:hierarchicalSubject>
  </rdf:Description>
 </rdf:RDF>
</x:xmpmeta>
"#;

pub(super) const SAMPLES: [(&str, &str); 4] = [
    ("Lightroom", LIGHTROOM),
    ("DxO PhotoLab", DXO),
    ("Photo Mechanic", PHOTO_MECHANIC),
    ("darktable", DARKTABLE),
];

/// Every prefix the texts here use, besides `xml`.
const PREFIXES: [&str; 15] = [
    "Iptc4xmpCore",
    "Iptc4xmpExt",
    "crs",
    "darktable",
    "dc",
    "e",
    "exif",
    "lr",
    "photoshop",
    "rdf",
    "tiff",
    "x",
    "xmp",
    "xmpRights",
    "plus",
];

/// The namespaces declared on the `rdf:RDF` of [`in_rdf`].
const DECLARED: &str = r#"xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#"
 xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:xmp="http://ns.adobe.com/xap/1.0/"
 xmlns:e="http://example.com/ns/1.0/""#;

pub(super) fn in_rdf(content: &str) -> String {
    format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n<rdf:RDF {DECLARED}>{content}</rdf:RDF>\n</x:xmpmeta>"
    )
}

/// A sidecar with one `rdf:Description`.
pub(super) fn with(attributes: &str, properties: &str) -> String {
    in_rdf(&format!(
        "\n<rdf:Description rdf:about=\"\" {attributes}>{properties}</rdf:Description>\n"
    ))
}

pub(super) fn read(text: &str) -> SidecarBuild {
    let build = SidecarBuild::read(text.as_bytes())
        .unwrap_or_else(|refusal| panic!("refused ({refusal}):\n{text}"));
    check_places(&build, text.as_bytes());
    build
}

fn refusal(text: &str) -> Option<Refusal> {
    SidecarBuild::read(text.as_bytes()).err()
}

/// The same sidecar with every prefix but `xml` changed.
pub(super) fn with_other_prefixes(text: &str) -> String {
    with_changed(text, &PREFIXES)
}

/// The same sidecar with the properties' prefixes changed, and those of the frame, `x` and `rdf`,
/// as they were.
fn with_other_property_prefixes(text: &str) -> String {
    let prefixes: Vec<_> = PREFIXES
        .into_iter()
        .filter(|prefix| !matches!(*prefix, "x" | "rdf"))
        .collect();
    with_changed(text, &prefixes)
}

fn with_changed(text: &str, prefixes: &[&str]) -> String {
    let mut text = text.to_owned();
    for prefix in prefixes {
        for before in ["xmlns:", "<", "</", " ", "\n"] {
            for after in [":", "="] {
                if (before == "xmlns:") == (after == "=") {
                    text = text.replace(
                        &format!("{before}{prefix}{after}"),
                        &format!("{before}z{prefix}{after}"),
                    );
                }
            }
        }
    }
    text
}

/// Checks that every place holds what it says, and that the places put together are the file.
pub(super) fn check_places(build: &SidecarBuild, bytes: &[u8]) {
    assert!(
        build.encoding().encode(build.text()) == bytes,
        "not the same bytes"
    );
    check_element(build, build.rdf());
    let rdf = build.rdf().whole().range();
    let mut last = rdf.start;
    for description in build.descriptions() {
        check_element(build, *description);
        let whole = description.whole().range();
        assert!(last <= whole.start && whole.end <= rdf.end);
        last = whole.end;
    }

    let mut wholes = Vec::new();
    for property in build.properties() {
        let description = build.descriptions()[property.description];
        let whole = check_written(build, property.written, property.name);
        let around = match property.written {
            Written::Attribute(_) => description.start_tag(),
            Written::Element(_) => description.content().unwrap(),
        };
        assert!(is_in(whole, around));
        if let Ok(value) = &property.value {
            check_value(build, value, property.written);
        }
        wholes.push(whole.range());
    }
    // Attributes come before elements, and the file's order is kept otherwise.
    let mut again = String::new();
    let mut end = 0;
    for whole in wholes {
        assert!(end <= whole.start);
        again.push_str(&build.text()[end..whole.start]);
        again.push_str(&build.text()[whole.clone()]);
        end = whole.end;
    }
    again.push_str(&build.text()[end..]);
    assert_eq!(again, build.text());
}

fn is_in(inner: Place, outer: Place) -> bool {
    outer.range().start <= inner.range().start && inner.range().end <= outer.range().end
}

fn check_element(build: &SidecarBuild, element: ElementPlace) {
    let part = |place| build.part(place).unwrap();
    let whole = part(element.whole());
    let start_tag = part(element.start_tag());
    let name = part(element.name());
    assert!(start_tag.starts_with(&format!("<{name}")) && start_tag.ends_with('>'));
    match (element.content(), element.end_tag()) {
        (Some(content), Some(end_tag)) => {
            assert!(!start_tag.ends_with("/>"));
            assert_eq!([start_tag, part(content), part(end_tag)].concat(), whole);
            assert!(part(end_tag).starts_with(&format!("</{name}")));
            assert!(part(end_tag).ends_with('>'));
        }
        (None, None) => {
            assert_eq!(start_tag, whole);
            assert!(whole.ends_with("/>"));
        }
        other => panic!("{other:?}"),
    }
}

fn check_attribute(build: &SidecarBuild, attribute: AttributePlace) {
    let part = |place| build.part(place).unwrap();
    let whole = part(attribute.whole());
    let quote = whole.chars().last().unwrap();
    assert!(matches!(quote, '"' | '\''));
    let (name, rest) = whole.split_once('=').unwrap();
    assert_eq!(name.trim(), part(attribute.name()));
    assert_eq!(
        rest.trim_start(),
        format!("{quote}{}{quote}", part(attribute.value()))
    );
    let with_space = part(attribute.with_space());
    assert!(with_space.starts_with(char::is_whitespace));
    assert_eq!(with_space.trim_start(), whole);
}

/// Checks the place of a property or a field, and gives the whole of it.
fn check_written(build: &SidecarBuild, written: Written, name: Name) -> Place {
    let (whole, qualified) = match written {
        Written::Element(element) => {
            check_element(build, element);
            (element.whole(), element.name())
        }
        Written::Attribute(attribute) => {
            check_attribute(build, attribute);
            (attribute.whole(), attribute.name())
        }
    };
    let qualified = build.part(qualified).unwrap();
    let local = qualified
        .split_once(':')
        .map_or(qualified, |(_, name)| name);
    assert_eq!(build.local_name(name), local);
    whole
}

fn check_value(build: &SidecarBuild, value: &Value, written: Written) {
    match value {
        Value::Text(text) => {
            let expected = match written {
                Written::Element(element) => element.content(),
                Written::Attribute(attribute) => Some(attribute.value()),
            };
            assert_eq!(text.place(), expected);
            assert_eq!(
                text.is_attribute(),
                matches!(written, Written::Attribute(_))
            );
            assert!(build.value(*text).is_some());
        }
        Value::List(list) => {
            let Written::Element(around) = written else {
                panic!("a list in an attribute");
            };
            check_element(build, list.element);
            assert!(is_in(list.element.whole(), around.content().unwrap()));
            for item in &list.items {
                check_element(build, item.element);
                assert!(is_in(item.element.whole(), list.element.content().unwrap()));
                if let Some(language) = item.language {
                    check_attribute(build, language);
                    assert!(is_in(language.whole(), item.element.start_tag()));
                }
                check_value(build, &item.value, Written::Element(item.element));
            }
        }
        Value::Structure(structure) => {
            let Written::Element(around) = written else {
                panic!("a structure in an attribute");
            };
            let holder = match structure.form {
                StructureForm::Description(element) => {
                    check_element(build, element);
                    assert!(is_in(element.whole(), around.content().unwrap()));
                    element
                }
                StructureForm::ParseType | StructureForm::Attributes => around,
            };
            for field in &structure.fields {
                let whole = check_written(build, field.written, field.name);
                assert!(is_in(whole, holder.whole()));
                check_value(build, &field.value, field.written);
            }
        }
    }
}

/// The usual prefix, or the address when it has none here.
pub(crate) fn name_of(build: &SidecarBuild, name: Name) -> String {
    let address = build.address(name);
    let prefix = match address {
        "http://example.com/ns/1.0/" => "e",
        "http://ns.adobe.com/camera-raw-settings/1.0/" => "crs",
        "http://darktable.sf.net/" => "darktable",
        RDF => "rdf",
        _ => NAMESPACES
            .iter()
            .find(|(_, known)| *known == address)
            .map_or(address, |(prefix, _)| prefix),
    };
    format!("{prefix}:{}", build.local_name(name))
}

/// A value in short: `"text"`, `Bag["a", "b"]`, `Alt[en "a"]`, `{e:f "a"}`.
fn shown(build: &SidecarBuild, value: &Value) -> String {
    match value {
        Value::Text(text) => format!("{:?}", build.value(*text).unwrap()),
        Value::List(list) => {
            let items: Vec<_> = list
                .items
                .iter()
                .map(|item| {
                    let value = shown(build, &item.value);
                    match build.language(item) {
                        Some(language) => format!("{language} {value}"),
                        None => value,
                    }
                })
                .collect();
            format!("{:?}[{}]", list.kind, items.join(", "))
        }
        Value::Structure(structure) => {
            let fields: Vec<_> = structure
                .fields
                .iter()
                .map(|field| {
                    let value = shown(build, &field.value);
                    format!("{} {value}", name_of(build, field.name))
                })
                .collect();
            format!("{{{}}}", fields.join(", "))
        }
    }
}

/// All properties, one on each line.
pub(super) fn all_shown(build: &SidecarBuild) -> Vec<String> {
    build
        .properties()
        .iter()
        .map(|property| {
            let value = match &property.value {
                Ok(value) => shown(build, value),
                Err(reason) => format!("{reason:?}"),
            };
            format!("{} {value}", name_of(build, property.name))
        })
        .collect()
}

/// The value of the only property, the same with other prefixes.
fn only_value(attributes: &str, properties: &str) -> String {
    let text = with(attributes, properties);
    let shown = all_shown(&read(&text));
    let other = with_other_prefixes(&text);
    assert!(other.contains("<zrdf:Description"));
    assert_eq!(shown, all_shown(&read(&other)));
    assert_eq!(shown.len(), 1, "{text}");
    shown[0].clone()
}

#[test]
fn the_golden_sidecar_is_read() {
    let build = SidecarBuild::read(GOLDEN).unwrap();
    check_places(&build, GOLDEN);
    assert_eq!(build.descriptions().len(), 4);
    assert_eq!(
        all_shown(&build),
        [
            r#"dc:subject Bag["sample", "metadata", "åäö"]"#,
            r#"dc:title Alt[x-default "Synthetic sample"]"#,
            r#"exif:DateTimeOriginal "2026-05-17T10:20:30+02:00""#,
            r#"tiff:Orientation "6""#,
            r#"xmp:Label "Red""#,
            r#"xmp:Rating "3""#,
        ]
    );
    let address = namespace_address("xmp").unwrap();
    let rating = build.property(address, "Rating").unwrap();
    assert_eq!(rating.description, 3);
    let Written::Element(element) = rating.written else {
        panic!("{rating:?}");
    };
    assert_eq!(
        build.part(element.whole()),
        Some("<xmp:Rating>3</xmp:Rating>")
    );
    assert_eq!(build.part(element.content().unwrap()), Some("3"));
    assert!(build.property(address, "rating").is_none());
    assert!(build.property("xmp", "Rating").is_none());
}

#[test]
fn the_samples_are_read_with_any_prefix() {
    let expected: [&[&str]; 4] = [
        &[
            r#"xmp:Rating "4""#,
            r#"xmp:Label "Blå""#,
            r#"xmp:CreateDate "2026-05-17T10:20:30.25""#,
            r#"tiff:Orientation "8""#,
            r#"exif:ExposureTime "1/250""#,
            r#"exif:GPSLatitude "59,19.5N""#,
            r#"exif:GPSLongitude "18,3.25E""#,
            r#"exif:GPSAltitude "125/10""#,
            r#"photoshop:DateCreated "2026-05-17T10:20:30+02:00""#,
            r#"photoshop:City "Exempelstad & omnejd""#,
            r#"crs:Version "15.0""#,
            r#"crs:HasSettings "True""#,
            r#"dc:title Alt[x-default "Exempel <1>"]"#,
            r#"dc:creator Seq["Test Testsson"]"#,
            r#"dc:subject Bag["sjö", "北"]"#,
            r#"lr:hierarchicalSubject Bag["natur|sjö", "natur|berg"]"#,
            r#"Iptc4xmpCore:CreatorContactInfo {Iptc4xmpCore:CiAdrCity "Exempelstad", Iptc4xmpCore:CiEmailWork "test@example.com"}"#,
            r#"crs:ToneCurvePV2012 Seq["0, 0", "255, 255"]"#,
        ],
        &[
            r#"xmp:Rating "2""#,
            r#"xmp:RatingPercent "25""#,
            r#"xmp:CreatorTool "Exempelprogram 1.0""#,
            r#"photoshop:Headline "En rubrik""#,
            r#"Iptc4xmpExt:LocationCreated Bag[{Iptc4xmpExt:City "Exempelstad", Iptc4xmpExt:CountryName "Exempelland", exif:GPSLatitude "59,19.5N", exif:GPSLongitude "18,3.25W"}]"#,
            r#"e:Versions Seq[{e:number "1", e:name "a"}, {e:number "2", e:name "b"}]"#,
        ],
        &[
            r#"photoshop:DateCreated "2026-05-17T10:20:30+02:00""#,
            r#"photoshop:Credit "Exempelbyrån""#,
            r#"dc:description Alt[x-default "Första\nandra", en "First"]"#,
            r#"xmpRights:WebStatement "https://example.com/rights""#,
            r#"xmp:Rating "5""#,
        ],
        &[
            r#"exif:DateTimeOriginal "2026:05:17 10:20:30.000""#,
            r#"xmp:Rating "1""#,
            r#"darktable:import_timestamp "63914000000000000""#,
            r#"darktable:xmp_version "5""#,
            r#"darktable:auto_presets_applied "1""#,
            r#"darktable:masks_history Seq[]"#,
            r#"darktable:history Seq[{darktable:num "0", darktable:operation "rawprepare", darktable:enabled "1"}, {darktable:num "1", darktable:operation "demosaic", darktable:enabled "1"}]"#,
            r#"dc:subject Bag["älg", "skog"]"#,
            r#"lr:hierarchicalSubject Bag["djur|älg", "skog"]"#,
        ],
    ];
    for ((name, text), expected) in SAMPLES.into_iter().zip(expected) {
        assert_eq!(all_shown(&read(text)), expected, "{name}");
        let other = with_other_prefixes(text);
        assert!(!other.contains("<rdf:") && !other.contains(" xmp:"));
        assert_eq!(all_shown(&read(&other)), expected, "{name}");
    }
}

#[test]
fn every_encoding_gives_the_file_back() {
    for text in [LIGHTROOM, PHOTO_MECHANIC] {
        let expected = all_shown(&read(text));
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
            let bytes = encoding.encode(text);
            let build = SidecarBuild::read(&bytes).unwrap();
            assert_eq!(build.encoding(), encoding);
            assert_eq!(build.text(), text);
            check_places(&build, &bytes);
            assert_eq!(all_shown(&build), expected);
        }
    }
    assert_eq!(
        Encoding::Utf16Le.encode("a😀"),
        b"\xff\xfea\0\x3d\xd8\x00\xde"
    );
    assert_eq!(Encoding::Utf16Be.encode("a"), b"\xfe\xff\0a");
}

#[test]
fn the_declaration_must_name_the_encoding_the_file_is_in() {
    let body = with("xmp:Label=\"å\"", "");
    let utf8 = Encoding::Utf8 {
        byte_order_mark: false,
    };
    let read = |encoding: Encoding, declaration: &str| {
        SidecarBuild::read(&encoding.encode(&format!("{declaration}{body}"))).err()
    };
    let other = Some(Refusal::OtherEncoding);
    let wrong = Some(Refusal::NotWellFormed(XmlFault::Declaration));
    for (encoding, declaration, expected) in [
        (utf8, "<?xml version='1.0'?>", None),
        (utf8, "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n", None),
        (
            utf8,
            "<?xml version='1.0' encoding='UTF-8' standalone='yes' ?>",
            None,
        ),
        (utf8, "<?xml version='1.0' encoding='UTF-16'?>", other),
        (utf8, "<?xml version='1.0' encoding='ISO-8859-1'?>", other),
        (utf8, "<?xml version='1.0' encoding='US-ASCII'?>", other),
        (Encoding::Utf16Le, "", None),
        (
            Encoding::Utf16Le,
            "<?xml version='1.0' encoding='UTF-16'?>",
            None,
        ),
        (
            Encoding::Utf16Be,
            "<?xml version='1.0' encoding='utf-16'?>",
            None,
        ),
        (
            Encoding::Utf16Be,
            "<?xml version='1.0' encoding='UTF-8'?>",
            other,
        ),
        (utf8, "<?xml version='1.1'?>", wrong),
        (utf8, "<?xml encoding='UTF-8'?>", wrong),
        (utf8, "<?xml?>", wrong),
        (utf8, "<?xml encoding='UTF-8' version='1.0'?>", wrong),
        (utf8, "<?xml version='1.0' version='1.0'?>", wrong),
        (utf8, "<?xml version='1.0' standalone='maybe'?>", wrong),
        (utf8, "<?xml version='1.0' other='a'?>", wrong),
        (utf8, "\n<?xml version='1.0'?>", wrong),
        (utf8, "<?xml version='1.0'?><?xml version='1.0'?>", wrong),
    ] {
        assert_eq!(read(encoding, declaration), expected, "{declaration}");
    }

    let utf16 = Encoding::Utf16Le.encode(&body);
    let utf16_be = Encoding::Utf16Be.encode(&body);
    let mut utf32 = b"\xff\xfe\0\0".to_vec();
    utf32.extend(body.chars().flat_map(|c| u32::from(c).to_le_bytes()));
    for bytes in [&utf16[2..], &utf16_be[2..], &utf32] {
        assert_eq!(SidecarBuild::read(bytes).err(), other);
    }

    let wrong = Some(Refusal::WrongBytes);
    let mut latin1 = body.replace('å', "a").into_bytes();
    let position = latin1.iter().rposition(|&byte| byte == b'"').unwrap() - 1;
    latin1[position] = 0xe5;
    assert_eq!(SidecarBuild::read(&latin1).err(), wrong);
    // Half a unit, and half a surrogate pair.
    assert_eq!(SidecarBuild::read(&utf16[..utf16.len() - 1]).err(), wrong);
    let mut lone = utf16;
    lone.extend(b"\x3d\xd8");
    assert_eq!(SidecarBuild::read(&lone).err(), wrong);
}

#[test]
fn every_frame_is_read() {
    let rdf = format!(
        "<rdf:RDF {DECLARED}><rdf:Description rdf:about=''><xmp:Rating>3</xmp:Rating></rdf:Description></rdf:RDF>"
    );
    let begin = "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>";
    let xmpmeta =
        format!("<x:xmpmeta xmlns:x='adobe:ns:meta/' x:own='a' own='b'>{rdf}</x:xmpmeta>");
    for text in [
        rdf.clone(),
        xmpmeta.clone(),
        format!("{begin}{rdf}<?xpacket end='w'?>"),
        format!("{begin}\n{xmpmeta}\n      \n<?xpacket end=\"w\"?>\n"),
        format!("<?xml version='1.0'?>{begin}{xmpmeta}<?xpacket end='w' ?>"),
        format!("<!-- a -->{begin}{xmpmeta}<!-- b --><?other?><?xpacket end='w'?>"),
        format!(
            "{} bytes='100'?>{rdf}<?xpacket end='w'?>",
            &begin[..begin.len() - 2]
        ),
    ] {
        assert_eq!(all_shown(&read(&text)), [r#"xmp:Rating "3""#], "{text}");
        let other = with_other_prefixes(&text);
        assert_eq!(all_shown(&read(&other)), [r#"xmp:Rating "3""#], "{other}");
    }

    // Comments and instructions around the properties are nobody's value.
    let text = in_rdf(
        "<!-- a --><?b c?><rdf:Description><!-- d --><?e?><xmp:Rating>3</xmp:Rating><!-- f -->\
         </rdf:Description>",
    );
    assert_eq!(all_shown(&read(&text)), [r#"xmp:Rating "3""#]);
}

#[test]
fn no_and_several_descriptions_are_read() {
    for content in ["", "\n  "] {
        let build = read(&in_rdf(content));
        assert!(build.descriptions().is_empty() && build.properties().is_empty());
        let part = build.part(build.rdf().content().unwrap());
        assert_eq!(part, Some(content));
        assert_eq!(build.prefix_of(build.rdf().scope(), RDF), Some("rdf"));
    }
    let build = read(&format!("<rdf:RDF {DECLARED}/>"));
    assert_eq!(build.rdf().content(), None);

    // None and an empty one are about the same thing, and so are two that say the same.
    for (first, second) in [
        ("", "rdf:about=''"),
        ("rdf:about='uuid:a&amp;b'", "rdf:about='uuid:a&#38;b'"),
    ] {
        let build = read(&in_rdf(&format!(
            "<rdf:Description {first}/><rdf:Description {second} xmp:Label='a'/>"
        )));
        assert_eq!(build.descriptions().len(), 2);
        assert_eq!(build.properties()[0].description, 1);
    }
}

#[test]
fn every_form_of_a_value_is_read() {
    for (properties, expected) in [
        // Text.
        ("<e:p>a</e:p>", r#""a""#),
        ("<e:p></e:p>", r#""""#),
        ("<e:p/>", r#""""#),
        ("<e:p> a\n </e:p>", r#"" a\n ""#),
        ("<e:p >a\r\nb\rc</e:p\n>", r#""a\nb\nc""#),
        (
            "<e:p>&lt;&gt;&amp;&apos;&quot;&#229;&#xE5;&#x1F600;&#13;&#10;</e:p>",
            "\"<>&'\\\"åå😀\\r\\n\"",
        ),
        // Lists.
        (
            "<e:p><rdf:Bag><rdf:li>a</rdf:li><rdf:li/></rdf:Bag></e:p>",
            r#"Bag["a", ""]"#,
        ),
        (
            "<e:p>\n<rdf:Seq>\n<rdf:li>a</rdf:li>\n</rdf:Seq>\n</e:p>",
            r#"Seq["a"]"#,
        ),
        ("<e:p><rdf:Bag/></e:p>", "Bag[]"),
        ("<e:p><rdf:Seq> </rdf:Seq></e:p>", "Seq[]"),
        (
            "<e:p><rdf:Alt><rdf:li xml:lang='x-default'>a</rdf:li>\
             <rdf:li xml:lang = \"sv-SE\">b</rdf:li></rdf:Alt></e:p>",
            r#"Alt[x-default "a", sv-SE "b"]"#,
        ),
        (
            "<e:p><rdf:Alt><rdf:li>a</rdf:li><rdf:li>b</rdf:li></rdf:Alt></e:p>",
            r#"Alt["a", "b"]"#,
        ),
        (
            "<e:p><rdf:Bag><rdf:li><rdf:Seq><rdf:li>a</rdf:li></rdf:Seq></rdf:li></rdf:Bag></e:p>",
            r#"Bag[Seq["a"]]"#,
        ),
        // Structures.
        (
            "<e:p><rdf:Description><e:f>a</e:f>\n<dc:f>b</dc:f></rdf:Description></e:p>",
            r#"{e:f "a", dc:f "b"}"#,
        ),
        (
            "<e:p><rdf:Description e:f='a'><e:g>b</e:g></rdf:Description></e:p>",
            r#"{e:f "a", e:g "b"}"#,
        ),
        ("<e:p><rdf:Description/></e:p>", "{}"),
        (
            "<e:p rdf:parseType='Resource'>\n<e:f>a</e:f></e:p>",
            r#"{e:f "a"}"#,
        ),
        ("<e:p rdf:parseType='Resource'/>", "{}"),
        ("<e:p e:f='a' dc:f=\"b\"/>", r#"{e:f "a", dc:f "b"}"#),
        ("<e:p e:f='a'></e:p>", r#"{e:f "a"}"#),
        // Structures in lists, and lists in structures.
        (
            "<e:p><rdf:Bag><rdf:li rdf:parseType='Resource'><e:f>a</e:f></rdf:li>\
             <rdf:li><rdf:Description e:f='b'/></rdf:li><rdf:li e:f='c'/></rdf:Bag></e:p>",
            r#"Bag[{e:f "a"}, {e:f "b"}, {e:f "c"}]"#,
        ),
        (
            "<e:p rdf:parseType='Resource'><e:f><rdf:Alt><rdf:li xml:lang='en'>a</rdf:li>\
             </rdf:Alt></e:f><e:g rdf:parseType='Resource'><e:f>b</e:f></e:g></e:p>",
            r#"{e:f Alt[en "a"], e:g {e:f "b"}}"#,
        ),
    ] {
        assert_eq!(
            only_value("", properties),
            format!("e:p {expected}"),
            "{properties}"
        );
    }

    for (attribute, expected) in [
        ("e:p='a'", r#""a""#),
        ("e:p = \"it's\"", r#""it's""#),
        ("e:p=''", r#""""#),
        ("e:p='a\r\nb\tc\nd\re'", r#""a b c d e""#),
        ("e:p='&#10;&#9;&quot;>'", r#""\n\t\">""#),
    ] {
        assert_eq!(only_value(attribute, ""), format!("e:p {expected}"));
    }

    // Two prefixes for one address, and the default namespace.
    let build = read(&with(
        "xmlns:two='http://example.com/ns/1.0/'",
        "<e:p>a</e:p><two:q>b</two:q><r xmlns='http://example.com/ns/1.0/'>c</r>",
    ));
    assert_eq!(
        all_shown(&build),
        [r#"e:p "a""#, r#"e:q "b""#, r#"e:r "c""#]
    );
}

#[test]
fn a_property_that_cannot_be_changed_does_not_stop_the_others() {
    use Unchangeable as U;
    let bag = |item: &str| format!("<e:p><rdf:Bag>{item}</rdf:Bag></e:p>");
    let alt = |items: &str| format!("<e:p><rdf:Alt>{items}</rdf:Alt></e:p>");
    let structure = |fields: &str| format!("<e:p rdf:parseType='Resource'>{fields}</e:p>");
    let cases: Vec<(String, U)> = vec![
        ("<e:p rdf:resource='a'/>".into(), U::Resource),
        (bag("<rdf:li rdf:resource='a'/>"), U::Resource),
        (structure("<e:f rdf:resource='a'/>"), U::Resource),
        (
            structure("<e:f><rdf:Bag><rdf:li rdf:resource='a'/></rdf:Bag></e:f>"),
            U::Resource,
        ),
        (
            structure("<rdf:value>a</rdf:value><e:q>b</e:q>"),
            U::Qualifier,
        ),
        (
            "<e:p><rdf:Description><rdf:value>a</rdf:value></rdf:Description></e:p>".into(),
            U::Qualifier,
        ),
        ("<e:p rdf:value='a' e:q='b'/>".into(), U::Qualifier),
        (
            "<e:p><rdf:Description rdf:value='a'/></e:p>".into(),
            U::Qualifier,
        ),
        (
            bag("<rdf:li rdf:parseType='Resource'><rdf:value>a</rdf:value></rdf:li>"),
            U::Qualifier,
        ),
        ("<e:p><e:T><e:f>a</e:f></e:T></e:p>".into(), U::TypedNode),
        (bag("<rdf:li><e:T/></rdf:li>"), U::TypedNode),
        (
            structure("<rdf:type rdf:resource='a'/><e:f>a</e:f>"),
            U::TypedNode,
        ),
        ("<e:p xml:lang='en'>a</e:p>".into(), U::Language),
        ("<e:p xml:lang='en'/>".into(), U::Language),
        (bag("<rdf:li xml:lang='en'>a</rdf:li>"), U::Language),
        (
            "<e:p><rdf:Seq><rdf:li xml:lang='en'>a</rdf:li></rdf:Seq></e:p>".into(),
            U::Language,
        ),
        (
            "<e:p><rdf:Alt xml:lang='en'><rdf:li>a</rdf:li></rdf:Alt></e:p>".into(),
            U::Language,
        ),
        (
            "<e:p><rdf:Description xml:lang='en'/></e:p>".into(),
            U::Language,
        ),
        (structure("<e:f xml:lang='en'>a</e:f>"), U::Language),
        (alt("<rdf:li xml:lang=''>a</rdf:li>"), U::Language),
        (
            alt("<rdf:li xml:lang='en' rdf:parseType='Resource'/>"),
            U::Language,
        ),
        (
            alt("<rdf:li xml:lang='en'>a</rdf:li><rdf:li xml:lang='EN'>b</rdf:li>"),
            U::RepeatedLanguage,
        ),
        ("<e:p>a<!-- b --></e:p>".into(), U::Comment),
        ("<e:p><!-- b --><rdf:Bag/></e:p>".into(), U::Comment),
        (bag("<!-- b -->"), U::Comment),
        (bag("<rdf:li>a<!-- b --></rdf:li>"), U::Comment),
        (structure("<e:f><!-- b --></e:f>"), U::Comment),
        ("<e:p><![CDATA[a]]></e:p>".into(), U::CData),
        (bag("<rdf:li>a<![CDATA[]]></rdf:li>"), U::CData),
        ("<e:p>a<?b c?></e:p>".into(), U::ProcessingInstruction),
        (structure("<?b?>"), U::ProcessingInstruction),
        ("<e:p rdf:datatype='a'>b</e:p>".into(), U::Datatype),
        ("<e:p rdf:ID='a'>b</e:p>".into(), U::Id),
        ("<e:p rdf:nodeID='a'/>".into(), U::NodeId),
        (
            "<e:p><rdf:Description rdf:nodeID='a'/></e:p>".into(),
            U::NodeId,
        ),
        (
            "<e:p rdf:parseType='Literal'><b/></e:p>".into(),
            U::ParseType,
        ),
        ("<e:p rdf:parseType='resource'/>".into(), U::ParseType),
        (
            structure("<e:f>a</e:f><e:g/><e:f>a</e:f>"),
            U::RepeatedField,
        ),
        (
            "<e:p><rdf:Description e:f='a'><e:f>a</e:f></rdf:Description></e:p>".into(),
            U::RepeatedField,
        ),
        (
            structure(&format!(
                "{}<e:f3/>",
                (0..20).map(|n| format!("<e:f{n}/>")).collect::<String>()
            )),
            U::RepeatedField,
        ),
        ("<e:p>a<rdf:Bag/></e:p>".into(), U::MixedText),
        ("<e:p><rdf:Bag/>&#32;</e:p>".into(), U::MixedText),
        (bag("a"), U::MixedText),
        (structure("a"), U::MixedText),
        (structure("<e:f/>a"), U::MixedText),
        ("<e:p><rdf:Bag/><rdf:Bag/></e:p>".into(), U::SeveralValues),
        (
            "<e:p><rdf:Description/><rdf:Seq/></e:p>".into(),
            U::SeveralValues,
        ),
        ("<p>a</p>".into(), U::NoNamespace),
        (structure("<f>a</f>"), U::NoNamespace),
        ("<e:p resource='a'/>".into(), U::NoNamespace),
        // The forms that no reason above is for.
        ("<e:p e:f='a'>b</e:p>".into(), U::UnknownForm),
        ("<e:p e:f='a'> </e:p>".into(), U::UnknownForm),
        ("<e:p e:f='a'><rdf:Bag/></e:p>".into(), U::UnknownForm),
        (
            "<e:p rdf:parseType='Resource' e:f='a'/>".into(),
            U::UnknownForm,
        ),
        ("<e:p xml:space='preserve'>a</e:p>".into(), U::UnknownForm),
        (
            "<e:p><rdf:Description rdf:about=''/></e:p>".into(),
            U::UnknownForm,
        ),
        ("<e:p><rdf:li>a</rdf:li></e:p>".into(), U::UnknownForm),
        (bag("<e:f>a</e:f>"), U::UnknownForm),
        (bag("<rdf:_1>a</rdf:_1>"), U::UnknownForm),
        ("<e:p><rdf:Bag e:f='a'/></e:p>".into(), U::UnknownForm),
        ("<e:p rdf:other='a'>b</e:p>".into(), U::UnknownForm),
    ];
    for (property, reason) in cases {
        let text = with(
            "",
            &format!("<xmp:Rating>3</xmp:Rating>{property}<xmp:Label>a</xmp:Label>"),
        );
        for text in [with_other_prefixes(&text), text] {
            let build = read(&text);
            let [before, changed, after] = build.properties() else {
                panic!("{text}");
            };
            assert_eq!(changed.value, Err(reason), "{property}");
            assert_eq!(shown(&build, before.value.as_ref().unwrap()), r#""3""#);
            assert_eq!(shown(&build, after.value.as_ref().unwrap()), r#""a""#);
        }
    }
}

#[test]
fn a_property_of_rdf_or_without_a_namespace_cannot_be_changed() {
    let text = with(
        "other='a' rdf:type='b' e:q='c'",
        "<rdf:_1>d</rdf:_1><xml:p>e</xml:p>",
    );
    assert_eq!(
        all_shown(&read(&text)),
        [
            ":other NoNamespace",
            "rdf:type TypedNode",
            r#"e:q "c""#,
            "rdf:_1 UnknownForm",
            "http://www.w3.org/XML/1998/namespace:p UnknownForm",
        ]
    );
}

#[test]
fn a_language_from_above_reaches_every_property() {
    let property = "<e:p>a</e:p>";
    let description = |attribute: &str| {
        format!("<rdf:Description e:q='b' {attribute}>{property}</rdf:Description>")
    };
    let language = "xml:lang='en'";
    for (text, reason) in [
        (in_rdf(&description(language)), "InheritedLanguage"),
        (
            in_rdf(&description("")).replace("<rdf:RDF ", "<rdf:RDF xml:lang='en' "),
            "InheritedLanguage",
        ),
        (
            in_rdf(&description("")).replace("<x:xmpmeta ", "<x:xmpmeta xml:lang='en' "),
            "InheritedLanguage",
        ),
        (in_rdf(&description("xml:space='default'")), "UnknownForm"),
    ] {
        let shown = all_shown(&read(&text));
        assert_eq!(shown, [format!("e:q {reason}"), format!("e:p {reason}")]);
    }
    // Only the one in whose element it stands.
    let text = in_rdf(&format!(
        "<rdf:Description {language} e:q='b'/><rdf:Description>{property}</rdf:Description>"
    ));
    assert_eq!(
        all_shown(&read(&text)),
        ["e:q InheritedLanguage", r#"e:p "a""#]
    );
}

#[test]
fn a_file_that_is_not_well_formed_is_refused() {
    use XmlFault as F;
    let good = with("", "<e:p>a</e:p>");
    let property = |property: &str| with("", property);
    let cases: Vec<(String, F)> = vec![
        (String::new(), F::NoRoot),
        (" \n".into(), F::NoRoot),
        ("<!-- a -->".into(), F::NoRoot),
        ("<a>".into(), F::OpenElement),
        (good.replace("</x:xmpmeta>", ""), F::OpenElement),
        (format!("{good}<a/>"), F::SecondRoot),
        (format!("{good}{good}"), F::SecondRoot),
        (format!("{good}a"), F::TextOutsideRoot),
        (format!("a{good}"), F::TextOutsideRoot),
        (format!("{good}&#32;"), F::TextOutsideRoot),
        (format!("{good}<![CDATA[]]>"), F::TextOutsideRoot),
        (format!("\u{feff}\u{feff}{good}"), F::TextOutsideRoot),
        (property("<e:p a='1' a='1'/>"), F::RepeatedAttribute),
        (property("<e:p e:a='1' e:a='2'/>"), F::RepeatedAttribute),
        (
            property("<e:p xmlns:f='http://example.com/ns/1.0/' e:a='1' f:a='2'/>"),
            F::RepeatedAttribute,
        ),
        (
            property("<e:p xmlns:f='a' xmlns:f='a'/>"),
            F::RepeatedAttribute,
        ),
        (property("<e:p xmlns='a' xmlns='b'/>"), F::RepeatedAttribute),
        (
            property(&format!(
                "<e:p {}e:a3=''/>",
                (0..20).map(|n| format!("e:a{n}='' ")).collect::<String>()
            )),
            F::RepeatedAttribute,
        ),
        (property("<f:p/>"), F::UndeclaredPrefix),
        (property("<e:p f:a='1'/>"), F::UndeclaredPrefix),
        (property("<e:p xmlns:f='a'/><f:p/>"), F::UndeclaredPrefix),
        (property("<xmlns:p/>"), F::UndeclaredPrefix),
        (property("<e:p xmlns:f=''/>"), F::Namespace),
        (property("<e:p xmlns:xmlns='a'/>"), F::Namespace),
        (property("<e:p xmlns:xml='a'/>"), F::Namespace),
        (
            property("<e:p xmlns:f='http://www.w3.org/XML/1998/namespace'/>"),
            F::Namespace,
        ),
        (
            property("<e:p xmlns='http://www.w3.org/2000/xmlns/'/>"),
            F::Namespace,
        ),
        (property("<e:p>\u{1}</e:p>"), F::ForbiddenCharacter),
        (property("<e:p>\0</e:p>"), F::ForbiddenCharacter),
        (property("<e:p>\u{ffff}</e:p>"), F::ForbiddenCharacter),
        (property("<e:p e:f='\u{b}'/>"), F::ForbiddenCharacter),
        (property("<e:p>&#0;</e:p>"), F::ForbiddenCharacter),
        (property("<e:p>&#x1F;</e:p>"), F::ForbiddenCharacter),
        (property("<e:p>&#xD800;</e:p>"), F::ForbiddenCharacter),
        (property("<e:p>&#99999999999;</e:p>"), F::ForbiddenCharacter),
        (property("<e:p e:f='&#xFFFE;'/>"), F::ForbiddenCharacter),
        (property("<e:p>a</e:q>"), F::Syntax),
        (property("<e:p>a</e:p e:f='a'>"), F::Syntax),
        (property("<e:p>a</ e:p>"), F::Syntax),
        (property("</e:p>"), F::Syntax),
        (property("< e:p/>"), F::Syntax),
        (property("<>"), F::Syntax),
        (property("</>"), F::Syntax),
        (property("<e:p e:f/>"), F::Syntax),
        (property("<e:p e:f=a/>"), F::Syntax),
        (property("<e:p e:f='a'e:g='b'/>"), F::Syntax),
        (property("<e:p e:f='a<b'/>"), F::Syntax),
        (property("<e:p e:f='a' / >"), F::Syntax),
        (property("<e:p e:f=\"a'/>"), F::Syntax),
        (property("<e:p:q/>"), F::Syntax),
        (property("<e:/>"), F::Syntax),
        (property("<:p/>"), F::Syntax),
        (property("<e:1/>"), F::Syntax),
        (property("<e:p$/>"), F::Syntax),
        (property("<e:p xmlns:='a'/>"), F::Syntax),
        (property("<e:p>a]]>b</e:p>"), F::Syntax),
        (property("<e:p>&</e:p>"), F::Syntax),
        (property("<e:p>& ;</e:p>"), F::Syntax),
        (property("<e:p>&lt</e:p>"), F::Syntax),
        (property("<e:p>&#;</e:p>"), F::Syntax),
        (property("<e:p>&#x;</e:p>"), F::Syntax),
        (property("<e:p>&#+65;</e:p>"), F::Syntax),
        (property("<e:p>&#X41;</e:p>"), F::Syntax),
        (property("<e:p e:f='&'/>"), F::Syntax),
        (property("<e:p e:f='a & b;'/>"), F::Syntax),
        (property("<!-- a -- b -->"), F::Syntax),
        (property("<!-- a --->"), F::Syntax),
        (property("<!-->"), F::Syntax),
        (property("<!--->"), F::Syntax),
        (property("<!a>"), F::Syntax),
        (property("<![CDATA[a]]"), F::Syntax),
        (property("<?>"), F::Syntax),
        (property("<??>"), F::Syntax),
        (property("<? a?>"), F::Syntax),
        (property("<?1?>"), F::Syntax),
        (property("<?XML a?>"), F::Syntax),
        (property("<?xml version='1.0'?>"), F::Declaration),
    ];
    for (text, fault) in cases {
        assert_eq!(
            refusal(&text),
            Some(Refusal::NotWellFormed(fault)),
            "{text}"
        );
    }
}

#[test]
fn a_file_that_is_not_understood_is_refused() {
    use Refusal as R;
    let good = with("", "<e:p>a</e:p>");
    let description = |attributes: &str| format!("<rdf:Description {attributes}/>");
    let begin = "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>";
    let cases: Vec<(String, R)> = vec![
        (format!("<!DOCTYPE a>{good}"), R::DocumentType),
        (
            format!("<!DOCTYPE a [<!ENTITY b 'c'>]>{good}"),
            R::DocumentType,
        ),
        (with("", "<e:p>&nbsp;</e:p>"), R::UnknownEntity),
        (with("e:p='&own;'", ""), R::UnknownEntity),
        (in_rdf("&own;"), R::UnknownEntity),
        ("<html/>".into(), R::NoRdf),
        ("<x:xmpmeta xmlns:x='adobe:ns:meta/'/>".into(), R::NoRdf),
        // By its address, not its prefix.
        (
            "<rdf:RDF xmlns:rdf='http://example.com/'/>".into(),
            R::NoRdf,
        ),
        (
            good.replace("</x:", &format!("<rdf:RDF {DECLARED}/></x:")),
            R::SeveralRdf,
        ),
        (
            with("", &format!("<e:p><rdf:RDF {DECLARED}/></e:p>")),
            R::SeveralRdf,
        ),
        (in_rdf("a"), R::OtherInRdf),
        (in_rdf("&#32;"), R::OtherInRdf),
        (in_rdf("<![CDATA[ ]]>"), R::OtherInRdf),
        (in_rdf("<e:p/>"), R::OtherInRdf),
        (in_rdf("<rdf:Bag/>"), R::OtherInRdf),
        (in_rdf("<Description/>"), R::OtherInRdf),
        (in_rdf(&description("about=''")), R::AboutWithoutPrefix),
        (
            in_rdf(&description("rdf:about='' about=''")),
            R::AboutWithoutPrefix,
        ),
        (
            in_rdf(&[description("rdf:about='a'"), description("rdf:about='b'")].concat()),
            R::DifferentAbout,
        ),
        (
            in_rdf(&[description("rdf:about='a'"), description("")].concat()),
            R::DifferentAbout,
        ),
        (with("", "<e:p>a</e:p><e:p>a</e:p>"), R::RepeatedProperty),
        (with("e:p='a'", "<e:p>a</e:p>"), R::RepeatedProperty),
        (
            in_rdf(&[description("e:p='a'"), description("e:p='a'")].concat()),
            R::RepeatedProperty,
        ),
        (
            with(
                "xmlns:f='http://example.com/ns/1.0/'",
                "<e:p>a</e:p><f:p>a</f:p>",
            ),
            R::RepeatedProperty,
        ),
        // Also when one of them cannot be changed.
        (
            with("", "<e:p>a</e:p><e:p rdf:resource='a'/>"),
            R::RepeatedProperty,
        ),
        (format!("{begin}{good}<?xpacket end='r'?>"), R::ReadOnly),
        (format!("{begin}{good}<?xpacket end=\"r\" ?>"), R::ReadOnly),
        // A frame that the specification does not describe, or that is not known here.
        (format!("{begin}{good}"), R::UnknownFrame),
        (format!("{good}<?xpacket end='w'?>"), R::UnknownFrame),
        (
            format!("{begin}{begin}{good}<?xpacket end='w'?><?xpacket end='w'?>"),
            R::UnknownFrame,
        ),
        (format!("{begin}{good}<?xpacket end='x'?>"), R::UnknownFrame),
        (format!("{begin}{good}<?xpacket end=w?>"), R::UnknownFrame),
        (format!("<?xpacket end='w'?>{good}{begin}"), R::UnknownFrame),
        (with("", begin), R::UnknownFrame),
        (good.replace("x:xmpmeta", "x:xapmeta"), R::UnknownFrame),
        (
            good.replace("adobe:ns:meta/", "adobe:ns:other/"),
            R::UnknownFrame,
        ),
        (good.replace("</x:", "a</x:"), R::UnknownFrame),
        (good.replace("</x:", "<x:a/></x:"), R::UnknownFrame),
        (
            good.replace("<rdf:RDF", "<x:a><rdf:RDF")
                .replace("</rdf:RDF>", "</rdf:RDF></x:a>"),
            R::UnknownFrame,
        ),
        (
            good.replace("<rdf:RDF", "<rdf:RDF e:a='b'"),
            R::UnknownFrame,
        ),
        (in_rdf(&description("rdf:ID='a'")), R::UnknownFrame),
        (in_rdf(&description("rdf:nodeID='a'")), R::UnknownFrame),
        (with("", "a"), R::UnknownFrame),
        (with("", "<![CDATA[a]]>"), R::UnknownFrame),
    ];
    for (text, expected) in cases {
        assert_eq!(refusal(&text), Some(expected), "{text}");
    }
}

#[test]
fn names_and_values_are_read_as_xml_says() {
    // An attribute without a prefix does not take the default namespace.
    let default = "xmlns=\"http://ns.adobe.com/xap/1.0/\" Rating=\"3\"";
    let build = read(&with(default, ""));
    assert_eq!(all_shown(&build), [":Rating NoNamespace"]);
    let address = namespace_address("xmp").unwrap();
    assert!(build.property(address, "Rating").is_none());
    let build = read(&with("", &format!("<e:p {default}/>")));
    assert_eq!(all_shown(&build), ["e:p NoNamespace"]);

    // Every line end and tab in an attribute is a space of its own.
    for (value, expected) in [
        ("a\n\nb", "a  b"),
        ("a\r\n\r\nb", "a  b"),
        ("a\r\rb", "a  b"),
        ("a\n\rb", "a  b"),
        ("a\t\r\n b", "a   b"),
    ] {
        assert_eq!(
            only_value(&format!("e:p='{value}'"), ""),
            format!("e:p \"{expected}\""),
            "{value:?}"
        );
    }

    // References in a namespace's address and in a language are resolved.
    let build = read(&with(
        "xmlns:f='http://example.com/ns&#x2F;1&#46;0/' xmlns:g='http://example.com/?a&amp;b'",
        "<f:p>a</f:p><g:p>b</g:p>",
    ));
    assert_eq!(all_shown(&build).first().unwrap(), r#"e:p "a""#);
    assert!(build.property("http://example.com/?a&b", "p").is_some());
    let alt = |second: &str| {
        only_value(
            "",
            &format!(
                "<e:p><rdf:Alt><rdf:li xml:lang=\"s&#118;\">a</rdf:li>\
                 <rdf:li xml:lang=\"{second}\">b</rdf:li></rdf:Alt></e:p>"
            ),
        )
    };
    assert_eq!(alt("en"), r#"e:p Alt[sv "a", en "b"]"#);
    assert_eq!(alt("sv"), "e:p RepeatedLanguage");
    assert_eq!(alt("&#x53;V"), "e:p RepeatedLanguage");

    // `xml` may be declared for its own address, and a middle dot stands inside a name.
    let build = read(&with(
        "xmlns:xml='http://www.w3.org/XML/1998/namespace'",
        "<e:p\u{b7}q>a</e:p\u{b7}q>",
    ));
    assert_eq!(all_shown(&build), ["e:p\u{b7}q \"a\""]);
    let syntax = Some(Refusal::NotWellFormed(XmlFault::Syntax));
    for property in [
        "<e:\u{b7}p/>",
        // The Greek question mark, which looks like a semicolon.
        "<e:p\u{37e}/>",
        "<e:p e:q=`a`/>",
        "<e:p e:q='a`/>",
    ] {
        assert_eq!(refusal(&with("", property)), syntax, "{property}");
    }
}

#[test]
fn white_space_that_is_not_xmls_is_text() {
    for space in ['\u{a0}', '\u{85}', '\u{2003}', '\u{2028}', '\u{3000}'] {
        let good = with("", "<e:p>a</e:p>");
        assert_eq!(
            refusal(&format!("{good}{space}")),
            Some(Refusal::NotWellFormed(XmlFault::TextOutsideRoot))
        );
        assert_eq!(
            refusal(&in_rdf(&space.to_string())),
            Some(Refusal::OtherInRdf)
        );
        assert_eq!(
            refusal(&with("", &space.to_string())),
            Some(Refusal::UnknownFrame)
        );
        for property in [
            format!("<e:p>{space}<rdf:Bag/></e:p>"),
            format!("<e:p><rdf:Bag><rdf:li>a</rdf:li>{space}</rdf:Bag></e:p>"),
            format!("<e:p rdf:parseType='Resource'>{space}<e:f/></e:p>"),
        ] {
            assert_eq!(only_value("", &property), "e:p MixedText", "{property}");
        }
        assert_eq!(
            only_value("", &format!("<e:p>{space}</e:p>")),
            format!("e:p {:?}", space.to_string())
        );
    }
}

#[test]
fn the_xpacket_lines_are_read_strictly() {
    let good = with("", "<e:p>a</e:p>");
    let id = "id='W5M0MpCehiHzreSzNTczkc9d'";
    let begin = format!("<?xpacket begin='' {id}?>");
    let end = "<?xpacket end='w'?>";
    let unknown = Some(Refusal::UnknownFrame);
    let read_only = Some(Refusal::ReadOnly);
    let around =
        |begin: &str, end: &str| refusal(&format!("<?xpacket {begin}?>{good}<?xpacket {end}?>"));
    let first = format!("begin='' {id}");
    assert_eq!(around(&first, "end='w'"), None);
    assert_eq!(
        around(&format!("{first} bytes='9' other=\"a\" "), "end = 'w' "),
        None
    );

    // Both in one line.
    for (line, expected) in [
        ("begin='' end='r'", read_only),
        ("begin='' end='w'", unknown),
    ] {
        assert_eq!(refusal(&format!("<?xpacket {line}?>{good}")), expected);
        assert_eq!(around(line, "end='w'"), expected);
        assert_eq!(around(&first, line), expected);
    }
    // In another place than around the outermost element.
    assert_eq!(refusal(&format!("{begin}{end}{good}")), unknown);
    assert_eq!(refusal(&format!("{end}{good}")), unknown);
    let inside = with("", &format!("{begin}<e:p>a</e:p>"));
    assert_eq!(refusal(&format!("{inside}{end}")), unknown);
    let inside = with("", "<?xpacket end='r'?>");
    assert_eq!(refusal(&inside), read_only);
    assert_eq!(refusal(&good.replace("</x:", "<![CDATA[]]></x:")), unknown);

    // What cannot be read as attributes, wherever it stands in either line.
    for fault in [
        "a",
        "a=",
        "a=b",
        "a='",
        "a=\"b'",
        "a='<'",
        "='b'",
        "1='b'",
        "a:b:c='d'",
        "a='b'c='d'",
        "\u{a0}",
    ] {
        for line in [
            format!("{fault} {first}"),
            format!("begin='' {fault} {id}"),
            format!("{first} {fault}"),
        ] {
            assert_eq!(around(&line, "end='w'"), unknown, "{line}");
            // The other line is still read.
            assert_eq!(around(&line, "end='r'"), read_only, "{line}");
        }
        for (line, expected) in [
            (format!("{fault} end='w'"), unknown),
            (format!("end='w' {fault}"), unknown),
            (format!("end='r' {fault}"), read_only),
        ] {
            assert_eq!(around(&first, &line), expected, "{line}");
        }
    }
    // An attribute twice, the same or not, among few and many.
    let many: String = (0..20).map(|n| format!(" a{n}='b'")).collect();
    for more in ["", many.as_str()] {
        assert_eq!(around(&format!("{first}{more}"), "end='w'"), None);
        for twice in ["begin=''", id, "a='b' a='c'"] {
            let line = format!("{first}{more} {twice}");
            assert_eq!(around(&line, "end='w'"), unknown, "{line}");
            assert_eq!(around(&line, "end='r'"), read_only, "{line}");
        }
        for (line, expected) in [
            ("end='w' end='w'", unknown),
            ("end='x' end='w'", unknown),
            ("end='w' end='r'", read_only),
            ("end='r' end='w'", read_only),
            ("a='b' a='c' end='r'", read_only),
        ] {
            let line = format!("{line}{more}");
            assert_eq!(around(&first, &line), expected, "{line}");
        }
    }
}

#[test]
fn the_limits_hold_exactly() {
    let frame = PHOTO_MECHANIC.replace("<?xpacket end", "{}<?xpacket end");
    let padded = |length: usize| {
        let padding = length - (frame.len() - 2);
        frame.replace("{}", &" ".repeat(padding))
    };
    let largest = padded(64_000_000);
    assert_eq!(largest.len(), 64_000_000);
    assert_eq!(refusal(&largest), None);
    assert_eq!(refusal(&padded(64_000_001)), Some(Refusal::TooLarge));
    // Before anything else is looked at.
    assert_eq!(
        SidecarBuild::read(&vec![0xff; 64_000_001]).err(),
        Some(Refusal::TooLarge)
    );

    // `x:xmpmeta`, `rdf:RDF`, `rdf:Description` and the property are the first four levels.
    let nested = |levels: usize, inner: &str| {
        let deep = levels - 4;
        with(
            "",
            &format!(
                "<e:p rdf:parseType='Resource'>{}{inner}{}</e:p>",
                "<e:f rdf:parseType='Resource'>".repeat(deep),
                "</e:f>".repeat(deep),
            ),
        )
    };
    let deepest = read(&nested(200, "\n"));
    assert!(deepest.properties()[0].value.is_ok());
    assert_eq!(refusal(&nested(199, "<e:f/>")), None);
    for text in [
        nested(200, "<e:f/>"),
        nested(201, ""),
        "<a>".repeat(1_000_000),
    ] {
        assert_eq!(refusal(&text), Some(Refusal::TooManyLevels));
    }

    // Beside `rdf:about`, half of them namespaces.
    let many = |count: usize| {
        let attributes: String = (0..count - 1)
            .map(|n| match n % 2 {
                0 => format!("e:a{n}='' "),
                _ => format!("xmlns:a{n}='a' "),
            })
            .collect();
        with(&attributes, "")
    };
    let most = read(&many(10_000));
    assert_eq!(most.properties().len(), 5_000);
    assert_eq!(refusal(&many(10_001)), Some(Refusal::TooManyAttributes));
}

/// Reads the sidecar cut off at every byte, and with each byte changed to a few others.
fn damage(bytes: &[u8], end_of_root: usize) {
    assert!(SidecarBuild::read(bytes).is_ok());
    for length in 0..bytes.len() {
        let refused = SidecarBuild::read(&bytes[..length]).is_err();
        assert!(refused || length >= end_of_root, "cut at {length}");
    }
    let mut changed = bytes.to_vec();
    for position in 0..bytes.len() {
        for other in b"\0 \n<>&;\"'/?!-=:x[]\x80\xd8\xff" {
            changed[position] = *other;
            if let Ok(build) = SidecarBuild::read(&changed) {
                check_places(&build, &changed);
            }
        }
        changed[position] = bytes[position];
    }
}

#[test]
fn damage_anywhere_never_panics() {
    let text = std::str::from_utf8(GOLDEN).unwrap();
    let root = "</x:xmpmeta>";
    let end = text.find(root).unwrap() + root.len();
    damage(GOLDEN, end);
    let utf16 = Encoding::Utf16Le.encode(text);
    let end = Encoding::Utf16Le.encode(&text[..end]).len();
    damage(&utf16, end);
}

#[test]
fn prefixes_are_looked_up_where_a_property_stands() {
    let build = read(&with(
        "xmlns:a='http://example.com/a/' xmlns='http://example.com/b/'",
        "<e:p xmlns:e='http://example.com/a/' xmlns:c='http://example.com/c/' xmlns='' \
         rdf:parseType='Resource'/>",
    ));
    let outer = build.descriptions()[0].scope();
    let Written::Element(property) = build.properties()[0].written else {
        panic!("not an element");
    };
    let inner = property.scope();
    let e = "http://example.com/ns/1.0/";
    assert_eq!(
        build.address(build.properties()[0].name),
        "http://example.com/a/"
    );

    assert_eq!(build.address_of(outer, "e"), Some(e));
    assert_eq!(build.address_of(inner, "e"), Some("http://example.com/a/"));
    assert_eq!(build.address_of(outer, "c"), None);
    assert_eq!(build.address_of(inner, "c"), Some("http://example.com/c/"));
    assert_eq!(build.address_of(outer, ""), Some("http://example.com/b/"));
    assert_eq!(build.address_of(inner, ""), None);
    assert_eq!(build.address_of(inner, "xml"), Some(XML));
    assert_eq!(build.address_of(inner, "other"), None);

    assert_eq!(build.prefix_of(outer, e), Some("e"));
    // Its only prefix is used for something else further in.
    assert_eq!(build.prefix_of(inner, e), None);
    assert_eq!(build.prefix_of(inner, "http://example.com/a/"), Some("e"));
    assert_eq!(build.prefix_of(outer, "http://example.com/a/"), Some("a"));
    // Known only as the default namespace.
    assert_eq!(build.prefix_of(outer, "http://example.com/b/"), None);
    assert_eq!(build.prefix_of(inner, RDF), Some("rdf"));
}

#[test]
fn every_prefix_of_the_property_table_has_an_address() {
    let properties = properties::properties().map(|property| property.xmp_id);
    let fields = STRUCTS
        .iter()
        .flat_map(|structure| structure.fields.iter().map(|field| field.xmp_id));
    let mut without_prefix = Vec::new();
    for id in properties.chain(fields) {
        match id.split_once(':') {
            Some((prefix, _)) => assert!(namespace_address(prefix).is_some(), "{id}"),
            None => without_prefix.push(id),
        }
    }
    // Only the "Other Metadata Property" of an image region.
    assert_eq!(without_prefix, [""]);
    assert_eq!(namespace_address("rdf"), None);
}

#[test]
fn every_refusal_says_why() {
    assert_eq!(
        Refusal::TooLarge.to_string(),
        "The sidecar is over 64000000 bytes"
    );
    assert_eq!(
        Refusal::NotWellFormed(XmlFault::OpenElement).to_string(),
        "The sidecar is not well-formed XML: it ends inside an element"
    );
}

/// Starts ExifTool and checks that it answers. Panics (fails the test) if it is unavailable
/// (docs/TESTING.md §4.5).
pub(crate) fn exiftool() -> ExifTool {
    let (started, source) = match std::env::var("PW_EXIFTOOL_PL") {
        Ok(pl) => (
            ExifTool::start_with("perl", &[&pl]),
            format!("perl {pl} (PW_EXIFTOOL_PL)"),
        ),
        Err(_) => (ExifTool::start(), "exiftool on PATH".to_string()),
    };
    let answered = started.and_then(|mut tool| {
        tool.execute(&["-ver".to_string()])?;
        Ok(tool)
    });
    match answered {
        Ok(tool) => tool,
        Err(error) => panic!(
            "ExifTool is required for this test but does not answer from {source}: {error}. \
             Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
        ),
    }
}

pub(crate) struct Folder(pub(crate) std::path::PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!(
            "rawstride-metadata-sidecar-build-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// ExifTool's names of the samples' properties that are not in the property table.
pub(super) const OTHER_TAGS: [(&str, &str); 10] = [
    ("exif:DateTimeOriginal", "XMP-exif:DateTimeOriginal"),
    ("exif:ExposureTime", "XMP-exif:ExposureTime"),
    ("exif:GPSAltitude", "XMP-exif:GPSAltitude"),
    ("exif:GPSLatitude", "XMP-exif:GPSLatitude"),
    ("exif:GPSLongitude", "XMP-exif:GPSLongitude"),
    ("lr:hierarchicalSubject", "XMP-lr:HierarchicalSubject"),
    ("tiff:Orientation", "XMP-tiff:Orientation"),
    ("xmp:CreateDate", "XMP-xmp:CreateDate"),
    ("xmp:CreatorTool", "XMP-xmp:CreatorTool"),
    ("xmp:RatingPercent", "XMP-xmp:RatingPercent"),
];

/// ExifTool's groups for the ten namespaces of [`NAMESPACES`].
const GROUPS: [&str; 10] = [
    "XMP-dc:",
    "XMP-exif:",
    "XMP-iptcCore:",
    "XMP-iptcExt:",
    "XMP-lr:",
    "XMP-photoshop:",
    "XMP-plus:",
    "XMP-tiff:",
    "XMP-xmp:",
    "XMP-xmpRights:",
];

/// A text in the one form the two are compared in: dates with colons, positions and fractions as
/// decimals. Every other text is left as it is, also one that is not a date or a number.
pub(super) fn comparable(id: &str, text: &str) -> String {
    let number = match id {
        "exif:DateTimeOriginal" | "photoshop:DateCreated" | "xmp:CreateDate" => {
            return match text.split_once(['T', ' ']) {
                Some((date, time)) => format!("{} {time}", date.replace('-', ":")),
                None => text.replace('-', ":"),
            };
        }
        "exif:GPSLatitude" | "exif:GPSLongitude" => position(text),
        "exif:ExposureTime" | "exif:GPSAltitude" => fraction(text),
        _ => None,
    };
    number.map_or_else(|| text.to_owned(), |number| format!("{number:.6}"))
}

/// `59,19.5N` or a decimal number, in degrees.
fn position(text: &str) -> Option<f64> {
    let Some((degrees, rest)) = text.split_once(',') else {
        return text.parse().ok();
    };
    let (minutes, sign) = match rest.strip_suffix(['N', 'E']) {
        Some(minutes) => (minutes, 1.0),
        None => (rest.strip_suffix(['S', 'W'])?, -1.0),
    };
    Some(sign * (degrees.parse::<f64>().ok()? + minutes.parse::<f64>().ok()? / 60.0))
}

/// `1/250` or a decimal number.
fn fraction(text: &str) -> Option<f64> {
    match text.split_once('/') {
        Some((over, under)) => Some(over.parse::<f64>().ok()? / under.parse::<f64>().ok()?),
        None => text.parse().ok(),
    }
}

/// Adds a value as ExifTool's JSON gives it (`-struct`): each language under a name of its own,
/// and a list of one as the one.
pub(super) fn add_as_exiftool(
    build: &SidecarBuild,
    into: &mut Map<String, Json>,
    id: &str,
    tag: &str,
    value: &Value,
) {
    if let Value::List(list) = value
        && list.items.iter().any(|item| item.language.is_some())
    {
        for item in &list.items {
            let language = build.language(item).unwrap();
            let tag = match language.as_ref() {
                "x-default" => tag.to_owned(),
                language => format!("{tag}-{language}"),
            };
            into.insert(tag, as_exiftool(build, id, &item.value));
        }
        return;
    }
    into.insert(tag.to_owned(), as_exiftool(build, id, value));
}

fn as_exiftool(build: &SidecarBuild, id: &str, value: &Value) -> Json {
    match value {
        Value::Text(text) => Json::String(comparable(id, &build.value(*text).unwrap())),
        Value::List(list) => {
            let mut items: Vec<_> = list
                .items
                .iter()
                .map(|item| as_exiftool(build, id, &item.value))
                .collect();
            match items.len() {
                1 => items.remove(0),
                _ => Json::Array(items),
            }
        }
        Value::Structure(structure) => {
            let mut object = Map::new();
            for field in &structure.fields {
                let id = name_of(build, field.name);
                // In the samples ExifTool names a field as XMP does.
                let tag = build.local_name(field.name);
                add_as_exiftool(build, &mut object, &id, tag, &field.value);
            }
            Json::Object(object)
        }
    }
}

/// ExifTool's own value in the same form.
pub(super) fn made_comparable(id: &str, json: &Json) -> Json {
    match json {
        Json::String(text) => Json::String(comparable(id, text)),
        Json::Array(items) if items.len() == 1 => made_comparable(id, &items[0]),
        Json::Array(items) => items.iter().map(|item| made_comparable(id, item)).collect(),
        Json::Object(object) => object
            .iter()
            .map(|(tag, value)| {
                let id = match tag.as_str() {
                    "GPSLatitude" | "GPSLongitude" => format!("exif:{tag}"),
                    _ => String::new(),
                };
                (tag.clone(), made_comparable(&id, value))
            })
            .collect(),
        other => other.clone(),
    }
}

pub(crate) fn read_with_exiftool(
    tool: &mut ExifTool,
    file: &std::path::Path,
) -> Result<Map<String, Json>, String> {
    let mut args: Vec<_> = crate::read::JSON_OPTIONS
        .iter()
        .map(|option| (*option).to_owned())
        .collect();
    args.push(file.to_string_lossy().into_owned());
    let answer = tool.execute(&args).map_err(|error| error.to_string())?;
    // Warnings follow the JSON.
    let json = answer
        .split_once("--- stderr ---\n")
        .map_or(answer.as_str(), |(json, _)| json);
    serde_json::from_str::<Vec<Map<String, Json>>>(json)
        .map_err(|error| format!("{error}: {answer}"))?
        .into_iter()
        .next()
        .ok_or(answer)
}

/// The values the module finds in the ten namespaces, under ExifTool's names.
fn found_by_module(build: &SidecarBuild) -> Map<String, Json> {
    let mut found = Map::new();
    for property in build.properties() {
        let id = name_of(build, property.name);
        let tag = properties::property(&id)
            .and_then(|property| property.et_xmp)
            .or_else(|| {
                OTHER_TAGS
                    .iter()
                    .find(|(other, _)| *other == id)
                    .map(|(_, tag)| *tag)
            });
        let known = namespace_address(id.split(':').next().unwrap()).is_some();
        // ExifTool's own names of another program's settings are not compared.
        let Some(tag) = tag.filter(|_| known) else {
            assert!(!known, "no tag for {id}");
            continue;
        };
        let value = property.value.as_ref().unwrap();
        add_as_exiftool(build, &mut found, &id, tag, value);
    }
    assert!(!found.is_empty());
    found
}

/// The values ExifTool finds in the ten namespaces.
fn found_by_exiftool(read: &Map<String, Json>) -> Map<String, Json> {
    read.iter()
        .filter(|(tag, _)| GROUPS.iter().any(|group| tag.starts_with(group)))
        .map(|(tag, value)| {
            let id = match tag.as_str() {
                "XMP-photoshop:DateCreated" => "photoshop:DateCreated",
                tag => OTHER_TAGS
                    .iter()
                    .find(|(_, other)| *other == tag)
                    .map_or("", |(id, _)| id),
            };
            (tag.clone(), made_comparable(id, value))
        })
        .collect()
}

#[test]
fn exiftool_reads_the_same_values() {
    let mut tool = exiftool();
    let folder = Folder::new("values");
    let golden = std::str::from_utf8(GOLDEN).unwrap();
    let utf8 = Encoding::Utf8 {
        byte_order_mark: false,
    };
    let declared = format!("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n{LIGHTROOM}");
    let samples = SAMPLES.into_iter().chain([
        ("golden", golden),
        ("Lightroom with a declaration", declared.as_str()),
    ]);
    // Every sample is read before the test fails, so that one run shows all the differences.
    let mut differences = Vec::new();
    for (name, text) in samples {
        let module = found_by_module(&SidecarBuild::read(text.as_bytes()).unwrap());
        let other_properties = with_other_property_prefixes(text);
        assert!(other_properties != text && other_properties.contains("<rdf:RDF "));
        // Observed with ExifTool 13.68: a file that starts directly with its outermost element,
        // without an XML declaration or an `xpacket` line before it, is read only in UTF-8 and
        // with the usual prefixes of the frame. Otherwise ExifTool finds none of its values, though
        // the module finds them all. It matters when RawStride writes the sidecar itself: a
        // property that only the module finds is one ExifTool can neither read nor check, so the
        // writing must refuse when the two do not find the same (docs/tasks/plans/h2-chain.md,
        // task 2).
        let starts_with_element = !text.starts_with("<?");
        for (kind, bytes, exiftool_finds_them) in [
            ("as it is", utf8.encode(text), true),
            (
                "other prefixes of the properties",
                utf8.encode(&other_properties),
                true,
            ),
            (
                "UTF-16",
                Encoding::Utf16Le
                    .encode(&text.replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\"")),
                !starts_with_element,
            ),
            (
                "all prefixes changed",
                utf8.encode(&with_other_prefixes(text)),
                !starts_with_element,
            ),
        ] {
            assert_eq!(
                found_by_module(&SidecarBuild::read(&bytes).unwrap()),
                module,
                "{name}, {kind}"
            );
            let file = folder.0.join("test.xmp");
            std::fs::write(&file, &bytes).unwrap();
            let read = match read_with_exiftool(&mut tool, &file) {
                Ok(read) => read,
                Err(error) => {
                    differences.push(format!("{name}, {kind}: no answer: {error}"));
                    continue;
                }
            };
            let found = found_by_exiftool(&read);
            let expected = if exiftool_finds_them {
                module.clone()
            } else {
                Map::new()
            };
            if found != expected {
                differences.push(format!(
                    "{name}, {kind}:\n  ExifTool: {}\n  expected: {}\n  all of ExifTool's tags: {:?}",
                    Json::Object(found),
                    Json::Object(expected),
                    read.keys().collect::<Vec<_>>(),
                ));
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
fn exiftool_writes_the_same_namespaces() {
    let mut tool = exiftool();
    let folder = Folder::new("namespaces");
    let file = folder.0.join("new.xmp");
    let tags = [
        ("XMP-iptcCore:CountryCode", "Iptc4xmpCore:CountryCode"),
        ("XMP-iptcExt:PersonInImage", "Iptc4xmpExt:PersonInImage"),
        ("XMP-dc:Source", "dc:source"),
        ("XMP-exif:SpectralSensitivity", "exif:SpectralSensitivity"),
        ("XMP-lr:HierarchicalSubject", "lr:hierarchicalSubject"),
        ("XMP-photoshop:City", "photoshop:City"),
        ("XMP-plus:ImageSupplierImageID", "plus:ImageSupplierImageID"),
        ("XMP-tiff:Make", "tiff:Make"),
        ("XMP-xmp:Label", "xmp:Label"),
        ("XMP-xmpRights:WebStatement", "xmpRights:WebStatement"),
    ];
    let mut args: Vec<_> = tags.iter().map(|(tag, _)| format!("-{tag}=abc")).collect();
    args.push(file.to_string_lossy().into_owned());
    let answer = tool.execute(&args).unwrap();
    assert!(answer.contains("1 image files created"), "{answer}");

    let bytes = std::fs::read(&file).unwrap();
    let build = SidecarBuild::read(&bytes).unwrap();
    check_places(&build, &bytes);
    for ((_, id), (prefix, address)) in tags.iter().zip(NAMESPACES) {
        let (known, name) = id.split_once(':').unwrap();
        assert_eq!(known, prefix);
        let property = build
            .property(address, name)
            .unwrap_or_else(|| panic!("no {id}"));
        let scope = build.descriptions()[property.description].scope();
        assert_eq!(build.prefix_of(scope, address), Some(prefix));
    }
}
