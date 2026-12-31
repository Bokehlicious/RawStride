//! What a write plan changes in a sidecar, in RawStride's own form: each property and its value as
//! XMP writes it (ADR 0032 §4 H2, Q-E24, Q-E27). `sidecar_write` writes from it.
//!
//! The values are made beside ExifTool's arguments: both come from the same `XmpWrite`, and the
//! value is taken before anything is escaped for ExifTool. One property that cannot be given stops
//! the whole write from being given.
//!
//! **Structures** (places, persons, artworks and the like) are given entry by entry, with the number
//! of the old entry that each comes from when the edit knew it ([`crate::sidecar_entries`]). A
//! field that is as it was read is given as kept, also one that was empty or could not be read. An
//! old entry that shows no text and that the user did not remove is kept too, though ExifTool's
//! arguments leave it out. The numbers count the list as it was read; they are not to be used on a
//! file before its list is compared with that one.
//!
//! The form of a position is from the XMP specification, Part 2 (its type GPSCoordinate).

#[cfg(test)]
mod structure_tests;
#[cfg(test)]
pub(crate) mod tests;

use std::borrow::Cow;

use crate::edit::{MAX_ALTITUDE, MAX_LATITUDE, MAX_LONGITUDE, is_position_number};
use crate::properties::{self, FieldDef, Occurrence, PropertyDef, StructDef, ValueKind};
use crate::sidecar_build::{Action, Change, FieldValue, NewEntry, NewField, NewValue};
use crate::sidecar_entries::{
    EntryNumber, EntryRead, FieldOrigin, ListOrigin, Numbers, field as field_of, has_texts,
};
use crate::template::{LOCATION_CREATED, has_content};
use crate::value::{
    GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LATITUDE, GPS_LONGITUDE, PositionChange, StructValue,
    Value, check_kind,
};
use crate::vocabulary::{
    LICENSOR_TELEPHONE_TYPE_1, LICENSOR_TELEPHONE_TYPE_2, PLUS_PREFIX, PLUS_PROPERTIES, is_choice,
};
use crate::write_plan::{X_DEFAULT, XmpWrite, default_entry};

/// Copyrighted: `True` or `False`.
const MARKED: &str = "xmpRights:Marked";
/// Image regions, which RawStride does not write.
const IMAGE_REGION: &str = "Iptc4xmpExt:ImageRegion";
/// The most places that an exponent moves the point of a coordinate. ExifTool gives far fewer.
const MAX_EXPONENT: usize = 400;

/// What a write plan changes in a sidecar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SidecarChanges {
    /// The plan is for a file with its metadata in it, or was not made for a sidecar.
    #[default]
    NotForSidecar,
    /// Every change, in the order of ExifTool's arguments; none when nothing is changed.
    Given(Vec<SidecarChange>),
    /// Some cannot be given, so ExifTool is to make the whole write (Q-E24).
    CannotBeGiven {
        reasons: Vec<NotGiven>,
        /// The others.
        given: Vec<SidecarChange>,
    },
}

/// The change of one property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidecarChange {
    /// As the property table names it, for example `xmp:Rating`.
    pub property: &'static str,
    /// The new value, or `None` when the property is removed.
    pub value: Option<NewValue>,
    /// For a structure or a list of them: the sidecar's own as it was read, and the numbers of the
    /// entries in `value`. Without numbers nothing is known of where they come from, and all their
    /// fields are given as new. The same holds for a list inside an entry that has a number, when
    /// the entry's `fields` do not name the list and it is not given as kept.
    pub origin: Option<ListOrigin>,
}

impl SidecarChange {
    /// The change as [`crate::sidecar_build`] takes it. For a structure in a sidecar that has the
    /// property, `origin` must be settled against the file first ([`crate::sidecar_settle`]).
    pub fn as_change(&self) -> Change<'_> {
        Change {
            property: self.property,
            action: match &self.value {
                Some(value) => Action::SetValue(value),
                None => Action::Remove,
            },
        }
    }
}

/// A property whose new value cannot be given, and why.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotGiven {
    pub property: &'static str,
    pub reason: NotGivenReason,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotGivenReason {
    /// Image regions that get a value.
    ImageRegion,
    /// A structure, or a list of them, whose value in the sidecar the reading refused.
    Refused,
    /// An empty text, or a list, a text in languages or a new entry with nothing in it.
    Empty,
    /// An empty item in a list.
    EmptyItem,
    /// A coordinate or an altitude outside its range, or not a plain decimal number.
    Position,
    /// The value is not of the kind the property table gives the property.
    OtherKind,
}

type Given = Result<Option<NewValue>, NotGivenReason>;

impl SidecarChanges {
    /// No changes yet, for a file whose metadata is in a sidecar or not.
    pub(crate) fn new(in_sidecar: bool) -> Self {
        if in_sidecar {
            Self::Given(Vec::new())
        } else {
            Self::NotForSidecar
        }
    }

    /// Adds what the write changes.
    pub(crate) fn add(&mut self, write: &XmpWrite<'_>) {
        if *self == Self::NotForSidecar {
            return;
        }
        match *write {
            XmpWrite::Property {
                def, value, origin, ..
            } => {
                if let ValueKind::Struct(name) = def.kind {
                    let nothing = ListOrigin::default();
                    self.add_structures(def, name, value, origin.unwrap_or(&nothing));
                    return;
                }
                self.add_one(
                    def.xmp_id,
                    value.map(|value| value_of(def, value)).transpose(),
                );
            }
            XmpWrite::HierarchicalSubject(value) => {
                let value = value.map(|value| match value {
                    Value::List(items) => list_of(items),
                    _ => Err(NotGivenReason::OtherKind),
                });
                self.add_one("lr:hierarchicalSubject", value.transpose());
            }
            XmpWrite::RatingPercent(percent) => {
                let value = percent.map(|percent| NewValue::Text(percent.to_string()));
                self.add_one("xmp:RatingPercent", Ok(value));
            }
            XmpWrite::Position(change) => self.add_position(change),
            XmpWrite::Orientation(orientation) => {
                let value = NewValue::Text(orientation.to_string());
                self.add_one("tiff:Orientation", Ok(Some(value)));
            }
            XmpWrite::CaptureTime(time, date) => {
                self.add_one(time.property(), Ok(Some(NewValue::Text(date.to_xmp()))));
            }
        }
    }

    fn add_structures(
        &mut self,
        def: &'static PropertyDef,
        name: &str,
        value: Option<&Value>,
        origin: &ListOrigin,
    ) {
        let given = structures_of(def, name, value, origin);
        let (given, numbers) = match given {
            Ok((value, numbers)) => (Ok(value), numbers),
            Err(reason) => (Err(reason), None),
        };
        let is_given = given.is_ok();
        self.add_one(def.xmp_id, given);
        if let Self::Given(changes) | Self::CannotBeGiven { given: changes, .. } = self
            && let Some(last) = changes.last_mut().filter(|_| is_given)
        {
            last.origin = Some(ListOrigin {
                read: origin.read.clone(),
                numbers,
                is_cleared: origin.is_cleared,
            });
        }
    }

    fn add_one(&mut self, property: &'static str, given: Given) {
        match (&mut *self, given) {
            (Self::Given(given) | Self::CannotBeGiven { given, .. }, Ok(value)) => {
                given.push(SidecarChange {
                    property,
                    value,
                    origin: None,
                });
            }
            (Self::Given(changes), Err(reason)) => {
                *self = Self::CannotBeGiven {
                    reasons: vec![NotGiven { property, reason }],
                    given: std::mem::take(changes),
                };
            }
            (Self::CannotBeGiven { reasons, .. }, Err(reason)) => {
                reasons.push(NotGiven { property, reason });
            }
            (Self::NotForSidecar, _) => {}
        }
    }

    fn add_position(&mut self, change: &PositionChange) {
        let (latitude, longitude, altitude) = match change {
            PositionChange::Set(position) => (
                Some(coordinate(&position.latitude, MAX_LATITUDE, ["N", "S"])),
                Some(coordinate(&position.longitude, MAX_LONGITUDE, ["E", "W"])),
                position.altitude.as_deref().zip(position.altitude_parts()),
            ),
            PositionChange::Remove => (None, None, None),
        };
        self.add_one(GPS_LATITUDE, latitude.transpose());
        self.add_one(GPS_LONGITUDE, longitude.transpose());
        let (altitude, reference) = altitude
            .map(|(altitude, (_, reference))| (altitude_of(altitude), reference.to_owned()))
            .unzip();
        self.add_one(GPS_ALTITUDE, altitude.transpose());
        self.add_one(GPS_ALTITUDE_REF, Ok(reference.map(NewValue::Text)));
    }
}

/// The value of a structure or a list of them, and the numbers of its entries.
pub(crate) fn structures_of(
    def: &PropertyDef,
    name: &str,
    value: Option<&Value>,
    origin: &ListOrigin,
) -> Result<(Option<NewValue>, Option<Numbers>), NotGivenReason> {
    if let Some(value) = value {
        check_kind(def.xmp_id, def.kind, def.occurrence, value)
            .map_err(|_| NotGivenReason::OtherKind)?;
        if def.xmp_id == IMAGE_REGION {
            return Err(NotGivenReason::ImageRegion);
        }
        if origin.read.as_ref().is_some_and(|read| read.is_refused) {
            return Err(NotGivenReason::Refused);
        }
    }
    let list = EntryList {
        def: properties::struct_def(name).ok_or(NotGivenReason::OtherKind)?,
        entries: entries_in(value),
        olds: Some(origin.olds()),
        numbers: origin.numbers.as_ref(),
        is_created: def.xmp_id == LOCATION_CREATED,
    };
    let (entries, numbers) = list.given()?;
    let value = match def.occurrence {
        // It is always the structure in the file, so its number says nothing new.
        Occurrence::Single => entries
            .into_iter()
            .next()
            .map(|entry| NewValue::Structure(entry.fields)),
        Occurrence::Multi => (!entries.is_empty()).then_some(NewValue::Structures(entries)),
    };
    Ok((value, numbers))
}

pub(crate) fn entries_in(value: Option<&Value>) -> &[StructValue] {
    match value {
        Some(Value::Struct(entry)) => std::slice::from_ref(entry),
        Some(Value::StructList(entries)) => entries,
        _ => &[],
    }
}

/// The fields of an entry, and what is known of the lists in it.
type GivenFields = (Vec<NewField>, Vec<(String, FieldOrigin)>);

/// A list of structures that is to be given, or a single structure.
struct EntryList<'a> {
    def: &'static StructDef,
    entries: &'a [StructValue],
    /// The old entries; `None` when it is not known which they are.
    olds: Option<&'a [EntryRead]>,
    numbers: Option<&'a Numbers>,
    is_created: bool,
}

impl EntryList<'_> {
    /// The entries, with the old ones that are kept without showing a text, and their numbers.
    fn given(&self) -> Result<(Vec<NewEntry>, Option<Numbers>), NotGivenReason> {
        let count = self.entries.len();
        let all_new;
        let olds = self.olds.unwrap_or_default();
        let numbers = if self.olds.is_some_and(<[_]>::is_empty) {
            all_new = Numbers::all_new(count);
            Some(&all_new)
        } else {
            self.numbers
                .filter(|numbers| self.olds.is_some() && numbers.fit(count, olds, self.is_created))
        };
        let mut entries = Vec::with_capacity(count);
        let mut given = Vec::with_capacity(count);
        for (index, entry) in self.entries.iter().enumerate() {
            let number = numbers.and_then(|numbers| numbers.entries.get(index));
            let from = number.and_then(|number| number.from);
            let old = from.and_then(|from| olds.get(from));
            let (fields, inner) = self.fields_of(entry, number, old)?;
            if fields.is_empty() && old.is_none() {
                return Err(NotGivenReason::Empty);
            }
            entries.push(NewEntry { from, fields });
            given.push(EntryNumber {
                from,
                fields: inner,
            });
        }
        let Some(numbers) = numbers else {
            return Ok((entries, None));
        };
        let mut given = Numbers {
            entries: given,
            removed: numbers.removed.clone(),
        };
        // From the last to the first, so that several in a row keep their order.
        for (number, old) in olds.iter().enumerate().rev() {
            if given.has(number) || given.removed.contains(&number) || !self.is_kept(old) {
                continue;
            }
            // Before the one that followed it, of those that are left.
            let next = (number + 1..olds.len()).find(|next| given.has(*next));
            let place = entries
                .iter()
                .position(|entry| next.is_some() && entry.from == next)
                .unwrap_or(entries.len());
            let kept = |(id, _): &(String, _)| NewField {
                name: id.clone(),
                value: FieldValue::Kept,
            };
            entries.insert(
                place,
                NewEntry {
                    from: Some(number),
                    fields: old.empty.iter().map(kept).collect(),
                },
            );
            given.entries.insert(place, EntryNumber::old(number));
        }
        Ok((entries, Some(given)))
    }

    /// Whether an old entry that shows no text, and that nobody removed, is kept. A place with only
    /// a position is there for that alone: the position was removed, or it is in another entry now.
    fn is_kept(&self, old: &EntryRead) -> bool {
        old.has_more() || !has_texts(&old.value, false)
    }

    /// The fields of one entry, and what is known of the lists in it.
    fn fields_of(
        &self,
        entry: &StructValue,
        number: Option<&EntryNumber>,
        old: Option<&EntryRead>,
    ) -> Result<GivenFields, NotGivenReason> {
        let mut fields = Vec::new();
        let mut inner = Vec::new();
        for field in self.def.fields {
            let id = field.xmp_id;
            let new = field_of(entry, id);
            let known = number.and_then(|number| number.field(id));
            let value = if old.is_some_and(|old| is_as_read(old, id, new, known)) {
                FieldValue::Kept
            } else if let ValueKind::Struct(name) = field.kind {
                let numbers = match known {
                    Some(FieldOrigin::List(numbers)) => Some(numbers),
                    _ => None,
                };
                if new.is_none() && numbers.is_none() {
                    continue;
                }
                let list = EntryList {
                    def: properties::struct_def(name).ok_or(NotGivenReason::OtherKind)?,
                    entries: entries_in(new),
                    // A new entry has no old ones in it. Of one that nothing is known of, nothing
                    // is known of these either.
                    olds: number.map(|_| old.map_or(&[][..], |old| old.list(id))),
                    numbers,
                    is_created: false,
                };
                let (entries, numbers) = list.given()?;
                inner.extend(numbers.map(|numbers| (id.to_owned(), FieldOrigin::List(numbers))));
                if entries.is_empty() {
                    continue;
                }
                FieldValue::Set(match field.occurrence {
                    Occurrence::Single => NewValue::Structure(
                        entries.into_iter().flat_map(|entry| entry.fields).collect(),
                    ),
                    Occurrence::Multi => NewValue::Structures(entries),
                })
            } else if let Some(new) = new {
                FieldValue::Set(field_value_of(field, new)?)
            } else {
                continue;
            };
            fields.push(NewField {
                name: id.to_owned(),
                value,
            });
        }
        Ok((fields, inner))
    }
}

/// Whether nobody edited the field: it is as it was read. One that was empty or could not be read
/// is so when it still has no content.
pub(crate) fn is_as_read(
    old: &EntryRead,
    id: &str,
    new: Option<&Value>,
    known: Option<&FieldOrigin>,
) -> bool {
    let was = old.field(id);
    let is_same = match new {
        Some(new) if was == Some(new) => true,
        Some(new) => !has_content(new) && old.is_empty_field(id),
        None => old.is_empty_field(id),
    };
    match known {
        None => is_same,
        Some(FieldOrigin::AsRead) => was.is_some(),
        Some(FieldOrigin::Removed) => is_same && new.is_some(),
        Some(FieldOrigin::List(numbers)) => {
            is_same && *numbers == Numbers::as_read(old.list(id).len())
        }
    }
}

/// The value of a structure's field, which is not itself a structure, in XMP's form.
pub(crate) fn field_value_of(field: &FieldDef, value: &Value) -> Result<NewValue, NotGivenReason> {
    match (field.xmp_id, value) {
        (GPS_LATITUDE, Value::Number(text)) => {
            coordinate(&without_exponent(text)?, MAX_LATITUDE, ["N", "S"])
        }
        (GPS_LONGITUDE, Value::Number(text)) => {
            coordinate(&without_exponent(text)?, MAX_LONGITUDE, ["E", "W"])
        }
        // Its sign is the field beside it.
        (GPS_ALTITUDE, Value::Number(text)) if !text.starts_with('-') => {
            altitude_of(&without_exponent(text)?)
        }
        (GPS_ALTITUDE_REF, Value::Number(text)) if text == "0" || text == "1" => text_of(text),
        (GPS_ALTITUDE | GPS_ALTITUDE_REF, _) => Err(NotGivenReason::Position),
        (LICENSOR_TELEPHONE_TYPE_1 | LICENSOR_TELEPHONE_TYPE_2, Value::Text(text)) => {
            // ExifTool leaves out a code that is not in its list.
            match plus_code(text) {
                "" => Err(NotGivenReason::Empty),
                code if is_choice(field.xmp_id, code) => {
                    Ok(NewValue::Text(format!("{PLUS_PREFIX}{code}")))
                }
                _ => Err(NotGivenReason::OtherKind),
            }
        }
        // The whole structure is written, so every language of the text is.
        (_, Value::LangAlt(lang_alt)) => {
            let texts = lang_alt.entries();
            if texts.is_empty() || texts.iter().any(|(_, text)| text.is_empty()) {
                return Err(NotGivenReason::Empty);
            }
            Ok(NewValue::Languages(texts.to_vec()))
        }
        _ => value_in(field.xmp_id, field.kind, field.occurrence, value),
    }
}

/// The value of a property of the table, which is not a structure, in XMP's form.
fn value_of(def: &PropertyDef, value: &Value) -> Result<NewValue, NotGivenReason> {
    value_in(def.xmp_id, def.kind, def.occurrence, value)
}

/// A PLUS code without the address in front of it.
fn plus_code(text: &str) -> &str {
    text.trim_start_matches(PLUS_PREFIX)
}

fn value_in(
    id: &str,
    kind: ValueKind,
    occurrence: Occurrence,
    value: &Value,
) -> Result<NewValue, NotGivenReason> {
    check_kind(id, kind, occurrence, value).map_err(|_| NotGivenReason::OtherKind)?;
    match value {
        Value::Text(text) if PLUS_PROPERTIES.contains(&id) => match plus_code(text) {
            "" => Err(NotGivenReason::Empty),
            code => Ok(NewValue::Text(format!("{PLUS_PREFIX}{code}"))),
        },
        // ExifTool makes `True` or `False` of any other text.
        Value::Text(text) if id == MARKED && text != "True" && text != "False" => {
            Err(NotGivenReason::OtherKind)
        }
        Value::Number(text) => number_of(id, kind, text).map(NewValue::Text),
        Value::Text(text) => text_of(text),
        Value::Date(date) => text_of(&date.to_xmp()),
        Value::LangAlt(lang_alt) => match default_entry(lang_alt) {
            Some((_, "")) | None => Err(NotGivenReason::Empty),
            Some((language, text)) => Ok(NewValue::Languages(vec![(
                language.unwrap_or(X_DEFAULT).to_owned(),
                text.to_owned(),
            )])),
        },
        Value::List(items) => {
            let list = list_of(items)?;
            if matches!(kind, ValueKind::Integer | ValueKind::Number) {
                items
                    .iter()
                    .try_for_each(|item| number_of(id, kind, item).map(drop))?;
            }
            Ok(list)
        }
        Value::Struct(_) | Value::StructList(_) => Err(NotGivenReason::OtherKind),
    }
}

/// The number as its text. One that ExifTool refuses cannot be given: with a space at an end, or,
/// in a list, not of the property's kind.
fn number_of(id: &str, kind: ValueKind, text: &str) -> Result<String, NotGivenReason> {
    let number = Value::Number(text.to_owned());
    let is_number = check_kind(id, kind, Occurrence::Single, &number).is_ok();
    if !is_number || text.trim() != text {
        return Err(NotGivenReason::OtherKind);
    }
    Ok(text.to_owned())
}

fn text_of(text: &str) -> Result<NewValue, NotGivenReason> {
    if text.is_empty() {
        return Err(NotGivenReason::Empty);
    }
    Ok(NewValue::Text(text.to_owned()))
}

fn list_of(items: &[String]) -> Result<NewValue, NotGivenReason> {
    if items.is_empty() {
        return Err(NotGivenReason::Empty);
    }
    if items.iter().any(String::is_empty) {
        return Err(NotGivenReason::EmptyItem);
    }
    Ok(NewValue::List(items.to_vec()))
}

/// The digits before and after the point of a number that an edit accepts, the first without
/// leading zeros.
fn digits_of(text: &str, max: f64) -> Result<(&str, &str), NotGivenReason> {
    if !is_position_number(text, max) {
        return Err(NotGivenReason::Position);
    }
    let digits = text.trim_start_matches(['-', '+']);
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
    Ok((whole.trim_start_matches('0'), decimals))
}

/// A number as ExifTool gives it, for example `5e-05`, with the point moved instead of the exponent
/// and every digit kept.
fn without_exponent(text: &str) -> Result<Cow<'_, str>, NotGivenReason> {
    let Some((number, exponent)) = text.split_once(['e', 'E']) else {
        return Ok(Cow::Borrowed(text));
    };
    let exponent: i32 = exponent.parse().map_err(|_| NotGivenReason::Position)?;
    let places = usize::try_from(exponent.unsigned_abs()).unwrap_or(usize::MAX);
    let digits = number.trim_start_matches(['-', '+']);
    let sign = number.strip_suffix(digits).unwrap_or_default();
    let (whole, decimals) = digits.split_once('.').unwrap_or((digits, ""));
    let is_number = |digits: &str| digits.bytes().all(|digit| digit.is_ascii_digit());
    if places > MAX_EXPONENT
        || (whole.is_empty() && decimals.is_empty())
        || !is_number(whole)
        || !is_number(decimals)
    {
        return Err(NotGivenReason::Position);
    }
    let width = places + 1;
    let (whole, decimals) = if exponent < 0 {
        let whole = format!("{whole:0>width$}");
        let (whole, moved) = whole.split_at(whole.len() - places);
        (whole.to_owned(), format!("{moved}{decimals}"))
    } else {
        let decimals = format!("{decimals:0<places$}");
        let (moved, decimals) = decimals.split_at(places);
        (format!("{whole}{moved}"), decimals.to_owned())
    };
    let point = if decimals.is_empty() { "" } else { "." };
    Ok(Cow::Owned(format!("{sign}{whole}{point}{decimals}")))
}

/// Decimal degrees as degrees, a comma, minutes with decimals and the direction, with every digit
/// of the number. Zero has the first direction.
fn coordinate(text: &str, max: f64, directions: [&str; 2]) -> Result<NewValue, NotGivenReason> {
    let (degrees, decimals) = digits_of(text, max)?;
    // Sixty times the decimals, from the last digit to the first. What is left over is the whole
    // minutes.
    let mut minutes = 0;
    let mut digits: Vec<char> = Vec::with_capacity(decimals.len());
    for digit in decimals.chars().rev() {
        minutes += digit.to_digit(10).ok_or(NotGivenReason::Position)? * 60;
        digits.extend(char::from_digit(minutes % 10, 10));
        minutes /= 10;
    }
    let digits: String = digits.iter().rev().collect();
    let digits = match digits.trim_end_matches('0') {
        "" => "0",
        digits => digits,
    };
    let is_zero = degrees.is_empty() && decimals.bytes().all(|digit| digit == b'0');
    let [positive, negative] = directions;
    let direction = if text.starts_with('-') && !is_zero {
        negative
    } else {
        positive
    };
    let degrees = if degrees.is_empty() { "0" } else { degrees };
    Ok(NewValue::Text(format!(
        "{degrees},{minutes}.{digits}{direction}"
    )))
}

/// The size of an altitude as a whole number over a power of ten, both within 32 bits, with the
/// most decimals that fit, rounded to the nearest.
fn altitude_of(text: &str) -> Result<NewValue, NotGivenReason> {
    let (whole, decimals) = digits_of(text, MAX_ALTITUDE)?;
    let most = decimals.len().min(9);
    (0..=most)
        .rev()
        .find_map(|count| {
            let (kept, rest) = decimals.split_at_checked(count)?;
            let number: u64 = format!("0{whole}{kept}").parse().ok()?;
            let is_up = rest.bytes().next().is_some_and(|digit| digit >= b'5');
            let over = u32::try_from(number + u64::from(is_up)).ok()?;
            Some(NewValue::Text(format!("{over}/1{:0<count$}", "")))
        })
        .ok_or(NotGivenReason::Position)
}
