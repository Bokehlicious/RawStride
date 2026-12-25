//! What a write plan changes in a sidecar, in RawStride's own form: each property and its value as
//! XMP writes it (ADR 0032 §4 H2, Q-E24, Q-E27). Nothing uses it yet.
//!
//! The values are made beside ExifTool's arguments: both come from the same `XmpWrite`, and the
//! value is taken before anything is escaped for ExifTool. One property that cannot be given stops
//! the whole write from being given.
//!
//! The form of a position is from the XMP specification, Part 2 (its type GPSCoordinate).

#[cfg(test)]
pub(crate) mod tests;

use crate::edit::{MAX_ALTITUDE, MAX_LATITUDE, MAX_LONGITUDE, is_position_number};
use crate::properties::{Occurrence, PropertyDef, ValueKind};
use crate::sidecar_build::{Action, Change, NewValue};
use crate::value::{
    GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LATITUDE, GPS_LONGITUDE, PositionChange, Value, check_kind,
};
use crate::vocabulary::{PLUS_PREFIX, PLUS_PROPERTIES};
use crate::write_plan::{X_DEFAULT, XmpWrite, default_entry};

/// Copyrighted: `True` or `False`.
const MARKED: &str = "xmpRights:Marked";

/// What a write plan changes in a sidecar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum SidecarChanges {
    /// The plan is for a file with its metadata in it, or was not made for a sidecar.
    #[default]
    NotForSidecar,
    /// Every change, in the order of ExifTool's arguments; none when nothing is changed.
    Given(Vec<SidecarChange>),
    /// These cannot be given, so ExifTool is to make the whole write (Q-E24).
    CannotBeGiven(Vec<NotGiven>),
}

/// The change of one property.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SidecarChange {
    /// As the property table names it, for example `xmp:Rating`.
    pub property: &'static str,
    /// The new value, or `None` when the property is removed.
    pub value: Option<NewValue>,
}

impl SidecarChange {
    /// The change as [`crate::sidecar_build`] takes it.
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
    /// A structure, or a list of them, that gets a value.
    Structure,
    /// An empty text, or a list or a text in languages with nothing in it.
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
            XmpWrite::Property { def, value, .. } => {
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

    fn add_one(&mut self, property: &'static str, given: Given) {
        match (&mut *self, given) {
            (Self::Given(changes), Ok(value)) => changes.push(SidecarChange { property, value }),
            (Self::Given(_), Err(reason)) => {
                *self = Self::CannotBeGiven(vec![NotGiven { property, reason }]);
            }
            (Self::CannotBeGiven(all), Err(reason)) => all.push(NotGiven { property, reason }),
            (Self::CannotBeGiven(_), Ok(_)) | (Self::NotForSidecar, _) => {}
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

/// The value of a property of the table in XMP's form.
fn value_of(def: &PropertyDef, value: &Value) -> Result<NewValue, NotGivenReason> {
    check_kind(def.xmp_id, def.kind, def.occurrence, value)
        .map_err(|_| NotGivenReason::OtherKind)?;
    match value {
        Value::Text(text) if PLUS_PROPERTIES.contains(&def.xmp_id) => {
            match text.trim_start_matches(PLUS_PREFIX) {
                "" => Err(NotGivenReason::Empty),
                code => Ok(NewValue::Text(format!("{PLUS_PREFIX}{code}"))),
            }
        }
        // ExifTool makes `True` or `False` of any other text.
        Value::Text(text) if def.xmp_id == MARKED && text != "True" && text != "False" => {
            Err(NotGivenReason::OtherKind)
        }
        Value::Number(text) => number_of(def, text).map(NewValue::Text),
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
            if matches!(def.kind, ValueKind::Integer | ValueKind::Number) {
                items
                    .iter()
                    .try_for_each(|item| number_of(def, item).map(drop))?;
            }
            Ok(list)
        }
        Value::Struct(_) | Value::StructList(_) => Err(NotGivenReason::Structure),
    }
}

/// The number as its text. One that ExifTool refuses cannot be given: with a space at an end, or,
/// in a list, not of the property's kind.
fn number_of(def: &PropertyDef, text: &str) -> Result<String, NotGivenReason> {
    let number = Value::Number(text.to_owned());
    let is_number = check_kind(def.xmp_id, def.kind, Occurrence::Single, &number).is_ok();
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
