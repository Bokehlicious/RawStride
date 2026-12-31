//! Corrects one image's local capture time in one safe write (ADR 0020 C3).
//!
//! The file kind and requested zone are checked before reading. The primary XMP supplies the
//! expected local time, with embedded Exif as the fallback (C3-Q2–Q3). A stale expectation,
//! missing time, out-of-range shift, or empty change leaves the file alone (C3-Q12–Q13).
//! Manufacturer RAWs use their sidecars. Embedded writes keep existing Exif and XMP dates in
//! step, add an offset where supported, and move matching digitized dates (C3-Q4–Q8). Date Created
//! goes through the ordinary IPTC plan when it follows (C3-Q9). Digital Creation Date and unrelated
//! Exif are left alone (C3-Q10). Lists and qualified dates are protected (C3-Q18–Q19), and UTC's
//! original spelling is kept (C3-Q20). A sidecar another program saves meanwhile starts the whole
//! correction over once, its check of the expected time too (ADR 0032 Q-E25; `edit.rs`).

use std::path::{Path, PathBuf};

use serde_json::{Map, Value as Json};

use crate::date::{IptcDate, Zone, parse_offset, shift_local, zone_text};
use crate::edit::{EditError, EditOptions, has_open_conflict};
use crate::iim::Fallback;
use crate::journal::Journal;
use crate::read::{MetadataRead, exif_text, preferred_exif_time};
use crate::reconcile::{FileKind, Notice};
use crate::safe_write::{Before, ImageCheck, WriteReport};
use crate::sidecar_write::PlannedWrite;
use crate::value::{Origin, Value};
use crate::write_plan::{
    self, CaptureTimeProperty, WriteNotice, WritePlan, WriteSettings, XmpWrite,
};
use crate::{ExifTool, supports_rating};

const DATE_CREATED: &str = "photoshop:DateCreated";
const XMP_DATE_CREATED: &str = "XMP-photoshop:DateCreated";
const EXTRA_TAGS: &[&str] = &[
    "-ExifIFD:CreateDate",
    "-ExifIFD:OffsetTimeDigitized",
    "-ExifIFD:ExifVersion",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CaptureTimeChange {
    /// The local time shown to the user, in `YYYY:MM:DD hh:mm:ss` form.
    pub expected: String,
    pub shift_seconds: i64,
    /// Minutes east of UTC, when a new zone was requested.
    pub zone_minutes: Option<i16>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DateCreatedChange {
    Moved,
    Left,
    NotPresent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CaptureTimeReport {
    Written {
        old: String,
        new: String,
        date_created: DateCreatedChange,
        notices: Vec<WriteNotice>,
    },
    /// As `Written`, but another program changed the sidecar in the moment before the replace: its
    /// version is kept as the file `kept` beside it (ADR 0032 Q-E32).
    WrittenAndKept {
        old: String,
        new: String,
        date_created: DateCreatedChange,
        notices: Vec<WriteNotice>,
        kept: PathBuf,
    },
    Unchanged,
    NoCaptureTime,
    Changed {
        found: String,
    },
    OutOfRange,
}

impl CaptureTimeReport {
    /// The file that holds another program's version of the sidecar, when one was kept.
    pub fn kept(&self) -> Option<&Path> {
        match self {
            CaptureTimeReport::WrittenAndKept { kept, .. } => Some(kept),
            CaptureTimeReport::Written { .. }
            | CaptureTimeReport::Unchanged
            | CaptureTimeReport::NoCaptureTime
            | CaptureTimeReport::Changed { .. }
            | CaptureTimeReport::OutOfRange => None,
        }
    }
}

impl ExifTool {
    /// Applies a capture-time correction after checking the expected local time against the file.
    pub fn write_capture_time_safely(
        &mut self,
        image: &Path,
        change: &CaptureTimeChange,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<CaptureTimeReport, EditError> {
        self.clear_write_note();
        if !supports_rating(image) {
            return Err(EditError::Unsupported(format!(
                "the capture time cannot be written to {}",
                image.display()
            )));
        }
        let zone = change
            .zone_minutes
            .map(|minutes| {
                zone_text(minutes)
                    .map(|text| (Zone::Offset(minutes), text))
                    .ok_or_else(|| {
                        EditError::Unsupported(format!(
                            "the capture time zone of {minutes} minutes is outside -14:00 to +14:00"
                        ))
                    })
            })
            .transpose()?;
        self.start_over_once(image, |tool, before| {
            let zone = zone.as_ref();
            tool.write_capture_time_from(before, image, change, zone, options, checks, journal)
        })
    }

    /// One attempt of [`ExifTool::write_capture_time_safely`], with the requested zone's text.
    #[allow(clippy::too_many_arguments)] // The public write's own, and what the sidecar was.
    fn write_capture_time_from(
        &mut self,
        before: &Before,
        image: &Path,
        change: &CaptureTimeChange,
        zone: Option<&(Zone, String)>,
        options: &EditOptions,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<CaptureTimeReport, EditError> {
        let objects = self
            .read_metadata_objects(image, options.fallback, EXTRA_TAGS)
            .map_err(EditError::Read)?;
        let (mut read, _) = objects.metadata;
        let fields = capture_fields(
            objects.kind,
            &objects.file,
            objects.sidecar.as_ref(),
            &read,
            options.fallback,
        );
        let (old, new, edits, date_created, date_to_set) = match decide(&fields, change, zone) {
            CaptureDecision::Write {
                old,
                new,
                edits,
                date_created,
                date_to_set,
            } => (old, new, edits, date_created, date_to_set),
            CaptureDecision::Stop(report) => return Ok(report),
            CaptureDecision::Malformed => {
                return Err(EditError::Unsupported(
                    "the XMP capture time is malformed".into(),
                ));
            }
        };
        let plan = capture_plan(
            objects.kind,
            &edits,
            date_to_set,
            &mut read,
            options.settings,
        )?;
        let (report, plan) = self.write_planned(PlannedWrite {
            before,
            image,
            plan,
            metadata: &read.reconciled.metadata,
            unedited: None,
            options,
            checks,
            journal,
        })?;
        match report {
            WriteReport::Written { .. } => Ok(CaptureTimeReport::Written {
                old,
                new,
                date_created,
                notices: plan.notices,
            }),
            WriteReport::WrittenAndKept { kept, .. } => Ok(CaptureTimeReport::WrittenAndKept {
                old,
                new,
                date_created,
                notices: plan.notices,
                kept,
            }),
            WriteReport::Unchanged => Ok(CaptureTimeReport::Unchanged),
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
enum XmpDate {
    #[default]
    Missing,
    Text(String),
    Malformed,
}

impl XmpDate {
    fn read(&self) -> Option<IptcDate> {
        match self {
            Self::Text(text) => IptcDate::parse_exiftool(text).ok(),
            Self::Missing | Self::Malformed => None,
        }
    }
}

#[derive(Debug, Default)]
struct CaptureFields {
    raw: bool,
    exif_original: Option<String>,
    ifd0_original: Option<String>,
    exif_digitized: Option<String>,
    subsec_original: Option<String>,
    offset_original: Option<String>,
    offset_digitized: Option<String>,
    exif_version: Option<String>,
    xmp_original: XmpDate,
    xmp_digitized: XmpDate,
    xmp_create: XmpDate,
    date_created: Option<IptcDate>,
    date_created_conflict: bool,
    date_created_protected: bool,
}

fn capture_fields(
    kind: FileKind,
    file: &Map<String, Json>,
    sidecar: Option<&Map<String, Json>>,
    read: &MetadataRead,
    fallback: Fallback,
) -> CaptureFields {
    let raw = kind == FileKind::Raw;
    let primary = if raw { sidecar } else { Some(file) };
    let origin = if raw {
        Origin::XmpSidecar
    } else {
        Origin::XmpEmbedded
    };
    let exif = |key| {
        file.get(key)
            .and_then(|value| exif_text(value, fallback))
            .map(|text| trim_date(&text).to_owned())
    };
    let xmp = |key| xmp_date(primary, key);
    let metadata = &read.reconciled.metadata;
    let date_created = metadata
        .get(DATE_CREATED)
        .and_then(|stored| match &stored.value {
            Value::Date(date) => Some(date.clone()),
            _ => None,
        });
    let date_created_protected = xmp(XMP_DATE_CREATED) == XmpDate::Malformed
        || read.reconciled.notices.iter().any(|notice| match notice {
            Notice::Unreadable {
                property,
                origin: source,
                ..
            }
            | Notice::Refused {
                property,
                origin: source,
                ..
            } => property == DATE_CREATED && *source == origin,
            _ => false,
        });
    CaptureFields {
        raw,
        exif_original: exif("ExifIFD:DateTimeOriginal"),
        ifd0_original: exif("IFD0:DateTimeOriginal"),
        exif_digitized: exif("ExifIFD:CreateDate"),
        subsec_original: exif("ExifIFD:SubSecTimeOriginal"),
        offset_original: exif("ExifIFD:OffsetTimeOriginal"),
        offset_digitized: exif("ExifIFD:OffsetTimeDigitized"),
        exif_version: exif("ExifIFD:ExifVersion"),
        xmp_original: xmp("XMP-exif:DateTimeOriginal"),
        xmp_digitized: xmp("XMP-exif:DateTimeDigitized"),
        xmp_create: xmp("XMP-xmp:CreateDate"),
        date_created,
        date_created_conflict: has_open_conflict(metadata, DATE_CREATED),
        date_created_protected,
    }
}

fn trim_date(text: &str) -> &str {
    text.trim_matches([' ', '\0'])
}

fn xmp_date(object: Option<&Map<String, Json>>, tag: &str) -> XmpDate {
    let Some(object) = object else {
        return XmpDate::Missing;
    };
    if object.keys().any(|key| {
        key.strip_prefix(tag)
            .is_some_and(|suffix| !suffix.is_empty() && !suffix.starts_with('-'))
    }) {
        return XmpDate::Malformed;
    }
    match object.get(tag) {
        Some(Json::String(text)) => XmpDate::Text(trim_date(text).to_owned()),
        Some(_) => XmpDate::Malformed,
        None => XmpDate::Missing,
    }
}

#[derive(Debug, PartialEq, Eq)]
enum FieldEdit {
    /// An Exif tag, by its ExifTool group and name. Never for a manufacturer RAW.
    Exif {
        group: &'static str,
        tag: &'static str,
        value: String,
    },
    Xmp(CaptureTimeProperty, IptcDate),
}

impl FieldEdit {
    fn write(&self, plan: &mut WritePlan) {
        match self {
            Self::Exif { group, tag, value } => plan.args.push(format!("-{group}:{tag}={value}")),
            Self::Xmp(property, date) => plan.write_xmp(&XmpWrite::CaptureTime(*property, date)),
        }
    }
}

/// The plan of a correction for a file of this kind: Date Created, when it follows, through the
/// ordinary plan, and then the other dates.
fn capture_plan(
    kind: FileKind,
    edits: &[FieldEdit],
    date_created: Option<IptcDate>,
    read: &mut MetadataRead,
    settings: WriteSettings,
) -> Result<WritePlan, EditError> {
    let mut plan = if let Some(date) = date_created {
        read.reconciled
            .metadata
            .set(DATE_CREATED, Value::Date(date))
            .map_err(EditError::Value)?;
        write_plan::plan(&read.reconciled.metadata, &read.state, settings)
            .map_err(EditError::Plan)?
    } else {
        WritePlan::new(kind == FileKind::Raw)
    };
    for edit in edits {
        edit.write(&mut plan);
    }
    Ok(plan)
}

#[derive(Debug, PartialEq, Eq)]
enum CaptureDecision {
    Stop(CaptureTimeReport),
    Malformed,
    Write {
        old: String,
        new: String,
        edits: Vec<FieldEdit>,
        date_created: DateCreatedChange,
        date_to_set: Option<IptcDate>,
    },
}

fn decide(
    fields: &CaptureFields,
    change: &CaptureTimeChange,
    zone: Option<&(Zone, String)>,
) -> CaptureDecision {
    let exif_time = preferred_exif_time(
        fields.exif_original.as_deref(),
        fields.ifd0_original.as_deref(),
    )
    .and_then(|text| IptcDate::from_exif(text, None, None).ok())
    .and_then(|date| date.exif_local());
    let xmp_original = fields.xmp_original.read();
    let Some(old) = xmp_original
        .as_ref()
        .and_then(IptcDate::exif_local)
        .or_else(|| exif_time.clone())
    else {
        return CaptureDecision::Stop(CaptureTimeReport::NoCaptureTime);
    };
    if old != change.expected {
        return CaptureDecision::Stop(CaptureTimeReport::Changed { found: old });
    }
    if change.shift_seconds == 0 && zone.is_none() {
        return CaptureDecision::Stop(CaptureTimeReport::Unchanged);
    }
    let Some((new, local)) = shift_local(&old, change.shift_seconds).and_then(|new| {
        IptcDate::from_exif(&new, None, None)
            .ok()
            .map(|local| (new, local))
    }) else {
        return CaptureDecision::Stop(CaptureTimeReport::OutOfRange);
    };
    if fields.xmp_original == XmpDate::Malformed {
        return CaptureDecision::Malformed;
    }

    let mut edits = Vec::new();
    let exif_zone = fields
        .offset_original
        .as_deref()
        .and_then(|text| parse_offset(text, true));
    let given = zone.map(|(zone, _)| *zone);
    let mut write_xmp = fields.xmp_original != XmpDate::Missing;
    if fields.raw {
        let current_zone = xmp_original.as_ref().and_then(date_zone).or(exif_zone);
        write_xmp = new != old || given.is_some_and(|zone| !same_zone(Some(zone), current_zone));
    } else {
        for (group, existing) in [
            ("ExifIFD", &fields.exif_original),
            ("IFD0", &fields.ifd0_original),
        ] {
            if let Some(existing) = existing {
                set_exif_date(&mut edits, group, "DateTimeOriginal", existing, &new);
            }
        }
        if let Some((zone, text)) = zone {
            if can_write_offset(fields) {
                if !same_zone(Some(*zone), exif_zone) {
                    push_edit(&mut edits, "ExifIFD", "OffsetTimeOriginal", text.clone());
                }
            } else {
                write_xmp = true;
            }
        }
    }
    if write_xmp {
        let xmp_time = xmp_original.as_ref().and_then(|date| date.time.as_ref());
        let use_exif_parts = fields.raw || xmp_time.is_none();
        let mut corrected = with_local(&local, xmp_original.as_ref(), given);
        if use_exif_parts && let Some(time) = corrected.time.as_mut() {
            if time.fraction.is_none() {
                time.fraction = fields
                    .subsec_original
                    .as_ref()
                    .filter(|text| {
                        !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
                    })
                    .cloned();
            }
            time.zone = time.zone.or(exif_zone);
        }
        set_xmp_date(
            &mut edits,
            CaptureTimeProperty::Original,
            xmp_original,
            corrected,
        );
    }

    write_digitized(
        fields,
        &old,
        exif_time.as_deref(),
        &new,
        &local,
        zone,
        &mut edits,
    );
    let (date_created, date_to_set) = move_date_created(fields, &old, &local, given);
    if edits.is_empty() && date_to_set.is_none() {
        CaptureDecision::Stop(CaptureTimeReport::Unchanged)
    } else {
        CaptureDecision::Write {
            old,
            new,
            edits,
            date_created,
            date_to_set,
        }
    }
}

fn can_write_offset(fields: &CaptureFields) -> bool {
    fields.offset_original.is_some()
        || ((fields.exif_original.is_some() || fields.ifd0_original.is_some())
            && fields.exif_version.as_ref().is_some_and(|version| {
                version.len() == 4
                    && version.bytes().all(|byte| byte.is_ascii_digit())
                    && version.as_str() >= "0231"
            }))
}

fn push_edit(edits: &mut Vec<FieldEdit>, group: &'static str, tag: &'static str, value: String) {
    edits.push(FieldEdit::Exif { group, tag, value });
}

fn set_exif_date(
    edits: &mut Vec<FieldEdit>,
    group: &'static str,
    tag: &'static str,
    existing: &str,
    new: &str,
) {
    if existing != new && new.strip_suffix(":00") != Some(existing) {
        push_edit(edits, group, tag, new.to_owned());
    }
}

fn set_xmp_date(
    edits: &mut Vec<FieldEdit>,
    property: CaptureTimeProperty,
    existing: Option<IptcDate>,
    new: IptcDate,
) {
    let same = existing.is_some_and(|mut existing| {
        if let Some(time) = existing.time.as_mut() {
            time.second = time.second.or(Some(0));
            if same_zone(time.zone, date_zone(&new)) {
                time.zone = date_zone(&new);
            }
        }
        existing == new
    });
    if !same {
        edits.push(FieldEdit::Xmp(property, new));
    }
}

fn date_zone(date: &IptcDate) -> Option<Zone> {
    date.time.as_ref().and_then(|time| time.zone)
}

fn same_zone(left: Option<Zone>, right: Option<Zone>) -> bool {
    let minutes = |zone| match zone {
        Zone::Utc => 0,
        Zone::Offset(minutes) => minutes,
    };
    left.map(minutes) == right.map(minutes)
}

fn with_local(local: &IptcDate, existing: Option<&IptcDate>, given: Option<Zone>) -> IptcDate {
    let mut date = local.clone();
    if let Some(time) = date.time.as_mut() {
        if let Some(previous) = existing.and_then(|date| date.time.as_ref()) {
            time.fraction.clone_from(&previous.fraction);
            time.zone = previous.zone;
        }
        if given.is_some() && !same_zone(time.zone, given) {
            time.zone = given;
        }
    }
    date
}

fn full_local(date: &IptcDate) -> Option<String> {
    date.time.as_ref()?.second?;
    date.exif_local()
}

fn write_digitized(
    fields: &CaptureFields,
    old: &str,
    exif_time: Option<&str>,
    new: &str,
    local: &IptcDate,
    zone: Option<&(Zone, String)>,
    edits: &mut Vec<FieldEdit>,
) {
    let follows = |text: &str| text == old || Some(text) == exif_time;
    if !fields.raw
        && let Some(existing) = fields
            .exif_digitized
            .as_deref()
            .filter(|text| follows(text))
    {
        set_exif_date(edits, "ExifIFD", "CreateDate", existing, new);
        if let Some((given, text)) = zone
            && let Some(offset) = fields
                .offset_digitized
                .as_deref()
                .filter(|offset| !offset.bytes().all(|byte| matches!(byte, b' ' | b':' | 0)))
            && !same_zone(parse_offset(offset, true), Some(*given))
        {
            push_edit(edits, "ExifIFD", "OffsetTimeDigitized", text.clone());
        }
    }
    for (property, field) in [
        (CaptureTimeProperty::Digitized, &fields.xmp_digitized),
        (CaptureTimeProperty::Created, &fields.xmp_create),
    ] {
        if let Some(date) = field.read()
            && full_local(&date).as_deref().is_some_and(follows)
        {
            let given = date_zone(&date).and(zone.map(|(zone, _)| *zone));
            let corrected = with_local(local, Some(&date), given);
            set_xmp_date(edits, property, Some(date), corrected);
        }
    }
}

fn move_date_created(
    fields: &CaptureFields,
    old: &str,
    local: &IptcDate,
    given: Option<Zone>,
) -> (DateCreatedChange, Option<IptcDate>) {
    if fields.date_created_protected {
        return (DateCreatedChange::Left, None);
    }
    let Some(existing) = fields.date_created.as_ref() else {
        return (DateCreatedChange::NotPresent, None);
    };
    if fields.date_created_conflict || full_local(existing).as_deref() != Some(old) {
        return (DateCreatedChange::Left, None);
    }
    let corrected = with_local(local, Some(existing), given);
    (
        DateCreatedChange::Moved,
        (&corrected != existing).then_some(corrected),
    )
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::iim::CodedCharset;
    use crate::reconcile::{IimDigest, Reconciled};
    use crate::sidecar_build::NewValue;
    use crate::sidecar_changes::SidecarChanges;
    use crate::value::Metadata;

    const OLD: &str = "2026:10:27 23:28:37";
    const NEW: &str = "2026:10:28 00:28:37";

    /// The argument that the edit gives.
    fn exiftool_arg(edit: &FieldEdit) -> String {
        let mut plan = WritePlan::default();
        edit.write(&mut plan);
        assert_eq!(plan.args.len(), 1);
        plan.args.remove(0)
    }

    /// The plan of an hour's correction with a new zone, for dates in primary XMP.
    fn hour_plan(kind: FileKind, fields: &CaptureFields, zone_minutes: Option<i16>) -> WritePlan {
        let CaptureDecision::Write {
            edits, date_to_set, ..
        } = decision(fields, 3600, zone_minutes)
        else {
            panic!("no write");
        };
        let mut read = read(kind, Some(Origin::XmpSidecar), Vec::new());
        capture_plan(
            kind,
            &edits,
            date_to_set,
            &mut read,
            WriteSettings::default(),
        )
        .unwrap()
    }

    /// Every date of the capture time, each with another fraction and zone.
    fn all_dates(raw: bool) -> CaptureFields {
        CaptureFields {
            raw,
            exif_original: Some(OLD.into()),
            xmp_original: xmp("2026:10:27 23:28:37.043+01:00"),
            xmp_digitized: xmp("2026:10:27 23:28:37.77-05:30"),
            xmp_create: xmp("2026:10:27 23:28:37Z"),
            date_created: Some(IptcDate::parse_xmp("2026-10-27T23:28:37.5+01:00").unwrap()),
            ..Default::default()
        }
    }

    /// Corrections of a RAW file's capture time, with and without a Date Created that follows.
    pub(crate) fn raw_plans() -> [(&'static str, WritePlan); 3] {
        let without_xmp = CaptureFields {
            raw: true,
            subsec_original: Some("05".into()),
            ..original()
        };
        [
            (
                "capture time",
                hour_plan(FileKind::Raw, &all_dates(true), None),
            ),
            (
                "capture time and zone",
                hour_plan(FileKind::Raw, &all_dates(true), Some(120)),
            ),
            (
                "capture time without XMP",
                hour_plan(FileKind::Raw, &without_xmp, None),
            ),
        ]
    }

    #[test]
    fn a_correction_is_given_only_for_a_sidecar() {
        let given = |plan: &WritePlan| match &plan.sidecar {
            SidecarChanges::Given(changes) => changes
                .iter()
                .map(|change| match &change.value {
                    Some(NewValue::Text(text)) => (change.property, text.clone()),
                    other => panic!("{other:?}"),
                })
                .collect::<Vec<_>>(),
            other => panic!("{other:?}"),
        };
        let expected = |dates: &[(&'static str, &str)]| {
            dates
                .iter()
                .map(|(property, text)| (*property, (*text).to_owned()))
                .collect::<Vec<_>>()
        };
        let [(_, moved), (_, zone), (_, without_xmp)] = raw_plans();
        assert_eq!(
            given(&moved),
            expected(&[
                ("photoshop:DateCreated", "2026-10-28T00:28:37.5+01:00"),
                ("exif:DateTimeOriginal", "2026-10-28T00:28:37.043+01:00"),
                ("exif:DateTimeDigitized", "2026-10-28T00:28:37.77-05:30"),
                ("xmp:CreateDate", "2026-10-28T00:28:37Z"),
            ])
        );
        assert_eq!(
            given(&zone),
            expected(&[
                ("photoshop:DateCreated", "2026-10-28T00:28:37.5+02:00"),
                ("exif:DateTimeOriginal", "2026-10-28T00:28:37.043+02:00"),
                ("exif:DateTimeDigitized", "2026-10-28T00:28:37.77+02:00"),
                ("xmp:CreateDate", "2026-10-28T00:28:37+02:00"),
            ])
        );
        assert_eq!(
            given(&without_xmp),
            expected(&[("exif:DateTimeOriginal", "2026-10-28T00:28:37.05")])
        );
        // A JPEG, with and without the ordinary plan for Date Created.
        let mut fields = all_dates(false);
        for _ in 0..2 {
            let plan = hour_plan(FileKind::Jpeg, &fields, None);
            assert!(!plan.args.is_empty());
            assert_eq!(plan.sidecar, SidecarChanges::NotForSidecar);
            fields.date_created = None;
        }
    }

    fn original() -> CaptureFields {
        CaptureFields {
            exif_original: Some(OLD.into()),
            ..Default::default()
        }
    }

    fn xmp(text: &str) -> XmpDate {
        XmpDate::Text(text.into())
    }

    fn decision(
        fields: &CaptureFields,
        shift_seconds: i64,
        zone_minutes: Option<i16>,
    ) -> CaptureDecision {
        let change = CaptureTimeChange {
            expected: OLD.into(),
            shift_seconds,
            zone_minutes,
        };
        let zone = zone_minutes.map(|minutes| (Zone::Offset(minutes), zone_text(minutes).unwrap()));
        decide(fields, &change, zone.as_ref())
    }

    fn written(
        decision: CaptureDecision,
        new_local: &str,
        expected: &[&str],
        date_change: DateCreatedChange,
        date: Option<&str>,
    ) {
        let CaptureDecision::Write {
            old,
            new,
            edits,
            date_created,
            date_to_set,
        } = decision
        else {
            panic!("expected a write, got {decision:?}");
        };
        assert_eq!(old, OLD);
        assert_eq!(new, new_local);
        assert_eq!(edits.iter().map(exiftool_arg).collect::<Vec<_>>(), expected);
        assert_eq!(date_created, date_change);
        assert_eq!(date_to_set.map(|date| date.to_xmp()).as_deref(), date);
    }

    #[test]
    fn exif_and_following_digitized_fields_move_to_the_corrected_xmp_time() {
        let fields = CaptureFields {
            exif_original: Some("2026:10:27 22:28:37".into()),
            ifd0_original: Some(String::new()),
            exif_digitized: Some("2026:10:27 22:28:37".into()),
            offset_digitized: Some("+01:00".into()),
            offset_original: Some(String::new()),
            xmp_original: xmp("2026:10:27 23:28:37.43+01:00"),
            xmp_digitized: xmp("2026:10:27 23:28:37.77-05:00"),
            xmp_create: xmp("2026:10:27 22:28:37.350"),
            ..Default::default()
        };
        written(
            decision(&fields, 3600, Some(120)),
            NEW,
            &[
                "-ExifIFD:DateTimeOriginal=2026:10:28 00:28:37",
                "-IFD0:DateTimeOriginal=2026:10:28 00:28:37",
                "-ExifIFD:OffsetTimeOriginal=+02:00",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37.43+02:00",
                "-ExifIFD:CreateDate=2026:10:28 00:28:37",
                "-ExifIFD:OffsetTimeDigitized=+02:00",
                "-XMP-exif:DateTimeDigitized=2026-10-28T00:28:37.77+02:00",
                "-XMP-xmp:CreateDate=2026-10-28T00:28:37.350",
            ],
            DateCreatedChange::NotPresent,
            None,
        );
    }

    #[test]
    fn only_full_matching_digitized_dates_follow_and_no_fields_are_created() {
        for digitized in [
            XmpDate::Malformed,
            xmp("2026:10:27"),
            xmp("2026:10:27 23:28"),
            xmp("2026:10:27 23:28:36"),
        ] {
            let fields = CaptureFields {
                exif_digitized: Some("2001:10:27 23:28:37".into()),
                offset_digitized: Some("-01:00".into()),
                xmp_digitized: digitized,
                xmp_create: xmp("2026:10:27 23:28:37.900Z"),
                ..original()
            };
            written(
                decision(&fields, 3600, None),
                NEW,
                &[
                    "-ExifIFD:DateTimeOriginal=2026:10:28 00:28:37",
                    "-XMP-xmp:CreateDate=2026-10-28T00:28:37.900Z",
                ],
                DateCreatedChange::NotPresent,
                None,
            );
        }
    }

    #[test]
    fn a_following_digitized_offset_can_change_by_itself() {
        let fields = CaptureFields {
            offset_original: Some("+02:00".into()),
            exif_digitized: Some(OLD.into()),
            offset_digitized: Some("+01:00".into()),
            ..original()
        };
        written(
            decision(&fields, 0, Some(120)),
            OLD,
            &["-ExifIFD:OffsetTimeDigitized=+02:00"],
            DateCreatedChange::NotPresent,
            None,
        );
        for offset_digitized in [
            None,
            Some(String::new()),
            Some(":".into()),
            Some(" : \0".into()),
            Some("+02:00".into()),
        ] {
            let fields = CaptureFields {
                offset_digitized,
                ..fields_with_same_digitized_time()
            };
            assert_eq!(
                decision(&fields, 0, Some(120)),
                CaptureDecision::Stop(CaptureTimeReport::Unchanged)
            );
        }
    }

    fn fields_with_same_digitized_time() -> CaptureFields {
        CaptureFields {
            offset_original: Some("+02:00".into()),
            exif_digitized: Some(OLD.into()),
            ..original()
        }
    }

    #[test]
    fn the_zone_goes_to_exif_only_when_supported() {
        for (version, expected) in [
            (None, "-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37+02:00"),
            (
                Some("0230"),
                "-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37+02:00",
            ),
            (
                Some("zzzz"),
                "-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37+02:00",
            ),
            (Some("0231"), "-ExifIFD:OffsetTimeOriginal=+02:00"),
            (Some("0232"), "-ExifIFD:OffsetTimeOriginal=+02:00"),
        ] {
            let fields = CaptureFields {
                exif_version: version.map(str::to_owned),
                ..original()
            };
            written(
                decision(&fields, 0, Some(120)),
                OLD,
                &[expected],
                DateCreatedChange::NotPresent,
                None,
            );
        }
        let fields = CaptureFields {
            exif_version: Some("0232".into()),
            xmp_original: xmp(OLD),
            ..Default::default()
        };
        written(
            decision(&fields, 0, Some(120)),
            OLD,
            &["-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37+02:00"],
            DateCreatedChange::NotPresent,
            None,
        );
    }

    #[test]
    fn raw_writes_only_to_xmp_and_inherits_exif_parts_independently() {
        for (fraction, offset, expected) in [
            (
                "023",
                "+01:00",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37.023+01:00",
            ),
            (
                "bad",
                "+01:00",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37+01:00",
            ),
            (
                "023",
                "bad",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37.023",
            ),
        ] {
            let fields = CaptureFields {
                raw: true,
                exif_digitized: Some(OLD.into()),
                subsec_original: Some(fraction.into()),
                offset_original: Some(offset.into()),
                ..original()
            };
            written(
                decision(&fields, 3600, None),
                NEW,
                &[expected],
                DateCreatedChange::NotPresent,
                None,
            );
        }
        let fields = CaptureFields {
            raw: true,
            subsec_original: Some("20".into()),
            offset_original: Some("+01:00".into()),
            ..original()
        };
        for zone in [None, Some(60)] {
            assert_eq!(
                decision(&fields, 0, zone),
                CaptureDecision::Stop(CaptureTimeReport::Unchanged)
            );
        }
        written(
            decision(&fields, 0, Some(120)),
            OLD,
            &["-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37.20+02:00"],
            DateCreatedChange::NotPresent,
            None,
        );
        let fields = CaptureFields {
            xmp_original: xmp("2026:10:27 23:28:37.71-02:00"),
            ..fields
        };
        assert_eq!(
            decision(&fields, 0, Some(-120)),
            CaptureDecision::Stop(CaptureTimeReport::Unchanged)
        );
        written(
            decision(&fields, 0, Some(60)),
            OLD,
            &["-XMP-exif:DateTimeOriginal=2026-10-27T23:28:37.71+01:00"],
            DateCreatedChange::NotPresent,
            None,
        );
        written(
            decision(&fields, 3600, None),
            NEW,
            &["-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37.71-02:00"],
            DateCreatedChange::NotPresent,
            None,
        );
    }

    #[test]
    fn a_readable_xmp_time_and_exif_fill_each_others_unreadable_dates() {
        let fields = CaptureFields {
            xmp_original: xmp("2026:10:27"),
            offset_original: Some("+01:00".into()),
            subsec_original: Some("35".into()),
            ..original()
        };
        written(
            decision(&fields, 3600, None),
            NEW,
            &[
                "-ExifIFD:DateTimeOriginal=2026:10:28 00:28:37",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37.35+01:00",
            ],
            DateCreatedChange::NotPresent,
            None,
        );
        let fields = CaptureFields {
            exif_original: Some(String::new()),
            xmp_original: xmp(OLD),
            ..fields
        };
        written(
            decision(&fields, 3600, None),
            NEW,
            &[
                "-ExifIFD:DateTimeOriginal=2026:10:28 00:28:37",
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37",
            ],
            DateCreatedChange::NotPresent,
            None,
        );
    }

    #[test]
    fn xmp_utc_spelling_survives_and_missing_seconds_equal_zero_for_capture_time() {
        let fields = CaptureFields {
            xmp_original: xmp("2026:10:27 23:28:37Z"),
            xmp_digitized: xmp("2026:10:27 23:28:37Z"),
            xmp_create: xmp("2026:10:27 23:28:37Z"),
            date_created: Some(IptcDate::parse_exiftool("2026:10:27 23:28:37Z").unwrap()),
            ..Default::default()
        };
        assert_eq!(
            decision(&fields, 0, Some(0)),
            CaptureDecision::Stop(CaptureTimeReport::Unchanged)
        );
        written(
            decision(&fields, 3600, Some(0)),
            NEW,
            &[
                "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37Z",
                "-XMP-exif:DateTimeDigitized=2026-10-28T00:28:37Z",
                "-XMP-xmp:CreateDate=2026-10-28T00:28:37Z",
            ],
            DateCreatedChange::Moved,
            Some("2026-10-28T00:28:37Z"),
        );
        let fields = CaptureFields {
            xmp_original: xmp("2026:10:27 23:28Z"),
            exif_original: Some("2026:10:27 23:28".into()),
            offset_original: Some("+00:00".into()),
            ..Default::default()
        };
        let change = CaptureTimeChange {
            expected: "2026:10:27 23:28:00".into(),
            shift_seconds: 0,
            zone_minutes: Some(0),
        };
        assert_eq!(
            decide(&fields, &change, Some(&(Zone::Offset(0), "+00:00".into()))),
            CaptureDecision::Stop(CaptureTimeReport::Unchanged)
        );
    }

    #[test]
    fn date_created_follows_only_a_matching_full_time_without_a_conflict() {
        for (text, conflict, zone, report, date) in [
            (
                OLD,
                false,
                None,
                DateCreatedChange::Moved,
                Some("2026-10-27T22:28:37"),
            ),
            (
                OLD,
                false,
                Some(120),
                DateCreatedChange::Moved,
                Some("2026-10-27T22:28:37+02:00"),
            ),
            (
                "2026:10:27 23:28:37.9+01:00",
                false,
                None,
                DateCreatedChange::Moved,
                Some("2026-10-27T22:28:37.9+01:00"),
            ),
            (OLD, true, None, DateCreatedChange::Left, None),
            (
                "2026:10:27 23:28",
                false,
                None,
                DateCreatedChange::Left,
                None,
            ),
            ("2026:10:27", false, None, DateCreatedChange::Left, None),
            (
                "2026:10:27 23:28:36",
                false,
                None,
                DateCreatedChange::Left,
                None,
            ),
        ] {
            let fields = CaptureFields {
                date_created: Some(IptcDate::parse_exiftool(text).unwrap()),
                date_created_conflict: conflict,
                offset_original: Some("+02:00".into()),
                ..original()
            };
            written(
                decision(&fields, -3600, zone),
                "2026:10:27 22:28:37",
                &["-ExifIFD:DateTimeOriginal=2026:10:27 22:28:37"],
                report,
                date,
            );
        }
        let fields = CaptureFields {
            date_created: Some(IptcDate::parse_exiftool("2026:10:27 23:28:37+02:00").unwrap()),
            offset_original: Some("+01:00".into()),
            ..original()
        };
        written(
            decision(&fields, 0, Some(120)),
            OLD,
            &["-ExifIFD:OffsetTimeOriginal=+02:00"],
            DateCreatedChange::Moved,
            None,
        );
    }

    #[test]
    fn refusals_are_ordered_and_invalid_exif_ifd_does_not_fall_back() {
        let fields = CaptureFields {
            xmp_original: XmpDate::Malformed,
            ..original()
        };
        assert_eq!(decision(&fields, 3600, None), CaptureDecision::Malformed);
        assert_eq!(
            decision(&fields, i64::MAX, None),
            CaptureDecision::Stop(CaptureTimeReport::OutOfRange)
        );
        assert_eq!(
            decision(&fields, 0, None),
            CaptureDecision::Stop(CaptureTimeReport::Unchanged)
        );
        let change = CaptureTimeChange {
            expected: "2026-10-27T23:28:37".into(),
            shift_seconds: 3600,
            zone_minutes: None,
        };
        assert_eq!(
            decide(&fields, &change, None),
            CaptureDecision::Stop(CaptureTimeReport::Changed { found: OLD.into() })
        );
        for fields in [
            CaptureFields::default(),
            CaptureFields {
                exif_original: Some("2026:13:27 23:28:37".into()),
                ifd0_original: Some(OLD.into()),
                ..Default::default()
            },
        ] {
            assert_eq!(
                decision(&fields, 3600, None),
                CaptureDecision::Stop(CaptureTimeReport::NoCaptureTime)
            );
        }
        for original in [
            None,
            Some("0000:00:00 00:00:00".into()),
            Some(String::new()),
        ] {
            let fields = CaptureFields {
                exif_original: original,
                ifd0_original: Some(OLD.into()),
                ..Default::default()
            };
            assert!(matches!(
                decision(&fields, 3600, None),
                CaptureDecision::Write { .. }
            ));
        }
    }

    fn object(value: Json) -> Map<String, Json> {
        value.as_object().unwrap().clone()
    }

    fn read(kind: FileKind, origin: Option<Origin>, notices: Vec<Notice>) -> MetadataRead {
        let mut metadata = Metadata::new();
        let date = IptcDate::parse_exiftool(OLD).unwrap();
        if let Some(origin) = origin {
            metadata
                .insert_read(DATE_CREATED, Value::Date(date.clone()), origin)
                .unwrap();
        }
        MetadataRead {
            reconciled: Reconciled {
                metadata,
                notices,
                suggested_date_created: Some(date),
            },
            file_notices: Vec::new(),
            state: write_plan::FileState {
                kind,
                iim_present: false,
                iim_charset: CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: IimDigest::Missing,
                exif_present: Default::default(),
                xmp_present: Default::default(),
            },
        }
    }

    #[test]
    fn exact_json_keys_supply_exif_and_only_primary_xmp() {
        let file = object(serde_json::json!({
            "ExifIFD:DateTimeOriginal": format!(" \0{OLD}\0 "),
            "ExifIFD:CreateDate": " \0 ",
            "SubIFD:DateTimeOriginal": NEW,
            "XMP-exif:DateTimeOriginal": NEW,
        }));
        let sidecar = object(serde_json::json!({
            "XMP-exif:DateTimeOriginal": format!(" \0{OLD}\0 "),
            "XMP-exif:DateTimeDigitized": [OLD],
            "XMP-xmp:CreateDate": OLD,
            "XMP-xmp:CreateDateNote": "qualified",
        }));
        let read = read(FileKind::Raw, Some(Origin::XmpEmbedded), vec![]);
        let fields = capture_fields(
            FileKind::Raw,
            &file,
            Some(&sidecar),
            &read,
            Fallback::default(),
        );
        assert_eq!(fields.exif_original.as_deref(), Some(OLD));
        assert_eq!(fields.exif_digitized.as_deref(), Some(""));
        assert_eq!(fields.ifd0_original, None);
        assert_eq!(fields.xmp_original, xmp(OLD));
        assert_eq!(fields.xmp_digitized, XmpDate::Malformed);
        assert_eq!(fields.xmp_create, XmpDate::Malformed);
        let fields = capture_fields(FileKind::Raw, &file, None, &read, Fallback::default());
        assert_eq!(fields.xmp_original, XmpDate::Missing);
        written(
            decision(&fields, 3600, None),
            NEW,
            &["-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37"],
            DateCreatedChange::Moved,
            Some("2026-10-28T00:28:37"),
        );
    }

    #[test]
    fn xmp_qualifiers_and_lists_are_detected_in_the_capture_fields() {
        let read = read(FileKind::Jpeg, None, vec![]);
        type CaptureDate = fn(CaptureFields) -> XmpDate;
        let capture_dates: [(&str, CaptureDate); 3] = [
            ("XMP-exif:DateTimeOriginal", |fields| fields.xmp_original),
            ("XMP-exif:DateTimeDigitized", |fields| fields.xmp_digitized),
            ("XMP-xmp:CreateDate", |fields| fields.xmp_create),
        ];
        for (tag, field) in capture_dates {
            let classify = |file: &Map<String, Json>| {
                field(capture_fields(
                    FileKind::Jpeg,
                    file,
                    None,
                    &read,
                    Fallback::default(),
                ))
            };
            for suffix in ["Note", "_x"] {
                let mut file = Map::new();
                file.insert(
                    format!("{tag}{suffix}"),
                    Json::String("qualification".into()),
                );
                assert_eq!(classify(&file), XmpDate::Malformed);
                file.insert(tag.into(), Json::String(OLD.into()));
                assert_eq!(classify(&file), XmpDate::Malformed);
            }
            let mut file = Map::new();
            file.insert(format!("{tag}-en-US"), Json::String("translation".into()));
            assert_eq!(classify(&file), XmpDate::Missing);
            file.insert(tag.into(), Json::String(OLD.into()));
            assert_eq!(classify(&file), xmp(OLD));
            file.insert(tag.into(), serde_json::json!([OLD]));
            assert_eq!(classify(&file), XmpDate::Malformed);
        }
    }

    #[test]
    fn protected_date_created_is_left_even_with_a_secondary_value() {
        for (kind, origin) in [
            (FileKind::Jpeg, Some(Origin::Iim)),
            (FileKind::Raw, Some(Origin::XmpEmbedded)),
            (FileKind::Raw, None),
        ] {
            for (tag, malformed, with_value) in [
                (XMP_DATE_CREATED, serde_json::json!([OLD]), false),
                (XMP_DATE_CREATED, serde_json::json!("unreadable"), false),
                (XMP_DATE_CREATED, serde_json::json!(OLD), false),
                (
                    "XMP-photoshop:DateCreatedNote",
                    serde_json::json!("qualification"),
                    true,
                ),
                (
                    "XMP-photoshop:DateCreatedNote",
                    serde_json::json!("qualification"),
                    false,
                ),
                (
                    "XMP-photoshop:DateCreated_x",
                    serde_json::json!("qualification"),
                    true,
                ),
                (
                    "XMP-photoshop:DateCreated_x",
                    serde_json::json!("qualification"),
                    false,
                ),
            ] {
                let mut file = object(serde_json::json!({"ExifIFD:DateTimeOriginal": OLD}));
                let mut sidecar = Map::new();
                let (primary, primary_origin, target) = if kind == FileKind::Raw {
                    (
                        &mut sidecar,
                        Origin::XmpSidecar,
                        "-XMP-exif:DateTimeOriginal=2026-10-28T00:28:37",
                    )
                } else {
                    (
                        &mut file,
                        Origin::XmpEmbedded,
                        "-ExifIFD:DateTimeOriginal=2026:10:28 00:28:37",
                    )
                };
                let notices = match malformed.as_str() {
                    Some("unreadable") => vec![Notice::Unreadable {
                        property: DATE_CREATED.into(),
                        origin: primary_origin,
                        text: "unreadable".into(),
                    }],
                    Some(OLD) => vec![Notice::Refused {
                        property: DATE_CREATED.into(),
                        origin: primary_origin,
                        error: crate::value::ValueError::Empty(DATE_CREATED.into()),
                    }],
                    _ => vec![],
                };
                if with_value {
                    primary.insert(XMP_DATE_CREATED.into(), Json::String(OLD.into()));
                }
                primary.insert(tag.into(), malformed);
                let fields = capture_fields(
                    kind,
                    &file,
                    Some(&sidecar),
                    &read(kind, origin, notices),
                    Fallback::default(),
                );
                written(
                    decision(&fields, 3600, None),
                    NEW,
                    &[target],
                    DateCreatedChange::Left,
                    None,
                );
            }
        }
    }
}
