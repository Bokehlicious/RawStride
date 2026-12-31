//! The end of a capture-time batch (ADR 0020 C5-Q9, C5-Q10, T389): the choice between a status line
//! and the summary window, the window's lines in order with their error mark, and the rows Try
//! Again sends. No egui: `main.rs` draws and sends.

use std::path::{Path, PathBuf};

use rawstride::{
    CaptureLeftOut, NoteLines, already_right_text, capture_changed_text, capture_error_text,
    capture_notice_line_text, capture_report_text, capture_written_count_text, no_time_count_text,
    out_of_range_text, shared_sidecar_text, unsupported_count_text,
};
use rawstride_metadata::{CaptureTimeChange, CaptureTimeReport, DateCreatedChange};

use crate::metadata::{CaptureBatchDone, CaptureOutcome, StatusLine, version_kept_text};

/// What the end of a capture-time batch shows (C5-Q9).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CaptureEnd {
    /// Every image written with nothing to name and none left out: only this status line.
    Changed(String),
    /// The status line's text and the summary window to show.
    Summary {
        message: String,
        summary: CaptureSummary,
    },
}

/// The summary window's content (C5-Q9, C5-Q10).
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CaptureSummary {
    /// The lines in order, the refused and failed images marked as errors.
    pub lines: Vec<StatusLine>,
    /// The images that failed with an error, each with the change and the path it was sent with,
    /// in the rows' order: what Try Again sends.
    pub retry: Vec<(PathBuf, CaptureTimeChange)>,
}

/// The file name of `path`, or the whole path when it has none.
fn shown_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// Whether an outcome counts as written: the file has the new time.
fn written(outcome: &CaptureOutcome) -> bool {
    matches!(
        outcome,
        CaptureOutcome::Answered(
            CaptureTimeReport::Written { .. } | CaptureTimeReport::WrittenAndKept { .. }
        ) | CaptureOutcome::AlreadyShifted { .. }
    )
}

/// Whether a written image has something to name: Date Created left as it was, a notice, or
/// another program's version of its sidecar.
fn has_remark(outcome: &CaptureOutcome) -> bool {
    match outcome {
        CaptureOutcome::Answered(CaptureTimeReport::Written {
            date_created,
            notices,
            ..
        }) => *date_created == DateCreatedChange::Left || !notices.is_empty(),
        CaptureOutcome::Answered(CaptureTimeReport::WrittenAndKept { .. }) => true,
        _ => false,
    }
}

/// Whether any image was left out before the batch was sent.
fn any_left_out(left_out: &CaptureLeftOut) -> bool {
    left_out.no_time > 0
        || left_out.unsupported > 0
        || !left_out.shared_sidecar.is_empty()
        || !left_out.out_of_range.is_empty()
}

/// The lines one image adds to the summary, in order; none for a written image without a remark,
/// an `AlreadyShifted` or an `Unchanged` (counted instead). `note` is the lines of its write's note.
fn image_lines(
    path: &Path,
    change: &CaptureTimeChange,
    outcome: &CaptureOutcome,
    note: Option<&NoteLines>,
) -> Vec<StatusLine> {
    let name = shown_name(path);
    let line = |text: String, error: bool| StatusLine { text, error };
    let of_note = |lines: fn(&NoteLines) -> &[String], error: bool| {
        let lines = note.map_or(&[][..], lines).iter();
        lines.map(move |text| line(text.clone(), error))
    };
    let mut lines: Vec<_> = of_note(|note| &note.unsaved, true).collect();
    lines.extend(match outcome {
        CaptureOutcome::Answered(
            report @ (CaptureTimeReport::NoCaptureTime
            | CaptureTimeReport::Changed { .. }
            | CaptureTimeReport::OutOfRange),
        ) => vec![line(capture_report_text(&name, change, report), true)],
        CaptureOutcome::Failed(error) => vec![line(capture_error_text(&name, error), true)],
        CaptureOutcome::Answered(
            report @ (CaptureTimeReport::Written {
                date_created,
                notices,
                ..
            }
            | CaptureTimeReport::WrittenAndKept {
                date_created,
                notices,
                ..
            }),
        ) => {
            let left = (*date_created == DateCreatedChange::Left)
                .then(|| line(capture_report_text(&name, change, report), false));
            let kept = report
                .kept()
                .map(|kept| line(version_kept_text(path, kept), false));
            kept.into_iter()
                .chain(left)
                .chain(
                    notices
                        .iter()
                        .map(|notice| line(capture_notice_line_text(&name, notice), false)),
                )
                .collect()
        }
        CaptureOutcome::Answered(CaptureTimeReport::Unchanged)
        | CaptureOutcome::AlreadyShifted { .. } => Vec::new(),
    });
    lines.extend(of_note(|note| &note.other, false));
    lines
}

/// The end of a capture-time batch (C5-Q9): the status line alone when every image was written,
/// none has Date Created left, a notice or a line of its write's note, and none was left out (a
/// missing `left_out` counts as none); otherwise the written count in the status line and the
/// summary window.
pub(crate) fn capture_end(done: CaptureBatchDone, left_out: Option<CaptureLeftOut>) -> CaptureEnd {
    let left_out = left_out.unwrap_or(CaptureLeftOut {
        no_time: 0,
        unsupported: 0,
        shared_sidecar: Vec::new(),
        out_of_range: Vec::new(),
    });
    let total = done.total;
    let written_count = done
        .outcomes
        .iter()
        .filter(|(_, _, outcome)| written(outcome))
        .count();
    let all_plain = done
        .outcomes
        .iter()
        .all(|(_, _, outcome)| written(outcome) && !has_remark(outcome))
        && done.notes.is_empty();
    if all_plain && !any_left_out(&left_out) {
        return CaptureEnd::Changed(capture_changed_text(total));
    }
    let message = capture_written_count_text(written_count, total);
    let unchanged = done
        .outcomes
        .iter()
        .filter(|(_, _, outcome)| {
            matches!(
                outcome,
                CaptureOutcome::Answered(CaptureTimeReport::Unchanged)
            )
        })
        .count();
    let plain = |text: String| StatusLine { text, error: false };
    let mut lines = vec![plain(message.clone())];
    lines.extend(
        done.outcomes
            .iter()
            .enumerate()
            .flat_map(|(index, (path, change, outcome))| {
                image_lines(path, change, outcome, done.notes.get(&index))
            }),
    );
    if unchanged > 0 {
        lines.push(plain(already_right_text(unchanged)));
    }
    if left_out.no_time > 0 {
        lines.push(plain(no_time_count_text(left_out.no_time)));
    }
    if left_out.unsupported > 0 {
        lines.push(plain(unsupported_count_text(left_out.unsupported)));
    }
    lines.extend(
        left_out
            .shared_sidecar
            .iter()
            .map(|path| plain(shared_sidecar_text(&shown_name(path)))),
    );
    lines.extend(
        left_out
            .out_of_range
            .iter()
            .map(|path| plain(out_of_range_text(&shown_name(path)))),
    );
    let retry = done
        .outcomes
        .into_iter()
        .filter(|(_, _, outcome)| matches!(outcome, CaptureOutcome::Failed(_)))
        .map(|(path, change, _)| (path, change))
        .collect();
    CaptureEnd::Summary {
        message,
        summary: CaptureSummary { lines, retry },
    }
}

/// Whether the metadata window's "Apply to All Marked" can be used (point 5): what the window
/// allows, and no capture-time batch running (`capture_progress` is its progress), since that
/// batch holds the one batch slot and the click would do nothing.
pub(crate) fn apply_to_marked_enabled(
    allowed: bool,
    capture_progress: Option<(usize, usize)>,
) -> bool {
    allowed && capture_progress.is_none()
}

/// Whether the capture-time summary waits for a delete confirmation (C5-Q9, the owner,
/// 2026-12-01): of the two, the one shown first stays. The summary waits only while there is one,
/// the delete is confirming and its confirmation has been drawn; a confirmation not yet drawn
/// waits for the summary instead, so the two never wait for each other.
pub(crate) fn summary_waits_for_delete(
    summary: bool,
    delete_confirming: bool,
    confirmation_drawn: bool,
) -> bool {
    summary && delete_confirming && confirmation_drawn
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::MetadataCache;
    use crate::metadata::tests::{
        FakeSubmit, capture_change, capture_written_report, queue_capture_answer,
    };
    use rawstride_metadata::WriteError;
    use rawstride_metadata::write_plan::WriteNotice;

    fn path(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join("rawstride-capture-summary")
            .join(name)
    }

    fn written_with(date_created: DateCreatedChange, notices: Vec<WriteNotice>) -> CaptureOutcome {
        CaptureOutcome::Answered(CaptureTimeReport::Written {
            old: "2026:11:29 10:00:00".into(),
            new: "2026:11:29 11:00:00".into(),
            date_created,
            notices,
        })
    }

    fn plain_written() -> CaptureOutcome {
        written_with(DateCreatedChange::Moved, Vec::new())
    }

    fn done(outcomes: Vec<(&str, CaptureOutcome)>) -> CaptureBatchDone {
        CaptureBatchDone {
            total: outcomes.len(),
            outcomes: outcomes
                .into_iter()
                .map(|(name, outcome)| (path(name), capture_change(), outcome))
                .collect(),
            notes: Default::default(),
        }
    }

    fn no_left_out() -> CaptureLeftOut {
        CaptureLeftOut {
            no_time: 0,
            unsupported: 0,
            shared_sidecar: Vec::new(),
            out_of_range: Vec::new(),
        }
    }

    fn summary(end: CaptureEnd) -> (String, CaptureSummary) {
        match end {
            CaptureEnd::Summary { message, summary } => (message, summary),
            CaptureEnd::Changed(text) => panic!("expected a summary, got {text:?}"),
        }
    }

    fn texts(lines: &[StatusLine]) -> Vec<&str> {
        lines.iter().map(|line| line.text.as_str()).collect()
    }

    #[test]
    fn every_image_written_without_a_remark_gives_only_the_status_line() {
        let batch = done(vec![
            ("a.jpg", plain_written()),
            (
                "b.jpg",
                written_with(DateCreatedChange::NotPresent, Vec::new()),
            ),
            (
                "c.jpg",
                CaptureOutcome::AlreadyShifted {
                    found: "2026:11:29 11:00:00".into(),
                },
            ),
        ]);
        assert_eq!(
            capture_end(batch, Some(no_left_out())),
            CaptureEnd::Changed("Capture time changed for 3 images".into())
        );
        assert_eq!(
            capture_end(done(vec![("a.jpg", plain_written())]), None),
            CaptureEnd::Changed("Capture time changed for 1 image".into())
        );
    }

    /// Counted as written and not sent again, with its line before the others of its image.
    #[test]
    fn a_kept_version_is_named_in_the_window() {
        let outcome = CaptureOutcome::Answered(CaptureTimeReport::WrittenAndKept {
            old: "2026:11:29 10:00:00".into(),
            new: "2026:11:29 11:00:00".into(),
            date_created: DateCreatedChange::Left,
            notices: Vec::new(),
            kept: path("a.pwbak-1.xmp"),
        });
        let (message, window) = summary(capture_end(done(vec![("a.ARW", outcome)]), None));
        assert_eq!(message, "1 of 1 image changed");
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 1 image changed",
                "a.ARW: saved, but another program changed the file at the same moment; its \
                 version is kept as a.pwbak-1.xmp",
                "a.ARW: 2026-11-29 10:00:00 → 2026-11-29 11:00:00; Date Created was left as it was",
            ]
        );
        assert_eq!(window.retry, []);
    }

    /// What was not saved stands before the image's other lines, as an error (T730).
    #[test]
    fn a_writes_note_gives_the_window_with_its_lines_at_the_image() {
        let mut batch = done(vec![("a.ARW", plain_written()), ("b.ARW", plain_written())]);
        let note = |unsaved: &[&str]| NoteLines {
            unsaved: unsaved.iter().map(|text| (*text).to_owned()).collect(),
            other: vec!["b.ARW: a detail".into()],
        };
        batch.notes.insert(1, note(&[]));
        let (message, window) = summary(capture_end(batch, None));
        assert_eq!(message, "2 of 2 images changed");
        assert_eq!(
            texts(&window.lines),
            ["2 of 2 images changed", "b.ARW: a detail"]
        );
        assert!(window.lines.iter().all(|line| !line.error));

        let remark = written_with(DateCreatedChange::Left, Vec::new());
        let mut batch = done(vec![("b.ARW", remark), ("c.ARW", plain_written())]);
        batch.notes.insert(0, note(&["b.ARW: left"]));
        let (_, window) = summary(capture_end(batch, None));
        assert_eq!(
            texts(&window.lines),
            [
                "2 of 2 images changed",
                "b.ARW: left",
                "b.ARW: 2026-11-29 10:00:00 → 2026-11-29 11:00:00; Date Created was left as it was",
                "b.ARW: a detail",
            ]
        );
        let errors: Vec<_> = window.lines.iter().map(|line| line.error).collect();
        assert_eq!(errors, [false, true, false, false]);
    }

    #[test]
    fn each_remark_or_kind_of_left_out_image_alone_gives_the_window() {
        let alone = |outcome: CaptureOutcome, left_out: Option<CaptureLeftOut>| {
            summary(capture_end(done(vec![("a.jpg", outcome)]), left_out))
        };

        let (message, window) = alone(written_with(DateCreatedChange::Left, Vec::new()), None);
        assert_eq!(message, "1 of 1 image changed");
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 1 image changed",
                "a.jpg: 2026-11-29 10:00:00 → 2026-11-29 11:00:00; Date Created was left as it was",
            ]
        );

        let (_, window) = alone(
            written_with(
                DateCreatedChange::NotPresent,
                vec![WriteNotice::DigestNotWritten],
            ),
            None,
        );
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 1 image changed",
                "a.jpg: No new IIM checksum was written, because IIM and XMP still differ",
            ]
        );

        for (left_out, expected) in [
            (
                CaptureLeftOut {
                    no_time: 1,
                    ..no_left_out()
                },
                "1 image has no capture time and is left out.",
            ),
            (
                CaptureLeftOut {
                    shared_sidecar: vec![path("d.ARW")],
                    ..no_left_out()
                },
                "d.ARW: left out, another RAW file has the same name and shares its sidecar",
            ),
            (
                CaptureLeftOut {
                    out_of_range: vec![path("e.jpg")],
                    ..no_left_out()
                },
                "e.jpg: left out, the new time would be outside the years 1–9999",
            ),
        ] {
            let (_, window) = alone(plain_written(), Some(left_out));
            assert_eq!(texts(&window.lines), ["1 of 1 image changed", expected]);
        }
    }

    #[test]
    fn of_the_summary_and_a_delete_confirmation_the_one_shown_first_stays() {
        // No summary: nothing waits for the confirmation.
        assert!(!summary_waits_for_delete(false, true, true));
        // A summary with no delete, or a delete not asking, is shown.
        assert!(!summary_waits_for_delete(true, false, false));
        assert!(!summary_waits_for_delete(true, false, true));
        // A confirmation not yet drawn (ready while the summary is shown, or before it was drawn)
        // waits for the summary.
        assert!(!summary_waits_for_delete(true, true, false));
        // A confirmation already drawn stays; the summary waits.
        assert!(summary_waits_for_delete(true, true, true));
    }

    #[test]
    fn a_left_date_created_a_notice_an_unchanged_or_a_left_out_image_gives_the_window() {
        let unchanged = || CaptureOutcome::Answered(CaptureTimeReport::Unchanged);
        let left = done(vec![
            ("a.jpg", written_with(DateCreatedChange::Left, Vec::new())),
            ("b.jpg", unchanged()),
        ]);
        let (message, window) = summary(capture_end(left, None));
        assert_eq!(message, "1 of 2 images changed");
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 2 images changed",
                "a.jpg: 2026-11-29 10:00:00 → 2026-11-29 11:00:00; Date Created was left as it was",
                "1 image was already right",
            ]
        );
        assert!(window.lines.iter().all(|line| !line.error));
        assert!(window.retry.is_empty());

        let notice = done(vec![
            ("a.jpg", unchanged()),
            (
                "b.jpg",
                written_with(
                    DateCreatedChange::Moved,
                    vec![WriteNotice::DigestNotWritten],
                ),
            ),
            ("c.jpg", unchanged()),
        ]);
        let (message, window) = summary(capture_end(notice, None));
        assert_eq!(message, "1 of 3 images changed");
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 3 images changed",
                "b.jpg: No new IIM checksum was written, because IIM and XMP still differ",
                "2 images were already right",
            ]
        );

        let (_, window) = summary(capture_end(
            done(vec![("a.jpg", plain_written()), ("b.jpg", unchanged())]),
            None,
        ));
        assert_eq!(
            texts(&window.lines),
            ["1 of 2 images changed", "1 image was already right"]
        );

        let left_out = CaptureLeftOut {
            no_time: 2,
            unsupported: 1,
            shared_sidecar: vec![path("d.ARW")],
            out_of_range: vec![path("e.jpg")],
        };
        let (message, window) = summary(capture_end(
            done(vec![("a.jpg", plain_written())]),
            Some(left_out),
        ));
        assert_eq!(message, "1 of 1 image changed");
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 1 image changed",
                "2 images have no capture time and are left out.",
                "1 file cannot hold a capture time and is left out.",
                "d.ARW: left out, another RAW file has the same name and shares its sidecar",
                "e.jpg: left out, the new time would be outside the years 1–9999",
            ]
        );
        let (_, window) = summary(capture_end(
            done(vec![("a.jpg", plain_written())]),
            Some(CaptureLeftOut {
                unsupported: 2,
                ..no_left_out()
            }),
        ));
        assert_eq!(
            texts(&window.lines),
            [
                "1 of 1 image changed",
                "2 files cannot hold a capture time and are left out.",
            ]
        );
    }

    #[test]
    fn lines_follow_the_rows_with_refused_and_failed_images_marked_as_errors() {
        let batch = done(vec![
            ("a.jpg", CaptureOutcome::Failed(WriteError::Locked)),
            (
                "b.jpg",
                CaptureOutcome::AlreadyShifted {
                    found: "2026:11:29 11:00:00".into(),
                },
            ),
            (
                "c.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::Changed {
                    found: "2026:11:29 09:00:00".into(),
                }),
            ),
            (
                "d.jpg",
                written_with(
                    DateCreatedChange::Left,
                    vec![WriteNotice::IimConvertedToUtf8],
                ),
            ),
            (
                "e.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::NoCaptureTime),
            ),
            ("f.jpg", plain_written()),
            (
                "g.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::OutOfRange),
            ),
            (
                "h.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::Unchanged),
            ),
        ]);
        let (message, window) = summary(capture_end(batch, None));
        assert_eq!(message, "3 of 8 images changed");
        let lines: Vec<(&str, bool)> = window
            .lines
            .iter()
            .map(|line| (line.text.as_str(), line.error))
            .collect();
        assert_eq!(
            lines,
            [
                ("3 of 8 images changed", false),
                (
                    "a.jpg: not changed, the file is open in another program",
                    true
                ),
                (
                    "c.jpg: not changed, the capture time changed since it was shown (now 2026-11-29 09:00:00); press F5 and try again",
                    true,
                ),
                (
                    "d.jpg: 2026-11-29 10:00:00 → 2026-11-29 11:00:00; Date Created was left as it was",
                    false,
                ),
                ("d.jpg: The IIM texts were rewritten as UTF-8", false),
                (
                    "e.jpg: not changed, the file has no capture time that can be changed",
                    true,
                ),
                (
                    "g.jpg: not changed, the new time would be outside the years 1–9999",
                    true,
                ),
                ("1 image was already right", false),
            ]
        );
    }

    #[test]
    fn a_path_without_a_file_name_is_shown_whole() {
        let batch = CaptureBatchDone {
            total: 1,
            outcomes: vec![(
                PathBuf::from("/"),
                capture_change(),
                CaptureOutcome::Failed(WriteError::ReadOnly),
            )],
            notes: Default::default(),
        };
        let (_, window) = summary(capture_end(batch, None));
        assert_eq!(
            window.lines.get(1).map(|line| line.text.as_str()),
            Some("/: not changed, the file is read-only")
        );
    }

    #[test]
    fn retry_rows_are_exactly_the_failed_images_with_their_own_changes_and_paths() {
        let other_change = CaptureTimeChange {
            expected: "2026:11:29 12:00:00".into(),
            shift_seconds: -60,
            zone_minutes: Some(120),
        };
        let batch = CaptureBatchDone {
            total: 4,
            outcomes: vec![
                (
                    path("a.jpg"),
                    other_change.clone(),
                    CaptureOutcome::Failed(WriteError::ReadOnly),
                ),
                (
                    path("b.jpg"),
                    capture_change(),
                    CaptureOutcome::Answered(CaptureTimeReport::Changed {
                        found: "2026:11:29 09:00:00".into(),
                    }),
                ),
                (
                    path("c.jpg"),
                    capture_change(),
                    CaptureOutcome::Answered(capture_written_report()),
                ),
                (
                    path("d.jpg"),
                    capture_change(),
                    CaptureOutcome::Failed(WriteError::Locked),
                ),
            ],
            notes: Default::default(),
        };
        let (_, window) = summary(capture_end(batch, None));
        assert_eq!(
            window.retry,
            [
                (path("a.jpg"), other_change),
                (path("d.jpg"), capture_change()),
            ]
        );

        let refused_only = done(vec![
            (
                "a.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::NoCaptureTime),
            ),
            (
                "b.jpg",
                CaptureOutcome::Answered(CaptureTimeReport::OutOfRange),
            ),
        ]);
        let (_, window) = summary(capture_end(refused_only, None));
        assert!(window.retry.is_empty());
    }

    #[test]
    fn apply_to_marked_is_greyed_while_a_capture_batch_runs_and_not_otherwise() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(apply_to_marked_enabled(
            true,
            cache.capture_batch_progress()
        ));
        assert!(!apply_to_marked_enabled(
            false,
            cache.capture_batch_progress()
        ));

        assert!(cache.start_capture_batch(vec![(path("a.jpg"), capture_change())], &mut worker));
        assert!(!apply_to_marked_enabled(
            true,
            cache.capture_batch_progress()
        ));

        queue_capture_answer(&mut worker, 0, Ok(capture_written_report()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.capture_batch_progress().is_none());
        assert!(apply_to_marked_enabled(
            true,
            cache.capture_batch_progress()
        ));
    }
}
