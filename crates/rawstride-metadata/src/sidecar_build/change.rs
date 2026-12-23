//! Changing the properties of a sidecar that are one text, and making a new sidecar (ADR 0032 §4
//! H2, Q-E27).
//!
//! Only the changed places of the old text are written anew; every other byte is taken as it is.
//! Before any bytes are given, `check` reads them again and compares them with the old file.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt;

use super::check::{self, CheckFault};
use super::xml::{RDF_ID, at, is_allowed, is_plain_name};
use super::{
    ElementPlace, MAX_BYTES, NAMESPACES, Place, Property, RDF, Refusal, Scope, SidecarBuild,
    Unchangeable, Value, Written, X, namespace_address,
};
use crate::properties::{self, Occurrence, ValueKind};

/// What is to be done with one property.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change<'a> {
    /// As the property table names it, for example `xmp:Rating`.
    pub property: &'a str,
    pub action: Action<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action<'a> {
    /// Gives the property this text, whether it is there or not. The text is not empty.
    Set(&'a str),
    /// Takes the property away. When it is not there, nothing is changed.
    Remove,
}

/// Why no change was made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChangeError {
    /// A change that cannot be made; none of the others was made either.
    Property {
        property: String,
        reason: ChangeRefusal,
    },
    /// The new file was made and did not pass the check.
    Check(CheckFault),
}

/// Why a property cannot be changed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeRefusal {
    /// The property is a list.
    List,
    /// The property is a text in languages.
    Languages,
    /// The property is a structure.
    Structure,
    /// The prefix is not in [`NAMESPACES`].
    UnknownPrefix,
    /// Not a prefix, a colon and an XML name.
    WrongName,
    /// Another change names the same property.
    RepeatedChange,
    EmptyText,
    /// The text has a character that XML forbids.
    ForbiddenCharacter,
    /// The property's value in the file is a list or a structure.
    NotOneText,
    /// The property is built in a way that is not known here.
    Unchangeable(Unchangeable),
    /// There is no place for a new property that has no `xml:` attribute around it.
    NoPlace,
}

impl fmt::Display for ChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Property { property, reason } => {
                write!(f, "{property} cannot be changed in the sidecar: {reason}")
            }
            Self::Check(fault) => write!(f, "The changed sidecar did not pass its check: {fault}"),
        }
    }
}

impl std::error::Error for ChangeError {}

impl fmt::Display for ChangeRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::List => "it is a list",
            Self::Languages => "it is a text in languages",
            Self::Structure => "it is a structure",
            Self::UnknownPrefix => "its prefix is not known",
            Self::WrongName => "its name is not an XML name",
            Self::RepeatedChange => "it is changed twice at once",
            Self::EmptyText => "the text is empty",
            Self::ForbiddenCharacter => "the text has a character that XML forbids",
            Self::NotOneText => "its value in the sidecar is not one text",
            Self::Unchangeable(_) => "it is built in a way that is not known",
            Self::NoPlace => "there is no place for it without a language around it",
        })
    }
}

/// A place in the old text and what stands there in the new one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Changed {
    pub old: Place,
    pub new: Place,
}

/// A namespace of [`NAMESPACES`] and a name in it.
pub(super) type Key<'a> = (&'static str, &'a str);

/// A property name as the property table writes it, taken apart.
pub(super) fn key_of(property: &str) -> Result<Key<'_>, ChangeRefusal> {
    let (prefix, name) = property.split_once(':').ok_or(ChangeRefusal::WrongName)?;
    let address = namespace_address(prefix).ok_or(ChangeRefusal::UnknownPrefix)?;
    if !is_plain_name(name) {
        return Err(ChangeRefusal::WrongName);
    }
    Ok((address, name))
}

impl SidecarBuild {
    /// The bytes of the file after all the changes. Everything else in it stays byte for byte.
    ///
    /// Changes that are already so give the same bytes. The new bytes have been read again and
    /// checked against this file.
    pub fn change(&self, changes: &[Change<'_>]) -> Result<Vec<u8>, ChangeError> {
        let keys = check_changes(changes)?;
        let edits = Writer::new(self).edits(changes, &keys)?;
        let (text, changed) = apply(self.text(), edits)?;
        let bytes = self.encoding().encode(&text);
        check::check(self, changes, &changed, &bytes).map_err(ChangeError::Check)?;
        Ok(bytes)
    }
}

/// The bytes of a new sidecar that holds what the changes set, in UTF-8. `None` when they set
/// nothing: then there is no sidecar to make.
pub fn new_sidecar(changes: &[Change<'_>]) -> Result<Option<Vec<u8>>, ChangeError> {
    let keys = check_changes(changes)?;
    let addresses: HashSet<_> = changes
        .iter()
        .zip(&keys)
        .filter(|(change, _)| change.action != Action::Remove)
        .map(|(_, (address, _))| *address)
        .collect();
    if addresses.is_empty() {
        return Ok(None);
    }
    let declarations: String = NAMESPACES
        .iter()
        .filter(|(_, address)| addresses.contains(address))
        .map(|(prefix, address)| format!("\n    xmlns:{prefix}=\"{address}\""))
        .collect();
    let empty = format!(
        "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"{X}\" x:xmptk=\"RawStride\">\n \
         <rdf:RDF xmlns:rdf=\"{RDF}\">\n  \
         <rdf:Description rdf:about=\"\"{declarations}>\n  \
         </rdf:Description>\n \
         </rdf:RDF>\n\
         </x:xmpmeta>\n\
         <?xpacket end=\"w\"?>"
    );
    SidecarBuild::read(empty.as_bytes())
        .map_err(refused)?
        .change(changes)
        .map(Some)
}

fn refused(refusal: Refusal) -> ChangeError {
    ChangeError::Check(CheckFault::Refused(refusal))
}

/// Checks what can be said of the changes without the file.
fn check_changes<'a>(changes: &[Change<'a>]) -> Result<Vec<Key<'a>>, ChangeError> {
    let mut seen = HashSet::new();
    changes
        .iter()
        .map(|change| {
            let key = key_of(change.property).and_then(|key| {
                check_kind(change.property)?;
                if !seen.insert(key) {
                    return Err(ChangeRefusal::RepeatedChange);
                }
                match change.action {
                    Action::Set("") => Err(ChangeRefusal::EmptyText),
                    Action::Set(text) if !text.chars().all(is_allowed) => {
                        Err(ChangeRefusal::ForbiddenCharacter)
                    }
                    Action::Set(_) | Action::Remove => Ok(key),
                }
            });
            key.map_err(|reason| not_changed(change.property, reason))
        })
        .collect()
}

fn check_kind(property: &str) -> Result<(), ChangeRefusal> {
    // Not in the property table.
    if property == "lr:hierarchicalSubject" {
        return Err(ChangeRefusal::List);
    }
    let Some(definition) = properties::property(property) else {
        return Ok(());
    };
    match (definition.occurrence, definition.kind) {
        (Occurrence::Multi, _) => Err(ChangeRefusal::List),
        (_, ValueKind::LangAlt) => Err(ChangeRefusal::Languages),
        (_, ValueKind::Struct(_) | ValueKind::Any) => Err(ChangeRefusal::Structure),
        (
            Occurrence::Single,
            ValueKind::Text
            | ValueKind::Date
            | ValueKind::Uri
            | ValueKind::Url
            | ValueKind::Integer
            | ValueKind::Number,
        ) => Ok(()),
    }
}

fn not_changed(property: &str, reason: ChangeRefusal) -> ChangeError {
    ChangeError::Property {
        property: property.to_owned(),
        reason,
    }
}

/// What is to stand in a place of the old text.
struct Edit {
    place: Place,
    text: String,
}

/// Puts the edits into the text. Two of them may touch but not overlap.
fn apply(text: &str, mut edits: Vec<Edit>) -> Result<(String, Vec<Changed>), ChangeError> {
    // An empty place comes before what begins there and after what ends there.
    edits.sort_by_key(|edit| (edit.place.start, edit.place.end));
    let added: usize = edits.iter().map(|edit| edit.text.len()).sum();
    check_size(text.len().saturating_add(added))?;
    let mut new = String::with_capacity(text.len() + added);
    let mut changed = Vec::with_capacity(edits.len());
    let mut end = 0;
    for edit in edits {
        let place = edit.place.range();
        let between = text.get(end..place.start);
        new.push_str(between.ok_or(ChangeError::Check(CheckFault::OtherBytes))?);
        let start = at(new.len());
        new.push_str(&edit.text);
        changed.push(Changed {
            old: edit.place,
            new: Place {
                start,
                end: at(new.len()),
            },
        });
        end = place.end;
    }
    let rest = text.get(end..);
    new.push_str(rest.ok_or(ChangeError::Check(CheckFault::OtherBytes))?);
    Ok((new, changed))
}

/// Stops before a text is made that is too large in any encoding: no character takes more than one
/// and a half times as many bytes in UTF-8 as in UTF-16.
fn check_size(bytes: usize) -> Result<(), ChangeError> {
    if bytes > 2 * MAX_BYTES {
        return Err(refused(Refusal::TooLarge));
    }
    Ok(())
}

/// How the blanks and line ends around something added are written.
struct Layout<'a> {
    /// Where the additions go: an empty place, or the `/>` of an element to be opened.
    place: Place,
    before: String,
    after: String,
    /// What follows the last addition.
    last: String,
    /// The indentation of each addition and the line end, when they stand on lines of their own.
    line: Option<(String, &'a str)>,
}

struct Writer<'a> {
    build: &'a SidecarBuild,
    /// The numbers of the known namespaces' addresses in this file.
    known: HashMap<u32, &'static str>,
}

impl<'a> Writer<'a> {
    fn new(build: &'a SidecarBuild) -> Self {
        Self {
            build,
            known: build.known_addresses(),
        }
    }

    fn part(&self, place: Place) -> &'a str {
        self.build.part(place).unwrap_or_default()
    }

    fn edits(&self, changes: &[Change<'_>], keys: &[Key<'_>]) -> Result<Vec<Edit>, ChangeError> {
        let mut wanted: HashMap<Key<'_>, Option<&Property>> =
            keys.iter().map(|key| (*key, None)).collect();
        for property in self.build.properties() {
            if let Some(address) = self.known.get(&property.name.address)
                && let Some(found) =
                    wanted.get_mut(&(*address, self.build.local_name(property.name)))
            {
                *found = Some(property);
            }
        }

        let mut edits = Vec::new();
        let mut added = Vec::new();
        for (change, key) in changes.iter().zip(keys) {
            let found = wanted.get(key).copied().flatten();
            match (change.action, found) {
                (Action::Set(text), None) => added.push(Addition {
                    property: change.property,
                    key: *key,
                    text,
                }),
                (Action::Remove, None) => {}
                (action, Some(property)) => edits.extend(
                    self.edit(property, action)
                        .map_err(|reason| not_changed(change.property, reason))?,
                ),
            }
        }
        self.add(&added, &mut edits)?;
        Ok(edits)
    }

    /// The change of a property that is there; `None` when it already has the text.
    fn edit(&self, property: &Property, action: Action<'_>) -> Result<Option<Edit>, ChangeRefusal> {
        let text = match &property.value {
            Ok(Value::Text(text)) => *text,
            Ok(Value::List(_) | Value::Structure(_)) => return Err(ChangeRefusal::NotOneText),
            Err(reason) => return Err(ChangeRefusal::Unchangeable(*reason)),
        };
        let new = match action {
            Action::Set(new) => new,
            Action::Remove => {
                let place = match property.written {
                    Written::Attribute(attribute) => attribute.with_space(),
                    Written::Element(element) => self.lines_of(element.whole()),
                };
                return Ok(Some(Edit {
                    place,
                    text: String::new(),
                }));
            }
        };
        if self.build.value(text).as_deref() == Some(new) {
            return Ok(None);
        }
        Ok(Some(match (property.written, text.place()) {
            (Written::Attribute(_), Some(place)) => {
                let quote = self
                    .build
                    .text()
                    .get(..place.range().start)
                    .and_then(|before| before.chars().next_back());
                Edit {
                    place,
                    text: escaped(new, quote).into_owned(),
                }
            }
            (Written::Element(_), Some(place)) => Edit {
                place,
                text: escaped(new, None).into_owned(),
            },
            (Written::Element(element), None) => Edit {
                place: closing_of(element),
                text: format!(">{}</{}>", escaped(new, None), self.part(element.name())),
            },
            (Written::Attribute(_), None) => return Err(ChangeRefusal::NotOneText),
        }))
    }

    /// The indentation before `position` and the line end before that, when nothing else stands
    /// before it on its line.
    fn line(&self, position: u32) -> Option<(&'a str, &'a str)> {
        let text = self.build.text();
        let before = text.get(..position as usize)?;
        let trimmed = before.trim_end_matches(BLANKS);
        let indentation = before.get(trimmed.len()..)?;
        let end = if trimmed.is_empty() {
            // The first line: the line end is the one after it.
            line_end_at(text.get(text.find(['\r', '\n'])?..)?)?
        } else if trimmed.ends_with("\r\n") {
            "\r\n"
        } else {
            trimmed
                .get(trimmed.len() - 1..)
                .filter(|end| matches!(*end, "\r" | "\n"))?
        };
        Some((indentation, end))
    }

    /// The lines of an element that has them for itself, with the last line end, or else only the
    /// element.
    fn lines_of(&self, whole: Place) -> Place {
        let lines = self.line(whole.start).and_then(|(indentation, _)| {
            let after = self.build.text().get(whole.end as usize..)?;
            let rest = after.trim_start_matches(BLANKS);
            let end = line_end_at(rest)?;
            Some(Place {
                start: whole.start - at(indentation.len()),
                end: whole.end + at(after.len() - rest.len() + end.len()),
            })
        });
        lines.unwrap_or(whole)
    }

    /// How much deeper an element stands than the one around it.
    fn step(&self) -> &'a str {
        let around = self.line(self.build.rdf().start).map_or("", |line| line.0);
        let inner = self
            .build
            .descriptions()
            .first()
            .and_then(|description| self.line(description.start))
            .and_then(|(indentation, _)| indentation.strip_prefix(around));
        [inner.unwrap_or_default(), around]
            .into_iter()
            .find(|step| !step.is_empty())
            .unwrap_or(" ")
    }

    /// The layout of what is added last in `container`, after `last`, the last property in it.
    fn layout(&self, container: ElementPlace, last: Option<ElementPlace>) -> Layout<'a> {
        let on_lines = |place, (indentation, end): (&str, &'a str)| {
            let inner = format!("{indentation}{}", self.step());
            Layout {
                place,
                before: format!("{end}{inner}"),
                after: String::new(),
                last: format!("{end}{indentation}"),
                line: Some((inner, end)),
            }
        };
        let beside = |place| Layout {
            place,
            before: String::new(),
            after: String::new(),
            last: String::new(),
            line: None,
        };
        let own_line = self.line(container.start);
        let Some(end_tag) = container.end_tag() else {
            let place = closing_of(container);
            return own_line.map_or_else(|| beside(place), |line| on_lines(place, line));
        };
        let last_line = last.and_then(|last| self.line(last.start));
        if let Some((indentation, end)) = self.line(end_tag.start) {
            // The end tag stays where it is on its line.
            let start = end_tag.start - at(indentation.len());
            let inner = last_line.map_or_else(
                || format!("{indentation}{}", self.step()),
                |(indentation, _)| indentation.to_owned(),
            );
            return Layout {
                place: Place { start, end: start },
                before: inner.clone(),
                after: end.to_owned(),
                last: String::new(),
                line: Some((inner, end)),
            };
        }
        let place = Place {
            start: end_tag.start,
            end: end_tag.start,
        };
        if let Some((indentation, end)) = last_line {
            return Layout {
                before: format!("{end}{indentation}"),
                line: Some((indentation.to_owned(), end)),
                ..beside(place)
            };
        }
        match own_line {
            Some(line) if container.tag_end == end_tag.start => on_lines(place, line),
            _ => beside(place),
        }
    }

    fn add(&self, added: &[Addition<'_>], edits: &mut Vec<Edit>) -> Result<(), ChangeError> {
        let Some(first) = added.first() else {
            return Ok(());
        };
        let no_place = || not_changed(first.property, ChangeRefusal::NoPlace);
        let rdf = self.build.rdf();
        if self.build.outermost().has_xml_attributes() || rdf.has_xml_attributes() {
            return Err(no_place());
        }
        if self.build.descriptions().is_empty() {
            edits.push(self.new_description(added)?);
            return Ok(());
        }

        let fallback = self
            .build
            .descriptions()
            .iter()
            .position(|description| !description.has_xml_attributes())
            .ok_or_else(no_place)?;
        let places = self.descriptions_that_know(added);
        let mut chosen: BTreeMap<usize, Vec<&Addition<'_>>> = BTreeMap::new();
        for addition in added {
            let description = places.get(addition.key.0).copied().unwrap_or(fallback);
            chosen.entry(description).or_default().push(addition);
        }
        let mut last: HashMap<usize, ElementPlace> = HashMap::new();
        for property in self.build.properties() {
            if let Written::Element(element) = property.written
                && chosen.contains_key(&property.description)
            {
                last.insert(property.description, element);
            }
        }
        for (number, added) in chosen {
            let Some(description) = self.build.descriptions().get(number) else {
                continue;
            };
            let layout = self.layout(*description, last.get(&number).copied());
            let mut prefixes = Prefixes::new(self, description.scope());
            let mut text = String::new();
            for addition in added {
                text.push_str(&layout.before);
                prefixes.write(addition, &mut text);
                text.push_str(&layout.after);
                check_size(text.len())?;
            }
            text.push_str(&layout.last);
            edits.push(self.container_with(*description, layout.place, text));
        }
        Ok(())
    }

    /// An `rdf:Description` with the properties, for an `rdf:RDF` that has none.
    fn new_description(&self, added: &[Addition<'_>]) -> Result<Edit, ChangeError> {
        let rdf = self.build.rdf();
        let layout = self.layout(rdf, None);
        let mut prefixes = Prefixes::new(self, rdf.scope());
        let (prefix, declaration) = prefixes.of("rdf", RDF, Some(RDF_ID));
        let (before, last) = match &layout.line {
            Some((indentation, end)) => (
                format!("{end}{indentation}{}", self.step()),
                format!("{end}{indentation}"),
            ),
            None => (String::new(), String::new()),
        };
        let mut text = format!(
            "{}<{prefix}:Description {prefix}:about=\"\"{declaration}>",
            layout.before
        );
        for addition in added {
            text.push_str(&before);
            prefixes.write(addition, &mut text);
            check_size(text.len())?;
        }
        text.push_str(&last);
        text.push_str(&format!("</{prefix}:Description>"));
        text.push_str(&layout.after);
        text.push_str(&layout.last);
        Ok(self.container_with(rdf, layout.place, text))
    }

    /// Puts the text in the container, which is opened if it closes itself.
    fn container_with(&self, container: ElementPlace, place: Place, text: String) -> Edit {
        Edit {
            place,
            text: match container.end_tag() {
                Some(_) => text,
                None => format!(">{text}</{}>", self.part(container.name())),
            },
        }
    }

    /// For each address, the first `rdf:Description` to add to that knows a prefix for it. Each
    /// declaration is looked at once.
    fn descriptions_that_know(&self, added: &[Addition<'_>]) -> HashMap<&'static str, usize> {
        // The set is gone through once for each `rdf:Description`, so it gets no more room than the
        // few addresses need.
        let mut missing = HashSet::new();
        for addition in added {
            missing.insert(addition.key.0);
        }
        let mut found = HashMap::new();
        let outer = self.build.rdf().scope();
        let around = self.visible(outer);
        // How many prefixes stand for each address around all of them.
        let mut counts: HashMap<&'static str, usize> = HashMap::new();
        for (prefix, number) in &around {
            if let Some(address) = self.known.get(number).filter(|_| !prefix.is_empty()) {
                *counts.entry(address).or_default() += 1;
            }
        }
        for (number, description) in self.build.descriptions().iter().enumerate() {
            if missing.is_empty() {
                break;
            }
            if description.has_xml_attributes() {
                continue;
            }
            let own = if description.scope() == outer {
                &[]
            } else {
                self.build.declared_in(description.scope())
            };
            // Its own prefixes, less those from around that it uses for something else.
            let mut hidden: HashMap<&'static str, usize> = HashMap::new();
            let mut known: HashSet<&'static str> = HashSet::new();
            for (prefix, address) in own {
                let prefix = self.part(*prefix);
                if prefix.is_empty() {
                    continue;
                }
                known.extend(self.known.get(address));
                if let Some(address) = around.get(prefix).and_then(|hides| self.known.get(hides)) {
                    *hidden.entry(address).or_default() += 1;
                }
            }
            missing.retain(|address| {
                let count = |counts: &HashMap<_, usize>| counts.get(address).copied();
                let knows = known.contains(address)
                    || count(&counts).unwrap_or(0) > count(&hidden).unwrap_or(0);
                if knows {
                    found.insert(*address, number);
                }
                !knows
            });
        }
        found
    }

    /// What each prefix stands for in `scope`.
    fn visible(&self, scope: Scope) -> HashMap<&'a str, u32> {
        let mut visible = HashMap::new();
        for (prefix, address) in self.build.declared_around(scope).flatten() {
            visible.entry(self.part(*prefix)).or_insert(*address);
        }
        visible
    }
}

/// The two characters that close an element that closes itself.
fn closing_of(element: ElementPlace) -> Place {
    Place {
        start: element.tag_end.saturating_sub(2),
        end: element.tag_end,
    }
}

const BLANKS: [char; 2] = [' ', '\t'];

/// The line end that the text begins with.
fn line_end_at(text: &str) -> Option<&'static str> {
    ["\r\n", "\n", "\r"]
        .into_iter()
        .find(|end| text.starts_with(end))
}

struct Addition<'a> {
    property: &'a str,
    key: Key<'a>,
    text: &'a str,
}

/// The prefixes for what is added in one scope.
struct Prefixes<'a> {
    visible: HashMap<&'a str, u32>,
    /// For each address, a prefix from the file, the innermost first.
    known: HashMap<u32, &'a str>,
    numbers: HashMap<&'static str, u32>,
    /// The prefix and the declaration found for an address.
    found: HashMap<&'static str, (String, String)>,
}

impl<'a> Prefixes<'a> {
    fn new(writer: &Writer<'a>, scope: Scope) -> Self {
        let visible = writer.visible(scope);
        let mut known = HashMap::new();
        for (prefix, address) in writer.build.declared_around(scope).flatten() {
            let prefix = writer.part(*prefix);
            // An element further in may use the prefix for something else.
            if !prefix.is_empty() && visible.get(prefix) == Some(address) {
                known.entry(*address).or_insert(prefix);
            }
        }
        let numbers = writer
            .known
            .iter()
            .map(|(number, address)| (*address, *number))
            .collect();
        Self {
            visible,
            known,
            numbers,
            found: HashMap::new(),
        }
    }

    /// A prefix for the address and, when it has to be declared, its declaration. The usual prefix
    /// is taken when it stands for the address or for nothing.
    fn of(&self, usual: &str, address: &str, number: Option<u32>) -> (String, String) {
        let taken = self.visible.get(usual).copied();
        if taken.is_some() && taken == number {
            return (usual.to_owned(), String::new());
        }
        if let Some(prefix) = number.and_then(|number| self.known.get(&number)) {
            return ((*prefix).to_owned(), String::new());
        }
        let mut prefix = usual.to_owned();
        let mut next = 1;
        while self.visible.contains_key(prefix.as_str()) {
            prefix = format!("{usual}{next}");
            next += 1;
        }
        let declaration = format!(" xmlns:{prefix}=\"{address}\"");
        (prefix, declaration)
    }

    fn write(&mut self, addition: &Addition<'_>, text: &mut String) {
        let (address, name) = addition.key;
        let usual = addition
            .property
            .split_once(':')
            .map_or("", |(prefix, _)| prefix);
        if !self.found.contains_key(address) {
            let found = self.of(usual, address, self.numbers.get(address).copied());
            self.found.insert(address, found);
        }
        let Some((prefix, declaration)) = self.found.get(address) else {
            return;
        };
        let value = escaped(addition.text, None);
        for part in [
            "<",
            prefix,
            ":",
            name,
            declaration,
            ">",
            &value,
            "</",
            prefix,
            ":",
            name,
            ">",
        ] {
            text.push_str(part);
        }
    }
}

/// The text as it is written in an element, or in an attribute between `quote`.
fn escaped(text: &str, quote: Option<char>) -> Cow<'_, str> {
    let reference = |c: char| match c {
        '&' => Some("&amp;"),
        '<' => Some("&lt;"),
        '>' => Some("&gt;"),
        '\r' => Some("&#13;"),
        _ if quote.is_none() => None,
        '\t' => Some("&#9;"),
        '\n' => Some("&#10;"),
        '"' if quote == Some('"') => Some("&quot;"),
        '\'' if quote == Some('\'') => Some("&apos;"),
        _ => None,
    };
    if !text.chars().any(|c| reference(c).is_some()) {
        return Cow::Borrowed(text);
    }
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        match reference(c) {
            Some(reference) => escaped.push_str(reference),
            None => escaped.push(c),
        }
    }
    Cow::Owned(escaped)
}
