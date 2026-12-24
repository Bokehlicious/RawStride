//! The second look by itself, with results that the first check would stop too, and with right ones.
//! Every text here is made up.

use super::change_tests::{all_samples, remove, replaced, set};
use super::second_look::second_look;
use super::tests::{in_rdf, read, with, with_other_prefixes};
use super::values_tests::{
    ARTWORK, CONTACT, IPTC, KEYWORDS, SHOWN, TITLE, as_read, city, entry, field, give, kept,
    languages, list, longer, text, values_of,
};
use super::*;

const WRONG: Result<(), CheckFault> = Err(CheckFault::SecondReading);

fn look(old: &str, new: &str, changes: &[Change<'_>]) -> Result<(), CheckFault> {
    second_look(old, new.as_bytes(), changes)
}

const RATING: &str = "<xmp:Rating>4</xmp:Rating>";

/// A sidecar with a property as an attribute, the rating, and two others with a comment between.
fn old() -> String {
    with(
        "xmp:Label=\"Red\" e:a=\"1\"",
        &format!("{RATING}<dc:source>Here</dc:source><!-- c --><e:b e:d=\"1\"/>"),
    )
}

/// The old sidecar with something else instead of the rating.
fn instead(rating: &str) -> String {
    replaced(&old(), RATING, rating)
}

#[test]
fn a_property_that_was_removed_is_nowhere() {
    let removal = [remove("xmp:Rating")];
    let right = instead("");
    assert_eq!(look(&old(), &right, &removal), Ok(()));
    assert_eq!(look(&right, &right, &removal), Ok(()));

    let description = "<rdf:Description rdf:about=\"\"";
    for wrong in [
        old(),
        instead("<xmp:Rating/>"),
        instead("<q:Rating xmlns:q=\"http://ns.adobe.com/xap/1.0/\">4</q:Rating>"),
        instead("<Rating xmlns=\"http://ns.adobe.com/xap/1.0/\">4</Rating>"),
        instead("<xmp:Rating rdf:resource=\"a\"/>"),
        replaced(&right, "e:a", "xmp:Rating=\"4\" e:a"),
        replaced(
            &right,
            "e:a",
            "xmlns:q=\"http://ns.adobe.com/xap/1.0/\" q:Rating=\"4\" e:a",
        ),
        replaced(
            &right,
            "</rdf:RDF>",
            &format!("{description} xmp:Rating=\"4\"/></rdf:RDF>"),
        ),
    ] {
        assert_eq!(look(&old(), &wrong, &removal), WRONG, "{wrong}");
    }
}

#[test]
fn a_text_that_was_set_is_there_once_and_reads_as_given() {
    let changes = [set("xmp:Rating", "5 & 6")];
    for right in [
        instead("<xmp:Rating>5 &amp; 6</xmp:Rating>"),
        instead("<xmp:Rating xmlns:q=\"a\">&#x35; &#38; 6</xmp:Rating>"),
        instead("<q:Rating xmlns:q=\"http://ns.adobe.com/xap/1&#46;0/\">5 &amp; 6</q:Rating>"),
        instead("<Rating xmlns=\"http://ns.adobe.com/xap/1.0/\">5 &amp; 6</Rating>"),
        replaced(&instead(""), "e:a", "xmp:Rating=\"5\n&amp;\t6\" e:a"),
    ] {
        assert_eq!(look(&old(), &right, &changes), Ok(()), "{right}");
    }
    let right = "<xmp:Rating>5 &amp; 6</xmp:Rating>";
    for wrong in [
        "",
        RATING,
        "<xmp:Rating>5 &amp;amp; 6</xmp:Rating>",
        "<xmp:Rating>5 &amp; 6 </xmp:Rating>",
        "<xmp:Rating>\n5 &amp; 6</xmp:Rating>",
        "<xmp:Rating/>",
        // More than the text.
        "<xmp:Rating xml:lang=\"en\">5 &amp; 6</xmp:Rating>",
        "<xmp:Rating e:a=\"1\">5 &amp; 6</xmp:Rating>",
        "<xmp:Rating><!-- a -->5 &amp; 6</xmp:Rating>",
        "<xmp:Rating>5 &amp;<?a?> 6</xmp:Rating>",
        "<xmp:Rating><![CDATA[5 & 6]]></xmp:Rating>",
        "<xmp:Rating>5 <![CDATA[&]]> 6</xmp:Rating>",
        "<xmp:Rating>5 &amp; 6<e:f/></xmp:Rating>",
        // The right text in another namespace, or in none.
        "<e:Rating>5 &amp; 6</e:Rating>",
        "<Rating>5 &amp; 6</Rating>",
        "<xmp:Rating xmlns:xmp=\"http://example.com/\">5 &amp; 6</xmp:Rating>",
        "<Rating xmlns=\"http://example.com/\">5 &amp; 6</Rating>",
        "<q:Rating xmlns:q=\"http://ns.adobe.com/xap/1.0\">5 &amp; 6</q:Rating>",
        "<q:Rating xmlns:q=\" http://ns.adobe.com/xap/1.0/\">5 &amp; 6</q:Rating>",
        "<xmp:rating>5 &amp; 6</xmp:rating>",
        // Twice.
        &format!("{right}{right}"),
        &format!("{right}{RATING}"),
        &format!("{right}<Rating xmlns=\"http://ns.adobe.com/xap/1.0/\"/>"),
    ] {
        assert_eq!(look(&old(), &instead(wrong), &changes), WRONG, "{wrong}");
    }
    let twice = replaced(&instead(right), "e:a", "xmp:Rating=\"5 &amp; 6\" e:a");
    assert_eq!(look(&old(), &twice, &changes), WRONG);

    // An attribute without a prefix has no namespace, whatever the default one is.
    let of = |attributes: &str| with(&format!("e:c=\"1\" {attributes}"), "");
    assert_eq!(
        look(
            &of(""),
            &of("xmlns=\"http://ns.adobe.com/xap/1.0/\" Rating=\"5 &amp; 6\""),
            &changes
        ),
        WRONG
    );
    assert_eq!(
        look(&of(""), &of("xmp:Rating=\"5 &amp; 6\""), &changes),
        Ok(())
    );
}

#[test]
fn no_language_holds_for_a_value_from_outside() {
    let changes = [set("xmp:Rating", "5")];
    let file = |meta: &str, rdf: &str, description: &str, rating: &str| {
        let text = with(description, &format!("<xmp:Rating>{rating}</xmp:Rating>"));
        let text = replaced(&text, "<x:xmpmeta ", &format!("<x:xmpmeta {meta} "));
        replaced(&text, "<rdf:RDF ", &format!("<rdf:RDF {rdf} "))
    };
    let english = "xml:lang=\"en\"";
    let empty = "xml:lang=\"\"";
    for (meta, rdf, description, expected) in [
        ("", "", "", Ok(())),
        (english, "", "", WRONG),
        ("", english, "", WRONG),
        ("", "", english, WRONG),
        ("", "", "xml:space=\"preserve\" xml:lang=\"en\"", WRONG),
        // An empty one takes back the one around it.
        (english, "", empty, Ok(())),
        ("", empty, english, WRONG),
    ] {
        let answer = look(
            &file(meta, rdf, description, "4"),
            &file(meta, rdf, description, "5"),
            &changes,
        );
        assert_eq!(answer, expected, "{meta} {rdf} {description}");
    }
}

#[test]
fn every_other_property_is_as_it_was() {
    let changes = [set("xmp:Rating", "5")];
    let right = instead("<xmp:Rating>5</xmp:Rating>");
    assert_eq!(look(&old(), &right, &changes), Ok(()));
    // Its own prefixes do not matter, nor how a text is written.
    for (from, to) in [
        (
            "<dc:source>Here</dc:source>",
            "<source xmlns=\"http://purl.org/dc/elements/1.1/\">H&#101;re</source>",
        ),
        ("<e:b e:d=\"1\"/>", "<e:b\ne:d='1' ></e:b >"),
        ("xmp:Label=\"Red\" e:a=\"1\"", "xmp:Label='Red'  e:a='1'"),
    ] {
        assert_eq!(
            look(&old(), &replaced(&right, from, to), &changes),
            Ok(()),
            "{to}"
        );
    }
    let source = "<dc:source>Here</dc:source>";
    for (from, to) in [
        // Lost.
        (source, ""),
        ("<e:b e:d=\"1\"/>", ""),
        ("xmp:Label=\"Red\"", ""),
        // Changed.
        (source, "<dc:source>here</dc:source>"),
        (source, "<dc:source>Here </dc:source>"),
        (source, "<dc:source>Here<!-- a --></dc:source>"),
        (source, "<dc:source><![CDATA[Here]]></dc:source>"),
        (source, "<dc:source xml:lang=\"en\">Here</dc:source>"),
        ("<e:b e:d=\"1\"/>", "<e:b e:d=\"2\"/>"),
        ("<e:b e:d=\"1\"/>", "<e:b/>"),
        ("<e:b e:d=\"1\"/>", "<e:b><e:d>1</e:d></e:b>"),
        ("<e:b e:d=\"1\"/>", "<e:b e:d=\"1\"> </e:b>"),
        ("e:a=\"1\"", "e:a=\"1 \""),
        // Added.
        (source, "<dc:source>Here</dc:source><e:c/>"),
        (source, "<dc:source>Here</dc:source><dc:source/>"),
        ("e:a=\"1\"", "e:a=\"1\" e:c=\"\""),
        ("e:a=\"1\"", "e:a=\"1\" rdf:type=\"\""),
        // Moved.
        (
            "e:a=\"1\"><xmp:Rating>5</xmp:Rating>",
            "><xmp:Rating>5</xmp:Rating><e:a>1</e:a>",
        ),
        (
            "<dc:source>Here</dc:source><!-- c --><e:b e:d=\"1\"/>",
            "<e:b e:d=\"1\"/><!-- c --><dc:source>Here</dc:source>",
        ),
        (
            "<dc:source>Here</dc:source><!-- c -->",
            "<!-- c --><dc:source>Here</dc:source>",
        ),
        ("xmp:Label=\"Red\" e:a=\"1\"", "e:a=\"1\" xmp:Label=\"Red\""),
        // The same bytes, whose prefix means something else.
        (
            "xmp:Label",
            "xmlns:e=\"http://example.com/ns/2.0/\" xmp:Label",
        ),
        (
            "xmp:Label",
            "xmlns:dc=\"http://purl.org/dc/elements/1.2/\" xmp:Label",
        ),
    ] {
        let wrong = replaced(&right, from, to);
        assert_eq!(look(&old(), &wrong, &changes), WRONG, "{wrong}");
    }

    // Deep inside a property, and one that has the same names on other levels.
    let of = |inner: &str| with("", &format!("{RATING}<e:p>{inner}</e:p>"));
    let nested = "<e:q><e:r/></e:q><e:s f:t=\"1\" xmlns:f=\"urn:f\">a<!-- b --></e:s>";
    assert_eq!(
        look(&of(nested), &of(nested), &[set("xmp:Rating", "4")]),
        Ok(())
    );
    for (from, to) in [
        ("<e:q><e:r/></e:q>", "<e:q/><e:r/>"),
        ("urn:f", "urn:g"),
        ("a<!-- b -->", "<!-- b -->a"),
        ("<!-- b -->", "<!-- c -->"),
        ("<!-- b -->", "<?b?>"),
        ("a<", "b<"),
        ("e:r", "e:t"),
        ("t=\"1\"", "t=\"2\""),
    ] {
        let wrong = of(&replaced(nested, from, to));
        assert_eq!(
            look(&of(nested), &wrong, &[set("xmp:Rating", "4")]),
            WRONG,
            "{wrong}"
        );
    }
}

#[test]
fn a_property_does_not_go_to_another_description() {
    let of = |first: &str, second: &str| {
        in_rdf(&format!(
            "<rdf:Description>{first}</rdf:Description>\
             <rdf:Description>{second}</rdf:Description>"
        ))
    };
    let label = "<xmp:Label>a</xmp:Label>";
    let old = of(&format!("{RATING}{label}"), "");
    let removal = [remove("xmp:Rating")];
    assert_eq!(look(&old, &of(label, ""), &removal), Ok(()));
    assert_eq!(look(&old, &of("", label), &removal), WRONG);
}

#[test]
fn the_frame_is_as_it_was() {
    let file = |rating: &str| {
        format!(
            "<?xml version=\"1.0\"?><?a b?>{}<!-- after -->",
            replaced(
                &with("", &format!("<!-- in --><xmp:Rating>{rating}</xmp:Rating>")),
                "<x:xmpmeta ",
                "<x:xmpmeta x:xmptk=\"tool\" "
            )
        )
    };
    let changes = [set("xmp:Rating", "5")];
    assert_eq!(look(&file("4"), &file("5"), &changes), Ok(()));
    // White space, declarations and prefixes between the properties mean nothing.
    assert_eq!(
        look(&file("4"), &with_other_prefixes(&file("5")), &changes),
        Ok(())
    );
    assert_eq!(
        look(
            &file("4"),
            &replaced(&file("5"), "<!-- after -->", "\n<!-- after -->\n"),
            &changes
        ),
        Ok(())
    );
    for (from, to) in [
        ("<!-- after -->", ""),
        ("<!-- after -->", "<!-- After -->"),
        ("<!-- after -->", "<!-- after --><!-- after -->"),
        ("<!-- in -->", ""),
        ("<!-- in -->", "<!--  in -->"),
        ("<?a b?>", ""),
        ("<?a b?>", "<?a c?>"),
        ("<?xml version=\"1.0\"?>", ""),
        (" rdf:about=\"\"", ""),
        ("rdf:about=\"\"", "rdf:about=\"a\""),
        ("rdf:about=\"\"", "rdf:about=\"\" xml:lang=\"\""),
        ("x:xmptk=\"tool\"", ""),
        ("x:xmptk=\"tool\"", "x:xmptk=\"another\""),
        ("x:xmptk", "xmptk"),
        ("adobe:ns:meta/", "adobe:ns:other/"),
        ("<rdf:RDF ", "<rdf:RDF xml:space=\"default\" "),
        ("</rdf:Description>", "</rdf:Description><rdf:Description/>"),
        ("</rdf:RDF>", "</rdf:RDF><x:a/>"),
        ("</rdf:RDF>", "<e:a/></rdf:RDF>"),
        ("</rdf:RDF>", "a</rdf:RDF>"),
        ("</rdf:Description>", "a</rdf:Description>"),
        ("</x:xmpmeta>", "a</x:xmpmeta>"),
        ("<!-- in -->", "<![CDATA[]]>"),
    ] {
        let wrong = replaced(&file("5"), from, to);
        assert_eq!(look(&file("4"), &wrong, &changes), WRONG, "{wrong}");
    }
    let small = with("", RATING);
    let other = small.replace("x:xmpmeta", "x:xapmeta");
    assert_eq!(look(&small, &other, &[]), WRONG);
    // The comment goes out of the description.
    let moved = replaced(&file("5"), "<!-- in -->", "");
    let moved = replaced(&moved, "</rdf:RDF>", "<!-- in --></rdf:RDF>");
    assert_eq!(look(&file("4"), &moved, &changes), WRONG);
}

#[test]
fn one_description_may_be_added_when_there_was_none() {
    let old = in_rdf("");
    let changes = [set("xmp:Rating", "4")];
    let added = |attributes: &str, inner: &str| {
        in_rdf(&format!(
            "<rdf:Description {attributes}>{inner}</rdf:Description>"
        ))
    };
    let about = "rdf:about=\"\"";
    assert_eq!(look(&old, &added(about, RATING), &changes), Ok(()));
    for wrong in [
        added("", RATING),
        added("rdf:about=\"a\"", RATING),
        added("about=\"\"", RATING),
        added("rdf:about=\"\" xml:space=\"preserve\"", RATING),
        added("rdf:about=\"\" e:a=\"\"", RATING),
        added(about, &format!("{RATING}<e:a/>")),
        added(about, &format!("{RATING}<!-- a -->")),
        added(about, ""),
        in_rdf(&format!(
            "<rdf:Description {about}>{RATING}</rdf:Description><rdf:Description {about}/>"
        )),
        in_rdf(RATING),
    ] {
        assert_eq!(look(&old, &wrong, &changes), WRONG, "{wrong}");
    }
    // Not for a removal, and not beside another one.
    let removal = [remove("xmp:Rating")];
    assert_eq!(look(&old, &old, &removal), Ok(()));
    assert_eq!(look(&old, &added(about, ""), &removal), WRONG);
    let one = in_rdf(&format!("<rdf:Description {about}/>"));
    let two = in_rdf(&format!(
        "<rdf:Description {about}/><rdf:Description {about}>{RATING}</rdf:Description>"
    ));
    assert_eq!(look(&one, &two, &changes), WRONG);
}

#[test]
fn what_cannot_be_read_is_a_fault() {
    let changes = [set("xmp:Rating", "4")];
    let good = with("", RATING);
    assert_eq!(look(&good, &good, &changes), Ok(()));
    for unreadable in [
        "<f:p/>",
        "<e:p f:a=\"1\"/>",
        "<e:p xmlns:f=\"a\"/><f:p/>",
        "<e:p xmlns:f=\"\"/>",
        "<e:p xmlns:f=\"http://www.w3.org/XML/1998/namespace\"/>",
        "<e:p xmlns:xml=\"a\"/>",
        "<e:p xmlns:xmlns=\"a\"/>",
        "<e:p xmlns=\"http://www.w3.org/2000/xmlns/\"/>",
        "<xmlns:p/>",
        "<e:p:q/>",
        "<e:p>&own;</e:p>",
        "<e:p a=\"&own;\"/>",
        "<e:p>&#1;</e:p>",
        "<e:p>&#xFFFF;</e:p>",
        "<e:p a=\"&#1;\"/>",
        "<e:p>\u{1}</e:p>",
        "<e:p><![CDATA[\u{1}]]></e:p>",
        "<e:p>&#+65;</e:p>",
        "<e:p>& ;</e:p>",
        "<e:p>&amp</e:p>",
        "<e:p a=\"&amp\"/>",
        "<e:p a=\"<\"/>",
        "<e:p a/>",
        "<e:p a=\"1\" a=\"1\"/>",
        "<e:p e:a=\"1\" xmlns:f=\"http://example.com/ns/1.0/\" f:a=\"1\"/>",
        "<e:p>",
        "</e:p>",
        "<e:p></e:q>",
        "<!DOCTYPE a>",
    ] {
        let text = with("", &format!("{RATING}{unreadable}"));
        assert_eq!(look(&text, &text, &changes), WRONG, "{unreadable}");
        assert_eq!(look(&good, &text, &changes), WRONG, "{unreadable}");
        assert_eq!(look(&text, &good, &changes), WRONG, "{unreadable}");
    }
    for text in [
        String::new(),
        format!("{good}{good}"),
        format!("{good}a"),
        format!("{good}{}", in_rdf("")),
        good.replace("</x:xmpmeta>", ""),
        format!("\u{feff}{good}"),
        format!("\u{feff}\n{good}"),
        format!("<r:RDF xmlns:r=\"{RDF}\">"),
        good.replace("rdf:RDF", "rdf:Rdf"),
        good.replace(
            "</rdf:RDF>",
            &format!("</rdf:RDF><r:RDF xmlns:r=\"{RDF}\"/>"),
        ),
    ] {
        assert_eq!(look(&text, &text, &changes), WRONG, "{text}");
        assert_eq!(look(&text, &text, &[]), WRONG, "{text}");
    }
    for bytes in [
        &b"\xff"[..],
        b"\xff\xfe<",
        b"\xfe\xff\xd8\x00",
        &Encoding::Utf16Le.encode(&good)[2..],
    ] {
        assert_eq!(second_look(&good, bytes, &changes), WRONG);
    }
    let mut bytes = Encoding::Utf16Le.encode(&good);
    assert_eq!(second_look(&good, &bytes, &changes), Ok(()));
    bytes.push(0);
    assert_eq!(second_look(&good, &bytes, &changes), WRONG);
    // A change that cannot be read, or is asked for twice.
    for changes in [
        &[remove("Rating")][..],
        &[remove("a:Rating")],
        &[remove("xmp:")],
        &[remove("xmp:a:b")],
        &[remove("xmp:Label"), remove("xmp:Label")],
    ] {
        assert_eq!(look(&good, &good, changes), WRONG, "{changes:?}");
    }
}

/// The answer for a file whose property gets another content.
fn answer(
    property: &str,
    old: Option<&str>,
    new: &str,
    value: &NewValue,
) -> Result<(), CheckFault> {
    let of = |content: &str| with(IPTC, &format!("<e:a/><{property}>{content}</{property}>"));
    let old = old.map_or_else(|| with(IPTC, "<e:a/>"), of);
    look(&old, &of(new), &[give(property, value)])
}

#[test]
fn a_list_has_exactly_the_texts_given() {
    let value = list(&["a", "b & c"]);
    let old = "<rdf:Bag><rdf:li>a</rdf:li></rdf:Bag>";
    let (a, b) = ("<rdf:li>a</rdf:li>", "<rdf:li>b &amp; c</rdf:li>");
    let bag = |items: &str| format!("<rdf:Bag>{items}</rdf:Bag>");
    let right = bag(&format!("\n {a}\n {b}"));
    assert_eq!(answer(KEYWORDS, Some(old), &right, &value), Ok(()));
    assert_eq!(answer(KEYWORDS, None, &right, &value), Ok(()));
    let seq = right.replace("Bag", "Seq");
    assert_eq!(answer(KEYWORDS, None, &seq, &value), Ok(()));
    assert_eq!(answer(KEYWORDS, Some(old), &seq, &value), WRONG);
    for wrong in [
        String::new(),
        "a".into(),
        bag(""),
        bag(a),
        bag(&format!("{b}{a}")),
        bag(&format!("{a}{b}{b}")),
        bag(&format!("{a}{a}{b}")),
        bag(&format!("{a}<!-- a -->{b}")),
        bag(&format!("{a}a{b}")),
        bag(&format!("{a}<rdf:li>b &#38;amp; c</rdf:li>")),
        bag(&format!("{a}<rdf:li xml:lang=\"en\">b &amp; c</rdf:li>")),
        bag(&format!("{a}<rdf:li e:q=\"1\">b &amp; c</rdf:li>")),
        bag(&format!("{a}<e:li>b &amp; c</e:li>")),
        bag(&format!("{a}{b}")).replacen("Bag", "Bag e:a=\"1\"", 1),
        bag(&format!("{a}{b}")).replacen("Bag", "Bag xml:lang=\"en\"", 1),
        right.replace("Bag", "Alt"),
        format!("{right}{}", bag("")),
        format!("{right}a"),
    ] {
        for old in [None, Some(old)] {
            assert_eq!(answer(KEYWORDS, old, &wrong, &value), WRONG, "{wrong}");
        }
    }
    // An attribute of the property's own element.
    let of = |start: &str| with("", &format!("<{start}>{right}</dc:subject>"));
    let changes = [give(KEYWORDS, &value)];
    assert_eq!(look(&with("", ""), &of("dc:subject"), &changes), Ok(()));
    for start in [
        "dc:subject xml:lang=\"en\"",
        "dc:subject rdf:parseType=\"Resource\"",
    ] {
        assert_eq!(look(&with("", ""), &of(start), &changes), WRONG);
    }
}

#[test]
fn languages_have_the_texts_given_and_the_others_stay() {
    let li =
        |language: &str, text: &str| format!("<rdf:li xml:lang=\"{language}\">{text}</rdf:li>");
    let alt = |items: &[String]| format!("<rdf:Alt>{}</rdf:Alt>", items.concat());
    let old = alt(&[
        li("x-default", "a"),
        li("s&#118;", "b"),
        li("de", "c"),
        li("fr", "d"),
    ]);
    let value = languages(&[("SV", "B"), ("en", "e")]);
    let (default, swedish, german) = (li("x-default", "a"), li("sv", "B"), li("de", "c"));
    let (french, english) = (li("fr", "d"), li("en", "e"));
    let all = [&default, &swedish, &german, &french, &english].map(String::clone);
    assert_eq!(answer(TITLE, Some(&old), &alt(&all), &value), Ok(()));
    let without = |number: usize| {
        let mut left = all.to_vec();
        left.remove(number);
        left
    };
    for number in 0..all.len() {
        // One lost, one with another text, one in another language, and one twice.
        let changed = |from: &str, to: &str| {
            let mut changed = all.clone();
            changed[number] = changed[number].replace(from, to);
            alt(&changed)
        };
        let mut twice = all.to_vec();
        twice.push(
            all[number]
                .to_uppercase()
                .replace("RDF:LI", "rdf:li")
                .replace("XML:LANG", "xml:lang"),
        );
        for wrong in [
            alt(&without(number)),
            changed("</", " </"),
            changed("lang=\"", "lang=\"a"),
            changed(" xml:lang", " e:lang"),
            changed("<rdf:li", "<rdf:li e:a=\"1\""),
            alt(&twice),
        ] {
            assert_eq!(answer(TITLE, Some(&old), &wrong, &value), WRONG, "{wrong}");
        }
    }
    let more = [&all[..], &[li("it", "f")]].concat();
    assert_eq!(answer(TITLE, Some(&old), &alt(&more), &value), WRONG);
    assert_eq!(
        answer(TITLE, Some(&old), &alt(&all).replace("Alt", "Bag"), &value),
        WRONG
    );
    // The others change order.
    let moved = [&german, &default, &swedish, &french, &english].map(String::clone);
    assert_eq!(answer(TITLE, Some(&old), &alt(&moved), &value), WRONG);

    // Without an old one, only those given.
    let two = alt(&[swedish.clone(), english.clone()]);
    assert_eq!(answer(TITLE, None, &two, &value), Ok(()));
    assert_eq!(answer(TITLE, None, &alt(&all), &value), WRONG);

    // In a structure's field the old ones go.
    let place = |titles: &str| {
        format!(
            "<rdf:Bag><rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:AOTitle>{titles}\
             </Iptc4xmpExt:AOTitle></rdf:li></rdf:Bag>"
        )
    };
    let artwork = NewValue::Structures(vec![entry(
        Some(0),
        vec![field("Iptc4xmpExt:AOTitle", value)],
    )]);
    let answer = |new: &str| answer(ARTWORK, Some(&place(&old)), &place(new), &artwork);
    assert_eq!(answer(&two), Ok(()));
    assert_eq!(answer(&alt(&all)), WRONG);
    assert_eq!(answer(&alt(&[swedish])), WRONG);
}

#[test]
fn a_structure_reads_as_given_in_each_form() {
    let (phone, mail) = ("Iptc4xmpCore:CiTelWork", "Iptc4xmpCore:CiEmailWork");
    let value = NewValue::Structure(vec![field(phone, text("2")), kept(mail)]);
    // The phone, the mail address and what is unknown, in the three forms.
    let elements = |phone_is: &str, mail_is: &str, unknown: &str| {
        format!("<{phone}>{phone_is}</{phone}><{mail}>{mail_is}</{mail}><e:n>{unknown}</e:n>")
    };
    let attributes = |phone_is: &str, mail_is: &str, unknown: &str| {
        format!("{phone}=\"{phone_is}\" {mail}=\"{mail_is}\" e:n=\"{unknown}\"")
    };
    let resource =
        |fields: &str| format!("<{CONTACT} rdf:parseType=\"Resource\">{fields}</{CONTACT}>");
    let nested = |fields: &str| {
        format!("<{CONTACT}><rdf:Description>{fields}</rdf:Description></{CONTACT}>")
    };
    let own = |fields: &str| format!("<{CONTACT} {fields}/>");
    let mixed = |phone_is: &str, mail_is: &str, unknown: &str| {
        format!(
            "<{CONTACT}><rdf:Description {phone}=\"{phone_is}\" e:n=\"{unknown}\">\
             <{mail}>{mail_is}</{mail}></rdf:Description></{CONTACT}>"
        )
    };
    let file = |property: &str| with(IPTC, property);
    let changes = [give(CONTACT, &value)];
    type Form<'a> = &'a dyn Fn(&str, &str, &str) -> String;
    let forms: [Form<'_>; 4] = [
        &|a, b, c| resource(&elements(a, b, c)),
        &|a, b, c| nested(&elements(a, b, c)),
        &|a, b, c| own(&attributes(a, b, c)),
        &mixed,
    ];
    for form in forms {
        let old = file(&form("1", "a@b", "x"));
        let right = form("2", "a@b", "x");
        assert_eq!(look(&old, &file(&right), &changes), Ok(()), "{right}");
        for wrong in [
            form("1", "a@b", "x"),
            form("2", "a@c", "x"),
            form("2", "a@b", "y"),
            right.replace("e:n", "e:m"),
            right.replace(mail, "Iptc4xmpCore:CiUrlWork"),
            right.replace(phone, "e:CiTelWork"),
            right.replacen('>', " xml:lang=\"en\">", 1),
            right.replacen("</", "a</", 1),
        ] {
            if wrong != right {
                assert_eq!(look(&old, &file(&wrong), &changes), WRONG, "{wrong}");
            }
        }
    }
    let old = file(&resource(&elements("1", "a@b", "x")));
    let right = elements("2", "a@b", "x");
    for wrong in [
        resource(&format!("{right}<e:o/>")),
        resource(&format!("{right}<{phone}>2</{phone}>")),
        resource(&format!("{right}<rdf:value>2</rdf:value>")),
        resource(&format!("{right}<!-- a -->")),
        resource(&right).replace("Resource", "Literal"),
        resource(&right).replace("rdf:parseType", "e:a=\"1\" rdf:parseType"),
        nested(&right).replace("<rdf:Description", "<rdf:Description rdf:about=\"\""),
        nested(&right).replace("rdf:Description", "e:Description"),
        format!("<{CONTACT}>{right}</{CONTACT}>"),
        format!("<{CONTACT}/>"),
        own(&attributes("2", "a@b", "x")).replace("/>", &format!("> </{CONTACT}>")),
        // Kept, but written as an attribute now.
        mixed("2", "a@b", "x"),
    ] {
        assert_eq!(look(&old, &file(&wrong), &changes), WRONG, "{wrong}");
    }
    // What is no structure, though the old one is the same.
    let given = attributes("2", "a@b", "x");
    for (start, end) in [
        (given.clone(), " "),
        (format!("{given} rdf:value=\"a\""), ""),
        (
            "rdf:parseType=\"Resource\"".into(),
            "<rdf:value>a</rdf:value>",
        ),
    ] {
        let inner = if start == given || end.is_empty() {
            String::new()
        } else {
            right.clone()
        };
        let text = file(&format!("<{CONTACT} {start}>{inner}{end}</{CONTACT}>"));
        assert_eq!(look(&text, &text, &changes), WRONG, "{text}");
    }
    // Without an old one, only the fields given.
    let value = NewValue::Structure(vec![field(phone, text("2"))]);
    let changes = [give(CONTACT, &value)];
    let one = format!("<{phone}>2</{phone}>");
    let none = file("");
    assert_eq!(look(&none, &file(&resource(&one)), &changes), Ok(()));
    let more = resource(&format!("{one}<e:n>x</e:n>"));
    assert_eq!(look(&none, &file(&more), &changes), WRONG);
}

#[test]
fn the_entries_come_from_the_old_ones_they_name() {
    let li = |city: &str, inner: &str| {
        format!(
            "<rdf:li rdf:parseType=\"Resource\"><Iptc4xmpExt:City>{city}</Iptc4xmpExt:City>\
             {inner}</rdf:li>"
        )
    };
    let bag = |entries: &[&str]| format!("<rdf:Bag>{}</rdf:Bag>", entries.concat());
    let note = |text: &str| format!("<e:note>{text}</e:note>");
    let (a, b, c) = (
        li("a", &note("1")),
        li("b", &note("2")),
        li("c", &note("3")),
    );
    let old = bag(&[&a, &b, &c]);
    // The first goes, the others change place, and one is new.
    let value = NewValue::Structures(vec![
        entry(Some(2), vec![city("c")]),
        entry(Some(1), vec![city("B")]),
        entry(None, vec![city("d")]),
    ]);
    let (b, d) = (li("B", &note("2")), li("d", ""));
    let of = answer;
    let answer = |new: &str| of(SHOWN, Some(&old), new, &value);
    assert_eq!(answer(&bag(&[&c, &b, &d])), Ok(()));
    let c_without = li("c", "");
    for wrong in [
        bag(&[&b, &c, &d]),
        bag(&[&c, &b]),
        bag(&[&c, &b, &d, &d]),
        bag(&[&a, &c, &b, &d]),
        bag(&[&c, &b, &li("d", &note("1"))]),
        bag(&[&li("c", &note("2")), &li("B", &note("3")), &d]),
        bag(&[&li("c", &note("1")), &b, &d]),
        bag(&[&li("c", &format!("{}{}", note("3"), note("3"))), &b, &d]),
        bag(&[&c, &b, &d]).replace("Bag", "Seq"),
    ] {
        assert_eq!(answer(&wrong), WRONG, "{wrong}");
    }
    // An unknown field that is lost is left to the first check, which knows which are unknown.
    assert_eq!(answer(&bag(&[&c_without, &b, &d])), Ok(()));

    // An entry that is not there, or is given twice.
    for from in [[Some(3), Some(1)], [Some(1), Some(1)]] {
        let value = NewValue::Structures(from.map(|from| entry(from, vec![city("b")])).into());
        let new = bag(&[&li("b", ""), &li("b", "")]);
        assert_eq!(of(SHOWN, Some(&old), &new, &value), WRONG);
    }
}

/// The old value is gone after a change, so what the first reading did not see in it would be too.
#[test]
fn the_old_value_has_the_form_the_change_starts_from() {
    const LABEL: &str = "xmp:Label";
    let new_text = text("b");
    let after = with("", "<xmp:Label>b</xmp:Label>");
    let none = with("", "");
    for old in ["", "a &amp; b", " \n"] {
        let old = with("", &format!("<xmp:Label>{old}</xmp:Label>"));
        for change in [set(LABEL, "b"), give(LABEL, &new_text)] {
            assert_eq!(look(&old, &after, &[change]), Ok(()), "{old}");
        }
        assert_eq!(look(&old, &none, &[remove(LABEL)]), Ok(()), "{old}");
    }
    for old in [
        "a<!-- b -->",
        "<!-- b -->",
        "a<?b?>",
        "<![CDATA[a]]>",
        "a<e:b/>",
        "<e:b/>",
        "<e:b/><e:b/>",
        "<rdf:Bag>a</rdf:Bag>",
        "<rdf:Bag><rdf:li xml:lang=\"en\">a</rdf:li></rdf:Bag>",
        "<rdf:Bag><rdf:li>a<!-- b --></rdf:li></rdf:Bag>",
        "<rdf:Alt><rdf:li xml:lang=\"\">a</rdf:li></rdf:Alt>",
        "<rdf:Alt><rdf:li xml:lang=\"en\">a<!-- b --></rdf:li></rdf:Alt>",
        "<rdf:Alt><rdf:li xml:lang=\"en\"><rdf:Bag/></rdf:li></rdf:Alt>",
        "<rdf:Description><e:b>a<?b?></e:b></rdf:Description>",
        "<rdf:Description><e:b rdf:resource=\"a\"/></rdf:Description>",
        "<rdf:Description><rdf:value>a</rdf:value></rdf:Description>",
    ] {
        let old = with("", &format!("<xmp:Label>{old}</xmp:Label>"));
        for change in [set(LABEL, "b"), give(LABEL, &new_text)] {
            assert_eq!(look(&old, &after, &[change]), WRONG, "{old}");
        }
        assert_eq!(look(&old, &none, &[remove(LABEL)]), WRONG, "{old}");
    }
    let old = with("", "<xmp:Label xml:lang=\"en\">a</xmp:Label>");
    assert_eq!(look(&old, &after, &[set(LABEL, "b")]), WRONG);
    assert_eq!(look(&old, &none, &[remove(LABEL)]), WRONG);

    // Any form may be removed, but a text goes only where a text was.
    for old in [
        "<rdf:Bag><rdf:li>a</rdf:li><rdf:li><rdf:Seq/></rdf:li></rdf:Bag>",
        "<rdf:Alt><rdf:li xml:lang=\"en\">a</rdf:li><rdf:li>b</rdf:li></rdf:Alt>",
        "<rdf:Description e:a=\"1\"><e:b e:c=\"2\"/></rdf:Description>",
    ] {
        let old = with("", &format!("<xmp:Label>{old}</xmp:Label>"));
        for change in [set(LABEL, "b"), give(LABEL, &new_text)] {
            assert_eq!(look(&old, &after, &[change]), WRONG, "{old}");
        }
        assert_eq!(look(&old, &none, &[remove(LABEL)]), Ok(()), "{old}");
    }
    // Every form there is, all in one namespace.
    let (forms, _) = FORMS.split_once("<k").unwrap();
    let old = with("", &forms.replace("e:", "xmp:"));
    let names: Vec<_> = ('a'..='j').map(|name| format!("xmp:{name}")).collect();
    assert_eq!(read(&old).properties().len(), names.len());
    let removals: Vec<_> = names.iter().map(|name| remove(name)).collect();
    assert_eq!(look(&old, &none, &removals), Ok(()));
}

/// The same for what is inside a value, also what is replaced or taken away there.
#[test]
fn the_old_texts_in_a_value_are_texts() {
    let item = |text: &str| format!("<rdf:li>{text}</rdf:li>");
    let bag = |items: &str| format!("<rdf:Bag>{items}</rdf:Bag>");
    let given = list(&["a", "c"]);
    let answer_for = |old: &str| {
        let old = bag(&format!("{}{old}", item("a")));
        answer(
            KEYWORDS,
            Some(&old),
            &bag(&(item("a") + &item("c"))),
            &given,
        )
    };
    for right in ["", &item("b"), &item(""), "<rdf:li/>"] {
        assert_eq!(answer_for(right), Ok(()), "{right}");
    }
    for wrong in [
        item("b<!-- b -->"),
        item("<![CDATA[b]]>"),
        item("b<e:b/>"),
        item(&bag("")),
        "<rdf:li e:a=\"1\"/>".into(),
        "<rdf:li rdf:parseType=\"Resource\"><e:a>1</e:a></rdf:li>".into(),
    ] {
        assert_eq!(answer_for(&wrong), WRONG, "{wrong}");
    }

    let language =
        |language: &str, text: &str| format!("<rdf:li xml:lang=\"{language}\">{text}</rdf:li>");
    let alt = |items: &str| format!("<rdf:Alt>{items}</rdf:Alt>");
    let title = "Iptc4xmpExt:AOTitle";
    let creator = "Iptc4xmpExt:AOCreator";
    let source = "Iptc4xmpExt:AOSource";
    // One language is given: another goes in a field, and stays at the top.
    let given = languages(&[("sv", "b")]);
    let art = NewValue::Structures(vec![entry(
        Some(0),
        vec![
            field(title, languages(&[("sv", "b")])),
            field(source, text("b")),
        ],
    )]);
    let artwork = |title_is: &str, more: &str, source_is: &str| {
        bag(&format!(
            "<rdf:li rdf:parseType=\"Resource\"><{title}>{title_is}</{title}>{more}\
             <{source}>{source_is}</{source}></rdf:li>"
        ))
    };
    let new_title = alt(&language("sv", "b"));
    let in_field = |old: &str| answer(ARTWORK, Some(old), &artwork(&new_title, "", "b"), &art);
    let two = alt(&(language("sv", "a") + &language("en", "a")));
    let known = |inner: &str| format!("<{creator}>{inner}</{creator}>");
    let right = artwork(&two, &known(&bag(&item("a"))), "a");
    assert_eq!(in_field(&right), Ok(()));
    for wrong in [
        // The field's old languages, replaced or taken away.
        artwork(&alt(&language("sv", "a<!-- b -->")), "", "a"),
        artwork(
            &alt(&(language("sv", "a") + &language("en", "<![CDATA[a]]>"))),
            "",
            "a",
        ),
        artwork(&alt(&(language("sv", "a") + &item("a"))), "", "a"),
        artwork(&bag(&item("a")), "", "a"),
        artwork("a", "", "a"),
        // The field's old text.
        artwork(&two, "", "a<!-- b -->"),
        artwork(&two, "", "<e:b/>"),
        artwork(&two, "", &bag("")),
        // A field and an entry that go.
        artwork(&two, &known("<!-- b -->"), "a"),
        artwork(&two, "", "a").replace("</rdf:Bag>", "<rdf:li>a<!-- b --></rdf:li></rdf:Bag>"),
    ] {
        assert_eq!(in_field(&wrong), WRONG, "{wrong}");
    }
    let at_top = |old: &str, new: &str| answer(TITLE, Some(old), new, &given);
    assert_eq!(at_top(&alt(&language("sv", "a")), &new_title), Ok(()));
    for wrong in ["a<!-- b -->", "<![CDATA[a]]>", "<e:b/>"] {
        assert_eq!(at_top(&alt(&language("sv", wrong)), &new_title), WRONG);
    }
}

/// Everything the writing can do with these files, with the second look at each result.
#[test]
fn right_results_are_not_stopped() {
    let mut files = all_samples();
    // What cannot be changed stands beside, and the texts have what XML reads in its own way.
    let beside = with(
        "e:x=\"a\r\n\tb &#10; &quot;c\" xmp:Label=\" R&#101;d\t\"",
        "<!-- a --><?b?><e:a rdf:resource=\"a\"/><e:b><![CDATA[a]]> &lt;</e:b>\
         <e:c><e:Typed><rdf:value>a</rdf:value></e:Typed></e:c><e:d xml:lang=\"en\">a</e:d>\
         <e:e><!-- a -->b</e:e><dc:source>\r\n a &amp;\r b </dc:source>",
    );
    files.push(("beside".into(), with_other_prefixes(&beside)));
    files.push(("beside, other prefixes".into(), beside));
    for (name, text) in files {
        for text in [
            text.replace("\r\n", "\n"),
            text.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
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
                    Encoding::Utf8 { .. } => text.clone(),
                    _ => text.replace("encoding=\"UTF-8\"", "encoding=\"UTF-16\""),
                };
                let bytes = encoding.encode(&text);
                let old = SidecarBuild::read(&bytes).unwrap();
                for (id, value) in values_of(&old) {
                    for value in [as_read(&value), longer(&value)] {
                        // The second look is part of it.
                        let new = old.change(&[give(&id, &value), set("xmp:Nickname", "a & <b>")]);
                        assert!(new.is_ok(), "{name} {id}: {new:?}");
                    }
                    let new = old.change(&[remove(&id)]).unwrap();
                    assert_eq!(second_look(&text, &new, &[remove(&id)]), Ok(()));
                }
            }
        }
    }
}

/// The forms that a value can have, each as a property that nothing is asked for.
const FORMS: &str = "<e:a> a\n &#229;&#10;</e:a><e:b/><e:c></e:c><e:d><rdf:Bag><rdf:li>a</rdf:li><rdf:li/>\
    </rdf:Bag></e:d><e:e>\n<rdf:Seq>\n</rdf:Seq></e:e><e:f><rdf:Alt><rdf:li xml:lang='sv'>a</rdf:li>\
    <rdf:li>b</rdf:li></rdf:Alt></e:f><e:g><rdf:Description e:a='1'><e:b>2</e:b></rdf:Description></e:g>\
    <e:h rdf:parseType='Resource'><e:a e:b='1'/><e:c rdf:parseType='Resource'/></e:h><e:i e:a='1\n'></e:i>\
    <e:j><rdf:Bag><rdf:li rdf:parseType='Resource'><e:a>1</e:a></rdf:li><rdf:li e:a='2'/></rdf:Bag></e:j>\
    <k xmlns='http://example.com/ns/2.0/' a=''/>";

#[test]
fn every_form_may_stand_beside_a_change() {
    let text = with("", &format!("{RATING}{FORMS}"));
    let nickname = set("xmp:Nickname", "a & \"b\"\r\n<c>");
    for text in [with_other_prefixes(&text), text] {
        for change in [set("xmp:Rating", "5"), remove("xmp:Rating"), nickname] {
            read(&text).change(&[change]).unwrap();
        }
    }
    // One language is written in another case than in the file.
    let title = "<dc:title><rdf:Alt><rdf:li xml:lang='x-default'>a</rdf:li>\
                 <rdf:li xml:lang='sv'>b</rdf:li></rdf:Alt></dc:title>";
    let value = languages(&[("SV", "c"), ("X-Default", "d")]);
    let new = read(&with("", title)).change(&[give(TITLE, &value)]);
    let expected = with("", title).replace(">a<", ">d<").replace(">b<", ">c<");
    assert_eq!(new, Ok(expected.into_bytes()));
}

#[test]
fn large_and_deep_files_are_read() {
    // Ten thousand namespaces on one element, with its `rdf:about`.
    let declarations: String = (0..9_999)
        .map(|n| format!(" xmlns:n{n}='urn:{n}'"))
        .collect();
    let text = with(
        &declarations,
        &format!("{RATING}<n9998:a n0:b='1'/><n5000:c/>"),
    );
    let new = read(&text).change(&[set("xmp:Rating", "5")]).unwrap();
    assert_eq!(
        new,
        replaced(&text, RATING, "<xmp:Rating>5</xmp:Rating>").as_bytes()
    );

    // As deep as a file may be, on a small stack: beside what changes, and in what is given.
    let look_at_deep = || {
        let depth = 196;
        let nested = |name: &str, inner: &str| {
            let start = format!("<{name} rdf:parseType='Resource'>").repeat(depth);
            format!("{start}{inner}{}", format!("</{name}>").repeat(depth))
        };
        let of = |city: &str| {
            let city = format!("<Iptc4xmpExt:City>{city}</Iptc4xmpExt:City>");
            with(IPTC, &(nested("e:p", "<e:q/>") + &nested(SHOWN, &city)))
        };
        let mut value = NewValue::Structure(vec![city("b")]);
        for _ in 1..depth {
            value = NewValue::Structure(vec![field(SHOWN, value)]);
        }
        let changes = [give(SHOWN, &value)];
        assert_eq!(look(&of("a"), &of("b"), &changes), Ok(()));
        assert_eq!(look(&of("a"), &of("c"), &changes), WRONG);
        let wrong = of("b").replace("<e:q/>", "<e:r/>");
        assert_eq!(look(&of("a"), &wrong, &changes), WRONG);
    };
    let thread = std::thread::Builder::new().stack_size(128 * 1024);
    thread.spawn(look_at_deep).unwrap().join().unwrap();
}
