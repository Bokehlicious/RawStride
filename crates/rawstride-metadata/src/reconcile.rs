//! Reconciliation of the representations of one image (ADR 0007 §4.2, §5.1, §6.2, §6.4, §6.5,
//! §6.7, §7).
//!
//! [`reconcile`] turns what the reader (I6) found in a file into one [`Metadata`]:
//! 1. **Primary XMP** (embedded for JPEG, TIFF and DNG; the sidecar for a manufacturer RAW) is read
//!    first. A value the model refuses is reported, not dropped silently; a blank value counts as
//!    absent (§5.1).
//! 2. **IIM** (§5.1): fills a property XMP lacks. A difference is always a [`Conflict`] with both
//!    values and the rule applied by the IIM checksum: matching → XMP, differing → IIM, missing →
//!    open (the user decides). In a RAW file the IIM is camera data and only fills (§4.2, §6.4).
//! 3. **Camera XMP** inside a RAW file only fills (§4.2). Its `xmp:Rating` 0 counts as no rating:
//!    it neither fills nor gives a conflict (§4.2).
//! 4. **Exif** (§6.1, §6.2, §6.5, §6.6): Description, Copyright Notice and Creator fill a
//!    property XMP and IIM lack; a difference is a conflict. Against an IIM value the checksum decides (§6.2).
//!    ImageEditor fills an absent Contributor with one content editor; a Contributor list without a
//!    content editor, or whose content editor has another name, is a conflict that XMP wins, its
//!    Exif side the same list with the content editor added or renamed (§6.6). The Digital Image
//!    GUID only fills from ImageUniqueID.
//! 5. **Position** (§6.7): primary XMP GPS, then the first entry of Location Created, then the
//!    camera's Exif GPS. The primary XMP GPS fills or replaces the first entry's coordinates.
//!    Without usable primary XMP GPS, the camera's GPS fills missing coordinates and conflicts
//!    with differing ones. Unusable GPS is reported.
//! 6. **Date Created** (§7) is only *suggested* from the capture time (the primary XMP
//!    DateTimeOriginal when readable, ADR 0020 C2, otherwise Exif's), never inserted.
//!
//! Equality ([`same_value`]) is tested on the predicted IIM value (§5.1) "or the whole XMP text, as
//! a program that ignores the IIM limit writes it" (§5.1, T129) and, against Exif, on the shown text
//! and the first creator (§6.5). Nothing here runs ExifTool or reads a file.

use crate::date::{DateError, IptcDate};
use crate::iim;
use crate::iim_read::{IimNotice, IimValues, iim_format};
use crate::properties;
use crate::template;
use crate::value::{
    Conflict, ConflictRule, GPS_ALTITUDE, GPS_ALTITUDE_REF, GPS_LATITUDE, GPS_LONGITUDE, LangAlt,
    Metadata, Origin, Position, PositionSource, StructValue, Value, ValueError, same_coordinate,
};

/// Description, filled from and compared with Exif ImageDescription.
const DESCRIPTION: &str = "dc:description";
/// Copyright Notice, filled from and compared with Exif Copyright.
const COPYRIGHT: &str = "dc:rights";
/// Creator, filled from and compared with Exif Photographer or Artist (§6.5).
const CREATOR: &str = "dc:creator";
/// Contributor (`EntityWRole`, a list of structures): its content editor is filled from and
/// compared with Exif ImageEditor (§6.6).
const CONTRIBUTOR: &str = "Iptc4xmpExt:Contributor";
/// The Name field (Lang Alt) of a Contributor.
const CONTRIBUTOR_NAME: &str = "Iptc4xmpExt:Name";
/// The Role field (a list of texts) of a Contributor.
const CONTRIBUTOR_ROLE: &str = "Iptc4xmpExt:Role";
/// The role of the content editor (IPTC Mapping Guidelines, Exif Note on Contributor); a
/// Contributor RawStride creates gets this form (§6.6).
const CONTENT_EDITOR_ROLE: &str =
    "https://cv.iptc.org/newscodes/contentprodpartyrole/contentEditor";
/// The same role with `http://`, which counts too (§6.6).
const CONTENT_EDITOR_ROLE_HTTP: &str =
    "http://cv.iptc.org/newscodes/contentprodpartyrole/contentEditor";
/// Digital Image GUID, only filled from Exif ImageUniqueID (§6.1).
const DIGITAL_IMAGE_GUID: &str = "Iptc4xmpExt:DigImageGUID";
/// Location Created (a list of `Location` structures): GPS is compared with the first entry (§6.7).
const LOCATION_CREATED: &str = "Iptc4xmpExt:LocationCreated";
/// Date Created, only suggested from the capture time (§7, ADR 0020 C2).
const DATE_CREATED: &str = "photoshop:DateCreated";
/// Rating; a camera rating of 0 inside a RAW file counts as no rating (§4.2).
const RATING: &str = "xmp:Rating";
/// The language of the one Lang Alt entry an Exif value gives.
const X_DEFAULT: &str = "x-default";
/// The separator between the names of an Exif Artist (MWG §5.7).
const ARTIST_SEPARATOR: &str = "; ";

/// The kind of file the readings come from (ADR 0007 §4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileKind {
    Jpeg,
    Tiff,
    Dng,
    /// A manufacturer RAW (ARW, RW2, …) with an XMP sidecar.
    Raw,
}

/// The IIM checksum: ExifTool's `IPTCDigest` (stored in the file) against `CurrentIPTCDigest`
/// (computed from the IIM block) (ADR 0007 §5.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IimDigest {
    Matches,
    Differs,
    Missing,
}

/// The IIM of a file: its values (T80) and its checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IimRead {
    pub values: IimValues,
    pub digest: IimDigest,
}

/// The Exif fields the reconciliation uses, already decoded by the reader (I6). `None` when the
/// tag is missing. The three capture time fields hold the primary XMP DateTimeOriginal when it is
/// readable, with Exif's sub-seconds and offset where it has none (ADR 0020 C2, C2-Q7).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ExifFields {
    pub image_description: Option<String>,
    pub copyright: Option<String>,
    pub artist: Option<String>,
    pub photographer: Option<String>,
    pub image_editor: Option<String>,
    pub image_unique_id: Option<String>,
    pub date_time_original: Option<String>,
    pub sub_sec_time_original: Option<String>,
    pub offset_time_original: Option<String>,
    pub gps_latitude: Option<String>,
    pub gps_latitude_ref: Option<String>,
    pub gps_longitude: Option<String>,
    pub gps_longitude_ref: Option<String>,
    pub gps_altitude: Option<String>,
    pub gps_altitude_ref: Option<String>,
}

/// Everything the reader found in one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Readings {
    pub kind: FileKind,
    /// The primary XMP: embedded for JPEG, TIFF and DNG, the sidecar for `Raw`.
    pub xmp: Vec<(String, Value)>,
    /// Top-level GPS in primary XMP: altitude, altitude ref, longitude and latitude.
    pub xmp_gps: [Option<String>; 4],
    /// The XMP inside a `Raw` file (written by the camera); empty otherwise.
    pub camera_xmp: Vec<(String, Value)>,
    pub iim: Option<IimRead>,
    pub exif: ExifFields,
}

/// Something the user is told about the reconciliation.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// A notice of the IIM block (T80).
    Iim(IimNotice),
    /// A value the model refused; it was left out.
    Refused {
        property: String,
        origin: Origin,
        error: ValueError,
    },
    /// A value that could not be read; `text` is the text as read.
    Unreadable {
        property: String,
        origin: Origin,
        text: String,
    },
}

/// The result of [`reconcile`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reconciled {
    /// The values and the conflicts.
    pub metadata: Metadata,
    pub notices: Vec<Notice>,
    /// Date Created from the capture time when the file has none (§7, ADR 0020 C2). Never in
    /// `metadata`.
    pub suggested_date_created: Option<IptcDate>,
}

/// The state of the reconciliation while it runs.
struct Work {
    metadata: Metadata,
    notices: Vec<Notice>,
    raw: bool,
}

impl Work {
    /// Stores a value read from the file; a refused value gives `Notice::Refused`.
    fn insert(&mut self, property: &str, value: Value, origin: Origin) {
        if let Err(error) = self.metadata.insert_read(property, value, origin) {
            self.notices.push(Notice::Refused {
                property: property.to_string(),
                origin,
                error,
            });
        }
    }

    /// Fills an absent property from the RAW file or another secondary representation.
    fn fill(&mut self, property: &str, value: Value, origin: Origin) {
        self.insert(property, value, origin);
    }

    /// The current value and origin of a property.
    fn current(&self, property: &str) -> Option<(Value, Origin)> {
        self.metadata
            .get(property)
            .map(|stored| (stored.value.clone(), stored.origin))
    }

    fn conflict(&mut self, property: &str, values: Vec<(Origin, Value)>, rule: ConflictRule) {
        self.metadata.add_conflict(Conflict {
            property: property.to_string(),
            values,
            rule,
        });
    }
}

/// Turns the readings of one file into one [`Metadata`] (see the module comment for the order and
/// the rules).
pub fn reconcile(readings: Readings) -> Reconciled {
    let Readings {
        kind,
        xmp,
        xmp_gps,
        camera_xmp,
        iim,
        exif,
    } = readings;
    let raw = kind == FileKind::Raw;
    let mut work = Work {
        metadata: Metadata::new(),
        notices: Vec::new(),
        raw,
    };

    // 1. Primary XMP.
    let xmp_origin = if raw {
        Origin::XmpSidecar
    } else {
        Origin::XmpEmbedded
    };
    for (property, value) in xmp {
        if !is_blank_value(&value) {
            work.insert(&property, value, xmp_origin);
        }
    }

    // 2. IIM (§5.1).
    let digest = iim.as_ref().map(|read| read.digest);
    if let Some(read) = iim {
        work.notices
            .extend(read.values.notices.into_iter().map(Notice::Iim));
        for (property, value) in read.values.values {
            reconcile_iim(&mut work, &property, value, read.digest);
        }
    }

    // 3. Camera XMP (`Raw` only, §4.2).
    if raw {
        for (property, value) in camera_xmp {
            if !is_blank_value(&value) && !is_camera_no_rating(&property, &value) {
                reconcile_camera_xmp(&mut work, &property, value);
            }
        }
    }

    // 4. Exif (§6.1, §6.2, §6.5, §6.6).
    reconcile_exif(&mut work, &exif, digest);

    // 5. GPS → the coordinates of Location Created (§6.7).
    reconcile_gps(&mut work, &xmp_gps, xmp_origin, &exif);

    // 6. Date Created (§7): only a suggestion.
    let suggested_date_created = if work.metadata.get(DATE_CREATED).is_none() {
        suggest_date_created(&mut work, &exif)
    } else {
        None
    };

    Reconciled {
        metadata: work.metadata,
        notices: work.notices,
        suggested_date_created,
    }
}

/// One IIM value against the value XMP gave (§5.1; for `Raw` §4.2, §6.4).
fn reconcile_iim(work: &mut Work, property: &str, value: Value, digest: IimDigest) {
    let Some((current, origin)) = work.current(property) else {
        work.fill(property, value, Origin::Iim);
        return;
    };
    if same_value(property, &current, &value) {
        return;
    }
    let rule = if work.raw {
        ConflictRule::Xmp
    } else {
        match digest {
            IimDigest::Matches => ConflictRule::Xmp,
            IimDigest::Differs => ConflictRule::Iim,
            IimDigest::Missing => ConflictRule::Open,
        }
    };
    work.conflict(
        property,
        vec![(origin, current), (Origin::Iim, value.clone())],
        rule,
    );
    if rule == ConflictRule::Iim {
        work.insert(property, value, Origin::Iim);
    }
}

/// One value of the XMP inside a RAW file (§4.2): it only fills. A difference to the sidecar's
/// value is a conflict with rule `Xmp`, the sidecar's value kept. A value that was filled from the
/// RAW file's IIM is replaced, because XMP has precedence over IIM (§5.1); that is a conflict with
/// rule `Xmp` too.
fn reconcile_camera_xmp(work: &mut Work, property: &str, value: Value) {
    let Some((current, origin)) = work.current(property) else {
        work.fill(property, value, Origin::XmpEmbedded);
        return;
    };
    let same = match origin {
        Origin::Iim => same_value(property, &value, &current),
        _ => current == value,
    };
    if same {
        return;
    }
    work.conflict(
        property,
        vec![(origin, current), (Origin::XmpEmbedded, value.clone())],
        ConflictRule::Xmp,
    );
    if origin == Origin::Iim {
        work.insert(property, value, Origin::XmpEmbedded);
    }
}

/// True for a camera `xmp:Rating` that is a number equal to zero (`0`, `0.0`, ` 0 `): it counts as
/// no rating, so it neither fills nor gives a conflict (§4.2; owner, 2026-11-13: Sony writes 0 for
/// an unrated image). A value that is not a number is not affected.
fn is_camera_no_rating(property: &str, value: &Value) -> bool {
    property == RATING
        && matches!(value, Value::Number(text) if text.trim().parse::<f64>() == Ok(0.0))
}

/// The Exif fields (§6.1, §6.2, §6.5, §6.6).
fn reconcile_exif(work: &mut Work, exif: &ExifFields, digest: Option<IimDigest>) {
    let lang_alt = |text: &str| {
        Value::LangAlt(LangAlt::from_entries(vec![(
            X_DEFAULT.to_string(),
            text.to_string(),
        )]))
    };
    if let Some(text) = present(&exif.image_description) {
        reconcile_exif_field(work, DESCRIPTION, lang_alt(text), text, digest);
    }
    if let Some(text) = present(&exif.copyright) {
        reconcile_exif_field(work, COPYRIGHT, lang_alt(text), text, digest);
    }
    // Photographer if present, else Artist (§6.5).
    let creators = match present(&exif.photographer) {
        Some(photographer) => vec![photographer.to_string()],
        None => present(&exif.artist).map(split_artist).unwrap_or_default(),
    };
    if let Some(first) = creators.first().cloned() {
        reconcile_exif_field(work, CREATOR, Value::List(creators), &first, digest);
    }
    if let Some(name) = present(&exif.image_editor) {
        reconcile_image_editor(work, name);
    }
    // Digital Image GUID: Exif only fills; a different IPTC value is kept and is not a conflict
    // (§6.1).
    if let Some(guid) = present(&exif.image_unique_id)
        && work.metadata.get(DIGITAL_IMAGE_GUID).is_none()
    {
        work.fill(
            DIGITAL_IMAGE_GUID,
            Value::Text(guid.to_string()),
            Origin::Exif,
        );
    }
}

/// The position fields used in Location Created: signed decimal degrees as text, and the
/// altitude with its ref when they can be used.
struct GpsPosition {
    latitude: String,
    longitude: String,
    /// GPSAltitude and GPSAltitudeRef.
    altitude: Option<(String, String)>,
}

impl GpsPosition {
    fn to_position(&self, source: PositionSource) -> Option<Position> {
        Some(Position {
            latitude: decimal_text(&self.latitude)?,
            longitude: decimal_text(&self.longitude)?,
            altitude: self.altitude.as_ref().and_then(|(height, reference)| {
                if reference == "1" && finite_number(height)? == 0.0 {
                    return Some("0".to_string());
                }
                let height = decimal_text(height)?;
                Some(if reference == "1" {
                    format!("-{}", height.trim_start_matches('-'))
                } else {
                    height
                })
            }),
            source,
        })
    }
}

fn finite_number(text: &str) -> Option<f64> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
}

fn decimal_text(text: &str) -> Option<String> {
    let text = text.trim();
    let value = finite_number(text)?;
    Some(if text.contains(['e', 'E']) {
        value.to_string()
    } else {
        text.strip_prefix('+').unwrap_or(text).to_string()
    })
}

fn coordinate_text(text: &str, max: f64) -> Option<String> {
    if finite_number(text)?.abs() > max {
        return None;
    }
    decimal_text(text)
}

/// Nonnegative altitude and a usable reference. An absent XMP reference means above sea level.
fn xmp_altitude(height: Option<&str>, reference: Option<&str>) -> Option<(String, String)> {
    let height = height?;
    if finite_number(height)? < 0.0 {
        return None;
    }
    let reference = match reference.map(finite_number) {
        None | Some(Some(0.0)) => "0",
        Some(Some(1.0)) => "1",
        _ => return None,
    };
    Some((
        decimal_text(height)?.trim_start_matches('-').to_string(),
        reference.to_string(),
    ))
}

fn xmp_position(tags: &[Option<String>; 4]) -> Option<Result<GpsPosition, String>> {
    let fields = tags.each_ref().map(present);
    if fields.iter().all(Option::is_none) {
        return None;
    }
    let [height, reference, longitude, latitude] = fields;
    let position = || {
        Some(GpsPosition {
            latitude: coordinate_text(latitude?, 90.0)?,
            longitude: coordinate_text(longitude?, 180.0)?,
            altitude: xmp_altitude(height, reference),
        })
    };
    Some(position().ok_or_else(|| {
        [latitude, longitude, height, reference]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }))
}

/// The camera's position (§6.7). `None` when Exif has neither GPSLatitude nor GPSLongitude;
/// `Some(Err(text))` when it has one of them but no usable position, `text` being GPSLatitude,
/// GPSLatitudeRef, GPSLongitude and GPSLongitudeRef as read, those present, joined with a space.
fn camera_position(exif: &ExifFields) -> Option<Result<GpsPosition, String>> {
    let latitude = present(&exif.gps_latitude);
    let longitude = present(&exif.gps_longitude);
    if latitude.is_none() && longitude.is_none() {
        return None;
    }
    let latitude_ref = present(&exif.gps_latitude_ref);
    let longitude_ref = present(&exif.gps_longitude_ref);
    let position = || {
        let latitude = signed_degrees(latitude?, 90.0, latitude_ref?, "N", "S")?;
        let longitude = signed_degrees(longitude?, 180.0, longitude_ref?, "E", "W")?;
        let altitude = match (present(&exif.gps_altitude), present(&exif.gps_altitude_ref)) {
            (Some(altitude), Some(reference)) if reference == "0" || reference == "1" => {
                unsigned_number(altitude).map(|(text, _)| (text.to_string(), reference.to_string()))
            }
            _ => None,
        };
        Some(GpsPosition {
            latitude,
            longitude,
            altitude,
        })
    };
    Some(position().ok_or_else(|| {
        [latitude, latitude_ref, longitude, longitude_ref]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" ")
    }))
}

/// An unsigned Exif number: its trimmed text and value. `None` when the text starts with `+` or
/// `-` or is not a finite number.
fn unsigned_number(text: &str) -> Option<(&str, f64)> {
    let text = text.trim();
    if text.starts_with(['+', '-']) {
        return None;
    }
    let value = finite_number(text)?;
    Some((text, value))
}

/// An unsigned Exif coordinate (0 to `max`) and its ref (exactly `positive` or `negative`) as
/// signed degrees: the text with `-` in front for `negative` unless the value is 0.
fn signed_degrees(
    text: &str,
    max: f64,
    reference: &str,
    positive: &str,
    negative: &str,
) -> Option<String> {
    let (text, value) = unsigned_number(text)?;
    if !(0.0..=max).contains(&value) {
        return None;
    }
    match (reference, value) {
        (reference, _) if reference == positive => Some(text.to_string()),
        (reference, 0.0) if reference == negative => Some(text.to_string()),
        (reference, _) if reference == negative => Some(format!("-{text}")),
        _ => None,
    }
}

fn reconcile_gps(
    work: &mut Work,
    xmp: &[Option<String>; 4],
    xmp_origin: Origin,
    exif: &ExifFields,
) {
    work.metadata
        .set_has_xmp_gps(xmp.iter().any(Option::is_some));
    let xmp = report_unreadable_gps(work, xmp_position(xmp), xmp_origin);
    let camera = report_unreadable_gps(work, camera_position(exif), Origin::Exif);
    work.metadata.set_camera_position(
        camera
            .as_ref()
            .and_then(|position| position.to_position(PositionSource::Camera)),
    );
    let position = if let Some(xmp) = xmp {
        reconcile_location_gps(work, &xmp, xmp_origin);
        xmp.to_position(PositionSource::Xmp)
    } else {
        reconcile_camera_gps(work, camera.as_ref())
    };
    work.metadata.set_position(position);
}

fn report_unreadable_gps(
    work: &mut Work,
    position: Option<Result<GpsPosition, String>>,
    origin: Origin,
) -> Option<GpsPosition> {
    match position? {
        Ok(position) => Some(position),
        Err(text) => {
            work.notices.push(Notice::Unreadable {
                property: LOCATION_CREATED.to_string(),
                origin,
                text,
            });
            None
        }
    }
}

fn reconcile_camera_gps(work: &mut Work, camera: Option<&GpsPosition>) -> Option<Position> {
    let source =
        if camera.is_some_and(|position| reconcile_location_gps(work, position, Origin::Exif)) {
            PositionSource::Camera
        } else {
            PositionSource::LocationCreated
        };
    location_position(&work.metadata, source)
        .or_else(|| camera?.to_position(PositionSource::Camera))
}

fn location_position(metadata: &Metadata, source: PositionSource) -> Option<Position> {
    let Value::StructList(entries) = &metadata.get(LOCATION_CREATED)?.value else {
        return None;
    };
    let first = entries.first()?;
    let altitude = xmp_altitude(
        number_field(first, GPS_ALTITUDE),
        number_field(first, GPS_ALTITUDE_REF),
    );
    GpsPosition {
        latitude: coordinate_text(number_field(first, GPS_LATITUDE)?, 90.0)?,
        longitude: coordinate_text(number_field(first, GPS_LONGITUDE)?, 180.0)?,
        altitude,
    }
    .to_position(source)
}

/// Compares GPS with the first entry of Location Created. Returns whether coordinates were
/// added to an entry or a new entry was created. Primary XMP GPS wins a conflict. The camera's
/// GPS only fills or supplies a conflict side.
fn reconcile_location_gps(work: &mut Work, position: &GpsPosition, gps_origin: Origin) -> bool {
    let refused = work.notices.iter().any(
        |notice| matches!(notice, Notice::Refused { property, .. } if property == LOCATION_CREATED),
    );
    if refused {
        return false;
    }
    let fill = |work: &mut Work| {
        let mut entry = StructValue { fields: Vec::new() };
        set_position(&mut entry, position, true);
        sort_location_fields(&mut entry);
        work.fill(LOCATION_CREATED, Value::StructList(vec![entry]), gps_origin);
    };
    let Some((current, origin)) = work.current(LOCATION_CREATED) else {
        fill(work);
        return true;
    };
    let Value::StructList(list) = &current else {
        return false;
    };
    let Some(first) = list.first() else {
        fill(work);
        return true;
    };
    if !has_field(first, GPS_LATITUDE) && !has_field(first, GPS_LONGITUDE) {
        let keeps_altitude = has_field(first, GPS_ALTITUDE) || has_field(first, GPS_ALTITUDE_REF);
        let mut filled = list.clone();
        if let Some(entry) = filled.first_mut() {
            set_position(entry, position, !keeps_altitude);
            sort_location_fields(entry);
        }
        work.insert(LOCATION_CREATED, Value::StructList(filled), origin);
        return true;
    }
    if same_coordinates(first, position) {
        return false;
    }
    let mut gps_side = list.clone();
    if let Some(entry) = gps_side.first_mut() {
        if gps_origin != Origin::Exif && position.altitude.is_none() {
            entry
                .fields
                .retain(|(field, _)| field != GPS_ALTITUDE && field != GPS_ALTITUDE_REF);
        }
        set_position(entry, position, true);
        if gps_origin != Origin::Exif {
            sort_location_fields(entry);
        }
    }
    let replacement = Value::StructList(gps_side);
    if gps_origin != Origin::Exif {
        work.insert(LOCATION_CREATED, replacement.clone(), gps_origin);
    }
    work.conflict(
        LOCATION_CREATED,
        vec![(origin, current), (gps_origin, replacement)],
        ConflictRule::Xmp,
    );
    false
}

/// Sets the position's fields in a Location in the order GPSAltitude, GPSAltitudeRef (only with
/// `altitude` and when the position has them), GPSLongitude, GPSLatitude: in place when the
/// entry has the field, else appended.
fn set_position(entry: &mut StructValue, position: &GpsPosition, altitude: bool) {
    if altitude && let Some((height, reference)) = &position.altitude {
        set_field(entry, GPS_ALTITUDE, Value::Number(height.clone()));
        set_field(entry, GPS_ALTITUDE_REF, Value::Number(reference.clone()));
    }
    set_field(
        entry,
        GPS_LONGITUDE,
        Value::Number(position.longitude.clone()),
    );
    set_field(
        entry,
        GPS_LATITUDE,
        Value::Number(position.latitude.clone()),
    );
}

fn sort_location_fields(entry: &mut StructValue) {
    if let Some(def) = properties::struct_def("Location") {
        template::sort_fields(entry, def);
    }
}

/// Replaces the field `id` of a structure in place, or appends it.
fn set_field(entry: &mut StructValue, id: &str, value: Value) {
    match entry.fields.iter_mut().find(|(field, _)| field == id) {
        Some((_, old)) => *old = value,
        None => entry.fields.push((id.to_string(), value)),
    }
}

fn has_field(entry: &StructValue, id: &str) -> bool {
    entry.fields.iter().any(|(field, _)| field == id)
}

fn number_field<'a>(entry: &'a StructValue, id: &str) -> Option<&'a str> {
    entry.fields.iter().find_map(|(field, value)| match value {
        Value::Number(text) if field == id => Some(text.as_str()),
        _ => None,
    })
}

fn same_coordinates(entry: &StructValue, position: &GpsPosition) -> bool {
    number_field(entry, GPS_LATITUDE)
        .is_some_and(|value| same_coordinate(value, &position.latitude))
        && number_field(entry, GPS_LONGITUDE)
            .is_some_and(|value| same_coordinate(value, &position.longitude))
}

/// One "both ways" Exif field: `value` fills an absent property; `compared` is what the current
/// value is compared with ([`same_value`] against Exif: the shown text, or the first creator).
fn reconcile_exif_field(
    work: &mut Work,
    property: &str,
    value: Value,
    compared: &str,
    digest: Option<IimDigest>,
) {
    let Some((current, origin)) = work.current(property) else {
        work.fill(property, value, Origin::Exif);
        return;
    };
    if same_value(property, &current, &Value::Text(compared.to_string())) {
        return;
    }
    // XMP has precedence (§6.2); in a RAW file Exif is camera data (§6.4). Against IIM the
    // checksum decides: differing → IIM, matching or missing → Exif (§6.2, MWG §4.2.3.3).
    let rule = match (work.raw, origin) {
        (false, Origin::Iim) => match digest {
            Some(IimDigest::Differs) => ConflictRule::Iim,
            _ => ConflictRule::Exif,
        },
        _ => ConflictRule::Xmp,
    };
    work.conflict(
        property,
        vec![(origin, current), (Origin::Exif, value.clone())],
        rule,
    );
    if rule == ConflictRule::Exif {
        work.insert(property, value, Origin::Exif);
    }
}

/// Exif ImageEditor against Contributor (§6.6): `name` fills an absent Contributor with one
/// content editor. A Contributor list whose content editor has the name `name` (exact text) gives
/// nothing. Otherwise it is a conflict with rule `Xmp` (§6.2; in a RAW file Exif is camera data,
/// §6.4, so also `Xmp`) and the stored value is kept; its Exif side is the current list with a
/// content editor appended when it has none, or with only the content editor's Name changed (its
/// `x-default`, the other languages kept, Q7). A value that is not a list of structures gives
/// nothing.
fn reconcile_image_editor(work: &mut Work, name: &str) {
    let Some((current, origin)) = work.current(CONTRIBUTOR) else {
        work.fill(
            CONTRIBUTOR,
            Value::StructList(vec![new_content_editor(name)]),
            Origin::Exif,
        );
        return;
    };
    let Value::StructList(list) = &current else {
        return;
    };
    let mut exif_side = list.clone();
    match content_editor_index(list) {
        Some(index) => {
            if content_editor_name(list) == Some(name) {
                return;
            }
            let Some(editor) = exif_side.get_mut(index) else {
                return;
            };
            if set_contributor_name(editor, name).is_err() {
                return;
            }
        }
        None => exif_side.push(new_content_editor(name)),
    }
    work.conflict(
        CONTRIBUTOR,
        vec![
            (origin, current),
            (Origin::Exif, Value::StructList(exif_side)),
        ],
        ConflictRule::Xmp,
    );
}

/// A Contributor with the Name `name` (only `x-default`) and the content editor role (§6.6).
fn new_content_editor(name: &str) -> StructValue {
    StructValue {
        fields: vec![
            (CONTRIBUTOR_NAME.to_string(), x_default_lang_alt(name)),
            (
                CONTRIBUTOR_ROLE.to_string(),
                Value::List(vec![CONTENT_EDITOR_ROLE.to_string()]),
            ),
        ],
    }
}

/// A Lang Alt with only `x-default` = `text`.
fn x_default_lang_alt(text: &str) -> Value {
    Value::LangAlt(LangAlt::from_entries(vec![(
        X_DEFAULT.to_string(),
        text.to_string(),
    )]))
}

/// Sets the `x-default` of a Contributor's Name to `name`, keeping its other languages (Q7). A
/// Contributor without a Name gets one as its first field; a Name that is not a Lang Alt is
/// replaced. An error only for a blank `name` ([`LangAlt::set_default`]).
fn set_contributor_name(contributor: &mut StructValue, name: &str) -> Result<(), ValueError> {
    match contributor
        .fields
        .iter_mut()
        .find(|(id, _)| id == CONTRIBUTOR_NAME)
    {
        Some((_, Value::LangAlt(lang_alt))) => lang_alt.set_default(name),
        Some((_, other)) => {
            *other = x_default_lang_alt(name);
            Ok(())
        }
        None => {
            contributor
                .fields
                .insert(0, (CONTRIBUTOR_NAME.to_string(), x_default_lang_alt(name)));
            Ok(())
        }
    }
}

/// The index of the content editor of a Contributor list (§6.6): the **first** structure whose
/// Role holds the content editor URI, `https://` or `http://` (exact text otherwise).
pub(crate) fn content_editor_index(contributors: &[StructValue]) -> Option<usize> {
    contributors.iter().position(|contributor| {
        contributor.fields.iter().any(|(id, value)| {
            id == CONTRIBUTOR_ROLE
                && matches!(value, Value::List(roles) if roles.iter().any(|role| {
                    role == CONTENT_EDITOR_ROLE || role == CONTENT_EDITOR_ROLE_HTTP
                }))
        })
    })
}

/// The name of the content editor of a Contributor list (§6.6): the shown text of its Name
/// (`x-default`, or else the first entry). `None` without a content editor, `Some("")` for one
/// without a Name.
pub(crate) fn content_editor_name(contributors: &[StructValue]) -> Option<&str> {
    let editor = contributors.get(content_editor_index(contributors)?)?;
    let name = editor.fields.iter().find_map(|(id, value)| match value {
        Value::LangAlt(lang_alt) if id == CONTRIBUTOR_NAME => Some(shown_text(lang_alt)),
        _ => None,
    });
    Some(name.unwrap_or(""))
}

/// Date Created from DateTimeOriginal, SubSecTimeOriginal and OffsetTimeOriginal (§7). An empty
/// date gives `None`; an invalid one gives `Notice::Unreadable` with the three texts as read,
/// joined with a space.
fn suggest_date_created(work: &mut Work, exif: &ExifFields) -> Option<IptcDate> {
    let date_time = exif.date_time_original.as_deref()?;
    let subsec = exif.sub_sec_time_original.as_deref();
    let offset = exif.offset_time_original.as_deref();
    match IptcDate::from_exif(date_time, subsec, offset) {
        Ok(date) => Some(date),
        Err(DateError::Empty) => None,
        Err(DateError::Invalid(_)) => {
            let text = [Some(date_time), subsec, offset]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" ");
            work.notices.push(Notice::Unreadable {
                property: DATE_CREATED.to_string(),
                origin: Origin::Exif,
                text,
            });
            None
        }
    }
}

/// The text of a field, `None` when it is missing or blank (§5.1, T79).
fn present(field: &Option<String>) -> Option<&str> {
    field.as_deref().filter(|text| !iim::is_blank(text))
}

/// True for a value without content (§5.1, T79 `is_blank`): a blank text or number, a Lang Alt
/// whose entries are all blank, a list whose items are all blank. Such a value counts as absent.
pub(crate) fn is_blank_value(value: &Value) -> bool {
    match value {
        Value::Text(text) | Value::Number(text) => iim::is_blank(text),
        Value::LangAlt(lang_alt) => lang_alt
            .entries()
            .iter()
            .all(|(_, text)| iim::is_blank(text)),
        Value::List(items) => items.iter().all(|item| iim::is_blank(item)),
        Value::Date(_) | Value::Struct(_) | Value::StructList(_) => false,
    }
}

/// True when two values of the property `xmp_id` are the same for the reconciliation. `a` is the
/// value in the model (XMP, or IIM when XMP lacks it), `b` the value it is compared with.
///
/// **Against IIM** (ADR 0007 §5.1), `b` is the value read from IIM and the comparison is on the
/// IIM value RawStride would write from `a`:
/// - `Text` and `Number`: [`iim::predict`] of `a` with [`iim_format`] and the property's byte limit,
///   against `b` ([`iim::same_as_predicted`]). The prefix of 2:04 and 2:12 is removed from the
///   prediction, because the IIM value was read without it (T80). `b` is also the same when it
///   equals the prediction without the byte limit: "or the whole XMP text, as a program that
///   ignores the IIM limit writes it" (§5.1, T129; Photo Mechanic writes a whole 2191-byte
///   Description to 2:120). A text cut anywhere else is still different;
/// - Lang Alt: by the shown text ([`LangAlt::display`]) through the same prediction as `Text`, so
///   a Title cut to 64 bytes in 2:05 is not a conflict;
/// - `List`: item by item in order, as `Text`; the lengths must be equal;
/// - `Date`: by [`IptcDate::to_iim`] (2:55 and 2:60 both equal).
///
/// **Against Exif** (§6.5), `b` is a `Text`: the Exif text for Description and Copyright Notice, the
/// first name of Photographer or Artist for Creator. A Lang Alt is compared by its shown text, a
/// list by its **first** item (RawStride writes only the first creator, so `["A", "B"]` against
/// Artist `A` is the same).
///
/// Text equality is exact: no trimming and no case folding. Any other pair is compared as it is.
pub fn same_value(xmp_id: &str, a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Text(a), Value::Text(b)) | (Value::Number(a), Value::Number(b)) => {
            same_on_prediction(xmp_id, a, b)
        }
        (Value::LangAlt(a), Value::LangAlt(b)) => {
            same_on_prediction(xmp_id, shown_text(a), shown_text(b))
        }
        (Value::List(a), Value::List(b)) => {
            a.len() == b.len()
                && a.iter()
                    .zip(b)
                    .all(|(a, b)| same_on_prediction(xmp_id, a, b))
        }
        (Value::Date(a), Value::Date(b)) => a.to_iim() == b.to_iim(),
        // Against Exif.
        (Value::LangAlt(a), Value::Text(b)) => shown_text(a) == b.as_str(),
        (Value::List(a), Value::Text(b)) => a.first() == Some(b),
        _ => a == b,
    }
}

/// The text a Lang Alt shows, `""` without entries.
fn shown_text(lang_alt: &LangAlt) -> &str {
    lang_alt.display().map_or("", |(text, _)| text)
}

/// True when the IIM value `actual` (read without its prefix) is what RawStride would write from
/// the XMP text `xmp` (§5.1–§5.3), or the whole XMP text as a program that ignores the IIM byte
/// limit writes it (§5.1, T129): the same prediction without `max_bytes`.
fn same_on_prediction(xmp_id: &str, xmp: &str, actual: &str) -> bool {
    let format = iim_format(xmp_id);
    let max_bytes = properties::property(xmp_id)
        .and_then(|def| def.iim)
        .and_then(|dataset| dataset.max_bytes);
    let same = |max_bytes: Option<u16>| {
        let predicted = iim::predict(xmp, format, max_bytes);
        let without_prefix = iim::Predicted {
            value: iim::strip_prefix(&predicted.value, format).to_string(),
            truncated: predicted.truncated,
        };
        iim::same_as_predicted(actual, &without_prefix)
    };
    same(max_bytes) || (max_bytes.is_some() && same(None))
}

/// Splits an Exif Artist into names (MWG §5.7): names are separated by `"; "`; a name in double
/// quotes may contain `"; "`, and inside the quotes a doubled quote `""` stands for one quote. A
/// name that does not start with a quote is taken as it is up to the next `"; "` (it may contain
/// `;` and quotes). Blank names are dropped.
pub fn split_artist(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    loop {
        let (name, next) = match rest.strip_prefix('"') {
            Some(quoted) => read_quoted(quoted),
            None => match rest.split_once(ARTIST_SEPARATOR) {
                Some((name, next)) => (name.to_string(), Some(next)),
                None => (rest.to_string(), None),
            },
        };
        if !iim::is_blank(&name) {
            names.push(name);
        }
        match next {
            Some(next) => rest = next,
            None => break,
        }
    }
    names
}

/// Reads a quoted name (the text after its opening quote) up to the closing quote and the next
/// separator. Returns the name and the text after the separator (`None` at the end). Text between
/// the closing quote and the separator is kept as it is; without a closing quote the name runs to
/// the end.
fn read_quoted(text: &str) -> (String, Option<&str>) {
    let mut name = String::new();
    let mut chars = text.char_indices().peekable();
    while let Some((index, c)) = chars.next() {
        if c != '"' {
            name.push(c);
            continue;
        }
        if chars.next_if(|&(_, next)| next == '"').is_some() {
            name.push('"');
            continue;
        }
        let after = text.get(index + c.len_utf8()..).unwrap_or("");
        return match after.split_once(ARTIST_SEPARATOR) {
            Some((tail, next)) => {
                name.push_str(tail);
                (name, Some(next))
            }
            None => {
                name.push_str(after);
                (name, None)
            }
        };
    }
    (name, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::date::{Time, Zone};
    use crate::iim::CodedCharset;

    const CITY: &str = "photoshop:City";

    fn text(s: &str) -> Value {
        Value::Text(s.to_string())
    }

    fn list(items: &[&str]) -> Value {
        Value::List(items.iter().map(|s| s.to_string()).collect())
    }

    fn lang_alt(entries: &[(&str, &str)]) -> Value {
        Value::LangAlt(LangAlt::from_entries(
            entries
                .iter()
                .map(|(l, t)| (l.to_string(), t.to_string()))
                .collect(),
        ))
    }

    fn x_default(s: &str) -> Value {
        lang_alt(&[("x-default", s)])
    }

    fn values(entries: &[(&str, Value)]) -> Vec<(String, Value)> {
        entries
            .iter()
            .map(|(id, v)| (id.to_string(), v.clone()))
            .collect()
    }

    fn iim(entries: &[(&str, Value)], digest: IimDigest) -> Option<IimRead> {
        Some(IimRead {
            values: IimValues {
                values: values(entries),
                charset: CodedCharset::Utf8,
                notices: Vec::new(),
            },
            digest,
        })
    }

    fn readings(kind: FileKind) -> Readings {
        Readings {
            kind,
            xmp: Vec::new(),
            xmp_gps: Default::default(),
            camera_xmp: Vec::new(),
            iim: None,
            exif: ExifFields::default(),
        }
    }

    fn jpeg(xmp: &[(&str, Value)], iim_values: Option<IimRead>) -> Readings {
        Readings {
            xmp: values(xmp),
            iim: iim_values,
            ..readings(FileKind::Jpeg)
        }
    }

    fn value_of(result: &Reconciled, id: &str) -> Option<(Value, Origin)> {
        result
            .metadata
            .get(id)
            .map(|stored| (stored.value.clone(), stored.origin))
    }

    fn conflicts_of<'a>(result: &'a Reconciled, id: &str) -> Vec<&'a Conflict> {
        result
            .metadata
            .conflicts()
            .iter()
            .filter(|c| c.property == id)
            .collect()
    }

    fn date(year: u16, month: u8, day: u8, time: Option<Time>) -> IptcDate {
        IptcDate {
            year,
            month: Some(month),
            day: Some(day),
            time,
        }
    }

    fn time(zone: Option<Zone>) -> Time {
        Time {
            hour: 10,
            minute: 15,
            second: Some(30),
            fraction: None,
            zone,
        }
    }

    // --- The three checksum cases ---

    fn city_case(digest: IimDigest) -> Reconciled {
        reconcile(jpeg(
            &[(CITY, text("Göteborg"))],
            iim(&[(CITY, text("Malmö"))], digest),
        ))
    }

    #[test]
    fn matching_checksum_keeps_xmp_with_a_conflict_of_rule_xmp() {
        let result = city_case(IimDigest::Matches);
        assert_eq!(
            value_of(&result, CITY),
            Some((text("Göteborg"), Origin::XmpEmbedded))
        );
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CITY.into(),
                values: vec![
                    (Origin::XmpEmbedded, text("Göteborg")),
                    (Origin::Iim, text("Malmö"))
                ],
                rule: ConflictRule::Xmp,
            }]
        );
    }

    #[test]
    fn differing_checksum_uses_iim_with_a_conflict_of_rule_iim() {
        let result = city_case(IimDigest::Differs);
        assert_eq!(value_of(&result, CITY), Some((text("Malmö"), Origin::Iim)));
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CITY.into(),
                values: vec![
                    (Origin::XmpEmbedded, text("Göteborg")),
                    (Origin::Iim, text("Malmö"))
                ],
                rule: ConflictRule::Iim,
            }]
        );
    }

    #[test]
    fn missing_checksum_keeps_xmp_with_an_open_conflict() {
        let result = city_case(IimDigest::Missing);
        assert_eq!(
            value_of(&result, CITY),
            Some((text("Göteborg"), Origin::XmpEmbedded))
        );
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CITY.into(),
                values: vec![
                    (Origin::XmpEmbedded, text("Göteborg")),
                    (Origin::Iim, text("Malmö"))
                ],
                rule: ConflictRule::Open,
            }]
        );
    }

    // --- Equality on the prediction ---

    fn no_conflict(xmp: (&str, Value), iim_value: Value) -> bool {
        let result = reconcile(jpeg(
            &[(xmp.0, xmp.1.clone())],
            iim(&[(xmp.0, iim_value)], IimDigest::Missing),
        ));
        assert_eq!(value_of(&result, xmp.0).map(|(v, _)| v), Some(xmp.1));
        result.metadata.conflicts().is_empty()
    }

    #[test]
    fn a_city_cut_to_the_iim_limit_is_not_a_conflict() {
        let long = "Abcdefghijklmnopqrstuvwxyzåäöabcdefgh"; // 40 bytes
        assert_eq!(long.len(), 40);
        let (cut, truncated) = iim::truncate_utf8(long, 32);
        assert!(truncated);
        assert!(no_conflict((CITY, text(long)), text(cut)));
    }

    #[test]
    fn a_genre_read_without_its_prefix_equals_the_xmp_genre() {
        assert!(no_conflict(
            ("Iptc4xmpCore:IntellectualGenre", text("Feature")),
            text("Feature"),
        ));
    }

    #[test]
    fn a_description_is_compared_by_its_shown_text() {
        assert!(no_conflict(
            (DESCRIPTION, lang_alt(&[("x-default", "A"), ("sv", "B")])),
            x_default("A"),
        ));
    }

    const TITLE: &str = "dc:title";

    /// 63 ASCII bytes, `å` (bytes 63–64) and 5 more: 70 bytes, so the 64-byte limit of 2:05 cuts
    /// before `å`, not at byte 64.
    fn long_title() -> String {
        format!("{}å{}", "a".repeat(63), "b".repeat(5))
    }

    #[test]
    fn a_title_cut_to_the_iim_limit_is_not_a_conflict_for_any_checksum() {
        let long = long_title();
        assert_eq!(long.len(), 70);
        let (cut, truncated) = iim::truncate_utf8(&long, 64);
        assert!(truncated);
        assert_eq!(cut.len(), 63);
        for digest in [IimDigest::Matches, IimDigest::Differs, IimDigest::Missing] {
            let result = reconcile(jpeg(
                &[(TITLE, x_default(&long))],
                iim(&[(TITLE, x_default(cut))], digest),
            ));
            assert!(result.metadata.conflicts().is_empty(), "{digest:?}");
            assert_eq!(
                value_of(&result, TITLE),
                Some((x_default(&long), Origin::XmpEmbedded)),
                "{digest:?}"
            );
        }
    }

    #[test]
    fn a_description_cut_to_the_iim_limit_is_not_a_conflict() {
        let long = "ä".repeat(1001); // 2002 bytes
        let (cut, truncated) = iim::truncate_utf8(&long, 2000);
        assert!(truncated);
        assert!(no_conflict((DESCRIPTION, x_default(&long)), x_default(cut)));
    }

    #[test]
    fn a_really_different_title_is_still_a_conflict() {
        assert!(!no_conflict(
            (TITLE, x_default("Solnedgång")),
            x_default("Soluppgång"),
        ));
        let long = long_title();
        assert!(!no_conflict(
            (TITLE, x_default(&long)),
            x_default(&"c".repeat(63)),
        ));
    }

    #[test]
    fn keywords_in_another_order_are_a_conflict() {
        assert!(!no_conflict(
            ("dc:subject", list(&["ett", "två"])),
            list(&["två", "ett"]),
        ));
    }

    #[test]
    fn a_zone_less_xmp_date_equals_iim_without_time_created() {
        let xmp = Value::Date(date(2026, 11, 4, Some(time(None))));
        let iim_date = Value::Date(date(2026, 11, 4, None));
        assert!(no_conflict((DATE_CREATED, xmp), iim_date));
    }

    #[test]
    fn an_xmp_date_with_a_known_zone_differs_from_iim_without_time_created() {
        let xmp = Value::Date(date(2026, 11, 4, Some(time(Some(Zone::Offset(60))))));
        let iim_date = Value::Date(date(2026, 11, 4, None));
        assert!(!no_conflict((DATE_CREATED, xmp), iim_date));
    }

    #[test]
    fn subject_codes_read_without_their_prefix_equal_the_xmp_codes() {
        assert!(same_value(
            "Iptc4xmpCore:SubjectCode",
            &list(&["04000000"]),
            &list(&["04000000"]),
        ));
    }

    #[test]
    fn text_equality_is_exact() {
        assert!(!same_value(CITY, &text("Lund"), &text("lund")));
        assert!(!same_value(CITY, &text("Lund"), &text("Lund ")));
    }

    // --- An IIM value equal to the whole XMP text (§5.1, T129) ---

    /// A text of exactly `bytes` bytes with Swedish letters, longer than the IIM limit it is used
    /// with.
    fn long_swedish(bytes: usize) -> String {
        let mut text = String::new();
        while text.len() + "Båtar vid ön, ängen på Åland. ".len() <= bytes {
            text.push_str("Båtar vid ön, ängen på Åland. ");
        }
        while text.len() < bytes {
            text.push('x');
        }
        text
    }

    #[test]
    fn a_whole_over_limit_description_in_iim_is_not_a_conflict_for_any_checksum() {
        // As Photo Mechanic writes it in the level-C sample PM-jpg.JPG (T127).
        let long = long_swedish(2191);
        assert_eq!(long.len(), 2191);
        assert!(long.contains('å') && long.contains('ä') && long.contains('ö'));
        for digest in [IimDigest::Missing, IimDigest::Matches, IimDigest::Differs] {
            let result = reconcile(jpeg(
                &[(DESCRIPTION, x_default(&long))],
                iim(&[(DESCRIPTION, x_default(&long))], digest),
            ));
            assert!(result.metadata.conflicts().is_empty(), "{digest:?}");
            assert_eq!(
                value_of(&result, DESCRIPTION),
                Some((x_default(&long), Origin::XmpEmbedded)),
                "{digest:?}"
            );
        }
    }

    #[test]
    fn a_whole_over_limit_city_in_iim_is_not_a_conflict() {
        let long = long_swedish(40);
        assert!(long.len() > 32);
        assert!(no_conflict((CITY, text(&long)), text(&long)));
    }

    #[test]
    fn a_whole_over_limit_keyword_in_iim_is_not_a_conflict() {
        let long = long_swedish(70);
        assert!(long.len() > 64);
        assert!(no_conflict(
            ("dc:subject", list(&["hav", long.as_str()])),
            list(&["hav", long.as_str()]),
        ));
    }

    #[test]
    fn an_over_limit_description_cut_elsewhere_or_changed_after_the_limit_is_a_conflict() {
        let long = long_swedish(2191);
        // Cut neither at the limit (2000) nor whole.
        let (cut, truncated) = iim::truncate_utf8(&long, 2100);
        assert!(truncated);
        assert!(cut.len() > 2000);
        assert!(!no_conflict(
            (DESCRIPTION, x_default(&long)),
            x_default(cut)
        ));
        // One character changed after byte 2000.
        let mut changed = long.clone();
        changed.pop();
        changed.push('y');
        assert_ne!(changed, long);
        assert_eq!(changed.get(..2000), long.get(..2000));
        let result = reconcile(jpeg(
            &[(DESCRIPTION, x_default(&long))],
            iim(&[(DESCRIPTION, x_default(&changed))], IimDigest::Missing),
        ));
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: DESCRIPTION.into(),
                values: vec![
                    (Origin::XmpEmbedded, x_default(&long)),
                    (Origin::Iim, x_default(&changed))
                ],
                rule: ConflictRule::Open,
            }]
        );
    }

    #[test]
    fn same_value_of_over_limit_texts_is_exact_after_the_limit() {
        let long = long_swedish(2191);
        let mut changed = long.clone();
        changed.pop();
        changed.push('y');
        assert!(same_value(
            DESCRIPTION,
            &x_default(&long),
            &x_default(&long)
        ));
        assert!(!same_value(
            DESCRIPTION,
            &x_default(&long),
            &x_default(&changed)
        ));
        let city = long_swedish(40);
        let mut other_city = city.clone();
        other_city.pop();
        other_city.push('y');
        assert!(same_value(CITY, &text(&city), &text(&city)));
        assert!(!same_value(CITY, &text(&city), &text(&other_city)));
    }

    // --- IIM fills ---

    #[test]
    fn iim_fills_a_property_xmp_lacks_without_a_conflict() {
        let result = reconcile(jpeg(&[], iim(&[(CITY, text("Malmö"))], IimDigest::Matches)));
        assert_eq!(value_of(&result, CITY), Some((text("Malmö"), Origin::Iim)));
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn a_blank_xmp_text_counts_as_absent() {
        let result = reconcile(jpeg(
            &[(CITY, text("  \0"))],
            iim(&[(CITY, text("Malmö"))], IimDigest::Missing),
        ));
        assert_eq!(value_of(&result, CITY), Some((text("Malmö"), Origin::Iim)));
        assert!(result.metadata.conflicts().is_empty());
    }

    // --- Exif ---

    #[test]
    fn exif_fills_description_copyright_and_creator() {
        let result = reconcile(Readings {
            exif: ExifFields {
                image_description: Some("Solnedgång".into()),
                copyright: Some("© 2026".into()),
                artist: Some("A; B".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            value_of(&result, DESCRIPTION),
            Some((x_default("Solnedgång"), Origin::Exif))
        );
        assert_eq!(
            value_of(&result, COPYRIGHT),
            Some((x_default("© 2026"), Origin::Exif))
        );
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["A", "B"]), Origin::Exif))
        );
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn photographer_wins_over_artist() {
        let result = reconcile(Readings {
            exif: ExifFields {
                artist: Some("A; B".into()),
                photographer: Some("P; Q".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["P; Q"]), Origin::Exif))
        );
    }

    #[test]
    fn blank_exif_fields_count_as_absent() {
        let result = reconcile(Readings {
            exif: ExifFields {
                image_description: Some("   ".into()),
                photographer: Some(" ".into()),
                artist: Some("A".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(value_of(&result, DESCRIPTION), None);
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["A"]), Origin::Exif))
        );
    }

    #[test]
    fn split_artist_follows_mwg_5_7() {
        assert_eq!(split_artist("A; B"), ["A", "B"]);
        assert_eq!(split_artist("\"Smith; J\"; B"), ["Smith; J", "B"]);
        assert_eq!(split_artist("\"Say \"\"hi\"\"\"; B"), ["Say \"hi\"", "B"]);
    }

    #[test]
    fn split_artist_reads_the_mwg_examples() {
        assert_eq!(
            split_artist(
                "Camera owner, John Smith; Photographer, Michael Brown; Image creator, Ken James"
            ),
            [
                "Camera owner, John Smith",
                "Photographer, Michael Brown",
                "Image creator, Ken James"
            ]
        );
        assert_eq!(
            split_artist(
                "first; with;semicolon; \"with; semicolon-space\"; \"with; semicolon-space and \
                 \"\"quotes\"\"\"; non-leading \"quotes\"; \"\"\"leading\"\" and non-leading \
                 \"\"quotes\"\"\"; last"
            ),
            [
                "first",
                "with;semicolon",
                "with; semicolon-space",
                "with; semicolon-space and \"quotes\"",
                "non-leading \"quotes\"",
                "\"leading\" and non-leading \"quotes\"",
                "last"
            ]
        );
    }

    #[test]
    fn split_artist_drops_blank_names_and_never_panics() {
        assert_eq!(split_artist(""), Vec::<String>::new());
        assert_eq!(split_artist("A; ; B; "), ["A", "B"]);
        assert_eq!(split_artist("\"unterminated; x"), ["unterminated; x"]);
        assert_eq!(split_artist("\"a\"b; c"), ["ab", "c"]);
        assert_eq!(split_artist("\"å\"; \"\""), ["å"]);
    }

    fn creator_against_artist(xmp_creator: Value, artist: &str) -> Reconciled {
        reconcile(Readings {
            xmp: values(&[(CREATOR, xmp_creator)]),
            exif: ExifFields {
                artist: Some(artist.into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        })
    }

    #[test]
    fn only_the_first_creator_is_compared_with_artist() {
        let result = creator_against_artist(list(&["A", "B"]), "A");
        assert!(result.metadata.conflicts().is_empty());
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["A", "B"]), Origin::XmpEmbedded))
        );
    }

    #[test]
    fn a_different_artist_is_a_conflict_and_xmp_is_kept() {
        let result = creator_against_artist(list(&["A", "B"]), "C");
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CREATOR.into(),
                values: vec![
                    (Origin::XmpEmbedded, list(&["A", "B"])),
                    (Origin::Exif, list(&["C"]))
                ],
                rule: ConflictRule::Xmp,
            }]
        );
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["A", "B"]), Origin::XmpEmbedded))
        );
    }

    fn iim_creator_against_artist(digest: IimDigest) -> Reconciled {
        reconcile(Readings {
            iim: iim(&[(CREATOR, list(&["I"]))], digest),
            exif: ExifFields {
                artist: Some("E".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        })
    }

    #[test]
    fn exif_wins_over_iim_when_the_checksum_matches_or_is_missing() {
        for digest in [IimDigest::Matches, IimDigest::Missing] {
            let result = iim_creator_against_artist(digest);
            assert_eq!(
                value_of(&result, CREATOR),
                Some((list(&["E"]), Origin::Exif)),
                "{digest:?}"
            );
            assert_eq!(
                result.metadata.conflicts(),
                [Conflict {
                    property: CREATOR.into(),
                    values: vec![(Origin::Iim, list(&["I"])), (Origin::Exif, list(&["E"]))],
                    rule: ConflictRule::Exif,
                }],
                "{digest:?}"
            );
        }
    }

    #[test]
    fn iim_is_kept_against_exif_when_the_checksum_differs() {
        let result = iim_creator_against_artist(IimDigest::Differs);
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["I"]), Origin::Iim))
        );
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CREATOR.into(),
                values: vec![(Origin::Iim, list(&["I"])), (Origin::Exif, list(&["E"]))],
                rule: ConflictRule::Iim,
            }]
        );
    }

    #[test]
    fn a_description_from_xmp_against_exif_is_compared_by_its_shown_text() {
        let same = reconcile(Readings {
            xmp: values(&[(DESCRIPTION, lang_alt(&[("x-default", "A"), ("sv", "B")]))]),
            exif: ExifFields {
                image_description: Some("A".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert!(same.metadata.conflicts().is_empty());

        let different = reconcile(Readings {
            xmp: values(&[(DESCRIPTION, x_default("A"))]),
            exif: ExifFields {
                image_description: Some("B".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            different.metadata.conflicts(),
            [Conflict {
                property: DESCRIPTION.into(),
                values: vec![
                    (Origin::XmpEmbedded, x_default("A")),
                    (Origin::Exif, x_default("B"))
                ],
                rule: ConflictRule::Xmp,
            }]
        );
    }

    #[test]
    fn the_guid_fills_from_image_unique_id() {
        let result = reconcile(Readings {
            exif: ExifFields {
                image_unique_id: Some("0123456789abcdef".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            value_of(&result, DIGITAL_IMAGE_GUID),
            Some((text("0123456789abcdef"), Origin::Exif))
        );
    }

    #[test]
    fn a_different_xmp_guid_is_kept_without_a_conflict() {
        let result = reconcile(Readings {
            xmp: values(&[(DIGITAL_IMAGE_GUID, text("xmp-guid"))]),
            exif: ExifFields {
                image_unique_id: Some("exif-guid".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            value_of(&result, DIGITAL_IMAGE_GUID),
            Some((text("xmp-guid"), Origin::XmpEmbedded))
        );
        assert!(result.metadata.conflicts().is_empty());
    }

    // Exif GPS → Location Created (§6.7). "The position" is 33.9 S, 151.2 W, so the sign is
    // tested.

    const LOCATION_CITY: &str = "Iptc4xmpExt:City";

    fn entry(fields: &[(&str, Value)]) -> StructValue {
        StructValue {
            fields: values(fields),
        }
    }

    fn locations(list: Vec<StructValue>) -> Value {
        Value::StructList(list)
    }

    fn gps(
        latitude: Option<&str>,
        latitude_ref: Option<&str>,
        longitude: Option<&str>,
        longitude_ref: Option<&str>,
    ) -> ExifFields {
        ExifFields {
            gps_latitude: latitude.map(Into::into),
            gps_latitude_ref: latitude_ref.map(Into::into),
            gps_longitude: longitude.map(Into::into),
            gps_longitude_ref: longitude_ref.map(Into::into),
            ..ExifFields::default()
        }
    }

    /// The position, with altitude 12.5 ref `0` when `altitude`.
    fn position(altitude: bool) -> ExifFields {
        let mut exif = gps(Some("33.9"), Some("S"), Some("151.2"), Some("W"));
        if altitude {
            exif.gps_altitude = Some("12.5".into());
            exif.gps_altitude_ref = Some("0".into());
        }
        exif
    }

    fn gps_against(kind: FileKind, xmp: Option<Value>, exif: ExifFields) -> Reconciled {
        reconcile(Readings {
            xmp: xmp.map_or_else(Vec::new, |value| values(&[(LOCATION_CREATED, value)])),
            exif,
            ..readings(kind)
        })
    }

    /// The one Location Created conflict's rule and Exif side.
    fn location_conflict(result: &Reconciled) -> (ConflictRule, Value) {
        let conflicts = conflicts_of(result, LOCATION_CREATED);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        let conflict = conflicts[0];
        assert_eq!(conflict.values.len(), 2);
        assert_eq!(conflict.values[1].0, Origin::Exif);
        (conflict.rule, conflict.values[1].1.clone())
    }

    fn coordinates() -> [(&'static str, Value); 2] {
        [
            (GPS_LONGITUDE, number("-151.2")),
            (GPS_LATITUDE, number("-33.9")),
        ]
    }

    fn coordinates_with_altitude() -> [(&'static str, Value); 4] {
        [
            (GPS_ALTITUDE, number("12.5")),
            (GPS_ALTITUDE_REF, number("0")),
            (GPS_LONGITUDE, number("-151.2")),
            (GPS_LATITUDE, number("-33.9")),
        ]
    }

    fn xmp_gps_against(
        kind: FileKind,
        tags: [Option<&str>; 4],
        location: Option<Value>,
        exif: ExifFields,
    ) -> Reconciled {
        reconcile(Readings {
            xmp: location.map_or_else(Vec::new, |value| values(&[(LOCATION_CREATED, value)])),
            xmp_gps: tags.map(|text| text.map(str::to_string)),
            exif,
            ..readings(kind)
        })
    }

    fn expected_position(
        latitude: &str,
        longitude: &str,
        altitude: Option<&str>,
        source: PositionSource,
    ) -> Position {
        Position {
            latitude: latitude.into(),
            longitude: longitude.into(),
            altitude: altitude.map(Into::into),
            source,
        }
    }

    #[test]
    fn primary_xmp_gps_fills_an_absent_or_empty_location_created() {
        for location in [None, Some(locations(vec![]))] {
            let result = xmp_gps_against(
                FileKind::Raw,
                [Some("12.5"), None, Some("-151.2"), Some("-33.9")],
                location,
                gps(Some("1"), Some("N"), Some("2"), Some("E")),
            );
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((
                    locations(vec![entry(&coordinates_with_altitude())]),
                    Origin::XmpSidecar
                ))
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    "-33.9",
                    "-151.2",
                    Some("12.5"),
                    PositionSource::Xmp
                ))
            );
            assert!(result.metadata.has_xmp_gps());
            assert!(result.metadata.conflicts().is_empty());
            assert!(result.notices.is_empty());
        }
    }

    #[test]
    fn primary_xmp_gps_adds_coordinates_to_the_first_place() {
        let second = entry(&[(LOCATION_CITY, text("Malmö"))]);
        for altitude in [
            None,
            Some((GPS_ALTITUDE, number("40"))),
            Some((GPS_ALTITUDE_REF, number("1"))),
        ] {
            let mut first = vec![(LOCATION_CITY, text("Lund"))];
            first.extend(altitude.clone());
            let result = xmp_gps_against(
                FileKind::Jpeg,
                [Some("12.5"), Some("1"), Some("-151.2"), Some("-33.9")],
                Some(locations(vec![entry(&first), second.clone()])),
                ExifFields::default(),
            );
            if altitude.is_none() {
                first.extend([
                    (GPS_ALTITUDE, number("12.5")),
                    (GPS_ALTITUDE_REF, number("1")),
                ]);
            }
            first.extend(coordinates());
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((
                    locations(vec![entry(&first), second.clone()]),
                    Origin::XmpEmbedded
                ))
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    "-33.9",
                    "-151.2",
                    Some("-12.5"),
                    PositionSource::Xmp
                ))
            );
            assert!(result.metadata.conflicts().is_empty());
            assert!(result.notices.is_empty());
        }
    }

    /// ADR 0028 L5-Q7 (T593): a position set from the map is written without altitude, so a
    /// camera altitude in Exif is not read as the new position's.
    #[test]
    fn primary_xmp_gps_without_altitude_reads_no_altitude_beside_a_camera_altitude() {
        let result = xmp_gps_against(
            FileKind::Jpeg,
            [None, None, Some("18.068600"), Some("59.329300")],
            None,
            position(true),
        );
        assert_eq!(
            result.metadata.position(),
            Some(&expected_position(
                "59.329300",
                "18.068600",
                None,
                PositionSource::Xmp
            ))
        );
        assert!(result.metadata.has_xmp_gps());
    }

    #[test]
    fn primary_xmp_gps_within_tolerance_keeps_the_location_values() {
        let location = locations(vec![entry(&[
            (GPS_ALTITUDE, number("100")),
            (GPS_ALTITUDE_REF, number("0")),
            (GPS_LONGITUDE, number("-151.19996")),
            (GPS_LATITUDE, number("-33.90004")),
        ])]);
        let result = xmp_gps_against(
            FileKind::Jpeg,
            [None, None, Some("-151.2"), Some("-33.9")],
            Some(location.clone()),
            ExifFields::default(),
        );
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((location, Origin::XmpEmbedded))
        );
        let position = result.metadata.position().unwrap();
        assert_eq!(
            position,
            &expected_position("-33.9", "-151.2", None, PositionSource::Xmp)
        );
        assert!(crate::same_position(
            position,
            &expected_position(
                "-33.90004",
                "-151.19996",
                Some("100"),
                PositionSource::LocationCreated
            ),
        ));
        assert!(!crate::same_position(
            position,
            &expected_position(
                "-33.90004",
                "-151.1998",
                None,
                PositionSource::LocationCreated
            ),
        ));
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn primary_xmp_gps_wins_a_location_conflict_and_replaces_the_position_fields() {
        let second = entry(&[(LOCATION_CITY, text("Malmö"))]);
        let original = locations(vec![
            entry(&[
                (LOCATION_CITY, text("Lund")),
                (GPS_ALTITUDE, number("40")),
                (GPS_ALTITUDE_REF, number("1")),
                (GPS_LONGITUDE, number("13.2")),
                (GPS_LATITUDE, number("55.7")),
            ]),
            second.clone(),
        ]);
        for height in [None, Some("12.5")] {
            let result = xmp_gps_against(
                FileKind::Jpeg,
                [height, None, Some("-151.2"), Some("-33.9")],
                Some(original.clone()),
                position(false),
            );
            let mut first = vec![(LOCATION_CITY, text("Lund"))];
            if height.is_some() {
                first.extend(coordinates_with_altitude());
            } else {
                first.extend(coordinates());
            }
            let replaced = locations(vec![entry(&first), second.clone()]);
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((replaced.clone(), Origin::XmpEmbedded))
            );
            assert_eq!(
                result.metadata.conflicts(),
                &[Conflict {
                    property: LOCATION_CREATED.into(),
                    values: vec![
                        (Origin::XmpEmbedded, original.clone()),
                        (Origin::XmpEmbedded, replaced)
                    ],
                    rule: ConflictRule::Xmp,
                }]
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    "-33.9",
                    "-151.2",
                    height,
                    PositionSource::Xmp
                ))
            );
            assert!(result.notices.is_empty());
        }
    }

    #[test]
    fn primary_xmp_gps_keeps_location_field_order_for_an_unchanged_city_template() {
        let mut result = xmp_gps_against(
            FileKind::Jpeg,
            [Some("12.5"), None, Some("-151.2"), Some("-33.9")],
            Some(locations(vec![entry(&[
                (LOCATION_CITY, text("Lund")),
                (GPS_LONGITUDE, number("13.2")),
                (GPS_LATITUDE, number("55.7")),
            ])])),
            ExifFields::default(),
        );
        let mut first = vec![(LOCATION_CITY, text("Lund"))];
        first.extend(coordinates_with_altitude());
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((locations(vec![entry(&first)]), Origin::XmpEmbedded))
        );

        let template = template::Template {
            fields: vec![template::TemplateField {
                property: LOCATION_CREATED.into(),
                field: Some(LOCATION_CITY.into()),
                mode: template::Mode::Replace,
                value: Some(text("Lund")),
            }],
        };
        template::apply(&template, &mut result.metadata).unwrap();
        assert_eq!(result.metadata.changes().count(), 0);
    }

    #[test]
    fn blank_primary_xmp_gps_tags_are_present_without_giving_a_notice() {
        for tags in [
            [Some(""), Some(" "), Some(""), Some("")],
            [None, None, Some(""), Some("")],
        ] {
            let result = xmp_gps_against(FileKind::Jpeg, tags, None, ExifFields::default());
            assert!(result.metadata.has_xmp_gps());
            assert!(result.metadata.position().is_none());
            assert!(result.notices.is_empty());
        }
    }

    #[test]
    fn blank_primary_xmp_gps_fields_are_omitted_from_notices_and_altitude_defaults_above_sea_level()
    {
        let result = xmp_gps_against(
            FileKind::Jpeg,
            [Some(""), Some(" "), Some(""), Some("-33.9")],
            None,
            position(false),
        );
        assert!(result.metadata.has_xmp_gps());
        assert_eq!(
            result.metadata.position(),
            Some(&expected_position(
                "-33.9",
                "-151.2",
                None,
                PositionSource::Camera
            ))
        );
        assert_eq!(
            result.notices,
            [Notice::Unreadable {
                property: LOCATION_CREATED.into(),
                origin: Origin::XmpEmbedded,
                text: "-33.9".into(),
            }]
        );

        let result = xmp_gps_against(
            FileKind::Jpeg,
            [Some("12.5"), Some(" "), Some("-151.2"), Some("-33.9")],
            None,
            ExifFields::default(),
        );
        assert_eq!(
            result.metadata.position(),
            Some(&expected_position(
                "-33.9",
                "-151.2",
                Some("12.5"),
                PositionSource::Xmp
            ))
        );
        assert!(result.notices.is_empty());
    }

    #[test]
    fn primary_xmp_discards_unusable_altitude() {
        for (height, reference) in [("12.5", "2"), ("-12.5", "0")] {
            let result = xmp_gps_against(
                FileKind::Tiff,
                [Some(height), Some(reference), Some("-151.2"), Some("-33.9")],
                None,
                ExifFields::default(),
            );
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((locations(vec![entry(&coordinates())]), Origin::XmpEmbedded))
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    "-33.9",
                    "-151.2",
                    None,
                    PositionSource::Xmp
                ))
            );
            assert!(result.notices.is_empty());
        }
    }

    #[test]
    fn unusable_primary_xmp_gps_is_reported_and_the_camera_can_fill() {
        for (longitude, latitude, unreadable) in [
            (Some("13.2"), Some("95"), "95 13.2 12.5 0"),
            (None, Some("55.7"), "55.7 12.5 0"),
            (Some("west"), Some("55.7"), "55.7 west 12.5 0"),
            (None, None, "12.5 0"),
        ] {
            let result = xmp_gps_against(
                FileKind::Raw,
                [Some("12.5"), Some("0"), longitude, latitude],
                None,
                position(true),
            );
            assert_eq!(
                result.notices,
                [Notice::Unreadable {
                    property: LOCATION_CREATED.into(),
                    origin: Origin::XmpSidecar,
                    text: unreadable.into(),
                }]
            );
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((
                    locations(vec![entry(&coordinates_with_altitude())]),
                    Origin::Exif
                ))
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    "-33.9",
                    "-151.2",
                    Some("12.5"),
                    PositionSource::Camera
                ))
            );
            assert!(result.metadata.has_xmp_gps());
            assert!(result.metadata.conflicts().is_empty());
        }
    }

    #[test]
    fn primary_xmp_gps_does_not_replace_a_refused_location_or_hide_unreadable_camera_gps() {
        let result = xmp_gps_against(
            FileKind::Jpeg,
            [None, None, Some("-151.2"), Some("-33.9")],
            Some(locations(vec![entry(&[(GPS_LATITUDE, number("abc"))])])),
            gps(Some("1"), Some("N"), None, None),
        );
        assert_eq!(value_of(&result, LOCATION_CREATED), None);
        assert_eq!(
            result.metadata.position(),
            Some(&expected_position(
                "-33.9",
                "-151.2",
                None,
                PositionSource::Xmp
            ))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(matches!(
            result.notices.as_slice(),
            [Notice::Refused { property, origin: Origin::XmpEmbedded, .. },
             Notice::Unreadable { property: camera_property, origin: Origin::Exif, text }]
                if property == LOCATION_CREATED && camera_property == LOCATION_CREATED && text == "1 N"
        ));
    }

    #[test]
    fn position_without_primary_xmp_gps_uses_the_first_entry_or_the_camera() {
        let first = entry(&[
            (GPS_LATITUDE, number("55.7")),
            (GPS_LONGITUDE, number("13.2")),
            (GPS_ALTITUDE, number("40")),
            (GPS_ALTITUDE_REF, number("1")),
        ]);
        let partial = entry(&[(GPS_LATITUDE, number("57.0"))]);
        for (location, exif, expected) in [
            (
                locations(vec![first.clone()]),
                position(true),
                Some(expected_position(
                    "55.7",
                    "13.2",
                    Some("-40"),
                    PositionSource::LocationCreated,
                )),
            ),
            (
                locations(vec![entry(&[
                    (GPS_ALTITUDE, number("40")),
                    (GPS_ALTITUDE_REF, number("1")),
                ])]),
                position(true),
                Some(expected_position(
                    "-33.9",
                    "-151.2",
                    Some("-40"),
                    PositionSource::Camera,
                )),
            ),
            (
                locations(vec![partial.clone(), first.clone()]),
                position(true),
                Some(expected_position(
                    "-33.9",
                    "-151.2",
                    Some("12.5"),
                    PositionSource::Camera,
                )),
            ),
            (locations(vec![partial, first]), ExifFields::default(), None),
        ] {
            let result = gps_against(FileKind::Jpeg, Some(location), exif);
            assert_eq!(result.metadata.position(), expected.as_ref());
            assert!(!result.metadata.has_xmp_gps());
        }
    }

    #[test]
    fn the_origin_of_xmp_gps_depends_on_the_cameras_position() {
        use crate::value::{PositionOrigin, position_origin};

        let camera = expected_position("-33.9", "-151.2", Some("12.5"), PositionSource::Camera);
        for (latitude, exif, kept, origin) in [
            (
                "-33.90004",
                position(true),
                Some(&camera),
                PositionOrigin::Camera,
            ),
            (
                "-33.95",
                position(true),
                Some(&camera),
                PositionOrigin::Added,
            ),
            ("-33.9", ExifFields::default(), None, PositionOrigin::Added),
        ] {
            let result = xmp_gps_against(
                FileKind::Jpeg,
                [Some("99"), Some("0"), Some("-151.2"), Some(latitude)],
                None,
                exif,
            );
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    latitude,
                    "-151.2",
                    Some("99"),
                    PositionSource::Xmp
                ))
            );
            assert_eq!(result.metadata.camera_position(), kept, "{latitude}");
            assert_eq!(
                position_origin(&result.metadata),
                Some(origin),
                "{latitude}"
            );
        }
    }

    #[test]
    fn the_origin_of_location_created_coordinates_depends_on_the_cameras_position() {
        use crate::value::{PositionOrigin, position_origin};

        for (latitude, exif, origin) in [
            ("-33.90004", position(true), PositionOrigin::Camera),
            ("-33.95", position(true), PositionOrigin::Added),
            ("-33.9", ExifFields::default(), PositionOrigin::Added),
        ] {
            let location = locations(vec![entry(&[
                (GPS_LONGITUDE, number("-151.2")),
                (GPS_LATITUDE, number(latitude)),
            ])]);
            let result = gps_against(FileKind::Jpeg, Some(location), exif);
            assert_eq!(
                result.metadata.position(),
                Some(&expected_position(
                    latitude,
                    "-151.2",
                    None,
                    PositionSource::LocationCreated
                ))
            );
            assert_eq!(
                position_origin(&result.metadata),
                Some(origin),
                "{latitude}"
            );
        }
    }

    #[test]
    fn the_origin_with_unusable_gps() {
        use crate::value::{PositionOrigin, position_origin};

        let unusable_camera = gps(Some("91"), Some("N"), Some("151.2"), Some("W"));
        for (tags, exif, notice_origin, origin) in [
            (
                [None, None, Some("-151.2"), Some("-33.9")],
                unusable_camera.clone(),
                Origin::Exif,
                Some(PositionOrigin::Added),
            ),
            ([None; 4], unusable_camera, Origin::Exif, None),
            (
                [None, None, Some("-151.2"), Some("95")],
                position(true),
                Origin::XmpEmbedded,
                Some(PositionOrigin::Camera),
            ),
        ] {
            let result = xmp_gps_against(FileKind::Jpeg, tags, None, exif);
            assert!(
                matches!(
                    result.notices.as_slice(),
                    [Notice::Unreadable { origin, .. }] if *origin == notice_origin
                ),
                "{:?}",
                result.notices
            );
            assert_eq!(position_origin(&result.metadata), origin, "{tags:?}");
            assert_eq!(
                result.metadata.camera_position().is_some(),
                notice_origin != Origin::Exif
            );
        }
    }

    #[test]
    fn the_origin_of_the_cameras_position_alone_or_of_no_position() {
        use crate::value::{PositionOrigin, position_origin};

        let result = gps_against(FileKind::Jpeg, None, position(true));
        assert_eq!(
            position_origin(&result.metadata),
            Some(PositionOrigin::Camera)
        );
        assert!(format!("{:?}", result.metadata).contains("camera_position: "));

        let result = gps_against(FileKind::Jpeg, None, ExifFields::default());
        assert_eq!(result.metadata.camera_position(), None);
        assert!(!format!("{:?}", result.metadata).contains("camera_position"));
        assert_eq!(position_origin(&result.metadata), None);
    }

    #[test]
    fn zero_altitude_with_a_below_sea_level_reference_is_zero() {
        let result = xmp_gps_against(
            FileKind::Jpeg,
            [Some("0"), Some("1"), Some("-151.2"), Some("-33.9")],
            None,
            ExifFields::default(),
        );
        assert_eq!(
            result.metadata.position(),
            Some(&expected_position(
                "-33.9",
                "-151.2",
                Some("0"),
                PositionSource::Xmp,
            ))
        );
    }

    #[test]
    fn out_of_range_location_coordinates_leave_the_entry_and_fall_back_to_the_camera() {
        for (latitude, longitude) in [("95", "13.2"), ("55.7", "-181")] {
            let location = locations(vec![entry(&[
                (GPS_LATITUDE, number(latitude)),
                (GPS_LONGITUDE, number(longitude)),
            ])]);
            for (exif, expected) in [
                (ExifFields::default(), None),
                (
                    position(true),
                    Some(expected_position(
                        "-33.9",
                        "-151.2",
                        Some("12.5"),
                        PositionSource::Camera,
                    )),
                ),
            ] {
                let result = gps_against(FileKind::Jpeg, Some(location.clone()), exif);
                assert_eq!(
                    value_of(&result, LOCATION_CREATED),
                    Some((location.clone(), Origin::XmpEmbedded))
                );
                assert_eq!(result.metadata.position(), expected.as_ref());
            }
        }
    }

    #[test]
    fn camera_gps_fills_an_absent_location_created() {
        let result = gps_against(FileKind::Jpeg, None, position(true));
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((
                locations(vec![entry(&coordinates_with_altitude())]),
                Origin::Exif
            ))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn camera_gps_fills_an_empty_location_created() {
        let result = gps_against(FileKind::Jpeg, Some(locations(vec![])), position(false));
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((locations(vec![entry(&coordinates())]), Origin::Exif))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn camera_gps_without_altitude_fills_only_the_coordinates() {
        let mut altitude_ref_2 = position(true);
        altitude_ref_2.gps_altitude_ref = Some("2".into());
        for exif in [position(false), altitude_ref_2] {
            let result = gps_against(FileKind::Jpeg, None, exif.clone());
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((locations(vec![entry(&coordinates())]), Origin::Exif)),
                "{exif:?}"
            );
            assert!(result.notices.is_empty(), "{exif:?}");
        }
    }

    #[test]
    fn camera_gps_is_added_to_a_location_without_coordinates() {
        let malmo = entry(&[(LOCATION_CITY, text("Malmö"))]);
        let xmp = locations(vec![entry(&[(LOCATION_CITY, text("Lund"))]), malmo.clone()]);
        let result = gps_against(FileKind::Jpeg, Some(xmp), position(true));
        let mut lund = vec![(LOCATION_CITY, text("Lund"))];
        lund.extend(coordinates_with_altitude());
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((locations(vec![entry(&lund), malmo]), Origin::XmpEmbedded))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn an_existing_altitude_is_kept_when_coordinates_are_added() {
        for altitude in [
            (GPS_ALTITUDE, number("40")),
            (GPS_ALTITUDE_REF, number("1")),
        ] {
            let first = vec![(LOCATION_CITY, text("Lund")), altitude.clone()];
            let xmp = locations(vec![entry(&first)]);
            let result = gps_against(FileKind::Jpeg, Some(xmp), position(true));
            let mut expected = first.clone();
            expected.extend(coordinates());
            assert_eq!(
                value_of(&result, LOCATION_CREATED),
                Some((locations(vec![entry(&expected)]), Origin::XmpEmbedded)),
                "{altitude:?}"
            );
            assert!(result.metadata.conflicts().is_empty(), "{altitude:?}");
        }
    }

    #[test]
    fn the_same_coordinates_within_a_ten_thousandth_of_a_degree_give_nothing() {
        let near = locations(vec![entry(&[
            (GPS_LONGITUDE, number("-151.19996")),
            (GPS_LATITUDE, number("-33.90004")),
        ])]);
        let result = gps_against(FileKind::Jpeg, Some(near.clone()), position(false));
        assert!(result.metadata.conflicts().is_empty());
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((near, Origin::XmpEmbedded))
        );

        let farther = locations(vec![entry(&[
            (GPS_LONGITUDE, number("-151.19996")),
            (GPS_LATITUDE, number("-33.9002")),
        ])]);
        let result = gps_against(FileKind::Jpeg, Some(farther), position(false));
        assert_eq!(conflicts_of(&result, LOCATION_CREATED).len(), 1);
    }

    #[test]
    fn other_coordinates_are_a_conflict_that_xmp_wins() {
        let malmo = entry(&[(LOCATION_CITY, text("Malmö"))]);
        let xmp = locations(vec![
            entry(&[
                (LOCATION_CITY, text("Lund")),
                (GPS_LONGITUDE, number("13.19")),
                (GPS_LATITUDE, number("55.7")),
            ]),
            malmo.clone(),
        ]);
        let result = gps_against(FileKind::Jpeg, Some(xmp.clone()), position(false));
        let (rule, exif_side) = location_conflict(&result);
        assert_eq!(rule, ConflictRule::Xmp);
        let mut lund = vec![(LOCATION_CITY, text("Lund"))];
        lund.extend(coordinates());
        assert_eq!(exif_side, locations(vec![entry(&lund), malmo]));
        assert_eq!(
            conflicts_of(&result, LOCATION_CREATED)[0].values[0],
            (Origin::XmpEmbedded, xmp.clone())
        );
        assert_eq!(
            value_of(&result, LOCATION_CREATED),
            Some((xmp, Origin::XmpEmbedded))
        );
    }

    #[test]
    fn a_location_with_only_a_latitude_is_a_conflict() {
        let xmp = locations(vec![entry(&[
            (LOCATION_CITY, text("Lund")),
            (GPS_LATITUDE, number("55.7")),
        ])]);
        let result = gps_against(FileKind::Jpeg, Some(xmp), position(false));
        let (rule, exif_side) = location_conflict(&result);
        assert_eq!(rule, ConflictRule::Xmp);
        assert_eq!(
            exif_side,
            locations(vec![entry(&[
                (LOCATION_CITY, text("Lund")),
                (GPS_LATITUDE, number("-33.9")),
                (GPS_LONGITUDE, number("-151.2")),
            ])])
        );
    }

    #[test]
    fn camera_gps_that_cannot_be_used_gives_a_notice() {
        for (exif, expected) in [
            (
                gps(Some("33.9"), None, Some("151.2"), Some("W")),
                "33.9 151.2 W",
            ),
            (
                gps(Some("33.9"), Some("X"), Some("151.2"), Some("W")),
                "33.9 X 151.2 W",
            ),
            (
                gps(Some("91"), Some("N"), Some("151.2"), Some("W")),
                "91 N 151.2 W",
            ),
            (
                gps(Some("33.9"), Some("S"), Some("abc"), Some("W")),
                "33.9 S abc W",
            ),
            (
                gps(Some("+33.9"), Some("S"), Some("151.2"), Some("W")),
                "+33.9 S 151.2 W",
            ),
        ] {
            let result = gps_against(FileKind::Jpeg, None, exif);
            assert_eq!(value_of(&result, LOCATION_CREATED), None, "{expected}");
            assert_eq!(
                result.notices,
                [Notice::Unreadable {
                    property: LOCATION_CREATED.into(),
                    origin: Origin::Exif,
                    text: expected.into(),
                }]
            );
        }
    }

    #[test]
    fn no_latitude_or_longitude_gives_nothing() {
        let only_refs_and_altitude = ExifFields {
            gps_latitude_ref: Some("N".into()),
            gps_altitude: Some("12.5".into()),
            gps_altitude_ref: Some("0".into()),
            ..ExifFields::default()
        };
        for exif in [ExifFields::default(), only_refs_and_altitude] {
            let result = gps_against(FileKind::Jpeg, None, exif.clone());
            assert_eq!(value_of(&result, LOCATION_CREATED), None, "{exif:?}");
            assert!(result.notices.is_empty(), "{exif:?}");
        }
    }

    #[test]
    fn a_refused_location_created_is_not_replaced() {
        let refused = locations(vec![entry(&[(GPS_LATITUDE, number("abc"))])]);
        let result = gps_against(FileKind::Jpeg, Some(refused), position(true));
        assert_eq!(value_of(&result, LOCATION_CREATED), None);
        assert!(result.metadata.conflicts().is_empty());
        assert_eq!(result.notices.len(), 1, "{:?}", result.notices);
        assert!(matches!(
            &result.notices[0],
            Notice::Refused { property, origin: Origin::XmpEmbedded, .. }
                if property == LOCATION_CREATED
        ));
    }

    // --- Exif ImageEditor ↔ Contributor (§6.6) ---

    fn contributor(name: Option<Value>, roles: &[&str]) -> StructValue {
        let mut fields = Vec::new();
        if let Some(name) = name {
            fields.push((CONTRIBUTOR_NAME.to_string(), name));
        }
        fields.push((CONTRIBUTOR_ROLE.to_string(), list(roles)));
        StructValue { fields }
    }

    fn named(name: &str, roles: &[&str]) -> StructValue {
        contributor(Some(x_default(name)), roles)
    }

    fn contributors(list: Vec<StructValue>) -> Value {
        Value::StructList(list)
    }

    fn image_editor_against(kind: FileKind, xmp: Option<Value>, image_editor: &str) -> Reconciled {
        reconcile(Readings {
            xmp: xmp.map_or_else(Vec::new, |value| values(&[(CONTRIBUTOR, value)])),
            exif: ExifFields {
                image_editor: Some(image_editor.into()),
                ..ExifFields::default()
            },
            ..readings(kind)
        })
    }

    /// The one Contributor conflict's rule and Exif side.
    fn contributor_conflict(result: &Reconciled) -> (ConflictRule, Value) {
        let conflicts = conflicts_of(result, CONTRIBUTOR);
        assert_eq!(conflicts.len(), 1, "{conflicts:?}");
        let conflict = conflicts[0];
        assert_eq!(conflict.values.len(), 2);
        assert_eq!(conflict.values[1].0, Origin::Exif);
        (conflict.rule, conflict.values[1].1.clone())
    }

    #[test]
    fn image_editor_fills_an_absent_contributor() {
        let result = image_editor_against(FileKind::Jpeg, None, "Åsa");
        assert_eq!(
            value_of(&result, CONTRIBUTOR),
            Some((
                contributors(vec![named("Åsa", &[CONTENT_EDITOR_ROLE])]),
                Origin::Exif
            ))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn image_editor_equal_to_the_content_editor_gives_nothing() {
        let xmp = contributors(vec![named("Åsa", &[CONTENT_EDITOR_ROLE_HTTP])]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp.clone()), "Åsa");
        assert!(result.metadata.conflicts().is_empty());
        assert_eq!(
            value_of(&result, CONTRIBUTOR),
            Some((xmp, Origin::XmpEmbedded))
        );
    }

    #[test]
    fn image_editor_differing_from_the_content_editor_is_a_conflict_that_keeps_the_others() {
        let xmp = contributors(vec![
            named("Bo", &["photographer"]),
            named("Åsa", &[CONTENT_EDITOR_ROLE]),
        ]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp.clone()), "Eva");
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CONTRIBUTOR.into(),
                values: vec![
                    (Origin::XmpEmbedded, xmp.clone()),
                    (
                        Origin::Exif,
                        contributors(vec![
                            named("Bo", &["photographer"]),
                            named("Eva", &[CONTENT_EDITOR_ROLE]),
                        ])
                    ),
                ],
                rule: ConflictRule::Xmp,
            }]
        );
        assert_eq!(
            value_of(&result, CONTRIBUTOR),
            Some((xmp, Origin::XmpEmbedded))
        );
    }

    #[test]
    fn image_editor_with_no_content_editor_in_the_list_appends_one_on_the_exif_side() {
        let xmp = contributors(vec![named("Bo", &["photographer"])]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp.clone()), "Eva");
        assert_eq!(
            contributor_conflict(&result),
            (
                ConflictRule::Xmp,
                contributors(vec![
                    named("Bo", &["photographer"]),
                    named("Eva", &[CONTENT_EDITOR_ROLE]),
                ])
            )
        );
        assert_eq!(
            value_of(&result, CONTRIBUTOR),
            Some((xmp, Origin::XmpEmbedded))
        );
    }

    #[test]
    fn the_first_content_editor_is_the_one_compared() {
        let xmp = contributors(vec![
            named("Åsa", &[CONTENT_EDITOR_ROLE]),
            named("Eva", &[CONTENT_EDITOR_ROLE]),
        ]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp), "Åsa");
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn the_exif_side_keeps_the_other_languages_of_the_name() {
        let name = lang_alt(&[("x-default", "Åsa"), ("sv", "Åsa S")]);
        let xmp = contributors(vec![contributor(Some(name), &[CONTENT_EDITOR_ROLE])]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp), "Eva");
        let expected = lang_alt(&[("x-default", "Eva"), ("sv", "Åsa S")]);
        assert_eq!(
            contributor_conflict(&result),
            (
                ConflictRule::Xmp,
                contributors(vec![contributor(Some(expected), &[CONTENT_EDITOR_ROLE])])
            )
        );
    }

    #[test]
    fn a_name_without_x_default_is_compared_by_its_first_entry() {
        let name = lang_alt(&[("sv", "Åsa")]);
        let xmp = contributors(vec![contributor(Some(name), &[CONTENT_EDITOR_ROLE])]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp), "Åsa");
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn a_content_editor_without_name_gets_one_on_the_exif_side() {
        let xmp = contributors(vec![contributor(None, &[CONTENT_EDITOR_ROLE])]);
        let result = image_editor_against(FileKind::Jpeg, Some(xmp), "Eva");
        // `named` puts the Name first and the Role after it.
        assert_eq!(
            contributor_conflict(&result),
            (
                ConflictRule::Xmp,
                contributors(vec![named("Eva", &[CONTENT_EDITOR_ROLE])])
            )
        );
    }

    #[test]
    fn content_editor_helpers_find_the_first_content_editor() {
        let list = [
            named("Bo", &["photographer"]),
            contributor(None, &["x", CONTENT_EDITOR_ROLE_HTTP]),
            named("Eva", &[CONTENT_EDITOR_ROLE]),
        ];
        assert_eq!(content_editor_index(&list), Some(1));
        assert_eq!(content_editor_name(&list), Some(""));
        assert_eq!(content_editor_index(&list[..1]), None);
        assert_eq!(content_editor_name(&list[..1]), None);
        assert_eq!(content_editor_name(&list[2..]), Some("Eva"));
        // Any other text than the two URIs does not count.
        let role = format!("{CONTENT_EDITOR_ROLE}/");
        let other = [named("Åsa", &[role.as_str()])];
        assert_eq!(content_editor_index(&other), None);
    }

    // --- RAW ---

    #[test]
    fn the_sidecar_wins_over_camera_xmp_with_a_conflict() {
        let result = reconcile(Readings {
            xmp: values(&[(CITY, text("Göteborg"))]),
            camera_xmp: values(&[(CITY, text("Malmö"))]),
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            value_of(&result, CITY),
            Some((text("Göteborg"), Origin::XmpSidecar))
        );
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: CITY.into(),
                values: vec![
                    (Origin::XmpSidecar, text("Göteborg")),
                    (Origin::XmpEmbedded, text("Malmö"))
                ],
                rule: ConflictRule::Xmp,
            }]
        );
    }

    #[test]
    fn camera_xmp_fills_a_property_the_sidecar_lacks() {
        let result = reconcile(Readings {
            camera_xmp: values(&[(CITY, text("Malmö"))]),
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            value_of(&result, CITY),
            Some((text("Malmö"), Origin::XmpEmbedded))
        );
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn camera_xmp_is_ignored_for_other_files() {
        let result = reconcile(Readings {
            camera_xmp: values(&[(CITY, text("Malmö"))]),
            ..readings(FileKind::Dng)
        });
        assert_eq!(value_of(&result, CITY), None);
    }

    #[test]
    fn raw_iim_only_fills_and_a_difference_gets_rule_xmp() {
        let result = reconcile(Readings {
            xmp: values(&[(CITY, text("Göteborg"))]),
            iim: iim(
                &[(CITY, text("Malmö")), ("photoshop:State", text("Skåne"))],
                IimDigest::Differs,
            ),
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            value_of(&result, CITY),
            Some((text("Göteborg"), Origin::XmpSidecar))
        );
        assert_eq!(
            value_of(&result, "photoshop:State"),
            Some((text("Skåne"), Origin::Iim))
        );
        assert_eq!(
            conflicts_of(&result, CITY)
                .iter()
                .map(|c| c.rule)
                .collect::<Vec<_>>(),
            [ConflictRule::Xmp]
        );
    }

    #[test]
    fn raw_exif_against_a_raw_iim_value_gets_rule_xmp() {
        let result = reconcile(Readings {
            iim: iim(&[(COPYRIGHT, x_default("I"))], IimDigest::Matches),
            exif: ExifFields {
                copyright: Some("E".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            value_of(&result, COPYRIGHT),
            Some((x_default("I"), Origin::Iim))
        );
        assert_eq!(
            conflicts_of(&result, COPYRIGHT)
                .iter()
                .map(|c| c.rule)
                .collect::<Vec<_>>(),
            [ConflictRule::Xmp]
        );
    }

    #[test]
    fn a_raw_file_exif_fills_a_property_the_sidecar_lacks() {
        // A field cleared in a RAW file's sidecar is filled again from the camera's values like
        // any absent property (ADR 0007 §6.4, Q2 as changed on 2026-11-18).
        let result = reconcile(Readings {
            exif: ExifFields {
                artist: Some("A".into()),
                ..ExifFields::default()
            },
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            value_of(&result, CREATOR),
            Some((list(&["A"]), Origin::Exif))
        );
        assert!(result.metadata.conflicts().is_empty());
        assert!(result.notices.is_empty());
    }

    #[test]
    fn a_raw_file_image_editor_fills_an_absent_contributor_and_conflicts_with_rule_xmp() {
        let filled = image_editor_against(FileKind::Raw, None, "Åsa");
        assert_eq!(
            value_of(&filled, CONTRIBUTOR),
            Some((
                contributors(vec![named("Åsa", &[CONTENT_EDITOR_ROLE])]),
                Origin::Exif
            ))
        );
        assert!(filled.metadata.conflicts().is_empty());

        let sidecar = contributors(vec![named("Bo", &[CONTENT_EDITOR_ROLE])]);
        let conflict = image_editor_against(FileKind::Raw, Some(sidecar.clone()), "Åsa");
        assert_eq!(
            conflict.metadata.conflicts(),
            [Conflict {
                property: CONTRIBUTOR.into(),
                values: vec![
                    (Origin::XmpSidecar, sidecar.clone()),
                    (
                        Origin::Exif,
                        contributors(vec![named("Åsa", &[CONTENT_EDITOR_ROLE])])
                    ),
                ],
                rule: ConflictRule::Xmp,
            }]
        );
        assert_eq!(
            value_of(&conflict, CONTRIBUTOR),
            Some((sidecar, Origin::XmpSidecar))
        );
    }

    #[test]
    fn a_raw_file_gps_fills_an_absent_location_created_and_conflicts_with_rule_xmp() {
        let filled = gps_against(FileKind::Raw, None, position(false));
        assert_eq!(
            value_of(&filled, LOCATION_CREATED),
            Some((locations(vec![entry(&coordinates())]), Origin::Exif))
        );
        assert!(filled.metadata.conflicts().is_empty());

        let sidecar = locations(vec![entry(&[
            (GPS_LONGITUDE, number("13.19")),
            (GPS_LATITUDE, number("55.7")),
        ])]);
        let conflict = gps_against(FileKind::Raw, Some(sidecar.clone()), position(false));
        assert_eq!(
            conflict.metadata.conflicts(),
            [Conflict {
                property: LOCATION_CREATED.into(),
                values: vec![
                    (Origin::XmpSidecar, sidecar.clone()),
                    (Origin::Exif, locations(vec![entry(&coordinates())])),
                ],
                rule: ConflictRule::Xmp,
            }]
        );
        assert_eq!(
            value_of(&conflict, LOCATION_CREATED),
            Some((sidecar, Origin::XmpSidecar))
        );
    }

    // --- Camera rating 0 (§4.2, T113) ---

    fn number(s: &str) -> Value {
        Value::Number(s.to_string())
    }

    fn raw_rating(sidecar: Option<&str>, camera: &str) -> Reconciled {
        reconcile(Readings {
            xmp: sidecar.map_or_else(Vec::new, |r| values(&[(RATING, number(r))])),
            camera_xmp: values(&[(RATING, number(camera))]),
            ..readings(FileKind::Raw)
        })
    }

    #[test]
    fn a_camera_rating_0_gives_no_conflict_with_the_sidecar_rating() {
        let result = raw_rating(Some("1"), "0");
        assert_eq!(
            value_of(&result, RATING),
            Some((number("1"), Origin::XmpSidecar))
        );
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn a_camera_rating_0_does_not_fill() {
        let result = raw_rating(None, "0");
        assert_eq!(value_of(&result, RATING), None);
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn a_camera_rating_0_0_or_spaced_0_is_the_same_as_0() {
        for camera in ["0.0", " 0 "] {
            let result = raw_rating(Some("1"), camera);
            assert_eq!(
                value_of(&result, RATING),
                Some((number("1"), Origin::XmpSidecar)),
                "{camera:?}"
            );
            assert!(result.metadata.conflicts().is_empty(), "{camera:?}");
            let result = raw_rating(None, camera);
            assert_eq!(value_of(&result, RATING), None, "{camera:?}");
            assert!(result.metadata.conflicts().is_empty(), "{camera:?}");
        }
    }

    #[test]
    fn a_different_nonzero_camera_rating_is_still_a_conflict_of_rule_xmp() {
        let result = raw_rating(Some("1"), "3");
        assert_eq!(
            value_of(&result, RATING),
            Some((number("1"), Origin::XmpSidecar))
        );
        assert_eq!(
            result.metadata.conflicts(),
            [Conflict {
                property: RATING.into(),
                values: vec![
                    (Origin::XmpSidecar, number("1")),
                    (Origin::XmpEmbedded, number("3"))
                ],
                rule: ConflictRule::Xmp,
            }]
        );
    }

    #[test]
    fn a_camera_rating_minus_1_fills() {
        let result = raw_rating(None, "-1");
        assert_eq!(
            value_of(&result, RATING),
            Some((number("-1"), Origin::XmpEmbedded))
        );
        assert!(result.metadata.conflicts().is_empty());
    }

    #[test]
    fn a_rating_0_in_a_jpeg_primary_xmp_is_still_a_value() {
        let result = reconcile(jpeg(&[(RATING, number("0"))], None));
        assert_eq!(
            value_of(&result, RATING),
            Some((number("0"), Origin::XmpEmbedded))
        );
    }

    // --- Date Created ---

    fn with_date_time_original(
        xmp: &[(&str, Value)],
        date_time: &str,
        offset: Option<&str>,
    ) -> Reconciled {
        reconcile(Readings {
            xmp: values(xmp),
            exif: ExifFields {
                date_time_original: Some(date_time.into()),
                sub_sec_time_original: Some("25".into()),
                offset_time_original: offset.map(String::from),
                ..ExifFields::default()
            },
            ..readings(FileKind::Jpeg)
        })
    }

    #[test]
    fn date_created_is_suggested_from_exif_and_not_inserted() {
        let with_offset = with_date_time_original(&[], "2026:11:04 10:15:30", Some("+01:00"));
        assert_eq!(
            with_offset.suggested_date_created,
            Some(date(
                2026,
                11,
                4,
                Some(Time {
                    fraction: Some("25".into()),
                    ..time(Some(Zone::Offset(60)))
                })
            ))
        );
        assert_eq!(value_of(&with_offset, DATE_CREATED), None);

        let without_offset = with_date_time_original(&[], "2026:11:04 10:15:30", None);
        assert_eq!(
            without_offset.suggested_date_created,
            Some(date(
                2026,
                11,
                4,
                Some(Time {
                    fraction: Some("25".into()),
                    ..time(None)
                })
            ))
        );
        assert_eq!(value_of(&without_offset, DATE_CREATED), None);
    }

    #[test]
    fn no_suggestion_when_date_created_is_present() {
        let present = Value::Date(date(2025, 1, 2, None));
        let result = with_date_time_original(
            &[(DATE_CREATED, present.clone())],
            "2026:11:04 10:15:30",
            None,
        );
        assert_eq!(result.suggested_date_created, None);
        assert_eq!(
            value_of(&result, DATE_CREATED),
            Some((present, Origin::XmpEmbedded))
        );
    }

    #[test]
    fn an_invalid_date_time_original_is_unreadable() {
        let result = with_date_time_original(&[], "2026:13:04 10:15:30", Some("+01:00"));
        assert_eq!(result.suggested_date_created, None);
        assert_eq!(
            result.notices,
            [Notice::Unreadable {
                property: DATE_CREATED.into(),
                origin: Origin::Exif,
                text: "2026:13:04 10:15:30 25 +01:00".into(),
            }]
        );
    }

    #[test]
    fn an_empty_date_time_original_gives_no_suggestion_and_no_notice() {
        let result = with_date_time_original(&[], "0000:00:00 00:00:00", None);
        assert_eq!(result.suggested_date_created, None);
        assert!(result.notices.is_empty());
    }

    // --- Refused values and T80 notices ---

    #[test]
    fn a_refused_xmp_value_is_reported_and_iim_fills() {
        let result = reconcile(jpeg(
            &[("dc:subject", text("ett"))],
            iim(&[("dc:subject", list(&["ett"]))], IimDigest::Matches),
        ));
        assert_eq!(
            result.notices,
            [Notice::Refused {
                property: "dc:subject".into(),
                origin: Origin::XmpEmbedded,
                error: ValueError::Kind {
                    property: "dc:subject".into(),
                    expected: "a list".into(),
                },
            }]
        );
        assert_eq!(
            value_of(&result, "dc:subject"),
            Some((list(&["ett"]), Origin::Iim))
        );
    }

    #[test]
    fn a_refused_sidecar_value_has_origin_sidecar() {
        let result = reconcile(Readings {
            xmp: values(&[("no:Such", text("x"))]),
            ..readings(FileKind::Raw)
        });
        assert_eq!(
            result.notices,
            [Notice::Refused {
                property: "no:Such".into(),
                origin: Origin::XmpSidecar,
                error: ValueError::UnknownProperty("no:Such".into()),
            }]
        );
    }

    #[test]
    fn iim_notices_arrive_as_notices() {
        let iim_notices = vec![
            IimNotice::Converted {
                property: CITY.into(),
            },
            IimNotice::Unreadable {
                property: "photoshop:Urgency".into(),
                text: "x".into(),
            },
        ];
        let result = reconcile(Readings {
            iim: Some(IimRead {
                values: IimValues {
                    values: values(&[(CITY, text("G\u{FFFD}teborg"))]),
                    charset: CodedCharset::Utf8,
                    notices: iim_notices.clone(),
                },
                digest: IimDigest::Missing,
            }),
            ..readings(FileKind::Jpeg)
        });
        assert_eq!(
            result.notices,
            iim_notices.into_iter().map(Notice::Iim).collect::<Vec<_>>()
        );
    }
}
