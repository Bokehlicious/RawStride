//! The metadata value model (ADR 0007 §3, §8, §10).
//!
//! - **One model keyed by the XMP id** (§3): a [`Metadata`] holds one [`PropertyValue`] per IPTC
//!   property, keyed by the property's XMP id from [`crate::properties`]. IIM datasets and Exif tags
//!   are only representations; each value carries the [`Origin`] it was read from.
//! - **Value types follow the spec** (§3): a value must fit the kind and occurrence of its property
//!   in the property table, and inside a structure every field must fit its field definition, at
//!   any depth.
//! - **Lang Alt** (§8, Q7): RawStride edits only `x-default`; every other language is kept as it
//!   is, even one that held the same text as the old `x-default`. Without `x-default` the first
//!   entry is shown, with its language. Clearing removes the whole property, all languages.
//! - **Cardinalities** (§8): the limits of [`crate::properties::max_entries`] apply to edits only;
//!   everything that is read is kept.
//! - **Clearing is always explicit** (§10): an edit with an empty value is an error; a property is
//!   removed only through [`Metadata::clear`].
//!
//! Conflicts are data only here; filling them is the reconciliation step (I5).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use crate::date::IptcDate;
use crate::properties::{self, Occurrence, ValueKind};
use crate::sidecar_entries::{
    EntriesRead, EntryNumber, EntryRead, FieldOrigin, ListOrigin, Numbers,
};

/// The language of the default entry of a Lang Alt value.
const X_DEFAULT: &str = "x-default";

pub(crate) const GPS_ALTITUDE: &str = "exif:GPSAltitude";
pub(crate) const GPS_ALTITUDE_REF: &str = "exif:GPSAltitudeRef";
pub(crate) const GPS_LONGITUDE: &str = "exif:GPSLongitude";
pub(crate) const GPS_LATITUDE: &str = "exif:GPSLatitude";
/// The position fields of a Location, in property table order (ADR 0007 §6.7).
pub(crate) const LOCATION_POSITION: [&str; 4] =
    [GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LONGITUDE, GPS_LATITUDE];

/// A position read from an image's metadata (ADR 0007 §6.7).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    /// Latitude in signed decimal degrees, as plain decimal text.
    pub latitude: String,
    /// Longitude in signed decimal degrees, as plain decimal text.
    pub longitude: String,
    /// Altitude in signed metres, as plain decimal text.
    pub altitude: Option<String>,
    pub source: PositionSource,
}

impl Position {
    /// The nonnegative altitude and its reference, as stored in XMP.
    pub(crate) fn altitude_parts(&self) -> Option<(&str, &str)> {
        let altitude = self.altitude.as_deref()?;
        let amount = altitude.trim_start_matches(['-', '+']);
        let below_sea =
            altitude.starts_with('-') && amount.bytes().any(|b| matches!(b, b'1'..=b'9'));
        Some((amount, if below_sea { "1" } else { "0" }))
    }
}

/// The representation from which the position was read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionSource {
    /// The top-level GPS tags in primary XMP.
    Xmp,
    /// The first entry of Location Created.
    LocationCreated,
    /// The camera's Exif GPS tags.
    Camera,
}

/// Whether an image's position is the camera's or was added (ADR 0028 L-Q17, L4-Q3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PositionOrigin {
    Camera,
    Added,
}

/// The origin of the position read from the file, `None` without one. A position in XMP that is
/// the same as the camera's is the camera's. A position change not yet saved is not looked at.
pub fn position_origin(metadata: &Metadata) -> Option<PositionOrigin> {
    let position = metadata.position()?;
    let camera = position.source == PositionSource::Camera
        || metadata
            .camera_position()
            .is_some_and(|camera| same_position(position, camera));
    Some(if camera {
        PositionOrigin::Camera
    } else {
        PositionOrigin::Added
    })
}

/// The largest coordinate difference in degrees that counts as the same position (§6.7).
const SAME_COORDINATES_DEGREES: f64 = 0.0001;

/// Tests whether latitude and longitude each differ by at most 0.0001°. Altitude is ignored.
pub fn same_position(a: &Position, b: &Position) -> bool {
    same_coordinate(&a.latitude, &b.latitude) && same_coordinate(&a.longitude, &b.longitude)
}

pub(crate) fn same_coordinate(a: &str, b: &str) -> bool {
    match (a.trim().parse::<f64>(), b.trim().parse::<f64>()) {
        (Ok(a), Ok(b)) => (a - b).abs() <= SAME_COORDINATES_DEGREES,
        _ => false,
    }
}

/// Where a value came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Origin {
    /// XMP embedded in the image file.
    XmpEmbedded,
    /// An XMP sidecar next to the image file.
    XmpSidecar,
    /// An IIM (IPTC-IIM) dataset.
    Iim,
    /// An Exif tag.
    Exif,
    /// Changed by the user in RawStride.
    Edited,
}

/// A Lang Alt value: `(language, text)` entries in file order (ADR 0007 §8).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LangAlt {
    entries: Vec<(String, String)>,
}

impl LangAlt {
    /// The entries in file order. Languages are compared without regard to case; a repeated
    /// language keeps its first entry.
    pub fn from_entries(entries: Vec<(String, String)>) -> LangAlt {
        let mut kept: Vec<(String, String)> = Vec::with_capacity(entries.len());
        for (language, text) in entries {
            if !kept
                .iter()
                .any(|(seen, _)| seen.eq_ignore_ascii_case(&language))
            {
                kept.push((language, text));
            }
        }
        LangAlt { entries: kept }
    }

    /// The entries in file order.
    pub fn entries(&self) -> &[(String, String)] {
        &self.entries
    }

    /// Sets the text of `x-default` (Q7): if it exists only its text changes; otherwise it is
    /// inserted first. Every other entry stays as it is, including one that held the same text as
    /// the old `x-default`. An empty text or one of only spaces is `ValueError::Empty`; clearing
    /// goes through [`Metadata::clear`].
    pub fn set_default(&mut self, text: &str) -> Result<(), ValueError> {
        if is_empty_text(text) {
            return Err(ValueError::Empty(X_DEFAULT.to_string()));
        }
        match self
            .entries
            .iter_mut()
            .find(|(language, _)| language.eq_ignore_ascii_case(X_DEFAULT))
        {
            Some((_, old)) => *old = text.to_string(),
            None => self
                .entries
                .insert(0, (X_DEFAULT.to_string(), text.to_string())),
        }
        Ok(())
    }

    /// The text to show (§8 reading rule): the `x-default` text with `None`; without `x-default`
    /// the first entry with `Some(language)`; `None` when there is no entry.
    pub fn display(&self) -> Option<(&str, Option<&str>)> {
        if let Some((_, text)) = self
            .entries
            .iter()
            .find(|(language, _)| language.eq_ignore_ascii_case(X_DEFAULT))
        {
            return Some((text.as_str(), None));
        }
        self.entries
            .first()
            .map(|(language, text)| (text.as_str(), Some(language.as_str())))
    }
}

/// A value of a property or a structure field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// Text, URI, URL and the `Any` field of an image region.
    Text(String),
    /// A Lang Alt value.
    LangAlt(LangAlt),
    /// A `Multi` property or field that is not a structure; Seq or Bag from
    /// [`properties::list_kind`] / [`properties::field_list_kind`].
    List(Vec<String>),
    /// A date, possibly truncated.
    Date(IptcDate),
    /// A number, the text exactly as read, so a rating keeps its full precision (§2.9, §8).
    Number(String),
    /// A `Single` structure.
    Struct(StructValue),
    /// A `Multi` structure.
    StructList(Vec<StructValue>),
}

/// The fields of a structure, keyed by the field's XMP id, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StructValue {
    pub fields: Vec<(String, Value)>,
}

/// A value and where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PropertyValue {
    pub value: Value,
    pub origin: Origin,
}

/// The rule that decided a conflict between representations (ADR 0007 §5.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ConflictRule {
    /// The XMP value was used.
    Xmp,
    /// The IIM value was used.
    Iim,
    /// The Exif value was used.
    Exif,
    /// No rule applies: the user decides.
    Open,
}

/// Different values of one property in different representations. Data only; filling it is I5.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Conflict {
    /// The property's XMP id.
    pub property: String,
    pub values: Vec<(Origin, Value)>,
    pub rule: ConflictRule,
}

/// Why a value was not accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValueError {
    /// The XMP id is not in the property table.
    UnknownProperty(String),
    /// The value does not fit the kind of the property or field. `property` is the XMP id, or for
    /// a field inside a structure the path of XMP ids separated by `/`.
    Kind { property: String, expected: String },
    /// An edit with more entries than the property allows.
    TooMany { property: String, max: usize },
    /// An edit with an empty value, or one of only spaces; holds the property.
    Empty(String),
}

impl fmt::Display for ValueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ValueError::UnknownProperty(property) => write!(f, "unknown property {property}"),
            ValueError::Kind { property, expected } => {
                write!(f, "{property}: expected {expected}")
            }
            ValueError::TooMany { property, max } => {
                write!(f, "{property}: at most {max} entries are allowed")
            }
            ValueError::Empty(property) => {
                write!(
                    f,
                    "{property}: the value is empty (clear the property instead)"
                )
            }
        }
    }
}

impl std::error::Error for ValueError {}

/// The metadata of one image: values keyed by XMP id, the conflicts, and the changed properties.
/// Two are the same when they show the same: the sidecar's own structures and where the entries of
/// a changed list come from are not compared.
#[derive(Clone, Default)]
pub struct Metadata {
    values: BTreeMap<String, PropertyValue>,
    conflicts: Vec<Conflict>,
    changed: BTreeSet<String>,
    /// The list properties whose items have qualifiers in the file (ADR 0007 §8), by XMP id.
    qualified: BTreeSet<String>,
    position: Option<Box<Position>>,
    /// The usable position in the camera's Exif GPS, whichever position was selected.
    camera_position: Option<Box<Position>>,
    has_xmp_gps: bool,
    /// Position fields before the reader fills or replaces them from GPS.
    stored_location_position: Option<Box<StructValue>>,
    position_change: Option<PositionChange>,
    structures: Box<Structures>,
}

/// What [`Metadata`] keeps beside the values of the structures and the lists of them.
#[derive(Clone, Default)]
struct Structures {
    /// Each one as the sidecar has it, by XMP id.
    read: BTreeMap<String, Arc<EntriesRead>>,
    /// What an edit said of where the entries of a changed one come from.
    origins: BTreeMap<String, ListOrigin>,
    /// An edit removed the image's position, also when there was none, or only in Location
    /// Created.
    is_position_removed: bool,
}

impl PartialEq for Metadata {
    fn eq(&self, other: &Self) -> bool {
        // Every field is named, so that a new one is not forgotten.
        let Self {
            values,
            conflicts,
            changed,
            qualified,
            position,
            camera_position,
            has_xmp_gps,
            stored_location_position,
            position_change,
            structures: _,
        } = self;
        *values == other.values
            && *conflicts == other.conflicts
            && *changed == other.changed
            && *qualified == other.qualified
            && *position == other.position
            && *camera_position == other.camera_position
            && *has_xmp_gps == other.has_xmp_gps
            && *stored_location_position == other.stored_location_position
            && *position_change == other.position_change
    }
}

impl Eq for Metadata {}

impl fmt::Debug for Metadata {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // Keep the read representation independent of the bookkeeping for later writes.
        let mut debug = f.debug_struct("Metadata");
        debug
            .field("values", &self.values)
            .field("conflicts", &self.conflicts)
            .field("changed", &self.changed)
            .field("qualified", &self.qualified)
            .field("position", &self.position)
            .field("has_xmp_gps", &self.has_xmp_gps);
        if let Some(position) = &self.camera_position {
            debug.field("camera_position", position);
        }
        if let Some(change) = &self.position_change {
            debug.field("position_change", change);
        }
        debug.finish()
    }
}

/// An explicit edit waiting to be written to the top-level XMP GPS tags.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PositionChange {
    Set(Box<Position>),
    Remove,
}

impl Metadata {
    pub fn new() -> Metadata {
        Metadata::default()
    }

    /// The position selected during the read.
    pub fn position(&self) -> Option<&Position> {
        self.position.as_deref()
    }

    /// The camera's own position, also when another position was selected during the read.
    pub fn camera_position(&self) -> Option<&Position> {
        self.camera_position.as_deref()
    }

    /// Whether primary XMP held any top-level GPS tag, usable or otherwise.
    pub fn has_xmp_gps(&self) -> bool {
        self.has_xmp_gps
    }

    /// The explicit position change, if any.
    pub fn position_change(&self) -> Option<&PositionChange> {
        self.position_change.as_ref()
    }

    pub(crate) fn set_position_change(&mut self, change: PositionChange) {
        self.position_change = Some(change);
    }

    pub(crate) fn stored_location_position(&self) -> Option<&StructValue> {
        self.stored_location_position.as_deref()
    }

    /// Supplies a position and GPS tag presence for metadata built by hand.
    pub fn insert_position(&mut self, position: Position, has_xmp_gps: bool) {
        self.set_position(Some(position));
        self.set_has_xmp_gps(has_xmp_gps);
    }

    pub(crate) fn set_position(&mut self, position: Option<Position>) {
        self.position = position.map(Box::new);
    }

    /// Supplies the camera's position for metadata built by hand.
    pub fn insert_camera_position(&mut self, position: Position) {
        self.set_camera_position(Some(position));
    }

    pub(crate) fn set_camera_position(&mut self, position: Option<Position>) {
        self.camera_position = position.map(Box::new);
    }

    pub(crate) fn set_has_xmp_gps(&mut self, has_xmp_gps: bool) {
        self.has_xmp_gps = has_xmp_gps;
        // The reader calls this before reconciling Location Created with either GPS source.
        self.stored_location_position = self
            .get(crate::template::LOCATION_CREATED)
            .and_then(|stored| match &stored.value {
                Value::StructList(entries) => entries.first(),
                _ => None,
            })
            .and_then(|first| {
                let fields: Vec<_> = first
                    .fields
                    .iter()
                    .filter(|(id, _)| LOCATION_POSITION.contains(&id.as_str()))
                    .cloned()
                    .collect();
                (!fields.is_empty()).then(|| Box::new(StructValue { fields }))
            });
    }

    /// A structure, or a list of them, as the image's sidecar has it, before anything from the
    /// camera, GPS or Exif was put in; `None` when the sidecar lacks it, or there is none.
    pub fn entries_read(&self, xmp_id: &str) -> Option<&Arc<EntriesRead>> {
        self.structures.read.get(xmp_id)
    }

    pub(crate) fn set_entries_read(&mut self, read: BTreeMap<String, Arc<EntriesRead>>) {
        self.structures.read = read;
    }

    /// What is known of a structure or a list of them as it is now: the sidecar's own, and where
    /// the entries come from.
    pub fn list_origin(&self, xmp_id: &str) -> ListOrigin {
        if let Some(origin) = self.structures.origins.get(xmp_id) {
            return origin.clone();
        }
        let read = self.structures.read.get(xmp_id).cloned();
        let olds = read.as_deref().map_or(&[][..], EntriesRead::numbered);
        let value = self.values.get(xmp_id).map(|stored| &stored.value);
        let count = value.map_or(0, entry_count);
        let is_edited = self.changed.contains(xmp_id);
        let is_single = matches!(value, Some(Value::Struct(_)));
        // A list with nothing at all in its entries is not read, so what is there now came from
        // elsewhere.
        let is_blank = olds.iter().all(|old| *old == EntryRead::default());
        // A single structure is always the one in the file. A list is it as long as nobody edited
        // it: GPS is put into the first entry, which stays where it is.
        let numbers = if count == 0 || olds.is_empty() || (is_blank && !is_edited) {
            Some(Numbers::all_new(count))
        } else if count == olds.len() && (is_single || !is_edited) {
            Some(Numbers::as_read(count))
        } else {
            None
        };
        ListOrigin {
            read,
            numbers,
            is_cleared: false,
        }
    }

    /// [`Metadata::list_origin`] for a write plan. That the sidecar's value was refused counts,
    /// whatever the edit read.
    pub(crate) fn planned_origin(&self, xmp_id: &str) -> ListOrigin {
        let mut origin = self.list_origin(xmp_id);
        if let Some(read) = self.structures.read.get(xmp_id)
            && read.is_refused
        {
            origin.read = Some(Arc::clone(read));
        }
        origin
    }

    /// Says where the entries of a changed property come from.
    pub(crate) fn set_list_origin(&mut self, xmp_id: &str, origin: ListOrigin) {
        self.structures.origins.insert(xmp_id.to_string(), origin);
    }

    /// Whether an edit removed the image's position, also when it had none.
    pub(crate) fn is_position_removed(&self) -> bool {
        self.structures.is_position_removed
    }

    pub(crate) fn set_position_removed(&mut self, is_removed: bool) {
        self.structures.is_position_removed = is_removed;
    }

    /// After an edit of one field of a single structure, whose `origin` was this before it: the
    /// structure is still the one it was. `removed` says that the field was removed.
    pub(crate) fn set_field_origin(
        &mut self,
        xmp_id: &str,
        mut origin: ListOrigin,
        field: &str,
        removed: bool,
    ) {
        if !self.changed.contains(xmp_id) || !self.values.contains_key(xmp_id) {
            return;
        }
        if let Some(numbers) = &mut origin.numbers {
            if numbers.entries.is_empty() {
                numbers.entries.push(EntryNumber::default());
            }
            for entry in &mut numbers.entries {
                entry.set_field(field, removed.then_some(FieldOrigin::Removed));
            }
        }
        self.set_list_origin(xmp_id, origin);
    }

    /// The value of a property.
    pub fn get(&self, xmp_id: &str) -> Option<&PropertyValue> {
        self.values.get(xmp_id)
    }

    /// The conflicts found when reading.
    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// Records a conflict (for the reconciliation, I5).
    pub fn add_conflict(&mut self, conflict: Conflict) {
        self.conflicts.push(conflict);
    }

    /// Stores a value that was read. The property must be known and the value must fit its kind;
    /// there is no cardinality limit (§8: everything read is kept). Not marked changed.
    pub fn insert_read(
        &mut self,
        xmp_id: &str,
        value: Value,
        origin: Origin,
    ) -> Result<(), ValueError> {
        let def = properties::property(xmp_id)
            .ok_or_else(|| ValueError::UnknownProperty(xmp_id.to_string()))?;
        check_kind(xmp_id, def.kind, def.occurrence, &value)?;
        self.values
            .insert(xmp_id.to_string(), PropertyValue { value, origin });
        Ok(())
    }

    /// Stores an edit: as [`Metadata::insert_read`], plus the cardinality limit (`TooMany`) and no
    /// empty value (`Empty`). The origin becomes `Edited` and the property is marked changed.
    ///
    /// A Lang Alt edit sets `x-default` (Q7) to the text the new value shows
    /// ([`LangAlt::display`]) through [`LangAlt::set_default`] on the existing value, so the other
    /// languages are kept. Without an existing Lang Alt the new value's entries are the start.
    ///
    /// It says nothing of where the entries of a list of structures come from, except that they are
    /// new after [`Metadata::clear`].
    pub fn set(&mut self, xmp_id: &str, value: Value) -> Result<(), ValueError> {
        let def = properties::property(xmp_id)
            .ok_or_else(|| ValueError::UnknownProperty(xmp_id.to_string()))?;
        check_kind(xmp_id, def.kind, def.occurrence, &value)?;
        if !has_content(&value) {
            return Err(ValueError::Empty(xmp_id.to_string()));
        }
        if let Some(max) = properties::max_entries(xmp_id)
            && entry_count(&value) > max
        {
            return Err(ValueError::TooMany {
                property: xmp_id.to_string(),
                max,
            });
        }
        let value = match value {
            Value::LangAlt(new) => {
                let text = match new.display() {
                    Some((text, _)) => text.to_string(),
                    None => return Err(ValueError::Empty(xmp_id.to_string())),
                };
                let mut lang_alt = match self.values.get(xmp_id) {
                    Some(PropertyValue {
                        value: Value::LangAlt(old),
                        ..
                    }) => old.clone(),
                    _ => new,
                };
                lang_alt
                    .set_default(&text)
                    .map_err(|_| ValueError::Empty(xmp_id.to_string()))?;
                Value::LangAlt(lang_alt)
            }
            other => other,
        };
        let before = self.structures.origins.remove(xmp_id);
        if let Some(mut origin) = before
            && (origin.is_cleared || !self.values.contains_key(xmp_id))
            && let Some(numbers) = &mut origin.numbers
        {
            numbers.entries = Numbers::all_new(entry_count(&value)).entries;
            self.structures.origins.insert(xmp_id.to_string(), origin);
        }
        self.values.insert(
            xmp_id.to_string(),
            PropertyValue {
                value,
                origin: Origin::Edited,
            },
        );
        self.changed.insert(xmp_id.to_string());
        Ok(())
    }

    /// Removes the value of a property (all languages of a Lang Alt) and marks it changed (§8,
    /// §10).
    pub fn clear(&mut self, xmp_id: &str) -> Result<(), ValueError> {
        if properties::property(xmp_id).is_none() {
            return Err(ValueError::UnknownProperty(xmp_id.to_string()));
        }
        if let Some(read) = self.structures.read.get(xmp_id) {
            let numbers = Numbers::all_removed(read.numbered().len());
            let origin = ListOrigin {
                read: Some(Arc::clone(read)),
                numbers: Some(numbers),
                is_cleared: true,
            };
            self.structures.origins.insert(xmp_id.to_string(), origin);
        }
        self.values.remove(xmp_id);
        self.changed.insert(xmp_id.to_string());
        Ok(())
    }

    /// Each changed property with its new value, or `None` when it was cleared.
    pub fn changes(&self) -> impl Iterator<Item = (&str, Option<&Value>)> {
        self.changed.iter().map(|xmp_id| {
            (
                xmp_id.as_str(),
                self.values.get(xmp_id).map(|stored| &stored.value),
            )
        })
    }

    /// Marks a list property whose items have qualifiers in the file, which RawStride cannot keep
    /// when it writes the list (ADR 0007 §8): it is shown, never written to XMP.
    pub fn mark_qualified(&mut self, xmp_id: &str) {
        self.qualified.insert(xmp_id.to_string());
    }

    /// True for a list property marked by [`Metadata::mark_qualified`] (ADR 0007 §8).
    pub fn has_qualifiers(&self, xmp_id: &str) -> bool {
        self.qualified.contains(xmp_id)
    }

    /// Puts a property back as it was read (ADR 0007 §8, a changed list with qualifiers): it gets
    /// the value and origin it has in `original`, or none if `original` has none, and is no longer
    /// marked changed. Conflicts are not touched.
    pub fn restore(&mut self, original: &Metadata, xmp_id: &str) {
        match original.values.get(xmp_id) {
            Some(stored) => {
                self.values.insert(xmp_id.to_string(), stored.clone());
            }
            None => {
                self.values.remove(xmp_id);
            }
        }
        self.changed.remove(xmp_id);
        self.structures.origins.remove(xmp_id);
    }

    /// Puts the image's position back as it was read, so that no change of it is written. The
    /// position in the first place is a part of that property ([`Metadata::restore`]).
    pub(crate) fn restore_position(&mut self, original: &Metadata) {
        self.position.clone_from(&original.position);
        self.position_change.clone_from(&original.position_change);
        self.structures.is_position_removed = original.structures.is_position_removed;
    }
}

/// True for an empty text or one of only spaces.
fn is_empty_text(text: &str) -> bool {
    text.chars().all(|c| c == ' ')
}

/// False for a value without content: an empty text, a list or Lang Alt whose entries are all
/// empty, a structure whose fields are all empty (at any depth).
fn has_content(value: &Value) -> bool {
    match value {
        Value::Text(text) | Value::Number(text) => !is_empty_text(text),
        Value::LangAlt(lang_alt) => lang_alt
            .entries()
            .iter()
            .any(|(_, text)| !is_empty_text(text)),
        Value::List(entries) => entries.iter().any(|text| !is_empty_text(text)),
        Value::Date(_) => true,
        Value::Struct(fields) => struct_has_content(fields),
        Value::StructList(list) => list.iter().any(struct_has_content),
    }
}

fn struct_has_content(fields: &StructValue) -> bool {
    fields.fields.iter().any(|(_, value)| has_content(value))
}

/// The number of entries a cardinality limit counts.
fn entry_count(value: &Value) -> usize {
    match value {
        Value::List(entries) => entries.len(),
        Value::StructList(list) => list.len(),
        _ => 1,
    }
}

/// Checks that `value` fits `kind` and `occurrence` (ADR 0007 §3); for a structure, every field
/// at any depth. `path` names the property, or the field as `property/field/…`.
pub(crate) fn check_kind(
    path: &str,
    kind: ValueKind,
    occurrence: Occurrence,
    value: &Value,
) -> Result<(), ValueError> {
    let kind_error = |expected: String| ValueError::Kind {
        property: path.to_string(),
        expected,
    };
    match (kind, occurrence) {
        (ValueKind::Struct(name), Occurrence::Single) => match value {
            Value::Struct(fields) => check_struct(path, name, fields),
            _ => Err(kind_error(format!("a {name} structure"))),
        },
        (ValueKind::Struct(name), Occurrence::Multi) => match value {
            Value::StructList(list) => list
                .iter()
                .try_for_each(|fields| check_struct(path, name, fields)),
            _ => Err(kind_error(format!("a list of {name} structures"))),
        },
        (_, Occurrence::Multi) => match value {
            Value::List(_) => Ok(()),
            _ => Err(kind_error("a list".to_string())),
        },
        (
            ValueKind::Text | ValueKind::Uri | ValueKind::Url | ValueKind::Any,
            Occurrence::Single,
        ) => match value {
            Value::Text(_) => Ok(()),
            _ => Err(kind_error("a text".to_string())),
        },
        (ValueKind::LangAlt, Occurrence::Single) => match value {
            Value::LangAlt(_) => Ok(()),
            _ => Err(kind_error("a Lang Alt value".to_string())),
        },
        (ValueKind::Date, Occurrence::Single) => match value {
            Value::Date(_) => Ok(()),
            _ => Err(kind_error("a date".to_string())),
        },
        (ValueKind::Integer, Occurrence::Single) => match value {
            Value::Number(text) if text.trim().parse::<i64>().is_ok() => Ok(()),
            _ => Err(kind_error("an integer".to_string())),
        },
        (ValueKind::Number, Occurrence::Single) => match value {
            Value::Number(text) if text.trim().parse::<f64>().is_ok_and(f64::is_finite) => Ok(()),
            _ => Err(kind_error("a number".to_string())),
        },
    }
}

/// Checks every field of a structure value against the structure `name`.
fn check_struct(path: &str, name: &str, fields: &StructValue) -> Result<(), ValueError> {
    let def = properties::struct_def(name).ok_or_else(|| ValueError::Kind {
        property: path.to_string(),
        expected: format!("a known structure (not {name})"),
    })?;
    for (field_id, field_value) in &fields.fields {
        let field_path = format!("{path}/{field_id}");
        let field = def
            .fields
            .iter()
            .find(|field| field.xmp_id == field_id)
            .ok_or_else(|| ValueError::Kind {
                property: field_path.clone(),
                expected: format!("a field of {name}"),
            })?;
        check_kind(&field_path, field.kind, field.occurrence, field_value)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lang_alt(entries: &[(&str, &str)]) -> LangAlt {
        LangAlt::from_entries(
            entries
                .iter()
                .map(|(language, text)| (language.to_string(), text.to_string()))
                .collect(),
        )
    }

    fn pairs(lang_alt: &LangAlt) -> Vec<(&str, &str)> {
        lang_alt
            .entries()
            .iter()
            .map(|(language, text)| (language.as_str(), text.as_str()))
            .collect()
    }

    fn text(text: &str) -> Value {
        Value::Text(text.to_string())
    }

    fn list(entries: &[&str]) -> Value {
        Value::List(entries.iter().map(|entry| entry.to_string()).collect())
    }

    fn structure(fields: Vec<(&str, Value)>) -> StructValue {
        StructValue {
            fields: fields
                .into_iter()
                .map(|(id, value)| (id.to_string(), value))
                .collect(),
        }
    }

    fn kind_error_path(result: Result<(), ValueError>) -> String {
        match result {
            Err(ValueError::Kind { property, .. }) => property,
            other => panic!("expected a Kind error, got {other:?}"),
        }
    }

    fn position_at(latitude: &str, source: PositionSource) -> Position {
        Position {
            latitude: latitude.into(),
            longitude: "13.2".into(),
            altitude: None,
            source,
        }
    }

    #[test]
    fn position_origin_compares_the_position_with_the_cameras() {
        assert_eq!(position_origin(&Metadata::new()), None);

        let mut camera_only = Metadata::new();
        camera_only.insert_position(position_at("55.7", PositionSource::Camera), false);
        assert_eq!(position_origin(&camera_only), Some(PositionOrigin::Camera));

        for source in [PositionSource::Xmp, PositionSource::LocationCreated] {
            let mut metadata = Metadata::new();
            metadata.insert_position(position_at("55.7", source), false);
            assert_eq!(position_origin(&metadata), Some(PositionOrigin::Added));

            let mut camera = position_at("55.70004", PositionSource::Camera);
            camera.altitude = Some("40".into());
            metadata.insert_camera_position(camera);
            assert_eq!(position_origin(&metadata), Some(PositionOrigin::Camera));

            metadata.insert_camera_position(position_at("55.8", PositionSource::Camera));
            assert_eq!(position_origin(&metadata), Some(PositionOrigin::Added));
        }
    }

    #[test]
    fn position_origin_does_not_look_at_an_unsaved_change() {
        let mut metadata = Metadata::new();
        metadata.insert_position(position_at("55.7", PositionSource::Camera), false);
        metadata.set_position_change(PositionChange::Remove);
        assert_eq!(position_origin(&metadata), Some(PositionOrigin::Camera));

        let mut metadata = Metadata::new();
        metadata.set_position_change(PositionChange::Set(Box::new(position_at(
            "55.7",
            PositionSource::Xmp,
        ))));
        assert_eq!(position_origin(&metadata), None);
    }

    #[test]
    fn set_default_changes_only_x_default() -> Result<(), ValueError> {
        // Q7: the `sv` entry that held the old `x-default` text is kept as it is.
        let mut value = lang_alt(&[("x-default", "A"), ("sv", "A"), ("en", "B")]);
        value.set_default("C")?;
        assert_eq!(
            pairs(&value),
            [("x-default", "C"), ("sv", "A"), ("en", "B")]
        );

        let mut value = lang_alt(&[("sv", "A")]);
        value.set_default("C")?;
        assert_eq!(pairs(&value), [("x-default", "C"), ("sv", "A")]);
        Ok(())
    }

    #[test]
    fn display_follows_the_reading_rule() {
        assert_eq!(lang_alt(&[("sv", "A")]).display(), Some(("A", Some("sv"))));
        assert_eq!(
            lang_alt(&[("en", "B"), ("x-default", "A")]).display(),
            Some(("A", None))
        );
        assert_eq!(LangAlt::default().display(), None);
    }

    #[test]
    fn languages_are_compared_without_case_and_the_first_is_kept() -> Result<(), ValueError> {
        let mut value = lang_alt(&[("X-Default", "A"), ("sv", "B")]);
        assert_eq!(value.display(), Some(("A", None)));
        value.set_default("C")?;
        assert_eq!(pairs(&value), [("X-Default", "C"), ("sv", "B")]);

        let value = lang_alt(&[("sv", "first"), ("en", "B"), ("SV", "second")]);
        assert_eq!(pairs(&value), [("sv", "first"), ("en", "B")]);
        Ok(())
    }

    #[test]
    fn set_default_with_an_empty_text_is_empty() {
        let mut value = lang_alt(&[("x-default", "A")]);
        assert!(matches!(value.set_default(""), Err(ValueError::Empty(_))));
        assert!(matches!(
            value.set_default("   "),
            Err(ValueError::Empty(_))
        ));
        assert_eq!(pairs(&value), [("x-default", "A")]);
    }

    #[test]
    fn lang_alt_set_keeps_the_other_languages() -> Result<(), ValueError> {
        let mut metadata = Metadata::new();
        metadata.insert_read(
            "dc:description",
            Value::LangAlt(lang_alt(&[("x-default", "A"), ("sv", "A")])),
            Origin::XmpEmbedded,
        )?;
        metadata.set(
            "dc:description",
            Value::LangAlt(lang_alt(&[("x-default", "B")])),
        )?;
        let stored = metadata.get("dc:description");
        assert_eq!(
            stored.map(|stored| &stored.value),
            Some(&Value::LangAlt(lang_alt(&[
                ("x-default", "B"),
                ("sv", "A")
            ])))
        );
        assert_eq!(stored.map(|stored| stored.origin), Some(Origin::Edited));
        Ok(())
    }

    #[test]
    fn set_and_clear_of_a_lang_alt_removes_all_languages() -> Result<(), ValueError> {
        let mut metadata = Metadata::new();
        metadata.insert_read(
            "dc:description",
            Value::LangAlt(lang_alt(&[("x-default", "A"), ("sv", "B"), ("en", "C")])),
            Origin::XmpSidecar,
        )?;
        metadata.set(
            "dc:description",
            Value::LangAlt(lang_alt(&[("x-default", "D")])),
        )?;
        metadata.clear("dc:description")?;
        assert_eq!(metadata.get("dc:description"), None);
        let changes: Vec<(&str, Option<&Value>)> = metadata.changes().collect();
        assert_eq!(changes, [("dc:description", None)]);
        Ok(())
    }

    #[test]
    fn cardinality_limits_apply_to_edits_only() -> Result<(), ValueError> {
        let creator = |name: &str| structure(vec![("plus:ImageCreatorName", text(name))]);
        let four = Value::StructList(vec![creator("A"), creator("B"), creator("C"), creator("D")]);
        let mut metadata = Metadata::new();
        assert_eq!(
            metadata.set("plus:ImageCreator", four.clone()),
            Err(ValueError::TooMany {
                property: "plus:ImageCreator".to_string(),
                max: 3
            })
        );
        metadata.insert_read("plus:ImageCreator", four.clone(), Origin::XmpEmbedded)?;
        assert_eq!(
            metadata
                .get("plus:ImageCreator")
                .map(|stored| &stored.value),
            Some(&four)
        );
        Ok(())
    }

    #[test]
    fn values_that_do_not_fit_the_kind() {
        let mut metadata = Metadata::new();
        for (xmp_id, value) in [
            ("dc:subject", text("a")),
            ("photoshop:City", list(&["Göteborg"])),
            ("xmp:Rating", Value::Number("abc".to_string())),
            (
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(structure(vec![("Iptc4xmpExt:City", text("Göteborg"))])),
            ),
        ] {
            assert!(
                matches!(
                    metadata.insert_read(xmp_id, value.clone(), Origin::XmpEmbedded),
                    Err(ValueError::Kind { .. })
                ),
                "insert_read {xmp_id}"
            );
            assert!(
                matches!(metadata.set(xmp_id, value), Err(ValueError::Kind { .. })),
                "set {xmp_id}"
            );
        }
        assert_eq!(
            kind_error_path(metadata.set(
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(structure(vec![("Iptc4xmpExt:City", text("Göteborg"))])),
            )),
            "Iptc4xmpCore:CreatorContactInfo/Iptc4xmpExt:City"
        );
        assert_eq!(metadata.changes().count(), 0);
    }

    #[test]
    fn fields_inside_structures_are_checked() {
        let mut metadata = Metadata::new();
        assert_eq!(
            metadata.set(
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(structure(vec![(
                    "Iptc4xmpCore:CiAdrCity",
                    text("Göteborg")
                )])),
            ),
            Ok(())
        );
        assert_eq!(
            kind_error_path(metadata.set(
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(structure(vec![(
                    "Iptc4xmpCore:CiAdrCity",
                    list(&["Göteborg"])
                )])),
            )),
            "Iptc4xmpCore:CreatorContactInfo/Iptc4xmpCore:CiAdrCity"
        );
        assert_eq!(
            metadata.set(
                "Iptc4xmpExt:LocationCreated",
                Value::StructList(vec![structure(vec![(
                    "Iptc4xmpExt:City",
                    text("Göteborg")
                )])]),
            ),
            Ok(())
        );
        // Two levels down: ImageRegion → RegionBoundary → rbVertices must be a list of points.
        let region = Value::StructList(vec![structure(vec![(
            "Iptc4xmpExt:RegionBoundary",
            Value::Struct(structure(vec![("Iptc4xmpExt:rbVertices", text("0,0"))])),
        )])]);
        assert_eq!(
            kind_error_path(metadata.insert_read(
                "Iptc4xmpExt:ImageRegion",
                region,
                Origin::XmpEmbedded
            )),
            "Iptc4xmpExt:ImageRegion/Iptc4xmpExt:RegionBoundary/Iptc4xmpExt:rbVertices"
        );
    }

    #[test]
    fn a_number_keeps_its_text() -> Result<(), ValueError> {
        let mut metadata = Metadata::new();
        metadata.set("xmp:Rating", Value::Number("2.5".to_string()))?;
        assert_eq!(
            metadata.get("xmp:Rating").map(|stored| &stored.value),
            Some(&Value::Number("2.5".to_string()))
        );
        Ok(())
    }

    #[test]
    fn set_with_an_empty_value_is_empty() {
        let mut metadata = Metadata::new();
        for (xmp_id, value) in [
            ("photoshop:City", text("")),
            ("photoshop:City", text("   ")),
            ("dc:subject", list(&[])),
            ("dc:description", Value::LangAlt(LangAlt::default())),
            (
                "Iptc4xmpCore:CreatorContactInfo",
                Value::Struct(StructValue::default()),
            ),
        ] {
            assert_eq!(
                metadata.set(xmp_id, value.clone()),
                Err(ValueError::Empty(xmp_id.to_string())),
                "{xmp_id} {value:?}"
            );
        }
        assert_eq!(metadata.changes().count(), 0);
    }

    #[test]
    fn an_unknown_property_is_refused() {
        let mut metadata = Metadata::new();
        let unknown = Err(ValueError::UnknownProperty("foo:Bar".to_string()));
        assert_eq!(metadata.set("foo:Bar", text("a")), unknown);
        assert_eq!(
            metadata.insert_read("foo:Bar", text("a"), Origin::Iim),
            unknown
        );
        assert_eq!(metadata.clear("foo:Bar"), unknown);
        assert_eq!(metadata.changes().count(), 0);
    }

    #[test]
    fn insert_read_marks_nothing_changed_and_set_is_edited() -> Result<(), ValueError> {
        let mut metadata = Metadata::new();
        metadata.insert_read("photoshop:City", text("Göteborg"), Origin::Iim)?;
        assert_eq!(metadata.changes().count(), 0);
        assert_eq!(
            metadata.get("photoshop:City").map(|stored| stored.origin),
            Some(Origin::Iim)
        );

        metadata.set("photoshop:City", text("Malmö"))?;
        assert_eq!(
            metadata.get("photoshop:City"),
            Some(&PropertyValue {
                value: text("Malmö"),
                origin: Origin::Edited
            })
        );
        let changes: Vec<(&str, Option<&Value>)> = metadata.changes().collect();
        assert_eq!(changes, [("photoshop:City", Some(&text("Malmö")))]);
        Ok(())
    }

    #[test]
    fn restore_puts_back_the_read_value_and_unmarks_the_change() -> Result<(), ValueError> {
        let mut metadata = Metadata::new();
        metadata.insert_read("dc:subject", list(&["a", "b"]), Origin::XmpSidecar)?;
        let original = metadata.clone();
        metadata.set("dc:subject", list(&["c"]))?;
        metadata.restore(&original, "dc:subject");
        assert_eq!(
            metadata.get("dc:subject"),
            Some(&PropertyValue {
                value: list(&["a", "b"]),
                origin: Origin::XmpSidecar
            })
        );
        assert_eq!(metadata.changes().count(), 0);
        Ok(())
    }

    #[test]
    fn restore_of_a_property_the_file_lacked_removes_it() -> Result<(), ValueError> {
        let original = Metadata::new();
        let mut metadata = original.clone();
        metadata.set("dc:subject", list(&["c"]))?;
        metadata.restore(&original, "dc:subject");
        assert_eq!(metadata.get("dc:subject"), None);
        assert_eq!(metadata.changes().count(), 0);
        Ok(())
    }

    /// Only the position itself is put back: whether it was changed, removed or moved from another
    /// source (T728).
    #[test]
    fn restore_position_puts_back_what_was_read() {
        let position = |latitude: &str| Position {
            latitude: latitude.to_string(),
            longitude: "2".to_string(),
            altitude: None,
            source: PositionSource::Xmp,
        };
        let mut read = Metadata::new();
        read.insert_position(position("1"), true);
        for original in [Metadata::new(), read] {
            let mut metadata = original.clone();
            metadata.set_position(Some(position("3")));
            metadata.set_position_change(PositionChange::Set(Box::new(position("3"))));
            metadata.set_position_removed(true);
            metadata.restore_position(&original);
            assert_eq!(metadata.position(), original.position());
            assert_eq!(metadata.position_change(), None);
            assert!(!metadata.is_position_removed());
        }
    }

    #[test]
    fn error_texts() {
        assert_eq!(
            ValueError::UnknownProperty("foo:Bar".to_string()).to_string(),
            "unknown property foo:Bar"
        );
        assert_eq!(
            ValueError::TooMany {
                property: "plus:ImageCreator".to_string(),
                max: 3
            }
            .to_string(),
            "plus:ImageCreator: at most 3 entries are allowed"
        );
    }
}
