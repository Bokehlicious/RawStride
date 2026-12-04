//! Planning a capture-time shift without a window or file access (ADR 0020 C4, §3.4).

use std::collections::{HashMap, HashSet};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use rawstride_metadata::capture_time::CaptureTimeChange;
use rawstride_metadata::date::shift_local;
use rawstride_metadata::{supports_rating, supports_sidecar};

use crate::filter_values::{SECONDS_PER_DAY, camera_name, capture_seconds};
use crate::sort::CaptureTime;

/// One chosen image as the caller gives it, with the values read so far.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShiftImage {
    pub path: PathBuf,
    /// Both capture-time reads have come back (`CaptureTimes::is_read`).
    pub read: bool,
    /// The time in use (`CaptureTimes::get`): XMP first, otherwise Exif (C4-Q1, C3-Q3).
    pub time: Option<CaptureTime>,
    pub make: Option<String>,
    pub model: Option<String>,
    pub serial_number: Option<String>,
}

/// The serial-number part of a camera (C4-Q4). `Any` unless the images have two or more different
/// numbers for the camera. The order of the variants is the order the groups are listed in.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SerialPart {
    Any,
    Number(String),
    NoNumber,
}

/// A camera among the chosen images; `camera` is `None` without make and model. It depends on all
/// the images it was made from, so a key is not compared with one made from other images.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraKey {
    pub camera: Option<String>,
    pub serial: SerialPart,
}

/// A camera and how many of the chosen images it took, also those that cannot be shifted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CameraShiftGroup {
    pub key: CameraKey,
    pub count: usize,
}

fn image_camera(image: &ShiftImage) -> String {
    camera_name(image.make.as_deref(), image.model.as_deref())
}

fn serial_number(image: &ShiftImage) -> Option<&str> {
    image
        .serial_number
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
}

fn split_cameras<'a>(images: impl Iterator<Item = (&'a str, &'a ShiftImage)>) -> HashSet<&'a str> {
    let mut first_serials = HashMap::new();
    let mut split = HashSet::new();
    for (name, image) in images {
        if !name.is_empty()
            && let Some(serial) = serial_number(image)
            && *first_serials.entry(name).or_insert(serial) != serial
        {
            split.insert(name);
        }
    }
    split
}

fn make_key(image: &ShiftImage, name: String, split: bool) -> CameraKey {
    let serial = if split {
        serial_number(image).map_or(SerialPart::NoNumber, |s| SerialPart::Number(s.to_owned()))
    } else {
        SerialPart::Any
    };
    CameraKey {
        camera: (!name.is_empty()).then_some(name),
        serial,
    }
}

fn camera_keys(images: &[ShiftImage]) -> Vec<CameraKey> {
    let names: Vec<_> = images.iter().map(image_camera).collect();
    let split = split_cameras(names.iter().map(String::as_str).zip(images));
    images
        .iter()
        .zip(&names)
        .map(|(image, name)| make_key(image, name.clone(), split.contains(name.as_str())))
        .collect()
}

/// The camera of `image` among `images`. Goes through all of `images` at every call.
pub fn camera_key(image: &ShiftImage, images: &[ShiftImage]) -> CameraKey {
    let name = image_camera(image);
    let matching = images.iter().filter(|other| image_camera(other) == name);
    let split = !split_cameras(matching.map(|other| (name.as_str(), other))).is_empty();
    make_key(image, name, split)
}

/// The cameras of `images` in the order they are listed: by name without case, unknown last.
pub fn camera_groups(images: &[ShiftImage]) -> Vec<CameraShiftGroup> {
    let mut keys = camera_keys(images);
    keys.sort_by_cached_key(|key| {
        (
            key.camera.is_none(),
            key.camera.as_deref().map(str::to_lowercase),
            key.camera.clone(),
            key.serial.clone(),
        )
    });
    keys.chunk_by(|a, b| a == b)
        .filter_map(|group| {
            Some(CameraShiftGroup {
                key: group.first()?.clone(),
                count: group.len(),
            })
        })
        .collect()
}

/// A shift field: a whole number, 0 when empty; `None` for anything else.
pub fn parse_shift_field(text: &str) -> Option<u32> {
    let text = text.trim();
    if text.is_empty() {
        Some(0)
    } else if text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// The shift of the fields in seconds, negative when `backwards`.
pub fn shift_seconds(backwards: bool, days: u32, hours: u32, minutes: u32, seconds: u32) -> i64 {
    // Even four maximum u32 fields sum to less than 10^15 seconds.
    let total = i64::from(days) * SECONDS_PER_DAY
        + i64::from(hours) * 3600
        + i64::from(minutes) * 60
        + i64::from(seconds);
    if backwards { -total } else { total }
}

/// A shift in normalized parts: 90 minutes are 1 hour and 30 minutes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShiftParts {
    pub backwards: bool,
    pub days: u64,
    pub hours: u8,
    pub minutes: u8,
    pub seconds: u8,
}

/// The normalized parts of a shift in seconds.
pub fn shift_parts(seconds: i64) -> ShiftParts {
    let total = seconds.unsigned_abs();
    ShiftParts {
        backwards: seconds < 0,
        days: total / SECONDS_PER_DAY as u64,
        hours: (total / 3600 % 24) as u8,
        minutes: (total / 60 % 60) as u8,
        seconds: (total % 60) as u8,
    }
}

/// A known time typed as `YYYY-MM-DD hh:mm:ss`; `None` for another form or an impossible date.
pub fn parse_known_time(text: &str) -> Option<CaptureTime> {
    let text = text.trim();
    if text.len() != 19 || !matches!(text.as_bytes(), [_, _, _, _, b'-', _, _, b'-', ..]) {
        return None;
    }
    let local = text.replacen('-', ":", 2);
    if valid_local_time(&local) {
        CaptureTime::parse(&local)
    } else {
        None
    }
}

/// The shift in seconds that moves `current` to `known` (C4-Q6).
pub fn known_shift(known: &CaptureTime, current: &CaptureTime) -> Option<i64> {
    capture_seconds(known.as_str())?.checked_sub(capture_seconds(current.as_str())?)
}

/// The plan: still waiting for capture-time reads (C4-Q3), or ready.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShiftPlan {
    Reading { read: usize, total: usize },
    Ready(ReadyShift),
}

/// One image to shift: its old and new time, and the change the write is sent.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShiftRow {
    pub path: PathBuf,
    pub old: CaptureTime,
    pub new: CaptureTime,
    pub change: CaptureTimeChange,
}

/// A plan with every time read: the rows, the images left out, and the confirmation's counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReadyShift {
    /// Every image to shift, in the given order.
    pub rows: Vec<ShiftRow>,
    /// Images without a usable capture time.
    pub no_time: usize,
    /// Files that cannot be written.
    pub unsupported: usize,
    /// RAWs left out because another RAW shares their sidecar (C3-Q16).
    pub shared_sidecar: Vec<PathBuf>,
    /// Images whose new time would be outside the years 1–9999.
    pub out_of_range: Vec<PathBuf>,
    /// Rows that are RAWs, written to their sidecars.
    pub sidecars: usize,
    /// Rows that are JPEG, TIFF or DNG, written in the file.
    pub image_files: usize,
    /// Rows with a RAW+JPEG partner that is not among the chosen images (C4-Q11).
    pub unchosen_partners: usize,
    /// The shift is 0 and no zone is given.
    pub nothing_to_change: bool,
}

impl ReadyShift {
    /// Whether there is an image to shift and something to change.
    pub fn can_apply(&self) -> bool {
        !self.rows.is_empty() && !self.nothing_to_change
    }
}

fn folder_and_stem(path: &Path) -> Option<(Option<&Path>, OsString)> {
    Some((path.parent(), path.file_stem()?.to_ascii_lowercase()))
}

fn is_jpeg(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("jpg") || ext.eq_ignore_ascii_case("jpeg"))
}

fn valid_local_time(local: &str) -> bool {
    // A real date in the years 1–9999, by the rule the write itself uses.
    shift_local(local, 0).is_some()
}

fn usable_time(image: &ShiftImage) -> Option<&CaptureTime> {
    image
        .time
        .as_ref()
        .filter(|time| valid_local_time(time.as_str()))
}

/// Plans the shift of `images` in their order, leaving out the cameras in `unticked`. Every path of
/// `images` and `tab_files` (the whole tab) has the same form. `unticked` holds keys made from these
/// `images`. A `zone_minutes` outside ±14:00 is not checked here: `parse_zone` refuses it.
pub fn plan_shift(
    images: &[ShiftImage],
    tab_files: &[PathBuf],
    unticked: &[CameraKey],
    shift: i64,
    zone_minutes: Option<i16>,
) -> ShiftPlan {
    let (mut read, mut total) = (0, 0);
    for image in images.iter().filter(|image| supports_rating(&image.path)) {
        total += 1;
        read += usize::from(image.read);
    }
    if read < total {
        return ShiftPlan::Reading { read, total };
    }

    let chosen: HashSet<_> = images.iter().map(|image| image.path.as_path()).collect();
    let mut by_stem = HashMap::<_, Vec<_>>::new();
    for path in tab_files.iter().map(PathBuf::as_path) {
        if (supports_sidecar(path) || is_jpeg(path))
            && let Some(stem) = folder_and_stem(path)
        {
            by_stem.entry(stem).or_default().push(path);
        }
    }
    let mut plan = ReadyShift {
        rows: Vec::new(),
        no_time: 0,
        unsupported: 0,
        shared_sidecar: Vec::new(),
        out_of_range: Vec::new(),
        sidecars: 0,
        image_files: 0,
        unchosen_partners: 0,
        nothing_to_change: shift == 0 && zone_minutes.is_none(),
    };
    for (image, key) in images.iter().zip(camera_keys(images)) {
        let path = image.path.as_path();
        if unticked.contains(&key) {
            continue;
        }
        if !supports_rating(path) {
            plan.unsupported += 1;
            continue;
        }
        let raw = supports_sidecar(path);
        let neighbours = folder_and_stem(path)
            .and_then(|stem| by_stem.get(&stem))
            .into_iter()
            .flatten()
            .copied()
            .filter(|&other| other != path);
        if raw && neighbours.clone().any(supports_sidecar) {
            plan.shared_sidecar.push(image.path.clone());
            continue;
        }
        let Some(old) = usable_time(image) else {
            plan.no_time += 1;
            continue;
        };
        let Some(new) =
            shift_local(old.as_str(), shift).and_then(|local| CaptureTime::parse(&local))
        else {
            plan.out_of_range.push(image.path.clone());
            continue;
        };
        plan.sidecars += usize::from(raw);
        plan.image_files += usize::from(!raw);
        let partner_kind = if raw { is_jpeg } else { supports_sidecar };
        if (raw || is_jpeg(path))
            && neighbours
                .filter(|other| !chosen.contains(other))
                .any(partner_kind)
        {
            plan.unchosen_partners += 1;
        }
        plan.rows.push(ShiftRow {
            path: image.path.clone(),
            old: old.clone(),
            new,
            change: CaptureTimeChange {
                expected: old.as_str().to_owned(),
                shift_seconds: shift,
                zone_minutes,
            },
        });
    }
    ShiftPlan::Ready(plan)
}

/// The typed time zone is not `±hh:mm` within ±14:00.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZoneError;

/// The typed time zone in minutes east of UTC (C4-Q7); `None` when empty.
pub fn parse_zone(text: &str) -> Result<Option<i16>, ZoneError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    let [sign @ (b'+' | b'-'), h1, h2, b':', m1, m2] = text.as_bytes() else {
        return Err(ZoneError);
    };
    if ![h1, h2, m1, m2].into_iter().all(u8::is_ascii_digit) {
        return Err(ZoneError);
    }
    let digit = |b: &u8| i16::from(b - b'0');
    let hours = digit(h1) * 10 + digit(h2);
    let minutes = digit(m1) * 10 + digit(m2);
    let offset = hours * 60 + minutes;
    if minutes > 59 || offset > 840 || (*sign == b'-' && offset == 0) {
        return Err(ZoneError);
    }
    Ok(Some(if *sign == b'-' { -offset } else { offset }))
}

/// Why the known time cannot be used with the current image (C4-Q6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KnownTimeBlock {
    NoTime,
    NotShifted,
}

/// Finds the current image's old time in a Ready plan; called on a Ready plan only. C5 plans with shift zero first, since
/// the old time is needed to calculate the shift from the known time.
pub fn known_time_reference<'a>(
    plan: &'a ReadyShift,
    current: &Path,
    images: &[ShiftImage],
    unticked: &[CameraKey],
) -> Result<&'a CaptureTime, KnownTimeBlock> {
    if let Some(row) = plan.rows.iter().find(|row| row.path == current) {
        return Ok(&row.old);
    }
    if let Some(image) = images.iter().find(|image| image.path == current)
        && supports_rating(current)
        && !plan.shared_sidecar.iter().any(|path| path == current)
        && !plan.out_of_range.iter().any(|path| path == current)
        && usable_time(image).is_none()
        && !unticked.contains(&camera_key(image, images))
    {
        return Err(KnownTimeBlock::NoTime);
    }
    Err(KnownTimeBlock::NotShifted)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn image(path: &str) -> ShiftImage {
        ShiftImage {
            path: path.into(),
            read: true,
            time: CaptureTime::parse("2026:10:30 15:03:12"),
            make: None,
            model: None,
            serial_number: None,
        }
    }

    fn camera(model: &str, serial: Option<&str>) -> ShiftImage {
        ShiftImage {
            model: Some(model.into()),
            serial_number: serial.map(str::to_owned),
            ..image("a.ARW")
        }
    }

    fn key(camera: Option<&str>, serial: SerialPart) -> CameraKey {
        CameraKey {
            camera: camera.map(str::to_owned),
            serial,
        }
    }

    fn group(camera: Option<&str>, serial: SerialPart, count: usize) -> CameraShiftGroup {
        CameraShiftGroup {
            key: key(camera, serial),
            count,
        }
    }

    #[test]
    fn camera_groups_combine_a_single_body_with_missing_serials() {
        let images = [
            camera("Z9", Some(" 9 ")),
            camera("Z9", Some("  ")),
            camera("Z9", None),
        ];
        assert_eq!(
            camera_groups(&images),
            [group(Some("Z9"), SerialPart::Any, 3)]
        );
        assert_eq!(
            camera_key(&images[0], &images),
            key(Some("Z9"), SerialPart::Any)
        );
    }

    #[test]
    fn camera_groups_split_distinct_bodies_and_sort_by_name_then_serial() {
        let images = [
            camera("Nikon", Some("9")),
            camera("NIKON", Some("5")),
            camera("Nikon", None),
            camera("Nikon", Some(" 10 ")),
            camera("Nikon", Some("9")),
            camera("alpha", None),
            image("unknown.JPG"),
            ShiftImage {
                serial_number: Some("12".into()),
                ..image("serial-only.JPG")
            },
        ];
        assert_eq!(
            camera_groups(&images),
            [
                group(Some("alpha"), SerialPart::Any, 1),
                group(Some("NIKON"), SerialPart::Any, 1),
                group(Some("Nikon"), SerialPart::Number("10".into()), 1),
                group(Some("Nikon"), SerialPart::Number("9".into()), 2),
                group(Some("Nikon"), SerialPart::NoNumber, 1),
                group(None, SerialPart::Any, 2),
            ],
        );
        assert_eq!(
            camera_key(&images[3], &images),
            key(Some("Nikon"), SerialPart::Number("10".into()))
        );
        assert_eq!(camera_key(&images[7], &images), key(None, SerialPart::Any));
    }

    #[test]
    fn parse_shift_field_takes_only_unsigned_ascii_digits() {
        assert_eq!(parse_shift_field(""), Some(0));
        assert_eq!(parse_shift_field("   "), Some(0));
        assert_eq!(parse_shift_field(" 90 "), Some(90));
        assert_eq!(parse_shift_field("4294967295"), Some(u32::MAX));
        for invalid in ["-1", "+1", "1.5", "x", "4294967296", "９"] {
            assert_eq!(parse_shift_field(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn shift_seconds_and_parts_normalize_signed_fields_without_overflow() {
        for backwards in [false, true] {
            let seconds = shift_seconds(backwards, 0, 0, 90, 0);
            assert_eq!(seconds, if backwards { -5400 } else { 5400 });
            assert_eq!(
                shift_parts(seconds),
                ShiftParts {
                    backwards,
                    days: 0,
                    hours: 1,
                    minutes: 30,
                    seconds: 0
                }
            );
        }
        let largest = u32::MAX;
        let total = 90_061 * i64::from(largest);
        assert_eq!(
            shift_seconds(false, largest, largest, largest, largest),
            total
        );
        assert_eq!(
            shift_seconds(true, largest, largest, largest, largest),
            -total
        );
        let parts = shift_parts(i64::MIN);
        assert!(parts.backwards);
        assert_eq!(
            parts.days * 86_400
                + u64::from(parts.hours) * 3600
                + u64::from(parts.minutes) * 60
                + u64::from(parts.seconds),
            i64::MIN.unsigned_abs(),
        );
    }

    #[test]
    fn parse_known_time_requires_a_complete_valid_local_time() {
        assert_eq!(
            parse_known_time(" 2026-10-30 15:03:12 ").unwrap().as_str(),
            "2026:10:30 15:03:12"
        );
        assert!(parse_known_time("2024-02-29 00:00:00").is_some());
        for invalid in [
            "2023-02-29 00:00:00",
            "2026-13-01 00:00:00",
            "2026-10-30 24:00:00",
            "0000-01-01 00:00:00",
            "2026-10-30 15:03",
            "2026-10-30T15:03:12",
            "2026:10:30 15:03:12",
            "2026-10-30 15-03-12",
            "2026-10-30 15:03:12Z",
        ] {
            assert_eq!(parse_known_time(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn known_shift_crosses_year_end_and_leap_day_in_both_directions() {
        for (old, new, seconds) in [
            ("2026-10-30 14:03:12", "2026-10-30 15:03:12", 3600),
            ("2025-12-31 23:59:59", "2026-01-01 00:00:00", 1),
            ("2024-02-28 23:00:00", "2024-03-01 00:00:00", 90_000),
        ] {
            let old = parse_known_time(old).unwrap();
            let new = parse_known_time(new).unwrap();
            assert_eq!(known_shift(&new, &old), Some(seconds));
            assert_eq!(known_shift(&old, &new), Some(-seconds));
        }
        let invalid = CaptureTime::parse("2026:02:30 10:00:00").unwrap();
        assert_eq!(known_shift(&invalid, &invalid), None);
    }

    fn files(paths: &[&str]) -> Vec<PathBuf> {
        paths.iter().map(PathBuf::from).collect()
    }

    fn ready(plan: ShiftPlan) -> ReadyShift {
        let ShiftPlan::Ready(plan) = plan else {
            panic!("expected a ready plan");
        };
        plan
    }

    #[test]
    fn reading_counts_all_writable_images_even_when_unticked_or_sharing_a_sidecar() {
        let images = [
            ShiftImage {
                read: false,
                ..camera("unticked", None)
            },
            image("b.JPG"),
            ShiftImage {
                read: false,
                ..image("unsupported.png")
            },
        ];
        let tab = files(&["a.ARW", "a.NEF", "b.JPG", "unsupported.png"]);
        let unticked = [camera_key(&images[0], &images)];
        assert_eq!(
            plan_shift(&images, &tab, &unticked, 3600, None),
            ShiftPlan::Reading { read: 1, total: 2 },
        );
        let plan = ready(plan_shift(&images[1..], &tab, &[], 3600, None));
        assert_eq!(plan.unsupported, 1);
        assert_eq!(plan.rows.len(), 1);
    }

    #[test]
    fn plan_counts_each_left_out_image_once_and_keeps_rows_in_input_order() {
        let mut images = [
            image("last.JPG"),
            ShiftImage {
                time: None,
                ..image("bad.png")
            },
            ShiftImage {
                time: None,
                ..image("TN1.ARW")
            },
            ShiftImage {
                time: None,
                ..image("missing.JPG")
            },
            ShiftImage {
                time: CaptureTime::parse("2026:02:30 10:00:00"),
                ..image("invalid.JPG")
            },
            ShiftImage {
                time: CaptureTime::parse("0000:01:01 10:00:00"),
                ..image("year-zero.JPG")
            },
            ShiftImage {
                time: CaptureTime::parse("9999:12:31 23:59:59"),
                ..image("overflow.JPG")
            },
            ShiftImage {
                time: None,
                ..camera("unticked", None)
            },
            image("first.ARW"),
        ];
        images[7].path = "unticked.TIF".into();
        let mut tab: Vec<_> = images.iter().map(|img| img.path.clone()).collect();
        tab.push("tn1.NEF".into());
        let plan = ready(plan_shift(
            &images,
            &tab,
            &[camera_key(&images[7], &images)],
            3600,
            Some(120),
        ));
        assert_eq!(
            plan.rows
                .iter()
                .map(|row| row.path.clone())
                .collect::<Vec<_>>(),
            files(&["last.JPG", "first.ARW"]),
        );
        assert_eq!(plan.unsupported, 1);
        assert_eq!(plan.shared_sidecar, files(&["TN1.ARW"]));
        assert_eq!(plan.no_time, 3);
        assert_eq!(plan.out_of_range, files(&["overflow.JPG"]));
        assert_eq!((plan.sidecars, plan.image_files), (1, 1));
        assert_eq!(plan.rows[0].old.as_str(), "2026:10:30 15:03:12");
        assert_eq!(plan.rows[0].new.as_str(), "2026:10:30 16:03:12");
        assert_eq!(
            plan.rows[0].change,
            CaptureTimeChange {
                expected: "2026:10:30 15:03:12".into(),
                shift_seconds: 3600,
                zone_minutes: Some(120)
            },
        );
        assert!(plan.can_apply());
    }

    #[test]
    fn plan_names_both_chosen_raws_sharing_a_sidecar_in_input_order() {
        let tab = files(&["TN1.ARW", "tn1.NEF"]);
        let images = [image("tn1.NEF"), image("TN1.ARW")];
        let plan = ready(plan_shift(&images, &tab, &[], 1, None));
        assert_eq!(plan.shared_sidecar, files(&["tn1.NEF", "TN1.ARW"]));
        assert!(!plan.can_apply());
    }

    #[test]
    fn plan_counts_unchosen_raw_jpeg_partners_once_per_row() {
        let tab = files(&["a.ARW", "A.JPG", "a.JpEg"]);
        let mut images = [
            image("a.ARW"),
            ShiftImage {
                make: Some("other camera".into()),
                ..image("A.JPG")
            },
            image("a.JpEg"),
        ];
        let plan = |images: &[ShiftImage], unticked: &[CameraKey]| {
            ready(plan_shift(images, &tab, unticked, 1, None))
        };
        assert_eq!(plan(&images, &[]).unchosen_partners, 0);
        assert_eq!(plan(&images[..1], &[]).unchosen_partners, 1);
        assert_eq!(plan(&images[1..2], &[]).unchosen_partners, 1);
        let unticked = [camera_key(&images[1], &images)];
        assert_eq!(plan(&images, &unticked).unchosen_partners, 0);
        images[1].time = None;
        let missing = plan(&images, &[]);
        assert_eq!(missing.no_time, 1);
        assert_eq!(missing.unchosen_partners, 0);
    }

    #[test]
    fn plan_matches_only_raws_and_jpegs_inside_the_same_folder() {
        let images = [image("one/a.ARW"), image("two/a.JPG")];
        let tab = files(&[
            "one/a.ARW",
            "one/a.DNG",
            "one/a.TIF",
            "two/a.JPG",
            "three/a.NEF",
        ]);
        let plan = ready(plan_shift(&images, &tab, &[], 1, None));
        assert_eq!(plan.unchosen_partners, 0);
        assert!(plan.shared_sidecar.is_empty());
        let embedded = [image("one/a.DNG"), image("one/a.TIF")];
        let plan = ready(plan_shift(&embedded, &tab, &[], 1, None));
        assert_eq!(plan.image_files, 2);
        assert_eq!(plan.unchosen_partners, 0);
        assert!(plan.shared_sidecar.is_empty());
    }

    #[test]
    fn plan_with_zero_shift_can_apply_only_when_a_zone_will_be_written() {
        let images = [image("a.JPG")];
        let unchanged = ready(plan_shift(&images, &[], &[], 0, None));
        assert!(unchanged.nothing_to_change);
        assert!(!unchanged.can_apply());
        let zone_only = ready(plan_shift(&images, &[], &[], 0, Some(0)));
        assert!(!zone_only.nothing_to_change);
        assert!(zone_only.can_apply());
        assert_eq!(zone_only.rows[0].new, zone_only.rows[0].old);
        assert_eq!(zone_only.rows[0].change.zone_minutes, Some(0));
        assert!(!ready(plan_shift(&[], &[], &[], 0, Some(0))).can_apply());
        let unchecked_zone = ready(plan_shift(&images, &[], &[], 0, Some(841)));
        assert_eq!(unchecked_zone.rows[0].change.zone_minutes, Some(841));
    }

    #[test]
    fn parse_zone_requires_a_signed_offset_within_fourteen_hours() {
        assert_eq!(parse_zone(""), Ok(None));
        assert_eq!(parse_zone("  "), Ok(None));
        for (text, minutes) in [
            (" +02:00 ", 120),
            ("-09:30", -570),
            ("+14:00", 840),
            ("-14:00", -840),
            ("+00:00", 0),
        ] {
            assert_eq!(parse_zone(text), Ok(Some(minutes)));
        }
        for invalid in [
            "+14:01", "-14:01", "+00:60", "-00:00", "+2", "+0200", "02:00", "Z",
        ] {
            assert_eq!(parse_zone(invalid), Err(ZoneError), "{invalid}");
        }
    }

    #[test]
    fn known_time_reference_returns_the_old_time_or_the_reason_it_cannot_be_used() {
        let images = [
            image("ready.JPG"),
            ShiftImage {
                time: None,
                ..image("missing.JPG")
            },
            ShiftImage {
                time: CaptureTime::parse("2026:02:30 10:00:00"),
                ..image("invalid.JPG")
            },
            ShiftImage {
                make: Some("unticked".into()),
                time: None,
                ..image("unticked.JPG")
            },
            ShiftImage {
                time: None,
                ..image("bad.png")
            },
            ShiftImage {
                time: None,
                ..image("shared.ARW")
            },
            ShiftImage {
                time: CaptureTime::parse("9999:12:31 23:59:59"),
                ..image("overflow.JPG")
            },
        ];
        let tab = files(&["shared.ARW", "shared.NEF", "unselected.JPG"]);
        let unticked = [camera_key(&images[3], &images)];
        let plan = ready(plan_shift(&images, &tab, &unticked, 1, None));
        let reference = |path| known_time_reference(&plan, Path::new(path), &images, &unticked);
        assert_eq!(
            reference("ready.JPG").unwrap().as_str(),
            "2026:10:30 15:03:12"
        );
        for path in ["missing.JPG", "invalid.JPG"] {
            assert_eq!(reference(path), Err(KnownTimeBlock::NoTime));
        }
        for path in [
            "unticked.JPG",
            "bad.png",
            "shared.ARW",
            "overflow.JPG",
            "unselected.JPG",
        ] {
            assert_eq!(reference(path), Err(KnownTimeBlock::NotShifted));
        }
    }
}
