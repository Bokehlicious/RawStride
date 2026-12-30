//! The write plan: which ExifTool arguments bring a file in line with an edited [`Metadata`] (ADR
//! 0007 §5.2, §5.4, §5.5, §6.3, §6.5, §7, §8).
//!
//! [`plan`] turns the changed properties ([`Metadata::changes`]) into ExifTool tag arguments
//! (`-TAG=value`). Nothing here runs ExifTool or touches a file; applying the plan safely (§9) is
//! I8, so the plan holds no file name and no options such as `-o` or `-P`.
//! - **XMP** (§8): every changed property by its `et_xmp`. A Lang Alt writes only `x-default` (Q7),
//!   named as `-<et_xmp>-x-default=` so the other languages are kept; a list is written as a whole;
//!   a structure in ExifTool's structure syntax. Clearing removes the
//!   property, for a Lang Alt every language (`-<et_xmp>=` does that in ExifTool 13.59, checked in
//!   `tests/write_plan.rs`). An existing `xmp:RatingPercent` follows a rating change and an
//!   existing flat `lr:hierarchicalSubject` follows the keywords (§6.3 Q16, §8 Q15), with the
//!   entries that only it has after them (Q24).
//! - **Empty entries** of a list of texts are not written, since ExifTool takes `-TAG=` and one
//!   space as "remove what was given before" (Q24). A list with nothing else is cleared.
//! - **IIM** (§5.2–§5.5; JPEG, TIFF and DNG, never a manufacturer RAW): written when the file has
//!   IIM, or when the setting "create IIM" is on. Values are the predicted IIM values
//!   ([`iim::predict`]), cut to the byte limit; always UTF-8 with 1:90. Existing IIM in another
//!   encoding is converted on the first write. The checksum is written when IIM and XMP both exist
//!   after the write, and when the plan writes IIM to a file with a stored checksum even if no XMP
//!   is left (so the stored one never goes out of date, §12), unless an unresolved (`Open`)
//!   conflict remains (Q1). Every write also brings
//!   both forms in line (§5.1, §12): unchanged properties whose IIM value won (rule `Iim`) or that
//!   only IIM held are written to XMP, and those whose XMP value won (rule `Xmp`) to IIM, so the
//!   new checksum never hands a property back to a stale form. A list with qualifiers
//!   ([`Metadata::has_qualifiers`], §8) is never written to XMP by this pass, and no new checksum
//!   is written then ([`WriteNotice::DigestNotWritten`], as for Q1); a changed one is put back to
//!   its read value by `edit.rs` before the plan is made, so it is never a change here.
//! - **Exif** (§6.3, §6.5, §6.6; JPEG, TIFF and DNG): only the "both ways" fields that already
//!   exist are updated or removed, never created. ImageEditor gets the name of Contributor's content
//!   editor, and is removed when there is none; it is never written to Artist. Only
//!   `capture_time.rs` writes DateTimeOriginal, ExifIFD CreateDate, OffsetTimeOriginal and
//!   OffsetTimeDigitized. Sub-seconds, ImageUniqueID and the file's Exif GPS tags are never written.
//!   A position edit writes `exif:GPS*` in XMP. Rating and
//!   RatingPercent follow a rating change when they exist, and are removed for a reject (§6.3 Q16).
//! - **Line breaks** (`-stay_open` takes one argument per line): when a value holds one, the plan
//!   asks for ExifTool's `-ec` option and writes a line feed as `\n`, a carriage return as `\r` and
//!   `\` as `\\` in every argument.
//! - **The sidecar's changes** ([`WritePlan::sidecar`], ADR 0032 H2): for a manufacturer RAW the
//!   plan also holds what its XMP arguments write as values, not escaped. Every XMP argument is
//!   made by `WritePlan::write_xmp`, which adds the value of the same change.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt;

use crate::date::IptcDate;
use crate::iim::{self, CodedCharset};
use crate::iim_read::iim_format;
use crate::properties::{self, PropertyDef, ValueKind};
use crate::reconcile::{self, FileKind, IimDigest};
use crate::sidecar_changes::SidecarChanges;
use crate::sidecar_entries::ListOrigin;
use crate::value::{ConflictRule, LangAlt, Metadata, Origin, PositionChange, StructValue, Value};

/// The language of the Lang Alt entry ExifTool names without a language suffix.
pub(crate) const X_DEFAULT: &str = "x-default";
/// Description: synced with Exif ImageDescription.
const DESCRIPTION: &str = "dc:description";
/// Copyright Notice: synced with Exif Copyright.
const COPYRIGHT: &str = "dc:rights";
/// Creator: the first creator is synced with Exif Artist and Photographer (§6.5).
const CREATOR: &str = "dc:creator";
/// Contributor: the name of its content editor is synced with Exif ImageEditor (§6.6).
const CONTRIBUTOR: &str = "Iptc4xmpExt:Contributor";
/// Keywords: an existing flat `lr:hierarchicalSubject` follows them (§8, Q15).
pub(crate) const KEYWORDS: &str = "dc:subject";
/// Rating: its existing percentages and Exif Rating follow it (§6.3, Q16).
const RATING: &str = "xmp:Rating";
/// `lr:hierarchicalSubject` by its ExifTool name; not in the property table (§8, Q15).
const HIERARCHICAL_SUBJECT: &str = "XMP-lr:HierarchicalSubject";
/// `xmp:RatingPercent` by its ExifTool name; not in the property table (§6.3, Q16).
const XMP_RATING_PERCENT: &str = "XMP-xmp:RatingPercent";
/// `tiff:Orientation` by its ExifTool name; not in the property table (ADR 0024 §2.2).
pub(crate) const XMP_ORIENTATION: &str = "XMP-tiff:Orientation";
/// Exif Rating (0x4746).
const EXIF_RATING: &str = "IFD0:Rating";
/// Exif RatingPercent (0x4749).
const EXIF_RATING_PERCENT: &str = "IFD0:RatingPercent";
/// The ExifTool option that turns C-style escapes in values into characters.
const ESCAPE_C: &str = "-ec";
/// Declares the IIM as UTF-8 (1:90 `ESC % G`, MWG text encodings).
const IIM_UTF8: &str = "-IPTC:CodedCharacterSet=UTF8";
/// Writes a new IIM checksum computed over the IIM block after the write.
const NEW_DIGEST: &str = "-IPTCDigest=new";

/// Which Exif fields the plan may update exist in the file (§6.3: only these are written).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExifPresent {
    /// `IFD0:ImageDescription`.
    pub image_description: bool,
    /// `IFD0:Copyright`.
    pub copyright: bool,
    /// `IFD0:Artist`.
    pub artist: bool,
    /// `ExifIFD:Photographer` (Exif 3.0).
    pub photographer: bool,
    /// `ExifIFD:ImageEditor` (Exif 3.0).
    pub image_editor: bool,
    /// `IFD0:Rating` (0x4746).
    pub rating: bool,
    /// `IFD0:RatingPercent` (0x4749).
    pub rating_percent: bool,
}

/// Which XMP properties outside the property table, that follow a change when they exist, the
/// primary XMP has (§6.3 Q16, §8 Q15). Neither is ever shown or read as a value.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct XmpPresent {
    /// `xmp:RatingPercent` (ExifTool `XMP-xmp:RatingPercent`).
    pub rating_percent: bool,
    /// `lr:hierarchicalSubject` (ExifTool `XMP-lr:HierarchicalSubject`) with at least one entry,
    /// no entry holding `|` and no qualifier.
    pub flat_hierarchical_subject: bool,
    /// The entries of that flat list that are not among the file's keywords, in the file's order,
    /// each once and none empty. They stay when the keywords are written (§8, Q24).
    pub own_hierarchical_entries: Vec<String>,
}

/// What the plan needs to know about the file as it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileState {
    pub kind: FileKind,
    /// The file has an IIM block.
    pub iim_present: bool,
    /// The encoding the file's 1:90 declares (`Absent` without one).
    pub iim_charset: CodedCharset,
    /// The values read from the file's IIM (T80), as text.
    pub iim_values: Vec<(String, Value)>,
    /// The IIM checksum as read.
    pub digest: IimDigest,
    pub exif_present: ExifPresent,
    /// What the primary XMP has outside the property table (the sidecar's for a manufacturer RAW).
    pub xmp_present: XmpPresent,
}

/// The settings that change what is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WriteSettings {
    /// "Skapa IPTC-IIM för kompatibilitet med äldre system" (§5.2): create IIM in a file without
    /// one. Off by default.
    pub create_iim: bool,
}

/// The ExifTool arguments of one write.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WritePlan {
    /// ExifTool options: only `-ec`, when a value holds a line break.
    pub options: Vec<String>,
    /// ExifTool tag arguments (`-TAG=value`), in the order they are given.
    pub args: Vec<String>,
    pub notices: Vec<WriteNotice>,
    /// What the arguments change in a sidecar, as values.
    pub sidecar: SidecarChanges,
}

/// One thing that a plan writes in XMP. ExifTool's arguments and the sidecar's values are both made
/// from it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum XmpWrite<'a> {
    /// A property of the table with its ExifTool name; `None` removes it.
    Property {
        def: &'static PropertyDef,
        et_xmp: &'static str,
        value: Option<&'a Value>,
        /// For a structure or a list of them: the sidecar's own, and where the entries come from.
        /// ExifTool's arguments do not use it.
        origin: Option<&'a ListOrigin>,
    },
    /// The flat `lr:hierarchicalSubject`, which gets the keywords and keeps its own entries.
    HierarchicalSubject(Option<&'a Value>),
    /// `xmp:RatingPercent`.
    RatingPercent(Option<u8>),
    /// The four `exif:GPS…`.
    Position(&'a PositionChange),
    /// `tiff:Orientation`.
    Orientation(u16),
    CaptureTime(CaptureTimeProperty, &'a IptcDate),
}

/// The XMP dates that follow a corrected capture time. They are not in the property table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaptureTimeProperty {
    Original,
    Digitized,
    Created,
}

impl CaptureTimeProperty {
    /// Its name as the property table would write it.
    pub(crate) fn property(self) -> &'static str {
        match self {
            Self::Original => "exif:DateTimeOriginal",
            Self::Digitized => "exif:DateTimeDigitized",
            Self::Created => "xmp:CreateDate",
        }
    }

    /// Its ExifTool name.
    fn et_xmp(self) -> &'static str {
        match self {
            Self::Original => "XMP-exif:DateTimeOriginal",
            Self::Digitized => "XMP-exif:DateTimeDigitized",
            Self::Created => "XMP-xmp:CreateDate",
        }
    }
}

impl WritePlan {
    /// A plan without changes, for a file whose metadata is in a sidecar or not.
    pub(crate) fn new(in_sidecar: bool) -> Self {
        Self {
            sidecar: SidecarChanges::new(in_sidecar),
            ..Self::default()
        }
    }

    /// Adds ExifTool's arguments for the write and, for a sidecar, its values. Every XMP argument
    /// is made here.
    pub(crate) fn write_xmp(&mut self, write: &XmpWrite<'_>) {
        self.sidecar.add(write);
        let args = &mut self.args;
        match *write {
            XmpWrite::Property {
                def, et_xmp, value, ..
            } => {
                property_args(et_xmp, def.kind, value, args);
            }
            XmpWrite::HierarchicalSubject(value) => {
                property_args(HIERARCHICAL_SUBJECT, ValueKind::Text, value, args);
            }
            XmpWrite::RatingPercent(percent) => {
                let percent = percent.map_or_else(String::new, |percent| percent.to_string());
                args.push(format!("-{XMP_RATING_PERCENT}={percent}"));
            }
            XmpWrite::Position(change) => position_args(change, args),
            XmpWrite::Orientation(orientation) => {
                args.push(format!("-{XMP_ORIENTATION}#={orientation}"));
            }
            XmpWrite::CaptureTime(time, date) => {
                args.push(format!("-{}={}", time.et_xmp(), date.to_xmp()));
            }
        }
    }

    /// Writes a property of the table, or removes it, and with the keywords a flat list of
    /// hierarchical keywords: the same value and after it the list's own entries.
    fn write_property(
        &mut self,
        def: &'static PropertyDef,
        value: Option<&Value>,
        origin: Option<&ListOrigin>,
        xmp_present: &XmpPresent,
    ) {
        let Some(et_xmp) = def.et_xmp else {
            return;
        };
        self.write_xmp(&XmpWrite::Property {
            def,
            et_xmp,
            value,
            origin,
        });
        if def.xmp_id != KEYWORDS || !xmp_present.flat_hierarchical_subject {
            return;
        }
        let mut entries = match value {
            Some(Value::List(keywords)) => keywords.clone(),
            _ => Vec::new(),
        };
        for own in &xmp_present.own_hierarchical_entries {
            if !entries.contains(own) {
                entries.push(own.clone());
            }
        }
        let entries = (!entries.is_empty()).then_some(Value::List(entries));
        self.write_xmp(&XmpWrite::HierarchicalSubject(entries.as_ref()));
    }
}

/// The value as it is written: a list of texts without its empty entries (Q24), `None` when it has
/// no other. An entry of only spaces is empty too: ExifTool drops the first of them, so it would be
/// one space at a later write.
fn without_empty_entries(value: &Value) -> Option<Cow<'_, Value>> {
    let Value::List(items) = value else {
        return Some(Cow::Borrowed(value));
    };
    let kept: Vec<String> = items
        .iter()
        .filter(|item| !iim::is_blank(item))
        .cloned()
        .collect();
    if kept.is_empty() {
        None
    } else if kept.len() == items.len() {
        Some(Cow::Borrowed(value))
    } else {
        Some(Cow::Owned(Value::List(kept)))
    }
}

/// Something the user is told about a write.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteNotice {
    /// The IIM value of the property was cut to its byte limit (§5.2); XMP keeps it in full.
    Truncated { property: String },
    /// Existing IIM in another encoding was written again as UTF-8 (§5.4). Once per plan.
    IimConvertedToUtf8,
    /// The property has an unresolved conflict the user did not decide; neither form is written
    /// (Q1).
    ConflictKept { property: String },
    /// No checksum is written, because an unresolved conflict remains (Q1), or because a list
    /// with qualifiers could not be brought in line (§8).
    DigestNotWritten,
    /// A change to a list whose items have qualifiers was left out of the write (§8). Made by
    /// `edit.rs`, which puts the list back before the plan is made; the plan does not make it.
    QualifiersKept { property: String },
}

/// Why a plan cannot be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlanError {
    /// A deprecated IIM property was changed (§5.5: never edited); holds its XMP id.
    NotEditable(String),
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::NotEditable(property) => {
                write!(
                    f,
                    "{property} is a deprecated IIM property and cannot be edited"
                )
            }
        }
    }
}

impl std::error::Error for PlanError {}

/// The plan that writes the changes of `metadata` to a file in `state` (see the module comment).
///
/// Without changes the plan is empty. A changed deprecated IIM property (Urgency, Category,
/// Supplemental Categories) is [`PlanError::NotEditable`].
///
/// A list with qualifiers (§8) must not be among the changes: callers put a changed one back to
/// its read value first ([`Metadata::restore`]), as `edit.rs` does.
pub fn plan(
    metadata: &Metadata,
    state: &FileState,
    settings: WriteSettings,
) -> Result<WritePlan, PlanError> {
    let changes: Vec<(&'static PropertyDef, Option<Cow<'_, Value>>)> = metadata
        .changes()
        .filter_map(|(xmp_id, value)| {
            let def = properties::property(xmp_id)?;
            Some((def, value.and_then(without_empty_entries)))
        })
        .collect();
    if let Some((def, _)) = changes
        .iter()
        .find(|(def, _)| properties::is_deprecated_iim(def.xmp_id))
    {
        return Err(PlanError::NotEditable(def.xmp_id.to_string()));
    }
    let mut out = WritePlan::new(state.kind == FileKind::Raw);
    let position_change = metadata.position_change();
    if changes.is_empty() && position_change.is_none() {
        return Ok(out);
    }
    let changed: BTreeSet<&str> = changes.iter().map(|(def, _)| def.xmp_id).collect();

    // Q1: an unresolved conflict the user did not decide keeps both forms as they are.
    let mut kept: Vec<&str> = Vec::new();
    for conflict in metadata.conflicts() {
        let property = conflict.property.as_str();
        if conflict.rule == ConflictRule::Open
            && !changed.contains(property)
            && !kept.contains(&property)
        {
            kept.push(property);
        }
    }
    out.notices
        .extend(kept.iter().map(|property| WriteNotice::ConflictKept {
            property: (*property).to_string(),
        }));

    // XMP (§8).
    let mut writes_xmp_value = matches!(position_change, Some(PositionChange::Set(_)));
    if let Some(change) = position_change {
        out.write_xmp(&XmpWrite::Position(change));
    }
    for (def, value) in &changes {
        writes_xmp_value |= def.et_xmp.is_some() && value.is_some();
        let origin =
            matches!(def.kind, ValueKind::Struct(_)).then(|| metadata.planned_origin(def.xmp_id));
        out.write_property(def, value.as_deref(), origin.as_ref(), &state.xmp_present);
    }

    // The rating's percentages and Exif Rating (§6.3 Q16): only those that exist are written.
    let rating = changes
        .iter()
        .find(|(def, _)| def.xmp_id == RATING)
        .map(|(_, value)| rating_values(value.as_deref()));
    if let Some(rating) = rating
        && state.xmp_present.rating_percent
    {
        out.write_xmp(&XmpWrite::RatingPercent(rating.map(|(_, percent)| percent)));
    }

    // Bring both forms in line (§5.1, §12): the unchanged properties whose XMP and IIM differ.
    let in_line = if state.kind != FileKind::Raw && state.iim_present {
        bring_in_line(metadata, &changed)
    } else {
        InLine::default()
    };
    for (def, value) in &in_line.to_xmp {
        writes_xmp_value |= def.et_xmp.is_some();
        out.write_property(def, Some(value), None, &state.xmp_present);
    }

    if state.kind != FileKind::Raw {
        // IIM (§5.2–§5.5).
        let mut iim = IimArgs::default();
        for (def, value) in &changes {
            match value {
                Some(value) => iim.set(def, value),
                // Clearing a dataset of a file without IIM would only create an empty block.
                None if state.iim_present => iim.clear(def),
                None => {}
            }
        }
        for (def, value) in &in_line.to_iim {
            iim.set(def, value);
        }
        let has_sets = iim.sets > 0;
        let converts = state.iim_present
            && state.iim_charset != CodedCharset::Utf8
            && state
                .iim_values
                .iter()
                .any(|(_, value)| !value_is_ascii(value));
        if converts {
            // §5.4: every unchanged value is written again as UTF-8. This includes the IIM side of
            // an undecided conflict: its text is written again as it was read, only re-encoded,
            // so the conflict is not decided (otherwise the old bytes would be read as UTF-8).
            for (xmp_id, value) in &state.iim_values {
                // A value just written from XMP is not written again with its old IIM text.
                if changed.contains(xmp_id.as_str())
                    || in_line.to_iim.iter().any(|(def, _)| def.xmp_id == xmp_id)
                {
                    continue;
                }
                if let Some(def) = properties::property(xmp_id) {
                    iim.set(def, value);
                }
            }
        }
        let writes_iim =
            (state.iim_present || (settings.create_iim && has_sets)) && !iim.args.is_empty();
        if writes_iim {
            out.args.push(IIM_UTF8.to_string());
            out.args.append(&mut iim.args);
            out.notices.append(&mut iim.notices);
            if converts {
                out.notices.push(WriteNotice::IimConvertedToUtf8);
            }
        }

        // The checksum (§5.2, §12, Q1): written when IIM and XMP both exist after the write, and
        // also when the plan writes IIM to a file with a stored checksum (`Matches` or `Differs`)
        // even if no XMP is left, so the stored checksum is never left out of date (T93). An
        // `Open` conflict only exists without a stored checksum, so the second case never meets
        // one.
        let iim_after = state.iim_present || writes_iim;
        let xmp_after = writes_xmp_value || has_xmp(metadata);
        let has_stored_digest = matches!(state.digest, IimDigest::Matches | IimDigest::Differs);
        if (iim_after && xmp_after) || (writes_iim && has_stored_digest) {
            if kept.is_empty() && in_line.held.is_empty() {
                out.args.push(NEW_DIGEST.to_string());
            } else {
                out.notices.push(WriteNotice::DigestNotWritten);
            }
        }

        // Exif (§6.3, §6.5).
        for (def, value) in &changes {
            exif_args(
                def.xmp_id,
                value.as_deref(),
                state.exif_present,
                &mut out.args,
            );
        }
        if let Some(rating) = rating {
            let (stars, percent) = rating.map_or_else(
                || (String::new(), String::new()),
                |(stars, percent)| (stars.to_string(), percent.to_string()),
            );
            if state.exif_present.rating {
                out.args.push(format!("-{EXIF_RATING}={stars}"));
            }
            if state.exif_present.rating_percent {
                out.args.push(format!("-{EXIF_RATING_PERCENT}={percent}"));
            }
        }
    }

    if out.args.iter().any(|arg| arg.contains(['\n', '\r'])) {
        out.options.push(ESCAPE_C.to_string());
        out.args = out.args.iter().map(|arg| escape_c(arg)).collect();
    }
    Ok(out)
}

/// Writes the position's four XMP tags.
fn position_args(change: &PositionChange, args: &mut Vec<String>) {
    let (latitude, longitude, altitude) = match change {
        PositionChange::Set(position) => (
            position.latitude.as_str(),
            position.longitude.as_str(),
            position.altitude_parts(),
        ),
        PositionChange::Remove => ("", "", None),
    };
    args.push(format!("-XMP-exif:GPSLatitude={latitude}"));
    args.push(format!("-XMP-exif:GPSLongitude={longitude}"));
    if let Some((amount, reference)) = altitude {
        args.push(format!("-XMP-exif:GPSAltitude={amount}"));
        // ExifTool's print conversion silently turns the numeric reference 1 into 0.
        args.push(format!("-XMP-exif:GPSAltitudeRef#={reference}"));
    } else {
        args.push("-XMP-exif:GPSAltitude=".to_string());
        args.push("-XMP-exif:GPSAltitudeRef=".to_string());
    }
}

/// The XMP arguments for a property's new value, or for removing it.
fn property_args(et_xmp: &str, kind: ValueKind, value: Option<&Value>, args: &mut Vec<String>) {
    match value {
        Some(value) => xmp_args(et_xmp, kind, value, args),
        None => args.push(format!("-{et_xmp}=")),
    }
}

/// The XMP arguments for a new value of a property.
///
/// A property of the kind `ValueKind::Uri` is written with `#=` (T128, point 9), a single value
/// and each entry of a list: the reader asks for values without ExifTool's print conversion
/// (`-n`), so they are written without it too. ExifTool otherwise expects the label of a PLUS
/// code ("Unlimited Model Releases") and refuses the code; `#=` turns off only the print
/// conversion, so ExifTool still adds the PLUS prefix once. Clearing (`-<tag>=`) is unchanged.
/// Location structures (Location Created and Location Shown) also use `#=`: with `=`,
/// ExifTool 13.68 silently writes the numeric GPS altitude reference 1 as 0.
fn xmp_args(et_xmp: &str, kind: ValueKind, value: &Value, args: &mut Vec<String>) {
    let assign = if matches!(kind, ValueKind::Uri | ValueKind::Struct("Location")) {
        "#="
    } else {
        "="
    };
    match value {
        Value::Text(text) | Value::Number(text) => args.push(format!("-{et_xmp}{assign}{text}")),
        Value::Date(date) => args.push(format!("-{et_xmp}={}", date.to_xmp())),
        Value::LangAlt(lang_alt) => {
            // Q7: only `x-default`. The language must be named: ExifTool 13.59 replaces the whole
            // Lang Alt for `-<et_xmp>=<text>`, but `-<et_xmp>-x-default=<text>` keeps the other
            // languages and inserts `x-default` first when it is missing (owner's decision during
            // T83). Without `x-default` (not made by `Metadata::set`), the shown entry.
            match default_entry(lang_alt) {
                Some((None, text)) => args.push(format!("-{et_xmp}-{X_DEFAULT}={text}")),
                Some((Some(language), text)) => args.push(format!("-{et_xmp}-{language}={text}")),
                None => {}
            }
        }
        Value::List(items) => {
            args.push(format!("-{et_xmp}="));
            args.extend(items.iter().map(|item| format!("-{et_xmp}{assign}{item}")));
        }
        Value::Struct(fields) => {
            if let ValueKind::Struct(name) = kind {
                args.push(format!("-{et_xmp}{assign}{}", struct_text(name, fields)));
            }
        }
        Value::StructList(list) => {
            if let ValueKind::Struct(name) = kind {
                let items: Vec<String> = list
                    .iter()
                    .map(|fields| struct_text(name, fields))
                    .collect();
                args.push(format!("-{et_xmp}{assign}[{}]", items.join(",")));
            }
        }
    }
}

/// The entry of a Lang Alt that is written: `x-default` as `(None, text)`, or without one the
/// shown entry with its language.
pub(crate) fn default_entry(lang_alt: &LangAlt) -> Option<(Option<&str>, &str)> {
    lang_alt.display().map(|(text, language)| (language, text))
}

/// A structure in ExifTool's structure syntax: `{Field=value,Field2=value}`, fields by their
/// `et_tag`. A field the structure does not know, or one without an ExifTool name, is left out
/// (the model only holds known fields).
fn struct_text(name: &str, fields: &StructValue) -> String {
    let mut parts: Vec<String> = Vec::new();
    if let Some(def) = properties::struct_def(name) {
        for (field_id, value) in &fields.fields {
            let Some(field) = def.fields.iter().find(|field| field.xmp_id == field_id) else {
                continue;
            };
            let Some(et_tag) = field.et_tag else {
                continue;
            };
            field_parts(et_tag, field.kind, value, &mut parts);
        }
    }
    format!("{{{}}}", parts.join(","))
}

/// The `Field=value` parts of one structure field. A Lang Alt field gives one part per language
/// (`Field` for `x-default`, `Field-<language>` for the others), because the whole structure is
/// written.
fn field_parts(et_tag: &str, kind: ValueKind, value: &Value, parts: &mut Vec<String>) {
    match value {
        Value::Text(text) | Value::Number(text) => {
            parts.push(format!("{et_tag}={}", escape_struct(text)));
        }
        Value::Date(date) => parts.push(format!("{et_tag}={}", escape_struct(&date.to_xmp()))),
        Value::LangAlt(lang_alt) => {
            for (language, text) in lang_alt.entries() {
                if language.eq_ignore_ascii_case(X_DEFAULT) {
                    parts.push(format!("{et_tag}={}", escape_struct(text)));
                } else {
                    parts.push(format!("{et_tag}-{language}={}", escape_struct(text)));
                }
            }
        }
        Value::List(items) => {
            let items: Vec<String> = items.iter().map(|item| escape_struct(item)).collect();
            parts.push(format!("{et_tag}=[{}]", items.join(",")));
        }
        Value::Struct(fields) => {
            if let ValueKind::Struct(name) = kind {
                parts.push(format!("{et_tag}={}", struct_text(name, fields)));
            }
        }
        Value::StructList(list) => {
            if let ValueKind::Struct(name) = kind {
                let items: Vec<String> = list
                    .iter()
                    .map(|fields| struct_text(name, fields))
                    .collect();
                parts.push(format!("{et_tag}=[{}]", items.join(",")));
            }
        }
    }
}

/// A value inside ExifTool's structure syntax: `|` before `,`, `}`, `]` and `|`, and before a
/// leading `[`, `{` or white space (ExifTool would otherwise read a structure or list, or drop the
/// leading space; checked with ExifTool 13.59).
fn escape_struct(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (index, c) in text.chars().enumerate() {
        let leading = index == 0 && (c == '[' || c == '{' || c.is_whitespace());
        if leading || matches!(c, ',' | '}' | ']' | '|') {
            out.push('|');
        }
        out.push(c);
    }
    out
}

/// C-style escapes for ExifTool's `-ec` option: `\` as `\\`, a line feed as `\n`, a carriage
/// return as `\r`.
fn escape_c(arg: &str) -> String {
    let mut out = String::with_capacity(arg.len());
    for c in arg.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(c),
        }
    }
    out
}

/// The IIM arguments of a plan while it is made.
#[derive(Default)]
struct IimArgs {
    args: Vec<String>,
    notices: Vec<WriteNotice>,
    /// How many properties got a value (not a removal).
    sets: usize,
}

impl IimArgs {
    /// The IIM arguments for a value of `def` (§5.2, §5.3): the predicted value of each text, cut
    /// to the byte limit (a cut value gives `Truncated`, once per property). A list is rewritten as
    /// a whole, item by item, without those that are empty or only spaces when cut, and one that
    /// has no other is removed; a Lang Alt by its `x-default`. Date Created is 2:55 and, only when
    /// [`crate::date::IptcDate::to_iim`] gives one, 2:60; otherwise 2:60 is removed (Q3). A
    /// property without an IIM dataset gives nothing.
    fn set(&mut self, def: &PropertyDef, value: &Value) {
        let (Some(dataset), Some(et_iim)) = (def.iim, def.et_iim) else {
            return;
        };
        let format = iim_format(def.xmp_id);
        let mut truncated = false;
        let mut predict = |text: &str| {
            let predicted = iim::predict(text, format, dataset.max_bytes);
            truncated |= predicted.truncated;
            predicted.value
        };
        let before = self.args.len();
        let mut is_removal = false;
        match value {
            Value::Text(text) | Value::Number(text) => {
                let text = predict(text);
                self.args.push(format!("-{et_iim}={text}"));
            }
            Value::LangAlt(lang_alt) => {
                if let Some((text, _)) = lang_alt.display() {
                    let text = predict(text);
                    self.args.push(format!("-{et_iim}={text}"));
                }
            }
            Value::List(items) => {
                self.args.push(format!("-{et_iim}="));
                is_removal = true;
                for item in items {
                    let item = predict(item);
                    if !iim::is_blank(iim::strip_prefix(&item, format)) {
                        self.args.push(format!("-{et_iim}={item}"));
                        is_removal = false;
                    }
                }
            }
            Value::Date(date) => {
                let mut tags = et_iim.split('+');
                if let (Some(date_tag), Some(time_tag)) = (tags.next(), tags.next()) {
                    // `#=`: the value as it is, without ExifTool's conversion (checked with
                    // ExifTool 13.59: the dataset holds exactly this text).
                    let (date_text, time_text) = date.to_iim();
                    self.args.push(format!("-{date_tag}#={date_text}"));
                    match time_text {
                        Some(time_text) => self.args.push(format!("-{time_tag}#={time_text}")),
                        None => self.args.push(format!("-{time_tag}=")),
                    }
                }
            }
            Value::Struct(_) | Value::StructList(_) => {}
        }
        if self.args.len() > before && !is_removal {
            self.sets += 1;
        }
        if truncated {
            self.notices.push(WriteNotice::Truncated {
                property: def.xmp_id.to_string(),
            });
        }
    }

    /// Removes every dataset of `def` (Date Created: 2:55 and 2:60).
    fn clear(&mut self, def: &PropertyDef) {
        let (Some(_), Some(et_iim)) = (def.iim, def.et_iim) else {
            return;
        };
        self.args
            .extend(et_iim.split('+').map(|tag| format!("-{tag}=")));
    }
}

/// The unchanged properties a write brings in line (§5.1, §12), with their stored values.
#[derive(Default)]
struct InLine<'a> {
    /// Written to XMP: a conflict with rule `Iim`, or a value with origin `Iim` and no conflict.
    to_xmp: Vec<(&'static PropertyDef, Cow<'a, Value>)>,
    /// Written to IIM: a conflict with rule `Xmp` between XMP and IIM.
    to_iim: Vec<(&'static PropertyDef, &'a Value)>,
    /// Lists with qualifiers (§8) that would go to `to_xmp` but are never written to XMP, by XMP
    /// id. While one is held no new checksum is written.
    held: Vec<&'static str>,
}

/// Finds the properties the user did not change whose XMP and IIM differ, in table order (only
/// called for a JPEG, TIFF or DNG with IIM). Without this, the new checksum would make XMP win at
/// the next read and silently undo an IIM edit made by another program. Left out: conflicts with
/// rule `Open` (Q1) and `Exif`, conflicts between XMP and Exif only, and the deprecated IIM
/// properties (§5.5). A list with qualifiers (§8) goes to `held` instead of `to_xmp`.
fn bring_in_line<'a>(metadata: &'a Metadata, changed: &BTreeSet<&str>) -> InLine<'a> {
    let mut in_line = InLine::default();
    for def in properties::properties() {
        let id = def.xmp_id;
        if changed.contains(id) || properties::is_deprecated_iim(id) {
            continue;
        }
        let Some(stored) = metadata.get(id) else {
            continue;
        };
        let mut conflicts = metadata
            .conflicts()
            .iter()
            .filter(|conflict| conflict.property == id)
            .peekable();
        if conflicts.peek().is_none() {
            if stored.origin == Origin::Iim {
                in_line.push_to_xmp(metadata, def, &stored.value);
            }
            continue;
        }
        let rules: Vec<ConflictRule> = conflicts
            .filter(|conflict| {
                conflict
                    .values
                    .iter()
                    .any(|(origin, _)| *origin == Origin::Iim)
            })
            .map(|conflict| conflict.rule)
            .collect();
        if rules.contains(&ConflictRule::Open) {
            continue;
        }
        if rules.contains(&ConflictRule::Iim) {
            in_line.push_to_xmp(metadata, def, &stored.value);
        } else if rules.contains(&ConflictRule::Xmp) {
            in_line.to_iim.push((def, &stored.value));
        }
    }
    in_line
}

impl<'a> InLine<'a> {
    /// Adds a value to `to_xmp`, or a list with qualifiers (§8) to `held`.
    fn push_to_xmp(&mut self, metadata: &Metadata, def: &'static PropertyDef, value: &'a Value) {
        if metadata.has_qualifiers(def.xmp_id) {
            self.held.push(def.xmp_id);
        } else if let Some(value) = without_empty_entries(value) {
            self.to_xmp.push((def, value));
        }
    }
}

/// True when every text of the value is ASCII.
fn value_is_ascii(value: &Value) -> bool {
    match value {
        Value::Text(text) | Value::Number(text) => text.is_ascii(),
        Value::LangAlt(lang_alt) => lang_alt.entries().iter().all(|(_, text)| text.is_ascii()),
        Value::List(items) => items.iter().all(|item| item.is_ascii()),
        Value::Date(_) => true,
        Value::Struct(fields) => fields.fields.iter().all(|(_, value)| value_is_ascii(value)),
        Value::StructList(list) => list
            .iter()
            .all(|fields| fields.fields.iter().all(|(_, value)| value_is_ascii(value))),
    }
}

/// True when the file has embedded XMP as far as the metadata shows: a value read from it, or a
/// conflict with such a value.
fn has_xmp(metadata: &Metadata) -> bool {
    let embedded = |origin: Origin| origin == Origin::XmpEmbedded;
    properties::properties().any(|def| {
        metadata
            .get(def.xmp_id)
            .is_some_and(|stored| embedded(stored.origin))
    }) || metadata
        .conflicts()
        .iter()
        .any(|conflict| conflict.values.iter().any(|(origin, _)| embedded(*origin)))
}

/// The Exif arguments for a changed property (§6.3, §6.5): Description → ImageDescription (the
/// shown text), Copyright Notice → Copyright, Creator → the first creator to Artist and
/// Photographer, Contributor → the name of its content editor to ImageEditor (§6.6, never to
/// Artist); each only when the field exists, and removed when the property was cleared (for
/// ImageEditor also when the list has no content editor or its name is blank). Every other
/// property gives nothing. Only `capture_time.rs` writes DateTimeOriginal, ExifIFD CreateDate,
/// OffsetTimeOriginal and OffsetTimeDigitized. ImageUniqueID and the file's Exif GPS tags are
/// never written. A position edit writes `exif:GPS*` in XMP instead.
fn exif_args(xmp_id: &str, value: Option<&Value>, present: ExifPresent, args: &mut Vec<String>) {
    if xmp_id == CONTRIBUTOR {
        if present.image_editor {
            let name = match value {
                Some(Value::StructList(contributors)) => {
                    reconcile::content_editor_name(contributors).unwrap_or("")
                }
                _ => "",
            };
            let name = if iim::is_blank(name) { "" } else { name };
            args.push(format!("-ExifIFD:ImageEditor={name}"));
        }
        return;
    }
    let tags: &[(&str, bool)] = match xmp_id {
        DESCRIPTION => &[("IFD0:ImageDescription", present.image_description)],
        COPYRIGHT => &[("IFD0:Copyright", present.copyright)],
        CREATOR => &[
            ("IFD0:Artist", present.artist),
            ("ExifIFD:Photographer", present.photographer),
        ],
        _ => return,
    };
    let text = match value {
        Some(value) => match exif_text(value) {
            Some(text) => text,
            None => return,
        },
        None => "",
    };
    for (tag, exists) in tags {
        if *exists {
            args.push(format!("-{tag}={text}"));
        }
    }
}

/// The Exif Rating and the RatingPercent a new Rating gives (§6.3, Q16): a number is rounded and
/// kept to −1…5, as it is shown (§8); 0–5 give 0, 1, 25, 50, 75 or 99 percent. `None` (remove
/// them) for a reject (−1), a value that is not a finite number, and a cleared Rating.
fn rating_values(value: Option<&Value>) -> Option<(i8, u8)> {
    let Some(Value::Number(text)) = value else {
        return None;
    };
    let number = text.trim().parse::<f64>().ok()?;
    if !number.is_finite() {
        return None;
    }
    // Finite and kept to −1…5, so the cast is exact.
    let stars = number.round().clamp(-1.0, 5.0) as i8;
    let percent = match stars {
        0 => 0,
        1 => 1,
        2 => 25,
        3 => 50,
        4 => 75,
        5 => 99,
        _ => return None,
    };
    Some((stars, percent))
}

/// The text an Exif field gets: the shown text of a Lang Alt, the first item of a list.
fn exif_text(value: &Value) -> Option<&str> {
    match value {
        Value::Text(text) => Some(text),
        Value::LangAlt(lang_alt) => lang_alt.display().map(|(text, _)| text),
        Value::List(items) => items.first().map(String::as_str),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::IptcDate;
    use crate::value::Conflict;

    fn text(text: &str) -> Value {
        Value::Text(text.to_string())
    }

    fn list(items: &[&str]) -> Value {
        Value::List(items.iter().map(|item| item.to_string()).collect())
    }

    fn lang_alt(entries: &[(&str, &str)]) -> Value {
        Value::LangAlt(LangAlt::from_entries(
            entries
                .iter()
                .map(|(language, text)| (language.to_string(), text.to_string()))
                .collect(),
        ))
    }

    fn date(xmp: &str) -> Value {
        Value::Date(IptcDate::parse_xmp(xmp).unwrap())
    }

    fn fields(fields: Vec<(&str, Value)>) -> StructValue {
        StructValue {
            fields: fields
                .into_iter()
                .map(|(id, value)| (id.to_string(), value))
                .collect(),
        }
    }

    /// A JPEG without IIM and without Exif fields.
    fn jpeg() -> FileState {
        FileState {
            kind: FileKind::Jpeg,
            iim_present: false,
            iim_charset: CodedCharset::Absent,
            iim_values: Vec::new(),
            digest: IimDigest::Missing,
            exif_present: ExifPresent::default(),
            xmp_present: XmpPresent::default(),
        }
    }

    /// A JPEG with UTF-8 IIM and a matching checksum.
    fn jpeg_with_iim() -> FileState {
        FileState {
            iim_present: true,
            iim_charset: CodedCharset::Utf8,
            digest: IimDigest::Matches,
            ..jpeg()
        }
    }

    /// All the "both ways" fields.
    fn all_exif() -> ExifPresent {
        ExifPresent {
            image_description: true,
            copyright: true,
            artist: true,
            photographer: true,
            image_editor: true,
            rating: false,
            rating_percent: false,
        }
    }

    /// Metadata with one value read from embedded XMP, then the given edits.
    fn edited(edits: &[(&str, Value)]) -> Metadata {
        let mut metadata = Metadata::new();
        metadata
            .insert_read("xmp:Label", text("Red"), Origin::XmpEmbedded)
            .unwrap();
        for (id, value) in edits {
            metadata.set(id, value.clone()).unwrap();
        }
        metadata
    }

    fn cleared(ids: &[&str]) -> Metadata {
        let mut metadata = edited(&[]);
        for id in ids {
            metadata.clear(id).unwrap();
        }
        metadata
    }

    fn run(metadata: &Metadata, state: &FileState) -> WritePlan {
        plan(metadata, state, WriteSettings::default()).unwrap()
    }

    fn args(plan: &WritePlan) -> Vec<&str> {
        plan.args.iter().map(String::as_str).collect()
    }

    #[test]
    fn no_change_gives_an_empty_plan() {
        let plan = run(&edited(&[]), &jpeg_with_iim());
        assert_eq!(plan, WritePlan::default());
    }

    #[test]
    fn a_text_is_one_xmp_argument() {
        let plan = run(&edited(&[("photoshop:City", text("Lund"))]), &jpeg());
        assert_eq!(args(&plan), ["-XMP-photoshop:City=Lund"]);
        assert!(plan.options.is_empty());
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_number_and_a_uri_are_written_as_their_text() {
        let plan = run(
            &edited(&[
                ("xmp:Rating", Value::Number("2.5".into())),
                ("xmpRights:WebStatement", text("https://example.com/r")),
            ]),
            &jpeg(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=2.5",
                // A URI without ExifTool's print conversion (T128, point 9).
                "-XMP-xmpRights:WebStatement#=https://example.com/r",
            ]
        );
    }

    #[test]
    fn a_lang_alt_writes_only_x_default() {
        let mut metadata = Metadata::new();
        metadata
            .insert_read(
                "dc:title",
                lang_alt(&[
                    ("x-default", "Gammal"),
                    ("sv", "Svensk"),
                    ("en-US", "English"),
                ]),
                Origin::XmpEmbedded,
            )
            .unwrap();
        metadata
            .set("dc:title", lang_alt(&[("x-default", "Ny titel")]))
            .unwrap();
        let plan = run(&metadata, &jpeg());
        assert_eq!(args(&plan), ["-XMP-dc:Title-x-default=Ny titel"]);
    }

    #[test]
    fn a_list_is_written_as_a_whole() {
        let plan = run(&edited(&[("dc:subject", list(&["a, b", "c"]))]), &jpeg());
        assert_eq!(
            args(&plan),
            [
                "-XMP-dc:Subject=",
                "-XMP-dc:Subject=a, b",
                "-XMP-dc:Subject=c"
            ]
        );
    }

    #[test]
    fn a_structure_escapes_its_special_characters() {
        let contact = fields(vec![
            ("Iptc4xmpCore:CiAdrCity", text("A,B}C]D|E")),
            ("Iptc4xmpCore:CiAdrExtadr", text("[ruta]")),
            ("Iptc4xmpCore:CiEmailWork", text("{a@b}")),
            ("Iptc4xmpCore:CiAdrRegion", text(" två")),
        ]);
        let plan = run(
            &edited(&[("Iptc4xmpCore:CreatorContactInfo", Value::Struct(contact))]),
            &jpeg(),
        );
        assert_eq!(
            args(&plan),
            ["-XMP-iptcCore:CreatorContactInfo={CiAdrCity=A|,B|}C|]D||E,\
              CiAdrExtadr=|[ruta|],CiEmailWork=|{a@b|},CiAdrRegion=| två}"]
        );
    }

    #[test]
    fn a_list_of_structures_with_a_lang_alt_field_writes_every_language() {
        let place = fields(vec![
            (
                "Iptc4xmpExt:LocationName",
                lang_alt(&[("x-default", "Torget"), ("sv", "Torget, Malmö")]),
            ),
            ("Iptc4xmpExt:City", text("Malmö")),
        ]);
        let second = fields(vec![("Iptc4xmpExt:City", text("Lund"))]);
        let plan = run(
            &edited(&[(
                "Iptc4xmpExt:LocationCreated",
                Value::StructList(vec![place, second]),
            )]),
            &jpeg(),
        );
        assert_eq!(
            args(&plan),
            ["-XMP-iptcExt:LocationCreated#=[{LocationName=Torget,\
              LocationName-sv=Torget|, Malmö,City=Malmö},{City=Lund}]"]
        );
    }

    #[test]
    fn location_shown_with_a_position_uses_numeric_assignment() {
        let place = fields(vec![
            ("Iptc4xmpExt:City", text("Lund")),
            ("exif:GPSAltitude", Value::Number("8.5".to_string())),
            ("exif:GPSAltitudeRef", Value::Number("1".to_string())),
            ("exif:GPSLongitude", Value::Number("13.2".to_string())),
            ("exif:GPSLatitude", Value::Number("55.6".to_string())),
        ]);
        let plan = run(
            &edited(&[("Iptc4xmpExt:LocationShown", Value::StructList(vec![place]))]),
            &jpeg(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-iptcExt:LocationShown#=[{City=Lund,GPSAltitude=8.5,GPSAltitudeRef=1,\
              GPSLongitude=13.2,GPSLatitude=55.6}]"
            ]
        );
    }

    #[test]
    fn nested_lists_and_dates_in_a_structure() {
        let artwork = fields(vec![
            ("Iptc4xmpExt:AOCreator", list(&["Leo, da Vinci", "Okänd"])),
            ("Iptc4xmpExt:AODateCreated", date("1503-10")),
        ]);
        let plan = run(
            &edited(&[(
                "Iptc4xmpExt:ArtworkOrObject",
                Value::StructList(vec![artwork]),
            )]),
            &jpeg(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-iptcExt:ArtworkOrObject=[{AOCreator=[Leo|, da Vinci,Okänd],\
              AODateCreated=1503-10}]"
            ]
        );
    }

    #[test]
    fn a_date_with_a_zone_writes_time_created() {
        let plan = run(
            &edited(&[("photoshop:DateCreated", date("2026-11-04T10:15:30.5+01:00"))]),
            &jpeg_with_iim(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:DateCreated=2026-11-04T10:15:30.5+01:00",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:DateCreated#=20261104",
                "-IPTC:TimeCreated#=101530+0100",
                "-IPTCDigest=new",
            ]
        );
    }

    #[test]
    fn a_date_without_a_zone_removes_time_created() {
        for xmp in ["2026-11-04T10:15", "2026-11"] {
            let plan = run(
                &edited(&[("photoshop:DateCreated", date(xmp))]),
                &jpeg_with_iim(),
            );
            let (date_iim, _) = IptcDate::parse_xmp(xmp).unwrap().to_iim();
            assert_eq!(
                args(&plan),
                [
                    format!("-XMP-photoshop:DateCreated={xmp}").as_str(),
                    "-IPTC:CodedCharacterSet=UTF8",
                    format!("-IPTC:DateCreated#={date_iim}").as_str(),
                    "-IPTC:TimeCreated=",
                    "-IPTCDigest=new",
                ],
                "{xmp}"
            );
        }
    }

    #[test]
    fn a_clear_removes_every_representation() {
        let state = FileState {
            exif_present: all_exif(),
            ..jpeg_with_iim()
        };
        let plan = run(
            &cleared(&[
                "photoshop:City",
                "dc:description",
                "dc:subject",
                "dc:creator",
                "photoshop:DateCreated",
                "Iptc4xmpCore:CreatorContactInfo",
                "Iptc4xmpExt:LocationCreated",
            ]),
            &state,
        );
        // `changes()` is ordered by XMP id.
        assert_eq!(
            args(&plan),
            [
                "-XMP-iptcCore:CreatorContactInfo=",
                "-XMP-iptcExt:LocationCreated=",
                "-XMP-dc:Creator=",
                "-XMP-dc:Description=",
                "-XMP-dc:Subject=",
                "-XMP-photoshop:City=",
                "-XMP-photoshop:DateCreated=",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:By-line=",
                "-IPTC:Caption-Abstract=",
                "-IPTC:Keywords=",
                "-IPTC:City=",
                "-IPTC:DateCreated=",
                "-IPTC:TimeCreated=",
                "-IPTCDigest=new",
                "-IFD0:Artist=",
                "-ExifIFD:Photographer=",
                "-IFD0:ImageDescription=",
            ]
        );
    }

    #[test]
    fn a_clear_of_a_lang_alt_removes_all_languages_with_one_argument() {
        let mut metadata = Metadata::new();
        metadata
            .insert_read(
                "dc:title",
                lang_alt(&[("x-default", "T"), ("de", "Deutsch")]),
                Origin::XmpEmbedded,
            )
            .unwrap();
        metadata.clear("dc:title").unwrap();
        let plan = run(&metadata, &jpeg());
        assert_eq!(args(&plan), ["-XMP-dc:Title="]);
    }

    #[test]
    fn iim_is_not_written_without_iim_and_without_the_setting() {
        let metadata = edited(&[("photoshop:City", text("Lund"))]);
        let plan = run(&metadata, &jpeg());
        assert_eq!(args(&plan), ["-XMP-photoshop:City=Lund"]);

        // A clear does not create IIM either, with or without the setting.
        let plan = plan_with(&cleared(&["photoshop:City"]), &jpeg(), true);
        assert_eq!(args(&plan), ["-XMP-photoshop:City="]);
    }

    fn plan_with(metadata: &Metadata, state: &FileState, create_iim: bool) -> WritePlan {
        plan(metadata, state, WriteSettings { create_iim }).unwrap()
    }

    #[test]
    fn iim_is_written_with_the_setting() {
        let metadata = edited(&[("photoshop:City", text("Lund"))]);
        let plan = plan_with(&metadata, &jpeg(), true);
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:City=Lund",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=Lund",
                "-IPTCDigest=new",
            ]
        );
        // A property without an IIM dataset does not create IIM.
        let metadata = edited(&[("Iptc4xmpExt:DigImageGUID", text("guid"))]);
        let plan = plan_with(&metadata, &jpeg(), true);
        assert_eq!(args(&plan), ["-XMP-iptcExt:DigitalImageGUID=guid"]);
    }

    #[test]
    fn a_city_over_32_bytes_is_truncated_in_iim_only() {
        // 40 bytes; `ö` takes bytes 31–32, so the cut at 32 bytes falls inside it.
        let city = format!("{}ö{}", "a".repeat(31), "b".repeat(7));
        assert_eq!(city.len(), 40);
        let plan = run(
            &edited(&[("photoshop:City", text(&city))]),
            &jpeg_with_iim(),
        );
        let cut = "a".repeat(31);
        assert_eq!(
            args(&plan),
            [
                format!("-XMP-photoshop:City={city}").as_str(),
                "-IPTC:CodedCharacterSet=UTF8",
                format!("-IPTC:City={cut}").as_str(),
                "-IPTCDigest=new",
            ]
        );
        assert_eq!(
            plan.notices,
            [WriteNotice::Truncated {
                property: "photoshop:City".into()
            }]
        );
    }

    #[test]
    fn a_40_byte_ascii_city_is_cut_at_32_bytes() {
        let city = "a".repeat(40);
        let plan = run(
            &edited(&[("photoshop:City", text(&city))]),
            &jpeg_with_iim(),
        );
        assert!(args(&plan).contains(&format!("-IPTC:City={}", "a".repeat(32)).as_str()));
        assert!(plan.notices.contains(&WriteNotice::Truncated {
            property: "photoshop:City".into()
        }));
    }

    #[test]
    fn genre_and_subject_code_get_their_prefixes() {
        let plan = run(
            &edited(&[
                ("Iptc4xmpCore:IntellectualGenre", text("Profile")),
                ("Iptc4xmpCore:SubjectCode", list(&["01001000", "04000000"])),
            ]),
            &jpeg_with_iim(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-iptcCore:IntellectualGenre=Profile",
                "-XMP-iptcCore:SubjectCode=",
                "-XMP-iptcCore:SubjectCode=01001000",
                "-XMP-iptcCore:SubjectCode=04000000",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:ObjectAttributeReference=000:Profile",
                "-IPTC:SubjectReference=",
                "-IPTC:SubjectReference=IPTC:01001000",
                "-IPTC:SubjectReference=IPTC:04000000",
                "-IPTCDigest=new",
            ]
        );
    }

    #[test]
    fn unchanged_latin1_values_are_written_again_as_utf8() {
        let state = FileState {
            iim_charset: CodedCharset::Latin1,
            iim_values: vec![
                ("photoshop:City".into(), text("Göteborg")),
                ("photoshop:Headline".into(), text("Åsa")),
                ("dc:subject".into(), list(&["fjäll", "sjö"])),
                ("dc:title".into(), lang_alt(&[("x-default", "Älv")])),
                ("photoshop:DateCreated".into(), date("2026-11-04")),
            ],
            ..jpeg_with_iim()
        };
        let plan = run(&edited(&[("photoshop:City", text("Malmö"))]), &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:City=Malmö",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=Malmö",
                "-IPTC:Headline=Åsa",
                "-IPTC:Keywords=",
                "-IPTC:Keywords=fjäll",
                "-IPTC:Keywords=sjö",
                "-IPTC:ObjectName=Älv",
                "-IPTC:DateCreated#=20261104",
                "-IPTC:TimeCreated=",
                "-IPTCDigest=new",
            ]
        );
        assert_eq!(plan.notices, [WriteNotice::IimConvertedToUtf8]);
    }

    #[test]
    fn existing_iim_is_converted_on_any_write_but_not_when_it_is_ascii_or_utf8() {
        let latin1 = FileState {
            iim_charset: CodedCharset::Absent,
            iim_values: vec![("photoshop:Headline".into(), text("Åsa"))],
            ..jpeg_with_iim()
        };
        // A change without an IIM dataset still converts the existing IIM.
        let plan = run(
            &edited(&[("xmp:Rating", Value::Number("3".into()))]),
            &latin1,
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Åsa",
                "-IPTCDigest=new",
            ]
        );
        assert_eq!(plan.notices, [WriteNotice::IimConvertedToUtf8]);

        let ascii = FileState {
            iim_values: vec![("photoshop:Headline".into(), text("Asa"))],
            ..latin1.clone()
        };
        let plan = run(
            &edited(&[("xmp:Rating", Value::Number("3".into()))]),
            &ascii,
        );
        assert_eq!(args(&plan), ["-XMP-xmp:Rating=3", "-IPTCDigest=new"]);
        assert!(plan.notices.is_empty());

        let utf8 = FileState {
            iim_charset: CodedCharset::Utf8,
            ..latin1
        };
        let plan = run(&edited(&[("xmp:Rating", Value::Number("3".into()))]), &utf8);
        assert_eq!(args(&plan), ["-XMP-xmp:Rating=3", "-IPTCDigest=new"]);
    }

    /// City read from XMP with a different IIM value and no checksum: an `Open` conflict.
    fn with_open_conflict() -> Metadata {
        let mut metadata = Metadata::new();
        metadata
            .insert_read("photoshop:City", text("Lund"), Origin::XmpEmbedded)
            .unwrap();
        metadata.add_conflict(Conflict {
            property: "photoshop:City".into(),
            values: vec![
                (Origin::XmpEmbedded, text("Lund")),
                (Origin::Iim, text("Malmö")),
            ],
            rule: ConflictRule::Open,
        });
        metadata
    }

    fn missing_digest() -> FileState {
        FileState {
            digest: IimDigest::Missing,
            ..jpeg_with_iim()
        }
    }

    #[test]
    fn the_digest_is_written_without_an_open_conflict() {
        let plan = run(
            &edited(&[("photoshop:Headline", text("Ny"))]),
            &missing_digest(),
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
                "-IPTCDigest=new",
            ]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn an_open_conflict_keeps_both_forms_and_the_digest_is_not_written() {
        let mut metadata = with_open_conflict();
        metadata.set("photoshop:Headline", text("Ny")).unwrap();
        let plan = run(&metadata, &missing_digest());
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
            ]
        );
        assert_eq!(
            plan.notices,
            [
                WriteNotice::ConflictKept {
                    property: "photoshop:City".into()
                },
                WriteNotice::DigestNotWritten,
            ]
        );
    }

    #[test]
    fn a_changed_property_with_an_open_conflict_is_written_in_both_forms() {
        let mut metadata = with_open_conflict();
        metadata.set("photoshop:City", text("Göteborg")).unwrap();
        let plan = run(&metadata, &missing_digest());
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:City=Göteborg",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=Göteborg",
                "-IPTCDigest=new",
            ]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_conversion_rewrites_the_iim_text_of_an_open_conflict_unchanged() {
        let mut metadata = with_open_conflict();
        metadata.set("photoshop:Headline", text("Ny")).unwrap();
        let state = FileState {
            iim_charset: CodedCharset::Absent,
            iim_values: vec![("photoshop:City".into(), text("Malmö"))],
            ..missing_digest()
        };
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
                "-IPTC:City=Malmö",
            ]
        );
        assert!(plan.notices.contains(&WriteNotice::DigestNotWritten));
        assert!(plan.notices.contains(&WriteNotice::IimConvertedToUtf8));
    }

    /// A conflict between XMP and IIM with `rule`; the stored value is the one the rule chose.
    fn iim_conflict(metadata: &mut Metadata, id: &str, xmp: Value, iim: Value, rule: ConflictRule) {
        let (stored, origin) = match rule {
            ConflictRule::Iim => (iim.clone(), Origin::Iim),
            _ => (xmp.clone(), Origin::XmpEmbedded),
        };
        metadata.insert_read(id, stored, origin).unwrap();
        metadata.add_conflict(Conflict {
            property: id.into(),
            values: vec![(Origin::XmpEmbedded, xmp), (Origin::Iim, iim)],
            rule,
        });
    }

    fn differs() -> FileState {
        FileState {
            digest: IimDigest::Differs,
            exif_present: all_exif(),
            ..jpeg_with_iim()
        }
    }

    fn rating() -> (&'static str, Value) {
        ("xmp:Rating", Value::Number("3".into()))
    }

    #[test]
    fn an_iim_value_that_won_by_the_checksum_is_written_to_xmp() {
        let mut metadata = edited(&[rating()]);
        iim_conflict(
            &mut metadata,
            "photoshop:City",
            text("Lund"),
            text("Malmö"),
            ConflictRule::Iim,
        );
        let plan = run(&metadata, &differs());
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-XMP-photoshop:City=Malmö",
                "-IPTCDigest=new"
            ]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn an_xmp_value_that_won_by_the_checksum_is_written_to_iim() {
        let mut metadata = edited(&[rating()]);
        let city = format!("{}ö", "a".repeat(31)); // 33 bytes: cut to 31 in IIM.
        iim_conflict(
            &mut metadata,
            "photoshop:City",
            text(&city),
            text("Malmö"),
            ConflictRule::Xmp,
        );
        let state = FileState {
            digest: IimDigest::Matches,
            ..differs()
        };
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-IPTC:CodedCharacterSet=UTF8",
                format!("-IPTC:City={}", "a".repeat(31)).as_str(),
                "-IPTCDigest=new",
            ]
        );
        assert_eq!(
            plan.notices,
            [WriteNotice::Truncated {
                property: "photoshop:City".into()
            }]
        );
    }

    #[test]
    fn a_marked_list_is_not_brought_in_line_to_xmp() {
        let mut metadata = edited(&[("photoshop:Headline", text("Ny"))]);
        iim_conflict(
            &mut metadata,
            "dc:subject",
            list(&["San Francisco", "cat"]),
            list(&["dog"]),
            ConflictRule::Iim,
        );
        metadata.mark_qualified("dc:subject");
        let plan = run(&metadata, &jpeg_with_iim());
        assert!(
            !plan
                .args
                .iter()
                .any(|arg| arg.starts_with("-XMP-dc:Subject")),
            "{:?}",
            plan.args
        );
        assert!(
            !plan.args.iter().any(|arg| arg == NEW_DIGEST),
            "{:?}",
            plan.args
        );
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
            ]
        );
        assert_eq!(plan.notices, [WriteNotice::DigestNotWritten]);
    }

    #[test]
    fn a_marked_list_whose_xmp_won_still_brings_iim_in_line() {
        let mut metadata = edited(&[("photoshop:Headline", text("Ny"))]);
        iim_conflict(
            &mut metadata,
            "dc:subject",
            list(&["San Francisco", "cat"]),
            list(&["dog"]),
            ConflictRule::Xmp,
        );
        metadata.mark_qualified("dc:subject");
        let plan = run(&metadata, &jpeg_with_iim());
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
                "-IPTC:Keywords=",
                "-IPTC:Keywords=San Francisco",
                "-IPTC:Keywords=cat",
                "-IPTCDigest=new",
            ]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn an_iim_only_value_is_written_to_xmp() {
        let mut metadata = edited(&[rating()]);
        metadata
            .insert_read("photoshop:Headline", text("Rubrik"), Origin::Iim)
            .unwrap();
        let plan = run(&metadata, &jpeg_with_iim());
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-XMP-photoshop:Headline=Rubrik",
                "-IPTCDigest=new"
            ]
        );
    }

    #[test]
    fn a_conversion_does_not_write_the_old_iim_text_of_a_value_brought_in_line() {
        let mut metadata = edited(&[rating()]);
        iim_conflict(
            &mut metadata,
            "photoshop:City",
            text("Lund"),
            text("Malmö"),
            ConflictRule::Xmp,
        );
        let state = FileState {
            digest: IimDigest::Matches,
            iim_charset: CodedCharset::Absent,
            iim_values: vec![("photoshop:City".into(), text("Malmö"))],
            ..jpeg_with_iim()
        };
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=Lund",
                "-IPTCDigest=new",
            ]
        );
        assert_eq!(plan.notices, [WriteNotice::IimConvertedToUtf8]);
    }

    #[test]
    fn an_open_conflict_is_still_untouched_while_others_are_brought_in_line() {
        let mut metadata = edited(&[rating()]);
        iim_conflict(
            &mut metadata,
            "photoshop:City",
            text("Lund"),
            text("Malmö"),
            ConflictRule::Open,
        );
        metadata
            .insert_read("photoshop:Headline", text("Rubrik"), Origin::Iim)
            .unwrap();
        let plan = run(&metadata, &missing_digest());
        assert_eq!(
            args(&plan),
            ["-XMP-xmp:Rating=3", "-XMP-photoshop:Headline=Rubrik"]
        );
        assert_eq!(
            plan.notices,
            [
                WriteNotice::ConflictKept {
                    property: "photoshop:City".into()
                },
                WriteNotice::DigestNotWritten,
            ]
        );
    }

    #[test]
    fn exif_conflicts_deprecated_properties_and_changed_properties_are_not_brought_in_line() {
        let mut metadata = edited(&[rating(), ("photoshop:Headline", text("Ny"))]);
        // Headline was changed: written once, with the new value.
        iim_conflict(
            &mut metadata,
            "photoshop:Headline",
            text("Gammal"),
            text("Annan"),
            ConflictRule::Iim,
        );
        metadata.set("photoshop:Headline", text("Ny")).unwrap();
        // A deprecated IIM property read from IIM only.
        metadata
            .insert_read("photoshop:Category", text("SPO"), Origin::Iim)
            .unwrap();
        // Description from Exif against IIM (rule `Exif`), and Creator from XMP against Exif.
        metadata
            .insert_read(
                "dc:description",
                lang_alt(&[("x-default", "Exif")]),
                Origin::Exif,
            )
            .unwrap();
        metadata.add_conflict(Conflict {
            property: "dc:description".into(),
            values: vec![
                (Origin::Iim, lang_alt(&[("x-default", "IIM")])),
                (Origin::Exif, lang_alt(&[("x-default", "Exif")])),
            ],
            rule: ConflictRule::Exif,
        });
        metadata
            .insert_read("dc:creator", list(&["Anna"]), Origin::XmpEmbedded)
            .unwrap();
        metadata.add_conflict(Conflict {
            property: "dc:creator".into(),
            values: vec![
                (Origin::XmpEmbedded, list(&["Anna"])),
                (Origin::Exif, list(&["Bertil"])),
            ],
            rule: ConflictRule::Xmp,
        });
        let state = FileState {
            exif_present: ExifPresent::default(),
            ..differs()
        };
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:Headline=Ny",
                "-XMP-xmp:Rating=3",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Headline=Ny",
                "-IPTCDigest=new",
            ]
        );
    }

    #[test]
    fn nothing_is_brought_in_line_without_iim_or_for_a_raw_file() {
        let mut metadata = edited(&[rating()]);
        iim_conflict(
            &mut metadata,
            "photoshop:City",
            text("Lund"),
            text("Malmö"),
            ConflictRule::Iim,
        );
        let raw = FileState {
            kind: FileKind::Raw,
            ..differs()
        };
        assert_eq!(args(&run(&metadata, &raw)), ["-XMP-xmp:Rating=3"]);
        let no_iim = FileState {
            iim_present: false,
            ..differs()
        };
        assert_eq!(args(&run(&metadata, &no_iim)), ["-XMP-xmp:Rating=3"]);
    }

    #[test]
    fn exif_fields_are_written_only_when_present() {
        let metadata = edited(&[
            ("dc:description", lang_alt(&[("x-default", "Beskrivning")])),
            ("dc:rights", lang_alt(&[("x-default", "© 2026")])),
            ("dc:creator", list(&["Anna", "Bertil"])),
        ]);
        let plan = run(&metadata, &jpeg());
        assert_eq!(
            args(&plan),
            [
                "-XMP-dc:Creator=",
                "-XMP-dc:Creator=Anna",
                "-XMP-dc:Creator=Bertil",
                "-XMP-dc:Description-x-default=Beskrivning",
                "-XMP-dc:Rights-x-default=© 2026",
            ]
        );

        let state = FileState {
            exif_present: all_exif(),
            ..jpeg()
        };
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan)[5..],
            [
                "-IFD0:Artist=Anna",
                "-ExifIFD:Photographer=Anna",
                "-IFD0:ImageDescription=Beskrivning",
                "-IFD0:Copyright=© 2026",
            ]
        );

        let only_artist = FileState {
            exif_present: ExifPresent {
                artist: true,
                ..ExifPresent::default()
            },
            ..jpeg()
        };
        let plan = run(&metadata, &only_artist);
        assert_eq!(args(&plan)[5..], ["-IFD0:Artist=Anna"]);
    }

    /// A JPEG with Exif Rating, Exif RatingPercent and `xmp:RatingPercent`.
    fn rating_fields(kind: FileKind) -> FileState {
        FileState {
            kind,
            exif_present: ExifPresent {
                rating: true,
                rating_percent: true,
                ..ExifPresent::default()
            },
            xmp_present: XmpPresent {
                rating_percent: true,
                ..XmpPresent::default()
            },
            ..jpeg()
        }
    }

    fn rated(rating: &str) -> Metadata {
        edited(&[("xmp:Rating", Value::Number(rating.into()))])
    }

    /// The arguments of the rating's percentages and Exif Rating.
    fn rating_args(plan: &WritePlan) -> Vec<&str> {
        args(plan)
            .into_iter()
            .filter(|arg| arg.contains("RatingPercent=") || arg.starts_with("-IFD0:Rating="))
            .collect()
    }

    #[test]
    fn a_rating_updates_the_existing_percentages_and_exif_rating() {
        let plan = run(&rated("3"), &rating_fields(FileKind::Jpeg));
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-XMP-xmp:RatingPercent=50",
                "-IFD0:Rating=3",
                "-IFD0:RatingPercent=50",
            ]
        );
        assert_eq!(args(&run(&rated("3"), &jpeg())), ["-XMP-xmp:Rating=3"]);
    }

    #[test]
    fn the_percentages_of_every_star() {
        let state = rating_fields(FileKind::Jpeg);
        for (stars, percent) in [(0, 0), (1, 1), (2, 25), (3, 50), (4, 75), (5, 99)] {
            let plan = run(&rated(&stars.to_string()), &state);
            assert_eq!(
                rating_args(&plan),
                [
                    format!("-XMP-xmp:RatingPercent={percent}"),
                    format!("-IFD0:Rating={stars}"),
                    format!("-IFD0:RatingPercent={percent}"),
                ]
            );
        }
        let plan = run(&rated("2.5"), &state);
        assert_eq!(
            rating_args(&plan),
            [
                "-XMP-xmp:RatingPercent=50",
                "-IFD0:Rating=3",
                "-IFD0:RatingPercent=50"
            ]
        );
    }

    #[test]
    fn a_reject_or_a_cleared_rating_removes_the_percentages_and_exif_rating() {
        let state = rating_fields(FileKind::Jpeg);
        let removed = [
            "-XMP-xmp:RatingPercent=",
            "-IFD0:Rating=",
            "-IFD0:RatingPercent=",
        ];
        let plan = run(&rated("-1"), &state);
        assert_eq!(args(&plan)[0], "-XMP-xmp:Rating=-1");
        assert_eq!(args(&plan)[1..], removed);

        let mut cleared = Metadata::new();
        cleared
            .insert_read("xmp:Rating", Value::Number("4".into()), Origin::XmpEmbedded)
            .unwrap();
        cleared.clear("xmp:Rating").unwrap();
        let plan = run(&cleared, &state);
        assert_eq!(args(&plan)[0], "-XMP-xmp:Rating=");
        assert_eq!(args(&plan)[1..], removed);
    }

    #[test]
    fn a_raw_sidecar_gets_only_the_xmp_percentage() {
        let plan = run(&rated("3"), &rating_fields(FileKind::Raw));
        assert_eq!(
            args(&plan),
            ["-XMP-xmp:Rating=3", "-XMP-xmp:RatingPercent=50"]
        );
    }

    #[test]
    fn no_rating_change_writes_no_percentage() {
        let plan = run(
            &edited(&[("photoshop:City", text("Lund"))]),
            &rating_fields(FileKind::Jpeg),
        );
        assert_eq!(args(&plan), ["-XMP-photoshop:City=Lund"]);
    }

    fn flat_hierarchy(state: FileState) -> FileState {
        hierarchy_with(&[], state)
    }

    /// A flat hierarchical list with entries that are not among the keywords.
    fn hierarchy_with(own: &[&str], state: FileState) -> FileState {
        FileState {
            xmp_present: XmpPresent {
                rating_percent: false,
                flat_hierarchical_subject: true,
                own_hierarchical_entries: own.iter().map(|entry| entry.to_string()).collect(),
            },
            ..state
        }
    }

    #[test]
    fn a_flat_hierarchical_subject_follows_the_keywords() {
        let metadata = edited(&[("dc:subject", list(&["a", "b"]))]);
        assert_eq!(
            args(&run(&metadata, &flat_hierarchy(jpeg()))),
            [
                "-XMP-dc:Subject=",
                "-XMP-dc:Subject=a",
                "-XMP-dc:Subject=b",
                "-XMP-lr:HierarchicalSubject=",
                "-XMP-lr:HierarchicalSubject=a",
                "-XMP-lr:HierarchicalSubject=b",
            ]
        );
        assert_eq!(
            args(&run(&metadata, &jpeg())),
            ["-XMP-dc:Subject=", "-XMP-dc:Subject=a", "-XMP-dc:Subject=b"]
        );

        let mut cleared = Metadata::new();
        cleared
            .insert_read("dc:subject", list(&["a"]), Origin::XmpEmbedded)
            .unwrap();
        cleared.clear("dc:subject").unwrap();
        assert_eq!(
            args(&run(&cleared, &flat_hierarchy(jpeg()))),
            ["-XMP-dc:Subject=", "-XMP-lr:HierarchicalSubject="]
        );
    }

    #[test]
    fn keywords_brought_in_line_from_iim_also_go_to_a_flat_hierarchical_subject() {
        let mut metadata = edited(&[rating()]);
        iim_conflict(
            &mut metadata,
            "dc:subject",
            list(&["cat"]),
            list(&["dog"]),
            ConflictRule::Iim,
        );
        let plan = run(&metadata, &flat_hierarchy(jpeg_with_iim()));
        assert_eq!(
            args(&plan),
            [
                "-XMP-xmp:Rating=3",
                "-XMP-dc:Subject=",
                "-XMP-dc:Subject=dog",
                "-XMP-lr:HierarchicalSubject=",
                "-XMP-lr:HierarchicalSubject=dog",
                "-IPTCDigest=new",
            ]
        );
        let plan = run(&metadata, &hierarchy_with(&["x"], jpeg_with_iim()));
        assert_eq!(hierarchy_args(&plan), ["", "dog", "x"]);
    }

    /// The values given for the hierarchical list, in order.
    fn hierarchy_args(plan: &WritePlan) -> Vec<&str> {
        let prefix = format!("-{HIERARCHICAL_SUBJECT}=");
        args(plan)
            .into_iter()
            .filter_map(|arg| arg.strip_prefix(prefix.as_str()))
            .collect()
    }

    #[test]
    fn the_hierarchys_own_entries_stay_after_the_new_keywords() {
        let raw = FileState {
            kind: FileKind::Raw,
            ..jpeg()
        };
        for state in [jpeg(), jpeg_with_iim(), raw] {
            let state = hierarchy_with(&["x", "y, z", "å\n\\"], state);
            let written = |keywords: &[&str]| run(&edited(&[(KEYWORDS, list(keywords))]), &state);
            let plan = written(&["b", "a"]);
            assert_eq!(plan.options, [ESCAPE_C]);
            assert_eq!(
                hierarchy_args(&plan),
                ["", "b", "a", "x", "y, z", "å\\n\\\\"]
            );
            assert!(!args(&plan).contains(&"-XMP-dc:Subject=x"));
            // One that the user adds is not there twice, and stands where the keywords have it.
            assert_eq!(
                hierarchy_args(&written(&["x", "a"])),
                ["", "x", "a", "y, z", "å\\n\\\\"]
            );
            assert_eq!(
                hierarchy_args(&run(&cleared(&[KEYWORDS]), &state)),
                ["", "x", "y, z", "å\\n\\\\"]
            );
            // Only with the keywords.
            let city = edited(&[("photoshop:City", text("Lund"))]);
            assert_eq!(hierarchy_args(&run(&city, &state)), [""; 0]);
        }
    }

    /// Every list of texts in the table, with a value its kind takes.
    fn lists_of_texts() -> Vec<(&'static PropertyDef, &'static str)> {
        let lists: Vec<_> = properties::properties()
            .filter(|def| {
                def.occurrence == properties::Occurrence::Multi
                    && !matches!(def.kind, ValueKind::Struct(_))
                    && !properties::is_deprecated_iim(def.xmp_id)
            })
            .map(|def| {
                let is_number = matches!(def.kind, ValueKind::Integer | ValueKind::Number);
                (def, if is_number { "35" } else { "a" })
            })
            .collect();
        assert!(lists.len() > 5, "{}", lists.len());
        lists
    }

    #[test]
    fn an_empty_entry_of_a_list_is_not_written() {
        let raw = FileState {
            kind: FileKind::Raw,
            ..jpeg()
        };
        let exif = FileState {
            exif_present: all_exif(),
            ..jpeg_with_iim()
        };
        for state in [jpeg(), exif, raw].map(flat_hierarchy) {
            for (def, item) in lists_of_texts() {
                let write =
                    |items: &[&str]| plan_with(&edited(&[(def.xmp_id, list(items))]), &state, true);
                let expected = write(&[item, item]);
                assert!(expected.args.iter().any(|arg| arg.ends_with(item)));
                for items in [
                    &[item, "", item][..],
                    &[item, " ", item],
                    &["", item, "   ", item, "\0", " "],
                ] {
                    assert_eq!(write(items), expected, "{} {items:?}", def.xmp_id);
                }
            }
        }
        // What is not only spaces is an entry.
        let plan = run(&edited(&[(KEYWORDS, list(&["a", "\t", " b"]))]), &jpeg());
        assert_eq!(
            args(&plan)[1..],
            [
                "-XMP-dc:Subject=a",
                "-XMP-dc:Subject=\t",
                "-XMP-dc:Subject= b"
            ]
        );
    }

    /// `Metadata::set` refuses a list of only spaces, but not one with other empty entries.
    #[test]
    fn a_list_with_only_empty_entries_is_written_as_a_clear() {
        let raw = FileState {
            kind: FileKind::Raw,
            ..jpeg()
        };
        let no_digest = FileState {
            digest: IimDigest::Missing,
            ..jpeg_with_iim()
        };
        for state in [jpeg(), jpeg_with_iim(), no_digest, raw] {
            for state in [flat_hierarchy(state.clone()), hierarchy_with(&["x"], state)] {
                for (def, _) in lists_of_texts() {
                    let mut empty = Metadata::new();
                    empty.set(def.xmp_id, list(&["\0", " "])).unwrap();
                    let mut cleared = Metadata::new();
                    cleared.clear(def.xmp_id).unwrap();
                    assert_eq!(
                        plan_with(&empty, &state, true),
                        plan_with(&cleared, &state, true),
                        "{} {state:?}",
                        def.xmp_id
                    );
                }
            }
        }
    }

    #[test]
    fn a_keyword_that_is_only_spaces_when_cut_is_not_written_to_iim() {
        let long = format!("{}a", " ".repeat(64));
        let iim = |keywords: &[&str], state: &FileState| -> Vec<String> {
            let plan = plan_with(&edited(&[(KEYWORDS, list(keywords))]), state, true);
            assert!(plan.args.contains(&format!("-XMP-dc:Subject={long}")));
            plan.args
                .into_iter()
                .filter(|arg| arg.starts_with("-IPTC"))
                .collect()
        };
        assert_eq!(
            iim(&["b", &long, "c"], &jpeg_with_iim()),
            [
                IIM_UTF8,
                "-IPTC:Keywords=",
                "-IPTC:Keywords=b",
                "-IPTC:Keywords=c",
                NEW_DIGEST
            ]
        );
        assert_eq!(
            iim(&[&long], &jpeg_with_iim()),
            [IIM_UTF8, "-IPTC:Keywords=", NEW_DIGEST]
        );
        // It is no value to create an IIM block for.
        assert_eq!(iim(&[&long], &jpeg()), [""; 0]);
    }

    const CONTENT_EDITOR: &str = "https://cv.iptc.org/newscodes/contentprodpartyrole/contentEditor";

    fn contributor(name: &str, role: &str) -> StructValue {
        fields(vec![
            ("Iptc4xmpExt:Name", lang_alt(&[("x-default", name)])),
            ("Iptc4xmpExt:Role", list(&[role])),
        ])
    }

    /// The Exif arguments of the plan for a JPEG whose Exif fields are `present`.
    fn exif_of(metadata: &Metadata, present: ExifPresent) -> Vec<String> {
        let state = FileState {
            exif_present: present,
            ..jpeg()
        };
        run(metadata, &state)
            .args
            .into_iter()
            .filter(|arg| arg.starts_with("-IFD0:") || arg.starts_with("-ExifIFD:"))
            .collect()
    }

    #[test]
    fn a_changed_contributor_writes_the_content_editor_to_an_existing_image_editor() {
        let metadata = edited(&[(
            CONTRIBUTOR,
            Value::StructList(vec![
                contributor("Bo", "photographer"),
                contributor("Eva", CONTENT_EDITOR),
            ]),
        )]);
        assert_eq!(exif_of(&metadata, all_exif()), ["-ExifIFD:ImageEditor=Eva"]);
    }

    #[test]
    fn a_contributor_without_content_editor_removes_image_editor() {
        let without = edited(&[(
            CONTRIBUTOR,
            Value::StructList(vec![contributor("Bo", "photographer")]),
        )]);
        assert_eq!(exif_of(&without, all_exif()), ["-ExifIFD:ImageEditor="]);

        let blank_name = edited(&[(
            CONTRIBUTOR,
            Value::StructList(vec![
                contributor("Bo", "photographer"),
                contributor("   ", CONTENT_EDITOR),
            ]),
        )]);
        assert_eq!(exif_of(&blank_name, all_exif()), ["-ExifIFD:ImageEditor="]);

        let mut cleared = Metadata::new();
        cleared
            .insert_read(
                CONTRIBUTOR,
                Value::StructList(vec![contributor("Eva", CONTENT_EDITOR)]),
                Origin::XmpEmbedded,
            )
            .unwrap();
        cleared.clear(CONTRIBUTOR).unwrap();
        assert_eq!(exif_of(&cleared, all_exif()), ["-ExifIFD:ImageEditor="]);
    }

    #[test]
    fn image_editor_is_not_created() {
        let metadata = edited(&[(
            CONTRIBUTOR,
            Value::StructList(vec![contributor("Eva", CONTENT_EDITOR)]),
        )]);
        let present = ExifPresent {
            image_editor: false,
            ..all_exif()
        };
        let plan = run(
            &metadata,
            &FileState {
                exif_present: present,
                ..jpeg()
            },
        );
        assert!(
            !plan.args.iter().any(|arg| arg.contains("ImageEditor")),
            "{:?}",
            plan.args
        );
        assert!(exif_of(&metadata, present).is_empty());
    }

    #[test]
    fn date_time_original_image_unique_id_and_gps_are_never_written() {
        let state = FileState {
            exif_present: all_exif(),
            ..jpeg()
        };
        let metadata = edited(&[
            ("photoshop:DateCreated", date("2026-11-04T10:15:30+01:00")),
            ("Iptc4xmpExt:DigImageGUID", text("guid")),
            (
                "Iptc4xmpExt:LocationCreated",
                Value::StructList(vec![fields(vec![("Iptc4xmpExt:City", text("Lund"))])]),
            ),
        ]);
        let plan = run(&metadata, &state);
        assert_eq!(
            args(&plan),
            [
                "-XMP-iptcExt:DigitalImageGUID=guid",
                "-XMP-iptcExt:LocationCreated#=[{City=Lund}]",
                "-XMP-photoshop:DateCreated=2026-11-04T10:15:30+01:00",
            ]
        );
        assert!(plan.args.iter().all(|arg| !arg.contains("ExifIFD")
            && !arg.contains("GPS")
            && !arg.contains("ImageUniqueID")));
    }

    #[test]
    fn a_deprecated_iim_property_is_not_editable() {
        let mut metadata = edited(&[("photoshop:City", text("Lund"))]);
        metadata.set("photoshop:Category", text("SPO")).unwrap();
        assert_eq!(
            plan(&metadata, &jpeg_with_iim(), WriteSettings::default()),
            Err(PlanError::NotEditable("photoshop:Category".into()))
        );
        let metadata = cleared(&["photoshop:SupplementalCategories"]);
        assert_eq!(
            plan(&metadata, &jpeg_with_iim(), WriteSettings::default()),
            Err(PlanError::NotEditable(
                "photoshop:SupplementalCategories".into()
            ))
        );
    }

    #[test]
    fn a_raw_file_gets_xmp_arguments_only() {
        let state = FileState {
            kind: FileKind::Raw,
            iim_present: true,
            iim_charset: CodedCharset::Absent,
            iim_values: vec![("photoshop:City".into(), text("Göteborg"))],
            digest: IimDigest::Missing,
            exif_present: all_exif(),
            xmp_present: XmpPresent::default(),
        };
        let mut metadata = edited(&[
            ("photoshop:City", text("Lund")),
            ("dc:creator", list(&["Anna"])),
            ("photoshop:DateCreated", date("2026-11-04")),
        ]);
        metadata.clear("dc:description").unwrap();
        let plan = plan_with(&metadata, &state, true);
        assert_eq!(
            args(&plan),
            [
                "-XMP-dc:Creator=",
                "-XMP-dc:Creator=Anna",
                "-XMP-dc:Description=",
                "-XMP-photoshop:City=Lund",
                "-XMP-photoshop:DateCreated=2026-11-04",
            ]
        );
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_line_break_asks_for_ec_and_escapes_every_argument() {
        let state = FileState {
            exif_present: all_exif(),
            ..jpeg_with_iim()
        };
        let metadata = edited(&[
            (
                "dc:description",
                lang_alt(&[("x-default", "Rad 1\nRad 2\r\nC:\\bild")]),
            ),
            ("photoshop:City", text("a\\b")),
        ]);
        let plan = run(&metadata, &state);
        assert_eq!(plan.options, ["-ec"]);
        assert_eq!(
            args(&plan),
            [
                "-XMP-dc:Description-x-default=Rad 1\\nRad 2\\r\\nC:\\\\bild",
                "-XMP-photoshop:City=a\\\\b",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:Caption-Abstract=Rad 1\\nRad 2\\r\\nC:\\\\bild",
                "-IPTC:City=a\\\\b",
                "-IPTCDigest=new",
                "-IFD0:ImageDescription=Rad 1\\nRad 2\\r\\nC:\\\\bild",
            ]
        );
        assert!(plan.args.iter().all(|arg| !arg.contains(['\n', '\r'])));
    }

    #[test]
    fn without_a_line_break_backslashes_are_not_escaped() {
        let plan = run(&edited(&[("photoshop:City", text("a\\b"))]), &jpeg());
        assert!(plan.options.is_empty());
        assert_eq!(args(&plan), ["-XMP-photoshop:City=a\\b"]);
    }

    #[test]
    fn the_digest_needs_xmp_after_the_write() {
        // Only clears and no XMP value left: IIM without XMP and without a stored checksum gets
        // no checksum.
        let mut metadata = Metadata::new();
        metadata
            .insert_read("photoshop:City", text("Lund"), Origin::Iim)
            .unwrap();
        metadata.clear("photoshop:City").unwrap();
        let plan = run(&metadata, &missing_digest());
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:City=",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=",
            ]
        );
    }

    /// City read from embedded XMP (the only XMP value) and from IIM, then cleared.
    fn city_only_cleared() -> Metadata {
        let mut metadata = Metadata::new();
        metadata
            .insert_read("photoshop:City", text("Lund"), Origin::XmpEmbedded)
            .unwrap();
        metadata.clear("photoshop:City").unwrap();
        metadata
    }

    fn iim_with_city(state: FileState) -> FileState {
        FileState {
            iim_values: vec![("photoshop:City".into(), text("Lund"))],
            ..state
        }
    }

    const CITY_CLEARED_WITH_DIGEST: [&str; 4] = [
        "-XMP-photoshop:City=",
        "-IPTC:CodedCharacterSet=UTF8",
        "-IPTC:City=",
        "-IPTCDigest=new",
    ];

    #[test]
    fn a_stored_matching_digest_is_written_again_when_no_xmp_is_left() {
        let plan = run(&city_only_cleared(), &iim_with_city(jpeg_with_iim()));
        assert_eq!(args(&plan), CITY_CLEARED_WITH_DIGEST);
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_stored_differing_digest_is_written_again_when_no_xmp_is_left() {
        let state = FileState {
            digest: IimDigest::Differs,
            ..iim_with_city(jpeg_with_iim())
        };
        let plan = run(&city_only_cleared(), &state);
        assert_eq!(args(&plan), CITY_CLEARED_WITH_DIGEST);
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn without_a_stored_digest_and_without_xmp_no_digest_is_written() {
        let plan = run(&city_only_cleared(), &iim_with_city(missing_digest()));
        assert_eq!(
            args(&plan),
            [
                "-XMP-photoshop:City=",
                "-IPTC:CodedCharacterSet=UTF8",
                "-IPTC:City=",
            ]
        );
        assert!(!plan.notices.contains(&WriteNotice::DigestNotWritten));
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_tiff_with_a_stored_digest_gets_the_digest_when_no_xmp_is_left() {
        let state = FileState {
            kind: FileKind::Tiff,
            ..iim_with_city(jpeg_with_iim())
        };
        let plan = run(&city_only_cleared(), &state);
        assert_eq!(args(&plan), CITY_CLEARED_WITH_DIGEST);
        assert!(plan.notices.is_empty());
    }

    #[test]
    fn a_plan_without_iim_is_unchanged_with_a_stored_digest() {
        // Only Rating, in a file whose XMP is otherwise empty and whose IIM is in line: no IIM
        // is written, and the checksum is written as before (IIM and XMP exist after the write).
        let mut metadata = Metadata::new();
        metadata
            .set("xmp:Rating", Value::Number("3".into()))
            .unwrap();
        for state in [jpeg_with_iim(), missing_digest()] {
            let plan = run(&metadata, &state);
            assert_eq!(args(&plan), ["-XMP-xmp:Rating=3", "-IPTCDigest=new"]);
            assert!(plan.notices.is_empty());
        }
    }

    /// URI properties are written with `#=`, without ExifTool's print conversion (T128, point 9):
    /// a PLUS code, a Digital Source Type URI, Web Statement of Rights and each Event Id; a Text
    /// property and the clearing of a list keep `=`.
    #[test]
    fn uri_values_are_written_without_print_conversion() {
        let args_of = |xmp_id: &str, value: Value| {
            let def = properties::property(xmp_id).unwrap();
            let mut args = Vec::new();
            xmp_args(def.et_xmp.unwrap(), def.kind, &value, &mut args);
            args
        };
        assert_eq!(
            args_of("plus:ModelReleaseStatus", text("MR-UMR")),
            ["-XMP-plus:ModelReleaseStatus#=MR-UMR"]
        );
        assert_eq!(
            args_of(
                "Iptc4xmpExt:DigitalSourceType",
                text("http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture")
            ),
            [
                "-XMP-iptcExt:DigitalSourceType#=http://cv.iptc.org/newscodes/digitalsourcetype/digitalCapture"
            ]
        );
        assert_eq!(
            args_of("xmpRights:WebStatement", text("https://example.com/rights")),
            ["-XMP-xmpRights:WebStatement#=https://example.com/rights"]
        );
        assert_eq!(
            args_of(
                "Iptc4xmpExt:EventId",
                list(&["https://example.com/e1", "https://example.com/e2"])
            ),
            [
                "-XMP-iptcExt:EventID=",
                "-XMP-iptcExt:EventID#=https://example.com/e1",
                "-XMP-iptcExt:EventID#=https://example.com/e2",
            ]
        );
        assert_eq!(
            args_of("photoshop:City", text("Lund")),
            ["-XMP-photoshop:City=Lund"]
        );
    }
}
