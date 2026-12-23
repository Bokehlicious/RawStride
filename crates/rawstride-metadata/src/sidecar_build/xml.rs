//! The strict reading of a sidecar's XML: every element, attribute and namespace with its place.
//!
//! `quick-xml` only cuts the text into pieces here. What it accepts though XML does not is checked
//! in this file, and it does not give the places of attributes, so they are found here too. Every
//! step is made once per piece, so the work follows the size of the text.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};

use quick_xml::Reader;
use quick_xml::events::Event;

use super::{Encoding, MAX_ATTRIBUTES, MAX_LEVELS, Place, RDF, Refusal, X, XML, XmlFault};

/// The number of a namespace's address in [`Document::addresses`]. Names are compared by it, so a
/// long address is read once per declaration and not once per name.
pub(super) type Address = u32;

/// No namespace.
pub(super) const NONE: Address = 0;
pub(super) const XML_ID: Address = 1;
const XMLNS_ID: Address = 2;
pub(super) const RDF_ID: Address = 3;
pub(super) const X_ID: Address = 4;

const XMLNS: &str = "http://www.w3.org/2000/xmlns/";

/// How many names are compared with each other before a set is made for them.
pub(super) const FEW: usize = 8;

/// What stands directly in an element, besides elements and white space.
#[derive(Clone, Copy, Default)]
pub(super) struct Contents {
    pub text: bool,
    pub cdata: bool,
    pub comment: bool,
    pub instruction: bool,
}

pub(super) struct Element {
    /// The name with its prefix.
    pub name: Place,
    /// Where the name without its prefix begins.
    pub local: u32,
    pub namespace: Address,
    pub start: u32,
    pub tag_end: u32,
    /// Where the end tag begins; equal to `end` when the element closes itself.
    pub end_tag: u32,
    pub end: u32,
    pub scope: u32,
    pub first_attribute: u32,
    pub end_attribute: u32,
    /// The element after this one and everything in it, in [`Document::elements`].
    pub next: u32,
    pub contents: Contents,
    /// Whether it has an attribute of XML itself, such as `xml:lang`.
    pub has_xml_attributes: bool,
}

pub(super) struct Attribute {
    /// Where the white space before the name begins.
    pub space: u32,
    pub name: Place,
    pub local: u32,
    pub namespace: Address,
    /// Between the quotes.
    pub value: Place,
}

/// One element's own namespace declarations.
pub(super) struct Scope {
    /// Zero for the outermost, which is its own parent.
    pub parent: u32,
    pub first: u32,
    pub end: u32,
}

pub(super) struct Declaration {
    /// Empty for the default namespace.
    pub prefix: Place,
    /// [`NONE`] when the default namespace is taken away.
    pub address: Address,
}

/// Where an `xpacket` line stands, seen from the outermost element.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum PacketPlace {
    Before,
    Inside,
    After,
}

/// A well-formed document. The elements are in the order of their start tags, so everything in an
/// element follows it.
pub(super) struct Document<'a> {
    pub text: &'a str,
    pub elements: Vec<Element>,
    pub attributes: Vec<Attribute>,
    pub scopes: Vec<Scope>,
    pub declarations: Vec<Declaration>,
    pub addresses: Vec<String>,
    /// The `xpacket` lines: what follows the target, and where the line stands.
    pub packets: Vec<(Place, PacketPlace)>,
}

impl<'a> Document<'a> {
    pub fn part(&self, place: Place) -> &'a str {
        self.text.get(place.range()).unwrap_or_default()
    }

    pub fn local_name(&self, name: Place, local: u32) -> &'a str {
        self.part(Place {
            start: local,
            end: name.end,
        })
    }

    pub fn attributes_of(&self, element: &Element) -> &[Attribute] {
        self.attributes
            .get(element.first_attribute as usize..element.end_attribute as usize)
            .unwrap_or_default()
    }

    /// The elements directly in the element with number `parent`.
    pub fn children(&self, parent: usize) -> impl Iterator<Item = (usize, &Element)> {
        let end = self
            .elements
            .get(parent)
            .map_or(0, |element| element.next as usize);
        let mut next = parent + 1;
        std::iter::from_fn(move || {
            let number = next;
            let element = self.elements.get(number).filter(|_| number < end)?;
            next = element.next as usize;
            Some((number, element))
        })
    }
}

/// The text is under four times 64,000,000 bytes, so every place in it fits.
pub(super) fn at(position: usize) -> u32 {
    u32::try_from(position).unwrap_or(u32::MAX)
}

fn fault(fault: XmlFault) -> Refusal {
    Refusal::NotWellFormed(fault)
}

const SYNTAX: Refusal = Refusal::NotWellFormed(XmlFault::Syntax);

pub(super) fn read(text: &str, encoding: Encoding) -> Result<Document<'_>, Refusal> {
    if !text.chars().all(is_allowed) {
        return Err(fault(XmlFault::ForbiddenCharacter));
    }
    // A second byte order mark. The library drops it without counting it.
    if text.starts_with('\u{feff}') {
        return Err(fault(XmlFault::TextOutsideRoot));
    }
    let mut reading = Reading::new(text, encoding);
    let mut reader = Reader::from_str(text);
    let mut start = 0;
    loop {
        let event = reader.read_event().map_err(|_| SYNTAX)?;
        let end = usize::try_from(reader.buffer_position()).map_err(|_| SYNTAX)?;
        let raw = text.get(start..end).ok_or(SYNTAX)?;
        match event {
            Event::Start(_) => reading.start(start, end, false)?,
            Event::Empty(_) => {
                reading.start(start, end, true)?;
                reading.end(end, end)?;
            }
            Event::End(_) => reading.end(start, end)?,
            Event::Text(_) => reading.text(raw)?,
            Event::GeneralRef(_) => {
                check_references(raw)?;
                reading.contents(XmlFault::TextOutsideRoot)?.text = true;
            }
            Event::CData(_) => reading.contents(XmlFault::TextOutsideRoot)?.cdata = true,
            Event::Comment(_) => reading.comment(raw)?,
            Event::PI(_) => reading.instruction(start, raw)?,
            Event::Decl(_) => reading.declaration(start, raw)?,
            Event::DocType(_) => return Err(Refusal::DocumentType),
            Event::Eof => break,
        }
        start = end;
    }
    if !reading.open.is_empty() {
        return Err(fault(XmlFault::OpenElement));
    }
    if reading.document.elements.is_empty() {
        return Err(fault(XmlFault::NoRoot));
    }
    Ok(reading.document)
}

struct Reading<'a> {
    document: Document<'a>,
    encoding: Encoding,
    /// The numbers of the open elements, the outermost first.
    open: Vec<usize>,
    /// What each prefix stands for now, the innermost declaration last.
    prefixes: HashMap<&'a str, Vec<Address>>,
    numbers: HashMap<String, Address>,
}

impl<'a> Reading<'a> {
    fn new(text: &'a str, encoding: Encoding) -> Self {
        // In the order of the constants above.
        let addresses = ["", XML, XMLNS, RDF, X].map(str::to_owned);
        Self {
            numbers: addresses.iter().cloned().zip(NONE..).collect(),
            document: Document {
                text,
                elements: Vec::new(),
                attributes: Vec::new(),
                scopes: vec![Scope {
                    parent: 0,
                    first: 0,
                    end: 0,
                }],
                declarations: Vec::new(),
                addresses: addresses.into(),
                packets: Vec::new(),
            },
            encoding,
            open: Vec::new(),
            prefixes: HashMap::new(),
        }
    }

    /// The contents of the open element.
    fn contents(&mut self, outside: XmlFault) -> Result<&mut Contents, Refusal> {
        self.open
            .last()
            .and_then(|&number| self.document.elements.get_mut(number))
            .map(|element| &mut element.contents)
            .ok_or(fault(outside))
    }

    fn text(&mut self, raw: &str) -> Result<(), Refusal> {
        if raw.contains("]]>") {
            return Err(SYNTAX);
        }
        if !raw.bytes().all(is_space) {
            self.contents(XmlFault::TextOutsideRoot)?.text = true;
        }
        Ok(())
    }

    fn comment(&mut self, raw: &str) -> Result<(), Refusal> {
        let comment = raw
            .strip_prefix("<!--")
            .and_then(|rest| rest.strip_suffix("-->"))
            .ok_or(SYNTAX)?;
        if comment.contains("--") || comment.ends_with('-') {
            return Err(SYNTAX);
        }
        if let Ok(contents) = self.contents(XmlFault::Syntax) {
            contents.comment = true;
        }
        Ok(())
    }

    fn instruction(&mut self, start: usize, raw: &str) -> Result<(), Refusal> {
        let inner = raw
            .strip_prefix("<?")
            .and_then(|rest| rest.strip_suffix("?>"))
            .ok_or(SYNTAX)?;
        let length = inner.bytes().position(is_space).unwrap_or(inner.len());
        let target = inner.get(..length).ok_or(SYNTAX)?;
        if !is_plain_name(target) || target.eq_ignore_ascii_case("xml") {
            return Err(SYNTAX);
        }
        if target == "xpacket" {
            let begin = start + 2 + length;
            let place = if !self.open.is_empty() {
                PacketPlace::Inside
            } else if self.document.elements.is_empty() {
                PacketPlace::Before
            } else {
                PacketPlace::After
            };
            self.document.packets.push((
                Place {
                    start: at(begin),
                    end: at(begin + inner.len() - length),
                },
                place,
            ));
        }
        if let Ok(contents) = self.contents(XmlFault::Syntax) {
            contents.instruction = true;
        }
        Ok(())
    }

    fn declaration(&mut self, start: usize, raw: &str) -> Result<(), Refusal> {
        const FAULT: Refusal = Refusal::NotWellFormed(XmlFault::Declaration);
        let inner = raw
            .strip_prefix("<?xml")
            .and_then(|rest| rest.strip_suffix("?>"))
            .ok_or(FAULT)?;
        if start != 0 {
            return Err(FAULT);
        }
        let mut names = ["version", "encoding", "standalone"].into_iter();
        let mut version = false;
        let mut from = 0;
        while let Some(attribute) = next_attribute(inner, from, inner.len()).map_err(|_| FAULT)? {
            from = attribute.value.range().end + 1;
            let name = inner.get(attribute.name.range()).ok_or(FAULT)?;
            let value = inner.get(attribute.value.range()).ok_or(FAULT)?;
            // Each at most once and in this order.
            if !names.any(|expected| expected == name) {
                return Err(FAULT);
            }
            match name {
                // 1.1 has other line ends and characters.
                "version" if value == "1.0" => version = true,
                "encoding" if version => {
                    let expected = match self.encoding {
                        Encoding::Utf8 { .. } => "UTF-8",
                        Encoding::Utf16Le | Encoding::Utf16Be => "UTF-16",
                    };
                    if !value.eq_ignore_ascii_case(expected) {
                        return Err(Refusal::OtherEncoding);
                    }
                }
                "standalone" if version && matches!(value, "yes" | "no") => {}
                _ => return Err(FAULT),
            }
        }
        if version { Ok(()) } else { Err(FAULT) }
    }

    fn start(&mut self, start: usize, end: usize, closes_itself: bool) -> Result<(), Refusal> {
        if self.open.is_empty() && !self.document.elements.is_empty() {
            return Err(fault(XmlFault::SecondRoot));
        }
        if self.open.len() >= MAX_LEVELS {
            return Err(Refusal::TooManyLevels);
        }
        let text = self.document.text;
        let inner_end = end
            .checked_sub(if closes_itself { 2 } else { 1 })
            .ok_or(SYNTAX)?;
        let (name, local) = name_at(text, start + 1, inner_end)?;

        let first_attribute = self.document.attributes.len();
        let first_declaration = self.document.declarations.len();
        let mut from = name.range().end;
        let mut count = 0;
        while let Some(attribute) = next_attribute(text, from, inner_end)? {
            count += 1;
            if count > MAX_ATTRIBUTES {
                return Err(Refusal::TooManyAttributes);
            }
            from = attribute.value.range().end + 1;
            check_references(self.document.part(attribute.value))?;
            match self.document.part(attribute.name) {
                "xmlns" => self.declare(Place::default(), attribute.value)?,
                name if name.starts_with("xmlns:") => {
                    let prefix = Place {
                        start: attribute.local,
                        end: attribute.name.end,
                    };
                    self.declare(prefix, attribute.value)?;
                }
                _ => self.document.attributes.push(attribute),
            }
        }
        self.check_repeated_prefixes(first_declaration)?;

        let parent = self
            .open
            .last()
            .and_then(|&number| self.document.elements.get(number))
            .map_or(0, |element| element.scope);
        let declared = self.document.declarations.len();
        let scope = if declared > first_declaration {
            self.document.scopes.push(Scope {
                parent,
                first: at(first_declaration),
                end: at(declared),
            });
            at(self.document.scopes.len() - 1)
        } else {
            parent
        };

        let namespace = self.resolve(name, local, true)?;
        for number in first_attribute..self.document.attributes.len() {
            let Some((name, local)) = self
                .document
                .attributes
                .get(number)
                .map(|attribute| (attribute.name, attribute.local))
            else {
                break;
            };
            let namespace = self.resolve(name, local, false)?;
            if let Some(attribute) = self.document.attributes.get_mut(number) {
                attribute.namespace = namespace;
            }
        }
        self.check_repeated_attributes(first_attribute)?;
        let attributes = self.document.attributes.get(first_attribute..);
        let has_xml_attributes = attributes
            .unwrap_or_default()
            .iter()
            .any(|attribute| attribute.namespace == XML_ID);

        let number = self.document.elements.len();
        self.document.elements.push(Element {
            name,
            local,
            namespace,
            start: at(start),
            tag_end: at(end),
            end_tag: at(end),
            end: at(end),
            scope,
            first_attribute: at(first_attribute),
            end_attribute: at(self.document.attributes.len()),
            next: at(number + 1),
            contents: Contents::default(),
            has_xml_attributes,
        });
        self.open.push(number);
        Ok(())
    }

    /// The library has checked that the end tag has the open element's name and nothing more.
    fn end(&mut self, start: usize, end: usize) -> Result<(), Refusal> {
        let number = self.open.pop().ok_or(SYNTAX)?;
        let next = at(self.document.elements.len());
        let parent = self
            .open
            .last()
            .and_then(|&number| self.document.elements.get(number))
            .map_or(0, |element| element.scope);
        let element = self.document.elements.get_mut(number).ok_or(SYNTAX)?;
        element.end_tag = at(start);
        element.end = at(end);
        element.next = next;
        if element.scope == parent {
            return Ok(());
        }
        let scope = self.document.scopes.get(element.scope as usize);
        let declared = scope
            .and_then(|scope| {
                self.document
                    .declarations
                    .get(scope.first as usize..scope.end as usize)
            })
            .unwrap_or_default();
        for declaration in declared {
            let prefix = self.document.part(declaration.prefix);
            if let Some(addresses) = self.prefixes.get_mut(prefix) {
                addresses.pop();
            }
        }
        Ok(())
    }

    fn declare(&mut self, prefix: Place, value: Place) -> Result<(), Refusal> {
        const FAULT: Refusal = Refusal::NotWellFormed(XmlFault::Namespace);
        let name = self.document.part(prefix);
        let value = resolve_references(self.document.part(value), true)?;
        let address = match self.numbers.get(value.as_ref()) {
            Some(&number) => number,
            None => {
                let number = at(self.document.addresses.len());
                self.document.addresses.push(value.clone().into_owned());
                self.numbers.insert(value.into_owned(), number);
                number
            }
        };
        let allowed = match (name, address) {
            ("xmlns", _) => false,
            ("xml", address) => address == XML_ID,
            ("", NONE) => true,
            (_, NONE | XML_ID | XMLNS_ID) => false,
            _ => true,
        };
        if !allowed {
            return Err(FAULT);
        }
        self.document
            .declarations
            .push(Declaration { prefix, address });
        self.prefixes.entry(name).or_default().push(address);
        Ok(())
    }

    fn resolve(&self, name: Place, local: u32, element: bool) -> Result<Address, Refusal> {
        let prefix = if local == name.start {
            // The default namespace is not for attributes.
            if !element {
                return Ok(NONE);
            }
            ""
        } else {
            self.document.part(Place {
                start: name.start,
                end: local.saturating_sub(1),
            })
        };
        match self.prefixes.get(prefix).and_then(|all| all.last()) {
            Some(&address) => Ok(address),
            None if prefix.is_empty() => Ok(NONE),
            None if prefix == "xml" => Ok(XML_ID),
            None => Err(fault(XmlFault::UndeclaredPrefix)),
        }
    }

    fn check_repeated_prefixes(&self, first: usize) -> Result<(), Refusal> {
        let declared = self.document.declarations.get(first..).unwrap_or_default();
        let names = declared
            .iter()
            .map(|declaration| (NONE, self.document.part(declaration.prefix)));
        if has_repeated(names) {
            return Err(fault(XmlFault::RepeatedAttribute));
        }
        Ok(())
    }

    fn check_repeated_attributes(&self, first: usize) -> Result<(), Refusal> {
        let attributes = self.document.attributes.get(first..).unwrap_or_default();
        let names = attributes.iter().map(|attribute| {
            (
                attribute.namespace,
                self.document.local_name(attribute.name, attribute.local),
            )
        });
        if has_repeated(names) {
            return Err(fault(XmlFault::RepeatedAttribute));
        }
        Ok(())
    }
}

/// Whether two of the names are the same.
pub(super) fn has_repeated<'n>(
    names: impl ExactSizeIterator<Item = (Address, &'n str)> + Clone,
) -> bool {
    if names.len() > FEW {
        let mut seen = HashSet::with_capacity(names.len());
        return !names.into_iter().all(|name| seen.insert(name));
    }
    let mut rest = names;
    while let Some(name) = rest.next() {
        if rest.clone().any(|other| other == name) {
            return true;
        }
    }
    false
}

/// The next attribute between `from` and `end`, or `None` when only white space is left. Its
/// namespace is not looked up.
pub(super) fn next_attribute(
    text: &str,
    from: usize,
    end: usize,
) -> Result<Option<Attribute>, Refusal> {
    let rest = text.as_bytes().get(from..end).ok_or(SYNTAX)?;
    let skip = |from: usize| -> usize {
        rest.get(from..)
            .unwrap_or_default()
            .iter()
            .take_while(|&&byte| is_space(byte))
            .count()
            + from
    };
    let name_start = skip(0);
    if name_start == rest.len() {
        return Ok(None);
    }
    if name_start == 0 {
        return Err(SYNTAX);
    }
    let (name, local) = name_at(text, from + name_start, end)?;
    let equals = skip(name.range().end - from);
    if rest.get(equals) != Some(&b'=') {
        return Err(SYNTAX);
    }
    let open = skip(equals + 1);
    let quote = *rest
        .get(open)
        .filter(|byte| matches!(byte, b'"' | b'\''))
        .ok_or(SYNTAX)?;
    let value = rest.get(open + 1..).ok_or(SYNTAX)?;
    let length = value
        .iter()
        .position(|&byte| byte == quote || byte == b'<')
        .filter(|&length| value.get(length) == Some(&quote))
        .ok_or(SYNTAX)?;
    let value = from + open + 1;
    Ok(Some(Attribute {
        space: at(from),
        name,
        local,
        namespace: NONE,
        value: Place {
            start: at(value),
            end: at(value + length),
        },
    }))
}

/// The name that begins at `from`, and where it begins without its prefix.
fn name_at(text: &str, from: usize, end: usize) -> Result<(Place, u32), Refusal> {
    let rest = text.get(from..end).ok_or(SYNTAX)?;
    let length = rest
        .find(|c: char| c != ':' && !is_name_character(c))
        .unwrap_or(rest.len());
    let name = rest.get(..length).ok_or(SYNTAX)?;
    let local = match name.split_once(':') {
        Some((prefix, local)) if is_plain_name(prefix) && is_plain_name(local) => prefix.len() + 1,
        None if is_plain_name(name) => 0,
        _ => return Err(SYNTAX),
    };
    Ok((
        Place {
            start: at(from),
            end: at(from + length),
        },
        at(from + local),
    ))
}

/// A name without a colon.
pub(super) fn is_plain_name(name: &str) -> bool {
    name.chars().next().is_some_and(is_name_start) && name.chars().all(is_name_character)
}

fn is_name_start(c: char) -> bool {
    matches!(c,
        'A'..='Z' | '_' | 'a'..='z'
        | '\u{c0}'..='\u{d6}' | '\u{d8}'..='\u{f6}' | '\u{f8}'..='\u{2ff}'
        | '\u{370}'..='\u{37d}' | '\u{37f}'..='\u{1fff}' | '\u{200c}'..='\u{200d}'
        | '\u{2070}'..='\u{218f}' | '\u{2c00}'..='\u{2fef}' | '\u{3001}'..='\u{d7ff}'
        | '\u{f900}'..='\u{fdcf}' | '\u{fdf0}'..='\u{fffd}' | '\u{10000}'..='\u{effff}')
}

fn is_name_character(c: char) -> bool {
    is_name_start(c)
        || matches!(c, '-' | '.' | '0'..='9' | '\u{b7}' | '\u{300}'..='\u{36f}' | '\u{203f}'..='\u{2040}')
}

/// Whether XML allows the character in a document.
pub(super) fn is_allowed(c: char) -> bool {
    match c {
        '\t' | '\n' | '\r' => true,
        '\u{fffe}' | '\u{ffff}' => false,
        c => c >= ' ',
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn check_references(raw: &str) -> Result<(), Refusal> {
    let mut rest = raw;
    while let Some((_, after)) = rest.split_once('&') {
        let (name, after) = after.split_once(';').ok_or(SYNTAX)?;
        character(name)?;
        rest = after;
    }
    Ok(())
}

/// The character that `&name;` stands for.
fn character(name: &str) -> Result<char, Refusal> {
    let Some(number) = name.strip_prefix('#') else {
        return match name {
            "lt" => Ok('<'),
            "gt" => Ok('>'),
            "amp" => Ok('&'),
            "apos" => Ok('\''),
            "quot" => Ok('"'),
            name if is_plain_name(name) => Err(Refusal::UnknownEntity),
            _ => Err(SYNTAX),
        };
    };
    let (digits, radix) = match number.strip_prefix('x') {
        Some(digits) => (digits, 16),
        None => (number, 10),
    };
    // The library's own reading would accept a sign.
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return Err(SYNTAX);
    }
    u32::from_str_radix(digits, radix)
        .ok()
        .and_then(char::from_u32)
        .filter(|&c| is_allowed(c))
        .ok_or(fault(XmlFault::ForbiddenCharacter))
}

/// The value that the text of an element or an attribute stands for: references as their
/// characters, a line end as one line break, and in an attribute white space as spaces.
pub(super) fn resolve_references(raw: &str, attribute: bool) -> Result<Cow<'_, str>, Refusal> {
    let is_special = |c: char| matches!(c, '&' | '\r') || (attribute && matches!(c, '\n' | '\t'));
    let Some(first) = raw.find(is_special) else {
        return Ok(Cow::Borrowed(raw));
    };
    let mut value = String::with_capacity(raw.len());
    let (before, mut rest) = raw.split_at_checked(first).ok_or(SYNTAX)?;
    value.push_str(before);
    while let Some(c) = rest.chars().next() {
        // Every special character is one byte long.
        let after = rest.get(1..).ok_or(SYNTAX)?;
        rest = match c {
            '&' => {
                let (name, after) = after.split_once(';').ok_or(SYNTAX)?;
                value.push(character(name)?);
                after
            }
            c => {
                value.push(if attribute { ' ' } else { '\n' });
                match after.strip_prefix('\n') {
                    Some(after) if c == '\r' => after,
                    _ => after,
                }
            }
        };
        let next = rest.find(is_special).unwrap_or(rest.len());
        let (before, special) = rest.split_at_checked(next).ok_or(SYNTAX)?;
        value.push_str(before);
        rest = special;
    }
    Ok(Cow::Owned(value))
}
