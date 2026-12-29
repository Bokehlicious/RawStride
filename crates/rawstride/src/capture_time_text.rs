//! Texts for adjusting capture time (ADR 0020 C4, §3.4, task rule 13).

use rawstride_metadata::WriteError;
use rawstride_metadata::capture_time::{CaptureTimeChange, CaptureTimeReport, DateCreatedChange};
use rawstride_metadata::safe_write::OriginalState;
use rawstride_metadata::write_plan::WriteNotice;

use crate::capture_shift::{CameraKey, KnownTimeBlock, SerialPart, ShiftParts, ZoneError};
use crate::info_panel::{Language, property_label};

#[derive(Clone, Copy, Debug)]
pub enum CaptureWindowText {
    Title,
    Shift,
    KnownTime,
    Forwards,
    Backwards,
    Days,
    Hours,
    Minutes,
    Seconds,
    Zone,
    ZoneHint,
    Apply,
    Cancel,
}

pub fn capture_window_text(text: CaptureWindowText) -> &'static str {
    match text {
        CaptureWindowText::Title => "Adjust Capture Time",
        CaptureWindowText::Shift => "Shift",
        CaptureWindowText::KnownTime => "Known time",
        CaptureWindowText::Forwards => "Forwards",
        CaptureWindowText::Backwards => "Backwards",
        CaptureWindowText::Days => "Days",
        CaptureWindowText::Hours => "Hours",
        CaptureWindowText::Minutes => "Minutes",
        CaptureWindowText::Seconds => "Seconds",
        CaptureWindowText::Zone => "Time zone",
        CaptureWindowText::ZoneHint => "for example +02:00",
        CaptureWindowText::Apply => "Apply",
        CaptureWindowText::Cancel => "Cancel",
    }
}

/// A local time in Exif form as the window shows it; any other text as it is.
pub fn shown_time_text(exif_local: &str) -> String {
    let shape = b"0000:00:00 00:00:00";
    if exif_local.len() == shape.len()
        && exif_local.bytes().zip(shape).all(|(byte, expected)| {
            if *expected == b'0' {
                byte.is_ascii_digit()
            } else {
                byte == *expected
            }
        })
    {
        exif_local.replacen(':', "-", 2)
    } else {
        exif_local.to_owned()
    }
}

/// A local time as the window shows it, with its zone when one is given.
pub fn shown_time_with_zone_text(exif_local: &str, zone_minutes: Option<i16>) -> String {
    let time = shown_time_text(exif_local);
    let Some(minutes) = zone_minutes else {
        return time;
    };
    let sign = if minutes < 0 { '-' } else { '+' };
    let magnitude = minutes.unsigned_abs();
    let hours = magnitude / 60;
    let minutes = magnitude % 60;
    format!("{time} {sign}{hours:02}:{minutes:02}")
}

/// A camera among the chosen images and its count (C4-Q4).
pub fn camera_group_text(key: &CameraKey, count: usize) -> String {
    match (key.camera.as_deref(), &key.serial, count) {
        (Some(camera), SerialPart::Any, 1) => format!("{camera}: 1 image"),
        (Some(camera), SerialPart::Any, n) => format!("{camera}: {n} images"),
        (Some(camera), SerialPart::Number(serial), 1) => format!("{camera} ({serial}): 1 image"),
        (Some(camera), SerialPart::Number(serial), n) => format!("{camera} ({serial}): {n} images"),
        (Some(camera), SerialPart::NoNumber, 1) => format!("{camera} (no serial number): 1 image"),
        (Some(camera), SerialPart::NoNumber, n) => {
            format!("{camera} (no serial number): {n} images")
        }
        (None, _, 1) => "Unknown camera: 1 image".to_owned(),
        (None, _, n) => format!("Unknown camera: {n} images"),
    }
}

/// The progress while capture times are read (C4-Q3).
pub fn reading_capture_times_text(read: usize, total: usize) -> String {
    format!("Reading capture times: {read} of {total}")
}

/// A shift (C4-Q5), for example `+1 h 30 min`. A duration written with unit symbols, like a time,
/// not a sentence: the non-zero parts are joined in this fixed order. A language with another order
/// of units changes this one function.
pub fn shift_text(parts: &ShiftParts) -> String {
    let mut units = Vec::new();
    if parts.days != 0 {
        units.push(format!("{} d", parts.days));
    }
    if parts.hours != 0 {
        units.push(format!("{} h", parts.hours));
    }
    if parts.minutes != 0 {
        units.push(format!("{} min", parts.minutes));
    }
    if parts.seconds != 0 {
        units.push(format!("{} s", parts.seconds));
    }
    if units.is_empty() {
        return "No shift".to_owned();
    }
    let sign = if parts.backwards { '−' } else { '+' };
    format!("{sign}{}", units.join(" "))
}

/// A shift field that is not a whole number (C4-Q5).
pub fn shift_field_error_text() -> String {
    "Use whole numbers of 0 or more.".to_owned()
}

/// A known time in another form than the one asked for (C4-Q6).
pub fn known_time_error_text() -> String {
    "Type the time as YYYY-MM-DD hh:mm:ss.".to_owned()
}

/// A time zone in another form, or out of range (C4-Q7).
pub fn zone_error_text(_: &ZoneError) -> String {
    "Type the time zone as +hh:mm or -hh:mm, from -14:00 to +14:00.".to_owned()
}

/// Why the known time cannot be used with the current image (C4-Q6).
pub fn known_time_block_text(block: &KnownTimeBlock) -> String {
    match block {
        KnownTimeBlock::NoTime => "The current image has no capture time.".to_owned(),
        KnownTimeBlock::NotShifted => {
            "The current image is not among the images to shift.".to_owned()
        }
    }
}

/// How many images the list before writing shows (C4-Q8).
pub const SHIFT_LIST_LIMIT: usize = 10;

/// One image in the list before writing (C4-Q8).
pub fn shift_row_text(name: &str, old: &str, new: &str, zone_minutes: Option<i16>) -> String {
    let old = shown_time_text(old);
    let new = shown_time_with_zone_text(new, zone_minutes);
    format!("{name}: {old} → {new}")
}

/// How many images the list leaves out (C4-Q8).
pub fn more_rows_text(more: usize) -> String {
    format!("… and {more} more")
}

/// What will be changed (C4-Q9). `images` is the sum of the other two, as `ReadyShift` counts them,
/// so only one sidecar or one image file alone is one image.
pub fn shift_count_text(images: usize, sidecars: usize, image_files: usize) -> String {
    match (images, sidecars, image_files) {
        (_, 0, 0) => "No images will be changed.".to_owned(),
        (1, 1, 0) => "1 image: 1 sidecar will be changed.".to_owned(),
        (1, 0, 1) => "1 image: 1 image file will be changed.".to_owned(),
        (n, 1, 0) => format!("{n} images: 1 sidecar will be changed."),
        (n, s, 0) => format!("{n} images: {s} sidecars will be changed."),
        (n, 0, 1) => format!("{n} images: 1 image file will be changed."),
        (n, 0, f) => format!("{n} images: {f} image files will be changed."),
        (n, 1, 1) => format!("{n} images: 1 sidecar and 1 image file will be changed."),
        (n, 1, f) => format!("{n} images: 1 sidecar and {f} image files will be changed."),
        (n, s, 1) => format!("{n} images: {s} sidecars and 1 image file will be changed."),
        (n, s, f) => format!("{n} images: {s} sidecars and {f} image files will be changed."),
    }
}

/// That image files are changed in the file itself (C4-Q9).
pub fn image_files_changed_text() -> String {
    "JPEG, TIFF and DNG files are changed in the file itself; their old capture time is not kept."
        .to_owned()
}

/// When Date Created and the digitized time move (C4-Q10).
pub fn date_created_rule_text() -> String {
    let date_created = property_label("photoshop:DateCreated", Language::En);
    format!(
        "{date_created} and the digitized time move with the capture time only where they equal it; \
         otherwise they are left as they are, and a {date_created} that was left is named in the \
         summary."
    )
}

/// How many images have a RAW+JPEG partner that is not chosen (C4-Q11).
pub fn unchosen_partners_text(count: usize) -> String {
    match count {
        1 => "1 image has a RAW+JPEG partner that is not chosen.".to_owned(),
        n => format!("{n} images have a RAW+JPEG partner that is not chosen."),
    }
}

/// How many images have no capture time (C4-Q2).
pub fn no_time_count_text(n: usize) -> String {
    match n {
        1 => "1 image has no capture time and is left out.".to_owned(),
        n => format!("{n} images have no capture time and are left out."),
    }
}

/// How many files cannot be written (C4-Q2).
pub fn unsupported_count_text(n: usize) -> String {
    match n {
        1 => "1 file cannot hold a capture time and is left out.".to_owned(),
        n => format!("{n} files cannot hold a capture time and are left out."),
    }
}

/// A RAW left out because it shares its sidecar (C4-Q2).
pub fn shared_sidecar_text(name: &str) -> String {
    format!("{name}: left out, another RAW file has the same name and shares its sidecar")
}

/// An image left out because its new time is out of range (C4-Q2).
pub fn out_of_range_text(name: &str) -> String {
    format!("{name}: left out, the new time would be outside the years 1–9999")
}

/// The answer to one image's write (C4-Q12); the caller shows a `Written`'s notices.
pub fn capture_report_text(
    name: &str,
    change: &CaptureTimeChange,
    report: &CaptureTimeReport,
) -> String {
    match report {
        CaptureTimeReport::Written {
            old,
            new,
            date_created,
            ..
        }
        | CaptureTimeReport::WrittenAndKept {
            old,
            new,
            date_created,
            ..
        } => {
            let old = shown_time_text(old);
            let new = shown_time_with_zone_text(new, change.zone_minutes);
            let label = property_label("photoshop:DateCreated", Language::En);
            match date_created {
                DateCreatedChange::NotPresent => format!("{name}: {old} → {new}"),
                DateCreatedChange::Moved => format!("{name}: {old} → {new}; {label} moved too"),
                DateCreatedChange::Left => {
                    format!("{name}: {old} → {new}; {label} was left as it was")
                }
            }
        }
        CaptureTimeReport::Unchanged => format!("{name}: unchanged, there was nothing to change"),
        CaptureTimeReport::NoCaptureTime => {
            format!("{name}: not changed, the file has no capture time that can be changed")
        }
        CaptureTimeReport::Changed { found } => {
            let found = shown_time_text(found);
            format!(
                "{name}: not changed, the capture time changed since it was shown (now {found}); \
                 press F5 and try again"
            )
        }
        CaptureTimeReport::OutOfRange => {
            format!("{name}: not changed, the new time would be outside the years 1–9999")
        }
    }
}

/// Why one image was not written, by the error's kind only (ADR 0020 §4 point 1).
pub fn capture_error_text(name: &str, error: &WriteError) -> String {
    match error {
        WriteError::ReadOnly => format!("{name}: not changed, the file is read-only"),
        WriteError::Locked => format!("{name}: not changed, the file is open in another program"),
        WriteError::NotWritten(_) => {
            format!("{name}: not changed, the metadata tool could not write the file")
        }
        WriteError::NoJournal => format!("{name}: not changed, the write log could not be opened"),
        WriteError::CaptureTimeChanged => {
            format!("{name}: not changed, its capture time has changed since it was matched")
        }
        WriteError::ExifToolTooOld => {
            format!(
                "{name}: not changed, the metadata tool is too old or its version could not be read"
            )
        }
        WriteError::Other(_) => {
            format!("{name}: not changed, the file's metadata could not be changed")
        }
        WriteError::Lost(_) => {
            format!("{name}: the write stopped unexpectedly; the file may have been changed")
        }
        WriteError::ChangedMeanwhile => format!(
            "{name}: another program was saving the file at the same time; nothing was saved"
        ),
        WriteError::RemovedMeanwhile => format!(
            "{name}: another program removed the file while it was being saved; nothing was saved"
        ),
        WriteError::NotSafe { original, .. } => match original {
            OriginalState::Intact => format!(
                "{name}: not changed, the metadata could not be written safely; the file is unchanged"
            ),
            OriginalState::AtBackup(path) => {
                let backup = path.file_name().map_or_else(
                    || path.display().to_string().into(),
                    |file| file.to_string_lossy(),
                );
                format!(
                    "{name}: the metadata could not be written safely; the original is now {backup}"
                )
            }
            OriginalState::Replaced => format!(
                "{name}: the file was written but the final check failed; the earlier version is kept as a backup"
            ),
        },
    }
}

/// A write's notice, by its kind only (ADR 0020 §4 point 2).
pub fn capture_notice_text(notice: &WriteNotice) -> String {
    match notice {
        WriteNotice::Truncated { property } => format!(
            "{field} was truncated in IIM; XMP has the whole text",
            field = property_label(property, Language::En)
        ),
        WriteNotice::IimConvertedToUtf8 => "The IIM texts were rewritten as UTF-8".to_owned(),
        WriteNotice::ConflictKept { property } => format!(
            "{field}: the conflict is unresolved and was not written",
            field = property_label(property, Language::En)
        ),
        WriteNotice::DigestNotWritten => {
            "No new IIM checksum was written, because IIM and XMP still differ".to_owned()
        }
        WriteNotice::QualifiersKept { property } => format!(
            "{field} was not written: it has qualifiers RawStride cannot keep",
            field = property_label(property, Language::En)
        ),
    }
}

/// The status line's part while a capture-time batch runs (C5-Q6).
pub fn capturing_text(current: usize, total: usize) -> String {
    format!("Changing capture times {current} of {total} …")
}

/// The status line when every image was written with nothing to name (C5-Q9).
pub fn capture_changed_text(images: usize) -> String {
    match images {
        1 => "Capture time changed for 1 image".to_owned(),
        n => format!("Capture time changed for {n} images"),
    }
}

/// How many of the batch's images were written (C5-Q9): the status line and the summary's first
/// line.
pub fn capture_written_count_text(written: usize, total: usize) -> String {
    match total {
        1 => format!("{written} of 1 image changed"),
        n => format!("{written} of {n} images changed"),
    }
}

/// How many images already had the asked-for time (C5-Q9).
pub fn already_right_text(images: usize) -> String {
    match images {
        1 => "1 image was already right".to_owned(),
        n => format!("{n} images were already right"),
    }
}

/// A notice of one written image in the summary (C5-Q9, ADR 0020 §4 point 2).
pub fn capture_notice_line_text(name: &str, notice: &WriteNotice) -> String {
    format!("{name}: {notice}", notice = capture_notice_text(notice))
}

#[derive(Clone, Copy, Debug)]
pub enum CaptureSummaryText {
    Title,
    TryAgain,
    Ok,
    /// The tooltip of a button greyed while other metadata writes run (C5-Q10).
    WaitForWrites,
}

/// The summary window's title, buttons and tooltip (C5-Q9, C5-Q10, C5-Q12).
pub fn capture_summary_text(text: CaptureSummaryText) -> &'static str {
    match text {
        CaptureSummaryText::Title => "Capture Times Changed",
        CaptureSummaryText::TryAgain => "Try Again",
        CaptureSummaryText::Ok => "OK",
        CaptureSummaryText::WaitForWrites => "Wait until the other metadata writes are done",
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn capture_window_labels() {
        use super::{CaptureWindowText::*, capture_window_text};

        for (text, expected) in [
            (Title, "Adjust Capture Time"),
            (Shift, "Shift"),
            (KnownTime, "Known time"),
            (Forwards, "Forwards"),
            (Backwards, "Backwards"),
            (Days, "Days"),
            (Hours, "Hours"),
            (Minutes, "Minutes"),
            (Seconds, "Seconds"),
            (Zone, "Time zone"),
            (ZoneHint, "for example +02:00"),
            (Apply, "Apply"),
            (Cancel, "Cancel"),
        ] {
            assert_eq!(capture_window_text(text), expected);
        }
    }

    use std::path::PathBuf;

    use rawstride_metadata::safe_write::Stage;

    use super::*;
    use crate::capture_shift::shift_parts;

    const OLD: &str = "2026:10:30 15:03:12";
    const NEW: &str = "2026:10:30 16:33:12";

    #[test]
    fn shown_time_accepts_only_the_exif_local_shape() {
        assert_eq!(shown_time_text(OLD), "2026-10-30 15:03:12");
        for text in [
            "2026:10:30T15:03:12",
            "2026:10:3x 15:03:12",
            "2026:10:30 15-03:12",
            "2026:10:30 15:03:12+02:00",
            "2026:10:30 15:03:12.123",
            "2026:10:30",
            "é026:10:30 15:03:1",
        ] {
            assert_eq!(shown_time_text(text), text);
        }
    }

    #[test]
    fn shown_time_with_zone_formats_signed_minutes() {
        for (zone, expected) in [
            (None, "2026-10-30 15:03:12"),
            (Some(0), "2026-10-30 15:03:12 +00:00"),
            (Some(65), "2026-10-30 15:03:12 +01:05"),
            (Some(-570), "2026-10-30 15:03:12 -09:30"),
            (Some(i16::MIN), "2026-10-30 15:03:12 -546:08"),
        ] {
            assert_eq!(shown_time_with_zone_text(OLD, zone), expected);
        }
    }

    #[test]
    fn camera_groups_format_serials_and_counts() {
        for (serial, singular, plural) in [
            (
                SerialPart::Any,
                "Canon EOS R5: 1 image",
                "Canon EOS R5: 2 images",
            ),
            (
                SerialPart::Number("043011000327".into()),
                "Canon EOS R5 (043011000327): 1 image",
                "Canon EOS R5 (043011000327): 2 images",
            ),
            (
                SerialPart::NoNumber,
                "Canon EOS R5 (no serial number): 1 image",
                "Canon EOS R5 (no serial number): 2 images",
            ),
        ] {
            let mut key = CameraKey {
                camera: Some("Canon EOS R5".into()),
                serial,
            };
            assert_eq!(camera_group_text(&key, 1), singular);
            assert_eq!(camera_group_text(&key, 2), plural);
            key.camera = None;
            assert_eq!(camera_group_text(&key, 1), "Unknown camera: 1 image");
            assert_eq!(camera_group_text(&key, 2), "Unknown camera: 2 images");
        }
    }

    #[test]
    fn reading_progress_formats_read_and_total() {
        assert_eq!(
            reading_capture_times_text(3, 10),
            "Reading capture times: 3 of 10"
        );
    }

    #[test]
    fn shift_formats_only_nonzero_parts_in_order() {
        for (seconds, expected) in [
            (0, "No shift"),
            (45, "+45 s"),
            (5400, "+1 h 30 min"),
            (93784, "+1 d 2 h 3 min 4 s"),
            (-172805, "−2 d 5 s"),
        ] {
            assert_eq!(shift_text(&shift_parts(seconds)), expected);
        }
    }

    #[test]
    fn input_errors_and_known_time_blocks_give_specific_guidance() {
        assert_eq!(shift_field_error_text(), "Use whole numbers of 0 or more.");
        assert_eq!(
            known_time_error_text(),
            "Type the time as YYYY-MM-DD hh:mm:ss."
        );
        assert_eq!(
            zone_error_text(&ZoneError),
            "Type the time zone as +hh:mm or -hh:mm, from -14:00 to +14:00."
        );
        assert_eq!(
            known_time_block_text(&KnownTimeBlock::NoTime),
            "The current image has no capture time."
        );
        assert_eq!(
            known_time_block_text(&KnownTimeBlock::NotShifted),
            "The current image is not among the images to shift."
        );
    }

    #[test]
    fn shift_list_formats_times_and_omitted_rows() {
        assert_eq!(SHIFT_LIST_LIMIT, 10);
        assert_eq!(
            shift_row_text("a.jpg", OLD, NEW, None),
            "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 16:33:12"
        );
        assert_eq!(
            shift_row_text("a.jpg", OLD, NEW, Some(120)),
            "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 16:33:12 +02:00"
        );
        assert_eq!(more_rows_text(1), "… and 1 more");
        assert_eq!(more_rows_text(5), "… and 5 more");
    }

    #[test]
    fn confirmation_formats_each_kind_of_count() {
        for (images, sidecars, image_files, expected) in [
            (0, 0, 0, "No images will be changed."),
            (1, 1, 0, "1 image: 1 sidecar will be changed."),
            (3, 3, 0, "3 images: 3 sidecars will be changed."),
            (1, 0, 1, "1 image: 1 image file will be changed."),
            (3, 0, 3, "3 images: 3 image files will be changed."),
            (
                2,
                1,
                1,
                "2 images: 1 sidecar and 1 image file will be changed.",
            ),
            (
                12,
                1,
                11,
                "12 images: 1 sidecar and 11 image files will be changed.",
            ),
            (
                3,
                2,
                1,
                "3 images: 2 sidecars and 1 image file will be changed.",
            ),
            (
                5,
                2,
                3,
                "5 images: 2 sidecars and 3 image files will be changed.",
            ),
        ] {
            assert_eq!(shift_count_text(images, sidecars, image_files), expected);
        }
    }

    #[test]
    fn confirmation_explains_writes_and_unchosen_partners() {
        assert_eq!(
            image_files_changed_text(),
            "JPEG, TIFF and DNG files are changed in the file itself; their old capture time is not kept."
        );
        assert_eq!(
            date_created_rule_text(),
            "Date Created and the digitized time move with the capture time only where they equal it; \
             otherwise they are left as they are, and a Date Created that was left is named in the \
             summary."
        );
        assert!(
            date_created_rule_text()
                .contains(&property_label("photoshop:DateCreated", Language::En))
        );
        assert_eq!(
            unchosen_partners_text(1),
            "1 image has a RAW+JPEG partner that is not chosen."
        );
        assert_eq!(
            unchosen_partners_text(2),
            "2 images have a RAW+JPEG partner that is not chosen."
        );
    }

    #[test]
    fn left_out_texts_explain_why() {
        assert_eq!(
            no_time_count_text(1),
            "1 image has no capture time and is left out."
        );
        assert_eq!(
            no_time_count_text(3),
            "3 images have no capture time and are left out."
        );
        assert_eq!(
            unsupported_count_text(1),
            "1 file cannot hold a capture time and is left out."
        );
        assert_eq!(
            unsupported_count_text(2),
            "2 files cannot hold a capture time and are left out."
        );
        assert_eq!(
            shared_sidecar_text("a.ARW"),
            "a.ARW: left out, another RAW file has the same name and shares its sidecar"
        );
        assert_eq!(
            out_of_range_text("a.jpg"),
            "a.jpg: left out, the new time would be outside the years 1–9999"
        );
    }

    #[test]
    fn written_report_shows_each_date_created_outcome_and_zone_only_changes() {
        let mut change = CaptureTimeChange {
            expected: OLD.into(),
            shift_seconds: 5400,
            zone_minutes: None,
        };
        let label = property_label("photoshop:DateCreated", Language::En);
        for (date_created, expected) in [
            (
                DateCreatedChange::NotPresent,
                "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 16:33:12",
            ),
            (
                DateCreatedChange::Moved,
                "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 16:33:12; Date Created moved too",
            ),
            (
                DateCreatedChange::Left,
                "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 16:33:12; Date Created was left as it was",
            ),
        ] {
            let report = CaptureTimeReport::Written {
                old: OLD.into(),
                new: NEW.into(),
                date_created,
                notices: vec![WriteNotice::DigestNotWritten],
            };
            let text = capture_report_text("a.jpg", &change, &report);
            assert_eq!(text, expected);
            assert_eq!(
                text.contains(&label),
                date_created != DateCreatedChange::NotPresent
            );
        }

        change.shift_seconds = 0;
        change.zone_minutes = Some(120);
        let report = CaptureTimeReport::Written {
            old: OLD.into(),
            new: OLD.into(),
            date_created: DateCreatedChange::NotPresent,
            notices: Vec::new(),
        };
        assert_eq!(
            capture_report_text("a.jpg", &change, &report),
            "a.jpg: 2026-10-30 15:03:12 → 2026-10-30 15:03:12 +02:00"
        );
    }

    #[test]
    fn nonwriting_reports_explain_the_outcome() {
        let change = CaptureTimeChange {
            expected: OLD.into(),
            shift_seconds: 5400,
            zone_minutes: None,
        };
        for (report, expected) in [
            (
                CaptureTimeReport::Unchanged,
                "a.jpg: unchanged, there was nothing to change",
            ),
            (
                CaptureTimeReport::NoCaptureTime,
                "a.jpg: not changed, the file has no capture time that can be changed",
            ),
            (
                CaptureTimeReport::Changed { found: NEW.into() },
                "a.jpg: not changed, the capture time changed since it was shown (now 2026-10-30 16:33:12); press F5 and try again",
            ),
            (
                CaptureTimeReport::OutOfRange,
                "a.jpg: not changed, the new time would be outside the years 1–9999",
            ),
        ] {
            assert_eq!(capture_report_text("a.jpg", &change, &report), expected);
        }
    }

    #[test]
    fn write_errors_hide_tool_name_and_payloads() {
        for (error, expected) in [
            (
                WriteError::ReadOnly,
                "a.jpg: not changed, the file is read-only",
            ),
            (
                WriteError::Locked,
                "a.jpg: not changed, the file is open in another program",
            ),
            (
                WriteError::NotWritten("Warning: y".into()),
                "a.jpg: not changed, the metadata tool could not write the file",
            ),
            (
                WriteError::NoJournal,
                "a.jpg: not changed, the write log could not be opened",
            ),
            (
                WriteError::ExifToolTooOld,
                "a.jpg: not changed, the metadata tool is too old or its version could not be read",
            ),
            (
                WriteError::Other("ExifTool said x".into()),
                "a.jpg: not changed, the file's metadata could not be changed",
            ),
        ] {
            let text = capture_error_text("a.jpg", &error);
            assert_eq!(text, expected);
            assert!(!text.contains("ExifTool"));
            if let WriteError::Other(payload) | WriteError::NotWritten(payload) = error {
                assert!(!text.contains(&payload));
            }
        }
    }

    #[test]
    fn a_lost_write_never_says_that_the_file_is_unchanged() {
        assert_eq!(
            capture_error_text("a.jpg", &WriteError::Lost("ExifTool".into())),
            "a.jpg: the write stopped unexpectedly; the file may have been changed"
        );
    }

    #[test]
    fn a_write_another_program_stopped_says_that_nothing_was_saved() {
        assert_eq!(
            capture_error_text("a.ARW", &WriteError::ChangedMeanwhile),
            "a.ARW: another program was saving the file at the same time; nothing was saved"
        );
        assert_eq!(
            capture_error_text("a.ARW", &WriteError::RemovedMeanwhile),
            "a.ARW: another program removed the file while it was being saved; nothing was saved"
        );
    }

    #[test]
    fn safe_write_errors_describe_where_the_original_is() {
        for (original, stage, expected) in [
            (
                OriginalState::Intact,
                Stage::Verify,
                "a.jpg: not changed, the metadata could not be written safely; the file is unchanged",
            ),
            (
                OriginalState::AtBackup(PathBuf::from("photos/backup/a.pwbak-1.jpg")),
                Stage::Replace,
                "a.jpg: the metadata could not be written safely; the original is now a.pwbak-1.jpg",
            ),
            (
                OriginalState::AtBackup(PathBuf::from("/")),
                Stage::Replace,
                "a.jpg: the metadata could not be written safely; the original is now /",
            ),
            (
                OriginalState::Replaced,
                Stage::FinalCheck,
                "a.jpg: the file was written but the final check failed; the earlier version is kept as a backup",
            ),
        ] {
            let error = WriteError::NotSafe {
                stage,
                original,
                reason: "tool error".into(),
            };
            assert_eq!(capture_error_text("a.jpg", &error), expected);
        }
    }

    #[test]
    fn write_notices_use_english_property_labels() {
        let property = "Iptc4xmpCore:Location".to_owned();
        for (notice, expected) in [
            (
                WriteNotice::Truncated {
                    property: property.clone(),
                },
                "Sublocation was truncated in IIM; XMP has the whole text",
            ),
            (
                WriteNotice::IimConvertedToUtf8,
                "The IIM texts were rewritten as UTF-8",
            ),
            (
                WriteNotice::ConflictKept {
                    property: property.clone(),
                },
                "Sublocation: the conflict is unresolved and was not written",
            ),
            (
                WriteNotice::DigestNotWritten,
                "No new IIM checksum was written, because IIM and XMP still differ",
            ),
            (
                WriteNotice::QualifiersKept { property },
                "Sublocation was not written: it has qualifiers RawStride cannot keep",
            ),
        ] {
            assert_eq!(capture_notice_text(&notice), expected);
        }
    }

    #[test]
    fn batch_progress_and_end_texts_count_singular_and_plural() {
        assert_eq!(capturing_text(1, 1), "Changing capture times 1 of 1 …");
        assert_eq!(capturing_text(2, 5), "Changing capture times 2 of 5 …");
        assert_eq!(capture_changed_text(1), "Capture time changed for 1 image");
        assert_eq!(capture_changed_text(4), "Capture time changed for 4 images");
        assert_eq!(capture_written_count_text(0, 1), "0 of 1 image changed");
        assert_eq!(capture_written_count_text(1, 1), "1 of 1 image changed");
        assert_eq!(capture_written_count_text(3, 5), "3 of 5 images changed");
        assert_eq!(already_right_text(1), "1 image was already right");
        assert_eq!(already_right_text(2), "2 images were already right");
    }

    #[test]
    fn summary_notice_lines_name_the_file_and_the_notice() {
        assert_eq!(
            capture_notice_line_text("a.jpg", &WriteNotice::DigestNotWritten),
            "a.jpg: No new IIM checksum was written, because IIM and XMP still differ"
        );
        assert_eq!(
            capture_notice_line_text(
                "b.ARW",
                &WriteNotice::Truncated {
                    property: "Iptc4xmpCore:Location".into()
                }
            ),
            "b.ARW: Sublocation was truncated in IIM; XMP has the whole text"
        );
    }

    #[test]
    fn summary_window_labels() {
        use super::{CaptureSummaryText::*, capture_summary_text};

        for (text, expected) in [
            (Title, "Capture Times Changed"),
            (TryAgain, "Try Again"),
            (Ok, "OK"),
            (
                WaitForWrites,
                "Wait until the other metadata writes are done",
            ),
        ] {
            assert_eq!(capture_summary_text(text), expected);
        }
    }
}
