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
    LongestGap,
    /// Follows the longest gap's number.
    LongestGapSuffix,
    /// The box that leaves images with a position as they are.
    KeepPositions,
    IncludeAltitude,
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
        MatchGpxWindowText::LongestGap => "Longest gap in the track",
        MatchGpxWindowText::LongestGapSuffix => " min",
        MatchGpxWindowText::KeepPositions => "Leave images that have a position as they are",
        MatchGpxWindowText::IncludeAltitude => "Include altitude",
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

/// The label of the zone's field, for the images with a capture time but no zone (L7-Q28).
pub fn match_gpx_zone_text(count: usize) -> String {
    if count == 1 {
        "Time zone for the 1 image without one (empty: this computer's)".to_owned()
    } else {
        format!("Time zone for the {count} images without one (empty: this computer's)")
    }
}

/// The button that writes (L7-Q27): without a number when there is nothing to write and until every
/// image has been read. While the tracks are calculated there is nothing to write.
pub fn match_gpx_write_text(counts: &MatchCounts) -> String {
    match match_gpx_write_count(counts) {
        None => "Write Images".to_owned(),
        Some(1) => "Write 1 Image".to_owned(),
        Some(count) => format!("Write {count} Images"),
    }
}

/// The number on the button that writes; without one the button cannot be pressed.
pub fn match_gpx_write_count(counts: &MatchCounts) -> Option<usize> {
    (counts.to_write > 0 && counts.all_read()).then_some(counts.to_write)
}

/// The lines of the counts, in their order (L7-Q29). In place of the number of images that get a
/// position stands why it is not known: `without_tracks` or `calculating`.
pub fn match_gpx_count_lines(
    counts: &MatchCounts,
    without_tracks: bool,
    calculating: bool,
) -> Vec<String> {
    /// The other reasons have no line.
    const REASONS: [NotWritten; 11] = [
        NotWritten::NotConnected,
        NotWritten::Missing,
        NotWritten::Skipped,
        NotWritten::SharesSidecar,
        NotWritten::FolderUnreadable,
        NotWritten::Unreadable,
        NotWritten::HasPosition,
        NotWritten::OutsideTracks,
        NotWritten::GapTooLong,
        NotWritten::NoCaptureTime,
        NotWritten::ImpossibleZone,
    ];

    let to_write = if without_tracks {
        Some(match_gpx_window_text(MatchGpxWindowText::NoTrack).to_owned())
    } else if calculating {
        Some(match_gpx_window_text(MatchGpxWindowText::Calculating).to_owned())
    } else {
        match_gpx_to_write_text(counts.to_write)
    };
    let reasons = REASONS
        .into_iter()
        .filter_map(|reason| match_gpx_not_written_text(reason, *counts.not_written.get(&reason)?));
    [
        to_write,
        match_gpx_replaced_text(counts.replaced),
        match_gpx_clock_change_text(counts.in_clock_change),
    ]
    .into_iter()
    .flatten()
    .chain(reasons)
    .collect()
}

fn match_gpx_to_write_text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 image gets a position.".to_owned()),
        _ => Some(format!("{count} images get a position.")),
    }
}

fn match_gpx_replaced_text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 of them has a position that is replaced.".to_owned()),
        _ => Some(format!("{count} of them have a position that is replaced.")),
    }
}

fn match_gpx_clock_change_text(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some(
            "1 image was taken in the hour of a clock change: check it on the map (yellow)."
                .to_owned(),
        ),
        _ => Some(format!(
            "{count} images were taken in the hour of a clock change: check them on the map \
             (yellow)."
        )),
    }
}

/// The line for the images that are not to be written for `reason`, `None` for none and for the
/// reasons the window does not show.
fn match_gpx_not_written_text(reason: NotWritten, count: usize) -> Option<String> {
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
        NotWritten::SharesSidecar if one => {
            "1 image skipped: another RAW file has the same name and shares its sidecar.".to_owned()
        }
        NotWritten::SharesSidecar => format!(
            "{count} images skipped: other RAW files have the same names and share their sidecars."
        ),
        NotWritten::FolderUnreadable if one => {
            "1 image skipped: its folder could not be read.".to_owned()
        }
        NotWritten::FolderUnreadable => {
            format!("{count} images skipped: their folders could not be read.")
        }
        NotWritten::Unreadable if one => {
            "1 image skipped: its metadata could not be read.".to_owned()
        }
        NotWritten::Unreadable => {
            format!("{count} images skipped: their metadata could not be read.")
        }
        NotWritten::HasPosition if one => "1 image already has a position.".to_owned(),
        NotWritten::HasPosition => format!("{count} images already have a position."),
        NotWritten::OutsideTracks if one => "1 image is outside the track.".to_owned(),
        NotWritten::OutsideTracks => format!("{count} images are outside the track."),
        NotWritten::GapTooLong if one => "1 image is in too long a gap in the track.".to_owned(),
        NotWritten::GapTooLong => format!("{count} images are in too long a gap in the track."),
        NotWritten::NoCaptureTime if one => "1 image has no capture time.".to_owned(),
        NotWritten::NoCaptureTime => format!("{count} images have no capture time."),
        NotWritten::ImpossibleZone if one => {
            "1 image has a time zone that cannot be used.".to_owned()
        }
        NotWritten::ImpossibleZone => {
            format!("{count} images have a time zone that cannot be used.")
        }
        NotWritten::NotReadYet | NotWritten::NoTrack => return None,
    })
}

/// The status line when the window could not be opened, with the system's reason.
pub fn match_gpx_not_opened_text(reason: &str) -> String {
    format!("Match GPX Track could not be opened: {reason}")
}

/// The row in Tasks and the status line while the positions are written (L7-Q42).
pub fn match_gpx_writing_text(answered: usize, total: usize) -> String {
    format!("Writing positions: {answered} of {total}")
}

/// The row in Tasks after Stop, without numbers, since the images not reached would count
/// (L7-Q46).
pub fn match_gpx_stopping_text() -> &'static str {
    "Stopping…"
}

/// The status line after Stop (L7-Q46).
pub fn match_gpx_stopping_status_text() -> &'static str {
    "Writing positions: stopping…"
}

/// When the program is closed: the images of a stopped run whose turn never came (L7-Q44).
pub fn match_gpx_not_reached_text(count: usize) -> String {
    if count == 1 {
        "1 image was not reached when positions were written, and is unchanged.".to_owned()
    } else {
        format!("{count} images were not reached when positions were written, and are unchanged.")
    }
}

/// An image whose write never answered: in Tasks' error list, and when the program is closed
/// (L7-Q44).
pub fn match_gpx_not_known_text(file: &str) -> String {
    format!("{file}: the position may or may not have been written.")
}

/// The texts of the window with the summary, besides its lines (T688).
#[derive(Clone, Copy, Debug)]
pub enum MatchGpxSummaryText {
    Title,
    Ok,
    /// The button that marks the images that got a position (L7-Q1, T689).
    MarkWritten,
    /// The status line when the run ends while another tab is the active one (L7-Q49).
    InItsTab,
}

pub fn match_gpx_summary_text(text: MatchGpxSummaryText) -> &'static str {
    match text {
        MatchGpxSummaryText::Title => "Positions Written",
        MatchGpxSummaryText::Ok => "OK",
        MatchGpxSummaryText::MarkWritten => "Mark Written Images",
        MatchGpxSummaryText::InItsTab => {
            "The writing of positions has ended. The summary is shown in the tab it was started from."
        }
    }
}

/// The summary's lines that count images.
#[derive(Clone, Copy, Debug)]
pub enum MatchGpxSummaryLine {
    GotPosition,
    /// Of those that got one: not in the tab's shown images (L7-Q50). It follows `GotPosition`,
    /// which "them" are.
    NotShown,
    /// Of those that will be marked: hidden from the map's filmstrip by a box under it (L7-Q50).
    NotInStrip,
    KeptPosition,
    ChangedInWindow,
    NotReached,
    /// Above the names of those that failed.
    Failed,
    /// The failed images that are not named.
    MoreFailed,
    /// The failed images whose file may have the position all the same (L7-Q51).
    MayHavePosition,
}

/// A line of the summary, `None` for no image.
pub fn match_gpx_summary_line(line: MatchGpxSummaryLine, count: usize) -> Option<String> {
    use MatchGpxSummaryLine as Line;

    if count == 0 {
        return None;
    }
    let one = count == 1;
    Some(match line {
        Line::GotPosition if one => "1 image got a position.".to_owned(),
        Line::GotPosition => format!("{count} images got a position."),
        Line::NotShown if one => {
            "1 of them is not shown in the tab now and will not be marked.".to_owned()
        }
        Line::NotShown => {
            format!("{count} of them are not shown in the tab now and will not be marked.")
        }
        Line::NotInStrip if one => "1 of them is not shown in the filmstrip.".to_owned(),
        Line::NotInStrip => format!("{count} of them are not shown in the filmstrip."),
        Line::KeptPosition if one => "1 image kept the position it had.".to_owned(),
        Line::KeptPosition => format!("{count} images kept the position they had."),
        Line::ChangedInWindow if one => {
            "1 image was left out: its position was being changed in the metadata window."
                .to_owned()
        }
        Line::ChangedInWindow => format!(
            "{count} images were left out: their position was being changed in the metadata window."
        ),
        Line::NotReached if one => "1 image was not reached, and is unchanged.".to_owned(),
        Line::NotReached => format!("{count} images were not reached, and are unchanged."),
        Line::Failed if one => "1 image failed:".to_owned(),
        Line::Failed => format!("{count} images failed:"),
        Line::MoreFailed => format!("and {count} more"),
        Line::MayHavePosition => {
            format!("{count} of them may have got the position and will not be marked.")
        }
    })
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
        assert_eq!(
            match_gpx_window_text(LongestGap),
            "Longest gap in the track"
        );
        assert_eq!(match_gpx_window_text(LongestGapSuffix), " min");
        assert_eq!(
            match_gpx_window_text(KeepPositions),
            "Leave images that have a position as they are"
        );
        assert_eq!(match_gpx_window_text(IncludeAltitude), "Include altitude");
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
                NotWritten::SharesSidecar,
                "1 image skipped: another RAW file has the same name and shares its sidecar.",
                "3 images skipped: other RAW files have the same names and share their sidecars.",
            ),
            (
                NotWritten::FolderUnreadable,
                "1 image skipped: its folder could not be read.",
                "3 images skipped: their folders could not be read.",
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
            (
                NotWritten::OutsideTracks,
                "1 image is outside the track.",
                "3 images are outside the track.",
            ),
            (
                NotWritten::GapTooLong,
                "1 image is in too long a gap in the track.",
                "3 images are in too long a gap in the track.",
            ),
            (
                NotWritten::NoCaptureTime,
                "1 image has no capture time.",
                "3 images have no capture time.",
            ),
            (
                NotWritten::ImpossibleZone,
                "1 image has a time zone that cannot be used.",
                "3 images have a time zone that cannot be used.",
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

    #[test]
    fn the_counts_have_their_order_and_no_line_for_nothing() {
        let lines = |counts: &MatchCounts| match_gpx_count_lines(counts, false, false);
        assert_eq!(lines(&MatchCounts::default()), [""; 0]);
        let mut counts = MatchCounts {
            to_write: 1,
            replaced: 1,
            in_clock_change: 1,
            ..MatchCounts::default()
        };
        assert_eq!(
            lines(&counts),
            [
                "1 image gets a position.",
                "1 of them has a position that is replaced.",
                "1 image was taken in the hour of a clock change: check it on the map (yellow).",
            ]
        );
        (counts.to_write, counts.replaced, counts.in_clock_change) = (7, 3, 2);
        counts.not_written = [
            (NotWritten::NotConnected, 2),
            (NotWritten::Missing, 2),
            (NotWritten::Skipped, 2),
            (NotWritten::SharesSidecar, 2),
            (NotWritten::FolderUnreadable, 2),
            (NotWritten::NotReadYet, 2),
            (NotWritten::Unreadable, 2),
            (NotWritten::HasPosition, 2),
            (NotWritten::NoCaptureTime, 2),
            (NotWritten::ImpossibleZone, 2),
            (NotWritten::NoTrack, 2),
            (NotWritten::GapTooLong, 2),
            (NotWritten::OutsideTracks, 2),
        ]
        .into();
        assert_eq!(
            lines(&counts),
            [
                "7 images get a position.",
                "3 of them have a position that is replaced.",
                "2 images were taken in the hour of a clock change: check them on the map \
                 (yellow).",
                "2 images skipped: their disk is not connected.",
                "2 images skipped: their files were not found.",
                "2 images skipped: they are exports, or their file type is not supported.",
                "2 images skipped: other RAW files have the same names and share their sidecars.",
                "2 images skipped: their folders could not be read.",
                "2 images skipped: their metadata could not be read.",
                "2 images already have a position.",
                "2 images are outside the track.",
                "2 images are in too long a gap in the track.",
                "2 images have no capture time.",
                "2 images have a time zone that cannot be used.",
            ]
        );
    }

    #[test]
    fn without_tracks_or_while_calculating_the_first_line_says_so() {
        let counts = MatchCounts {
            not_written: [(NotWritten::NoTrack, 4), (NotWritten::NoCaptureTime, 1)].into(),
            ..MatchCounts::default()
        };
        let timeless = "1 image has no capture time.";
        assert_eq!(
            match_gpx_count_lines(&counts, true, false),
            ["No track is chosen", timeless]
        );
        assert_eq!(
            match_gpx_count_lines(&counts, false, true),
            ["Calculating…", timeless]
        );
    }

    #[test]
    fn the_write_button_has_a_number_only_when_every_image_is_read() {
        let text = |to_write, waiting| {
            let mut counts = MatchCounts {
                to_write,
                ..MatchCounts::default()
            };
            if waiting > 0 {
                counts.not_written.insert(NotWritten::NotReadYet, waiting);
            }
            match_gpx_write_text(&counts)
        };
        assert_eq!(text(0, 0), "Write Images");
        assert_eq!(text(1, 0), "Write 1 Image");
        assert_eq!(text(212, 0), "Write 212 Images");
        assert_eq!(text(0, 1), "Write Images");
        assert_eq!(text(1, 1), "Write Images");
        assert_eq!(text(212, 1), "Write Images");
    }

    #[test]
    fn the_texts_when_the_program_is_closed_during_a_run() {
        assert_eq!(
            match_gpx_not_reached_text(1),
            "1 image was not reached when positions were written, and is unchanged."
        );
        assert_eq!(
            match_gpx_not_reached_text(40),
            "40 images were not reached when positions were written, and are unchanged."
        );
        assert_eq!(
            match_gpx_not_known_text("TN1.ARW"),
            "TN1.ARW: the position may or may not have been written."
        );
    }

    #[test]
    fn the_texts_while_the_positions_are_written_and_after_stop() {
        assert_eq!(match_gpx_writing_text(0, 1), "Writing positions: 0 of 1");
        assert_eq!(
            match_gpx_writing_text(37, 212),
            "Writing positions: 37 of 212"
        );
        assert_eq!(match_gpx_stopping_text(), "Stopping…");
        assert_eq!(
            match_gpx_stopping_status_text(),
            "Writing positions: stopping…"
        );
    }

    #[test]
    fn the_zones_label_holds_the_number_of_images() {
        assert_eq!(
            match_gpx_zone_text(1),
            "Time zone for the 1 image without one (empty: this computer's)"
        );
        assert_eq!(
            match_gpx_zone_text(12),
            "Time zone for the 12 images without one (empty: this computer's)"
        );
    }
}
