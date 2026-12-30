//! How a `.xmp` sidecar is built: where each of its properties stands (ADR 0032 §4 H2, Q-E15, Q-E27).
//!
//! From the whole file's bytes, [`SidecarBuild::read`] gives either a description of the file or the
//! reason why RawStride does not change it itself. [`SidecarBuild::change`] gives the bytes after
//! some changes, and [`new_sidecar`] those of a new file. No file is opened. The
//! description is made for replacing, adding or removing one property while every other byte stays
//! as it is:
//!
//! - Every [`Place`] is a range of bytes in [`SidecarBuild::text`], the file's text as UTF-8 without
//!   its byte order mark. [`Encoding::encode`] of that text gives the file back, byte for byte.
//! - A property is known by its namespace's address and its name, never by its prefix.
//! - A property built in a way this module does not know is given with its place and the reason
//!   ([`Unchangeable`]). It does not stop the others.
//! - Whatever is not understood in the rest of the file refuses the whole file ([`Refusal`]). Nothing
//!   is guessed.
//!
//! Written from the XMP specification, Part 1 (`docs/references.md`).

mod change;
#[cfg(test)]
mod change_tests;
mod check;
mod check_values;
mod nested;
mod rdf;
mod second_look;
#[cfg(test)]
mod second_look_tests;
#[cfg(test)]
pub(crate) mod tests;
mod values;
#[cfg(test)]
mod values_tests;
mod xml;

use std::borrow::Cow;
use std::collections::HashMap;
use std::fmt;
use std::ops::Range;

use crate::properties::{FieldDef, StructDef};

pub use change::{Action, Change, ChangeError, ChangeRefusal, new_sidecar};
pub use check::CheckFault;
pub(crate) use values::is_default;
pub use values::{FieldValue, NewEntry, NewField, NewValue};

/// The largest file that is read, in bytes.
pub const MAX_BYTES: usize = 64_000_000;
/// The most levels of elements. The outermost element is the first.
pub const MAX_LEVELS: usize = 200;
/// The most attributes and namespace declarations, together, on one element.
pub const MAX_ATTRIBUTES: usize = 10_000;

/// The address of RDF's own namespace.
pub const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
/// The address of the namespace of `x:xmpmeta`.
pub const X: &str = "adobe:ns:meta/";
/// The address of the prefix `xml`, which is known everywhere without being declared.
const XML: &str = "http://www.w3.org/XML/1998/namespace";

/// The prefixes that RawStride's properties are named with, and their namespaces' addresses.
pub const NAMESPACES: [(&str, &str); 10] = [
    (
        "Iptc4xmpCore",
        "http://iptc.org/std/Iptc4xmpCore/1.0/xmlns/",
    ),
    ("Iptc4xmpExt", "http://iptc.org/std/Iptc4xmpExt/2008-02-29/"),
    ("dc", "http://purl.org/dc/elements/1.1/"),
    ("exif", "http://ns.adobe.com/exif/1.0/"),
    ("lr", "http://ns.adobe.com/lightroom/1.0/"),
    ("photoshop", "http://ns.adobe.com/photoshop/1.0/"),
    ("plus", "http://ns.useplus.org/ldf/xmp/1.0/"),
    ("tiff", "http://ns.adobe.com/tiff/1.0/"),
    ("xmp", "http://ns.adobe.com/xap/1.0/"),
    ("xmpRights", "http://ns.adobe.com/xap/1.0/rights/"),
];

/// The address in [`NAMESPACES`] for a prefix as RawStride's property table writes it.
pub fn namespace_address(prefix: &str) -> Option<&'static str> {
    NAMESPACES
        .iter()
        .find(|(known, _)| *known == prefix)
        .map(|(_, address)| *address)
}

/// Why RawStride does not change a sidecar itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// Over [`MAX_BYTES`].
    TooLarge,
    /// Over [`MAX_LEVELS`].
    TooManyLevels,
    /// Over [`MAX_ATTRIBUTES`].
    TooManyAttributes,
    /// The XML declaration names another encoding than the one the file is read in, or the file is
    /// in UTF-16 without a byte order mark, or in UTF-32.
    OtherEncoding,
    /// Bytes that are not text in the file's encoding.
    WrongBytes,
    NotWellFormed(XmlFault),
    /// A document type (`<!DOCTYPE`).
    DocumentType,
    /// An entity that is not one of XML's own five.
    UnknownEntity,
    /// No `rdf:RDF`.
    NoRdf,
    SeveralRdf,
    /// Text, or anything but `rdf:Description`, directly in `rdf:RDF`.
    OtherInRdf,
    /// `about` without a prefix on an `rdf:Description`.
    AboutWithoutPrefix,
    /// The `rdf:Description` are about two different things.
    DifferentAbout,
    /// A property twice, in any of its forms.
    RepeatedProperty,
    /// The `xpacket` lines say that the file is read-only.
    ReadOnly,
    /// Around the properties is something that the XMP specification does not describe, or that
    /// this module does not know.
    UnknownFrame,
}

/// What makes a file something else than well-formed XML with namespaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum XmlFault {
    /// Any fault without a kind of its own.
    Syntax,
    /// The XML declaration is wrong, not first, or for another version than 1.0.
    Declaration,
    /// An element is open at the end.
    OpenElement,
    NoRoot,
    SecondRoot,
    TextOutsideRoot,
    /// An attribute twice on one element, also by two prefixes for the same address.
    RepeatedAttribute,
    UndeclaredPrefix,
    /// A namespace declaration that XML does not allow.
    Namespace,
    /// A character that XML forbids, written as itself or by its number.
    ForbiddenCharacter,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::TooLarge => return write!(f, "The sidecar is over {MAX_BYTES} bytes"),
            Self::TooManyLevels => {
                return write!(
                    f,
                    "The sidecar has more than {MAX_LEVELS} levels of elements"
                );
            }
            Self::TooManyAttributes => {
                return write!(
                    f,
                    "An element in the sidecar has more than {MAX_ATTRIBUTES} attributes"
                );
            }
            Self::NotWellFormed(fault) => {
                return write!(f, "The sidecar is not well-formed XML: {fault}");
            }
            Self::OtherEncoding => "The sidecar is in an encoding that is not supported",
            Self::WrongBytes => "The sidecar has bytes that are not text in its encoding",
            Self::DocumentType => "The sidecar has a document type",
            Self::UnknownEntity => "The sidecar uses an entity that is not XML's own",
            Self::NoRdf => "The sidecar has no rdf:RDF element",
            Self::SeveralRdf => "The sidecar has more than one rdf:RDF element",
            Self::OtherInRdf => "The rdf:RDF element holds something else than rdf:Description",
            Self::AboutWithoutPrefix => "An rdf:Description has an about without a prefix",
            Self::DifferentAbout => "The sidecar describes more than one thing",
            Self::RepeatedProperty => "The sidecar has the same property twice",
            Self::ReadOnly => "The sidecar is marked as read-only",
            Self::UnknownFrame => "The sidecar is built in a way that is not known",
        };
        f.write_str(text)
    }
}

impl std::error::Error for Refusal {}

impl fmt::Display for XmlFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Syntax => "wrong syntax",
            Self::Declaration => "a wrong XML declaration",
            Self::OpenElement => "it ends inside an element",
            Self::NoRoot => "it has no element",
            Self::SecondRoot => "it has a second outermost element",
            Self::TextOutsideRoot => "it has text outside the outermost element",
            Self::RepeatedAttribute => "an attribute is given twice",
            Self::UndeclaredPrefix => "a prefix is not declared",
            Self::Namespace => "a wrong namespace declaration",
            Self::ForbiddenCharacter => "a character that XML forbids",
        })
    }
}

/// Why a property is not one RawStride changes itself. When several reasons hold, one is given.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unchangeable {
    /// `rdf:resource`: the value is an address.
    Resource,
    /// `rdf:value`: the value has qualifiers.
    Qualifier,
    /// Another element than `rdf:Description` or a list where a value stands, or `rdf:type`.
    TypedNode,
    /// `xml:lang` anywhere but on a text in `rdf:Alt`, or an empty one.
    Language,
    /// `xml:lang` on an element around the property.
    InheritedLanguage,
    /// The same language twice in `rdf:Alt`.
    RepeatedLanguage,
    Comment,
    CData,
    ProcessingInstruction,
    Datatype,
    /// `rdf:ID`.
    Id,
    /// `rdf:nodeID`.
    NodeId,
    /// Another `rdf:parseType` than `Resource`.
    ParseType,
    /// A field twice in a structure.
    RepeatedField,
    /// Text beside elements.
    MixedText,
    /// More than one element where one value stands, for example two lists.
    SeveralValues,
    /// A property or a field without a namespace.
    NoNamespace,
    /// Any other form that is not known here.
    UnknownForm,
}

/// A range of bytes in [`SidecarBuild::text`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    start: u32,
    end: u32,
}

impl Place {
    pub fn range(self) -> Range<usize> {
        self.start as usize..self.end as usize
    }

    pub fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// Where the prefixes are looked up: the namespaces declared on an element and around it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scope(u32);

/// The place of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ElementPlace {
    start: u32,
    name_end: u32,
    tag_end: u32,
    /// Equal to `end` when the element closes itself.
    end_tag: u32,
    end: u32,
    scope: u32,
    has_xml_attributes: bool,
}

impl ElementPlace {
    /// The element with its tags and everything in it.
    pub fn whole(self) -> Place {
        Place {
            start: self.start,
            end: self.end,
        }
    }

    /// The name in the start tag, with its prefix.
    pub fn name(self) -> Place {
        Place {
            start: self.start + 1,
            end: self.name_end,
        }
    }

    /// From `<` to `>`, with the attributes. It ends with `/>` when the element closes itself.
    pub fn start_tag(self) -> Place {
        Place {
            start: self.start,
            end: self.tag_end,
        }
    }

    /// Between the tags; `None` when the element closes itself (`<a/>`).
    pub fn content(self) -> Option<Place> {
        self.end_tag().map(|end_tag| Place {
            start: self.tag_end,
            end: end_tag.start,
        })
    }

    /// `None` when the element closes itself.
    pub fn end_tag(self) -> Option<Place> {
        (self.end_tag < self.end).then_some(Place {
            start: self.end_tag,
            end: self.end,
        })
    }

    /// The prefixes known inside the element, its own declarations included.
    pub fn scope(self) -> Scope {
        Scope(self.scope)
    }

    /// Whether it has `xml:lang` or another attribute of XML itself, which would reach everything
    /// in it.
    pub fn has_xml_attributes(self) -> bool {
        self.has_xml_attributes
    }
}

/// The place of an attribute.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttributePlace {
    space: u32,
    name: Place,
    value: Place,
}

impl AttributePlace {
    /// From the name to the last quote.
    pub fn whole(self) -> Place {
        Place {
            start: self.name.start,
            end: self.value.end + 1,
        }
    }

    /// The same with the white space before the name. The tag without it is still well-formed.
    pub fn with_space(self) -> Place {
        Place {
            start: self.space,
            end: self.value.end + 1,
        }
    }

    /// The name with its prefix.
    pub fn name(self) -> Place {
        self.name
    }

    /// Between the quotes. The quote is the character before it.
    pub fn value(self) -> Place {
        self.value
    }
}

/// How a property or a field is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    Element(ElementPlace),
    Attribute(AttributePlace),
}

/// The name of a property or a field: see [`SidecarBuild::address`] and
/// [`SidecarBuild::local_name`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Name {
    address: u32,
    local: Place,
}

/// The place of a text; [`SidecarBuild::value`] gives what it stands for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Text {
    place: Option<Place>,
    attribute: bool,
}

impl Text {
    /// `None` when the text is empty because its element closes itself (`<a/>`), which has no place
    /// for a text.
    pub fn place(self) -> Option<Place> {
        self.place
    }

    /// Whether it is an attribute's value, so that quotes and line breaks in it are written as
    /// references.
    pub fn is_attribute(self) -> bool {
        self.attribute
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Value {
    Text(Text),
    List(List),
    Structure(Structure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ArrayKind {
    Bag,
    Seq,
    Alt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct List {
    pub kind: ArrayKind,
    /// The `rdf:Bag`, `rdf:Seq` or `rdf:Alt`.
    pub element: ElementPlace,
    pub items: Vec<Item>,
}

/// An `rdf:li`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub element: ElementPlace,
    /// Its `xml:lang`, only in `rdf:Alt`. No two in a list are the same, whatever their case.
    pub language: Option<AttributePlace>,
    pub value: Value,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Structure {
    pub form: StructureForm,
    /// In the file's order, the attributes first.
    pub fields: Vec<Field>,
}

/// How a structure is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StructureForm {
    /// A nested `rdf:Description`, whose attributes and elements are the fields.
    Description(ElementPlace),
    /// `rdf:parseType="Resource"` on the structure's own element. The fields are elements in it.
    ParseType,
    /// The fields are attributes of the structure's own element, which has no content.
    Attributes,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: Name,
    pub written: Written,
    pub value: Value,
}

/// A property at the top.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Property {
    pub name: Name,
    /// The number of its `rdf:Description` in [`SidecarBuild::descriptions`].
    pub description: usize,
    pub written: Written,
    pub value: Result<Value, Unchangeable>,
}

/// How a file's text is written as bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Encoding {
    Utf8 {
        byte_order_mark: bool,
    },
    /// Little-endian, with its byte order mark.
    Utf16Le,
    /// Big-endian, with its byte order mark.
    Utf16Be,
}

impl Encoding {
    /// The bytes of a file that holds `text`, with its byte order mark.
    pub fn encode(self, text: &str) -> Vec<u8> {
        let units = || std::iter::once(0xfeff).chain(text.encode_utf16());
        match self {
            Self::Utf8 { byte_order_mark } => {
                let mark: &[u8] = if byte_order_mark { UTF8_MARK } else { b"" };
                [mark, text.as_bytes()].concat()
            }
            Self::Utf16Le => units().flat_map(u16::to_le_bytes).collect(),
            Self::Utf16Be => units().flat_map(u16::to_be_bytes).collect(),
        }
    }
}

const UTF8_MARK: &[u8] = b"\xef\xbb\xbf";

fn decode(bytes: &[u8]) -> Result<(Encoding, String), Refusal> {
    // UTF-32 in either order, and UTF-16 without its mark.
    if bytes.starts_with(b"\xff\xfe\0\0")
        || bytes.starts_with(b"\0\0")
        || bytes.starts_with(b"\0<")
        || bytes.starts_with(b"<\0")
    {
        return Err(Refusal::OtherEncoding);
    }
    if let Some(units) = bytes.strip_prefix(b"\xff\xfe") {
        return Ok((Encoding::Utf16Le, decode_utf16(units, u16::from_le_bytes)?));
    }
    if let Some(units) = bytes.strip_prefix(b"\xfe\xff") {
        return Ok((Encoding::Utf16Be, decode_utf16(units, u16::from_be_bytes)?));
    }
    let (byte_order_mark, text) = match bytes.strip_prefix(UTF8_MARK) {
        Some(text) => (true, text),
        None => (false, bytes),
    };
    let text = std::str::from_utf8(text).map_err(|_| Refusal::WrongBytes)?;
    Ok((Encoding::Utf8 { byte_order_mark }, text.to_owned()))
}

fn decode_utf16(bytes: &[u8], unit: fn([u8; 2]) -> u16) -> Result<String, Refusal> {
    let (units, rest) = bytes.as_chunks::<2>();
    if !rest.is_empty() {
        return Err(Refusal::WrongBytes);
    }
    char::decode_utf16(units.iter().copied().map(unit))
        .collect::<Result<_, _>>()
        .map_err(|_| Refusal::WrongBytes)
}

/// How a sidecar is built. Places, names and scopes belong to the description they came from.
#[derive(Clone, Debug)]
pub struct SidecarBuild {
    text: String,
    encoding: Encoding,
    outermost: ElementPlace,
    rdf: ElementPlace,
    descriptions: Vec<ElementPlace>,
    properties: Vec<Property>,
    /// For each scope: the one around it, and its own prefixes in `declarations`.
    scopes: Vec<(u32, Range<u32>)>,
    /// A prefix and the number of its address.
    declarations: Vec<(Place, u32)>,
    /// The first is empty: no namespace.
    addresses: Vec<String>,
}

impl SidecarBuild {
    /// Reads the bytes of a whole sidecar.
    pub fn read(bytes: &[u8]) -> Result<Self, Refusal> {
        if bytes.len() > MAX_BYTES {
            return Err(Refusal::TooLarge);
        }
        let (encoding, text) = decode(bytes)?;
        let document = xml::read(&text, encoding)?;
        let meaning = rdf::read(&document)?;
        let scopes = document
            .scopes
            .iter()
            .map(|scope| (scope.parent, scope.first..scope.end))
            .collect();
        let declarations = document
            .declarations
            .iter()
            .map(|declaration| (declaration.prefix, declaration.address))
            .collect();
        let addresses = document.addresses;
        Ok(Self {
            encoding,
            outermost: meaning.outermost,
            rdf: meaning.rdf,
            descriptions: meaning.descriptions,
            properties: meaning.properties,
            scopes,
            declarations,
            addresses,
            text,
        })
    }

    /// The file's text, without its byte order mark.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn encoding(&self) -> Encoding {
        self.encoding
    }

    /// The text at a place, as it is written.
    pub fn part(&self, place: Place) -> Option<&str> {
        self.text.get(place.range())
    }

    /// The outermost element: `x:xmpmeta`, or the `rdf:RDF` itself.
    pub fn outermost(&self) -> ElementPlace {
        self.outermost
    }

    /// The `rdf:RDF`, where an `rdf:Description` can be added when there is none.
    pub fn rdf(&self) -> ElementPlace {
        self.rdf
    }

    /// The `rdf:Description` a new property can be added to, in the file's order. All are about
    /// the same thing.
    pub fn descriptions(&self) -> &[ElementPlace] {
        &self.descriptions
    }

    /// Every property at the top, none twice, also those that cannot be changed.
    pub fn properties(&self) -> &[Property] {
        &self.properties
    }

    /// The property with this namespace address and name. It looks through all of them.
    pub fn property(&self, address: &str, name: &str) -> Option<&Property> {
        self.properties.iter().find(|property| {
            self.local_name(property.name) == name && self.address(property.name) == address
        })
    }

    /// The property that the property table names so, for example `xmp:Rating`.
    pub(crate) fn property_named(&self, property: &str) -> Option<&Property> {
        let (prefix, name) = property.split_once(':')?;
        self.property(namespace_address(prefix)?, name)
    }

    /// The table's field that a field of a structure is; `None` when RawStride does not know it.
    pub(crate) fn known_field(
        &self,
        definition: &StructDef,
        name: Name,
    ) -> Option<&'static FieldDef> {
        let mut known = NAMESPACES.iter().map(|(_, address)| address);
        let address = known.find(|address| **address == self.address(name));
        values::field_at(definition, address, self.local_name(name))
    }

    /// The address of the name's namespace; empty when it has none.
    pub fn address(&self, name: Name) -> &str {
        self.address_number(name.address)
    }

    /// The name without its prefix.
    pub fn local_name(&self, name: Name) -> &str {
        self.part(name.local).unwrap_or_default()
    }

    /// The value a text stands for: its references as characters, and its line ends and, in an
    /// attribute, its white space as XML says. `None` when it is not a text of this file.
    pub fn value(&self, text: Text) -> Option<Cow<'_, str>> {
        match text.place {
            None => Some(Cow::Borrowed("")),
            Some(place) => xml::resolve_references(self.part(place)?, text.attribute).ok(),
        }
    }

    /// The language of an item, as [`SidecarBuild::value`] gives a text.
    pub fn language(&self, item: &Item) -> Option<Cow<'_, str>> {
        let place = item.language?.value;
        xml::resolve_references(self.part(place)?, true).ok()
    }

    /// The address a prefix stands for in `scope`; `None` when it is free there. The empty prefix is
    /// the default namespace, which holds for elements only.
    pub fn address_of(&self, scope: Scope, prefix: &str) -> Option<&str> {
        for declared in self.declared_around(scope) {
            let found = declared
                .iter()
                .find(|(place, _)| self.part(*place) == Some(prefix));
            if let Some(&(_, address)) = found {
                return Some(self.address_number(address)).filter(|address| !address.is_empty());
            }
        }
        (prefix == "xml").then_some(XML)
    }

    /// A prefix that stands for the address in `scope`, the innermost first. The default namespace
    /// is never given, since it does not hold for attributes.
    pub fn prefix_of(&self, scope: Scope, address: &str) -> Option<&str> {
        self.declared_around(scope)
            .flatten()
            .find_map(|(place, number)| {
                let prefix = self.part(*place).filter(|prefix| !prefix.is_empty())?;
                // An element further in may use the prefix for something else.
                (self.address_number(*number) == address
                    && self.address_of(scope, prefix) == Some(address))
                .then_some(prefix)
            })
    }

    /// The numbers that the addresses in [`NAMESPACES`] have in this file.
    fn known_addresses(&self) -> HashMap<u32, &'static str> {
        self.addresses
            .iter()
            .zip(0..)
            .filter_map(|(address, number)| {
                NAMESPACES
                    .iter()
                    .find(|(_, known)| known == address)
                    .map(|(_, known)| (number, *known))
            })
            .collect()
    }

    /// The declarations of the innermost element that has some.
    fn declared_in(&self, scope: Scope) -> &[(Place, u32)] {
        self.declared_around(scope).next().unwrap_or_default()
    }

    fn address_number(&self, number: u32) -> &str {
        self.addresses
            .get(number as usize)
            .map_or("", String::as_str)
    }

    /// The declarations of the scope and of those around it, the innermost first.
    fn declared_around(&self, scope: Scope) -> impl Iterator<Item = &[(Place, u32)]> {
        let mut next = Some(scope.0);
        std::iter::from_fn(move || {
            let number = next?;
            let (parent, own) = self.scopes.get(number as usize)?;
            next = (*parent < number).then_some(*parent);
            self.declarations.get(own.start as usize..own.end as usize)
        })
    }
}
