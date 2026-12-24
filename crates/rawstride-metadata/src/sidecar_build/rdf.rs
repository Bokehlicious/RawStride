//! What a well-formed sidecar says: its frame, its `rdf:Description` and the form of each property.

use std::collections::HashSet;

use super::xml::{
    self, Attribute, Document, Element, NONE, PacketPlace, RDF_ID, X_ID, XML_ID, has_repeated,
};
use super::{
    ArrayKind, AttributePlace, ElementPlace, Field, Item, List, Name, Place, Property, Refusal,
    Structure, StructureForm, Text, Unchangeable, Value, Written,
};

pub(super) struct Meaning {
    pub outermost: ElementPlace,
    pub rdf: ElementPlace,
    pub descriptions: Vec<ElementPlace>,
    pub properties: Vec<Property>,
}

pub(super) fn read(document: &Document<'_>) -> Result<Meaning, Refusal> {
    check_packets(document)?;
    let mut found = document
        .elements
        .iter()
        .enumerate()
        .filter(|(_, element)| is_rdf(document, element, "RDF"));
    let (number, rdf) = found.next().ok_or(Refusal::NoRdf)?;
    if found.next().is_some() {
        return Err(Refusal::SeveralRdf);
    }
    let mut inherited = check_outermost(document, number)?;

    if rdf.contents.text || rdf.contents.cdata {
        return Err(Refusal::OtherInRdf);
    }
    for attribute in document.attributes_of(rdf) {
        if attribute.namespace != XML_ID {
            return Err(Refusal::UnknownFrame);
        }
        inherited = inherited.or(Some(inherited_from(document, attribute)));
    }

    let mut meaning = Meaning {
        outermost: element_place(document.elements.first().unwrap_or(rdf)),
        rdf: element_place(rdf),
        descriptions: Vec::new(),
        properties: Vec::new(),
    };
    let mut about = None;
    for (number, description) in document.children(number) {
        if !is_rdf(document, description, "Description") {
            return Err(Refusal::OtherInRdf);
        }
        let own = read_description(document, number, description, inherited, &mut meaning)?;
        if about.get_or_insert_with(|| own.clone()) != &own {
            return Err(Refusal::DifferentAbout);
        }
    }

    let names = meaning
        .properties
        .iter()
        .map(|property| (property.name.address, document.part(property.name.local)));
    if has_repeated(names) {
        return Err(Refusal::RepeatedProperty);
    }
    Ok(meaning)
}

/// Both `xpacket` lines or none, around the outermost element.
fn check_packets(document: &Document<'_>) -> Result<(), Refusal> {
    let mut unknown = false;
    let mut begins = 0;
    let mut ends = 0;
    for &(content, place) in &document.packets {
        let mut begin = false;
        let mut end = None;
        let mut names = Vec::new();
        let mut from = content.range().start;
        loop {
            let attribute = match xml::next_attribute(document.text, from, content.range().end) {
                Ok(Some(attribute)) => attribute,
                Ok(None) => break,
                // What follows in this line cannot be known, and may say that the file is
                // read-only.
                Err(_) => {
                    unknown = true;
                    break;
                }
            };
            from = attribute.value.range().end + 1;
            let name = document.part(attribute.name);
            names.push((NONE, name));
            match (name, document.part(attribute.value)) {
                ("begin", _) => begin = true,
                // Also when it is given twice, and whatever else is wrong in the lines.
                ("end", "r") => return Err(Refusal::ReadOnly),
                ("end", value) => end = Some(value),
                _ => {}
            }
        }
        if has_repeated(names.into_iter()) {
            unknown = true;
        }
        match (begin, end) {
            (true, None) if place == PacketPlace::Before => begins += 1,
            (false, Some("w")) if place == PacketPlace::After => ends += 1,
            _ => unknown = true,
        }
    }
    if unknown || begins != ends || begins > 1 {
        return Err(Refusal::UnknownFrame);
    }
    Ok(())
}

/// Checks that `rdf:RDF` is the outermost element, or the only thing in an outermost `x:xmpmeta`.
fn check_outermost(document: &Document<'_>, rdf: usize) -> Result<Option<Unchangeable>, Refusal> {
    if rdf == 0 {
        return Ok(None);
    }
    let root = document.elements.first().ok_or(Refusal::UnknownFrame)?;
    let is_xmpmeta =
        root.namespace == X_ID && document.local_name(root.name, root.local) == "xmpmeta";
    let mut children = document.children(0).map(|(number, _)| number);
    if !is_xmpmeta
        || root.contents.text
        || root.contents.cdata
        || children.next() != Some(rdf)
        || children.next().is_some()
    {
        return Err(Refusal::UnknownFrame);
    }
    // Attributes of `x:xmpmeta` that are not known are ignored, as the specification says.
    Ok(document
        .attributes_of(root)
        .iter()
        .find(|attribute| attribute.namespace == XML_ID)
        .map(|attribute| inherited_from(document, attribute)))
}

/// Adds the properties of an `rdf:Description` at the top, and gives what it is about.
fn read_description(
    document: &Document<'_>,
    number: usize,
    description: &Element,
    mut inherited: Option<Unchangeable>,
    meaning: &mut Meaning,
) -> Result<String, Refusal> {
    if description.contents.text || description.contents.cdata {
        return Err(Refusal::UnknownFrame);
    }
    let position = meaning.descriptions.len();
    let attributes = document.attributes_of(description);
    let mut about = String::new();
    // First what the element says of all its properties.
    for attribute in attributes {
        let name = document.local_name(attribute.name, attribute.local);
        match (attribute.namespace, name) {
            (RDF_ID, "about") => {
                about = xml::resolve_references(document.part(attribute.value), true)?.into_owned();
            }
            (NONE, "about") => return Err(Refusal::AboutWithoutPrefix),
            (RDF_ID, "type") => {}
            (RDF_ID, _) => return Err(Refusal::UnknownFrame),
            (XML_ID, _) => inherited = inherited.or(Some(inherited_from(document, attribute))),
            _ => {}
        }
    }

    for attribute in attributes {
        let name = document.local_name(attribute.name, attribute.local);
        let value = match (attribute.namespace, name) {
            (RDF_ID, "about") | (XML_ID, _) => continue,
            (RDF_ID, _) => Err(Unchangeable::TypedNode),
            (NONE, _) => Err(Unchangeable::NoNamespace),
            _ => inherited.map_or_else(|| Ok(attribute_value(attribute)), Err),
        };
        meaning.properties.push(Property {
            name: attribute_name(attribute),
            description: position,
            written: Written::Attribute(attribute_place(attribute)),
            value,
        });
    }
    for (number, element) in document.children(number) {
        let value = check_name(document, element.namespace, element.name, element.local)
            .and_then(|()| inherited.map_or(Ok(()), Err))
            .and_then(|()| read_value(document, number, element));
        meaning.properties.push(Property {
            name: element_name(element),
            description: position,
            written: Written::Element(element_place(element)),
            value,
        });
    }
    meaning.descriptions.push(element_place(description));
    Ok(about)
}

/// Reads the value of a property or a field written as an element.
fn read_value(
    document: &Document<'_>,
    number: usize,
    element: &Element,
) -> Result<Value, Unchangeable> {
    let (language, value) = read_item(document, number, element)?;
    match language {
        Some(_) => Err(Unchangeable::Language),
        None => Ok(value),
    }
}

/// Reads the value in an element that holds one, and the element's language.
fn read_item(
    document: &Document<'_>,
    number: usize,
    element: &Element,
) -> Result<(Option<AttributePlace>, Value), Unchangeable> {
    check_contents(element)?;
    let mut language = None;
    let mut is_resource = false;
    let mut fields = Vec::new();
    for attribute in document.attributes_of(element) {
        let name = document.local_name(attribute.name, attribute.local);
        match (attribute.namespace, name) {
            (XML_ID, "lang") => language = Some(attribute_place(attribute)),
            (RDF_ID, "parseType") if document.part(attribute.value) == "Resource" => {
                is_resource = true;
            }
            (RDF_ID, "resource") => return Err(Unchangeable::Resource),
            _ => fields.push(read_attribute_field(document, attribute)?),
        }
    }

    let mut children = document.children(number);
    let first = children.next();
    if first.is_some() && element.contents.text {
        return Err(Unchangeable::MixedText);
    }
    let value = if is_resource {
        if element.contents.text {
            return Err(Unchangeable::MixedText);
        }
        // Not both ways at once.
        if !fields.is_empty() {
            return Err(Unchangeable::UnknownForm);
        }
        read_element_fields(document, number, &mut fields)?;
        structure(document, StructureForm::ParseType, fields)?
    } else if !fields.is_empty() {
        // Not even white space: then it would be a text with attributes.
        if element.tag_end != element.end_tag {
            return Err(Unchangeable::UnknownForm);
        }
        structure(document, StructureForm::Attributes, fields)?
    } else if let Some((number, inner)) = first {
        if children.next().is_some() {
            return Err(Unchangeable::SeveralValues);
        }
        read_node(document, number, inner)?
    } else {
        Value::Text(Text {
            place: element_place(element).content(),
            attribute: false,
        })
    };
    Ok((language, value))
}

/// Reads the element that a structure or a list is written in.
fn read_node(
    document: &Document<'_>,
    number: usize,
    element: &Element,
) -> Result<Value, Unchangeable> {
    if element.namespace != RDF_ID {
        return Err(Unchangeable::TypedNode);
    }
    let kind = match document.local_name(element.name, element.local) {
        "Description" => None,
        "Bag" => Some(ArrayKind::Bag),
        "Seq" => Some(ArrayKind::Seq),
        "Alt" => Some(ArrayKind::Alt),
        _ => return Err(Unchangeable::UnknownForm),
    };
    check_contents(element)?;
    if element.contents.text {
        return Err(Unchangeable::MixedText);
    }
    let mut fields = Vec::new();
    for attribute in document.attributes_of(element) {
        fields.push(read_attribute_field(document, attribute)?);
    }
    let Some(kind) = kind else {
        read_element_fields(document, number, &mut fields)?;
        let form = StructureForm::Description(element_place(element));
        return structure(document, form, fields);
    };
    if !fields.is_empty() {
        return Err(Unchangeable::UnknownForm);
    }

    let mut items = Vec::new();
    let mut languages = HashSet::new();
    for (number, item) in document.children(number) {
        if !is_rdf(document, item, "li") {
            return Err(Unchangeable::UnknownForm);
        }
        let (language, value) = read_item(document, number, item)?;
        if let Some(language) = language {
            let name = xml::resolve_references(document.part(language.value), true)
                .map_err(|_| Unchangeable::UnknownForm)?;
            // What stands in a list or a structure would inherit the language.
            if kind != ArrayKind::Alt || name.is_empty() || !matches!(value, Value::Text(_)) {
                return Err(Unchangeable::Language);
            }
            if !languages.insert(name.to_ascii_lowercase()) {
                return Err(Unchangeable::RepeatedLanguage);
            }
        }
        items.push(Item {
            element: element_place(item),
            language,
            value,
        });
    }
    Ok(Value::List(List {
        kind,
        element: element_place(element),
        items,
    }))
}

fn read_attribute_field(
    document: &Document<'_>,
    attribute: &Attribute,
) -> Result<Field, Unchangeable> {
    if attribute.namespace == XML_ID {
        let is_language = document.local_name(attribute.name, attribute.local) == "lang";
        return Err(if is_language {
            Unchangeable::Language
        } else {
            Unchangeable::UnknownForm
        });
    }
    check_name(
        document,
        attribute.namespace,
        attribute.name,
        attribute.local,
    )?;
    Ok(Field {
        name: attribute_name(attribute),
        written: Written::Attribute(attribute_place(attribute)),
        value: attribute_value(attribute),
    })
}

fn read_element_fields(
    document: &Document<'_>,
    number: usize,
    fields: &mut Vec<Field>,
) -> Result<(), Unchangeable> {
    for (number, element) in document.children(number) {
        check_name(document, element.namespace, element.name, element.local)?;
        fields.push(Field {
            name: element_name(element),
            written: Written::Element(element_place(element)),
            value: read_value(document, number, element)?,
        });
    }
    Ok(())
}

fn structure(
    document: &Document<'_>,
    form: StructureForm,
    fields: Vec<Field>,
) -> Result<Value, Unchangeable> {
    let names = fields
        .iter()
        .map(|field| (field.name.address, document.part(field.name.local)));
    if has_repeated(names) {
        return Err(Unchangeable::RepeatedField);
    }
    Ok(Value::Structure(Structure { form, fields }))
}

/// Whether a property or a field can have this name. RDF's own names say something about the value
/// instead.
fn check_name(
    document: &Document<'_>,
    namespace: xml::Address,
    name: Place,
    local: u32,
) -> Result<(), Unchangeable> {
    match namespace {
        NONE => Err(Unchangeable::NoNamespace),
        XML_ID => Err(Unchangeable::UnknownForm),
        RDF_ID => Err(match document.local_name(name, local) {
            "resource" => Unchangeable::Resource,
            "value" => Unchangeable::Qualifier,
            "type" => Unchangeable::TypedNode,
            "datatype" => Unchangeable::Datatype,
            "ID" => Unchangeable::Id,
            "nodeID" => Unchangeable::NodeId,
            "parseType" => Unchangeable::ParseType,
            _ => Unchangeable::UnknownForm,
        }),
        _ => Ok(()),
    }
}

fn check_contents(element: &Element) -> Result<(), Unchangeable> {
    let contents = element.contents;
    if contents.comment {
        Err(Unchangeable::Comment)
    } else if contents.cdata {
        Err(Unchangeable::CData)
    } else if contents.instruction {
        Err(Unchangeable::ProcessingInstruction)
    } else {
        Ok(())
    }
}

/// What an attribute of XML itself does to every property in its element.
fn inherited_from(document: &Document<'_>, attribute: &Attribute) -> Unchangeable {
    match document.local_name(attribute.name, attribute.local) {
        "lang" => Unchangeable::InheritedLanguage,
        _ => Unchangeable::UnknownForm,
    }
}

fn is_rdf(document: &Document<'_>, element: &Element, name: &str) -> bool {
    element.namespace == RDF_ID && document.local_name(element.name, element.local) == name
}

fn element_name(element: &Element) -> Name {
    Name {
        address: element.namespace,
        local: Place {
            start: element.local,
            end: element.name.end,
        },
    }
}

fn attribute_name(attribute: &Attribute) -> Name {
    Name {
        address: attribute.namespace,
        local: Place {
            start: attribute.local,
            end: attribute.name.end,
        },
    }
}

fn attribute_value(attribute: &Attribute) -> Value {
    Value::Text(Text {
        place: Some(attribute.value),
        attribute: true,
    })
}

fn element_place(element: &Element) -> ElementPlace {
    ElementPlace {
        start: element.start,
        name_end: element.name.end,
        tag_end: element.tag_end,
        end_tag: element.end_tag,
        end: element.end,
        scope: element.scope,
        has_xml_attributes: element.has_xml_attributes,
    }
}

fn attribute_place(attribute: &Attribute) -> AttributePlace {
    AttributePlace {
        space: attribute.space,
        name: attribute.name,
        value: attribute.value,
    }
}
