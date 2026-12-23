//! Texts for matching GPX tracks (ADR 0028 L7, task rule 13).

use std::path::Path;

use rawstride_map::{GpxError, GpxTime, MAX_GPX_FILE_SIZE};

use crate::catalog_shell::local_date_text;
use crate::catalog_text::{missing_skipped_text, offline_skipped_text};
use crate::match_gpx::{ImageList, MatchCounts, NotWritten};
use crate::match_gpx_files::GpxState;

#[derive(Clone, Copy, Debug)]
pub enum MatchGpxWindowText {
    /// The menu item that opens the window.
    MenuItem,
    Title,
    /// The heading of the list of GPX files.
    Files,
    /// The button that opens the file dialog.
    Add,
    /// The button that takes a file away from the list.
    Remove,
    /// The title of the file dialog.
    ChooseFiles,
    /// The file dialog's name for the type of file.
    FileType,
    /// No GPX file with a track is in the list.
    NoTrack,
    /// GPX files are being read or their tracks prepared.
    Calculating,
    Cancel,
}

pub fn match_gpx_window_text(text: MatchGpxWindowText) -> &'static str {
    match text {
        MatchGpxWindowText::MenuItem => "Match GPX Track…",
        MatchGpxWindowText::Title => "Match GPX Track",
        MatchGpxWindowText::Files => "GPX files",
        MatchGpxWindowText::Add => "Add…",
        MatchGpxWindowText::Remove => "Remove",
        MatchGpxWindowText::ChooseFiles => "Choose GPX Files",
        MatchGpxWindowText::FileType => "GPX files",
        MatchGpxWindowText::NoTrack => "No track is chosen",
        MatchGpxWindowText::Calculating => "Calculating…",
        MatchGpxWindowText::Cancel => "Cancel",
    }
}

/// The name of each file, and of its folder too when another has the same name, letter case aside
/// (L7-Q26).
pub fn match_gpx_file_names(paths: &[&Path]) -> Vec<String> {
    let names: Vec<String> = paths.iter().map(|path| last_name(path)).collect();
    let lower: Vec<String> = names.iter().map(|name| name.to_lowercase()).collect();
    let is_alone = |name: &String| lower.iter().filter(|other| *other == name).count() == 1;
    names
        .iter()
        .zip(&lower)
        .zip(paths)
        .map(|((name, lower), path)| match path.parent() {
            Some(folder) if !is_alone(lower) => format!("{name} (in {})", last_name(folder)),
            _ => name.clone(),
        })
        .collect()
}

/// The last part of a path; the root of a disk has no other name than its path.
fn last_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// What a file holds, that it is being read, or why it cannot be used. `offset_at` gives the zone
/// that the times are shown in, in minutes east of UTC.
pub fn match_gpx_file_text(state: &GpxState, offset_at: impl Fn(GpxTime) -> Option<i16>) -> String {
    let file = match state {
        GpxState::Reading => return "Reading…".to_owned(),
        GpxState::Refused(error) => return match_gpx_error_text(error),
        GpxState::Usable(file) => file,
    };
    let tracks = match file.tracks.len() {
        1 => "1 track".to_owned(),
        count => format!("{count} tracks"),
    };
    let times = match_gpx_times_text(file.earliest, file.latest, offset_at);
    match file.skipped {
        0 => format!("{tracks}, {times}"),
        1 => format!("{tracks}, {times}, 1 point skipped"),
        count => format!("{tracks}, {times}, {count} points skipped"),
    }
}

/// Why a GPX file cannot be used (L7-Q8). The row names the file.
fn match_gpx_error_text(error: &GpxError) -> String {
    match error {
        GpxError::Unreadable(reason) => format!("The file could not be read: {reason}"),
        GpxError::TooLarge => {
            let megabytes = MAX_GPX_FILE_SIZE / 1_000_000;
            format!("The file is larger than {megabytes} MB.")
        }
        GpxError::Damaged => "The file is damaged or incomplete.".to_owned(),
        GpxError::NotGpx => "The file is not a GPX file.".to_owned(),
        GpxError::NoTrack => "The file has no recorded track.".to_owned(),
        GpxError::NoUsablePoint { skipped: 0 } => {
            "The file has no track point with a usable time and position.".to_owned()
        }
        GpxError::NoUsablePoint { skipped: 1 } => {
            "The file has no track point with a usable time and position (1 point skipped)."
                .to_owned()
        }
        GpxError::NoUsablePoint { skipped } => format!(
            "The file has no track point with a usable time and position ({skipped} points skipped)."
        ),
    }
}

/// The times from `earliest` to `latest` (L7-Q25), each with the offset at that moment. Both are
/// in UTC when one of them has none.
fn match_gpx_times_text(
    earliest: GpxTime,
    latest: GpxTime,
    offset_at: impl Fn(GpxTime) -> Option<i16>,
) -> String {
    let offsets = offset_at(earliest).zip(offset_at(latest));
    let (first_offset, last_offset) = offsets.unzip();
    let (first_day, first_clock) = date_and_clock(earliest, first_offset);
    let (last_day, last_clock) = date_and_clock(latest, last_offset);
    let (first_zone, last_zone) = (zone_name(first_offset), zone_name(last_offset));
    if first_day == last_day && first_offset == last_offset {
        format!("{first_day} {first_clock}–{last_clock} ({first_zone})")
    } else {
        format!("{first_day} {first_clock} ({first_zone}) – {last_day} {last_clock} ({last_zone})")
    }
}

fn date_and_clock(time: GpxTime, offset: Option<i16>) -> (String, String) {
    const DAY: i64 = 86_400;

    let offset = i64::from(offset.unwrap_or(0)) * 60;
    let minute = (time.seconds.rem_euclid(DAY) + offset).rem_euclid(DAY) / 60;
    (
        local_date_text(time.seconds, offset),
        format!("{:02}:{:02}", minute / 60, minute % 60),
    )
}

fn zone_name(offset: Option<i16>) -> String {
    let Some(minutes) = offset else {
        return "UTC".to_owned();
    };
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.unsigned_abs();
    format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// One of the two choices of images (L7-Q4).
pub fn match_gpx_list_text(list: ImageList, count: usize) -> String {
    match list {
        ImageList::Marked => format!("The {count} marked"),
        ImageList::Shown => format!("All {count} shown"),
    }
}

/// The number of images when none is marked and there is nothing to choose.
pub fn match_gpx_images_text(count: usize) -> String {
    if count == 1 {
        "1 image".to_owned()
    } else {
        format!("{count} images")
    }
}

/// The progress while the images' metadata is read, `None` when none of them waits for it.
pub fn match_gpx_reading_text(counts: &MatchCounts) -> Option<String> {
    let waiting = *counts.not_written.get(&NotWritten::NotReadYet)?;
    let read = counts.read;
    let total = read + waiting;
    (waiting > 0).then(|| format!("Reading metadata: {read} of {total}"))
}

/// The line for the images that are not to be written for `reason`, `None` for none and for the
/// reasons the window does not show.
pub fn match_gpx_not_written_text(reason: NotWritten, count: usize) -> Option<String> {
    if count == 0 {
        return None;
    }
    let one = count == 1;
    Some(match reason {
        NotWritten::NotConnected => offline_skipped_text(count),
        NotWritten::Missing => missing_skipped_text(count),
        NotWritten::Skipped if one => {
            "1 image skipped: it is an export, or its file type is not supported.".to_owned()
        }
        NotWritten::Skipped => format!(
            "{count} images skipped: they are exports, or their file type is not supported."
        ),
        NotWritten::Unreadable if one => {
            "1 image skipped: its metadata could not be read.".to_owned()
        }
        NotWritten::Unreadable => {
            format!("{count} images skipped: their metadata could not be read.")
        }
        NotWritten::HasPosition if one => "1 image already has a position.".to_owned(),
        NotWritten::HasPosition => format!("{count} images already have a position."),
        NotWritten::NotReadYet
        | NotWritten::NoCaptureTime
        | NotWritten::ImpossibleZone
        | NotWritten::NoTrack
        | NotWritten::GapTooLong
        | NotWritten::OutsideTracks => return None,
    })
}

/// The status line when the window could not be opened, with the system's reason.
pub fn match_gpx_not_opened_text(reason: &str) -> String {
    format!("Match GPX Track could not be opened: {reason}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_fixed_texts_and_its_error() {
        use MatchGpxWindowText::*;
        assert_eq!(match_gpx_window_text(MenuItem), "Match GPX Track…");
        assert_eq!(match_gpx_window_text(Title), "Match GPX Track");
        assert_eq!(match_gpx_window_text(Files), "GPX files");
        assert_eq!(match_gpx_window_text(Add), "Add…");
        assert_eq!(match_gpx_window_text(Remove), "Remove");
        assert_eq!(match_gpx_window_text(ChooseFiles), "Choose GPX Files");
        assert_eq!(match_gpx_window_text(FileType), "GPX files");
        assert_eq!(match_gpx_window_text(NoTrack), "No track is chosen");
        assert_eq!(match_gpx_window_text(Calculating), "Calculating…");
        assert_eq!(match_gpx_window_text(Cancel), "Cancel");
        assert_eq!(
            match_gpx_not_opened_text("Out of memory."),
            "Match GPX Track could not be opened: Out of memory."
        );
    }

    #[test]
    fn files_with_the_same_name_show_their_folders_and_the_others_only_their_names() {
        let names = |paths: &[&str]| {
            let paths: Vec<_> = paths.iter().map(Path::new).collect();
            match_gpx_file_names(&paths)
        };
        assert_eq!(names(&[]), [""; 0]);
        assert_eq!(names(&["/trip/Phone/a.gpx"]), ["a.gpx"]);
        assert_eq!(
            names(&["/trip/Phone/a.gpx", "/trip/b.gpx", "/trip/Watch/A.GPX"]),
            ["a.gpx (in Phone)", "b.gpx", "A.GPX (in Watch)"]
        );
        // A disk's root has no name of its own.
        let root = names(&["/a.gpx", "/trip/a.gpx"]);
        assert_eq!(root, ["a.gpx (in /)", "a.gpx (in trip)"]);
    }

    /// 2026-07-15 00:00 UTC.
    const DAY: i64 = 1_784_073_600;

    fn at(seconds: i64) -> GpxTime {
        GpxTime { seconds, nanos: 0 }
    }

    fn clock(hour: i64, minute: i64) -> GpxTime {
        at(DAY + hour * 3_600 + minute * 60)
    }

    #[test]
    fn times_on_one_date_with_one_offset_share_them() {
        let text = |offset| match_gpx_times_text(clock(6, 12), clock(14, 47), |_| offset);
        assert_eq!(text(Some(120)), "2026-07-15 08:12–16:47 (UTC+02:00)");
        assert_eq!(text(Some(0)), "2026-07-15 06:12–14:47 (UTC+00:00)");
        assert_eq!(text(Some(-210)), "2026-07-15 02:42–11:17 (UTC-03:30)");
        assert_eq!(text(Some(345)), "2026-07-15 11:57–20:32 (UTC+05:45)");
        // Far to the east the same moments are on two dates.
        assert_eq!(text(Some(780)), {
            "2026-07-15 19:12 (UTC+13:00) – 2026-07-16 03:47 (UTC+13:00)"
        });
        // The seconds are left out, not rounded.
        let late = at(DAY + 59);
        assert_eq!(
            match_gpx_times_text(late, late, |_| Some(0)),
            "2026-07-15 00:00–00:00 (UTC+00:00)"
        );
    }

    #[test]
    fn times_over_midnight_or_a_clock_change_are_both_written_out() {
        assert_eq!(
            match_gpx_times_text(clock(21, 30), clock(22, 30), |_| Some(120)),
            "2026-07-15 23:30 (UTC+02:00) – 2026-07-16 00:30 (UTC+02:00)"
        );
        // 2026-10-25 01:00 UTC: 02:30 comes twice.
        let change = 1_792_890_000;
        let zone = |time: GpxTime| Some(if time.seconds < change { 120 } else { 60 });
        assert_eq!(
            match_gpx_times_text(at(change - 1_800), at(change + 1_800), zone),
            "2026-10-25 02:30 (UTC+02:00) – 2026-10-25 02:30 (UTC+01:00)"
        );
    }

    #[test]
    fn without_an_offset_for_both_the_times_are_in_utc() {
        assert_eq!(
            match_gpx_times_text(clock(6, 12), clock(14, 47), |_| None),
            "2026-07-15 06:12–14:47 (UTC)"
        );
        let only_first = |time| (time == clock(20, 0)).then_some(120);
        assert_eq!(
            match_gpx_times_text(clock(20, 0), clock(25, 0), only_first),
            "2026-07-15 20:00 (UTC) – 2026-07-16 01:00 (UTC)"
        );
        let only_last = |time| (time == clock(14, 47)).then_some(120);
        assert_eq!(
            match_gpx_times_text(clock(6, 12), clock(14, 47), only_last),
            "2026-07-15 06:12–14:47 (UTC)"
        );
    }

    #[test]
    fn each_error_of_a_gpx_file_has_its_text() {
        use std::io::{Error, ErrorKind};
        for (error, text) in [
            (
                GpxError::Unreadable(Error::new(ErrorKind::NotFound, "gone")),
                "The file could not be read: gone",
            ),
            (GpxError::TooLarge, "The file is larger than 100 MB."),
            (GpxError::Damaged, "The file is damaged or incomplete."),
            (GpxError::NotGpx, "The file is not a GPX file."),
            (GpxError::NoTrack, "The file has no recorded track."),
            (
                GpxError::NoUsablePoint { skipped: 0 },
                "The file has no track point with a usable time and position.",
            ),
            (
                GpxError::NoUsablePoint { skipped: 1 },
                "The file has no track point with a usable time and position (1 point skipped).",
            ),
            (
                GpxError::NoUsablePoint { skipped: 12 },
                "The file has no track point with a usable time and position (12 points skipped).",
            ),
        ] {
            assert_eq!(match_gpx_error_text(&error), text);
        }
    }

    #[test]
    fn the_choice_of_images_holds_its_number() {
        assert_eq!(match_gpx_list_text(ImageList::Marked, 88), "The 88 marked");
        assert_eq!(match_gpx_list_text(ImageList::Marked, 1), "The 1 marked");
        assert_eq!(match_gpx_list_text(ImageList::Shown, 240), "All 240 shown");
        assert_eq!(match_gpx_images_text(1), "1 image");
        assert_eq!(match_gpx_images_text(240), "240 images");
    }

    #[test]
    fn the_progress_counts_the_images_read_and_not_read_yet_only() {
        let mut counts = MatchCounts {
            images: 9,
            read: 2,
            ..MatchCounts::default()
        };
        assert_eq!(match_gpx_reading_text(&counts), None);
        counts.not_written.insert(NotWritten::Missing, 4);
        assert_eq!(match_gpx_reading_text(&counts), None);
        counts.not_written.insert(NotWritten::NotReadYet, 3);
        assert_eq!(
            match_gpx_reading_text(&counts).as_deref(),
            Some("Reading metadata: 2 of 5")
        );
    }

    #[test]
    fn each_reason_has_its_line_for_one_and_for_several_and_none_for_no_image() {
        for (reason, one, several) in [
            (
                NotWritten::NotConnected,
                "1 image skipped: its disk is not connected.",
                "3 images skipped: their disk is not connected.",
            ),
            (
                NotWritten::Missing,
                "1 image skipped: its file was not found.",
                "3 images skipped: their files were not found.",
            ),
            (
                NotWritten::Skipped,
                "1 image skipped: it is an export, or its file type is not supported.",
                "3 images skipped: they are exports, or their file type is not supported.",
            ),
            (
                NotWritten::Unreadable,
                "1 image skipped: its metadata could not be read.",
                "3 images skipped: their metadata could not be read.",
            ),
            (
                NotWritten::HasPosition,
                "1 image already has a position.",
                "3 images already have a position.",
            ),
        ] {
            let text = |count| match_gpx_not_written_text(reason, count);
            assert_eq!(text(0), None);
            assert_eq!(text(1).as_deref(), Some(one));
            assert_eq!(text(3).as_deref(), Some(several));
        }
        for reason in [NotWritten::NotReadYet, NotWritten::NoTrack] {
            assert_eq!(match_gpx_not_written_text(reason, 3), None);
        }
    }
}
