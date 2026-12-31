//! RawStride writes a sidecar itself, and ExifTool checks it (ADR 0032 §4 H2, Q-E11, Q-E24, Q-E27).
//! What RawStride refuses is written by ExifTool.
//!
//! Every write of `edit.rs` and `capture_time.rs` gives its plan to [`ExifTool::write_planned`]. When
//! [`EditOptions::writer`] is RawStride and the file is a manufacturer RAW, that one tries
//! [`ExifTool::write_own_from`] first; else ExifTool writes the plan. The app chooses ExifTool until
//! H2's part 4c.
//!
//! [`ExifTool::write_own_from`] takes a write plan and the metadata that it was made from:
//!
//! 1. The sidecar's bytes, as they were before the values were read, are given to
//!    [`crate::sidecar_build`], and the plan's changes are settled against them
//!    ([`crate::sidecar_settle`]). The new bytes are those that the engine made and checked there.
//! 2. The safe write makes a copy of these bytes and replaces the sidecar with it, with the same
//!    journal, comparisons and backup as when ExifTool makes the copy ([`crate::safe_write`]).
//! 3. Between them ExifTool reads the copy, and what it reads is compared with the settled changes
//!    ([`Finished::compare`]), which are all that may differ from the old sidecar.
//!
//! **A refusal** ([`Refusal`]) says that RawStride cannot make this write, or that its copy was not
//! accepted: ExifTool may make the write instead. **A failure** ([`SafeWriteError`]) says that no
//! write could be made at all, or that another program was at the sidecar. After a refusal the
//! sidecar is untouched and nothing is left of the copy.
//!
//! **After a refusal** ExifTool writes the same plan, from the same reading of the sidecar, with its
//! own copy and checks. ExifTool writes a place or a person anew, so a changed property with a detail
//! that would be lost, or that was to be left anyway, is put back first and the plan is made again
//! ([`lists_left`], Q-E40); with the places the image's position is left. After a failure nothing
//! more is tried. [`WriteNote`] says what was done.

#[cfg(test)]
mod takeover_tests;
#[cfg(test)]
pub(crate) mod tests;

use std::any::Any;
use std::collections::{HashMap, HashSet};
use std::fmt;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;

use serde_json::{Map, Value as Json};

use crate::date::IptcDate;
use crate::edit::{EditError, EditOptions};
use crate::journal::Journal;
use crate::properties::{self, FieldDef, Occurrence, StructDef, ValueKind};
use crate::read::{is_key_of, scalar_text};
use crate::safe_write::{Before, ImageCheck, SafeWriteError, Stopped, WriteReport};
use crate::sidecar_build::{
    self, FieldValue, NewEntry, NewField, NewValue, SidecarBuild, Structure, Value as FileValue,
    is_default,
};
use crate::sidecar_changes::{NotGivenReason, SidecarChange};
use crate::sidecar_entries::{EntriesRead, EntryRead};
use crate::sidecar_settle::{
    CannotBeWritten, EntryDetails, File, LeftList, LeftReason, Report, Settled, has_position,
    lost_positions, settle_and_make,
};
use crate::template::LOCATION_CREATED;
use crate::value::{GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LATITUDE, GPS_LONGITUDE, Metadata};
use crate::vocabulary::{
    LICENSOR_TELEPHONE_TYPE_1, LICENSOR_TELEPHONE_TYPE_2, PLUS_PREFIX, PLUS_PROPERTIES,
};
use crate::write_plan::{self, FileState, WritePlan, X_DEFAULT};
use crate::{ExifTool, supports_sidecar};

/// The largest sidecar that is written, in bytes, before and after the change. Several writes run at
/// once, and each needs many times the memory of its sidecar; [`sidecar_build::MAX_BYTES`] is for
/// reading alone.
pub(crate) const MAX_WRITTEN_BYTES: usize = 8_000_000;

/// How far apart, in degrees, two coordinates may be read: a tenth of a millimetre on the ground.
const DEGREES: f64 = 1e-9;
/// The same for a height, in metres.
const METRES: f64 = 1e-3;

/// The properties outside the property table that a write changes, and ExifTool's names.
const OTHER_TAGS: [(&str, &str, ValueKind); 10] = [
    (
        "lr:hierarchicalSubject",
        "XMP-lr:HierarchicalSubject",
        ValueKind::Text,
    ),
    (
        "xmp:RatingPercent",
        "XMP-xmp:RatingPercent",
        ValueKind::Number,
    ),
    (
        "tiff:Orientation",
        "XMP-tiff:Orientation",
        ValueKind::Integer,
    ),
    (GPS_LATITUDE, "XMP-exif:GPSLatitude", ValueKind::Number),
    (GPS_LONGITUDE, "XMP-exif:GPSLongitude", ValueKind::Number),
    (GPS_ALTITUDE, "XMP-exif:GPSAltitude", ValueKind::Number),
    (
        GPS_ALTITUDE_REF,
        "XMP-exif:GPSAltitudeRef",
        ValueKind::Integer,
    ),
    (
        "exif:DateTimeOriginal",
        "XMP-exif:DateTimeOriginal",
        ValueKind::Date,
    ),
    (
        "exif:DateTimeDigitized",
        "XMP-exif:DateTimeDigitized",
        ValueKind::Date,
    ),
    ("xmp:CreateDate", "XMP-xmp:CreateDate", ValueKind::Date),
];

/// Who writes the sidecar of a manufacturer RAW. ExifTool writes every other file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidecarWriter {
    #[default]
    ExifTool,
    /// RawStride, and ExifTool when RawStride refuses.
    RawStride,
}

/// How a write that did not fail was made, and what the user is to be told of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WriteNote {
    /// Who made the new file; `None` when nothing was written.
    pub writer: Option<SidecarWriter>,
    /// Why RawStride did not make the write that it was to make.
    pub refusal: Option<RefusalReason>,
    /// What the write that was made kept, took away and left. There can be something in it although
    /// nothing was written.
    pub report: Report,
}

/// A write of the app, planned from the values of its image.
pub(crate) struct PlannedWrite<'a> {
    /// The sidecar before the values were read.
    pub before: &'a Before,
    pub image: &'a Path,
    pub plan: WritePlan,
    /// What the plan was made from.
    pub metadata: &'a Metadata,
    /// What a new plan can be made from; `None` when the plan has more than the metadata says, or
    /// changes no structure.
    pub unedited: Option<Unedited<'a>>,
    pub options: &'a EditOptions,
    pub checks: &'a dyn ImageCheck,
    pub journal: &'a Journal,
}

/// The image's values as they were read.
#[derive(Clone, Copy)]
pub(crate) struct Unedited<'a> {
    pub metadata: &'a Metadata,
    pub state: &'a FileState,
}

/// What a write by RawStride did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OwnReport {
    pub write: WriteReport,
    /// What was kept in the changed entries, and which lists were left as they were. Also when
    /// nothing was written.
    pub entries: Report,
}

/// Why nothing was written.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum OwnWriteError {
    /// ExifTool may make the write instead (Q-E24).
    Refused(Box<Refusal>),
    /// As when ExifTool makes the copy. The write is not to be tried in another way.
    Failed(Box<SafeWriteError>),
}

/// RawStride does not make this write. The sidecar is untouched and nothing is left of a copy.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Refusal {
    pub reason: RefusalReason,
    /// The properties that are to stay as they are, also when ExifTool makes the write.
    pub left: Vec<&'static str>,
    /// As [`crate::sidecar_settle`] gave it. When it had given the changes and they were refused
    /// afterwards, its `kept` is of a write that was not made.
    pub report: Report,
}

/// Why RawStride did not write a sidecar. Its text says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefusalReason {
    /// The file is not a manufacturer RAW, so its metadata is not in a sidecar.
    NotInSidecar,
    /// The sidecar has more than RawStride writes, before the change or after it; its bytes.
    TooLarge(usize),
    /// The engine does not know how the sidecar is built.
    Unknown(sidecar_build::Refusal),
    /// The changes cannot be given, or the engine does not make them.
    ByExifTool(Vec<CannotBeWritten>),
    /// The engine panicked (Q-E15), with its text.
    Panicked(String),
    /// The copy was made, and was not accepted.
    Copy(String),
}

impl Refusal {
    /// A refusal before anything was settled.
    fn new(reason: RefusalReason) -> Box<Self> {
        Box::new(Self {
            reason,
            left: Vec::new(),
            report: Report::default(),
        })
    }

    /// A refusal of changes that were settled.
    fn of_settled(reason: RefusalReason, report: Report) -> Box<Self> {
        let mut left: Vec<_> = report.left.iter().map(|list| list.property).collect();
        left.dedup();
        Box::new(Self {
            reason,
            left,
            report,
        })
    }
}

impl From<Box<Refusal>> for OwnWriteError {
    fn from(refusal: Box<Refusal>) -> Self {
        Self::Refused(refusal)
    }
}

impl fmt::Display for OwnWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Refused(refusal) => refusal.reason.fmt(f),
            Self::Failed(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for OwnWriteError {}

impl fmt::Display for RefusalReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotInSidecar => f.write_str("The file does not keep its metadata in a sidecar"),
            Self::TooLarge(bytes) => write!(
                f,
                "The sidecar has {bytes} bytes, and RawStride writes at most {MAX_WRITTEN_BYTES}"
            ),
            Self::Unknown(refusal) => refusal.fmt(f),
            Self::ByExifTool(reasons) if reasons.is_empty() => {
                f.write_str("The write was not planned for a sidecar")
            }
            Self::ByExifTool(reasons) => {
                for (number, reason) in reasons.iter().enumerate() {
                    if number > 0 {
                        f.write_str("; ")?;
                    }
                    match reason {
                        CannotBeWritten::Refused(error) => error.fmt(f)?,
                        CannotBeWritten::NotGiven(not_given) => write!(
                            f,
                            "{} cannot be written to the sidecar: {}",
                            not_given.property,
                            not_given_text(not_given.reason)
                        )?,
                    }
                }
                Ok(())
            }
            Self::Panicked(text) => write!(f, "The change of the sidecar stopped: {text}"),
            Self::Copy(reason) => write!(f, "The new sidecar was not accepted: {reason}"),
        }
    }
}

fn not_given_text(reason: NotGivenReason) -> &'static str {
    match reason {
        NotGivenReason::ImageRegion => "RawStride does not write image regions",
        NotGivenReason::Refused => "its value in the sidecar could not be read",
        NotGivenReason::Empty => "the new value is empty",
        NotGivenReason::EmptyItem => "an item in the new list is empty",
        NotGivenReason::Position => "the position is not a plain number within its range",
        NotGivenReason::OtherKind => "the new value is of another kind",
    }
}

/// What the engine made of a write.
enum Made {
    /// The sidecar is as it is to be already, or none is needed.
    Nothing(Report),
    Copy(Box<Finished>, Report),
}

/// A sidecar's new bytes, and what must be read from them.
#[derive(Debug)]
pub(crate) struct Finished {
    bytes: Vec<u8>,
    /// The settled changes, which the engine made.
    changes: Vec<SidecarChange>,
    /// The sidecar that they were made in.
    old: Option<SidecarBuild>,
}

impl ExifTool {
    /// Writes the plan, and gives it back as it was written: the one given, or the one that was made
    /// after a refusal (see the module comment). Notes how it was made ([`ExifTool::note_write`]);
    /// not when it fails.
    pub(crate) fn write_planned(
        &mut self,
        write: PlannedWrite<'_>,
    ) -> Result<(WriteReport, WritePlan), EditError> {
        let PlannedWrite {
            before,
            image,
            mut plan,
            metadata,
            unedited,
            options,
            checks,
            journal,
        } = write;
        let mut refusal = None;
        let mut report = Report::default();
        if options.writer == SidecarWriter::RawStride && supports_sidecar(image) {
            match self.write_own_from(before, image, &plan, metadata, checks, journal) {
                Ok(OwnReport { write, entries }) => {
                    self.note_write(WriteNote {
                        writer: is_written(&write).then_some(SidecarWriter::RawStride),
                        refusal: None,
                        report: entries,
                    });
                    return Ok((write, plan));
                }
                Err(OwnWriteError::Failed(error)) => return Err(EditError::Write(*error)),
                Err(OwnWriteError::Refused(refused)) => {
                    (plan, report) = plan_after(&refused, plan, metadata, unedited, options)?;
                    refusal = Some(refused.reason);
                }
            }
        }
        let write = self
            .write_from(before, image, &plan, checks, journal)
            .map_err(EditError::Write)?;
        self.note_write(WriteNote {
            writer: is_written(&write).then_some(SidecarWriter::ExifTool),
            refusal,
            report,
        });
        Ok((write, plan))
    }

    /// As [`ExifTool::write_from`], but RawStride makes the copy. `metadata` is what `plan` was made
    /// from, with the write's own reading of the sidecar, after `before` was taken.
    #[allow(clippy::too_many_arguments)] // Those of `write_from`, and the metadata.
    pub(crate) fn write_own_from(
        &mut self,
        before: &Before,
        image: &Path,
        plan: &WritePlan,
        metadata: &Metadata,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<OwnReport, OwnWriteError> {
        write_made(before, image, plan, metadata, |finished| {
            self.write_finished(before, image, plan, finished, checks, journal)
        })
    }
}

fn is_written(report: &WriteReport) -> bool {
    match report {
        WriteReport::Written { .. } | WriteReport::WrittenAndKept { .. } => true,
        WriteReport::Unchanged => false,
    }
}

/// What ExifTool writes after the refusal of `plan`, and the report of that write.
fn plan_after(
    refusal: &Refusal,
    plan: WritePlan,
    metadata: &Metadata,
    unedited: Option<Unedited<'_>>,
    options: &EditOptions,
) -> Result<(WritePlan, Report), EditError> {
    let left = lists_left(refusal, metadata);
    let Some(unedited) = unedited.filter(|_| !left.is_empty()) else {
        let report = Report {
            lost_positions: positions_lost(&plan, metadata),
            ..Report::default()
        };
        return Ok((plan, report));
    };
    let mut rest = metadata.clone();
    for list in &left {
        rest.restore(unedited.metadata, list.property);
    }
    // The first place has the image's position. ExifTool would write the one without the other.
    let are_places_left = left.iter().any(|list| list.property == LOCATION_CREATED);
    if are_places_left {
        rest.restore_position(unedited.metadata);
    }
    let plan =
        write_plan::plan(&rest, unedited.state, options.settings).map_err(EditError::Plan)?;
    let report = Report {
        kept: Vec::new(),
        lost_positions: positions_lost(&plan, &rest),
        left,
        is_position_left: are_places_left && is_position_changed(metadata),
    };
    Ok((plan, report))
}

/// The changed structures and lists of them that ExifTool must not write: those that were to be left
/// when RawStride refused, and those that would lose something unseen, whether or not the refusal
/// came before they were looked at. One that is cleared as a whole is not among them.
fn lists_left(refusal: &Refusal, metadata: &Metadata) -> Vec<LeftList> {
    let mut left = Vec::new();
    for (id, value) in metadata.changes() {
        let Some(def) = properties::property(id) else {
            continue;
        };
        let origin = metadata.list_origin(id);
        let is_single = def.occurrence == Occurrence::Single;
        if !matches!(def.kind, ValueKind::Struct(_))
            || origin.is_cleared
            || (value.is_none() && is_single)
        {
            continue;
        }
        let read = metadata.entries_read(id).map(|read| &**read);
        let reason = if refusal.left.contains(&def.xmp_id) {
            let mut told = refusal.report.left.iter();
            let told = told.find(|list| list.property == def.xmp_id);
            Some(told.map_or(LeftReason::WouldBeLost, |list| list.reason))
        } else if read.is_some_and(would_lose) {
            Some(LeftReason::WouldBeLost)
        } else if !is_single && origin.read.as_deref() != read {
            // The refusal may have come before this was looked at (Q-E33, point 3).
            Some(LeftReason::Changed)
        } else {
            None
        };
        left.extend(reason.map(|reason| LeftList {
            property: def.xmp_id,
            texts: Vec::new(),
            field: None,
            reason,
        }));
    }
    left
}

/// Whether something in the entries would be lost when ExifTool writes them anew.
fn would_lose(read: &EntriesRead) -> bool {
    fn is_in(entry: &EntryRead) -> bool {
        !entry.unknown.is_empty()
            || entry.empty.iter().any(|(_, json)| !is_blank(json))
            || entry.lists.iter().any(|(_, inner)| inner.iter().any(is_in))
    }
    // Nothing of a refused value was read as it is.
    read.is_refused || read.entries.iter().any(is_in)
}

/// Whether nothing is in what ExifTool gave of a field. It was then only empty, not unreadable.
fn is_blank(json: &Json) -> bool {
    match json {
        Json::Null => true,
        Json::String(text) => crate::iim::is_blank(text),
        Json::Array(items) => items.iter().all(is_blank),
        Json::Object(_) | Json::Bool(_) | Json::Number(_) => false,
    }
}

/// Whether the write was to set or remove the image's position. One that was only in the first place
/// is not in [`Metadata::position_change`].
fn is_position_changed(metadata: &Metadata) -> bool {
    let is_in_place = || {
        let read = metadata.entries_read(LOCATION_CREATED);
        read.and_then(|read| read.entries.first())
            .is_some_and(has_position)
    };
    metadata.position_change().is_some() || (metadata.is_position_removed() && is_in_place())
}

/// [`lost_positions`] of what ExifTool is to write.
fn positions_lost(plan: &WritePlan, metadata: &Metadata) -> Vec<EntryDetails> {
    // The refusal may have been a panic there. The write is not to stop for what is told of it.
    catch_unwind(AssertUnwindSafe(|| lost_positions(&plan.sidecar, metadata))).unwrap_or_default()
}

/// Makes the new bytes and gives them to `write`, if there is something to write.
fn write_made(
    before: &Before,
    image: &Path,
    plan: &WritePlan,
    metadata: &Metadata,
    write: impl FnOnce(&Finished) -> Result<WriteReport, Stopped>,
) -> Result<OwnReport, OwnWriteError> {
    let unchanged = |entries| OwnReport {
        write: WriteReport::Unchanged,
        entries,
    };
    if plan.args.is_empty() {
        return Ok(unchanged(Report::default()));
    }
    let (finished, entries) = match make(before, image, plan, metadata)? {
        Made::Nothing(entries) => return Ok(unchanged(entries)),
        Made::Copy(finished, entries) => (finished, entries),
    };
    match write(&finished) {
        Ok(write) => Ok(OwnReport { write, entries }),
        Err(Stopped::Refused(error)) => {
            let reason = RefusalReason::Copy(error.reason);
            Err(Refusal::of_settled(reason, entries).into())
        }
        Err(Stopped::Failed(error)) => Err(OwnWriteError::Failed(Box::new(error))),
    }
}

/// The engine's part of the write. No file is opened, and a panic in it is a refusal.
fn make(
    before: &Before,
    image: &Path,
    plan: &WritePlan,
    metadata: &Metadata,
) -> Result<Made, Box<Refusal>> {
    let old = match before {
        Before::Sidecar { bytes, .. } => Some(&bytes[..]),
        Before::NoSidecar => None,
        Before::Embedded => return Err(Refusal::new(RefusalReason::NotInSidecar)),
    };
    if !supports_sidecar(image) {
        return Err(Refusal::new(RefusalReason::NotInSidecar));
    }
    if let Some(old) = old
        && old.len() > MAX_WRITTEN_BYTES
    {
        return Err(Refusal::new(RefusalReason::TooLarge(old.len())));
    }
    let engine = || {
        #[cfg(test)]
        tests::at(tests::Engine::Read);
        let build = old.map(SidecarBuild::read).transpose();
        let build = build.map_err(|refusal| Refusal::new(RefusalReason::Unknown(refusal)))?;
        #[cfg(test)]
        tests::at(tests::Engine::Settle);
        let (settled, bytes) = settle_and_make(&plan.sidecar, metadata, build.as_ref());
        Ok((build, settled, bytes))
    };
    let (build, settled, bytes) =
        catch_unwind(AssertUnwindSafe(engine)).unwrap_or_else(|panic| {
            let text = panic_text(panic.as_ref());
            Err(Refusal::new(RefusalReason::Panicked(text)))
        })?;
    let (changes, report) = match settled {
        Settled::Given { changes, report } => (changes, report),
        Settled::ByExifTool {
            reasons,
            left,
            report,
        } => {
            return Err(Box::new(Refusal {
                reason: RefusalReason::ByExifTool(reasons),
                left,
                report,
            }));
        }
    };
    #[cfg(test)]
    let bytes = bytes.map(tests::engines_bytes);
    // Without bytes there is no sidecar and nothing to put in one.
    let Some(bytes) = bytes.filter(|new| old != Some(&new[..])) else {
        return Ok(Made::Nothing(report));
    };
    if bytes.len() > MAX_WRITTEN_BYTES {
        let reason = RefusalReason::TooLarge(bytes.len());
        return Err(Refusal::of_settled(reason, report));
    }
    let finished = Finished {
        bytes,
        changes,
        old: build,
    };
    Ok(Made::Copy(Box::new(finished), report))
}

fn panic_text(panic: &(dyn Any + Send)) -> String {
    let text = panic.downcast_ref::<&str>().map(|text| (*text).to_owned());
    text.or_else(|| panic.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "it gave no reason".to_owned())
}

/// ExifTool's answer for a file, or for a structure in it.
type Object = Map<String, Json>;
/// One of an object's keys with its value.
type Member<'a> = (&'a str, &'a Json);

impl Finished {
    pub(crate) fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Compares what ExifTool reads from the copy with the settled changes, and with what it reads
    /// from the old sidecar where the engine was to keep something in a changed property. The error
    /// is the reason. That nothing else in the sidecar changed is seen elsewhere: by the engine's own
    /// check, and by [`crate::verify::verify_copy`].
    pub(crate) fn compare(&self, old: Option<&Object>, copy: &Object) -> Result<(), String> {
        let comparison = Comparison {
            file: File::new(self.old.as_ref()),
        };
        for change in &self.changes {
            if !comparison.is_property_read(change, old, copy) {
                return Err(format!(
                    "ExifTool does not read {} from it as it was to be written",
                    change.property
                ));
            }
        }
        Ok(())
    }
}

/// What a value is compared by: the property or field, as the property table names it, and its kind.
#[derive(Clone, Copy)]
struct Kind<'a> {
    id: &'a str,
    kind: ValueKind,
}

/// A structure or a list of them before the change, as ExifTool read it and as the engine has it.
/// The numbers of the entries are the same in both.
#[derive(Clone, Default)]
struct Olds<'a> {
    read: &'a [Json],
    in_file: Vec<Option<&'a Structure>>,
}

struct Comparison<'a> {
    file: File<'a>,
}

impl Comparison<'_> {
    fn is_property_read(
        &self,
        change: &SidecarChange,
        old: Option<&Object>,
        copy: &Object,
    ) -> bool {
        let id = change.property;
        let known = properties::property(id)
            .and_then(|def| Some((def.et_xmp?, def.kind)))
            .or_else(|| {
                let mut others = OTHER_TAGS.iter();
                let (_, tag, kind) = others.find(|(other, ..)| *other == id)?;
                Some((*tag, *kind))
            });
        let Some((tag, kind)) = known else {
            return false;
        };
        let read = members(copy, |key| language_in(key, tag).is_some());
        let Some(value) = &change.value else {
            return read.is_empty();
        };
        if let (NewValue::Languages(texts), ValueKind::LangAlt) = (value, kind) {
            // The languages that are not given stay.
            let was = old.map_or_else(Vec::new, |old| {
                members(old, |key| language_in(key, tag).is_some())
            });
            return are_languages_read(texts, &was, &read, tag);
        }
        let was = old.and_then(|old| old.get(tag));
        let olds = Olds {
            read: was.map_or(&[], entries_of),
            in_file: self.file.entries(id).unwrap_or_default(),
        };
        // No key with a language after the name either.
        matches!(read[..], [(key, json)] if key == tag
            && self.is_value_read(Kind { id, kind }, value, &olds, json))
    }

    /// Whether `json` is the value. A kind of value that is not known here never is.
    fn is_value_read(
        &self,
        kind: Kind<'_>,
        value: &NewValue,
        olds: &Olds<'_>,
        json: &Json,
    ) -> bool {
        match (value, kind.kind) {
            (NewValue::Text(text), _) => is_text_read(kind, text, json),
            (NewValue::List(texts), _) => {
                let Json::Array(items) = json else {
                    return false;
                };
                items.len() == texts.len()
                    && texts
                        .iter()
                        .zip(items)
                        .all(|(text, item)| is_text_read(kind, text, item))
            }
            (NewValue::Structure(fields), ValueKind::Struct(name)) => {
                // It is always the one in the file.
                let from = (!olds.in_file.is_empty()).then_some(0);
                self.is_entry_read(name, from, fields, olds, json)
            }
            (NewValue::Structures(entries), ValueKind::Struct(name)) => {
                let Json::Array(read) = json else {
                    return false;
                };
                read.len() == entries.len()
                    && entries.iter().zip(read).all(|(entry, json)| {
                        let NewEntry { from, fields } = entry;
                        self.is_entry_read(name, *from, fields, olds, json)
                    })
            }
            // The caller sees to the languages, which have a key each.
            (NewValue::Languages(_) | NewValue::Structure(_) | NewValue::Structures(_), _) => false,
        }
    }

    fn is_entry_read(
        &self,
        name: &str,
        from: Option<usize>,
        fields: &[NewField],
        olds: &Olds<'_>,
        json: &Json,
    ) -> bool {
        let nothing = Object::new();
        let Some(definition) = properties::struct_def(name) else {
            return false;
        };
        let was = from.map_or(Some(&nothing), |from| {
            object_of(olds.read.get(from)?, &nothing)
        });
        let (Some(was), Some(now)) = (was, object_of(json, &nothing)) else {
            return false;
        };
        let structure = from.and_then(|from| olds.in_file.get(from).copied().flatten());
        let names = Names::of(self.file, definition, structure);
        let is_known = |id: &str| definition.fields.iter().any(|field| field.xmp_id == id);
        if !fields.iter().all(|field| is_known(&field.name)) {
            return false;
        }
        let are_fields_read = definition.fields.iter().all(|field| {
            let id = field.xmp_id;
            let of_field = |object| members(object, |key| is_key_of(field, key));
            let (was_read, read) = (of_field(was), of_field(now));
            let Some(given) = fields.iter().find(|given| given.name == id) else {
                // A detail that RawStride does not know may have the field's name for ExifTool.
                return if names.has_unknown(field) {
                    names.are_kept(&was_read, &read)
                } else {
                    read.is_empty()
                };
            };
            let value = match &given.value {
                FieldValue::Kept => return from.is_some() && names.are_kept(&was_read, &read),
                FieldValue::Set(value) => value,
            };
            let Some(tag) = field.et_tag else {
                return false;
            };
            if let (NewValue::Languages(texts), ValueKind::LangAlt) = (value, field.kind) {
                return are_languages_read(texts, &[], &read, tag);
            }
            let inner = Olds {
                read: was.get(tag).map_or(&[], entries_of),
                in_file: structure
                    .and_then(|structure| self.file.inner(definition, structure, id))
                    .unwrap_or_default(),
            };
            let kind = Kind {
                id,
                kind: field.kind,
            };
            matches!(read[..], [(key, json)] if key == tag
                && self.is_value_read(kind, value, &inner, json))
        });
        // What RawStride does not know is all there, and only in its own entry.
        let unknown = |object| {
            members(object, |key| {
                !definition.fields.iter().any(|field| is_key_of(field, key))
            })
        };
        are_fields_read && names.are_kept(&unknown(was), &unknown(now))
    }
}

/// The names in a structure of the old sidecar, as far as ExifTool tells them apart: it looks at
/// neither the namespace nor, for some, the letters' case. Of two details with the same name it gives
/// either one, not always the same.
struct Names(HashMap<String, FoundName>);

#[derive(Default)]
struct FoundName {
    /// It is there twice, or something in it is.
    is_twice: bool,
    is_unknown: bool,
}

impl Names {
    fn of(file: File<'_>, definition: &StructDef, structure: Option<&Structure>) -> Self {
        let mut names: HashMap<String, FoundName> = HashMap::new();
        for field in structure.map_or(&[][..], |structure| &structure.fields) {
            let name = file.name(field).to_ascii_lowercase();
            let is_there = names.contains_key(&name);
            let found = names.entry(name).or_default();
            found.is_twice |= is_there || has_name_twice(file, &field.value);
            found.is_unknown |= file.known(definition, field).is_none();
        }
        Self(names)
    }

    /// The name that a key of ExifTool's stands for, with or without a language after it.
    fn of_key(&self, key: &str) -> impl Iterator<Item = &FoundName> {
        let key = key.to_ascii_lowercase();
        let mut ends: Vec<_> = key.match_indices('-').map(|(end, _)| end).collect();
        ends.push(key.len());
        ends.into_iter()
            .filter_map(move |end| self.0.get(key.get(..end)?))
    }

    fn has_unknown(&self, field: &FieldDef) -> bool {
        let mut found = self.of_key(field.et_tag.unwrap_or_default());
        found.any(|name| name.is_unknown)
    }

    /// Whether the keys are the same as before, with the same values. A value whose name is there
    /// twice is left to the engine's own check.
    fn are_kept(&self, was: &[Member<'_>], now: &[Member<'_>]) -> bool {
        was.len() == now.len()
            && was.iter().all(|(key, was)| {
                let mut same = now.iter().filter(|(other, _)| other == key);
                same.next().is_some_and(|(_, now)| {
                    was == now || self.of_key(key).any(|name| name.is_twice)
                })
            })
    }
}

/// Whether a structure in the value has two fields that ExifTool gives the same name.
fn has_name_twice(file: File<'_>, value: &FileValue) -> bool {
    match value {
        FileValue::Text(_) => false,
        FileValue::List(list) => {
            let mut items = list.items.iter();
            items.any(|item| has_name_twice(file, &item.value))
        }
        FileValue::Structure(structure) => {
            let mut seen = HashSet::new();
            structure.fields.iter().any(|field| {
                !seen.insert(file.name(field).to_ascii_lowercase())
                    || has_name_twice(file, &field.value)
            })
        }
    }
}

fn members(object: &Object, is_wanted: impl Fn(&str) -> bool) -> Vec<Member<'_>> {
    object
        .iter()
        .map(|(key, json)| (key.as_str(), json))
        .filter(|(key, _)| is_wanted(key))
        .collect()
}

/// The entries of a structure or a list of them. An empty property has none.
fn entries_of(json: &Json) -> &[Json] {
    match json {
        Json::Array(entries) => entries,
        Json::Object(_) => std::slice::from_ref(json),
        _ => &[],
    }
}

/// The fields of an entry; one with nothing in it is an empty text.
fn object_of<'a>(json: &'a Json, nothing: &'a Object) -> Option<&'a Object> {
    match json {
        Json::Object(object) => Some(object),
        Json::String(text) if text.is_empty() => Some(nothing),
        _ => None,
    }
}

/// The language of a key that is the name `tag` with or without a language after it.
fn language_in<'a>(key: &'a str, tag: &str) -> Option<&'a str> {
    match key.strip_prefix(tag)? {
        "" => Some(X_DEFAULT),
        rest => rest.strip_prefix('-'),
    }
}

/// Whether exactly these texts are read, and those of `was` in the other languages. Their order says
/// nothing, nor the case of a language.
fn are_languages_read(
    texts: &[(String, String)],
    was: &[Member<'_>],
    read: &[Member<'_>],
    tag: &str,
) -> bool {
    let is_same = |a: &str, b: &str| a.eq_ignore_ascii_case(b) || (is_default(a) && is_default(b));
    let find = |language: &str| {
        let mut same = read
            .iter()
            .filter(|(key, _)| language_in(key, tag).is_some_and(|other| is_same(language, other)));
        match (same.next(), same.next()) {
            (Some((_, json)), None) => scalar_text(json),
            _ => None,
        }
    };
    let kept: Vec<_> = was
        .iter()
        .filter_map(|(key, json)| Some((language_in(key, tag)?, json)))
        .filter(|(language, _)| !texts.iter().any(|(given, _)| is_same(given, language)))
        .collect();
    read.len() == texts.len() + kept.len()
        && texts
            .iter()
            .all(|(language, text)| find(language).as_ref() == Some(text))
        && kept.iter().all(|(language, json)| {
            let was = scalar_text(json);
            was.is_some() && find(language) == was
        })
}

/// Whether ExifTool's `json` is the text that was written, in the form that ExifTool gives it.
fn is_text_read(Kind { id, kind }: Kind<'_>, text: &str, json: &Json) -> bool {
    let Some(read) = scalar_text(json) else {
        return false;
    };
    match (id, kind) {
        (GPS_LATITUDE, _) => is_near(degrees(text, ['N', 'S']), &read, DEGREES),
        (GPS_LONGITUDE, _) => is_near(degrees(text, ['E', 'W']), &read, DEGREES),
        (GPS_ALTITUDE, _) => is_near(fraction(text), &read, METRES),
        (_, ValueKind::Date) => {
            match (IptcDate::parse_xmp(text), IptcDate::parse_exiftool(&read)) {
                (Ok(written), Ok(read)) => written == read,
                _ => false,
            }
        }
        // ExifTool gives the code alone.
        (LICENSOR_TELEPHONE_TYPE_1 | LICENSOR_TELEPHONE_TYPE_2, _) => {
            text.strip_prefix(PLUS_PREFIX) == Some(&read)
        }
        (id, _) if PLUS_PROPERTIES.contains(&id) => text.strip_prefix(PLUS_PREFIX) == Some(&read),
        (
            _,
            ValueKind::Text
            | ValueKind::Uri
            | ValueKind::Url
            | ValueKind::Integer
            | ValueKind::Number,
        ) => text == read,
        (_, ValueKind::LangAlt | ValueKind::Struct(_) | ValueKind::Any) => false,
    }
}

fn is_near(written: Option<f64>, read: &str, tolerance: f64) -> bool {
    match (written, read.parse::<f64>()) {
        (Some(written), Ok(read)) => (written - read).abs() <= tolerance,
        _ => false,
    }
}

/// `59,19.5N` in degrees.
fn degrees(text: &str, [positive, negative]: [char; 2]) -> Option<f64> {
    let (digits, sign) = match text.strip_suffix(positive) {
        Some(digits) => (digits, 1.0),
        None => (text.strip_suffix(negative)?, -1.0),
    };
    let (degrees, minutes) = digits.split_once(',')?;
    Some(sign * (degrees.parse::<f64>().ok()? + minutes.parse::<f64>().ok()? / 60.0))
}

/// `285/10` as a number.
fn fraction(text: &str) -> Option<f64> {
    let (over, under) = text.split_once('/')?;
    Some(over.parse::<f64>().ok()? / under.parse::<f64>().ok()?)
}
