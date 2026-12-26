//! Writing lists, texts in languages and structures: the changes in a value that is there, and the
//! whole of a new one. What stays keeps its bytes, also when it gets another place in its list.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet, VecDeque};
use std::ops::Range;

use super::change::{
    ChangeRefusal, Edit, Stop, Writer, closing_of, container_with, escaped, key_of, spliced,
};
use super::values::{FieldValue, Kind, NewField, NewValue, field_at, field_named, is_default};
use super::xml::RDF_ID;
use super::{
    ArrayKind, ElementPlace, List, NAMESPACES, Place, RDF, Scope, SidecarBuild, Structure,
    StructureForm, Text, Value, Written,
};
use crate::properties::StructDef;

/// The indentation and the line end before something that stands on lines of its own; `None` when
/// it does not.
pub(super) type Lines<'a> = Option<(String, &'a str)>;

/// How many prefixes of an address are tried that something further in uses for another. After
/// that a new one is declared, so that a strange file does not cost more than its size.
const MAX_TRIES: usize = 100;

/// The prefixes of the whole file, by the scope they are declared in.
pub(super) struct Prefixes<'a> {
    build: &'a SidecarBuild,
    meanings: HashMap<(u32, &'a str), u32>,
    /// The prefixes in a scope for a known address, in the file's order.
    prefixes: HashMap<(u32, u32), Vec<&'a str>>,
    all: HashSet<&'a str>,
    numbers: HashMap<&'static str, u32>,
    /// For a usual prefix that is taken: one with a number that is nowhere in the file.
    numbered: HashMap<&'static str, String>,
}

/// Where something new is written: the scope around it, and what was declared for it since.
pub(super) struct Inside {
    scope: Scope,
    declared: Vec<(&'static str, String)>,
}

impl Inside {
    pub fn new(scope: Scope) -> Self {
        Self {
            scope,
            declared: Vec::new(),
        }
    }
}

impl<'a> Prefixes<'a> {
    pub fn new(build: &'a SidecarBuild, known: &HashMap<u32, &'static str>) -> Self {
        let mut numbers: HashMap<_, _> = known
            .iter()
            .map(|(number, address)| (*address, *number))
            .collect();
        numbers.insert(RDF, RDF_ID);
        let mut result = Self {
            build,
            meanings: HashMap::new(),
            prefixes: HashMap::new(),
            all: HashSet::new(),
            numbers,
            numbered: HashMap::new(),
        };
        for ((_, own), scope) in build.scopes.iter().zip(0..) {
            let own = build.declarations.get(own.start as usize..own.end as usize);
            for (place, address) in own.unwrap_or_default() {
                let prefix = build.part(*place).unwrap_or_default();
                // The default namespace is not for attributes, so it is not used.
                if prefix.is_empty() {
                    continue;
                }
                result.meanings.insert((scope, prefix), *address);
                result.all.insert(prefix);
                if *address == RDF_ID || known.contains_key(address) {
                    let same = result.prefixes.entry((scope, *address)).or_default();
                    same.push(prefix);
                }
            }
        }
        result
    }

    /// The numbers of the scopes from this one outwards.
    fn around(&self, scope: Scope) -> impl Iterator<Item = u32> {
        std::iter::successors(Some(scope.0), |number| {
            let (parent, _) = self.build.scopes.get(*number as usize)?;
            (parent < number).then_some(*parent)
        })
    }

    fn meaning(&self, scope: Scope, prefix: &str) -> Option<u32> {
        self.around(scope)
            .find_map(|number| self.meanings.get(&(number, prefix)).copied())
    }

    /// A prefix that stands for the address in the scope: the usual one if it does, else the
    /// innermost.
    fn find(&self, scope: Scope, usual: &'static str, address: &str) -> Option<&'a str> {
        let number = *self.numbers.get(address)?;
        if self.meaning(scope, usual) == Some(number) {
            return Some(usual);
        }
        self.around(scope)
            .filter_map(|around| self.prefixes.get(&(around, number)))
            .flatten()
            .take(MAX_TRIES)
            .copied()
            // Something further in may use the prefix for something else.
            .find(|prefix| self.meaning(scope, prefix) == Some(number))
    }

    /// A prefix for the address. When it has to be declared, that is added to `declarations`: the
    /// usual one, or another if the usual one is taken.
    pub fn of(
        &mut self,
        inside: &mut Inside,
        address: &'static str,
        declarations: &mut String,
    ) -> String {
        let declared = inside.declared.iter().find(|(known, _)| *known == address);
        if let Some((_, prefix)) = declared {
            return prefix.clone();
        }
        let usual = NAMESPACES
            .iter()
            .find(|(_, known)| *known == address)
            .map_or("rdf", |(prefix, _)| *prefix);
        if let Some(prefix) = self.find(inside.scope, usual, address) {
            return prefix.to_owned();
        }
        let prefix = if self.meaning(inside.scope, usual).is_none() {
            usual.to_owned()
        } else {
            let all = &self.all;
            let free = || {
                (1_u32..)
                    .map(|number| format!("{usual}{number}"))
                    .find(|prefix| !all.contains(prefix.as_str()))
                    .unwrap_or_default()
            };
            self.numbered.entry(usual).or_insert_with(free).clone()
        };
        declarations.push_str(&format!(" xmlns:{prefix}=\"{address}\""));
        inside.declared.push((address, prefix.clone()));
        prefix
    }
}

/// An entry of a list as it is to be.
enum Entry<'v> {
    /// The old one with this number, and the changes in it.
    Old(usize, Vec<Edit>),
    Text(Option<&'v str>, &'v str),
    Structure(&'static StructDef, &'v [NewField]),
}

impl<'a> Writer<'a> {
    fn deeper(&self, lines: &Lines<'a>) -> Lines<'a> {
        let (indentation, end) = lines.as_ref()?;
        Some((format!("{indentation}{}", self.step), *end))
    }

    fn new_line(&mut self, out: &mut String, lines: &Lines<'a>) -> Result<(), Stop> {
        match lines {
            Some((indentation, end)) => self.put(out, &[end, indentation]),
            None => Ok(()),
        }
    }

    /// The line that an element begins, as something new beside it is to have it.
    fn lines_at(&self, element: ElementPlace) -> Lines<'a> {
        let (indentation, end) = self.line(element.start)?;
        Some((indentation.to_owned(), end))
    }

    /// Writes a new element with one text.
    pub fn text_element(
        &mut self,
        out: &mut String,
        inside: &mut Inside,
        (address, name): (&'static str, &str),
        language: Option<&str>,
        text: &str,
    ) -> Result<(), Stop> {
        let known = inside.declared.len();
        let mut declarations = String::new();
        let prefix = self.prefixes.of(inside, address, &mut declarations);
        self.put(out, &["<", &prefix, ":", name, &declarations])?;
        if let Some(language) = language {
            self.put(out, &[" xml:lang=\"", language, "\""])?;
        }
        self.put(out, &[">", &escaped(text, None)])?;
        self.put(out, &["</", &prefix, ":", name, ">"])?;
        inside.declared.truncate(known);
        Ok(())
    }

    /// Writes a new element with a value of any kind.
    pub fn element(
        &mut self,
        out: &mut String,
        inside: &mut Inside,
        (address, name): (&'static str, &str),
        kind: Kind,
        value: &NewValue,
        lines: &Lines<'a>,
    ) -> Result<(), Stop> {
        let (array, entries) = match (kind, value) {
            (Kind::Text, NewValue::Text(text)) => {
                return self.text_element(out, inside, (address, name), None, text);
            }
            (Kind::Structure(definition), NewValue::Structure(fields)) => {
                let name = (address, name);
                return self.structure_element(out, inside, name, definition, fields, lines);
            }
            (Kind::List(array), NewValue::List(texts)) => {
                let entries = texts.iter().map(|text| Entry::Text(None, text)).collect();
                (array, entries)
            }
            (Kind::Languages, NewValue::Languages(texts)) => (ArrayKind::Alt, languages(texts)),
            (Kind::Structures(definition, array), NewValue::Structures(new)) => {
                let mut entries = Vec::with_capacity(new.len());
                for entry in new {
                    if entry.from.is_some() {
                        return Err(ChangeRefusal::NoOldEntry.into());
                    }
                    entries.push(Entry::Structure(definition, &entry.fields));
                }
                (array, entries)
            }
            (kind, _) => return Err(kind.refusal().into()),
        };

        let known = inside.declared.len();
        let mut declarations = String::new();
        let prefix = self.prefixes.of(inside, address, &mut declarations);
        let rdf = self.prefixes.of(inside, RDF, &mut declarations);
        let array = match array {
            ArrayKind::Bag => "Bag",
            ArrayKind::Seq => "Seq",
            ArrayKind::Alt => "Alt",
        };
        let array_lines = self.deeper(lines);
        let entry_lines = self.deeper(&array_lines);
        self.put(out, &["<", &prefix, ":", name, &declarations, ">"])?;
        self.new_line(out, &array_lines)?;
        self.put(out, &["<", &rdf, ":", array, ">"])?;
        for entry in entries {
            self.new_line(out, &entry_lines)?;
            self.entry(out, inside, None, entry, &entry_lines)?;
        }
        self.new_line(out, &array_lines)?;
        self.put(out, &["</", &rdf, ":", array, ">"])?;
        self.new_line(out, lines)?;
        self.put(out, &["</", &prefix, ":", name, ">"])?;
        inside.declared.truncate(known);
        Ok(())
    }

    fn structure_element(
        &mut self,
        out: &mut String,
        inside: &mut Inside,
        (address, name): (&'static str, &str),
        definition: &'static StructDef,
        fields: &[NewField],
        lines: &Lines<'a>,
    ) -> Result<(), Stop> {
        if fields.is_empty() {
            return Err(ChangeRefusal::EmptyStructure.into());
        }
        let known = inside.declared.len();
        let mut declarations = String::new();
        let prefix = self.prefixes.of(inside, address, &mut declarations);
        let rdf = self.prefixes.of(inside, RDF, &mut declarations);
        self.put(out, &["<", &prefix, ":", name, &declarations])?;
        self.put(out, &[" ", &rdf, ":parseType=\"Resource\">"])?;
        let inner = self.deeper(lines);
        for field in fields {
            let FieldValue::Set(value) = &field.value else {
                return Err(ChangeRefusal::NoKeptField.into());
            };
            let table = field_named(definition, &field.name).ok_or(ChangeRefusal::UnknownField)?;
            let kind = Kind::of_field(definition, table)?;
            self.new_line(out, &inner)?;
            self.element(out, inside, key_of(&field.name)?, kind, value, &inner)?;
        }
        self.new_line(out, lines)?;
        self.put(out, &["</", &prefix, ":", name, ">"])?;
        inside.declared.truncate(known);
        Ok(())
    }

    /// Writes an `rdf:li`: a new one, or an old one of `list` with its changes.
    fn entry(
        &mut self,
        out: &mut String,
        inside: &mut Inside,
        list: Option<&List>,
        entry: Entry<'_>,
        lines: &Lines<'a>,
    ) -> Result<(), Stop> {
        const LI: (&str, &str) = (RDF, "li");
        match entry {
            Entry::Old(number, edits) => {
                let old = list
                    .and_then(|list| list.items.get(number))
                    .ok_or(ChangeRefusal::NoOldEntry)?;
                let place = old.element.whole().range();
                let (text, _) = spliced(self.build.text(), place, edits)?;
                out.push_str(&text);
                Ok(())
            }
            Entry::Text(language, text) => self.text_element(out, inside, LI, language, text),
            Entry::Structure(definition, fields) => {
                self.structure_element(out, inside, LI, definition, fields, lines)
            }
        }
    }

    /// The changes that give a value that is there the new one. Without any it already reads so.
    pub fn value_edits(
        &mut self,
        kind: Kind,
        (old, written): (&Value, Written),
        new: &NewValue,
        at_top: bool,
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        match (kind, new, old, written) {
            (Kind::Text, NewValue::Text(new), Value::Text(old), _) => {
                edits.extend(self.text_edit(written, *old, new)?);
                Ok(())
            }
            (Kind::Text, ..) => Err(ChangeRefusal::NotOneText.into()),
            (Kind::List(_), NewValue::List(new), Value::List(old), _)
                if old.kind != ArrayKind::Alt =>
            {
                self.list_edits(old, new, edits)
            }
            (Kind::Languages, NewValue::Languages(new), Value::List(old), _)
                if old.kind == ArrayKind::Alt =>
            {
                self.language_edits(old, new, at_top, edits)
            }
            (
                Kind::Structure(definition),
                NewValue::Structure(new),
                Value::Structure(old),
                Written::Element(own),
            ) => self.structure_edits(definition, own, old, new, edits),
            (Kind::Structures(definition, _), NewValue::Structures(new), Value::List(old), _)
                if old.kind != ArrayKind::Alt =>
            {
                let olds: Vec<_> = old
                    .items
                    .iter()
                    .map(|item| match &item.value {
                        Value::Structure(structure) => Ok((item.element, structure)),
                        Value::Text(_) | Value::List(_) => Err(ChangeRefusal::OtherForm),
                    })
                    .collect::<Result<_, _>>()?;
                let mut entries = Vec::with_capacity(new.len());
                for entry in new {
                    entries.push(match entry.from {
                        None => Entry::Structure(definition, &entry.fields),
                        Some(number) => {
                            let (own, structure) =
                                *olds.get(number).ok_or(ChangeRefusal::NoOldEntry)?;
                            let mut inner = Vec::new();
                            let fields = &entry.fields;
                            self.structure_edits(definition, own, structure, fields, &mut inner)?;
                            Entry::Old(number, inner)
                        }
                    });
                }
                self.arrange(old, entries, edits)
            }
            _ => Err(ChangeRefusal::OtherForm.into()),
        }
    }

    /// The texts of a list, in `rdf:li` that all have one.
    fn texts_of(&self, list: &List) -> Result<Vec<(Text, Cow<'a, str>)>, Stop> {
        let build = self.build;
        list.items
            .iter()
            .map(|item| match item.value {
                Value::Text(text) => {
                    let value = build.value(text).ok_or(ChangeRefusal::OtherForm)?;
                    Ok((text, value))
                }
                Value::List(_) | Value::Structure(_) => Err(ChangeRefusal::OtherForm.into()),
            })
            .collect()
    }

    /// A text that is in the list already keeps its `rdf:li`.
    fn list_edits(
        &mut self,
        old: &List,
        new: &[String],
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        let mut unused: HashMap<Cow<'_, str>, VecDeque<usize>> = HashMap::new();
        for (number, (_, text)) in self.texts_of(old)?.into_iter().enumerate() {
            unused.entry(text).or_default().push_back(number);
        }
        let entries = new
            .iter()
            .map(|text| {
                let number = unused.get_mut(text.as_str()).and_then(VecDeque::pop_front);
                match number {
                    Some(number) => Entry::Old(number, Vec::new()),
                    None => Entry::Text(None, text),
                }
            })
            .collect();
        self.arrange(old, entries, edits)
    }

    fn language_edits(
        &mut self,
        old: &List,
        new: &[(String, String)],
        at_top: bool,
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        let mut left: HashMap<String, &str> = new
            .iter()
            .map(|(language, text)| (language.to_ascii_lowercase(), text.as_str()))
            .collect();
        let texts = self.texts_of(old)?;
        let mut olds = Vec::with_capacity(old.items.len());
        for (number, (item, (text, _))) in old.items.iter().zip(texts).enumerate() {
            let language = self.build.language(item).ok_or(ChangeRefusal::OtherForm)?;
            match left.remove(&language.to_ascii_lowercase()) {
                Some(new) => {
                    let edit = self.text_edit(Written::Element(item.element), text, new)?;
                    olds.push(Entry::Old(number, edit.into_iter().collect()));
                }
                None if at_top => olds.push(Entry::Old(number, Vec::new())),
                None => {}
            }
        }
        let is_new = |language: &str| left.contains_key(&language.to_ascii_lowercase());
        let new = new.iter().filter(|(language, _)| is_new(language));
        let (mut entries, last): (Vec<_>, Vec<_>) = new
            .map(|(language, text)| (language.as_str(), text.as_str()))
            .partition(|(language, _)| is_default(language));
        let as_entry = |(language, text)| Entry::Text(Some(language), text);
        let entries = entries
            .drain(..)
            .map(as_entry)
            .chain(olds)
            .chain(last.into_iter().map(as_entry))
            .collect();
        self.arrange(old, entries, edits)
    }

    /// Gives the list these entries in this order. As many of the old ones as can keep their order
    /// stay where they are; the others take over each other's places.
    fn arrange(
        &mut self,
        list: &List,
        entries: Vec<Entry<'_>>,
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        if list.items.is_empty() {
            let layout = self.layout(list.element, None);
            let mut inside = Inside::new(list.element.scope());
            let mut text = String::new();
            for entry in entries {
                self.put(&mut text, &[&layout.before])?;
                self.entry(&mut text, &mut inside, Some(list), entry, &layout.line)?;
                self.put(&mut text, &[&layout.after])?;
            }
            self.put(&mut text, &[&layout.last])?;
            edits.push(container_with(self.build, list.element, layout.place, text));
            return Ok(());
        }

        let numbers: Vec<_> = entries
            .iter()
            .map(|entry| match entry {
                Entry::Old(number, _) => Some(*number),
                Entry::Text(..) | Entry::Structure(..) => None,
            })
            .collect();
        let mut staying = in_order(&numbers).into_iter().peekable();
        let mut next = 0;
        let mut between = Vec::new();
        for (position, entry) in entries.into_iter().enumerate() {
            match entry {
                Entry::Old(number, inner) if staying.next_if_eq(&position).is_some() => {
                    self.fill(list, next..number, std::mem::take(&mut between), edits)?;
                    edits.extend(inner);
                    next = number + 1;
                }
                entry => between.push(entry),
            }
        }
        self.fill(list, next..list.items.len(), between, edits)
    }

    /// Gives the entries the places of these old ones, takes away what is left of the old ones, and
    /// puts what is left of the new ones after them.
    fn fill(
        &mut self,
        list: &List,
        places: Range<usize>,
        entries: Vec<Entry<'_>>,
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        let mut inside = Inside::new(list.element.scope());
        let mut entries = entries.into_iter();
        let olds = list.items.get(places.clone()).unwrap_or_default();
        for old in olds {
            let Some(entry) = entries.next() else {
                edits.push(self.removal(Written::Element(old.element)));
                continue;
            };
            let lines = self.lines_at(old.element);
            let mut text = String::new();
            self.entry(&mut text, &mut inside, Some(list), entry, &lines)?;
            edits.push(Edit {
                place: old.element.whole(),
                text,
            });
        }
        if entries.len() == 0 {
            return Ok(());
        }
        let before = places.end.checked_sub(1).and_then(|n| list.items.get(n));
        let Some(beside) = before.or_else(|| list.items.first()) else {
            return Err(ChangeRefusal::OtherForm.into());
        };
        let lines = self.lines_at(beside.element);
        let whole = beside.element.whole();
        let mut text = String::new();
        for entry in entries {
            if before.is_some() {
                self.new_line(&mut text, &lines)?;
            }
            self.entry(&mut text, &mut inside, Some(list), entry, &lines)?;
            if before.is_none() {
                self.new_line(&mut text, &lines)?;
            }
        }
        let position = if before.is_some() {
            whole.end
        } else {
            whole.start
        };
        edits.push(Edit {
            place: Place {
                start: position,
                end: position,
            },
            text,
        });
        Ok(())
    }

    /// The changes in a structure whose own element is `own`, an `rdf:li` or the property's or the
    /// field's.
    fn structure_edits(
        &mut self,
        definition: &'static StructDef,
        own: ElementPlace,
        old: &Structure,
        given: &[NewField],
        edits: &mut Vec<Edit>,
    ) -> Result<(), Stop> {
        let mut is_there = vec![false; given.len()];
        let mut has_unknown = false;
        let mut last = None;
        for field in &old.fields {
            if let Written::Element(element) = field.written {
                last = Some(element);
            }
            let address = self.known.get(&field.name.address);
            let name = self.build.local_name(field.name);
            let Some(table) = field_at(definition, address, name) else {
                has_unknown = true;
                continue;
            };
            let new = given
                .iter()
                .zip(&mut is_there)
                .find(|(new, _)| new.name == table.xmp_id);
            let Some((new, is_there)) = new else {
                edits.push(self.removal(field.written));
                continue;
            };
            *is_there = true;
            if let FieldValue::Set(value) = &new.value {
                let kind = Kind::of_field(definition, table)?;
                self.value_edits(kind, (&field.value, field.written), value, false, edits)?;
            }
        }
        if given.is_empty() && !has_unknown {
            return Err(ChangeRefusal::EmptyStructure.into());
        }

        let mut added = Vec::new();
        for (new, _) in given.iter().zip(is_there).filter(|(_, is_there)| !is_there) {
            let FieldValue::Set(value) = &new.value else {
                return Err(ChangeRefusal::NoKeptField.into());
            };
            let table = field_named(definition, &new.name).ok_or(ChangeRefusal::UnknownField)?;
            let kind = Kind::of_field(definition, table)?;
            added.push((key_of(&new.name)?, kind, value));
        }
        if added.is_empty() {
            return Ok(());
        }
        let container = match old.form {
            StructureForm::Description(element) => element,
            StructureForm::ParseType => own,
            StructureForm::Attributes => {
                edits.push(self.attribute_fields(own, old, &added)?);
                return Ok(());
            }
        };
        let layout = self.layout(container, last);
        let mut inside = Inside::new(container.scope());
        let mut text = String::new();
        for (key, kind, value) in added {
            self.put(&mut text, &[&layout.before])?;
            self.element(&mut text, &mut inside, key, kind, value, &layout.line)?;
            self.put(&mut text, &[&layout.after])?;
        }
        self.put(&mut text, &[&layout.last])?;
        edits.push(container_with(self.build, container, layout.place, text));
        Ok(())
    }

    /// New fields as attributes, after the last one that is a field and with the same white space
    /// before them. A prefix that is not known there is declared beside them.
    fn attribute_fields(
        &mut self,
        own: ElementPlace,
        old: &Structure,
        added: &[((&'static str, &str), Kind, &NewValue)],
    ) -> Result<Edit, Stop> {
        let last = old
            .fields
            .iter()
            .rev()
            .find_map(|field| match field.written {
                Written::Attribute(attribute) => Some(attribute.with_space()),
                Written::Element(_) => None,
            });
        let (space, position) = match last {
            Some(last) => {
                let written = self.build.part(last).unwrap_or_default();
                let name = written.trim_start_matches([' ', '\t', '\r', '\n']);
                let space = written.get(..written.len() - name.len());
                (space.unwrap_or(" "), last.end)
            }
            None => (" ", closing_of(own).start),
        };
        let mut inside = Inside::new(own.scope());
        let mut text = String::new();
        for ((address, name), _, value) in added {
            let NewValue::Text(value) = value else {
                return Err(ChangeRefusal::AttributeField.into());
            };
            let mut declarations = String::new();
            let prefix = self.prefixes.of(&mut inside, address, &mut declarations);
            let value = escaped(value, Some('"'));
            self.put(&mut text, &[&declarations, space, &prefix, ":", name])?;
            self.put(&mut text, &["=\"", &value, "\""])?;
        }
        Ok(Edit {
            place: Place {
                start: position,
                end: position,
            },
            text,
        })
    }
}

/// The languages as new entries, `x-default` first.
fn languages(texts: &[(String, String)]) -> Vec<Entry<'_>> {
    let (first, last): (Vec<_>, Vec<_>) = texts
        .iter()
        .map(|(language, text)| (language.as_str(), text.as_str()))
        .partition(|(language, _)| is_default(language));
    first
        .into_iter()
        .chain(last)
        .map(|(language, text)| Entry::Text(Some(language), text))
        .collect()
}

/// The positions of as many numbers as possible that already stand in rising order.
fn in_order(numbers: &[Option<usize>]) -> Vec<usize> {
    // For each length, the position of the smallest number that ends such a row, and for each
    // position the one before it in its row.
    let mut ends: Vec<(usize, usize)> = Vec::new();
    let mut before = vec![None; numbers.len()];
    for (position, number) in numbers.iter().enumerate() {
        let Some(number) = *number else { continue };
        let length = ends.partition_point(|(end, _)| *end < number);
        let previous = length.checked_sub(1).and_then(|last| ends.get(last));
        if let Some(before) = before.get_mut(position) {
            *before = previous.map(|(_, position)| *position);
        }
        match ends.get_mut(length) {
            Some(end) => *end = (number, position),
            None => ends.push((number, position)),
        }
    }
    let mut row = Vec::with_capacity(ends.len());
    let mut next = ends.last().map(|(_, position)| *position);
    while let Some(position) = next {
        row.push(position);
        next = before.get(position).copied().flatten();
    }
    row.reverse();
    row
}
