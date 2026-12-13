//! Edits of one image written through the write plan and the safe write (ADR 0007 §8, §9, §10,
//! §15; I9a, T87; I9b, T88).
//!
//! [`ExifTool::write_rating_safely`] writes a star rating and a colour label the way §15 asks for
//! embedded writes: no longer with `-overwrite_original_in_place`, but as a
//! [`WritePlan`](crate::write_plan::WritePlan) applied by [`ExifTool::write_safely`]
//! (§9: a verified temporary copy replaces the original):
//!
//! 1. A file kind that cannot hold ratings, or stars outside −1…5, is
//!    [`EditError::Unsupported`] ("ratings are not supported for …", "rating … is outside -1..5",
//!    the texts of the removed in-place write); nothing is read or written.
//! 2. The file is read with [`ExifTool::read_metadata`], which also gives the [`FileState`] the plan
//!    needs (IIM, checksum, Exif fields).
//! 3. **Rating** (`xmp:Rating`, §8): a number is set, `None` clears it. It is written only when it
//!    changes: the same number as read is no change, and `None` is no change while the file has no
//!    Rating or a Rating of 0 (§8: a missing value counts as 0, so a `0` written by another program
//!    is not removed).
//! 4. **Label** (`xmp:Label`): a text is set, `None` clears it; the same text as read, or `None`
//!    while the file has no Label, is no change.
//! 5. [`write_plan::plan`] makes the plan with the options' [`WriteSettings`]; then
//!    [`ExifTool::write_safely`] writes it. An empty plan is [`WriteReport::Unchanged`] there, so a
//!    rating that is already in the file writes nothing, and a manufacturer RAW without a sidecar
//!    gets none for an empty rating. The RAW file itself is never written (§4.2); its sidecar is.
//!
//! [`ExifTool::write_edits_safely`] writes the editor's [`Edit`]s of single properties (I10d,
//! T97): a file kind that cannot hold metadata is [`EditError::Unsupported`] with the same text as
//! [`ExifTool::apply_template_file_safely`]; then the file is read, [`apply_edits`] applies the edits
//! in order, and the plan is made and written as above. The result is an [`EditReport`]: the safe write's report
//! and the plan's [`WriteNotice`]s, which the user is told about (§5.2: an IIM value cut to its
//! byte limit; §5.4: IIM converted to UTF-8; Q1: a conflict kept and no checksum written). They are
//! empty when nothing was written, except that an **Entries** edit left alone because of an `Open`
//! conflict (below) is always named in a [`WriteNotice::ConflictKept`], also when nothing was
//! written, and only once (ADR 0017 U12d-Q6).
//!
//! **Variables** (ADR 0017 U13-Q9, [`crate::variables`]): [`ExifTool::write_edits_safely`] reads
//! the image with its capture time, make and model, and fills each edit with the image's values
//! before [`apply_edits`] (which itself fills nothing; the metadata window calls it too). A **Set**
//! whose value is the same after filling (no variable, no `{{` or `}}`) is used exactly as given.
//! Otherwise a list loses its blank entries and exact repeats; in a structure, or each entry of a
//! list of structures, at any depth, a field that lost its content by the filling is dropped (so
//! its old value leaves that entry), as are the blank and repeated entries of its lists, and an
//! entry left with no field is dropped; languages, unknown fields and the order of the fields are
//! kept, and a text or a Lang Alt is not cleaned. A value without content after that is **no
//! change**: the edit is left out and the property keeps its value (as a template's empty field,
//! §10). An **Entries** edit fills the entries it adds (a blank one is ignored) but not those it
//! removes, which name the file's own entries; a **Clear** is as it is. The first variable that
//! cannot be filled (an unknown name, a lone `{` or `}`, a date variable on an image without a
//! capture time) is [`EditError::Variable`], returned before the plan is made, so nothing is
//! written to that image.
//!
//! [`ExifTool::apply_template_file_safely`] applies a metadata template ([`TemplateFile`], U13a)
//! through the write plan and the safe write (§9.5, §10), with its variables filled: a file kind
//! that cannot hold metadata is [`EditError::Unsupported`] ("metadata is not supported for …",
//! the text of the removed in-place write); then the image is read with its values, each field is
//! filled (the first error is [`EditError::Variable`], nothing written), the filled fields go
//! through [`TemplateFile::new`] again (a field empty after filling is dropped, a list's repeated
//! entries are merged), and the result is applied with [`template::apply`] (an error is
//! [`EditError::Template`]), planned and written. A template that is already in the file gives an
//! empty plan and [`WriteReport::Unchanged`]. **A + list with an open conflict** (ADR 0017
//! U13-Q28, as U12d-Q6 for the editor's edits): after [`template::apply`], each property in the
//! filled template's `add` that has an `Open` conflict in the image as read is put back to its
//! value before the template ([`Metadata::restore`]), whether or not the template changed it, so
//! neither form is written; a property the template replaces (not in `add`) decides the conflict,
//! as typing does. Its [`EditReport`] holds the plan's notices when something was written, then a
//! [`WriteNotice::ConflictKept`] for each + list left alone that way, then a
//! [`WriteNotice::QualifiersKept`] for each list with qualifiers put back, the last two also when
//! nothing was written, each property named once.
//!
//! **A list with qualifiers** ([`Metadata::has_qualifiers`], ADR 0007 §8) is shown but never
//! written: RawStride cannot write such a list without losing or doubling its qualified items.
//! After the edits (or the template) are applied, and before the plan is made, each such list that
//! was changed is put back to the value read from the file ([`Metadata::restore`]), so the plan
//! treats it like an untouched property and the edit leaks into no other form. The other changes
//! are written. In [`ExifTool::write_edits_safely`] and [`ExifTool::apply_template_file_safely`]
//! each list put back is named once in a [`WriteNotice::QualifiersKept`], also when nothing was
//! written. In a template this comes after the + lists with an open conflict are put back (above),
//! so a list with both is named only in its [`WriteNotice::ConflictKept`].
//!
//! - **Set** stores the value with [`Metadata::set`]; a Lang Alt edits `x-default` only and keeps
//!   the other languages (§8, Q7). A value equal to the current one ([`same_value`]) is no change,
//!   **unless** the property has an unresolved (`Open`) conflict (§5.1, Q1): then the user has
//!   decided it by choosing a value, even the one already shown, and the plan writes both forms.
//! - **Clear** removes every representation of the property (§8: every language of a Lang Alt,
//!   IIM, and the Exif fields that exist), the copyright-management properties too (a template
//!   clears nothing, §10). Nothing to clear (no value and no `Open` conflict) is no
//!   change.
//! - **Entries** adds and removes entries of a list (a repeated property that is not a structure,
//!   e.g. `dc:subject`) in the file's own entries (ADR 0017 U12d-Q1): every entry equal to one in
//!   `remove` (exact text) is taken out, then each entry of `add` the list lacks is appended once,
//!   in order (blank ones are ignored); the other entries are kept. A property with an `Open`
//!   conflict that no earlier edit of the same call has decided (changed), or a result equal to
//!   the file's entries, is no change (the conflict is kept, U12d-Q6); an empty result, or one of
//!   only blank entries, clears the property; any other property is [`EditError::Unsupported`].
//! - **Locations** replaces the places in Location Created and carries over the image's own first
//!   position. Equal places keep the entire current list and decide an open conflict with it.
//!   Before filling variables, incoming position fields and empty entries are removed. A list
//!   already empty then requests removal of the places. A list emptied by filling is no change.
//! - **A field of a single structure** (`field`, e.g. `Iptc4xmpCore:CiEmailWork` of
//!   `Iptc4xmpCore:CreatorContactInfo`) is set in, or removed from, the structure's current value
//!   (or an empty one), the other fields kept and a new field placed in the order of the
//!   structure's fields; then the whole structure is set (with the rule above) or, when no field is
//!   left, cleared. A field of a list of structures, or a `field` on a property that is not a
//!   structure, is [`EditError::Unsupported`].
//!
//! [`ExifTool::write_orientation_safely`] writes the Exif orientation (1–8) of one image (ADR 0024
//! §2.2, T233). A file kind that cannot hold ratings, or an orientation outside 1–8, is
//! [`EditError::Unsupported`] ("orientation is not supported for …", "orientation … is outside
//! 1..8"); nothing is read or written. The current values (IFD0 Orientation and
//! `XMP-tiff:Orientation`, numbers) are read in one ExifTool call from the file that holds the
//! metadata: a manufacturer RAW's sidecar as stored (none means no current value; the RAW itself
//! is not read), otherwise the image; a value that is not a number in 1–8 counts as missing. The
//! plan, written by [`ExifTool::write_safely`], has only tag arguments: for a manufacturer RAW
//! `tiff:Orientation` in the sidecar, unless it already holds the value (a sidecar value always
//! wins over the RAW's embedded one, §2.4); for a JPEG, TIFF or DNG IFD0 Orientation unless it
//! already holds the value (a missing tag is created, §2.6), and `tiff:Orientation` only when the
//! file's XMP has a different one (kept in step, never created). A value already in the file
//! gives an empty plan and [`WriteReport::Unchanged`]. Nothing else is written, and
//! `tiff:Orientation` is not a property of the table.
//!
//! The old in-place write of ratings and templates (without the plan, the safe write or the
//! journal), kept for the Tauri app by owner decision D7, was removed after that app was retired
//! (T207; owner, 2026-11-19; T211).
//!
//! [`FileState`]: crate::write_plan::FileState

use std::fmt;
use std::path::Path;

use serde_json::Value as Json;

use crate::iim::Fallback;
use crate::journal::Journal;
use crate::properties::{self, Occurrence, ValueKind};
use crate::reconcile::same_value;
use crate::safe_write::{ImageCheck, SafeWriteError, WriteReport};
use crate::template::{self, LOCATION_CREATED, TemplateError, has_content};
use crate::template_file::TemplateFile;
use crate::value::{ConflictRule, Metadata, StructValue, Value, ValueError};
use crate::variables::{self, VariableError, VariableValues};
use crate::write_plan::{self, PlanError, WriteNotice, WriteSettings};
use crate::{Error, ExifTool, Rating, supports_rating, supports_sidecar};

/// The Rating property (§8).
const RATING: &str = "xmp:Rating";
/// The colour label (not IPTC; kept for Adobe and Photo Mechanic, §3).
const LABEL: &str = "xmp:Label";
/// The hidden position fields of a Location (ADR 0007 §6.7).
const LOCATION_POSITION: [&str; 4] = [
    "exif:GPSAltitude",
    "exif:GPSAltitudeRef",
    "exif:GPSLongitude",
    "exif:GPSLatitude",
];
/// The Exif orientation in IFD0 and in XMP, as ExifTool names them with `-G1` (ADR 0024 §2.2).
const IFD0_ORIENTATION: &str = "IFD0:Orientation";
const XMP_ORIENTATION: &str = "XMP-tiff:Orientation";
/// The line `ExifTool::execute` puts between standard output and standard error.
const STDERR_MARKER: &str = "--- stderr ---\n";

/// The choices that change how an edit is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditOptions {
    /// What the write plan writes (create IIM or not); the settings screen is I10.
    pub settings: WriteSettings,
    /// The encoding for IIM and Exif text that is neither ASCII nor UTF-8 when the file is read.
    pub fallback: Fallback,
}

/// Why an edit was not written.
#[derive(Debug)]
pub enum EditError {
    /// The file kind cannot hold the edit, or the value is out of range; holds the reason.
    Unsupported(String),
    /// The file could not be read.
    Read(Error),
    /// The new value was not accepted.
    Value(ValueError),
    /// The write plan could not be made.
    Plan(PlanError),
    /// The safe write failed.
    Write(SafeWriteError),
    /// The template could not be applied.
    Template(TemplateError),
    /// A variable of a text could not be filled (ADR 0017 U13-Q9); nothing was written.
    Variable(VariableError),
}

impl fmt::Display for EditError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EditError::Unsupported(reason) => write!(f, "{reason}"),
            EditError::Read(error) => write!(f, "the metadata could not be read: {error}"),
            EditError::Value(error) => write!(f, "the value was not accepted: {error}"),
            EditError::Plan(error) => write!(f, "the write could not be planned: {error}"),
            EditError::Write(error) => write!(f, "{error}"),
            EditError::Template(error) => {
                write!(f, "the template could not be applied: {error}")
            }
            EditError::Variable(error) => write!(f, "{error}"),
        }
    }
}

impl std::error::Error for EditError {}

/// One edit of the editor: a property of the table set or cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// Sets `value` on `property`, or on its field `field` when `property` is a single structure.
    Set {
        /// The XMP id of a property of the table.
        property: String,
        /// The XMP id of a field of a **single** structure (as [`template::TemplateField::field`]).
        field: Option<String>,
        value: Value,
    },
    /// Clears `property` (every representation, §8), or removes its field `field`.
    Clear {
        /// The XMP id of a property of the table.
        property: String,
        /// The XMP id of a field of a **single** structure.
        field: Option<String>,
    },
    /// Adds and removes entries of a list `property` (a `Multi` property that is not a
    /// structure, `Value::List`), applied to the file's own entries (ADR 0017 U12d-Q1).
    Entries {
        /// The XMP id of a property of the table.
        property: String,
        /// The entries to add, in order.
        add: Vec<String>,
        /// The entries to remove.
        remove: Vec<String>,
    },
    /// Replaces the places in Location Created, keeping the image's own position.
    Locations { entries: Vec<StructValue> },
}

/// The result of [`ExifTool::write_edits_safely`] and [`ExifTool::apply_template_file_safely`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditReport {
    /// What the safe write did.
    pub report: WriteReport,
    /// What the user is told about the write (§5.2, §5.4, Q1); empty when nothing was written,
    /// except for a [`WriteNotice::ConflictKept`] of each [`Edit::Entries`] (edits) or + list
    /// (a template's `add`) left alone because of an `Open` conflict (U12d-Q6, U13-Q28) and a
    /// [`WriteNotice::QualifiersKept`] of each changed list with qualifiers that was put back
    /// (ADR 0007 §8).
    pub notices: Vec<WriteNotice>,
}

/// Applies `edits` to `metadata`, edit by edit in order (see the module comment). On an error the
/// edits before it have been applied; the caller writes nothing then.
pub fn apply_edits(metadata: &mut Metadata, edits: &[Edit]) -> Result<(), EditError> {
    for edit in edits {
        apply_edit(metadata, edit)?;
    }
    Ok(())
}

/// Applies one edit.
fn apply_edit(metadata: &mut Metadata, edit: &Edit) -> Result<(), EditError> {
    let (property, field, value) = match edit {
        Edit::Set {
            property,
            field,
            value,
        } => (property.as_str(), field.as_deref(), Some(value)),
        Edit::Clear { property, field } => (property.as_str(), field.as_deref(), None),
        Edit::Entries {
            property,
            add,
            remove,
        } => return apply_entries(metadata, property, add, remove),
        Edit::Locations { entries } => return apply_locations(metadata, entries),
    };
    let def = properties::property(property)
        .ok_or_else(|| EditError::Value(ValueError::UnknownProperty(property.to_string())))?;
    match (field, value) {
        (None, Some(value)) => set_if_changed(metadata, property, value.clone()),
        (None, None) => clear_if_present(metadata, property),
        (Some(field), value) => {
            let unsupported = || {
                EditError::Unsupported(format!(
                    "{property}/{field} cannot be edited field by field"
                ))
            };
            let ValueKind::Struct(name) = def.kind else {
                return Err(unsupported());
            };
            if def.occurrence == Occurrence::Multi {
                return Err(unsupported());
            }
            let unknown_field =
                || EditError::Value(ValueError::UnknownProperty(format!("{property}/{field}")));
            let struct_def = properties::struct_def(name).ok_or_else(unknown_field)?;
            if !struct_def.fields.iter().any(|def| def.xmp_id == field) {
                return Err(unknown_field());
            }
            let current = match metadata.get(property).map(|stored| &stored.value) {
                Some(Value::Struct(fields)) => fields.clone(),
                _ => StructValue::default(),
            };
            let had_field = current.fields.iter().any(|(id, _)| id == field);
            let mut result = current;
            match value {
                Some(value) => {
                    let new_field = match (result.fields.iter().find(|(id, _)| id == field), value)
                    {
                        // Inside a structure `set` does not merge a Lang Alt, so do it here:
                        // `x-default` changes, the other languages stay (§8, Q7).
                        (Some((_, Value::LangAlt(old))), Value::LangAlt(new)) => {
                            match new.display() {
                                Some((text, _)) => {
                                    let mut merged = old.clone();
                                    merged.set_default(text).map_err(EditError::Value)?;
                                    Value::LangAlt(merged)
                                }
                                None => value.clone(),
                            }
                        }
                        _ => value.clone(),
                    };
                    match result.fields.iter_mut().find(|(id, _)| id == field) {
                        Some((_, old)) => *old = new_field,
                        None => result.fields.push((field.to_string(), new_field)),
                    }
                    // Fields in the order of the structure, as the reader gives them, so a
                    // structure that is already in the file compares equal (as T88).
                    let position = |id: &str| {
                        struct_def
                            .fields
                            .iter()
                            .position(|candidate| candidate.xmp_id == id)
                            .unwrap_or(usize::MAX)
                    };
                    result.fields.sort_by_key(|(id, _)| position(id));
                    set_if_changed(metadata, property, Value::Struct(result))
                }
                None => {
                    if !had_field {
                        return Ok(());
                    }
                    result.fields.retain(|(id, _)| id != field);
                    if result.fields.is_empty() {
                        return metadata.clear(property).map_err(EditError::Value);
                    }
                    match set_if_changed(metadata, property, Value::Struct(result)) {
                        // Only fields without content are left: no field is left to keep.
                        Err(EditError::Value(ValueError::Empty(_))) => {
                            metadata.clear(property).map_err(EditError::Value)
                        }
                        other => other,
                    }
                }
            }
        }
    }
}

/// Applies [`Edit::Entries`]: removes the entries of `remove` from the file's own entries of the
/// list `property`, then appends each entry of `add` it does not hold yet (see the module comment).
fn apply_entries(
    metadata: &mut Metadata,
    property: &str,
    add: &[String],
    remove: &[String],
) -> Result<(), EditError> {
    let def = properties::property(property)
        .ok_or_else(|| EditError::Value(ValueError::UnknownProperty(property.to_string())))?;
    if def.occurrence != Occurrence::Multi || matches!(def.kind, ValueKind::Struct(_)) {
        return Err(EditError::Unsupported(format!(
            "{property} is not a list of entries"
        )));
    }
    // The file's XMP and IIM entries differ and the user has not decided them: left alone
    // (ADR 0017 U12d-Q6). An earlier edit of the same call that changed the property has decided
    // the conflict, so the entries are applied to its value.
    if has_open_conflict(metadata, property) && !is_changed(metadata, property) {
        return Ok(());
    }
    let current = match metadata.get(property).map(|stored| &stored.value) {
        Some(Value::List(entries)) => entries.clone(),
        _ => Vec::new(),
    };
    let mut result: Vec<String> = current
        .iter()
        .filter(|entry| !remove.contains(entry))
        .cloned()
        .collect();
    for entry in add {
        if !entry.trim().is_empty() && !result.contains(entry) {
            result.push(entry.clone());
        }
    }
    if result == current {
        return Ok(());
    }
    if result.is_empty() {
        return metadata.clear(property).map_err(EditError::Value);
    }
    match set_if_changed(metadata, property, Value::List(result)) {
        // Only blank entries are left: nothing is left to keep.
        Err(EditError::Value(ValueError::Empty(_))) => {
            metadata.clear(property).map_err(EditError::Value)
        }
        other => other,
    }
}

/// The entries without their position fields, with empty entries dropped and order preserved.
pub fn locations_without_position(entries: &[StructValue]) -> Vec<StructValue> {
    entries
        .iter()
        .filter_map(|entry| {
            let fields: Vec<_> = entry
                .fields
                .iter()
                .filter(|(id, _)| !LOCATION_POSITION.contains(&id.as_str()))
                .cloned()
                .collect();
            (!fields.is_empty()).then_some(StructValue { fields })
        })
        .collect()
}

/// Puts the position fields from `source` into the first position-free entry and sorts its
/// fields. Creates an entry when needed. With no source position, leaves the entries alone.
pub fn put_location_position(entries: &mut Vec<StructValue>, source: &StructValue) {
    let position: Vec<_> = source
        .fields
        .iter()
        .filter(|(id, _)| LOCATION_POSITION.contains(&id.as_str()))
        .cloned()
        .collect();
    if position.is_empty() {
        return;
    }
    if let Some(first) = entries.first_mut() {
        first.fields.extend(position);
        sort_locations(std::slice::from_mut(first));
    } else {
        let mut entry = StructValue { fields: position };
        sort_locations(std::slice::from_mut(&mut entry));
        entries.push(entry);
    }
}

/// Compares the places in list order, ignoring position fields and the order of each entry's
/// fields.
pub fn same_locations_without_position(a: &[StructValue], b: &[StructValue]) -> bool {
    let sorted = |entries| {
        let mut places = locations_without_position(entries);
        sort_locations(&mut places);
        places
    };
    sorted(a) == sorted(b)
}

fn sort_locations(entries: &mut [StructValue]) {
    if let Some(def) = properties::struct_def("Location") {
        for entry in entries {
            template::sort_fields(entry, def);
        }
    }
}

/// Applies [`Edit::Locations`] to the current entries, already reconciled with Exif GPS.
fn apply_locations(metadata: &mut Metadata, entries: &[StructValue]) -> Result<(), EditError> {
    let current = match metadata.get(LOCATION_CREATED).map(|stored| &stored.value) {
        Some(Value::StructList(entries)) => entries.as_slice(),
        _ => &[],
    };
    let result = if same_locations_without_position(entries, current) {
        if !has_open_conflict(metadata, LOCATION_CREATED) {
            return Ok(());
        }
        current.to_vec()
    } else {
        let mut places = locations_without_position(entries);
        if let Some(first) = current.first() {
            put_location_position(&mut places, first);
        }
        sort_locations(&mut places);
        places
    };
    if result.is_empty() {
        return clear_if_present(metadata, LOCATION_CREATED);
    }
    match set_if_changed(metadata, LOCATION_CREATED, Value::StructList(result)) {
        Err(EditError::Value(ValueError::Empty(_))) => clear_if_present(metadata, LOCATION_CREATED),
        other => other,
    }
}

/// Clears a property that has a value or an open conflict.
fn clear_if_present(metadata: &mut Metadata, property: &str) -> Result<(), EditError> {
    if metadata.get(property).is_some() || has_open_conflict(metadata, property) {
        metadata.clear(property).map_err(EditError::Value)?;
    }
    Ok(())
}

/// Sets `value` on `property`, except when it equals the current value and the property has no
/// `Open` conflict (choosing the value already shown in an `Open` conflict decides it, Q1).
fn set_if_changed(metadata: &mut Metadata, property: &str, value: Value) -> Result<(), EditError> {
    let unchanged = metadata
        .get(property)
        .is_some_and(|stored| same_value(property, &stored.value, &value));
    if unchanged && !has_open_conflict(metadata, property) {
        return Ok(());
    }
    metadata.set(property, value).map_err(EditError::Value)
}

/// True when an edit has changed (set or cleared) `property`.
fn is_changed(metadata: &Metadata, property: &str) -> bool {
    metadata.changes().any(|(changed, _)| changed == property)
}

/// True when `property` has a conflict with the rule `Open` (§5.1, Q1).
pub(crate) fn has_open_conflict(metadata: &Metadata, property: &str) -> bool {
    metadata
        .conflicts()
        .iter()
        .any(|conflict| conflict.property == property && conflict.rule == ConflictRule::Open)
}

impl ExifTool {
    /// Writes `rating` (stars and label) to `image` through the write plan and the safe write (see
    /// the module comment). `checks` are the caller's image checks; `journal` is the app's write
    /// journal.
    pub fn write_rating_safely(
        &mut self,
        image: &Path,
        rating: &Rating,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, EditError> {
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "ratings are not supported for {}",
                image.display()
            )));
        }
        if let Some(stars) = rating.stars
            && !(-1..=5).contains(&stars)
        {
            return Err(EditError::Unsupported(format!(
                "rating {stars} is outside -1..5"
            )));
        }
        let read = self
            .read_metadata(image, options.fallback)
            .map_err(EditError::Read)?;
        let mut metadata = read.reconciled.metadata;

        let current_rating = metadata.get(RATING).map(|stored| stored.value.clone());
        let new_rating = rating.stars.map(|stars| Value::Number(stars.to_string()));
        if rating_changes(current_rating.as_ref(), new_rating.as_ref()) {
            apply(&mut metadata, RATING, new_rating)?;
        }

        let current_label = metadata.get(LABEL).map(|stored| stored.value.clone());
        let new_label = rating.label.clone().map(Value::Text);
        if label_changes(current_label.as_ref(), new_label.as_ref()) {
            apply(&mut metadata, LABEL, new_label)?;
        }

        let plan =
            write_plan::plan(&metadata, &read.state, options.settings).map_err(EditError::Plan)?;
        self.write_safely(image, &plan, checks, journal)
            .map_err(EditError::Write)
    }

    /// Writes the editor's `edits` to `image` through the write plan and the safe write, and
    /// returns the report with the plan's notices (see the module comment). An [`Edit::Entries`]
    /// left alone because its property has an `Open` conflict adds a
    /// [`WriteNotice::ConflictKept`] for that property, also when the report is
    /// [`WriteReport::Unchanged`], never twice (U12d-Q6). A changed list with qualifiers is put
    /// back and not written, and adds a [`WriteNotice::QualifiersKept`] the same way (§8).
    /// `checks` are the caller's image checks; `journal` is the app's write journal.
    pub fn write_edits_safely(
        &mut self,
        image: &Path,
        edits: &[Edit],
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<EditReport, EditError> {
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "metadata is not supported for {}",
                image.display()
            )));
        }
        let (read, values) = self
            .read_metadata_with_values(image, options.fallback)
            .map_err(EditError::Read)?;
        let edits = fill_edits(edits, &values)?;
        let original = read.reconciled.metadata.clone();
        let mut metadata = read.reconciled.metadata;
        apply_edits(&mut metadata, &edits)?;
        let left_alone = entries_left_alone(&metadata, &edits);
        let qualifiers_kept = restore_qualified(&mut metadata, &original);
        let plan =
            write_plan::plan(&metadata, &read.state, options.settings).map_err(EditError::Plan)?;
        let report = self
            .write_safely(image, &plan, checks, journal)
            .map_err(EditError::Write)?;
        let mut notices = match report {
            WriteReport::Unchanged => Vec::new(),
            WriteReport::Written { .. } => plan.notices,
        };
        for property in left_alone {
            let notice = WriteNotice::ConflictKept { property };
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
        for property in qualifiers_kept {
            let notice = WriteNotice::QualifiersKept { property };
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
        Ok(EditReport { report, notices })
    }

    /// Applies the metadata template `template` to `image` through the write plan and the safe
    /// write, with its variables filled with the image's values (ADR 0017 U13-Q9; see the module
    /// comment), and returns the report with the plan's notices. A variable that cannot be filled
    /// is [`EditError::Variable`] and nothing is written. A + list (the filled template's `add`)
    /// whose property has an `Open` conflict in the image is put back and not written, whether or
    /// not the template changed it, and adds a [`WriteNotice::ConflictKept`] for that property,
    /// also when the report is [`WriteReport::Unchanged`], never twice (U13-Q28); a replacing
    /// field decides the conflict. A changed list with qualifiers is then put back and not
    /// written, and adds a [`WriteNotice::QualifiersKept`] the same way (§8). The notices: the
    /// plan's, then the `ConflictKept`, then the `QualifiersKept`. `checks` are the caller's image
    /// checks; `journal` is the app's write journal.
    pub fn apply_template_file_safely(
        &mut self,
        image: &Path,
        template: &TemplateFile,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<EditReport, EditError> {
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "metadata is not supported for {}",
                image.display()
            )));
        }
        let (read, values) = self
            .read_metadata_with_values(image, options.fallback)
            .map_err(EditError::Read)?;
        let fields = template
            .fields
            .iter()
            .map(|(xmp_id, value)| Ok((xmp_id.clone(), variables::fill_value(value, &values)?)))
            .collect::<Result<Vec<_>, VariableError>>()
            .map_err(EditError::Variable)?;
        // A field empty after filling is dropped and a list's repeated entries are merged by the
        // template's own rules.
        let filled = TemplateFile::new(fields, template.add.clone());
        let original = read.reconciled.metadata.clone();
        let mut metadata = read.reconciled.metadata;
        template::apply(&filled.to_template(), &mut metadata).map_err(EditError::Template)?;
        let conflicts_kept = restore_added_with_conflict(&mut metadata, &original, &filled.add);
        let qualifiers_kept = restore_qualified(&mut metadata, &original);
        let plan =
            write_plan::plan(&metadata, &read.state, options.settings).map_err(EditError::Plan)?;
        let report = self
            .write_safely(image, &plan, checks, journal)
            .map_err(EditError::Write)?;
        let mut notices = match report {
            WriteReport::Unchanged => Vec::new(),
            WriteReport::Written { .. } => plan.notices,
        };
        for property in conflicts_kept {
            let notice = WriteNotice::ConflictKept { property };
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
        for property in qualifiers_kept {
            let notice = WriteNotice::QualifiersKept { property };
            if !notices.contains(&notice) {
                notices.push(notice);
            }
        }
        Ok(EditReport { report, notices })
    }

    /// Writes the Exif `orientation` (1–8) of `image` through the safe write (ADR 0024 §2.2; see
    /// the module comment): `tiff:Orientation` in a manufacturer RAW's sidecar, IFD0 Orientation
    /// (with an existing `tiff:Orientation` kept in step) in a JPEG, TIFF or DNG. `checks` are the
    /// caller's image checks; `journal` is the app's write journal.
    pub fn write_orientation_safely(
        &mut self,
        image: &Path,
        orientation: u16,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, EditError> {
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "orientation is not supported for {}",
                image.display()
            )));
        }
        if !(1..=8).contains(&orientation) {
            return Err(EditError::Unsupported(format!(
                "orientation {orientation} is outside 1..8"
            )));
        }
        let raw = supports_sidecar(image);
        let holder = if raw {
            crate::read::plain_sidecar(image).map_err(EditError::Read)?
        } else {
            Some(image.to_path_buf())
        };
        let current = match holder {
            Some(file) => self.read_orientations(&file).map_err(EditError::Read)?,
            None => CurrentOrientations::default(),
        };
        let mut args = Vec::new();
        if !raw && current.ifd0 != Some(orientation) {
            args.push(format!("-{IFD0_ORIENTATION}#={orientation}"));
        }
        let write_xmp = if raw {
            current.xmp != Some(orientation)
        } else {
            current.xmp.is_some_and(|xmp| xmp != orientation)
        };
        if write_xmp {
            args.push(format!("-{XMP_ORIENTATION}#={orientation}"));
        }
        let plan = write_plan::WritePlan {
            options: Vec::new(),
            args,
            notices: Vec::new(),
        };
        self.write_safely(image, &plan, checks, journal)
            .map_err(EditError::Write)
    }

    /// Reads IFD0 Orientation and `XMP-tiff:Orientation` of `file` in one ExifTool call.
    fn read_orientations(&mut self, file: &Path) -> Result<CurrentOrientations, Error> {
        let args = [
            "-j".to_string(),
            "-n".to_string(),
            "-G1".to_string(),
            format!("-{IFD0_ORIENTATION}"),
            format!("-{XMP_ORIENTATION}"),
            file.to_string_lossy().into_owned(),
        ];
        let answer = self.execute(&args)?;
        parse_orientations(&answer, file)
    }
}

/// The orientations a file holds before an orientation write; `None` when missing or not a
/// number in 1–8.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct CurrentOrientations {
    ifd0: Option<u16>,
    xmp: Option<u16>,
}

/// Parses ExifTool's JSON answer of [`ExifTool::read_orientations`] for `file`. No output is
/// ExifTool's message as the error.
fn parse_orientations(answer: &str, file: &Path) -> Result<CurrentOrientations, Error> {
    let (stdout, stderr) = answer.split_once(STDERR_MARKER).unwrap_or((answer, ""));
    if stdout.trim().is_empty() {
        let message = stderr.trim();
        return Err(Error::ExifTool(if message.is_empty() {
            format!("no answer for {}", file.display())
        } else {
            message.to_string()
        }));
    }
    let unreadable = |reason: &str| {
        Error::ExifTool(format!(
            "could not read the answer for {}: {reason}",
            file.display()
        ))
    };
    let json: Json = serde_json::from_str(stdout).map_err(|e| unreadable(&e.to_string()))?;
    let Some(Json::Object(object)) = json.as_array().and_then(|items| items.first()) else {
        return Err(unreadable("no object for the file"));
    };
    Ok(CurrentOrientations {
        ifd0: object.get(IFD0_ORIENTATION).and_then(orientation_value),
        xmp: object.get(XMP_ORIENTATION).and_then(orientation_value),
    })
}

/// A JSON value as an Exif orientation: a number (or a text holding one) in 1–8, else `None`.
fn orientation_value(value: &Json) -> Option<u16> {
    let number = match value {
        Json::Number(number) => number.as_u64(),
        Json::String(text) => text.trim().parse::<u64>().ok(),
        _ => None,
    }?;
    u16::try_from(number)
        .ok()
        .filter(|value| (1..=8).contains(value))
}

/// The editor's `edits` with their variables filled with one image's `values` (ADR 0017 U13-Q9;
/// see the module comment), in order. A **Set** whose value is the same after filling is kept as
/// it is; otherwise its value is cleaned ([`clean_filled`]) and, when it has no content left, the
/// edit is left out (no change). The entries an **Entries** adds are filled, those it removes are
/// not. A **Locations** strips positions before filling and cleaning by the **Set** rules, and
/// keeps a list already empty before filling. A **Clear** is kept. The first error is returned.
fn fill_edits(edits: &[Edit], values: &VariableValues) -> Result<Vec<Edit>, EditError> {
    let mut filled = Vec::with_capacity(edits.len());
    for edit in edits {
        match edit {
            Edit::Set {
                property,
                field,
                value,
            } => {
                if let Some(new) = fill_set_value(value, values)? {
                    filled.push(Edit::Set {
                        property: property.clone(),
                        field: field.clone(),
                        value: new,
                    });
                }
            }
            Edit::Entries {
                property,
                add,
                remove,
            } => {
                let add = add
                    .iter()
                    .map(|entry| variables::fill(entry, values))
                    .collect::<Result<Vec<_>, VariableError>>()
                    .map_err(EditError::Variable)?;
                filled.push(Edit::Entries {
                    property: property.clone(),
                    add,
                    remove: remove.clone(),
                });
            }
            Edit::Locations { entries } => {
                let entries = locations_without_position(entries);
                if entries.is_empty() {
                    filled.push(Edit::Locations { entries });
                } else if let Some(Value::StructList(entries)) =
                    fill_set_value(&Value::StructList(entries), values)?
                {
                    filled.push(Edit::Locations { entries });
                }
            }
            Edit::Clear { .. } => filled.push(edit.clone()),
        }
    }
    Ok(filled)
}

/// Fills a Set value, keeping an unchanged value and dropping one emptied by filling.
fn fill_set_value(value: &Value, values: &VariableValues) -> Result<Option<Value>, EditError> {
    let new = variables::fill_value(value, values).map_err(EditError::Variable)?;
    if new == *value {
        return Ok(Some(new));
    }
    let new = clean_filled(value, new);
    Ok(has_content(&new).then_some(new))
}

/// `filled`, the value `given` after [`variables::fill_value`] (the same shape), cleaned: a list
/// loses its blank entries and exact repeats (the first kept); in a structure or each entry of a
/// list of structures, at any depth, a field that lost its content by the filling is dropped, its
/// lists are cleaned the same way and an entry left with no field is dropped. Languages, fields
/// outside the structure's definition and the order of the fields are kept; a text or a Lang Alt
/// is not cleaned.
fn clean_filled(given: &Value, filled: Value) -> Value {
    match (given, filled) {
        (_, Value::List(entries)) => {
            let mut kept: Vec<String> = Vec::new();
            for entry in entries {
                if !entry.trim().is_empty() && !kept.contains(&entry) {
                    kept.push(entry);
                }
            }
            Value::List(kept)
        }
        (Value::Struct(given), Value::Struct(filled)) => {
            Value::Struct(clean_filled_struct(given, filled))
        }
        (Value::StructList(given), Value::StructList(filled)) => Value::StructList(
            given
                .iter()
                .zip(filled)
                .filter_map(|(given, filled)| {
                    let entry = clean_filled_struct(given, filled);
                    (!entry.fields.is_empty() || given.fields.is_empty()).then_some(entry)
                })
                .collect(),
        ),
        (_, filled) => filled,
    }
}

/// [`clean_filled`] on each field of a structure: a field that had content in `given` and has none
/// after filling and cleaning is dropped; the others are kept in their order.
fn clean_filled_struct(given: &StructValue, filled: StructValue) -> StructValue {
    let fields = given
        .fields
        .iter()
        .zip(filled.fields)
        .filter_map(|((_, before), (id, after))| {
            let after = clean_filled(before, after);
            (has_content(&after) || !has_content(before)).then_some((id, after))
        })
        .collect();
    StructValue { fields }
}

/// The properties of the [`Edit::Entries`] in `edits` that were left alone because of an `Open`
/// conflict (U12d-Q6): those that still have one and are not changed after [`apply_edits`]. In the
/// order of `edits`, each once.
fn entries_left_alone(metadata: &Metadata, edits: &[Edit]) -> Vec<String> {
    let mut left_alone: Vec<String> = Vec::new();
    for edit in edits {
        let Edit::Entries { property, .. } = edit else {
            continue;
        };
        if has_open_conflict(metadata, property)
            && !is_changed(metadata, property)
            && !left_alone.contains(property)
        {
            left_alone.push(property.clone());
        }
    }
    left_alone
}

/// Puts each property of a template's `add` (its + lists) that has an `Open` conflict in
/// `original`, the image as read, back to its value there, whether or not the template changed
/// it, and returns their XMP ids in the order of `add`, each once (ADR 0017 U13-Q28, as U12d-Q6
/// for the metadata window's edits).
fn restore_added_with_conflict(
    metadata: &mut Metadata,
    original: &Metadata,
    add: &[String],
) -> Vec<String> {
    let mut kept: Vec<String> = Vec::new();
    for property in add {
        if has_open_conflict(original, property) && !kept.contains(property) {
            metadata.restore(original, property);
            kept.push(property.clone());
        }
    }
    kept
}

/// Puts each changed list with qualifiers back to its value in `original` (ADR 0007 §8; see the
/// module comment) and returns their XMP ids, in the order of [`Metadata::changes`].
fn restore_qualified(metadata: &mut Metadata, original: &Metadata) -> Vec<String> {
    let marked: Vec<String> = metadata
        .changes()
        .map(|(property, _)| property)
        .filter(|property| metadata.has_qualifiers(property))
        .map(str::to_string)
        .collect();
    for property in &marked {
        metadata.restore(original, property);
    }
    marked
}

/// Sets `value` on `property`, or clears it for `None`.
fn apply(metadata: &mut Metadata, property: &str, value: Option<Value>) -> Result<(), EditError> {
    match value {
        Some(value) => metadata.set(property, value),
        None => metadata.clear(property),
    }
    .map_err(EditError::Value)
}

/// True when the Rating must be written: a number that differs from the one read, or `None` while
/// the file has a Rating other than 0 (§8: a missing value counts as 0).
fn rating_changes(current: Option<&Value>, new: Option<&Value>) -> bool {
    match (current, new) {
        (Some(current), Some(new)) => !same_value(RATING, current, new),
        (None, Some(_)) => true,
        (Some(current), None) => !is_zero(current),
        (None, None) => false,
    }
}

/// True when the Label must be written: a text that differs from the one read, or `None` while the
/// file has a Label.
fn label_changes(current: Option<&Value>, new: Option<&Value>) -> bool {
    match (current, new) {
        (Some(Value::Text(current)), Some(Value::Text(new))) => current != new,
        (_, Some(_)) => true,
        (Some(_), None) => true,
        (None, None) => false,
    }
}

/// True for a number whose value is 0 (`0`, `0.0`, `-0`, …).
fn is_zero(value: &Value) -> bool {
    match value {
        Value::Number(text) => text.trim().parse::<f64>().is_ok_and(|number| number == 0.0),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn number(text: &str) -> Value {
        Value::Number(text.to_string())
    }

    fn text(text: &str) -> Value {
        Value::Text(text.to_string())
    }

    #[test]
    fn the_same_rating_is_no_change() {
        assert!(!rating_changes(Some(&number("3")), Some(&number("3"))));
        assert!(rating_changes(Some(&number("3")), Some(&number("4"))));
        assert!(rating_changes(None, Some(&number("2"))));
        assert!(rating_changes(Some(&number("2.5")), Some(&number("2"))));
    }

    #[test]
    fn orientations_outside_one_to_eight_count_as_missing() {
        let file = Path::new("a.jpg");
        let read = |answer: &str| parse_orientations(answer, file).ok();
        assert_eq!(
            read(r#"[{"SourceFile":"a.jpg","IFD0:Orientation":6,"XMP-tiff:Orientation":"3"}]"#),
            Some(CurrentOrientations {
                ifd0: Some(6),
                xmp: Some(3)
            })
        );
        assert_eq!(
            read(r#"[{"SourceFile":"a.jpg","IFD0:Orientation":0,"XMP-tiff:Orientation":9}]"#),
            Some(CurrentOrientations::default())
        );
        assert_eq!(
            read(r#"[{"IFD0:Orientation":"Rotate 90 CW","XMP-tiff:Orientation":-1}]"#),
            Some(CurrentOrientations::default())
        );
        assert_eq!(
            read("[{\"SourceFile\":\"a.jpg\"}]\n--- stderr ---\nWarning: x\n"),
            Some(CurrentOrientations::default())
        );
        assert!(read("--- stderr ---\nError: File not found - a.jpg\n").is_none());
        assert!(read("not json").is_none());
    }

    #[test]
    fn no_rating_keeps_a_zero_and_clears_any_other_number() {
        assert!(!rating_changes(None, None));
        assert!(!rating_changes(Some(&number("0")), None));
        assert!(!rating_changes(Some(&number("0.0")), None));
        assert!(rating_changes(Some(&number("3")), None));
        assert!(rating_changes(Some(&number("-1")), None));
        assert!(rating_changes(Some(&number("high")), None));
    }

    #[test]
    fn the_same_label_is_no_change() {
        assert!(!label_changes(Some(&text("Red")), Some(&text("Red"))));
        assert!(label_changes(Some(&text("Red")), Some(&text("Blue"))));
        assert!(label_changes(Some(&text("Red")), Some(&text("red"))));
        assert!(label_changes(None, Some(&text("Red"))));
        assert!(label_changes(Some(&text("Red")), None));
        assert!(!label_changes(None, None));
    }

    const CONTACT: &str = "Iptc4xmpCore:CreatorContactInfo";
    const EMAIL: &str = "Iptc4xmpCore:CiEmailWork";
    const PHONE: &str = "Iptc4xmpCore:CiTelWork";

    fn lang_alt(entries: &[(&str, &str)]) -> Value {
        Value::LangAlt(crate::value::LangAlt::from_entries(
            entries
                .iter()
                .map(|(language, text)| (language.to_string(), text.to_string()))
                .collect(),
        ))
    }

    fn structure(fields: &[(&str, Value)]) -> Value {
        Value::Struct(StructValue {
            fields: fields
                .iter()
                .map(|(id, value)| (id.to_string(), value.clone()))
                .collect(),
        })
    }

    fn set(property: &str, value: Value) -> Edit {
        Edit::Set {
            property: property.to_string(),
            field: None,
            value,
        }
    }

    fn set_field(property: &str, field: &str, value: Value) -> Edit {
        Edit::Set {
            property: property.to_string(),
            field: Some(field.to_string()),
            value,
        }
    }

    fn clear(property: &str) -> Edit {
        Edit::Clear {
            property: property.to_string(),
            field: None,
        }
    }

    fn clear_field(property: &str, field: &str) -> Edit {
        Edit::Clear {
            property: property.to_string(),
            field: Some(field.to_string()),
        }
    }

    /// Metadata as read from a file: the values, nothing changed.
    fn read(values: &[(&str, Value)]) -> Metadata {
        let mut metadata = Metadata::new();
        for (xmp_id, value) in values {
            if let Err(error) =
                metadata.insert_read(xmp_id, value.clone(), crate::value::Origin::XmpEmbedded)
            {
                panic!("{xmp_id}: {error}");
            }
        }
        metadata
    }

    fn edited(metadata: &mut Metadata, edits: &[Edit]) {
        if let Err(error) = apply_edits(metadata, edits) {
            panic!("the edits were not applied: {error}");
        }
    }

    fn changes(metadata: &Metadata) -> Vec<(String, Option<Value>)> {
        metadata
            .changes()
            .map(|(xmp_id, value)| (xmp_id.to_string(), value.cloned()))
            .collect()
    }

    #[test]
    fn a_text_is_set() {
        let mut metadata = read(&[("photoshop:Headline", text("Gammal"))]);
        edited(&mut metadata, &[set("photoshop:Headline", text("Ny"))]);
        assert_eq!(
            changes(&metadata),
            [("photoshop:Headline".to_string(), Some(text("Ny")))]
        );
    }

    #[test]
    fn the_same_text_is_no_change() {
        let mut metadata = read(&[("photoshop:Headline", text("Samma"))]);
        edited(&mut metadata, &[set("photoshop:Headline", text("Samma"))]);
        assert_eq!(changes(&metadata), []);
    }

    #[test]
    fn the_same_text_with_an_open_conflict_is_a_change() {
        let mut metadata = read(&[("photoshop:City", text("Lund"))]);
        metadata.add_conflict(crate::value::Conflict {
            property: "photoshop:City".to_string(),
            values: vec![
                (crate::value::Origin::XmpEmbedded, text("Lund")),
                (crate::value::Origin::Iim, text("Malmö")),
            ],
            rule: ConflictRule::Open,
        });
        edited(&mut metadata, &[set("photoshop:City", text("Lund"))]);
        assert_eq!(
            changes(&metadata),
            [("photoshop:City".to_string(), Some(text("Lund")))]
        );
    }

    #[test]
    fn a_lang_alt_keeps_its_other_languages() {
        let mut metadata = read(&[(
            "dc:title",
            lang_alt(&[("x-default", "Gammal"), ("sv", "Svensk")]),
        )]);
        edited(
            &mut metadata,
            &[set("dc:title", lang_alt(&[("x-default", "Ny")]))],
        );
        assert_eq!(
            changes(&metadata),
            [(
                "dc:title".to_string(),
                Some(lang_alt(&[("x-default", "Ny"), ("sv", "Svensk")]))
            )]
        );
    }

    #[test]
    fn a_copyright_notice_may_be_cleared_by_an_edit() {
        let mut metadata = read(&[("dc:rights", lang_alt(&[("x-default", "© A")]))]);
        edited(&mut metadata, &[clear("dc:rights")]);
        assert_eq!(changes(&metadata), [("dc:rights".to_string(), None)]);
        assert!(metadata.get("dc:rights").is_none());
    }

    #[test]
    fn clearing_an_absent_property_is_no_change() {
        let mut metadata = read(&[("photoshop:Headline", text("Kvar"))]);
        edited(&mut metadata, &[clear("photoshop:City")]);
        assert_eq!(changes(&metadata), []);
    }

    #[test]
    fn a_contact_field_is_set_and_the_other_fields_kept() {
        let mut metadata = read(&[(CONTACT, structure(&[(PHONE, text("123"))]))]);
        edited(&mut metadata, &[set_field(CONTACT, EMAIL, text("a@b.se"))]);
        assert_eq!(
            changes(&metadata),
            [(
                CONTACT.to_string(),
                Some(structure(&[(EMAIL, text("a@b.se")), (PHONE, text("123"))]))
            )]
        );
    }

    #[test]
    fn the_same_contact_field_is_no_change() {
        let mut metadata = read(&[(
            CONTACT,
            structure(&[(EMAIL, text("a@b.se")), (PHONE, text("123"))]),
        )]);
        edited(&mut metadata, &[set_field(CONTACT, EMAIL, text("a@b.se"))]);
        assert_eq!(changes(&metadata), []);
    }

    #[test]
    fn a_contact_field_is_cleared_and_the_last_field_clears_the_property() {
        let mut metadata = read(&[(
            CONTACT,
            structure(&[(EMAIL, text("a@b.se")), (PHONE, text("123"))]),
        )]);
        edited(&mut metadata, &[clear_field(CONTACT, EMAIL)]);
        assert_eq!(
            changes(&metadata),
            [(
                CONTACT.to_string(),
                Some(structure(&[(PHONE, text("123"))]))
            )]
        );

        edited(&mut metadata, &[clear_field(CONTACT, PHONE)]);
        assert_eq!(changes(&metadata), [(CONTACT.to_string(), None)]);
        assert!(metadata.get(CONTACT).is_none());
    }

    #[test]
    fn clearing_an_absent_contact_field_is_no_change() {
        let mut metadata = read(&[(CONTACT, structure(&[(PHONE, text("123"))]))]);
        edited(&mut metadata, &[clear_field(CONTACT, EMAIL)]);
        assert_eq!(changes(&metadata), []);
    }

    #[test]
    fn fields_of_a_list_of_structures_or_of_a_text_are_unsupported() {
        let mut metadata = Metadata::new();
        match apply_edits(
            &mut metadata,
            &[set_field(
                "plus:ImageCreator",
                "plus:ImageCreatorName",
                text("A"),
            )],
        ) {
            Err(EditError::Unsupported(reason)) => assert_eq!(
                reason,
                "plus:ImageCreator/plus:ImageCreatorName cannot be edited field by field"
            ),
            other => panic!("expected Unsupported, got {other:?}"),
        }
        match apply_edits(
            &mut metadata,
            &[clear_field("photoshop:City", "Iptc4xmpCore:CiAdrCity")],
        ) {
            Err(EditError::Unsupported(reason)) => assert_eq!(
                reason,
                "photoshop:City/Iptc4xmpCore:CiAdrCity cannot be edited field by field"
            ),
            other => panic!("expected Unsupported, got {other:?}"),
        }
        assert_eq!(changes(&metadata), []);
    }

    #[test]
    fn an_unknown_property_is_a_value_error() {
        let mut metadata = Metadata::new();
        match apply_edits(&mut metadata, &[set("xmp:Nonsense", text("A"))]) {
            Err(EditError::Value(ValueError::UnknownProperty(property))) => {
                assert_eq!(property, "xmp:Nonsense")
            }
            other => panic!("expected a Value error, got {other:?}"),
        }
        match apply_edits(&mut metadata, &[clear("xmp:Nonsense")]) {
            Err(EditError::Value(ValueError::UnknownProperty(property))) => {
                assert_eq!(property, "xmp:Nonsense")
            }
            other => panic!("expected a Value error, got {other:?}"),
        }
    }

    const SUBJECT: &str = "dc:subject";

    fn list(entries: &[&str]) -> Value {
        Value::List(entries.iter().map(|entry| entry.to_string()).collect())
    }

    fn entries(property: &str, add: &[&str], remove: &[&str]) -> Edit {
        Edit::Entries {
            property: property.to_string(),
            add: add.iter().map(|entry| entry.to_string()).collect(),
            remove: remove.iter().map(|entry| entry.to_string()).collect(),
        }
    }

    #[test]
    fn entries_are_added_at_the_end_and_the_old_ones_kept() {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &["vinter", "älg"], &[])]);
        assert_eq!(
            changes(&metadata),
            [(
                SUBJECT.to_string(),
                Some(list(&["sol", "hav", "vinter", "älg"]))
            )]
        );
    }

    #[test]
    fn an_entry_already_there_is_not_added_twice() {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(
            &mut metadata,
            &[entries(SUBJECT, &["hav", "hav", "is"], &[])],
        );
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["sol", "hav", "is"])))]
        );
    }

    #[test]
    fn entries_are_removed_and_the_others_kept() {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &[], &["sol"])]);
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["hav"])))]
        );

        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &[], &["skog"])]);
        assert_eq!(changes(&metadata), []);
        assert_eq!(
            metadata.get(SUBJECT).map(|stored| stored.value.clone()),
            Some(list(&["sol", "hav"]))
        );
    }

    #[test]
    fn add_and_remove_in_one_edit() {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &["is"], &["sol"])]);
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["hav", "is"])))]
        );
    }

    #[test]
    fn the_comparison_is_exact_text() {
        let mut metadata = read(&[(SUBJECT, list(&["sol"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &[], &["Sol"])]);
        assert_eq!(changes(&metadata), []);
        assert_eq!(
            metadata.get(SUBJECT).map(|stored| stored.value.clone()),
            Some(list(&["sol"]))
        );

        edited(&mut metadata, &[entries(SUBJECT, &["Sol"], &[])]);
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["sol", "Sol"])))]
        );
    }

    #[test]
    fn removing_every_entry_clears_the_property() {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &[], &["hav", "sol"])]);
        assert_eq!(changes(&metadata), [(SUBJECT.to_string(), None)]);
        assert!(metadata.get(SUBJECT).is_none());
    }

    #[test]
    fn adding_to_an_absent_property_sets_it() {
        let mut metadata = read(&[("photoshop:Headline", text("Kvar"))]);
        edited(&mut metadata, &[entries(SUBJECT, &["is"], &[])]);
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["is"])))]
        );

        // Nothing to add to an absent property is no change, never a clear.
        let mut metadata = read(&[("photoshop:Headline", text("Kvar"))]);
        edited(&mut metadata, &[entries(SUBJECT, &["", "  "], &["sol"])]);
        assert_eq!(changes(&metadata), []);
    }

    /// `dc:subject` `["sol", "hav"]` with an `Open` conflict against the IIM entries `["sol"]`.
    fn subject_with_an_open_conflict() -> Metadata {
        let mut metadata = read(&[(SUBJECT, list(&["sol", "hav"]))]);
        metadata.add_conflict(crate::value::Conflict {
            property: SUBJECT.to_string(),
            values: vec![
                (crate::value::Origin::XmpEmbedded, list(&["sol", "hav"])),
                (crate::value::Origin::Iim, list(&["sol"])),
            ],
            rule: ConflictRule::Open,
        });
        metadata
    }

    #[test]
    fn no_change_keeps_an_open_conflict() {
        let mut metadata = subject_with_an_open_conflict();
        edited(&mut metadata, &[entries(SUBJECT, &["hav"], &[])]);
        assert_eq!(changes(&metadata), []);
        assert!(has_open_conflict(&metadata, SUBJECT));
    }

    #[test]
    fn only_blank_entries_left_clears_the_property() {
        let mut metadata = read(&[(SUBJECT, list(&["", "sol"]))]);
        edited(&mut metadata, &[entries(SUBJECT, &[], &["sol"])]);
        assert_eq!(changes(&metadata), [(SUBJECT.to_string(), None)]);
        assert!(metadata.get(SUBJECT).is_none());
    }

    #[test]
    fn an_open_conflict_is_left_alone() {
        let mut metadata = subject_with_an_open_conflict();
        edited(&mut metadata, &[entries(SUBJECT, &["vinter"], &["sol"])]);
        assert_eq!(changes(&metadata), []);
        assert_eq!(
            metadata.get(SUBJECT).map(|stored| stored.value.clone()),
            Some(list(&["sol", "hav"]))
        );
        assert!(has_open_conflict(&metadata, SUBJECT));
    }

    #[test]
    fn entries_after_a_decided_conflict_are_applied() {
        let mut metadata = subject_with_an_open_conflict();
        edited(
            &mut metadata,
            &[
                set(SUBJECT, list(&["sol"])),
                entries(SUBJECT, &["vinter"], &[]),
            ],
        );
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["sol", "vinter"])))]
        );
    }

    #[test]
    fn entries_on_a_text_or_a_structure_list_are_unsupported() {
        let mut metadata = Metadata::new();
        for property in ["photoshop:City", "Iptc4xmpExt:LocationCreated"] {
            match apply_edits(&mut metadata, &[entries(property, &["A"], &[])]) {
                Err(EditError::Unsupported(reason)) => {
                    assert_eq!(reason, format!("{property} is not a list of entries"))
                }
                other => panic!("{property}: expected Unsupported, got {other:?}"),
            }
        }
        match apply_edits(&mut metadata, &[entries("xmp:Nonsense", &["A"], &[])]) {
            Err(EditError::Value(ValueError::UnknownProperty(property))) => {
                assert_eq!(property, "xmp:Nonsense")
            }
            other => panic!("expected a Value error, got {other:?}"),
        }
        assert_eq!(changes(&metadata), []);
    }

    const CITY: &str = "Iptc4xmpExt:City";
    const COUNTRY: &str = "Iptc4xmpExt:CountryName";
    const LATITUDE: &str = "exif:GPSLatitude";

    fn location(fields: &[(&str, Value)]) -> StructValue {
        StructValue {
            fields: fields
                .iter()
                .map(|(id, value)| (id.to_string(), value.clone()))
                .collect(),
        }
    }

    fn city(name: &str) -> StructValue {
        location(&[(CITY, text(name))])
    }

    fn located(entries: Vec<StructValue>) -> Metadata {
        read(&[(LOCATION_CREATED, Value::StructList(entries))])
    }

    fn assert_locations(metadata: &Metadata, entries: Vec<StructValue>) {
        assert_eq!(
            metadata.get(LOCATION_CREATED).map(|stored| &stored.value),
            Some(&Value::StructList(entries))
        );
    }

    #[test]
    fn changing_the_city_keeps_the_images_position() {
        let mut metadata = located(vec![location(&[
            (CITY, text("Oslo")),
            (LATITUDE, number("59.91")),
        ])]);
        let entries = vec![location(&[
            (LATITUDE, number("55.60")),
            (COUNTRY, text("Sverige")),
            (CITY, text("Lund")),
        ])];
        edited(&mut metadata, &[Edit::Locations { entries }]);
        assert_locations(
            &metadata,
            vec![location(&[
                (CITY, text("Lund")),
                (COUNTRY, text("Sverige")),
                (LATITUDE, number("59.91")),
            ])],
        );
    }

    #[test]
    fn locations_add_no_position_to_an_image_without_one() {
        let entries = vec![
            location(&[(LATITUDE, number("55.60"))]),
            location(&[(CITY, text("Lund")), (LATITUDE, number("55.60"))]),
        ];
        for mut metadata in [located(vec![city("Oslo")]), Metadata::new()] {
            edited(
                &mut metadata,
                &[Edit::Locations {
                    entries: entries.clone(),
                }],
            );
            assert_locations(&metadata, vec![city("Lund")]);
        }
    }

    #[test]
    fn empty_locations_keep_only_the_first_position() {
        let mut metadata = located(vec![location(&[
            (CITY, text("Oslo")),
            (LATITUDE, number("59.91")),
        ])]);
        edited(&mut metadata, &[Edit::Locations { entries: vec![] }]);
        assert_locations(&metadata, vec![location(&[(LATITUDE, number("59.91"))])]);
    }

    #[test]
    fn empty_or_blank_locations_clear_the_property_without_a_position() {
        for entries in [vec![], vec![city(" ")]] {
            let mut metadata = located(vec![city("Oslo")]);
            edited(&mut metadata, &[Edit::Locations { entries }]);
            assert_eq!(changes(&metadata), [(LOCATION_CREATED.to_string(), None)]);
        }
    }

    #[test]
    fn equal_places_keep_the_position_in_the_second_entry() {
        let current = vec![
            city("Oslo"),
            location(&[
                (CITY, text("Lund")),
                (COUNTRY, text("Sverige")),
                (LATITUDE, number("55.60")),
            ]),
        ];
        let entries = vec![
            city("Oslo"),
            location(&[(COUNTRY, text("Sverige")), (CITY, text("Lund"))]),
        ];
        let mut metadata = located(current.clone());
        edited(&mut metadata, &[Edit::Locations { entries }]);
        assert_eq!(changes(&metadata), []);
        assert_locations(&metadata, current);
    }

    #[test]
    fn locations_decide_an_open_conflict_even_with_the_same_places() {
        let current = vec![location(&[
            (CITY, text("Oslo")),
            (LATITUDE, number("59.91")),
        ])];
        for name in ["Oslo", "Lund"] {
            let mut metadata = located(current.clone());
            metadata.add_conflict(crate::value::Conflict {
                property: LOCATION_CREATED.to_string(),
                values: vec![
                    (
                        crate::value::Origin::XmpEmbedded,
                        Value::StructList(current.clone()),
                    ),
                    (
                        crate::value::Origin::Exif,
                        Value::StructList(vec![city("Bergen")]),
                    ),
                ],
                rule: ConflictRule::Open,
            });
            let edits = [Edit::Locations {
                entries: vec![city(name)],
            }];
            edited(&mut metadata, &edits);
            assert_eq!(
                changes(&metadata),
                [(
                    LOCATION_CREATED.to_string(),
                    Some(Value::StructList(vec![location(&[
                        (CITY, text(name)),
                        (LATITUDE, number("59.91")),
                    ])])),
                )]
            );
            assert!(entries_left_alone(&metadata, &edits).is_empty());
        }
    }

    #[test]
    fn locations_fill_variables_after_removing_the_position() {
        let edits = [Edit::Locations {
            entries: vec![location(&[
                (CITY, text("{folder}")),
                (LATITUDE, number("55.60")),
            ])],
        }];
        let fill = |folder: &str| {
            fill_edits(
                &edits,
                &VariableValues {
                    folder: folder.to_string(),
                    ..Default::default()
                },
            )
            .unwrap()
        };
        assert_eq!(
            fill("Lund"),
            [Edit::Locations {
                entries: vec![city("Lund")]
            }]
        );
        assert!(fill("").is_empty());
        let without_position = [Edit::Locations {
            entries: vec![city("{folder}")],
        }];
        assert!(
            fill_edits(&without_position, &VariableValues::default())
                .unwrap()
                .is_empty()
        );
        let position_only = [Edit::Locations {
            entries: vec![location(&[(LATITUDE, number("55.60"))])],
        }];
        assert_eq!(
            fill_edits(&position_only, &VariableValues::default()).unwrap(),
            [Edit::Locations { entries: vec![] }]
        );
    }

    #[test]
    fn errors_are_shown_in_english() {
        let unsupported = EditError::Unsupported("rating 6 is outside -1..5".to_string());
        assert_eq!(unsupported.to_string(), "rating 6 is outside -1..5");
        let value = EditError::Value(ValueError::Empty("xmp:Label".to_string()));
        assert_eq!(
            value.to_string(),
            "the value was not accepted: xmp:Label: the value is empty (clear the property instead)"
        );
        let plan = EditError::Plan(PlanError::NotEditable("photoshop:Urgency".to_string()));
        assert_eq!(
            plan.to_string(),
            "the write could not be planned: photoshop:Urgency is a deprecated IIM property and \
             cannot be edited"
        );
        let template = EditError::Template(TemplateError::UnknownProperty("foo:Bar".to_string()));
        assert_eq!(
            template.to_string(),
            "the template could not be applied: unknown property foo:Bar"
        );
    }
}
