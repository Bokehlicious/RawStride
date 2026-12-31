//! Which old place, person or artwork a changed one comes from, settled against the sidecar as it is
//! now, and what the user is to be told of it (ADR 0032 §4 H2, Q-E24, Q-E31, Q-E33). No file is
//! opened. `sidecar_write` uses it.
//!
//! Three lists are meant for each property that is a structure or a list of them:
//!
//! - **the window's**, which the edit carries ([`ListOrigin::read`]);
//! - **the write's**, which the write read just before it planned ([`Metadata::entries_read`]);
//! - **the engine's**, which is in [`SidecarBuild`], from the same bytes as the write's.
//!
//! The first two are ExifTool's reading and are compared exactly. ExifTool gives values in another
//! form than the file has, so only the shape of the last two is compared. What cannot be tied to an
//! old entry for certain is never guessed: the list is left as it is, the rest is changed, and the
//! [`Report`] says so.

#[cfg(test)]
mod tests;

use std::sync::Arc;

use serde_json::Value as Json;

use crate::properties::{self, FieldDef, Occurrence, PropertyDef, StructDef, ValueKind};
use crate::sidecar_build::{
    ArrayKind, Change, ChangeError, ChangeRefusal, FieldValue, NewEntry, NewField, NewValue,
    SidecarBuild, Structure, Text, Value as FileValue, is_default, new_sidecar,
};
use crate::sidecar_changes::{
    NotGiven, SidecarChange, SidecarChanges, entries_in, field_value_of, is_as_read, structures_of,
};
use crate::sidecar_entries::{
    EntriesRead, EntryNumber, EntryRead, FieldOrigin, ListOrigin, Numbers, field as field_of,
    has_texts,
};
use crate::template::{LOCATION_CREATED, has_content};
use crate::value::{GPS_LATITUDE, LOCATION_POSITION, Metadata, StructValue, Value, check_kind};

/// What is to be done with the changes of a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Settled {
    /// RawStride changes the sidecar itself. The engine has made these changes once and accepted
    /// them all.
    Given {
        changes: Vec<SidecarChange>,
        report: Report,
    },
    /// ExifTool is to make the whole write, but not these: the properties in `left` stay as they
    /// are, and the image's position too when [`Report::is_position_left`] says so.
    ByExifTool {
        /// None when the plan was not made for a sidecar.
        reasons: Vec<CannotBeWritten>,
        left: Vec<&'static str>,
        /// It says nothing of what is kept: ExifTool keeps no details in what it writes.
        report: Report,
    },
}

/// Why RawStride does not change the sidecar itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CannotBeWritten {
    /// The new value cannot be given.
    NotGiven(NotGiven),
    /// The engine refuses a change.
    Refused(ChangeError),
}

/// What the user is to be told of the places, persons and other structures of one image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The changed entries that kept something RawStride does not know or could not read.
    pub kept: Vec<EntryDetails>,
    /// The entries whose position, or what there was of one, went though nobody removed it.
    pub lost_positions: Vec<EntryDetails>,
    /// The lists that were left as they are.
    pub left: Vec<LeftList>,
    /// The image's position was to be set or removed, and was left as it is: it could not be
    /// changed in the first place too.
    pub is_position_left: bool,
}

/// An entry, named by its texts, and some of what is in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryDetails {
    pub property: &'static str,
    /// The entry's texts after the write, in the property table's order. For an entry of a list
    /// inside another entry, that one's texts come first. None when it shows no text.
    pub texts: Vec<String>,
    /// How many of `texts` are those of the entry that the list `field` is in.
    pub outer_texts: usize,
    /// For an entry of a list inside another entry: the list.
    pub field: Option<&'static str>,
    pub details: Vec<Detail>,
}

/// A detail in an entry, as the sidecar has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail {
    /// Its name in the file without the prefix.
    pub name: String,
    /// Its text. A list has commas between its items, a language is before its text, and a
    /// structure has its fields' names before theirs. Empty for a field that is empty.
    pub text: String,
    /// The XMP id, when RawStride knows the field. One that was kept could not be read, or was only
    /// empty.
    pub known: Option<&'static str>,
    /// Nothing is in it.
    pub is_empty: bool,
}

/// A list, or a single structure, that was left as it is though the write was to change it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftList {
    pub property: &'static str,
    /// For a list inside an entry, which is all that was left: the entry's texts, and the list.
    pub texts: Vec<String>,
    pub field: Option<&'static str>,
    pub reason: LeftReason,
    /// What would have been lost ([`LeftReason::WouldBeLost`]) of what RawStride does not know, by
    /// ExifTool's names, each once.
    pub details: Vec<Detail>,
    /// Not something that RawStride does not know is in the way, but something that it cannot read:
    /// the whole value, so that its entries are not shown, or a known field.
    pub is_unreadable: bool,
    /// The places' own texts were not to be changed, only the image's position in the first one.
    pub is_only_position: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftReason {
    /// Another program changed the list after the edit was begun.
    Changed,
    /// The list does not have the entries and fields that ExifTool gave. Another program may have
    /// given a detail of its own the name of a field.
    OtherFields,
    /// An old entry with something RawStride does not know or could not read is not among the new
    /// ones, and nobody said that it was removed.
    NoPair,
    /// ExifTool makes the write, and an old entry has something RawStride does not know or could
    /// not read: ExifTool writes the entry anew, without it (Q-E40).
    WouldBeLost,
}

/// Settles the changes of a plan against the sidecar. `metadata` is what the plan was made from,
/// with the write's own reading of the sidecar; `build` is of the same bytes, `None` when there is
/// no sidecar.
pub fn settle(
    changes: &SidecarChanges,
    metadata: &Metadata,
    build: Option<&SidecarBuild>,
) -> Settled {
    settle_and_make(changes, metadata, build).0
}

/// As [`settle`], with the bytes that the engine made of the changes when they are given; `None`
/// also when there is no sidecar and nothing to put in a new one.
pub(crate) fn settle_and_make(
    changes: &SidecarChanges,
    metadata: &Metadata,
    build: Option<&SidecarBuild>,
) -> (Settled, Option<Vec<u8>>) {
    let (given, not_given): (&[SidecarChange], &[NotGiven]) = match changes {
        SidecarChanges::Given(given) => (given, &[]),
        SidecarChanges::CannotBeGiven { reasons, given } => (given, reasons),
        SidecarChanges::NotForSidecar => {
            let settled = Settled::ByExifTool {
                reasons: Vec::new(),
                left: Vec::new(),
                report: Report::default(),
            };
            return (settled, None);
        }
    };
    let mut settling = Settling {
        file: File::new(build),
        metadata,
        changes: Vec::with_capacity(given.len()),
        reasons: Vec::new(),
        left: Vec::new(),
        report: Report::default(),
    };
    // The others first: what becomes of the position is asked for when the places are settled.
    let mut lists = Vec::new();
    for change in given {
        match structure_of(change.property) {
            Some(list) => lists.push(list),
            None => settling.changes.push(change.clone()),
        }
    }
    for not_given in not_given {
        match structure_of(not_given.property) {
            Some(list) => lists.push(list),
            None => settling.reasons.push(CannotBeWritten::NotGiven(*not_given)),
        }
    }
    for (def, name) in lists {
        settling.list(def, name);
    }
    settling.finish()
}

/// The positions that go when ExifTool writes the places of `metadata`, from which `changes` were
/// planned, and that nobody removed ([`Report::lost_positions`]). The old places are those that the
/// write read; none of them has anything that RawStride does not know.
pub(crate) fn lost_positions(changes: &SidecarChanges, metadata: &Metadata) -> Vec<EntryDetails> {
    let Some(definition) = properties::struct_def("Location") else {
        return Vec::new();
    };
    let given = match changes {
        SidecarChanges::Given(given) | SidecarChanges::CannotBeGiven { given, .. } => &given[..],
        SidecarChanges::NotForSidecar => &[],
    };
    let mut changed = metadata.changes();
    let Some((_, value)) = changed.find(|(id, _)| *id == LOCATION_CREATED) else {
        return Vec::new();
    };
    let origin = metadata.list_origin(LOCATION_CREATED);
    if origin.is_cleared {
        return Vec::new();
    }
    let mut settling = Settling {
        file: File::new(None),
        metadata,
        changes: given.to_vec(),
        reasons: Vec::new(),
        left: Vec::new(),
        report: Report::default(),
    };
    settling
        .changes
        .retain(|change| structure_of(change.property).is_none());
    let read = metadata.entries_read(LOCATION_CREATED);
    let olds = read.map_or(&[][..], |read| read.numbered());
    let entries = entries_in(value);
    let numbers = origin
        .numbers
        .filter(|numbers| numbers.fit(entries.len(), olds, true))
        .or_else(|| settling.file.pair(definition, entries, olds, &[], true));
    let Some(numbers) = numbers else {
        return Vec::new();
    };
    let written = entries.iter().zip(&numbers.entries).map(|(entry, number)| {
        let fields = entry.fields.iter().map(|(id, _)| NewField {
            name: id.clone(),
            value: FieldValue::Kept,
        });
        NewEntry {
            from: number.from,
            fields: fields.collect(),
        }
    });
    let written = NewValue::Structures(written.collect());
    settling.report_lost_positions(definition, Some(&written), &numbers, olds);
    settling.report.lost_positions
}

/// Whether the places of `metadata` say the same as those that the write read, but for the position.
/// The image's position alone was then to be changed, though it is in the first place too.
pub(crate) fn changes_only_position(metadata: &Metadata) -> bool {
    let Some(definition) = properties::struct_def("Location") else {
        return false;
    };
    let value = metadata.get(LOCATION_CREATED).map(|stored| &stored.value);
    let read = metadata.entries_read(LOCATION_CREATED);
    let olds = read.map_or(&[][..], |read| read.numbered());
    let shows_text = |entry: &&StructValue| has_texts(entry, true);
    let new: Vec<_> = entries_in(value).iter().filter(shows_text).collect();
    let old = olds.iter().map(|old| &old.value).filter(shows_text);
    let old: Vec<_> = old.collect();
    let mut both = new.iter().zip(&old);
    new.len() == old.len() && both.all(|(new, old)| is_same_entry(definition, new, old, true))
}

/// The property, when it is a structure or a list of them, and the structure's name.
fn structure_of(property: &str) -> Option<(&'static PropertyDef, &'static str)> {
    let def = properties::property(property)?;
    match def.kind {
        ValueKind::Struct(name) => Some((def, name)),
        _ => None,
    }
}

/// What a write does with the image's position.
enum NewPosition {
    /// The four fields as the image gets them.
    Set(Vec<NewField>),
    Remove,
}

struct Settling<'a> {
    file: File<'a>,
    metadata: &'a Metadata,
    changes: Vec<SidecarChange>,
    reasons: Vec<CannotBeWritten>,
    /// What ExifTool must not write either, also when only a list inside it is left.
    left: Vec<&'static str>,
    report: Report,
}

impl<'a> Settling<'a> {
    /// Settles one property that is a structure or a list of them.
    fn list(&mut self, def: &'static PropertyDef, name: &str) {
        let id = def.xmp_id;
        let Some(definition) = properties::struct_def(name) else {
            return;
        };
        let value = self.metadata.get(id).map(|stored| &stored.value);
        let origin = self.metadata.list_origin(id);
        let is_single = def.occurrence == Occurrence::Single;
        if value.is_none() && (origin.is_cleared || is_single) {
            self.changes.push(SidecarChange {
                property: id,
                value: None,
                origin: Some(origin),
            });
            return;
        }

        let read = self.metadata.entries_read(id).cloned();
        let in_read = read.as_deref().map_or(&[][..], |read| &read.entries);
        let in_file = self.file.entries(id);
        if !origin.is_cleared {
            // Of a form the engine does not know nothing is said here; it refuses the change.
            let is_other = in_file
                .as_deref()
                .is_some_and(|entries| !self.file.fits(definition, in_read, entries));
            let mut is_unreadable = false;
            let reason = if is_other {
                Some(LeftReason::OtherFields)
            } else if !is_single
                && !self.file.is_same_read(
                    definition,
                    origin.read.as_deref(),
                    read.as_deref(),
                    in_file.as_deref().unwrap_or_default(),
                )
            {
                Some(LeftReason::Changed)
            } else if read.as_deref().is_some_and(|read| {
                read.is_refused && self.file.has_unreadable(def, definition, read, &in_file)
            }) {
                // Nothing of a refused list was shown, so nobody can have removed its entries.
                is_unreadable = true;
                Some(LeftReason::NoPair)
            } else {
                None
            };
            if let Some(reason) = reason {
                self.leave(id, reason, is_unreadable);
                return;
            }
        }

        let in_file = in_file.unwrap_or_default();
        let olds = read.as_deref().map_or(&[][..], EntriesRead::numbered);
        let is_created = id == LOCATION_CREATED;
        let mut list = List {
            entries: entries_in(value).to_vec(),
            numbers: Numbers::default(),
        };
        let count = list.entries.len();
        let numbers = if origin.is_cleared {
            Some(Numbers {
                removed: (0..olds.len()).collect(),
                ..Numbers::all_new(count)
            })
        } else {
            origin
                .numbers
                .filter(|numbers| numbers.fit(count, olds, is_created))
                .or_else(|| {
                    // Nothing is to be written of a field without content.
                    for entry in &mut list.entries {
                        entry.fields.retain(|(_, value)| has_content(value));
                    }
                    self.file
                        .pair(definition, &list.entries, olds, &in_file, is_created)
                })
        };
        let Some(numbers) = numbers else {
            let is_unreadable = self.file.holds_only_unreadable(definition, olds, &in_file);
            self.leave(id, LeftReason::NoPair, is_unreadable);
            return;
        };
        list.numbers = numbers;
        self.inner_lists(def, definition, &mut list, olds, &in_file);

        let mut settled = given(def, name, is_single, &list, read.as_ref());
        if is_created
            && let Ok((Some(NewValue::Structures(entries)), _)) = &settled
            && list.move_position(entries, olds, self.new_position().as_ref())
        {
            settled = given(def, name, is_single, &list, read.as_ref());
        }
        let (value, numbers) = match settled {
            Ok(settled) => settled,
            Err(reason) => {
                let property = id;
                self.reasons
                    .push(CannotBeWritten::NotGiven(NotGiven { property, reason }));
                return;
            }
        };
        self.report_kept(id, definition, value.as_ref(), olds, &in_file);
        if is_created && !origin.is_cleared {
            self.report_lost_positions(definition, value.as_ref(), &list.numbers, olds);
        }
        self.changes.push(SidecarChange {
            property: id,
            value,
            origin: Some(ListOrigin {
                read,
                numbers,
                is_cleared: origin.is_cleared,
            }),
        });
    }

    fn leave(&mut self, property: &'static str, reason: LeftReason, is_unreadable: bool) {
        self.left.push(property);
        self.report.left.push(LeftList {
            property,
            texts: Vec::new(),
            field: None,
            reason,
            details: Vec::new(),
            is_unreadable,
            is_only_position: property == LOCATION_CREATED && changes_only_position(self.metadata),
        });
    }

    /// Pairs the entries of the lists inside the entries, where nothing is known of them. A list
    /// that is to be left counts as not edited. No structure that RawStride writes has a list
    /// further in.
    fn inner_lists(
        &mut self,
        def: &'static PropertyDef,
        definition: &'static StructDef,
        list: &mut List,
        olds: &[EntryRead],
        in_file: &[Option<&Structure>],
    ) {
        let mut is_left = false;
        for (value, number) in list.entries.iter().zip(&mut list.numbers.entries) {
            let Some((from, old)) = number.from.and_then(|from| Some((from, olds.get(from)?)))
            else {
                continue;
            };
            for field in definition.fields {
                let ValueKind::Struct(name) = field.kind else {
                    continue;
                };
                let id = field.xmp_id;
                let inner_olds = old.list(id);
                let new = field_of(value, id);
                let known = number.field(id);
                let entries = entries_in(new);
                let is_known = match known {
                    Some(FieldOrigin::AsRead | FieldOrigin::Removed) => true,
                    Some(FieldOrigin::List(numbers)) => {
                        numbers.fit(entries.len(), inner_olds, false)
                    }
                    None => false,
                };
                let Some(inner) = properties::struct_def(name) else {
                    continue;
                };
                if is_known || inner_olds.is_empty() || is_as_read(old, id, new, known) {
                    continue;
                }
                let structure = in_file.get(from).copied().flatten();
                let in_file = structure
                    .and_then(|structure| self.file.inner(definition, structure, id))
                    .unwrap_or_default();
                let numbers = self.file.pair(inner, entries, inner_olds, &in_file, false);
                let origin = match numbers {
                    Some(numbers) => FieldOrigin::List(numbers),
                    None => {
                        is_left = true;
                        self.report.left.push(LeftList {
                            property: def.xmp_id,
                            texts: texts_of(definition, value),
                            field: Some(id),
                            reason: LeftReason::NoPair,
                            details: Vec::new(),
                            is_unreadable: self
                                .file
                                .holds_only_unreadable(inner, inner_olds, &in_file),
                            is_only_position: false,
                        });
                        FieldOrigin::AsRead
                    }
                };
                number.set_field(id, Some(origin));
            }
        }
        if is_left {
            self.left.push(def.xmp_id);
        }
    }

    fn report_kept(
        &mut self,
        property: &'static str,
        definition: &'static StructDef,
        value: Option<&NewValue>,
        olds: &[EntryRead],
        in_file: &[Option<&Structure>],
    ) {
        let outer = Outer {
            property,
            field: None,
            texts: Vec::new(),
        };
        let kept = self.file.kept_in(&outer, definition, value, olds, in_file);
        self.report.kept.extend(kept);
    }

    /// A change of the places' texts takes away what is no usable position, and the positions of
    /// the later places. That is told, unless the entry was removed too.
    fn report_lost_positions(
        &mut self,
        definition: &'static StructDef,
        value: Option<&NewValue>,
        numbers: &Numbers,
        olds: &[EntryRead],
    ) {
        let entries = match value {
            Some(NewValue::Structures(entries)) => &entries[..],
            _ => &[],
        };
        let is_changed = self.new_position().is_some();
        for (number, old) in olds.iter().enumerate() {
            let is_first = number == 0;
            let is_removed = numbers.removed.contains(&number) && has_texts(&old.value, true);
            if is_removed || (is_first && is_changed) {
                continue;
            }
            let own = entries.iter().find(|entry| entry.from == Some(number));
            // The image's position is always in the first place.
            let first = entries.first().filter(|_| is_first);
            let is_there = |id: &str| {
                let mut fields = own.into_iter().chain(first).flat_map(|entry| &entry.fields);
                fields.any(|field| field.name == id)
            };
            let details: Vec<_> = old
                .value
                .fields
                .iter()
                .filter(|(id, _)| is_position(id) && !is_there(id))
                .map(|(id, value)| Detail {
                    name: local_name(id).to_owned(),
                    text: text_of(value).unwrap_or_default().to_owned(),
                    known: LOCATION_POSITION.iter().copied().find(|known| known == id),
                    is_empty: !has_content(value),
                })
                .collect();
            if !details.is_empty() {
                self.report.lost_positions.push(EntryDetails {
                    property: LOCATION_CREATED,
                    texts: texts_of(definition, &old.value),
                    outer_texts: 0,
                    field: None,
                    details,
                });
            }
        }
    }

    /// What the write does with the image's position. One that was only in the place is not in the
    /// changes of the four `exif:GPS…`.
    fn new_position(&self) -> Option<NewPosition> {
        let position: Vec<_> = self
            .changes
            .iter()
            .filter(|change| is_position(change.property))
            .collect();
        let is_set = position
            .iter()
            .any(|change| change.property == GPS_LATITUDE && change.value.is_some());
        if is_set {
            let field = |change: &&SidecarChange| {
                Some(NewField {
                    name: change.property.to_owned(),
                    value: FieldValue::Set(change.value.clone()?),
                })
            };
            Some(NewPosition::Set(
                position.iter().filter_map(field).collect(),
            ))
        } else {
            let is_in_place = || {
                let read = self.metadata.entries_read(LOCATION_CREATED);
                let first = read.and_then(|read| read.entries.first());
                first.is_some_and(has_position)
            };
            (!position.is_empty() || (self.metadata.is_position_removed() && is_in_place()))
                .then_some(NewPosition::Remove)
        }
    }

    /// Changes only the position of the first place in a list of places that is left as it is, so
    /// that it never says something else than the image's.
    fn position_in_left_places(&mut self) {
        let Some(position) = self.new_position() else {
            return;
        };
        let Some(definition) = properties::struct_def("Location") else {
            return;
        };
        let read = self.metadata.entries_read(LOCATION_CREATED).cloned();
        let olds = read.as_deref().map_or(&[][..], |read| &read.entries);
        if matches!(position, NewPosition::Remove) && !olds.first().is_some_and(has_position) {
            return;
        }
        let entries = match self.file.entries(LOCATION_CREATED) {
            Some(entries) if entries.is_empty() => return,
            Some(entries) => entries.into_iter().collect::<Option<Vec<_>>>(),
            None => None,
        };
        let Some(entries) = entries else {
            let refused = self.file.refusal(LOCATION_CREATED);
            self.reasons.push(CannotBeWritten::Refused(refused));
            return;
        };
        let is_ours = |id: &str| !is_position(id);
        // ExifTool may read the other field instead of the one that is written.
        let has_other = entries.first().is_some_and(|first| {
            let named = self.file.others_named_as_fields(definition, first);
            named.iter().any(|field| is_position(field.xmp_id))
        });
        if has_other {
            self.report.is_position_left = true;
            self.changes.retain(|change| is_ours(change.property));
            return;
        }
        let mut new = Vec::with_capacity(entries.len());
        for (number, structure) in entries.iter().enumerate() {
            let known = self.file.known_fields(definition, structure);
            let is_first = number == 0;
            let mut fields: Vec<_> = known
                .iter()
                .filter(|field| !is_first || is_ours(field.xmp_id))
                .map(|field| NewField {
                    name: field.xmp_id.to_owned(),
                    value: FieldValue::Kept,
                })
                .collect();
            if is_first {
                if let NewPosition::Set(position) = &position {
                    fields.extend(position.iter().cloned());
                }
                // Nothing but its position was in it.
                if fields.is_empty() && known.len() == structure.fields.len() {
                    continue;
                }
            }
            new.push(NewEntry {
                from: Some(number),
                fields,
            });
        }
        let value = (!new.is_empty()).then_some(NewValue::Structures(new));
        let in_file: Vec<_> = entries.into_iter().map(Some).collect();
        self.report_kept(LOCATION_CREATED, definition, value.as_ref(), olds, &in_file);
        self.changes.push(SidecarChange {
            property: LOCATION_CREATED,
            value,
            origin: None,
        });
    }

    fn finish(mut self) -> (Settled, Option<Vec<u8>>) {
        let is_created_left = self.left.contains(&LOCATION_CREATED);
        let has_new_position = self.new_position().is_some();
        if is_created_left {
            self.position_in_left_places();
        }
        if self.reasons.is_empty() {
            match self.file.make_changes(&self.changes) {
                Ok(bytes) => {
                    let settled = Settled::Given {
                        changes: self.changes,
                        report: self.report,
                    };
                    return (settled, bytes);
                }
                Err(error) => self.reasons.push(CannotBeWritten::Refused(error)),
            }
        }
        // ExifTool writes a property as a whole, so one with a list to be left inside it is left.
        let mut left = self.report.left;
        for list in &mut left {
            list.texts.clear();
            list.field = None;
        }
        left.dedup();
        let is_left = |entry: &EntryDetails| self.left.contains(&entry.property);
        self.report.lost_positions.retain(|entry| !is_left(entry));
        let settled = Settled::ByExifTool {
            reasons: self.reasons,
            report: Report {
                kept: Vec::new(),
                lost_positions: self.report.lost_positions,
                left,
                is_position_left: is_created_left && has_new_position,
            },
            left: self.left,
        };
        (settled, None)
    }
}

type Given = Result<(Option<NewValue>, Option<Numbers>), crate::sidecar_changes::NotGivenReason>;

/// The value of the list with these numbers.
fn given(
    def: &'static PropertyDef,
    name: &str,
    is_single: bool,
    list: &List,
    read: Option<&Arc<EntriesRead>>,
) -> Given {
    let value = if is_single {
        list.entries.first().cloned().map(Value::Struct)
    } else {
        (!list.entries.is_empty()).then(|| Value::StructList(list.entries.clone()))
    };
    let origin = ListOrigin {
        read: read.cloned(),
        numbers: Some(list.numbers.clone()),
        is_cleared: false,
    };
    structures_of(def, name, value.as_ref(), &origin)
}

/// The new entries of a list and where they come from.
struct List {
    entries: Vec<StructValue>,
    numbers: Numbers,
}

impl List {
    /// Moves the position of the first entry to an old one that shows no text and that stands
    /// before it in `given`, since only the first place holds the image's position. Says whether it
    /// did.
    fn move_position(
        &mut self,
        given: &[NewEntry],
        olds: &[EntryRead],
        position: Option<&NewPosition>,
    ) -> bool {
        let Some(number) = given.first().and_then(|first| first.from) else {
            return false;
        };
        let (Some(first), Some(origin)) = (self.entries.first_mut(), self.numbers.entries.first())
        else {
            return false;
        };
        let is_there = |entry: &StructValue| entry.fields.iter().any(|(id, _)| is_position(id));
        if self.numbers.has(number) || !is_there(first) {
            return false;
        }
        // A place's own position that nobody edited stays, unless it is the image's: then the
        // image has a new one, or the place before it had one.
        let own = origin.from.and_then(|from| olds.get(from));
        let is_own = own.is_some_and(|own| {
            let mut ids = LOCATION_POSITION.iter();
            ids.all(|id| own.field(id) == field_of(first, id))
        });
        let is_images = match position {
            Some(NewPosition::Set(_)) => true,
            Some(NewPosition::Remove) => false,
            None => olds.get(number).is_some_and(|old| is_there(&old.value)),
        };
        if is_own && !is_images {
            return false;
        }
        let (position, rest) = std::mem::take(&mut first.fields)
            .into_iter()
            .partition(|(id, _)| is_position(id));
        first.fields = rest;
        // One that held only the position is not needed any more.
        if first.fields.is_empty() && !own.is_some_and(|own| has_texts(&own.value, true)) {
            self.entries.remove(0);
            self.numbers.entries.remove(0);
        }
        self.entries.insert(0, StructValue { fields: position });
        self.numbers.entries.insert(0, EntryNumber::old(number));
        true
    }
}

/// The entries of a field, by its XMP id.
type InnerList = (String, Vec<EntryRead>);

/// Where the entries that are reported stand.
struct Outer {
    property: &'static str,
    field: Option<&'static str>,
    texts: Vec<String>,
}

/// The sidecar as the engine has it. A list's entries are given in its order, `None` for one that is
/// not a structure.
#[derive(Clone, Copy)]
pub(crate) struct File<'a> {
    build: Option<&'a SidecarBuild>,
}

impl<'a> File<'a> {
    pub(crate) fn new(build: Option<&'a SidecarBuild>) -> Self {
        Self { build }
    }

    /// The entries of the property; `None` when it has another form than a structure or a list.
    pub(crate) fn entries(self, property: &str) -> Option<Vec<Option<&'a Structure>>> {
        let Some(build) = self.build else {
            return Some(Vec::new());
        };
        match build.property_named(property) {
            Some(property) => self.entries_of(property.value.as_ref().ok()?),
            None => Some(Vec::new()),
        }
    }

    fn entries_of(self, value: &'a FileValue) -> Option<Vec<Option<&'a Structure>>> {
        match value {
            FileValue::Structure(structure) => Some(vec![Some(structure)]),
            FileValue::List(list) if list.kind != ArrayKind::Alt => {
                let entry = |value: &'a FileValue| match value {
                    FileValue::Structure(structure) => Some(structure),
                    FileValue::Text(_) | FileValue::List(_) => None,
                };
                Some(list.items.iter().map(|item| entry(&item.value)).collect())
            }
            FileValue::Text(text) if self.text(*text).is_empty() => Some(Vec::new()),
            FileValue::Text(_) | FileValue::List(_) => None,
        }
    }

    /// The entries of the field `id` of a structure.
    pub(crate) fn inner(
        self,
        definition: &StructDef,
        structure: &'a Structure,
        id: &str,
    ) -> Option<Vec<Option<&'a Structure>>> {
        let mut fields = structure.fields.iter();
        let field = fields.find(|field| {
            self.known(definition, field)
                .is_some_and(|known| known.xmp_id == id)
        })?;
        self.entries_of(&field.value)
    }

    /// The table's field that a field in the file is.
    pub(crate) fn known(
        self,
        definition: &StructDef,
        field: &crate::sidecar_build::Field,
    ) -> Option<&'static FieldDef> {
        self.build?.known_field(definition, field.name)
    }

    fn known_fields(self, definition: &StructDef, structure: &Structure) -> Vec<&'static FieldDef> {
        let fields = structure.fields.iter();
        fields
            .filter_map(|field| self.known(definition, field))
            .collect()
    }

    pub(crate) fn name(self, field: &crate::sidecar_build::Field) -> &'a str {
        self.build.map_or("", |build| build.local_name(field.name))
    }

    /// The table's fields that ExifTool may take a field RawStride does not know for: it looks at
    /// neither the namespace nor the case of a name.
    fn others_named_as_fields(
        self,
        definition: &StructDef,
        structure: &Structure,
    ) -> Vec<&'static FieldDef> {
        let fields: &'static [FieldDef] = definition.fields;
        let others: Vec<&str> = structure
            .fields
            .iter()
            .filter(|field| self.known(definition, field).is_none())
            .map(|field| self.name(field))
            .collect();
        let is_named = |field: &&FieldDef| {
            let Some(tag) = field.et_tag.filter(|tag| !tag.is_empty()) else {
                return false;
            };
            others.iter().any(|other| {
                let Some((start, rest)) = other.split_at_checked(tag.len()) else {
                    return false;
                };
                // A text in languages has its languages after the name.
                let is_language = field.kind == ValueKind::LangAlt && rest.starts_with('-');
                start.eq_ignore_ascii_case(tag) && (rest.is_empty() || is_language)
            })
        };
        fields.iter().filter(is_named).collect()
    }

    /// Whether the file has as many entries as were read, each with the same known fields, at every
    /// depth, and no detail that ExifTool may have given as a known field.
    fn fits(
        self,
        definition: &'static StructDef,
        read: &[EntryRead],
        file: &[Option<&Structure>],
    ) -> bool {
        read.len() == file.len()
            && read.iter().zip(file).all(|(read, structure)| {
                let was_read = |id: &str| read.field(id).is_some() || read.is_empty_field(id);
                let known = structure.map_or(Vec::new(), |structure| {
                    self.known_fields(definition, structure)
                });
                let has = |id: &str| known.iter().any(|field| field.xmp_id == id);
                let mut fields = definition.fields.iter();
                fields.all(|field| {
                    let id = field.xmp_id;
                    if was_read(id) != has(id) {
                        return false;
                    }
                    let (ValueKind::Struct(name), Some(structure)) = (field.kind, structure) else {
                        return true;
                    };
                    match (
                        properties::struct_def(name),
                        self.inner(definition, structure, id),
                    ) {
                        (Some(inner), Some(entries)) => self.fits(inner, read.list(id), &entries),
                        _ => true,
                    }
                }) && structure.is_none_or(|structure| {
                    self.others_named_as_fields(definition, structure)
                        .is_empty()
                })
            })
    }

    /// Whether two readings of a list are the same. Of two details with the same name in one entry
    /// ExifTool gives the value of either, another one the next time it is started, so such a value
    /// counts only where the entry could be taken for another one of the list.
    fn is_same_read(
        self,
        definition: &'static StructDef,
        before: Option<&EntriesRead>,
        now: Option<&EntriesRead>,
        in_file: &[Option<&Structure>],
    ) -> bool {
        match (before, now) {
            (Some(before), Some(now)) => {
                before.is_refused == now.is_refused
                    && self.are_same_entries(definition, &before.entries, &now.entries, in_file)
            }
            (before, now) => before == now,
        }
    }

    fn are_same_entries(
        self,
        definition: &'static StructDef,
        before: &[EntryRead],
        now: &[EntryRead],
        in_file: &[Option<&Structure>],
    ) -> bool {
        before == now
            || (before.len() == now.len()
                && before
                    .iter()
                    .zip(now)
                    .enumerate()
                    .all(|(number, (was, is))| {
                        let Some(structure) = in_file.get(number).copied().flatten() else {
                            return was == is;
                        };
                        let is_same = |is, any_value| {
                            self.is_same_old(definition, was, is, structure, any_value)
                        };
                        let mut others =
                            now.iter().enumerate().filter(|(other, _)| *other != number);
                        is_same(is, false)
                            || (is_same(is, true) && !others.any(|(_, other)| is_same(other, true)))
                    }))
    }

    /// Whether two readings are of the same entry. With `any_value` the value of a detail whose name
    /// is there twice may be anything, else it must be one of those in the file.
    fn is_same_old(
        self,
        definition: &'static StructDef,
        before: &EntryRead,
        now: &EntryRead,
        structure: &Structure,
        any_value: bool,
    ) -> bool {
        let is_same_detail = |((name, was), (other, is)): (&(String, Json), &(String, Json))| {
            if name != other || was == is {
                return name == other;
            }
            let same_name: Vec<_> = structure
                .fields
                .iter()
                .filter(|field| is_given_name(name, self.name(field)))
                .collect();
            let is_in_file = || {
                let mut fields = same_name.iter();
                fields.any(|field| Some(&self.readable(&field.value)[..]) == was.as_str())
            };
            same_name.len() > 1 && (any_value || is_in_file())
        };
        let is_same_list = |((id, was), (other, is)): (&InnerList, &InnerList)| {
            let field = definition.fields.iter().find(|field| field.xmp_id == id);
            let Some(ValueKind::Struct(name)) = field.map(|field| field.kind) else {
                return false;
            };
            let in_file = self.inner(definition, structure, id).unwrap_or_default();
            id == other
                && properties::struct_def(name)
                    .is_some_and(|inner| self.are_same_entries(inner, was, is, &in_file))
        };
        before.value == now.value
            && before.empty == now.empty
            && before.unknown.len() == now.unknown.len()
            && before.unknown.iter().zip(&now.unknown).all(is_same_detail)
            && before.lists.len() == now.lists.len()
            && before.lists.iter().zip(&now.lists).all(is_same_list)
    }

    /// Whether the entry has something that RawStride does not know, or that was empty or could not
    /// be read, at any depth.
    fn has_more(
        self,
        definition: &StructDef,
        old: &EntryRead,
        structure: Option<&Structure>,
    ) -> bool {
        self.holds(definition, old, structure, EntryRead::has_more)
    }

    /// Whether the entries have nothing that RawStride does not know, but something that it cannot
    /// read, at any depth.
    fn holds_only_unreadable(
        self,
        definition: &StructDef,
        olds: &[EntryRead],
        in_file: &[Option<&Structure>],
    ) -> bool {
        let is_unreadable = |old: &EntryRead| old.empty.iter().any(|(_, json)| !is_blank(json));
        fn any_unreadable(olds: &[EntryRead], is_in: &dyn Fn(&EntryRead) -> bool) -> bool {
            olds.iter().any(|old| {
                is_in(old)
                    || old
                        .lists
                        .iter()
                        .any(|(_, inner)| any_unreadable(inner, is_in))
            })
        }
        let mut olds_in_file = olds.iter().enumerate();
        let has_unknown = olds_in_file.any(|(number, old)| {
            let structure = in_file.get(number).copied().flatten();
            self.holds(definition, old, structure, |old| !old.unknown.is_empty())
        });
        !has_unknown && any_unreadable(olds, &is_unreadable)
    }

    /// Whether the file has a field that RawStride does not know in the entry, or `is_in` says that
    /// ExifTool gave something, at any depth.
    fn holds(
        self,
        definition: &StructDef,
        old: &EntryRead,
        structure: Option<&Structure>,
        is_in: fn(&EntryRead) -> bool,
    ) -> bool {
        is_in(old)
            || structure.is_some_and(|structure| {
                let mut fields = structure.fields.iter();
                fields.any(|field| self.known(definition, field).is_none())
            })
            || definition.fields.iter().any(|field| {
                let ValueKind::Struct(name) = field.kind else {
                    return false;
                };
                let id = field.xmp_id;
                let entries = structure
                    .and_then(|structure| self.inner(definition, structure, id))
                    .unwrap_or_default();
                let mut olds = old.list(id).iter().enumerate();
                properties::struct_def(name).is_some_and(|inner| {
                    olds.any(|(number, old)| {
                        let entry = entries.get(number).copied().flatten();
                        self.holds(inner, old, entry, is_in)
                    })
                })
            })
    }

    /// Whether a refused list holds something that RawStride does not know or could not read.
    fn has_unreadable(
        self,
        def: &PropertyDef,
        definition: &StructDef,
        read: &EntriesRead,
        in_file: &Option<Vec<Option<&Structure>>>,
    ) -> bool {
        let in_file = in_file.as_deref().unwrap_or_default();
        read.entries.iter().enumerate().any(|(number, old)| {
            let value = Value::Struct(old.value.clone());
            self.has_more(definition, old, in_file.get(number).copied().flatten())
                || check_kind(def.xmp_id, def.kind, Occurrence::Single, &value).is_err()
        })
    }

    /// Where the entries come from when nobody said it: a new and an old one with the same content
    /// are the same when each is there only once. The other old ones go; `None` when one of them
    /// has something that would go with it unseen.
    fn pair(
        self,
        definition: &'static StructDef,
        entries: &[StructValue],
        olds: &[EntryRead],
        in_file: &[Option<&Structure>],
        is_created: bool,
    ) -> Option<Numbers> {
        let mut times = vec![0_usize; olds.len()];
        let mut from = Vec::with_capacity(entries.len());
        for entry in entries {
            let mut only = None;
            let mut count = 0_usize;
            for ((number, old), times) in olds.iter().enumerate().zip(&mut times) {
                if is_same_entry(definition, entry, &old.value, is_created) {
                    *times += 1;
                    count += 1;
                    only = Some(number);
                }
            }
            from.push(only.filter(|_| count == 1));
        }
        let mut numbers = Numbers::all_new(entries.len());
        for ((entry, from), number) in entries.iter().zip(from).zip(&mut numbers.entries) {
            let from = from.filter(|from| times.get(*from) == Some(&1));
            let Some((from, old)) = from.and_then(|from| Some((from, olds.get(from)?))) else {
                continue;
            };
            *number = EntryNumber::old(from);
            for field in definition.fields {
                let id = field.xmp_id;
                if let (Some(new), Some(was)) = (field_of(entry, id), old.field(id))
                    && is_same_field(field, new, was)
                {
                    number.set_field(id, Some(FieldOrigin::AsRead));
                }
            }
        }
        for (number, old) in olds.iter().enumerate() {
            if numbers.has(number) {
                continue;
            }
            if self.has_more(definition, old, in_file.get(number).copied().flatten()) {
                return None;
            }
            numbers.removed.push(number);
        }
        Some(numbers)
    }

    /// The changed entries that keep something, also those of the lists in them.
    fn kept_in(
        self,
        outer: &Outer,
        definition: &'static StructDef,
        value: Option<&NewValue>,
        olds: &[EntryRead],
        in_file: &[Option<&Structure>],
    ) -> Vec<EntryDetails> {
        let entries: Vec<(Option<usize>, &[NewField])> = match value {
            Some(NewValue::Structure(fields)) => vec![(Some(0), fields)],
            Some(NewValue::Structures(entries)) => entries
                .iter()
                .map(|entry| (entry.from, &entry.fields[..]))
                .collect(),
            _ => Vec::new(),
        };
        let mut kept = Vec::new();
        for (from, fields) in entries {
            let Some(from) = from else {
                continue;
            };
            let Some(structure) = in_file.get(from).copied().flatten() else {
                continue;
            };
            let old = olds.get(from);
            let given = |id: &str| fields.iter().find(|field| field.name == id);
            let known = self.known_fields(definition, structure);
            let is_changed = fields
                .iter()
                .any(|field| matches!(field.value, FieldValue::Set(_)))
                || known.iter().any(|field| given(field.xmp_id).is_none());
            if !is_changed {
                continue;
            }
            let mut texts = outer.texts.clone();
            texts.extend(new_texts(definition, fields, old));
            let is_kept = |field: &crate::sidecar_build::Field| {
                self.known(definition, field).is_none_or(|known| {
                    let id = known.xmp_id;
                    given(id).is_some_and(|field| field.value == FieldValue::Kept)
                        && old.is_some_and(|old| old.is_empty_field(id))
                })
            };
            let detail = |field: &crate::sidecar_build::Field| {
                let text = self.readable(&field.value);
                let known = self.known(definition, field).map(|known| known.xmp_id);
                Detail {
                    name: self.name(field).to_owned(),
                    is_empty: match (known, old) {
                        (Some(id), Some(old)) => is_only_empty(old, id),
                        _ => text.trim().is_empty(),
                    },
                    text,
                    known,
                }
            };
            let fields = structure.fields.iter();
            let details: Vec<_> = fields.filter(|field| is_kept(field)).map(detail).collect();
            if !details.is_empty() {
                kept.push(EntryDetails {
                    property: outer.property,
                    texts: texts.clone(),
                    outer_texts: outer.texts.len(),
                    field: outer.field,
                    details,
                });
            }
            for field in known {
                let (ValueKind::Struct(name), Some(NewField { value, .. })) =
                    (field.kind, given(field.xmp_id))
                else {
                    continue;
                };
                let (Some(inner), FieldValue::Set(value)) = (properties::struct_def(name), value)
                else {
                    continue;
                };
                let id = field.xmp_id;
                let outer = Outer {
                    property: outer.property,
                    field: Some(id),
                    texts: texts.clone(),
                };
                let olds = old.map_or(&[][..], |old| old.list(id));
                let in_file = self.inner(definition, structure, id).unwrap_or_default();
                kept.extend(self.kept_in(&outer, inner, Some(value), olds, &in_file));
            }
        }
        kept
    }

    fn text(self, text: Text) -> String {
        self.build
            .and_then(|build| build.value(text))
            .unwrap_or_default()
            .into_owned()
    }

    /// The value as a text to read.
    fn readable(self, value: &FileValue) -> String {
        let inside = |value: &FileValue| match value {
            FileValue::Text(text) => self.text(*text),
            value => format!("({})", self.readable(value)),
        };
        let parts: Vec<_> = match value {
            FileValue::Text(text) => return self.text(*text),
            FileValue::List(list) => list
                .items
                .iter()
                .map(|item| {
                    let language = self.build.and_then(|build| build.language(item));
                    match language.filter(|language| !is_default(language)) {
                        Some(language) => format!("{language}: {}", inside(&item.value)),
                        None => inside(&item.value),
                    }
                })
                .collect(),
            FileValue::Structure(structure) => structure
                .fields
                .iter()
                .map(|field| format!("{}: {}", self.name(field), inside(&field.value)))
                .collect(),
        };
        parts.join(", ")
    }

    /// Why the engine does not change a property whose entries cannot be told.
    fn refusal(self, property: &str) -> ChangeError {
        let found = self.build.and_then(|build| build.property_named(property));
        let reason = match found.map(|property| &property.value) {
            Some(Err(reason)) => ChangeRefusal::Unchangeable(*reason),
            _ => ChangeRefusal::OtherForm,
        };
        ChangeError::Property {
            property: property.to_owned(),
            reason,
        }
    }

    /// Makes the changes, also to know that the engine does not refuse them.
    fn make_changes(self, changes: &[SidecarChange]) -> Result<Option<Vec<u8>>, ChangeError> {
        let changes: Vec<Change<'_>> = changes.iter().map(SidecarChange::as_change).collect();
        match self.build {
            Some(build) => build.change(&changes).map(Some),
            None => new_sidecar(&changes),
        }
    }
}

fn is_position(id: &str) -> bool {
    LOCATION_POSITION.contains(&id)
}

/// Whether there is something of a position in the place, also what could not be read.
pub(crate) fn has_position(old: &EntryRead) -> bool {
    let mut ids = LOCATION_POSITION.iter();
    ids.any(|id| old.field(id).is_some() || old.is_empty_field(id))
}

/// Whether nothing is in what ExifTool gave of a field. It was then only empty, not unreadable.
pub(crate) fn is_blank(json: &Json) -> bool {
    match json {
        Json::Null => true,
        Json::String(text) => crate::iim::is_blank(text),
        Json::Array(items) => items.iter().all(is_blank),
        Json::Object(_) | Json::Bool(_) | Json::Number(_) => false,
    }
}

/// Whether the field, one of [`EntryRead::empty`], was only empty.
fn is_only_empty(old: &EntryRead, id: &str) -> bool {
    let mut given = old.empty.iter().filter(|(field, _)| field == id);
    given.all(|(_, json)| is_blank(json))
}

/// The name that ExifTool gives a detail: it begins with a capital letter.
fn is_given_name(given: &str, name: &str) -> bool {
    let (mut given, mut name) = (given.chars(), name.chars());
    let first = (given.next(), name.next());
    let is_same = matches!(first, (Some(a), Some(b)) if a.eq_ignore_ascii_case(&b));
    is_same && given.eq(name)
}

fn local_name(id: &str) -> &str {
    id.split_once(':').map_or(id, |(_, name)| name)
}

/// Whether two entries say the same. A field without content says nothing, and in Location Created
/// the position is not one of the entry's own.
fn is_same_entry(
    definition: &StructDef,
    new: &StructValue,
    old: &StructValue,
    is_created: bool,
) -> bool {
    definition.fields.iter().all(|field| {
        if is_created && is_position(field.xmp_id) {
            return true;
        }
        let said = |entry| field_of(entry, field.xmp_id).filter(|value| has_content(value));
        match (said(new), said(old)) {
            (Some(new), Some(old)) => is_same_field(field, new, old),
            (None, None) => true,
            _ => false,
        }
    })
}

/// Whether two values of a field are the same in the form XMP writes them.
fn is_same_field(field: &FieldDef, new: &Value, old: &Value) -> bool {
    if new == old {
        return true;
    }
    if let ValueKind::Struct(name) = field.kind {
        let (new, old) = (entries_in(Some(new)), entries_in(Some(old)));
        return new.len() == old.len()
            && properties::struct_def(name).is_some_and(|inner| {
                let mut both = new.iter().zip(old);
                both.all(|(new, old)| is_same_entry(inner, new, old, false))
            });
    }
    let written = |value| {
        let mut written = field_value_of(field, value).ok()?;
        if let NewValue::Languages(texts) = &mut written {
            texts.sort();
        }
        Some(written)
    };
    written(new).is_some_and(|new| written(old) == Some(new))
}

/// The text that a value shows, for the kinds of value that name an entry or are a position.
fn text_of(value: &Value) -> Option<&str> {
    match value {
        Value::Text(text) | Value::Number(text) => Some(text),
        Value::LangAlt(texts) => texts.display().map(|(text, _)| text),
        _ => None,
    }
}

/// The fields whose texts name an entry.
fn naming_fields(definition: &'static StructDef) -> impl Iterator<Item = &'static FieldDef> {
    definition.fields.iter().filter(|field| {
        field.occurrence == Occurrence::Single
            && matches!(field.kind, ValueKind::Text | ValueKind::LangAlt)
    })
}

/// The texts that name an entry.
fn texts_of(definition: &'static StructDef, entry: &StructValue) -> Vec<String> {
    naming_fields(definition)
        .filter_map(|field| text_of(field_of(entry, field.xmp_id)?))
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
        .collect()
}

/// The texts that name an entry when it is written.
fn new_texts(
    definition: &'static StructDef,
    fields: &[NewField],
    old: Option<&EntryRead>,
) -> Vec<String> {
    naming_fields(definition)
        .filter_map(|known| {
            let field = fields.iter().find(|field| field.name == known.xmp_id)?;
            match &field.value {
                FieldValue::Set(NewValue::Text(text)) => Some(text.as_str()),
                FieldValue::Set(NewValue::Languages(texts)) => texts
                    .iter()
                    .find(|(language, _)| is_default(language))
                    .or(texts.first())
                    .map(|(_, text)| text.as_str()),
                FieldValue::Set(_) => None,
                FieldValue::Kept => text_of(old?.field(known.xmp_id)?),
            }
        })
        .filter(|text| !text.trim().is_empty())
        .map(str::to_owned)
        .collect()
}
