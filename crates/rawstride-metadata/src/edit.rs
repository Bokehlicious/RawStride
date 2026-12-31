//! Edits of one image written through the write plan and the safe write (ADR 0007 §8, §9, §10,
//! §15; I9a, T87; I9b, T88).
//!
//! [`ExifTool::write_rating_safely`] writes a star rating, a colour label or both the way §15 asks
//! for embedded writes: no longer with `-overwrite_original_in_place`, but as a
//! [`WritePlan`](crate::write_plan::WritePlan) applied by [`ExifTool::write_safely`]
//! (§9: a verified temporary copy replaces the original):
//!
//! 1. A file kind that cannot hold ratings, or stars outside −1…5, is
//!    [`EditError::Unsupported`] ("ratings are not supported for …", "rating … is outside -1..5",
//!    the texts of the removed in-place write); nothing is read or written.
//! 2. The file is read with [`ExifTool::read_metadata`], which also gives the [`FileState`] the plan
//!    needs (IIM, checksum, Exif fields).
//! 3. Only the halves the [`RatingChange`] changes are looked at: the other one gives no argument,
//!    whatever the file holds (ADR 0032 Q-E34).
//! 4. **Rating** (`xmp:Rating`, §8): a number is set, `None` clears it. It is written only when it
//!    changes: the same number as read is no change, and `None` is no change while the file has no
//!    Rating or a Rating of 0 (§8: a missing value counts as 0, so a `0` written by another program
//!    is not removed).
//! 5. **Label** (`xmp:Label`): a text is set, `None` clears it; the same text as read, or `None`
//!    while the file has no Label, is no change.
//! 6. [`write_plan::plan`] makes the plan with the options' [`WriteSettings`]; then
//!    [`ExifTool::write_safely`] writes it. An empty plan is [`WriteReport::Unchanged`] there, so a
//!    rating that is already in the file writes nothing, and a manufacturer RAW without a sidecar
//!    gets none for an empty rating. The RAW file itself is never written (§4.2); its sidecar is.
//!
//! For a manufacturer RAW's sidecar, [`EditOptions::writer`] may let RawStride make each of the writes
//! here, with ExifTool after a refusal (`sidecar_write.rs`, ADR 0032 H2).
//!
//! [`ExifTool::write_edits_safely`] writes the editor's [`Edit`]s of single properties (I10d,
//! T97): a file kind that cannot hold metadata is [`EditError::Unsupported`] with the same text as
//! [`ExifTool::apply_template_file_safely`]; then the file is read, [`apply_edits`] applies the edits
//! in order, and the plan is made and written as above. The result is an [`EditReport`]: the safe write's report
//! and the plan's [`WriteNotice`]s, which the user is told about (§5.2: an IIM value cut to its
//! byte limit; §5.4: IIM converted to UTF-8; Q1: a conflict kept and no checksum written). They are
//! empty when nothing was written, except that an **Entries** or **ChangedList** edit left alone
//! because of an `Open` conflict (below) is always named in a [`WriteNotice::ConflictKept`], also
//! when nothing was written, and only once (ADR 0017 U12d-Q6, U12d-Q12).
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
//! removes, which name the file's own entries; a **ChangedList** edit fills its wanted entries as a
//! **Set** of them, but not those read (an empty wanted list is kept: it empties the property); a
//! **Clear** is as it is. The first variable that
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
//! - **ChangedList** writes a list the user changed in the metadata window, with the entries that
//!   were read and those wanted now (ADR 0017 U12d-Q11). An `Open` conflict is looked at first and
//!   leaves the property alone as for **Entries** (U12d-Q12). While the file's entries are those
//!   read (the same texts in the same order; no value is an empty list), it is a **Set** of the
//!   wanted list, or a **Clear** when that is empty. Otherwise another program has changed the
//!   list, and only what the user changed is applied to the file's entries. The window shows an
//!   entry with a comma as several ([`list_entries`]), so an entry read is compared by these pieces:
//!   it is taken out of the file's when one of them is no longer wanted. Then each wanted entry
//!   the list lacks is appended once, in order, but not a piece of an entry read: that one is
//!   still there, or the other program has removed it. Only the wanted pieces left of an entry
//!   taken out here are appended. The result clears or is no change as for **Entries**.
//! - **Locations** replaces the places in Location Created and carries over its first position
//!   from XMP or Location Created. Equal places keep the current list unless deciding an open
//!   conflict, in which case a camera-filled position is left out of the write.
//!   Before filling variables, incoming position fields and empty entries are removed. A list
//!   already empty then requests removal of the places. A list emptied by filling is no change.
//! - **Position** sets or removes the first position in Location Created and its top-level XMP
//!   GPS tags (ADR 0007 §6.7). In the same call, send **Position** after any edit of Location
//!   Created. Setting can keep a different existing position. Removing an XMP
//!   position lets the camera's Exif GPS supply it again on the next read.
//! - **Numbered** is a **Set** of a whole list of structures, or a **Locations**, that also says
//!   which of the sidecar's entries each entry comes from ([`crate::sidecar_entries`], ADR 0032
//!   Q-E33). An entry without content is left out; the numbers follow their entries. The other
//!   edits that change the entry that is there (a field, a position, a template's field) know its
//!   number themselves. A **Set** or a **Locations** alone says nothing of it.
//! - **MatchedPosition** sets a position matched from a track (ADR 0028 L7-Q7, L7-Q37), as
//!   **Position** with `keep_other: false` does, but only to the image that was matched. The image
//!   and its sidecar are then read as [`ExifTool::read_times_and_positions`] reads them: one that is
//!   unreadable or damaged is [`EditError::Read`]. A capture time that differs in any part from the
//!   one matched, or none, is [`EditError::CaptureTimeChanged`], checked before anything else.
//!   With `keep_existing` the position is set only when the image has none
//!   ([`ImagePosition::Missing`]); one that cannot be used counts as there. This is decided in
//!   [`ExifTool::write_edits_safely`]; [`apply_edits`] alone refuses the edit.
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
//! **Another program saving the sidecar meanwhile** (ADR 0032 Q-E25): each of these writes, and the
//! capture time's, takes the RAW's sidecar before it reads the values, and the safe write compares
//! it before the replace. One that changed or appeared starts the whole write over once, so the
//! change is made on the other program's values; after a second time nothing is written
//! (`ExifTool::start_over_once`). A new start is noted, so that the caller can read the values again
//! ([`MetadataBackend::take_started_over`](crate::MetadataBackend::take_started_over)).
//!
//! The old in-place write of ratings and templates (without the plan, the safe write or the
//! journal), kept for the Tauri app by owner decision D7, was removed after that app was retired
//! (T207; owner, 2026-11-19; T211).
//!
//! [`FileState`]: crate::write_plan::FileState

use std::borrow::Cow;
use std::fmt;
use std::path::Path;

use serde_json::Value as Json;

use crate::iim::Fallback;
use crate::journal::Journal;
use crate::properties::{self, Occurrence, ValueKind};
use crate::reconcile::same_value;
use crate::safe_write::{Before, ImageCheck, SafeWriteError, WriteReport};
use crate::sidecar_entries::{
    EntryRead, FieldOrigin, ListOrigin, NumberedList, Numbers, field as field_of,
};
use crate::sidecar_write::{PlannedWrite, SidecarWriter, Unedited};
use crate::template::{self, LOCATION_CREATED, TemplateError, has_content};
use crate::template_file::TemplateFile;
use crate::time_and_position::{ImagePosition, ImageTime, TimeAndPosition};
use crate::value::{
    ConflictRule, GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LATITUDE, GPS_LONGITUDE, LOCATION_POSITION,
    Metadata, Position, PositionChange, PositionSource, StructValue, Value, ValueError,
    same_position,
};
use crate::variables::{self, VariableError, VariableValues};
use crate::write_plan::{self, PlanError, WriteNotice, WriteSettings, XMP_ORIENTATION, XmpWrite};
use crate::{Error, ExifTool, RatingChange, supports_rating, supports_sidecar};

/// The Rating property (§8).
const RATING: &str = "xmp:Rating";
/// The colour label (not IPTC; kept for Adobe and Photo Mechanic, §3).
const LABEL: &str = "xmp:Label";
/// The Exif orientation in IFD0, as ExifTool names it with `-G1` (ADR 0024 §2.2). In XMP it is
/// [`XMP_ORIENTATION`].
const IFD0_ORIENTATION: &str = "IFD0:Orientation";
/// The largest coordinates in degrees and the largest altitude in metres that an edit accepts.
pub(crate) const MAX_LATITUDE: f64 = 90.0;
pub(crate) const MAX_LONGITUDE: f64 = 180.0;
pub(crate) const MAX_ALTITUDE: f64 = 100_000.0;
/// The line `ExifTool::execute` puts between standard output and standard error.
const STDERR_MARKER: &str = "--- stderr ---\n";

/// The choices that change how an edit is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EditOptions {
    /// What the write plan writes (create IIM or not); the settings screen is I10.
    pub settings: WriteSettings,
    /// The encoding for IIM and Exif text that is neither ASCII nor UTF-8 when the file is read.
    pub fallback: Fallback,
    /// Who writes a manufacturer RAW's sidecar first (ADR 0032 H2).
    pub writer: SidecarWriter,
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
    /// The image no longer has the capture time its position was matched by (ADR 0028 L7-Q37);
    /// nothing was written.
    CaptureTimeChanged,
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
            EditError::CaptureTimeChanged => {
                f.write_str("its capture time has changed since it was matched")
            }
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
    /// Writes a list `property` (as for [`Edit::Entries`]) that the user changed after it was read,
    /// and keeps what another program has changed in the file since (ADR 0017 U12d-Q11).
    ChangedList {
        /// The XMP id of a property of the table.
        property: String,
        /// The entries as they were read, exactly; empty when there was no value.
        read: Vec<String>,
        /// All entries the list is to have, in order, with their variables; empty to clear it.
        wanted: Vec<String>,
    },
    /// Replaces the places in Location Created, keeping the image's own position.
    Locations { entries: Vec<StructValue> },
    /// A whole list of structures that says where its entries come from: an [`Edit::Set`] of a
    /// list without a field, or an [`Edit::Locations`].
    Numbered {
        edit: Box<Edit>,
        /// The list as the reading gave it ([`Metadata::entries_read`]), not the one shown, and
        /// one number for each entry of `edit`. With another count they say nothing.
        origin: ListOrigin,
    },
    /// Sets or removes the position in Location Created and the top-level XMP GPS tags.
    Position {
        position: Option<PositionEdit>,
        /// When setting, keep an existing position with different coordinates.
        keep_other: bool,
    },
    /// Sets a position matched from a track, only while the image is the one that was matched
    /// (ADR 0028 L7). Only [`ExifTool::write_edits_safely`] can apply it.
    MatchedPosition {
        position: PositionEdit,
        /// The capture time [`ExifTool::read_times_and_positions`] gave when it was matched.
        capture_time: ImageTime,
        /// Leave an image that has any position, also one that cannot be used, as it is.
        keep_existing: bool,
    },
}

/// Coordinates and optional altitude as plain signed decimal texts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PositionEdit {
    /// Latitude in degrees.
    pub latitude: String,
    /// Longitude in degrees.
    pub longitude: String,
    /// Altitude in metres.
    pub altitude: Option<String>,
}

/// The result of [`ExifTool::write_edits_safely`] and [`ExifTool::apply_template_file_safely`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditReport {
    /// What the safe write did.
    pub report: WriteReport,
    /// What the user is told about the write (§5.2, §5.4, Q1); empty when nothing was written,
    /// except for a [`WriteNotice::ConflictKept`] of each [`Edit::Entries`] and
    /// [`Edit::ChangedList`] (edits) or + list (a template's `add`) left alone because of an `Open`
    /// conflict (U12d-Q6, U12d-Q12, U13-Q28) and a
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
        Edit::ChangedList {
            property,
            read,
            wanted,
        } => return apply_changed_list(metadata, property, read, wanted),
        Edit::Locations { entries } => {
            let origin = metadata.list_origin(LOCATION_CREATED);
            // Without places the property is cleared. Else nothing is said of where they come from.
            let is_cleared = entries.is_empty();
            let numbers = is_cleared.then(|| Numbers::all_removed(origin.olds().len()));
            let origin = ListOrigin {
                numbers,
                is_cleared: is_cleared || origin.is_cleared,
                ..origin
            };
            let entries = NumberedList::new(entries.clone(), origin, true);
            return apply_locations(metadata, entries);
        }
        Edit::Numbered { edit, origin } => {
            let (property, entries) = whole_list(edit)?;
            let is_created = property == LOCATION_CREATED;
            let mut list = NumberedList::new(entries.to_vec(), origin.clone(), is_created);
            list.drop_emptied();
            return if matches!(**edit, Edit::Locations { .. }) {
                apply_locations(metadata, list)
            } else {
                set_list_or_clear(metadata, property, list)
            };
        }
        Edit::Position {
            position,
            keep_other,
        } => {
            return apply_position(metadata, position.as_ref(), *keep_other);
        }
        // `matched_edits` replaces it. Here nothing says that the image is the one matched.
        Edit::MatchedPosition { .. } => {
            return Err(EditError::Unsupported(
                "a matched position needs the image's own capture time".to_string(),
            ));
        }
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
            let origin = metadata.list_origin(property);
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
                    set_if_changed(metadata, property, Value::Struct(result))?;
                    metadata.set_field_origin(property, origin, field, false);
                    Ok(())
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
                        other => {
                            metadata.set_field_origin(property, origin, field, true);
                            other
                        }
                    }
                }
            }
        }
    }
}

/// The property and the entries of an edit that sets a whole list of structures.
fn whole_list(edit: &Edit) -> Result<(&str, &[StructValue]), EditError> {
    match edit {
        Edit::Set {
            property,
            field: None,
            value: Value::StructList(entries),
        } => Ok((property, entries)),
        Edit::Locations { entries } => Ok((LOCATION_CREATED, entries)),
        _ => Err(EditError::Unsupported(
            "only a whole list of structures can say where its entries come from".to_string(),
        )),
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
    let Some(current) = entries_to_change(metadata, property)? else {
        return Ok(());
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
    set_entries(metadata, property, &current, result)
}

/// Applies [`Edit::ChangedList`]: the `wanted` entries while the list `property` still has the
/// entries that were `read`, else [`changed_entries`] (see the module comment).
fn apply_changed_list(
    metadata: &mut Metadata,
    property: &str,
    read: &[String],
    wanted: &[String],
) -> Result<(), EditError> {
    // The conflict comes before the comparison: when only IIM was changed, the value is still the
    // one read, and setting the list would remove the new IIM entry.
    let Some(current) = entries_to_change(metadata, property)? else {
        return Ok(());
    };
    if current != read {
        let result = changed_entries(&current, read, wanted);
        return set_entries(metadata, property, &current, result);
    }
    if wanted.is_empty() {
        clear_if_present(metadata, property)
    } else {
        set_if_changed(metadata, property, Value::List(wanted.to_vec()))
    }
}

/// The file's entries `current` with only what the user changed from `read` to `wanted`. An entry
/// read is compared by its pieces ([`list_entries`]), as the user saw it.
fn changed_entries(current: &[String], read: &[String], wanted: &[String]) -> Vec<String> {
    let mut result: Vec<String> = Vec::new();
    // The pieces of the entries taken out here: those still wanted are not lost with the others.
    let mut taken_out: Vec<String> = Vec::new();
    for entry in current {
        let pieces = list_entries(entry);
        if read.contains(entry) && pieces.iter().any(|piece| !wanted.contains(piece)) {
            taken_out.extend(pieces);
        } else {
            result.push(entry.clone());
        }
    }
    let shown: Vec<String> = read.iter().flat_map(|entry| list_entries(entry)).collect();
    for entry in wanted {
        let added = !shown.contains(entry) || taken_out.contains(entry);
        if added && !entry.trim().is_empty() && !result.contains(entry) {
            result.push(entry.clone());
        }
    }
    result
}

/// The entries of a list's text as the metadata window shows it: split at `,`, each part trimmed,
/// empty parts dropped (T108). So an entry with a comma gives several.
pub fn list_entries(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

/// The file's entries of the list `property`; `None` when its XMP and IIM entries differ and the
/// user has not decided them, so it is left alone (ADR 0017 U12d-Q6). An earlier edit of the same
/// call that changed the property has decided the conflict, so its value is given.
fn entries_to_change(
    metadata: &Metadata,
    property: &str,
) -> Result<Option<Vec<String>>, EditError> {
    let def = properties::property(property)
        .ok_or_else(|| EditError::Value(ValueError::UnknownProperty(property.to_string())))?;
    if def.occurrence != Occurrence::Multi || matches!(def.kind, ValueKind::Struct(_)) {
        return Err(EditError::Unsupported(format!(
            "{property} is not a list of entries"
        )));
    }
    if has_open_conflict(metadata, property) && !is_changed(metadata, property) {
        return Ok(None);
    }
    Ok(Some(
        match metadata.get(property).map(|stored| &stored.value) {
            Some(Value::List(entries)) => entries.clone(),
            _ => Vec::new(),
        },
    ))
}

/// Writes `result` over the `current` entries of the list `property`; no change when they are the
/// same, and a clear when nothing is left.
fn set_entries(
    metadata: &mut Metadata,
    property: &str,
    current: &[String],
    result: Vec<String>,
) -> Result<(), EditError> {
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
    entries.iter().filter_map(without_position).collect()
}

/// The entry without its position fields; `None` when it has no others.
pub(crate) fn without_position(entry: &StructValue) -> Option<StructValue> {
    let fields: Vec<_> = entry
        .fields
        .iter()
        .filter(|(id, _)| !LOCATION_POSITION.contains(&id.as_str()))
        .cloned()
        .collect();
    (!fields.is_empty()).then_some(StructValue { fields })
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

pub(crate) fn sort_locations(entries: &mut [StructValue]) {
    if let Some(def) = properties::struct_def("Location") {
        for entry in entries {
            template::sort_fields(entry, def);
        }
    }
}

fn current_locations(metadata: &Metadata) -> &[StructValue] {
    match metadata.get(LOCATION_CREATED).map(|stored| &stored.value) {
        Some(Value::StructList(entries)) => entries,
        _ => &[],
    }
}

fn current_position(metadata: &Metadata) -> Option<&Position> {
    match metadata.position_change() {
        Some(PositionChange::Set(position)) => Some(position),
        Some(PositionChange::Remove) => None,
        None => metadata.position(),
    }
}

fn has_non_camera_position(metadata: &Metadata) -> bool {
    current_position(metadata).is_some_and(|position| position.source != PositionSource::Camera)
}

/// The places as they are now, with what is known of where they come from.
fn numbered_locations(metadata: &Metadata) -> NumberedList {
    let origin = metadata.list_origin(LOCATION_CREATED);
    NumberedList::new(current_locations(metadata).to_vec(), origin, true)
}

/// Applies [`Edit::Locations`] to the current entries, already reconciled with GPS.
fn apply_locations(metadata: &mut Metadata, entries: NumberedList) -> Result<(), EditError> {
    let current = current_locations(metadata);
    let result = if same_locations_without_position(entries.values(), current) {
        if !has_open_conflict(metadata, LOCATION_CREATED) {
            return Ok(());
        }
        let mut places = numbered_locations(metadata);
        if current_position(metadata)
            .is_some_and(|position| position.source == PositionSource::Camera)
        {
            places.remove_first_position();
        }
        places
    } else {
        let mut places = entries;
        places.remove_positions();
        if has_non_camera_position(metadata)
            && let Some(first) = current.first()
        {
            places.put_position(first);
        }
        places.sort_fields();
        places
    };
    set_list_or_clear(metadata, LOCATION_CREATED, result)
}

/// Sets the entries on `property`, or clears it when none has content, and says where they come
/// from.
fn set_list_or_clear(
    metadata: &mut Metadata,
    property: &str,
    mut list: NumberedList,
) -> Result<(), EditError> {
    let is_empty = list.values().is_empty() || {
        let value = Value::StructList(list.values().to_vec());
        match set_if_changed(metadata, property, value) {
            Err(EditError::Value(ValueError::Empty(_))) => true,
            other => {
                other?;
                false
            }
        }
    };
    if is_empty {
        list.drop_emptied();
        clear_if_present(metadata, property)?;
    }
    if is_changed(metadata, property) {
        let (_, origin) = list.into_parts();
        metadata.set_list_origin(property, origin);
    }
    Ok(())
}

fn apply_position(
    metadata: &mut Metadata,
    edit: Option<&PositionEdit>,
    keep_other: bool,
) -> Result<(), EditError> {
    let Some(edit) = edit else {
        if has_non_camera_position(metadata) {
            let mut locations = numbered_locations(metadata);
            locations.remove_first_position();
            set_list_or_clear(metadata, LOCATION_CREATED, locations)?;
            metadata.set_position(None);
        }
        metadata.set_position_removed(true);
        if metadata.has_xmp_gps()
            || matches!(metadata.position_change(), Some(PositionChange::Set(_)))
        {
            metadata.set_position_change(PositionChange::Remove);
        }
        return Ok(());
    };

    validate_position_number(&edit.latitude, "Latitude", MAX_LATITUDE)?;
    validate_position_number(&edit.longitude, "Longitude", MAX_LONGITUDE)?;
    if let Some(altitude) = &edit.altitude {
        validate_position_number(altitude, "Altitude", MAX_ALTITUDE)?;
    }
    let position = Position {
        latitude: edit.latitude.clone(),
        longitude: edit.longitude.clone(),
        altitude: edit.altitude.clone(),
        source: PositionSource::Xmp,
    };
    let current = current_position(metadata);
    if keep_other && current.is_some_and(|old| !same_position(old, &position)) {
        return Ok(());
    }

    let fields = position_fields(&position);
    let locations = current_locations(metadata);
    let matches_current = location_position_matches(locations.first(), &fields);
    let matches_stored = is_changed(metadata, LOCATION_CREATED)
        || location_position_matches(metadata.stored_location_position(), &fields);
    if current == Some(&position) && matches_current && matches_stored {
        return Ok(());
    }
    let mut locations = numbered_locations(metadata);
    locations.replace_first_position(&fields);
    let (locations, origin) = locations.into_parts();
    let value = Value::StructList(locations);
    if matches_current && !matches_stored {
        // The reconciled entry already shows these GPS values, but they must be stored too.
        metadata
            .set(LOCATION_CREATED, value)
            .map_err(EditError::Value)?;
    } else {
        set_if_changed(metadata, LOCATION_CREATED, value)?;
    }
    if is_changed(metadata, LOCATION_CREATED) {
        metadata.set_list_origin(LOCATION_CREATED, origin);
    }
    metadata.set_position_change(PositionChange::Set(Box::new(position)));
    metadata.set_position_removed(false);
    Ok(())
}

fn validate_position_number(text: &str, name: &str, max: f64) -> Result<(), EditError> {
    if is_position_number(text, max) {
        return Ok(());
    }
    Err(EditError::Unsupported(format!(
        "{name} must be a plain decimal number within its valid range."
    )))
}

/// Whether it is a plain decimal number, with or without a sign, no further from 0 than `max`.
pub(crate) fn is_position_number(text: &str, max: f64) -> bool {
    let digits = text.strip_prefix(['-', '+']).unwrap_or(text);
    digits.bytes().all(|b| b.is_ascii_digit() || b == b'.')
        && text.parse::<f64>().is_ok_and(|value| value.abs() <= max)
}

fn position_fields(position: &Position) -> StructValue {
    let mut fields = Vec::new();
    let mut push =
        |id: &str, text: &str| fields.push((id.to_string(), Value::Number(text.to_string())));
    if let Some((amount, reference)) = position.altitude_parts() {
        push(GPS_ALTITUDE, amount);
        push(GPS_ALTITUDE_REF, reference);
    }
    push(GPS_LONGITUDE, &position.longitude);
    push(GPS_LATITUDE, &position.latitude);
    StructValue { fields }
}

fn location_position_matches(entry: Option<&StructValue>, expected: &StructValue) -> bool {
    let number = |value: &Value| match value {
        Value::Number(text) => text.parse::<f64>().ok(),
        _ => None,
    };
    let Some(entry) = entry else {
        return false;
    };
    LOCATION_POSITION.iter().all(|field| {
        let actual = entry.fields.iter().find(|(id, _)| id == field);
        let expected = expected.fields.iter().find(|(id, _)| id == field);
        match (actual, expected) {
            (Some((_, actual)), Some((_, expected))) => number(actual) == number(expected),
            (None, None) => true,
            _ => false,
        }
    })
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
    /// Runs one whole write of `image`, from the read of its values, with its sidecar as it was
    /// before that. Runs it once more when another program changed the sidecar, or made one,
    /// before the replace, and notes that. A refusal of the values as they were read is not looked
    /// into.
    pub(crate) fn start_over_once<T>(
        &mut self,
        image: &Path,
        mut write: impl FnMut(&mut Self, &Before) -> Result<T, EditError>,
    ) -> Result<T, EditError> {
        self.note_started_over(false);
        let mut again = false;
        loop {
            self.clear_write_note();
            let before = Before::take(image)
                .map_err(EditError::Read)?
                .map_err(EditError::Write)?;
            // The changed sidecar was removed before it could be read: none is made (Q-E35).
            if again && before == Before::NoSidecar {
                return Err(EditError::Write(SafeWriteError::removed(image)));
            }
            let error = match write(self, &before) {
                Err(EditError::Read(error)) => match before.unread(image, error.to_string()) {
                    Some(changed) => changed,
                    None => return Err(EditError::Read(error)),
                },
                Err(EditError::Write(error)) => error,
                done => return done,
            };
            if again || !error.may_start_over() {
                return Err(EditError::Write(error));
            }
            again = true;
            self.note_started_over(true);
        }
    }

    /// Writes what `change` changes of the stars and the label to `image` through the write plan
    /// and the safe write (see the module comment). `checks` are the caller's image checks;
    /// `journal` is the app's write journal.
    pub fn write_rating_safely(
        &mut self,
        image: &Path,
        change: &RatingChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, EditError> {
        self.clear_write_note();
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "ratings are not supported for {}",
                image.display()
            )));
        }
        if let Some(Some(stars)) = change.stars
            && !(-1..=5).contains(&stars)
        {
            return Err(EditError::Unsupported(format!(
                "rating {stars} is outside -1..5"
            )));
        }
        self.start_over_once(image, |tool, before| {
            let read = tool
                .read_metadata(image, options.fallback)
                .map_err(EditError::Read)?;
            let mut metadata = read.reconciled.metadata;

            change_rating(&mut metadata, change)?;
            let plan = write_plan::plan(&metadata, &read.state, options.settings)
                .map_err(EditError::Plan)?;
            let (report, _) = tool.write_planned(PlannedWrite {
                before,
                image,
                plan,
                metadata: &metadata,
                unedited: None,
                options,
                checks,
                journal,
            })?;
            Ok(report)
        })
    }

    /// Writes the editor's `edits` to `image` through the write plan and the safe write, and
    /// returns the report with the plan's notices (see the module comment). An [`Edit::Entries`]
    /// or [`Edit::ChangedList`] left alone because its property has an `Open` conflict adds a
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
        self.clear_write_note();
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "metadata is not supported for {}",
                image.display()
            )));
        }
        self.start_over_once(image, |tool, before| {
            tool.write_edits_from(before, image, edits, options, checks, journal)
        })
    }

    /// One attempt of [`ExifTool::write_edits_safely`].
    fn write_edits_from(
        &mut self,
        before: &Before,
        image: &Path,
        edits: &[Edit],
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<EditReport, EditError> {
        let matched = edits
            .iter()
            .any(|edit| matches!(edit, Edit::MatchedPosition { .. }));
        let ((read, values), edits) = if matched {
            let read = self
                .read_undamaged_metadata(image, options.fallback)
                .map_err(EditError::Read)?;
            let edits = matched_edits(edits, &read.held)?;
            (read.metadata, Cow::Owned(edits))
        } else {
            let read = self
                .read_metadata_with_values(image, options.fallback)
                .map_err(EditError::Read)?;
            (read, Cow::Borrowed(edits))
        };
        let edits = fill_edits(&edits, &values)?;
        let original = read.reconciled.metadata.clone();
        let mut metadata = read.reconciled.metadata;
        apply_edits(&mut metadata, &edits)?;
        let left_alone = entries_left_alone(&metadata, &edits);
        let qualifiers_kept = restore_qualified(&mut metadata, &original);
        let plan =
            write_plan::plan(&metadata, &read.state, options.settings).map_err(EditError::Plan)?;
        let (report, plan) = self.write_planned(PlannedWrite {
            before,
            image,
            plan,
            metadata: &metadata,
            unedited: Some(Unedited {
                metadata: &original,
                state: &read.state,
            }),
            options,
            checks,
            journal,
        })?;
        let mut notices = match report {
            WriteReport::Unchanged => Vec::new(),
            WriteReport::Written { .. } | WriteReport::WrittenAndKept { .. } => plan.notices,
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
        self.clear_write_note();
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "metadata is not supported for {}",
                image.display()
            )));
        }
        self.start_over_once(image, |tool, before| {
            tool.apply_template_from(before, image, template, options, checks, journal)
        })
    }

    /// One attempt of [`ExifTool::apply_template_file_safely`].
    fn apply_template_from(
        &mut self,
        before: &Before,
        image: &Path,
        template: &TemplateFile,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<EditReport, EditError> {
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
        let (report, plan) = self.write_planned(PlannedWrite {
            before,
            image,
            plan,
            metadata: &metadata,
            unedited: Some(Unedited {
                metadata: &original,
                state: &read.state,
            }),
            options,
            checks,
            journal,
        })?;
        let mut notices = match report {
            WriteReport::Unchanged => Vec::new(),
            WriteReport::Written { .. } | WriteReport::WrittenAndKept { .. } => plan.notices,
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
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, EditError> {
        self.clear_write_note();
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
        self.start_over_once(image, |tool, before| {
            let holder = if raw { before.sidecar() } else { Some(image) };
            let current = match holder {
                Some(file) => tool.read_orientations(file).map_err(EditError::Read)?,
                None => CurrentOrientations::default(),
            };
            let (report, _) = tool.write_planned(PlannedWrite {
                before,
                image,
                plan: orientation_plan(raw, &current, orientation),
                metadata: &Metadata::new(),
                unedited: None,
                options,
                checks,
                journal,
            })?;
            Ok(report)
        })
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

/// The plan of an orientation write (see the module comment); `raw` when it goes to a manufacturer
/// RAW's sidecar.
fn orientation_plan(
    raw: bool,
    current: &CurrentOrientations,
    orientation: u16,
) -> write_plan::WritePlan {
    let mut plan = write_plan::WritePlan::new(raw);
    if !raw && current.ifd0 != Some(orientation) {
        plan.args
            .push(format!("-{IFD0_ORIENTATION}#={orientation}"));
    }
    let write_xmp = if raw {
        current.xmp != Some(orientation)
    } else {
        current.xmp.is_some_and(|xmp| xmp != orientation)
    };
    if write_xmp {
        plan.write_xmp(&XmpWrite::Orientation(orientation));
    }
    plan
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

/// `edits` with each [`Edit::MatchedPosition`] decided for an image that holds `held`: the
/// [`Edit::Position`] that sets it, or left out when the image keeps its position. An image with
/// another capture time than the one matched is an error, whatever its position.
pub(crate) fn matched_edits(
    edits: &[Edit],
    held: &TimeAndPosition,
) -> Result<Vec<Edit>, EditError> {
    let mut decided = Vec::with_capacity(edits.len());
    for edit in edits {
        let Edit::MatchedPosition {
            position,
            capture_time,
            keep_existing,
        } = edit
        else {
            decided.push(edit.clone());
            continue;
        };
        if held.capture_time != Some(*capture_time) {
            return Err(EditError::CaptureTimeChanged);
        }
        if *keep_existing && held.position != ImagePosition::Missing {
            continue;
        }
        decided.push(Edit::Position {
            position: Some(position.clone()),
            keep_other: false,
        });
    }
    Ok(decided)
}

/// The editor's `edits` with their variables filled with one image's `values` (ADR 0017 U13-Q9;
/// see the module comment), in order. A **Set** whose value is the same after filling is kept as
/// it is; otherwise its value is cleaned ([`clean_filled`]) and, when it has no content left, the
/// edit is left out (no change). The entries an **Entries** adds are filled, those it removes are
/// not. The wanted entries of a **ChangedList** are filled by the **Set** rules, those read are
/// not, and an empty wanted list is kept. A **Locations** strips positions before filling and
/// cleaning by the **Set** rules, and keeps a list already empty before filling. A **Numbered** is
/// filled as the edit in it, and its numbers follow the entries. A **Clear** is
/// kept. The first error is returned.
pub(crate) fn fill_edits(edits: &[Edit], values: &VariableValues) -> Result<Vec<Edit>, EditError> {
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
            Edit::ChangedList {
                property,
                read,
                wanted,
            } => {
                // An empty list is the same after filling, so it is kept.
                if let Some(Value::List(wanted)) =
                    fill_set_value(&Value::List(wanted.clone()), values)?
                {
                    filled.push(Edit::ChangedList {
                        property: property.clone(),
                        read: read.clone(),
                        wanted,
                    });
                }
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
            Edit::Numbered { edit, origin } => {
                filled.extend(fill_numbered(edit, origin, values)?);
            }
            Edit::Clear { .. } | Edit::Position { .. } | Edit::MatchedPosition { .. } => {
                filled.push(edit.clone());
            }
        }
    }
    Ok(filled)
}

/// Fills an [`Edit::Numbered`] as [`fill_edits`] fills the edit in it, with the numbers of the
/// entries that are left.
fn fill_numbered(
    edit: &Edit,
    origin: &ListOrigin,
    values: &VariableValues,
) -> Result<Option<Edit>, EditError> {
    let (property, entries) = whole_list(edit)?;
    let is_locations = matches!(edit, Edit::Locations { .. });
    let is_created = property == LOCATION_CREATED;
    let mut list = NumberedList::new(entries.to_vec(), origin.clone(), is_created);
    if is_locations {
        list.remove_positions();
    }
    let (given, mut origin) = list.into_parts();
    let raw = variables::fill_value(&Value::StructList(given.clone()), values)
        .map_err(EditError::Variable)?;
    let given_value = Value::StructList(given);
    let new = if raw == given_value {
        raw
    } else {
        let ListOrigin { read, numbers, .. } = &mut origin;
        let olds = read.as_deref().map_or(&[][..], |read| read.numbered());
        if let (Value::StructList(given), Value::StructList(raw), Some(numbers)) =
            (&given_value, &raw, numbers)
        {
            clean_numbers(given, raw, numbers, olds, is_created);
        }
        let new = clean_filled(&given_value, raw);
        if !has_content(&new) {
            return Ok(None);
        }
        new
    };
    let edit = match new {
        Value::StructList(entries) if is_locations => Edit::Locations { entries },
        value => Edit::Set {
            property: property.to_string(),
            field: None,
            value,
        },
    };
    Ok(Some(Edit::Numbered {
        edit: Box::new(edit),
        origin,
    }))
}

/// Makes the numbers of the entries `given` those of what [`clean_filled`] leaves of `filled`. A
/// field that is as it was read, but whose list loses items by the cleaning, is noted as not
/// edited.
fn clean_numbers(
    given: &[StructValue],
    filled: &[StructValue],
    numbers: &mut Numbers,
    olds: &[EntryRead],
    is_created: bool,
) {
    for (index, (given, filled)) in given.iter().zip(filled).enumerate().rev() {
        let Some(entry) = numbers.entries.get_mut(index) else {
            continue;
        };
        let old = entry.from.and_then(|number| olds.get(number));
        for ((id, before), (_, after)) in given.fields.iter().zip(&filled.fields) {
            let mut inner = entry.field(id).cloned();
            if let (Value::StructList(before), Value::StructList(after)) = (before, after)
                && let Some(FieldOrigin::List(numbers)) = &mut inner
            {
                let olds = old.map_or(&[][..], |old| old.list(id));
                if numbers.entries.len() == before.len() {
                    clean_numbers(before, after, numbers, olds, false);
                    entry.set_field(id, inner);
                } else {
                    entry.set_field(id, None);
                }
            } else if old.is_some_and(|old| field_of(&old.value, id) == Some(after))
                && clean_filled(before, after.clone()) != *after
            {
                entry.set_field(id, Some(FieldOrigin::AsRead));
            }
        }
        if !given.fields.is_empty() && clean_filled_struct(given, filled.clone()).fields.is_empty()
        {
            numbers.drop_entry(index, olds, is_created);
        }
    }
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

/// The properties of the [`Edit::Entries`] and [`Edit::ChangedList`] in `edits` that were left
/// alone because of an `Open` conflict (U12d-Q6, U12d-Q12): those that still have one and are not
/// changed after [`apply_edits`]. In the order of `edits`, each once.
fn entries_left_alone(metadata: &Metadata, edits: &[Edit]) -> Vec<String> {
    let mut left_alone: Vec<String> = Vec::new();
    for edit in edits {
        let (Edit::Entries { property, .. } | Edit::ChangedList { property, .. }) = edit else {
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

/// Makes the change of the stars and the label in `metadata`, each half only when it is changed and
/// the file does not have the new value already.
fn change_rating(metadata: &mut Metadata, change: &RatingChange) -> Result<(), EditError> {
    if let Some(stars) = change.stars {
        let current = metadata.get(RATING).map(|stored| &stored.value);
        let new = stars.map(|stars| Value::Number(stars.to_string()));
        if rating_changes(current, new.as_ref()) {
            apply(metadata, RATING, new)?;
        }
    }
    if let Some(label) = &change.label {
        let current = metadata.get(LABEL).map(|stored| &stored.value);
        let new = label.clone().map(Value::Text);
        if label_changes(current, new.as_ref()) {
            apply(metadata, LABEL, new)?;
        }
    }
    Ok(())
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
pub(crate) mod tests {
    use super::*;
    use crate::ImageZone;
    use crate::iim::CodedCharset;
    use crate::reconcile::{FileKind, IimDigest};
    use crate::sidecar_build::NewValue;
    use crate::sidecar_changes::{SidecarChange, SidecarChanges};

    /// The plan that turns a RAW file without an orientation in its sidecar.
    pub(crate) fn raw_orientation_plan(orientation: u16) -> write_plan::WritePlan {
        orientation_plan(true, &CurrentOrientations::default(), orientation)
    }

    #[test]
    fn an_orientation_is_given_only_for_a_sidecar() {
        let plan = raw_orientation_plan(6);
        assert_eq!(plan.args, ["-XMP-tiff:Orientation#=6"]);
        assert_eq!(
            plan.sidecar,
            SidecarChanges::Given(vec![SidecarChange {
                property: "tiff:Orientation",
                value: Some(NewValue::Text("6".to_string())),
                origin: None,
            }])
        );
        // The sidecar already has it.
        let current = CurrentOrientations {
            ifd0: Some(3),
            xmp: Some(6),
        };
        let plan = orientation_plan(true, &current, 6);
        assert_eq!(plan.args, [""; 0]);
        assert_eq!(plan.sidecar, SidecarChanges::Given(Vec::new()));
        // A JPEG, TIFF or DNG, whose XMP has another one.
        let plan = orientation_plan(false, &current, 8);
        assert_eq!(
            plan.args,
            ["-IFD0:Orientation#=8", "-XMP-tiff:Orientation#=8"]
        );
        assert_eq!(plan.sidecar, SidecarChanges::NotForSidecar);
    }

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

    /// The plan of `change` for a file of `kind` with these stars and this label, and an
    /// `xmp:RatingPercent`.
    fn rating_plan(
        kind: FileKind,
        stars: Option<&str>,
        label: Option<&str>,
        change: &RatingChange,
    ) -> write_plan::WritePlan {
        let values: Vec<_> = stars
            .map(|stars| (RATING, number(stars)))
            .into_iter()
            .chain(label.map(|label| (LABEL, text(label))))
            .collect();
        let mut metadata = read(&values);
        change_rating(&mut metadata, change).unwrap();
        let state = write_plan::FileState {
            kind,
            iim_present: false,
            iim_charset: CodedCharset::Absent,
            iim_values: Vec::new(),
            digest: IimDigest::Missing,
            exif_present: write_plan::ExifPresent::default(),
            xmp_present: write_plan::XmpPresent {
                rating_percent: true,
                ..write_plan::XmpPresent::default()
            },
        };
        write_plan::plan(&metadata, &state, WriteSettings::default()).unwrap()
    }

    #[test]
    fn a_half_that_is_not_changed_gives_no_argument_and_no_change_in_the_sidecar() {
        let given = |property, value: Option<&str>| SidecarChange {
            property,
            value: value.map(|value| NewValue::Text(value.to_string())),
            origin: None,
        };
        let stars = |stars| RatingChange::of_stars(stars);
        let label = |label: Option<&str>| RatingChange::of_label(label.map(str::to_string));
        // What the file holds, the unknown label of another program too.
        for (file_stars, file_label) in [
            (None, None),
            (Some("0"), None),
            (Some("2"), None),
            (None, Some("Red")),
            (Some("-1"), Some("Zu prüfen")),
        ] {
            let cases = [
                (
                    stars(Some(4)),
                    vec!["-XMP-xmp:Rating=4", "-XMP-xmp:RatingPercent=75"],
                    vec![
                        given("xmp:Rating", Some("4")),
                        given("xmp:RatingPercent", Some("75")),
                    ],
                ),
                (
                    stars(None),
                    vec!["-XMP-xmp:Rating=", "-XMP-xmp:RatingPercent="],
                    vec![given("xmp:Rating", None), given("xmp:RatingPercent", None)],
                ),
                (
                    label(Some("Blue")),
                    vec!["-XMP-xmp:Label=Blue"],
                    vec![given("xmp:Label", Some("Blue"))],
                ),
                (
                    label(None),
                    vec!["-XMP-xmp:Label="],
                    vec![given("xmp:Label", None)],
                ),
                (RatingChange::default(), vec![], vec![]),
            ];
            for (change, args, changes) in cases {
                // Removing what the file does not have is no change.
                let nothing = (change.stars == Some(None)
                    && matches!(file_stars, None | Some("0")))
                    || (change.label == Some(None) && file_label.is_none());
                let (args, changes) = if nothing {
                    (Vec::new(), Vec::new())
                } else {
                    (args, changes)
                };
                let case = format!("{file_stars:?} {file_label:?} {change:?}");
                let raw = rating_plan(FileKind::Raw, file_stars, file_label, &change);
                assert_eq!(raw.args, args, "{case}");
                assert_eq!(raw.sidecar, SidecarChanges::Given(changes), "{case}");
                let jpeg = rating_plan(FileKind::Jpeg, file_stars, file_label, &change);
                assert_eq!(jpeg.args, args, "{case}");
                assert_eq!(jpeg.sidecar, SidecarChanges::NotForSidecar, "{case}");
            }
        }
    }

    #[test]
    fn a_change_of_both_halves_gives_both() {
        let mut change = RatingChange::of_label(Some("Blue".to_string()));
        change.add(RatingChange::of_stars(Some(1)));
        change.add(RatingChange::of_stars(None));
        let plan = rating_plan(FileKind::Raw, Some("3"), Some("Red"), &change);
        assert_eq!(
            plan.args,
            [
                "-XMP-xmp:Label=Blue",
                "-XMP-xmp:Rating=",
                "-XMP-xmp:RatingPercent="
            ]
        );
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

    fn changed_list(property: &str, read: &[&str], wanted: &[&str]) -> Edit {
        Edit::ChangedList {
            property: property.to_string(),
            read: read.iter().map(|entry| entry.to_string()).collect(),
            wanted: wanted.iter().map(|entry| entry.to_string()).collect(),
        }
    }

    /// Metadata whose `dc:subject` has `entries`, or no value for none.
    fn subject(entries: &[&str]) -> Metadata {
        if entries.is_empty() {
            Metadata::new()
        } else {
            read(&[(SUBJECT, list(entries))])
        }
    }

    /// While the file has the entries read, the edit is a `Set` of the wanted list, or a `Clear`
    /// of an empty one: order, repeats and the pieces of an entry with a comma included (T711).
    #[test]
    fn a_changed_list_of_an_unchanged_file_is_a_set_or_a_clear() {
        for (read, wanted) in [
            (&["sol", "hav"][..], &["sol", "hav", "is"][..]),
            (&["sol", "hav"], &["is", "sol", "hav"]),
            (&["sol", "hav"], &["hav", "sol"]),
            (&["sol", "hav", "sol"], &["sol", "hav"]),
            (&["sol"], &["sol", "sol"]),
            (&["Lund, Sweden"], &["Lund", "Sweden", "hav"]),
            (&["Lund, Sweden", "hav"], &["Lund", "hav"]),
            (&[" sol ", ""], &["sol", "hav"]),
            (&["{a}"], &["{a}", "hav"]),
            (&["sol", "hav"], &["sol", "hav"]),
            (&[], &["sol"]),
            (&["sol", "hav"], &[]),
            (&[], &[]),
        ] {
            let as_today = if wanted.is_empty() {
                clear(SUBJECT)
            } else {
                set(SUBJECT, list(wanted))
            };
            let mut expected = subject(read);
            edited(&mut expected, &[as_today]);
            let mut metadata = subject(read);
            edited(&mut metadata, &[changed_list(SUBJECT, read, wanted)]);
            assert_eq!(metadata, expected, "{read:?} to {wanted:?}");
        }
    }

    /// When another program has changed the file's entries since they were read, only what the user
    /// added and removed is applied to them (T711).
    #[test]
    fn a_changed_list_keeps_what_another_program_has_changed_since_the_read() {
        for (what, read, wanted, file, expected) in [
            (
                "added",
                &["sol", "hav"][..],
                &["sol", "is"][..],
                &["sol", "hav", "skog"][..],
                &["sol", "skog", "is"][..],
            ),
            (
                "removed",
                &["sol", "hav"],
                &["sol", "hav", "is"],
                &["hav"],
                &["hav", "is"],
            ),
            (
                "reordered",
                &["sol", "hav", "is"],
                &["sol", "is", "skog"],
                &["is", "hav", "sol"],
                &["is", "sol", "skog"],
            ),
            (
                "emptied",
                &["sol", "hav"],
                &["sol", "hav", "is"],
                &[],
                &["is"],
            ),
            ("the first ones", &[], &["is"], &["sol"], &["sol", "is"]),
            (
                "both added the same",
                &["sol"],
                &["sol", "is"],
                &["is", "sol"],
                &["is", "sol"],
            ),
            (
                "both removed the same",
                &["sol", "hav", "is"],
                &["sol", "is"],
                &["is", "sol", "skog"],
                &["is", "sol", "skog"],
            ),
            (
                "only reordered by the user",
                &["sol", "hav"],
                &["hav", "sol"],
                &["sol", "hav", "is"],
                &["sol", "hav", "is"],
            ),
            (
                "emptied by the user",
                &["sol", "hav"],
                &[],
                &["sol", "hav", "is"],
                &["is"],
            ),
            ("both emptied", &["sol", "hav"], &[], &["sol"], &[]),
            ("all gone already", &["sol"], &[], &[], &[]),
            (
                "repeats in the file, one removed",
                &["sol", "sol", "hav"],
                &["sol", "hav"],
                &["sol", "sol", "hav", "is"],
                &["sol", "sol", "hav", "is"],
            ),
            (
                "repeats in the file, both removed",
                &["sol", "sol", "hav"],
                &["hav"],
                &["sol", "sol", "hav", "is"],
                &["hav", "is"],
            ),
            (
                "added twice by the user",
                &["sol"],
                &["sol", "is", "is"],
                &["sol", "hav"],
                &["sol", "hav", "is"],
            ),
            (
                "upper and lower case are two entries",
                &["sol"],
                &["Sol"],
                &["Sol", "sol", "SOL"],
                &["Sol", "SOL"],
            ),
            (
                "the same but for the case",
                &["sol"],
                &["sol", "is"],
                &["Sol"],
                &["Sol", "is"],
            ),
        ] {
            let mut metadata = subject(file);
            edited(&mut metadata, &[changed_list(SUBJECT, read, wanted)]);
            assert_eq!(metadata, after(file, expected), "{what}");
        }
    }

    /// The metadata of a file with the entries `file` after a change to `expected`; not changed
    /// when they are the same.
    fn after(file: &[&str], expected: &[&str]) -> Metadata {
        let mut metadata = subject(file);
        if file != expected {
            let result = if expected.is_empty() {
                metadata.clear(SUBJECT)
            } else {
                metadata.set(SUBJECT, list(expected))
            };
            assert!(result.is_ok(), "{result:?}");
        }
        metadata
    }

    /// An entry with a comma, which the window shows as several, in a file that another program has
    /// changed (T711).
    #[test]
    fn a_changed_list_compares_an_entry_with_a_comma_by_its_pieces() {
        for (what, wanted, file, expected) in [
            (
                "kept by both",
                &["Lund", "Sweden", "is"][..],
                &["Lund, Sweden", "hav"][..],
                &["Lund, Sweden", "hav", "is"][..],
            ),
            (
                "removed by the other program",
                &["Lund", "Sweden", "is"],
                &["hav"],
                &["hav", "is"],
            ),
            (
                "removed by the user",
                &["is"],
                &["Lund, Sweden", "hav"],
                &["hav", "is"],
            ),
            (
                "the last piece removed by the user",
                &["Lund"],
                &["Lund, Sweden", "hav"],
                &["hav", "Lund"],
            ),
            (
                "the first piece removed by the user",
                &["Sweden", "is"],
                &["Lund, Sweden", "hav"],
                &["hav", "Sweden", "is"],
            ),
            (
                "a piece left that the file already holds",
                &["Lund"],
                &["Lund, Sweden", "Lund", "hav"],
                &["Lund", "hav"],
            ),
            (
                "a piece left, twice",
                &["Lund", "Lund"],
                &["Lund, Sweden", "hav"],
                &["hav", "Lund"],
            ),
            (
                "a piece left of one the other program removed",
                &["Lund"],
                &["hav"],
                &["hav"],
            ),
            (
                "another entry of the other program with a comma",
                &["Lund", "Sweden", "Oslo"],
                &["Lund, Sweden", "Oslo, Norway"],
                &["Lund, Sweden", "Oslo, Norway", "Oslo"],
            ),
        ] {
            let mut metadata = subject(file);
            edited(
                &mut metadata,
                &[changed_list(SUBJECT, &["Lund, Sweden"], wanted)],
            );
            assert_eq!(metadata, after(file, expected), "{what}");
        }
    }

    /// Entries without anything to compare are the file's: they stay, and alone they count as none.
    #[test]
    fn a_changed_list_with_blank_entries_in_the_file() {
        let mut metadata = subject(&["", "sol", "is"]);
        edited(&mut metadata, &[changed_list(SUBJECT, &["", "sol"], &[])]);
        assert_eq!(
            changes(&metadata),
            [(SUBJECT.to_string(), Some(list(&["", "is"])))]
        );

        let mut metadata = subject(&["", "sol"]);
        edited(&mut metadata, &[changed_list(SUBJECT, &["sol"], &[])]);
        assert_eq!(changes(&metadata), [(SUBJECT.to_string(), None)]);
    }

    /// An open conflict the window did not have leaves the list alone and is told, whether or not
    /// the value is the one read (T711, U12d-Q12).
    #[test]
    fn a_changed_list_leaves_a_new_open_conflict_alone() {
        for (read, wanted) in [
            (&["sol", "hav"][..], &["sol", "hav", "is"][..]),
            (&["sol", "hav"], &[]),
            (&["sol"], &["sol", "is"]),
            (&[], &["is"]),
        ] {
            let edits = [
                changed_list(SUBJECT, read, wanted),
                changed_list(SUBJECT, read, wanted),
            ];
            let mut metadata = subject_with_an_open_conflict();
            edited(&mut metadata, &edits);
            assert_eq!(metadata, subject_with_an_open_conflict(), "{read:?}");
            assert_eq!(entries_left_alone(&metadata, &edits), [SUBJECT]);
        }

        // Another property's conflict is nothing to this one.
        let mut metadata = subject_with_an_open_conflict();
        let edits = [changed_list("dc:creator", &[], &["Anna"])];
        edited(&mut metadata, &edits);
        assert_eq!(
            changes(&metadata),
            [("dc:creator".to_string(), Some(list(&["Anna"])))]
        );
        assert!(entries_left_alone(&metadata, &edits).is_empty());
    }

    #[test]
    fn a_changed_list_of_a_text_or_a_structure_list_is_unsupported() {
        for property in ["photoshop:City", "Iptc4xmpExt:LocationCreated"] {
            match apply_edits(&mut Metadata::new(), &[changed_list(property, &[], &["A"])]) {
                Err(EditError::Unsupported(reason)) => {
                    assert_eq!(reason, format!("{property} is not a list of entries"))
                }
                other => panic!("{property}: expected Unsupported, got {other:?}"),
            }
        }
    }

    /// The wanted entries are filled and cleaned as a `Set`'s before they are compared; those read
    /// are given as they are (T711).
    #[test]
    fn a_changed_list_is_filled_before_it_is_compared() {
        let values = VariableValues {
            folder: "sol".to_string(),
            ..Default::default()
        };
        let filled = |read: &[&str], wanted: &[&str]| {
            fill_edits(&[changed_list(SUBJECT, read, wanted)], &values).unwrap()
        };
        // To an entry already there, to nothing beside others, and braces that are not variables.
        assert_eq!(
            filled(&["sol", "{a}"], &["sol", "{{a}}", "{folder}", "{make}"]),
            [changed_list(SUBJECT, &["sol", "{a}"], &["sol", "{a}"])]
        );
        // Nothing filled: kept as given, repeats too.
        assert_eq!(
            filled(&["{x"], &["a", "a"]),
            [changed_list(SUBJECT, &["{x"], &["a", "a"])]
        );
        // Emptied by the filling is no change; empty from the start empties the list.
        assert_eq!(filled(&["sol"], &["{make}"]), []);
        assert_eq!(
            filled(&["sol"], &[]),
            [changed_list(SUBJECT, &["sol"], &[])]
        );
        assert!(matches!(
            fill_edits(&[changed_list(SUBJECT, &[], &["{nope}"])], &values),
            Err(EditError::Variable(_))
        ));

        // The filled entry stands for the one read, which the other program has kept.
        let mut metadata = subject(&["{a}", "sol", "hav"]);
        edited(
            &mut metadata,
            &filled(&["sol", "{a}"], &["{folder}", "{{a}}", "is"]),
        );
        assert_eq!(
            changes(&metadata),
            [(
                SUBJECT.to_string(),
                Some(list(&["{a}", "sol", "hav", "is"]))
            )]
        );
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

    fn position(source: PositionSource) -> Position {
        Position {
            latitude: "59.91".to_string(),
            longitude: "10.75".to_string(),
            altitude: None,
            source,
        }
    }

    fn set_position_edit(latitude: &str, altitude: Option<&str>, keep_other: bool) -> Edit {
        Edit::Position {
            position: Some(PositionEdit {
                latitude: latitude.to_string(),
                longitude: "10.75".to_string(),
                altitude: altitude.map(str::to_string),
            }),
            keep_other,
        }
    }

    const REMOVE_POSITION: Edit = Edit::Position {
        position: None,
        keep_other: false,
    };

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
            (GPS_LONGITUDE, number("10.75")),
            (LATITUDE, number("59.91")),
        ])]);
        metadata.insert_position(position(PositionSource::LocationCreated), false);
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
                (GPS_LONGITUDE, number("10.75")),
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
            (GPS_LONGITUDE, number("10.75")),
            (LATITUDE, number("59.91")),
        ])]);
        metadata.insert_position(position(PositionSource::LocationCreated), false);
        edited(&mut metadata, &[Edit::Locations { entries: vec![] }]);
        assert_locations(
            &metadata,
            vec![position_fields(&position(PositionSource::LocationCreated))],
        );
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
            (GPS_LONGITUDE, number("10.75")),
            (LATITUDE, number("59.91")),
        ])];
        for name in ["Oslo", "Lund"] {
            let mut metadata = located(current.clone());
            metadata.insert_position(position(PositionSource::LocationCreated), false);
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
                        (GPS_LONGITUDE, number("10.75")),
                        (LATITUDE, number("59.91")),
                    ])])),
                )]
            );
            assert!(entries_left_alone(&metadata, &edits).is_empty());
        }
    }

    #[test]
    fn a_place_edit_leaves_a_camera_filled_position_out_of_location_created() {
        let mut metadata = located(vec![location(&[
            (CITY, text("Oslo")),
            (GPS_LONGITUDE, number("10.75")),
            (GPS_LATITUDE, number("59.91")),
        ])]);
        metadata.insert_position(position(PositionSource::Camera), false);
        edited(
            &mut metadata,
            &[Edit::Locations {
                entries: vec![city("Lund")],
            }],
        );
        assert_locations(&metadata, vec![city("Lund")]);
        assert_eq!(metadata.position_change(), None);
    }

    #[test]
    fn setting_a_position_creates_or_updates_the_first_location() {
        for entries in [vec![], vec![city("Oslo"), city("Lund")]] {
            let mut metadata = if entries.is_empty() {
                Metadata::new()
            } else {
                located(entries.clone())
            };
            edited(
                &mut metadata,
                &[set_position_edit("-55.6", Some("-8.5"), false)],
            );
            let mut fields = entries.first().cloned().unwrap_or_default().fields;
            fields.extend(
                location(&[
                    (GPS_ALTITUDE, number("8.5")),
                    (GPS_ALTITUDE_REF, number("1")),
                    (GPS_LONGITUDE, number("10.75")),
                    (GPS_LATITUDE, number("-55.6")),
                ])
                .fields,
            );
            let expected = [StructValue { fields }]
                .into_iter()
                .chain(entries.into_iter().skip(1))
                .collect();
            assert_locations(&metadata, expected);
            assert!(matches!(
                metadata.position_change(),
                Some(PositionChange::Set(_))
            ));
        }
    }

    #[test]
    fn setting_a_position_decides_an_open_location_conflict() {
        let current = position(PositionSource::LocationCreated);
        let entry = position_fields(&current);
        let mut metadata = located(vec![entry.clone()]);
        metadata.insert_position(current, false);
        metadata.add_conflict(crate::value::Conflict {
            property: LOCATION_CREATED.to_string(),
            values: vec![(
                crate::value::Origin::XmpEmbedded,
                Value::StructList(vec![entry]),
            )],
            rule: ConflictRule::Open,
        });
        edited(&mut metadata, &[set_position_edit("59.91", None, false)]);
        assert!(is_changed(&metadata, LOCATION_CREATED));
        assert!(matches!(
            metadata.position_change(),
            Some(PositionChange::Set(_))
        ));
    }

    #[test]
    fn an_exact_position_in_both_forms_is_unchanged() {
        let existing = position(PositionSource::Xmp);
        let mut metadata = located(vec![position_fields(&existing)]);
        metadata.insert_position(existing, true);
        edited(&mut metadata, &[set_position_edit("59.91", None, false)]);
        assert_eq!(changes(&metadata), []);
        assert_eq!(metadata.position_change(), None);
    }

    #[test]
    fn keep_other_keeps_different_coordinates_from_any_source() {
        for source in [
            PositionSource::Xmp,
            PositionSource::LocationCreated,
            PositionSource::Camera,
        ] {
            let existing = position(source);
            let mut metadata = located(vec![position_fields(&existing)]);
            metadata.insert_position(existing.clone(), existing.source == PositionSource::Xmp);
            edited(&mut metadata, &[set_position_edit("59.92", None, true)]);
            assert_eq!(changes(&metadata), []);
            assert_eq!(metadata.position_change(), None);
        }
    }

    #[test]
    fn keep_other_sets_a_missing_or_nearby_position_and_clears_the_old_altitude() {
        let mut existing = position(PositionSource::Xmp);
        existing.altitude = Some("8.5".to_string());
        let mut nearby = located(vec![position_fields(&existing)]);
        nearby.insert_position(existing, true);
        for mut metadata in [Metadata::new(), nearby] {
            edited(&mut metadata, &[set_position_edit("59.91005", None, true)]);
            assert_locations(
                &metadata,
                vec![location(&[
                    (GPS_LONGITUDE, number("10.75")),
                    (GPS_LATITUDE, number("59.91005")),
                ])],
            );
            assert!(
                matches!(metadata.position_change(), Some(PositionChange::Set(p))
                if p.latitude == "59.91005" && p.altitude.is_none())
            );
        }
    }

    #[test]
    fn removing_an_xmp_or_location_position_keeps_other_fields_and_entries() {
        for source in [PositionSource::Xmp, PositionSource::LocationCreated] {
            let xmp = source == PositionSource::Xmp;
            let mut existing = position(source);
            existing.altitude = Some("-8.5".to_string());
            let mut first = city("Oslo");
            first.fields.extend(position_fields(&existing).fields);
            let other = location(&[(CITY, text("Lund")), (GPS_LATITUDE, number("55.6"))]);
            let mut metadata = located(vec![first, other.clone()]);
            metadata.insert_position(existing, xmp);
            edited(&mut metadata, &[REMOVE_POSITION]);
            assert_locations(&metadata, vec![city("Oslo"), other]);
            assert_eq!(
                metadata.position_change(),
                xmp.then_some(&PositionChange::Remove)
            );
        }
    }

    #[test]
    fn removing_a_position_drops_an_empty_first_entry_and_clears_an_empty_list() {
        let existing = position(PositionSource::LocationCreated);
        for rest in [vec![], vec![city("Lund")]] {
            let mut metadata = located(
                [position_fields(&existing)]
                    .into_iter()
                    .chain(rest.clone())
                    .collect(),
            );
            metadata.insert_position(existing.clone(), false);
            edited(&mut metadata, &[REMOVE_POSITION]);
            if rest.is_empty() {
                assert_eq!(changes(&metadata), [(LOCATION_CREATED.to_string(), None)]);
            } else {
                assert_locations(&metadata, rest);
            }
        }
    }

    #[test]
    fn removing_a_position_clears_location_created_when_only_a_blank_city_remains() {
        for source in [PositionSource::Xmp, PositionSource::LocationCreated] {
            let xmp = source == PositionSource::Xmp;
            let existing = position(source);
            let mut first = city("");
            first.fields.extend(position_fields(&existing).fields);
            let mut metadata = located(vec![first]);
            metadata.insert_position(existing, xmp);

            edited(&mut metadata, &[REMOVE_POSITION]);

            assert_eq!(changes(&metadata), [(LOCATION_CREATED.to_string(), None)]);
            assert_eq!(
                metadata.position_change(),
                xmp.then_some(&PositionChange::Remove)
            );
        }
    }

    #[test]
    fn an_altitude_up_to_one_hundred_thousand_metres_either_way_is_accepted() {
        for (altitude, reference) in [("100000", "0"), ("-100000", "1")] {
            let mut metadata = Metadata::new();
            edited(
                &mut metadata,
                &[set_position_edit("59.91", Some(altitude), false)],
            );
            assert_locations(
                &metadata,
                vec![location(&[
                    (GPS_ALTITUDE, number("100000")),
                    (GPS_ALTITUDE_REF, number(reference)),
                    (GPS_LONGITUDE, number("10.75")),
                    (GPS_LATITUDE, number("59.91")),
                ])],
            );
            assert!(
                matches!(metadata.position_change(), Some(PositionChange::Set(p))
                if p.altitude.as_deref() == Some(altitude))
            );
        }
        for altitude in ["100001", "-100001"] {
            let mut metadata = Metadata::new();
            let edit = set_position_edit("59.91", Some(altitude), false);
            assert!(matches!(
                apply_edits(&mut metadata, &[edit]),
                Err(EditError::Unsupported(_))
            ));
            assert_eq!(metadata, Metadata::new());
        }
    }

    #[test]
    fn setting_a_position_after_a_place_edit_respects_keep_other_for_camera_gps() {
        let camera = position(PositionSource::Camera);
        for keep_other in [true, false] {
            let mut first = city("Oslo");
            first.fields.extend(position_fields(&camera).fields);
            let mut metadata = located(vec![first]);
            metadata.insert_position(camera.clone(), false);
            edited(
                &mut metadata,
                &[
                    Edit::Locations {
                        entries: vec![city("Lund")],
                    },
                    set_position_edit("59.92", None, keep_other),
                ],
            );

            if keep_other {
                assert_locations(&metadata, vec![city("Lund")]);
                assert_eq!(metadata.position_change(), None);
                assert_eq!(metadata.position(), Some(&camera));
            } else {
                assert_locations(
                    &metadata,
                    vec![location(&[
                        (CITY, text("Lund")),
                        (GPS_LONGITUDE, number("10.75")),
                        (GPS_LATITUDE, number("59.92")),
                    ])],
                );
                assert!(
                    matches!(metadata.position_change(), Some(PositionChange::Set(p))
                    if p.latitude == "59.92" && p.longitude == "10.75")
                );
            }
        }
    }

    #[test]
    fn removing_a_location_created_position_after_a_place_edit_keeps_the_new_city() {
        let existing = position(PositionSource::LocationCreated);
        let mut first = city("Oslo");
        first.fields.extend(position_fields(&existing).fields);
        let mut metadata = located(vec![first]);
        metadata.insert_position(existing, false);

        edited(
            &mut metadata,
            &[
                Edit::Locations {
                    entries: vec![city("Lund")],
                },
                REMOVE_POSITION,
            ],
        );

        assert_locations(&metadata, vec![city("Lund")]);
        assert_eq!(metadata.position(), None);
        assert_eq!(metadata.position_change(), None);
    }

    #[test]
    fn removing_unusable_xmp_gps_leaves_the_camera_position_or_no_position_alone() {
        for has_xmp_gps in [false, true] {
            let existing = position(PositionSource::Camera);
            let mut camera = located(vec![position_fields(&existing)]);
            camera.insert_position(existing, has_xmp_gps);
            let mut no_position = located(vec![city("Oslo")]);
            no_position.set_has_xmp_gps(has_xmp_gps);
            for mut metadata in [camera, no_position] {
                edited(&mut metadata, &[REMOVE_POSITION]);
                assert_eq!(changes(&metadata), []);
                assert_eq!(
                    metadata.position_change(),
                    has_xmp_gps.then_some(&PositionChange::Remove)
                );
            }
        }
    }

    #[test]
    fn invalid_position_text_is_rejected_before_changing_metadata() {
        for (latitude, longitude, altitude) in [
            ("NaN", "10.75", None),
            ("91", "10.75", None),
            ("59.91", "-181", None),
            ("59.91", "10.75", Some("1e3")),
            ("59.91", "10.75", Some(" 8.5")),
            ("59.91", "10.75", Some("8..5")),
        ] {
            let mut metadata = Metadata::new();
            let edit = Edit::Position {
                position: Some(PositionEdit {
                    latitude: latitude.to_string(),
                    longitude: longitude.to_string(),
                    altitude: altitude.map(str::to_string),
                }),
                keep_other: false,
            };
            assert!(matches!(
                apply_edits(&mut metadata, &[edit]),
                Err(EditError::Unsupported(_))
            ));
            assert_eq!(metadata, Metadata::new());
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
    fn a_matched_position_is_decided_by_the_image_and_beside_other_edits() {
        let capture_time = ImageTime {
            year: 2026,
            month: 10,
            day: 27,
            hour: 14,
            minute: 28,
            second: 37,
            nanosecond: 0,
            zone: ImageZone::Missing,
        };
        let position = PositionEdit {
            latitude: "59.5".to_string(),
            longitude: "18.25".to_string(),
            altitude: None,
        };
        let title = set("dc:title", text("A"));
        let matched = |keep_existing| {
            [
                title.clone(),
                Edit::MatchedPosition {
                    position: position.clone(),
                    capture_time,
                    keep_existing,
                },
            ]
        };
        let sets = Edit::Position {
            position: Some(position.clone()),
            keep_other: false,
        };
        let held = |position| TimeAndPosition {
            capture_time: Some(capture_time),
            position,
        };
        let there = ImagePosition::Found {
            latitude: 59.5,
            longitude: 18.25,
            origin: crate::PositionOrigin::Camera,
        };
        for (position, keep_existing, written) in [
            (ImagePosition::Missing, true, true),
            (ImagePosition::Missing, false, true),
            (there, true, false),
            (there, false, true),
            (ImagePosition::Unusable, true, false),
            (ImagePosition::Unusable, false, true),
        ] {
            let edits = matched_edits(&matched(keep_existing), &held(position)).unwrap();
            let mut expected = vec![title.clone()];
            expected.extend(written.then(|| sets.clone()));
            assert_eq!(edits, expected, "{position:?} {keep_existing}");
        }
        for position in [ImagePosition::Missing, there] {
            let changed = TimeAndPosition {
                capture_time: None,
                position,
            };
            assert!(matches!(
                matched_edits(&matched(true), &changed),
                Err(EditError::CaptureTimeChanged)
            ));
        }

        // Without the image's own read it is refused, and changes nothing.
        let mut metadata = Metadata::new();
        let [_, alone] = matched(false);
        assert!(matches!(
            apply_edits(&mut metadata, &[alone]),
            Err(EditError::Unsupported(_))
        ));
        assert_eq!(metadata.position_change(), None);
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
