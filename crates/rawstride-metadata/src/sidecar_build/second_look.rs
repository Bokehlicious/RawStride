//! The second look at a changed sidecar, the last step of `check`: another reading of the old file
//! and of the new one, so that one fault in the first reading does not pass both the writing and
//! the check (ADR 0032 §4 H2, Q-E15).
//!
//! Shared with the first reading are only the table of prefixes, the types that say what is asked
//! for, some constants, and `quick-xml`'s `Reader`, which cuts the text into pieces for both. The
//! rest is done again here, in another way, and must stay so: nothing from `xml`, `rdf`, `change`'s
//! or `values`' functions or `check_values` is called here, and no place they found is taken.
//!
//! Each file becomes one row of nodes, in the file's order, where an element knows the node after
//! its last one. Prefixes, comments between properties and white space are gone from the
//! comparisons where they mean nothing. Whatever cannot be read is a fault.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

use quick_xml::events::attributes::Attributes;
use quick_xml::events::{BytesRef, Event};
use quick_xml::{Reader, XmlVersion, escape};

use super::change::{Action, Change};
use super::check::CheckFault;
use super::values::{FieldValue, NewEntry, NewField, NewValue};
use super::{NAMESPACES, RDF, XML};

/// The address of the prefix `xmlns`. No prefix may be declared for it.
const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// Something is not as it should be, or cannot be read.
#[derive(Debug)]
struct Wrong;

type Result<T> = std::result::Result<T, Wrong>;

/// Reads the old file's text and the new file's bytes, and checks that the changes asked for were
/// made and nothing else.
pub(super) fn second_look(
    old: &str,
    new: &[u8],
    changes: &[Change<'_>],
) -> std::result::Result<(), CheckFault> {
    decode(new)
        .and_then(|new| look(old, &new, changes))
        .map_err(|Wrong| CheckFault::SecondReading)
}

fn look(old: &str, new: &str, changes: &[Change<'_>]) -> Result<()> {
    let mut names = Names::new()?;
    let old = &Document::read(old, &mut names)?;
    let new = &Document::read(new, &mut names)?;

    let mut asked = HashMap::with_capacity(changes.len());
    for change in changes {
        let name = names.asked(change.property)?;
        if asked.insert(name, change.action).is_some() {
            return Err(Wrong);
        }
    }
    let old_outline = Outline::of(old, &names, &asked)?;
    let mut new_outline = Outline::of(new, &names, &asked)?;
    if old_outline.descriptions == 0
        && asked
            .values()
            .any(|action| !matches!(action, Action::Remove))
    {
        new_outline.leave_out_added_description(new, &names)?;
    }
    if !old_outline.is_same(&new_outline, old, new)? {
        return Err(Wrong);
    }

    let mut reading = Reading {
        old,
        new,
        names,
        todo: Vec::new(),
    };
    for (name, action) in &asked {
        let found = new_outline.found.get(name);
        let before = old_outline.found.get(name).map(|found| found.spot);
        // Whatever is asked for, something in the old value may go.
        if let Some(before) = before {
            old.check_form(before, &reading.names)?;
        }
        match (action, found) {
            (Action::Remove, None) => {}
            (Action::Remove, Some(_)) | (_, None) => return Err(Wrong),
            // A language from outside would hold for the value.
            (_, Some(found)) if found.has_language => return Err(Wrong),
            (Action::Set(text), Some(found)) => reading.text(text, before, found.spot)?,
            (Action::SetValue(value), Some(found)) => {
                reading.check(Set {
                    value,
                    old: before,
                    new: found.spot,
                    at_top: true,
                })?;
            }
        }
    }
    Ok(())
}

/// The text of a file: UTF-8 with or without a byte order mark, or UTF-16 with one.
fn decode(bytes: &[u8]) -> Result<Cow<'_, str>> {
    let utf16 = |bytes: &[u8], unit: fn([u8; 2]) -> u16| {
        let (units, rest) = bytes.as_chunks::<2>();
        if !rest.is_empty() {
            return Err(Wrong);
        }
        char::decode_utf16(units.iter().copied().map(unit))
            .collect::<std::result::Result<String, _>>()
            .map(Cow::Owned)
            .map_err(|_| Wrong)
    };
    match bytes {
        [0xff, 0xfe, rest @ ..] => utf16(rest, u16::from_le_bytes),
        [0xfe, 0xff, rest @ ..] => utf16(rest, u16::from_be_bytes),
        [0xef, 0xbb, 0xbf, rest @ ..] | rest => std::str::from_utf8(rest)
            .map(Cow::Borrowed)
            .map_err(|_| Wrong),
    }
}

/// The `Char` of XML 1.0.
fn is_character(char: char) -> bool {
    matches!(char, '\t' | '\n' | '\r' | ' '..='\u{fffd}' | '\u{10000}'..)
}

/// White space as XML has it, and nothing else.
fn is_space(text: &str) -> bool {
    text.bytes()
        .all(|byte| matches!(byte, b' ' | b'\t' | b'\r' | b'\n'))
}

fn number(position: usize) -> Result<u32> {
    u32::try_from(position).map_err(|_| Wrong)
}

/// The number of a namespace's address and a local name together, the same in both files.
type Name = u32;

/// The names that mean something here.
#[derive(Clone, Copy)]
struct Known {
    rdf: Name,
    description: Name,
    about: Name,
    parse_type: Name,
    bag: Name,
    seq: Name,
    alt: Name,
    li: Name,
    language: Name,
}

/// Every address and every name in either file by its number, so that a long address is looked at
/// only where it is declared.
struct Names<'t> {
    /// Number 0 is empty: no namespace.
    addresses: HashMap<Cow<'t, str>, u32>,
    names: HashMap<(u32, &'t str), Name>,
    /// For each name whether its namespace is RDF's or that of `xml`.
    is_special: Vec<bool>,
    known: Known,
}

/// The numbers of the first addresses.
const NO_ADDRESS: u32 = 0;
const RDF_ADDRESS: u32 = 1;
const XML_ADDRESS: u32 = 2;
const XMLNS_ADDRESS: u32 = 3;

impl<'t> Names<'t> {
    fn new() -> Result<Self> {
        let mut names = Self {
            addresses: HashMap::from([
                (Cow::Borrowed(""), NO_ADDRESS),
                (Cow::Borrowed(RDF), RDF_ADDRESS),
                (Cow::Borrowed(XML), XML_ADDRESS),
                (Cow::Borrowed(XMLNS), XMLNS_ADDRESS),
            ]),
            names: HashMap::new(),
            is_special: Vec::new(),
            known: Known {
                rdf: 0,
                description: 0,
                about: 0,
                parse_type: 0,
                bag: 0,
                seq: 0,
                alt: 0,
                li: 0,
                language: 0,
            },
        };
        names.known = Known {
            rdf: names.name(RDF_ADDRESS, "RDF")?,
            description: names.name(RDF_ADDRESS, "Description")?,
            about: names.name(RDF_ADDRESS, "about")?,
            parse_type: names.name(RDF_ADDRESS, "parseType")?,
            bag: names.name(RDF_ADDRESS, "Bag")?,
            seq: names.name(RDF_ADDRESS, "Seq")?,
            alt: names.name(RDF_ADDRESS, "Alt")?,
            li: names.name(RDF_ADDRESS, "li")?,
            language: names.name(XML_ADDRESS, "lang")?,
        };
        Ok(names)
    }

    fn address(&mut self, address: Cow<'t, str>) -> Result<u32> {
        let next = number(self.addresses.len())?;
        Ok(*self.addresses.entry(address).or_insert(next))
    }

    fn name(&mut self, address: u32, local: &'t str) -> Result<Name> {
        let next = number(self.names.len())?;
        let name = *self.names.entry((address, local)).or_insert(next);
        if name == next {
            self.is_special
                .push(matches!(address, RDF_ADDRESS | XML_ADDRESS));
        }
        Ok(name)
    }

    /// A name as the property table writes it, for example `xmp:Rating`.
    fn asked(&mut self, name: &'t str) -> Result<Name> {
        let (prefix, local) = name.split_once(':').ok_or(Wrong)?;
        let (_, address) = NAMESPACES
            .iter()
            .find(|(known, _)| *known == prefix)
            .ok_or(Wrong)?;
        if local.is_empty() || local.contains(':') {
            return Err(Wrong);
        }
        let address = self.address(Cow::Borrowed(address))?;
        self.name(address, local)
    }

    /// Whether the name is one of RDF's own or of XML's own.
    fn is_special(&self, name: Name) -> bool {
        // A number that is not known cannot come up; it would be treated as a special name.
        self.is_special.get(name as usize).copied().unwrap_or(true)
    }
}

/// A part of a file.
enum Node<'t> {
    Element(Element),
    /// Text with its references, up to the next node of another kind.
    Text(Cow<'t, str>),
    CData(Cow<'t, str>),
    /// A comment, a processing instruction or the XML declaration, as it is written.
    Other(&'t str),
}

#[derive(Clone, Copy)]
struct Element {
    name: Name,
    /// Its attributes without the namespace declarations.
    first_attribute: u32,
    end_attribute: u32,
    /// The number of the node after the last one in it.
    next: u32,
}

struct Attribute<'t> {
    name: Name,
    value: Cow<'t, str>,
}

struct Document<'t> {
    nodes: Vec<Node<'t>>,
    attributes: Vec<Attribute<'t>>,
}

impl<'t> Document<'t> {
    fn read(text: &'t str, names: &mut Names<'t>) -> Result<Self> {
        // The library would pass over it. As a character it is text outside the outermost element.
        if text.starts_with('\u{feff}') {
            return Err(Wrong);
        }
        let mut document = Self {
            nodes: Vec::new(),
            attributes: Vec::new(),
        };
        let mut prefixes = Prefixes::new();
        // The elements that are open: their nodes, and how many prefixes were replaced before them.
        let mut open: Vec<(usize, usize)> = Vec::new();
        let mut in_text = false;
        let mut reader = Reader::from_str(text);
        let mut start = 0;
        loop {
            let event = reader.read_event().map_err(|_| Wrong)?;
            let end = usize::try_from(reader.buffer_position()).map_err(|_| Wrong)?;
            let written = text.get(start..end).ok_or(Wrong)?;
            start = end;
            let was_in_text = std::mem::replace(&mut in_text, false);
            match event {
                Event::Start(tag) => {
                    let inside = written
                        .strip_prefix('<')
                        .and_then(|tag| tag.strip_suffix('>'));
                    let replaced = prefixes.replaced.len();
                    let node = document.nodes.len();
                    let name_end = tag.name().as_ref().len();
                    document.element(inside.ok_or(Wrong)?, name_end, &mut prefixes, names)?;
                    open.push((node, replaced));
                }
                Event::Empty(tag) => {
                    let inside = written
                        .strip_prefix('<')
                        .and_then(|tag| tag.strip_suffix("/>"));
                    let replaced = prefixes.replaced.len();
                    let name_end = tag.name().as_ref().len();
                    document.element(inside.ok_or(Wrong)?, name_end, &mut prefixes, names)?;
                    prefixes.leave(replaced);
                }
                Event::End(_) => {
                    let (node, replaced) = open.pop().ok_or(Wrong)?;
                    prefixes.leave(replaced);
                    let next = number(document.nodes.len())?;
                    match document.nodes.get_mut(node) {
                        Some(Node::Element(element)) => element.next = next,
                        _ => return Err(Wrong),
                    }
                }
                Event::Text(text) => {
                    let text = text.xml10_content().map_err(|_| Wrong)?;
                    in_text = document.text(text, was_in_text)?;
                }
                Event::GeneralRef(reference) => {
                    in_text = document.text(resolved(&reference)?, was_in_text)?;
                }
                Event::CData(text) => {
                    let text = text.xml10_content().map_err(|_| Wrong)?;
                    if !text.chars().all(is_character) {
                        return Err(Wrong);
                    }
                    document.nodes.push(Node::CData(text));
                }
                Event::Comment(_) | Event::PI(_) | Event::Decl(_) => {
                    document.nodes.push(Node::Other(written));
                }
                Event::DocType(_) => return Err(Wrong),
                Event::Eof => break,
            }
        }
        if !open.is_empty() {
            return Err(Wrong);
        }
        Ok(document)
    }

    /// Adds text to the text just before it (`goes_on`), or as a node of its own. Says whether the
    /// last node is a text that can go on.
    fn text(&mut self, text: Cow<'t, str>, goes_on: bool) -> Result<bool> {
        if !text.chars().all(is_character) {
            return Err(Wrong);
        }
        if text.is_empty() {
            return Ok(goes_on);
        }
        match self.nodes.last_mut() {
            Some(Node::Text(before)) if goes_on => before.to_mut().push_str(&text),
            _ => self.nodes.push(Node::Text(text)),
        }
        Ok(true)
    }

    /// Adds an element. `tag` is what stands between `<` and `>` or `/>`.
    fn element(
        &mut self,
        tag: &'t str,
        name_end: usize,
        prefixes: &mut Prefixes<'t>,
        names: &mut Names<'t>,
    ) -> Result<()> {
        let name = tag.get(..name_end).ok_or(Wrong)?;
        let mut others = Vec::new();
        for attribute in Attributes::new(tag, name_end) {
            let attribute = attribute.map_err(|_| Wrong)?;
            if attribute.value.contains(&b'<') {
                return Err(Wrong);
            }
            let value = attribute
                .normalized_value(XmlVersion::Explicit1_0)
                .map_err(|_| Wrong)?;
            if !value.chars().all(is_character) {
                return Err(Wrong);
            }
            let key = std::str::from_utf8(attribute.key.into_inner()).map_err(|_| Wrong)?;
            match split(key)? {
                (None, "xmlns") => prefixes.declare("", names.address(value)?)?,
                (Some("xmlns"), prefix) => prefixes.declare(prefix, names.address(value)?)?,
                (prefix, local) => others.push((prefix, local, value)),
            }
        }
        // The declarations hold for the element itself, wherever they stand in the tag.
        let (prefix, local) = split(name)?;
        let address = prefixes.address(prefix.unwrap_or_default())?;
        let name = names.name(address, local)?;
        let first = self.attributes.len();
        for (prefix, local, value) in others {
            // The default namespace does not hold for attributes.
            let address = prefix.map_or(Ok(NO_ADDRESS), |prefix| prefixes.address(prefix))?;
            let name = names.name(address, local)?;
            self.attributes.push(Attribute { name, value });
        }
        let own = self.attributes.get(first..).ok_or(Wrong)?;
        if own.len() > 1 {
            let mut seen: Vec<Name> = own.iter().map(|attribute| attribute.name).collect();
            seen.sort_unstable();
            seen.dedup();
            if seen.len() != own.len() {
                return Err(Wrong);
            }
        }
        let next = self.nodes.len().checked_add(1).ok_or(Wrong)?;
        self.nodes.push(Node::Element(Element {
            name,
            first_attribute: number(first)?,
            end_attribute: number(self.attributes.len())?,
            next: number(next)?,
        }));
        Ok(())
    }
}

/// The prefix and the local name of a name as it is written.
fn split(name: &str) -> Result<(Option<&str>, &str)> {
    let (local, prefix) = quick_xml::name::QName(name.as_bytes()).decompose();
    let text = |part| std::str::from_utf8(part).map_err(|_| Wrong);
    let local = text(local.into_inner())?;
    let prefix = prefix.map(|prefix| text(prefix.into_inner())).transpose()?;
    if local.is_empty() || local.contains(':') || prefix == Some("") {
        return Err(Wrong);
    }
    Ok((prefix, local))
}

/// The character a reference in a text stands for.
fn resolved(reference: &BytesRef<'_>) -> Result<Cow<'static, str>> {
    if let Some(char) = reference.resolve_char_ref().map_err(|_| Wrong)? {
        return Ok(Cow::Owned(char.to_string()));
    }
    let name = std::str::from_utf8(reference).map_err(|_| Wrong)?;
    escape::resolve_xml_entity(name)
        .map(Cow::Borrowed)
        .ok_or(Wrong)
}

/// The addresses the prefixes stand for where the reading is.
struct Prefixes<'t> {
    /// The default namespace has the empty prefix.
    current: HashMap<&'t str, u32>,
    /// What each declaration replaced, to be put back at the end of its element.
    replaced: Vec<(&'t str, Option<u32>)>,
}

impl<'t> Prefixes<'t> {
    fn new() -> Self {
        Self {
            current: HashMap::from([("", NO_ADDRESS), ("xml", XML_ADDRESS)]),
            replaced: Vec::new(),
        }
    }

    fn declare(&mut self, prefix: &'t str, address: u32) -> Result<()> {
        let is_allowed = match address {
            // Only the default namespace can be taken back.
            NO_ADDRESS => prefix.is_empty(),
            XML_ADDRESS => prefix == "xml",
            XMLNS_ADDRESS => false,
            _ => !matches!(prefix, "xml" | "xmlns"),
        };
        if !is_allowed {
            return Err(Wrong);
        }
        let before = self.current.insert(prefix, address);
        self.replaced.push((prefix, before));
        Ok(())
    }

    /// Puts back what was replaced since then.
    fn leave(&mut self, replaced: usize) {
        while self.replaced.len() > replaced {
            match self.replaced.pop() {
                Some((prefix, Some(address))) => self.current.insert(prefix, address),
                Some((prefix, None)) => self.current.remove(prefix),
                None => None,
            };
        }
    }

    fn address(&self, prefix: &str) -> Result<u32> {
        self.current.get(prefix).copied().ok_or(Wrong)
    }
}

/// Where a property or a field stands: the number of its node or of its attribute.
#[derive(Clone, Copy)]
enum Spot {
    Element(u32),
    Attribute(u32),
}

impl<'t> Document<'t> {
    fn node(&self, node: u32) -> Result<&Node<'t>> {
        self.nodes.get(node as usize).ok_or(Wrong)
    }

    fn element_at(&self, node: u32) -> Result<Element> {
        match self.node(node)? {
            Node::Element(element) => Ok(*element),
            _ => Err(Wrong),
        }
    }

    fn attribute(&self, attribute: u32) -> Result<&Attribute<'t>> {
        self.attributes.get(attribute as usize).ok_or(Wrong)
    }

    fn attributes_of(&self, element: Element) -> Result<&[Attribute<'t>]> {
        self.attributes
            .get(element.first_attribute as usize..element.end_attribute as usize)
            .ok_or(Wrong)
    }

    /// The nodes from one number up to another, without those inside an element among them.
    fn nodes_in(&self, nodes: Range<u32>) -> impl Iterator<Item = (u32, &Node<'t>)> {
        let mut next = nodes.start;
        std::iter::from_fn(move || {
            if next >= nodes.end {
                return None;
            }
            let number = next;
            let node = self.nodes.get(number as usize)?;
            next = match node {
                Node::Element(element) => element.next,
                _ => number.saturating_add(1),
            };
            Some((number, node))
        })
    }

    /// The nodes directly in the element with this number.
    fn inside(&self, node: u32) -> Result<impl Iterator<Item = (u32, &Node<'t>)>> {
        let element = self.element_at(node)?;
        Ok(self.nodes_in(node.saturating_add(1)..element.next))
    }

    /// The elements directly in an element that has nothing else in it but white space.
    fn elements_in(&self, node: u32) -> Result<Vec<u32>> {
        let mut elements = Vec::new();
        for (number, node) in self.inside(node)? {
            match node {
                Node::Element(_) => elements.push(number),
                Node::Text(text) if is_space(text) => {}
                _ => return Err(Wrong),
            }
        }
        Ok(elements)
    }

    /// The text of an attribute, or of an element that has nothing but it.
    fn text_at(&self, spot: Spot) -> Result<&str> {
        match spot {
            Spot::Attribute(attribute) => Ok(&self.attribute(attribute)?.value),
            Spot::Element(node) => {
                self.without_attributes(node)?;
                self.text_in(node)
            }
        }
    }

    fn text_in(&self, node: u32) -> Result<&str> {
        let mut nodes = self.inside(node)?;
        match (nodes.next(), nodes.next()) {
            (None, _) => Ok(""),
            (Some((_, Node::Text(text))), None) => Ok(text),
            _ => Err(Wrong),
        }
    }

    fn without_attributes(&self, node: u32) -> Result<Element> {
        let element = self.element_at(node)?;
        if self.attributes_of(element)?.is_empty() {
            Ok(element)
        } else {
            Err(Wrong)
        }
    }

    /// The one element in an element without attributes: its number, and itself.
    fn only_element(&self, node: u32) -> Result<(u32, Element)> {
        self.without_attributes(node)?;
        match self.elements_in(node)?.as_slice() {
            [only] => Ok((*only, self.element_at(*only)?)),
            _ => Err(Wrong),
        }
    }

    /// The kind of the list that is the value there, and its `rdf:li`.
    fn list_at(&self, spot: Spot, names: &Names<'_>) -> Result<(Name, Vec<u32>)> {
        let Spot::Element(node) = spot else {
            return Err(Wrong);
        };
        let (list, element) = self.only_element(node)?;
        self.without_attributes(list)?;
        if ![names.known.bag, names.known.seq, names.known.alt].contains(&element.name) {
            return Err(Wrong);
        }
        let items = self.elements_in(list)?;
        for item in &items {
            if self.element_at(*item)?.name != names.known.li {
                return Err(Wrong);
            }
        }
        Ok((element.name, items))
    }

    /// The languages that are the value there, as written, with their texts.
    fn languages_at(&self, spot: Spot, names: &Names<'_>) -> Result<Vec<(&str, &str)>> {
        let (kind, items) = self.list_at(spot, names)?;
        if kind != names.known.alt {
            return Err(Wrong);
        }
        items
            .into_iter()
            .map(|item| match self.attributes_of(self.element_at(item)?)? {
                [language] if language.name == names.known.language => {
                    Ok((language.value.as_ref(), self.text_in(item)?))
                }
                _ => Err(Wrong),
            })
            .collect()
    }

    /// Checks that the value there is a text, a list or a structure, and so all the way in: no
    /// comment, CDATA or anything else that would go unseen with it.
    fn check_form(&self, spot: Spot, names: &Names<'_>) -> Result<()> {
        // What is still to be checked, and whether it is in an `rdf:Alt`.
        let mut todo = vec![(spot, false)];
        while let Some((spot, in_alt)) = todo.pop() {
            let Spot::Element(node) = spot else {
                continue;
            };
            if self.text_at(spot).is_ok() {
                continue;
            }
            if let [language] = self.attributes_of(self.element_at(node)?)?
                && language.name == names.known.language
            {
                if !in_alt || language.value.is_empty() {
                    return Err(Wrong);
                }
                self.text_in(node)?;
            } else if let Ok((kind, items)) = self.list_at(spot, names) {
                let in_alt = kind == names.known.alt;
                todo.extend(items.into_iter().map(|item| (Spot::Element(item), in_alt)));
            } else {
                let fields = self.fields_at(spot, names)?;
                todo.extend(fields.into_values().map(|field| (field, false)));
            }
        }
        Ok(())
    }

    /// The fields of the structure that is the value there.
    fn fields_at(&self, spot: Spot, names: &Names<'_>) -> Result<HashMap<Name, Spot>> {
        let Spot::Element(node) = spot else {
            return Err(Wrong);
        };
        let element = self.element_at(node)?;
        let attributes = self.attributes_of(element)?;
        // The element that has the fields as its attributes, and the one that has them in it.
        let (with_attributes, with_elements) = match attributes {
            [] => {
                let (nested, description) = self.only_element(node)?;
                if description.name != names.known.description {
                    return Err(Wrong);
                }
                (Some(description), Some(nested))
            }
            [only] if only.name == names.known.parse_type => {
                if only.value != "Resource" {
                    return Err(Wrong);
                }
                (None, Some(node))
            }
            _ => {
                if self.inside(node)?.next().is_some() {
                    return Err(Wrong);
                }
                (Some(element), None)
            }
        };
        let mut fields = HashMap::new();
        if let Some(element) = with_attributes {
            for number in element.first_attribute..element.end_attribute {
                let attribute = self.attribute(number)?;
                if names.is_special(attribute.name)
                    || fields
                        .insert(attribute.name, Spot::Attribute(number))
                        .is_some()
                {
                    return Err(Wrong);
                }
            }
        }
        if let Some(node) = with_elements {
            for number in self.elements_in(node)? {
                let name = self.element_at(number)?.name;
                // For example `rdf:value`, which makes the others something else than fields.
                if names.is_special(name) || fields.insert(name, Spot::Element(number)).is_some() {
                    return Err(Wrong);
                }
            }
        }
        Ok(fields)
    }
}

fn is_same_attribute(old: &Attribute<'_>, new: &Attribute<'_>) -> bool {
    old.name == new.name && old.value == new.value
}

/// Whether two elements mean the same all the way in, their comments and processing instructions
/// too.
fn is_same_element(
    old: &Document<'_>,
    old_node: u32,
    new: &Document<'_>,
    new_node: u32,
) -> Result<bool> {
    let nodes = |document: &Document<'_>, node: u32| -> Result<Range<usize>> {
        Ok(node as usize..document.element_at(node)?.next as usize)
    };
    let old_nodes = old.nodes.get(nodes(old, old_node)?).ok_or(Wrong)?;
    let new_nodes = new.nodes.get(nodes(new, new_node)?).ok_or(Wrong)?;
    if old_nodes.len() != new_nodes.len() {
        return Ok(false);
    }
    for (old_part, new_part) in old_nodes.iter().zip(new_nodes) {
        let is_same = match (old_part, new_part) {
            (Node::Element(old_part), Node::Element(new_part)) => {
                let (old_own, new_own) =
                    (old.attributes_of(*old_part)?, new.attributes_of(*new_part)?);
                old_part.name == new_part.name
                    // They end at the same place in both.
                    && old_part.next.checked_sub(old_node) == new_part.next.checked_sub(new_node)
                    && old_own.len() == new_own.len()
                    && old_own
                        .iter()
                        .zip(new_own)
                        .all(|(old, new)| is_same_attribute(old, new))
            }
            (Node::Text(old), Node::Text(new)) | (Node::CData(old), Node::CData(new)) => old == new,
            (Node::Other(old), Node::Other(new)) => old == new,
            _ => false,
        };
        if !is_same {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether a property or a field means the same, written in the same form.
fn is_same_spot(
    old: &Document<'_>,
    old_spot: Spot,
    new: &Document<'_>,
    new_spot: Spot,
) -> Result<bool> {
    match (old_spot, new_spot) {
        (Spot::Element(old_node), Spot::Element(new_node)) => {
            is_same_element(old, old_node, new, new_node)
        }
        (Spot::Attribute(old_number), Spot::Attribute(new_number)) => Ok(is_same_attribute(
            old.attribute(old_number)?,
            new.attribute(new_number)?,
        )),
        _ => Ok(false),
    }
}

/// What must be the same in both files: the frame and every property that no change is asked for.
#[derive(Clone, Copy)]
enum Item {
    /// The start of the outermost element, of `rdf:RDF` or of an `rdf:Description` in it.
    Start(Name),
    End,
    /// An attribute of one of those.
    Attribute(u32),
    /// Another element in one of those, with everything in it.
    Element(u32),
    /// A comment, a processing instruction or the XML declaration.
    Other(u32),
}

/// A property that a change is asked for.
struct Found {
    spot: Spot,
    /// Whether an `xml:lang` around it holds for it.
    has_language: bool,
}

struct Outline<'a> {
    asked: &'a HashMap<Name, Action<'a>>,
    /// In the file's order.
    items: Vec<Item>,
    found: HashMap<Name, Found>,
    descriptions: usize,
    /// The last description's place in `items`.
    last_description: Range<usize>,
}

impl<'a> Outline<'a> {
    fn of(
        document: &Document<'_>,
        names: &Names<'_>,
        asked: &'a HashMap<Name, Action<'a>>,
    ) -> Result<Self> {
        let mut outline = Self {
            asked,
            items: Vec::new(),
            found: HashMap::new(),
            descriptions: 0,
            last_description: 0..0,
        };
        let end = number(document.nodes.len())?;
        let mut outermost = None;
        for (number, node) in document.nodes_in(0..end) {
            if let Some(element) = outline.between(number, node)? {
                if outermost.replace(element).is_some() {
                    return Err(Wrong);
                }
                outline.outermost(document, names, number)?;
            }
        }
        if outermost.is_none() {
            return Err(Wrong);
        }
        Ok(outline)
    }

    /// Notes what stands between the elements of the frame. An element is given back.
    fn between(&mut self, number: u32, node: &Node<'_>) -> Result<Option<Element>> {
        match node {
            Node::Element(element) => return Ok(Some(*element)),
            Node::Text(text) if is_space(text) => {}
            Node::Other(_) => self.items.push(Item::Other(number)),
            Node::Text(_) | Node::CData(_) => return Err(Wrong),
        }
        Ok(None)
    }

    /// Notes the start of an element of the frame, and says whether a language holds in it.
    fn start(
        &mut self,
        document: &Document<'_>,
        names: &Names<'_>,
        element: Element,
        has_language: bool,
    ) -> Result<bool> {
        self.items.push(Item::Start(element.name));
        // An empty one takes back the one around it.
        let own = document
            .attributes_of(element)?
            .iter()
            .find(|attribute| attribute.name == names.known.language);
        Ok(own.map_or(has_language, |own| !own.value.is_empty()))
    }

    fn outermost(&mut self, document: &Document<'_>, names: &Names<'_>, node: u32) -> Result<()> {
        let element = document.element_at(node)?;
        if element.name == names.known.rdf {
            return self.rdf(document, names, node, false);
        }
        let has_language = self.start(document, names, element, false)?;
        self.attributes(element.first_attribute..element.end_attribute);
        let mut has_rdf = false;
        for (number, node) in document.inside(node)? {
            match self.between(number, node)? {
                Some(element) if element.name == names.known.rdf => {
                    if std::mem::replace(&mut has_rdf, true) {
                        return Err(Wrong);
                    }
                    self.rdf(document, names, number, has_language)?;
                }
                Some(_) => self.items.push(Item::Element(number)),
                None => {}
            }
        }
        self.items.push(Item::End);
        if has_rdf { Ok(()) } else { Err(Wrong) }
    }

    fn attributes(&mut self, attributes: Range<u32>) {
        self.items.extend(attributes.map(Item::Attribute));
    }

    fn rdf(
        &mut self,
        document: &Document<'_>,
        names: &Names<'_>,
        node: u32,
        has_language: bool,
    ) -> Result<()> {
        let element = document.element_at(node)?;
        let has_language = self.start(document, names, element, has_language)?;
        self.attributes(element.first_attribute..element.end_attribute);
        for (number, node) in document.inside(node)? {
            match self.between(number, node)? {
                Some(element) if element.name == names.known.description => {
                    let start = self.items.len();
                    self.description(document, names, number, has_language)?;
                    self.descriptions = self.descriptions.saturating_add(1);
                    self.last_description = start..self.items.len();
                }
                Some(_) => self.items.push(Item::Element(number)),
                None => {}
            }
        }
        self.items.push(Item::End);
        Ok(())
    }

    fn description(
        &mut self,
        document: &Document<'_>,
        names: &Names<'_>,
        node: u32,
        has_language: bool,
    ) -> Result<()> {
        let element = document.element_at(node)?;
        let has_language = self.start(document, names, element, has_language)?;
        for number in element.first_attribute..element.end_attribute {
            let attribute = document.attribute(number)?;
            // RDF's own and XML's own are never asked for: `NAMESPACES` does not have them.
            if self.asked.contains_key(&attribute.name) {
                self.find(attribute.name, Spot::Attribute(number), has_language)?;
            } else {
                self.items.push(Item::Attribute(number));
            }
        }
        for (number, node) in document.inside(node)? {
            if let Some(element) = self.between(number, node)? {
                if self.asked.contains_key(&element.name) {
                    self.find(element.name, Spot::Element(number), has_language)?;
                } else {
                    self.items.push(Item::Element(number));
                }
            }
        }
        self.items.push(Item::End);
        Ok(())
    }

    /// Notes a property a change is asked for. One that is there twice is a fault.
    fn find(&mut self, name: Name, spot: Spot, has_language: bool) -> Result<()> {
        let found = Found { spot, has_language };
        match self.found.insert(name, found) {
            None => Ok(()),
            Some(_) => Err(Wrong),
        }
    }

    /// Takes away the one `rdf:Description`, which the old file did not have, if it has an empty
    /// `rdf:about` and nothing else beside the properties asked for. Any other one stays, and is
    /// then something the old file does not have.
    fn leave_out_added_description(
        &mut self,
        document: &Document<'_>,
        names: &Names<'_>,
    ) -> Result<()> {
        if self.descriptions != 1 {
            return Ok(());
        }
        let own = self.items.get(self.last_description.clone()).ok_or(Wrong)?;
        if let [Item::Start(_), Item::Attribute(about), Item::End] = own {
            let about = document.attribute(*about)?;
            if about.name == names.known.about && about.value.is_empty() {
                self.items.drain(self.last_description.clone());
            }
        }
        Ok(())
    }

    fn is_same(&self, other: &Self, old: &Document<'_>, new: &Document<'_>) -> Result<bool> {
        if self.items.len() != other.items.len() {
            return Ok(false);
        }
        for pair in self.items.iter().zip(&other.items) {
            let is_same = match pair {
                (Item::Start(old), Item::Start(new)) => old == new,
                (Item::End, Item::End) => true,
                (Item::Attribute(old_number), Item::Attribute(new_number)) => {
                    is_same_attribute(old.attribute(*old_number)?, new.attribute(*new_number)?)
                }
                (Item::Element(old_node), Item::Element(new_node)) => {
                    is_same_element(old, *old_node, new, *new_node)?
                }
                (Item::Other(old_node), Item::Other(new_node)) => {
                    match (old.node(*old_node)?, new.node(*new_node)?) {
                        (Node::Other(old), Node::Other(new)) => old == new,
                        _ => false,
                    }
                }
                _ => false,
            };
            if !is_same {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

fn check_text(new: &Document<'_>, spot: Spot, text: &str) -> Result<()> {
    if new.text_at(spot)? == text {
        Ok(())
    } else {
        Err(Wrong)
    }
}

/// A value that was set, and where it stands in both files.
struct Set<'a> {
    value: &'a NewValue,
    old: Option<Spot>,
    new: Spot,
    /// Whether it is a property's own value, not one of a field.
    at_top: bool,
}

struct Reading<'a, 't> {
    old: &'a Document<'t>,
    new: &'a Document<'t>,
    names: Names<'t>,
    /// The values further in that are still to be checked. No call goes deeper for them.
    todo: Vec<Set<'t>>,
}

impl<'t> Reading<'_, 't> {
    fn check(&mut self, set: Set<'t>) -> Result<()> {
        self.todo.push(set);
        while let Some(set) = self.todo.pop() {
            match set.value {
                NewValue::Text(text) => self.text(text, set.old, set.new)?,
                NewValue::List(texts) => self.list(texts, &set)?,
                NewValue::Languages(texts) => self.languages(texts, &set)?,
                NewValue::Structure(fields) => self.structure(fields, set.old, set.new)?,
                NewValue::Structures(entries) => self.structures(entries, &set)?,
            }
        }
        Ok(())
    }

    /// A text goes only where nothing was or where a text was.
    fn text(&self, text: &str, old: Option<Spot>, new: Spot) -> Result<()> {
        if let Some(old) = old {
            self.old.text_at(old)?;
        }
        check_text(self.new, new, text)
    }

    /// The items of the new `rdf:Bag` or `rdf:Seq` and those of the old one, which is of the same
    /// kind.
    fn lists(&self, set: &Set<'_>) -> Result<(Vec<u32>, Option<Vec<u32>>)> {
        let (kind, items) = self.new.list_at(set.new, &self.names)?;
        if kind == self.names.known.alt {
            return Err(Wrong);
        }
        let old_items = match set.old {
            None => None,
            Some(spot) => match self.old.list_at(spot, &self.names)? {
                (old_kind, items) if old_kind == kind => Some(items),
                _ => return Err(Wrong),
            },
        };
        Ok((items, old_items))
    }

    fn list(&self, texts: &[String], set: &Set<'_>) -> Result<()> {
        let (items, old_items) = self.lists(set)?;
        if items.len() != texts.len() {
            return Err(Wrong);
        }
        for item in old_items.unwrap_or_default() {
            self.old.text_at(Spot::Element(item))?;
        }
        for (item, text) in items.iter().zip(texts) {
            check_text(self.new, Spot::Element(*item), text)?;
        }
        Ok(())
    }

    fn languages(&self, texts: &[(String, String)], set: &Set<'_>) -> Result<()> {
        let mut given = HashMap::with_capacity(texts.len());
        for (language, text) in texts {
            if given
                .insert(language.to_ascii_lowercase(), text.as_str())
                .is_some()
            {
                return Err(Wrong);
            }
        }
        // Those that were not given, in the file's order.
        let mut others = Vec::new();
        for (language, text) in self.new.languages_at(set.new, &self.names)? {
            // Taken out, so that a second one is not a given one any more.
            match given.remove(&language.to_ascii_lowercase()) {
                Some(given) if given == text => {}
                Some(_) => return Err(Wrong),
                None => others.push((language, text)),
            }
        }
        if !given.is_empty() {
            return Err(Wrong);
        }
        let mut stay = match set.old {
            Some(spot) => self.old.languages_at(spot, &self.names)?,
            None => Vec::new(),
        };
        if !set.at_top {
            stay.clear();
        }
        let given: HashSet<_> = texts
            .iter()
            .map(|(language, _)| language.to_ascii_lowercase())
            .collect();
        stay.retain(|(language, _)| !given.contains(&language.to_ascii_lowercase()));
        if others == stay { Ok(()) } else { Err(Wrong) }
    }

    fn structure(&mut self, given: &'t [NewField], old: Option<Spot>, new: Spot) -> Result<()> {
        let mut fields = self.new.fields_at(new, &self.names)?;
        let old_fields = match old {
            Some(spot) => self.old.fields_at(spot, &self.names)?,
            None => HashMap::new(),
        };
        for field in given {
            let name = self.names.asked(&field.name)?;
            // Taken out, so that a field given twice is a fault.
            let spot = fields.remove(&name).ok_or(Wrong)?;
            let old_spot = old_fields.get(&name).copied();
            match &field.value {
                FieldValue::Set(value) => self.todo.push(Set {
                    value,
                    old: old_spot,
                    new: spot,
                    at_top: false,
                }),
                FieldValue::Kept => self.is_as_before(old_spot, spot)?,
            }
        }
        // One that was not given is unknown to RawStride, and is as it was. Whether one of them is a
        // known one that should have gone is left to the first check, which has the table.
        for (name, spot) in fields {
            self.is_as_before(old_fields.get(&name).copied(), spot)?;
        }
        Ok(())
    }

    fn is_as_before(&self, old: Option<Spot>, new: Spot) -> Result<()> {
        if is_same_spot(self.old, old.ok_or(Wrong)?, self.new, new)? {
            Ok(())
        } else {
            Err(Wrong)
        }
    }

    fn structures(&mut self, entries: &'t [NewEntry], set: &Set<'_>) -> Result<()> {
        let (items, old_items) = self.lists(set)?;
        if items.len() != entries.len() {
            return Err(Wrong);
        }
        let mut used = HashSet::new();
        for (item, entry) in items.iter().zip(entries) {
            let old = match entry.from {
                None => None,
                Some(from) => {
                    if !used.insert(from) {
                        return Err(Wrong);
                    }
                    let old_item = old_items.as_ref().and_then(|items| items.get(from));
                    Some(Spot::Element(*old_item.ok_or(Wrong)?))
                }
            };
            self.structure(&entry.fields, old, Spot::Element(*item))?;
        }
        Ok(())
    }
}
