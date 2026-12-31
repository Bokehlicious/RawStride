//! The entries of a sidecar's structures and lists of structures as they were read, and which of
//! them each entry of a changed list comes from (ADR 0032 §4 H2, Q-E31, Q-E33). The metadata window
//! says it, and the values of a write plan hold it ([`crate::sidecar_changes`]).
//!
//! - **As read** ([`EntriesRead`]): only what the sidecar has, before anything from the camera, GPS
//!   or Exif is put in, with the fields that were empty or could not be read and the details that
//!   RawStride does not know. [`crate::value::Metadata`] keeps it beside the values.
//! - **Where the entries come from** ([`Numbers`]): the number of the old entry, counted from 0 in
//!   the list as it was read. The number follows its entry through every step before the write. It
//!   is never guessed: a list that says nothing of it has no numbers.
//! - **In a form** ([`ListSource`]): what is kept beside a list's rows while the user edits them, and
//!   the edit that it gives.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use serde_json::Value as Json;

use crate::edit::{self, Edit};
use crate::template::{LOCATION_CREATED, has_content};
use crate::value::{LOCATION_POSITION, StructValue, Value};

/// A structure, or a list of them, as the sidecar has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntriesRead {
    /// Every entry in the file's order, the empty ones too. A single structure is one entry.
    pub entries: Vec<EntryRead>,
    /// The value was refused (`Notice::Refused`), so RawStride shows none of it.
    pub is_refused: bool,
}

impl EntriesRead {
    /// The entries that an edit can give the number of: none when the value was refused.
    pub fn numbered(&self) -> &[EntryRead] {
        if self.is_refused { &[] } else { &self.entries }
    }
}

/// One entry as the sidecar has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryRead {
    /// The fields that RawStride read, as it read them.
    pub value: StructValue,
    /// The fields that RawStride knows and that were there, but empty or not readable: the XMP id,
    /// and what ExifTool gave. One that is an empty text is in `value` too.
    pub empty: Vec<(String, Json)>,
    /// What RawStride does not know: ExifTool's name, and what it gave. A text where a structure
    /// belongs has no name.
    pub unknown: Vec<(String, Json)>,
    /// The entries of each field that is itself a structure or a list of them, by its XMP id.
    pub lists: Vec<(String, Vec<EntryRead>)>,
}

impl EntryRead {
    /// The entries of the field `id`.
    pub fn list(&self, id: &str) -> &[EntryRead] {
        self.lists
            .iter()
            .find(|(field, _)| field == id)
            .map_or(&[], |(_, entries)| entries)
    }

    /// The field as it was read.
    pub(crate) fn field(&self, id: &str) -> Option<&Value> {
        field(&self.value, id)
    }

    /// Whether the field was there, but empty or not readable.
    pub(crate) fn is_empty_field(&self, id: &str) -> bool {
        self.empty.iter().any(|(field, _)| field == id)
    }

    /// Whether it has something that is not among its texts: a detail that RawStride does not know,
    /// or a field that was empty or not readable.
    pub(crate) fn has_more(&self) -> bool {
        !self.unknown.is_empty() || !self.empty.is_empty()
    }
}

/// Where the entries of a list come from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Numbers {
    /// One for each entry of the list, in its order.
    pub entries: Vec<EntryNumber>,
    /// The old entries that the user removed. One that is neither here nor in `entries` was left
    /// out because it shows no text.
    pub removed: Vec<usize>,
}

/// Where one entry comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EntryNumber {
    /// The number of the old entry, or `None` for a new one.
    pub from: Option<usize>,
    /// What is known of single fields, by their XMP id. A field without this is compared with the
    /// old entry's.
    pub fields: Vec<(String, FieldOrigin)>,
}

/// What is known of where a field comes from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldOrigin {
    /// Nobody edited it, though its value is not quite as it was read: blank and repeated items
    /// were taken out of its list.
    AsRead,
    /// The user removed it.
    Removed,
    /// Where its own entries come from. The numbers count the same field of the old entry.
    List(Numbers),
}

impl EntryNumber {
    /// An entry that comes from the old one with this number.
    pub fn old(number: usize) -> Self {
        Self {
            from: Some(number),
            fields: Vec::new(),
        }
    }

    pub(crate) fn field(&self, id: &str) -> Option<&FieldOrigin> {
        self.fields
            .iter()
            .find(|(field, _)| field == id)
            .map(|(_, origin)| origin)
    }

    /// Says where the field comes from, or with `None` that nothing is known of it.
    pub(crate) fn set_field(&mut self, id: &str, origin: Option<FieldOrigin>) {
        self.fields.retain(|(field, _)| field != id);
        self.fields
            .extend(origin.map(|origin| (id.to_owned(), origin)));
    }
}

impl Numbers {
    /// `count` new entries.
    pub(crate) fn all_new(count: usize) -> Self {
        Self {
            entries: vec![EntryNumber::default(); count],
            removed: Vec::new(),
        }
    }

    /// Every entry as it was read.
    pub(crate) fn as_read(count: usize) -> Self {
        Self {
            entries: (0..count).map(EntryNumber::old).collect(),
            removed: Vec::new(),
        }
    }

    /// Nothing is left of `count` old entries.
    pub(crate) fn all_removed(count: usize) -> Self {
        Self {
            entries: Vec::new(),
            removed: (0..count).collect(),
        }
    }

    pub(crate) fn has(&self, number: usize) -> bool {
        self.entries.iter().any(|entry| entry.from == Some(number))
    }

    /// Whether they can be the numbers of a list with `count` entries: every number is one of
    /// `olds` and is there once, and no old entry with a text is left out without being removed.
    pub(crate) fn fit(&self, count: usize, olds: &[EntryRead], is_created: bool) -> bool {
        let mut times = vec![0_u32; olds.len()];
        let from = self.entries.iter().filter_map(|entry| entry.from);
        for number in from.chain(self.removed.iter().copied()) {
            match times.get_mut(number) {
                Some(times) => *times += 1,
                None => return false,
            }
        }
        self.entries.len() == count
            && olds.iter().zip(times).all(|(old, times)| {
                times == 1 || (times == 0 && !has_texts(&old.value, is_created))
            })
    }

    /// Takes the number of an entry out, since nothing is left of its texts. It counts as removed
    /// by the user when the old entry had some.
    pub(crate) fn drop_entry(&mut self, index: usize, olds: &[EntryRead], is_created: bool) {
        if index < self.entries.len() {
            let entry = self.entries.remove(index);
            self.note_emptied(entry.from, olds, is_created);
        }
    }

    fn note_emptied(&mut self, from: Option<usize>, olds: &[EntryRead], is_created: bool) {
        self.removed.extend(from.filter(|number| {
            olds.get(*number)
                .is_some_and(|old| has_texts(&old.value, is_created))
        }));
    }
}

/// What is known of a list: the sidecar's own, and where the entries come from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListOrigin {
    /// The property as it was read; `None` when the sidecar lacked it, or there was no sidecar.
    pub read: Option<Arc<EntriesRead>>,
    /// `None` when nothing is said of where the entries come from.
    pub numbers: Option<Numbers>,
    /// The user cleared the property as a whole, so everything the sidecar has in it goes. Not so
    /// when the last of its entries was removed.
    pub is_cleared: bool,
}

impl ListOrigin {
    pub(crate) fn olds(&self) -> &[EntryRead] {
        self.read.as_deref().map_or(&[], EntriesRead::numbered)
    }
}

/// What a form keeps of a list of structures beside its rows, from the reading until the next one,
/// to say where the entries of its edit come from. Each row has the number of the old entry it was
/// read from, or none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListSource {
    /// The property as it was read ([`ListOrigin::read`]).
    read: Option<Arc<EntriesRead>>,
    /// The numbers of the rows the user removed.
    removed: Vec<usize>,
    /// Nothing is said of where the entries come from.
    is_unsaid: bool,
}

impl ListSource {
    /// The source of a list just read ([`crate::value::Metadata::list_origin`]), and the number of
    /// each of its entries; one that is not in it has none.
    pub fn new(origin: ListOrigin) -> (Self, Vec<Option<usize>>) {
        let source = Self {
            read: origin.read,
            removed: Vec::new(),
            is_unsaid: origin.numbers.is_none(),
        };
        let entries = origin.numbers.unwrap_or_default().entries;
        (source, entries.iter().map(|entry| entry.from).collect())
    }

    /// The user removed the row with this number.
    pub fn remove(&mut self, number: Option<usize>) {
        self.removed.extend(number);
    }

    /// Another list is put in instead of the rows with these numbers. If one of them is an old
    /// entry, nothing can be said from now on of where the entries come from.
    pub fn replace(&mut self, numbers: impl IntoIterator<Item = Option<usize>>) {
        self.is_unsaid |= numbers.into_iter().any(|number| number.is_some());
    }

    /// The edit that sets the whole list `property` to what the rows write, each given with its
    /// number. A row that wrote a text when it was read and writes none now counts as removed.
    /// `put_back` puts the image's position back in the first entry of Location Created: it may
    /// take that entry out, or add one when there is none.
    pub fn edit(
        &self,
        property: &str,
        rows: impl IntoIterator<Item = (Option<usize>, Option<StructValue>)>,
        put_back: impl FnOnce(&mut Vec<StructValue>),
    ) -> Edit {
        let is_created = property == LOCATION_CREATED;
        let olds = self.read.as_deref().map_or(&[][..], EntriesRead::numbered);
        let had_texts = |number: usize| {
            olds.get(number)
                .is_some_and(|old| has_texts(&old.value, is_created))
        };
        let mut values = Vec::new();
        let mut numbers = Numbers {
            entries: Vec::new(),
            removed: self.removed.clone(),
        };
        for (mut from, value) in rows {
            let writes_text = value
                .as_ref()
                .is_some_and(|value| has_texts(value, is_created));
            if !writes_text && from.is_some_and(had_texts) {
                numbers.removed.extend(from.take());
            }
            if let Some(value) = value {
                values.push(value);
                numbers.entries.push(EntryNumber {
                    from,
                    fields: Vec::new(),
                });
            }
        }

        let count = values.len();
        put_back(&mut values);
        // An entry that is taken out takes its number along, and an added one has none.
        let taken_out = count.saturating_sub(values.len());
        numbers.entries.drain(..taken_out);
        numbers.entries.resize(values.len(), EntryNumber::default());
        // A position in an entry of its own is the old first entry again, when that held no text
        // and was not removed.
        let is_position = |value: &StructValue| has_texts(value, false) && !has_texts(value, true);
        if is_created
            && values.first().is_some_and(is_position)
            && !olds.is_empty()
            && !had_texts(0)
            && !numbers.has(0)
            && !numbers.removed.contains(&0)
            && let Some(first) = numbers.entries.first_mut()
            && first.from.is_none()
        {
            first.from = Some(0);
        }

        numbers.removed.sort_unstable();
        Edit::Numbered {
            edit: Box::new(Edit::Set {
                property: property.to_owned(),
                field: None,
                value: Value::StructList(values),
            }),
            origin: ListOrigin {
                read: self.read.clone(),
                numbers: (!self.is_unsaid).then_some(numbers),
                is_cleared: false,
            },
        }
    }
}

/// A list of structures on its way to the write. The numbers, when there are some, are as many as
/// the entries.
#[derive(Clone, Debug, Default)]
pub(crate) struct NumberedList {
    values: Vec<StructValue>,
    origin: ListOrigin,
    /// Whether it is Location Created, whose first entry holds the image's position. The position
    /// goes its own way there and is not one of the entry's texts.
    is_created: bool,
}

impl NumberedList {
    /// Numbers of another count than the entries say nothing.
    pub fn new(values: Vec<StructValue>, mut origin: ListOrigin, is_created: bool) -> Self {
        origin.numbers = origin
            .numbers
            .filter(|numbers| numbers.entries.len() == values.len());
        Self {
            values,
            origin,
            is_created,
        }
    }

    pub fn values(&self) -> &[StructValue] {
        &self.values
    }

    pub fn into_parts(self) -> (Vec<StructValue>, ListOrigin) {
        (self.values, self.origin)
    }

    /// Gives the first entry this value, or adds it as a new one when there is none.
    pub fn set_first(&mut self, value: StructValue) {
        match self.values.first_mut() {
            Some(first) => *first = value,
            None => {
                self.values.push(value);
                if let Some(numbers) = &mut self.origin.numbers {
                    numbers.entries.push(EntryNumber::default());
                }
            }
        }
    }

    /// Gives the first entry the position of `source` instead of its own, or puts it in an entry
    /// when there is none.
    pub fn replace_first_position(&mut self, source: &StructValue) {
        self.clear_first_position();
        self.put_position(source);
    }

    /// Takes the position out of the first entry, which stays also when it held nothing else.
    pub fn clear_first_position(&mut self) {
        if let Some(first) = self.values.first_mut() {
            first
                .fields
                .retain(|(id, _)| !LOCATION_POSITION.contains(&id.as_str()));
        }
    }

    /// Takes the position out of the first entry, and the entry too when it held nothing else.
    pub fn remove_first_position(&mut self) {
        self.clear_first_position();
        if self
            .values
            .first()
            .is_some_and(|first| first.fields.is_empty())
        {
            self.drop_entry(0);
        }
    }

    /// Takes the position out of every entry, and the entries out that held nothing else.
    pub fn remove_positions(&mut self) {
        for index in (0..self.values.len()).rev() {
            let without = self.values.get(index).map(edit::without_position);
            match (self.values.get_mut(index), without) {
                (Some(value), Some(Some(without))) => *value = without,
                _ => self.drop_entry(index),
            }
        }
    }

    /// Puts the position of `source` into the first entry, whose number stays. In a list without
    /// entries it gets one of its own: the old first entry again when that held only a position and
    /// was not removed, else a new one.
    pub fn put_position(&mut self, source: &StructValue) {
        let had_entries = !self.values.is_empty();
        edit::put_location_position(&mut self.values, source);
        if had_entries || self.values.is_empty() {
            return;
        }
        let olds = self.origin.read.as_deref().map(EntriesRead::numbered);
        let first = olds.and_then(<[_]>::first);
        if let Some(numbers) = &mut self.origin.numbers {
            let is_same = first.is_some_and(|old| !has_texts(&old.value, true))
                && !numbers.has(0)
                && !numbers.removed.contains(&0);
            numbers.entries.push(if is_same {
                EntryNumber::old(0)
            } else {
                EntryNumber::default()
            });
        }
    }

    pub fn sort_fields(&mut self) {
        edit::sort_locations(&mut self.values);
    }

    /// Drops the entries without content. An entry whose texts are all emptied counts as removed,
    /// so a position that is left in it is in a new entry.
    pub fn drop_emptied(&mut self) {
        for index in (0..self.values.len()).rev() {
            let Some(value) = self.values.get(index) else {
                continue;
            };
            if has_texts(value, self.is_created) {
                continue;
            }
            if !has_texts(value, false) {
                self.drop_entry(index);
                continue;
            }
            let olds = self.origin.read.as_deref().map(EntriesRead::numbered);
            if let Some(numbers) = &mut self.origin.numbers
                && let Some(entry) = numbers.entries.get_mut(index)
                && let Some(from) = entry.from
                && olds
                    .and_then(|olds| olds.get(from))
                    .is_some_and(|old| has_texts(&old.value, self.is_created))
            {
                *entry = EntryNumber::default();
                numbers.removed.push(from);
            }
        }
    }

    fn drop_entry(&mut self, index: usize) {
        if index < self.values.len() {
            self.values.remove(index);
        }
        let olds = self.origin.read.as_deref().map(EntriesRead::numbered);
        if let Some(numbers) = &mut self.origin.numbers {
            numbers.drop_entry(index, olds.unwrap_or_default(), self.is_created);
        }
    }
}

/// The value of the field `id`.
pub(crate) fn field<'a>(entry: &'a StructValue, id: &str) -> Option<&'a Value> {
    entry
        .fields
        .iter()
        .find(|(field, _)| field == id)
        .map(|(_, value)| value)
}

/// Whether a field of the entry has content. In Location Created a position does not count.
pub(crate) fn has_texts(entry: &StructValue, is_created: bool) -> bool {
    entry.fields.iter().any(|(id, value)| {
        has_content(value) && !(is_created && LOCATION_POSITION.contains(&id.as_str()))
    })
}
