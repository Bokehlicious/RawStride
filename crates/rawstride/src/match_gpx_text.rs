//! Texts for matching GPX tracks (ADR 0028 L7, task rule 13).

use crate::catalog_text::{missing_skipped_text, offline_skipped_text};
use crate::match_gpx::{ImageList, MatchCounts, NotWritten};

#[derive(Clone, Copy, Debug)]
pub enum MatchGpxWindowText {
    /// The menu item that opens the window.
    MenuItem,
    Title,
    Cancel,
}

pub fn match_gpx_window_text(text: MatchGpxWindowText) -> &'static str {
    match text {
        MatchGpxWindowText::MenuItem => "Match GPX Track…",
        MatchGpxWindowText::Title => "Match GPX Track",
        MatchGpxWindowText::Cancel => "Cancel",
    }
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
        assert_eq!(match_gpx_window_text(Cancel), "Cancel");
        assert_eq!(
            match_gpx_not_opened_text("Out of memory."),
            "Match GPX Track could not be opened: Out of memory."
        );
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
