use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, Instant};

use rawstride::{
    CaptureTime, EditorText, ImportEvent, NoteLines, OrientationStore, OrientationWriter,
    Preserved, RatingKey, RatingRefused, RatingStore, RatingWriter, UNSUPPORTED_TEXT, WriteReason,
    capture_error_text, capture_report_text, editor_text, followed_path, match_gpx_not_known_text,
    match_gpx_not_reached_text, no_position_count_text, not_complete_count_text, notice_text,
    path_resolution_error_text, same_path_key, status_text, write_reason_text,
};
use rawstride_metadata::FilterValues;
use rawstride_metadata::edit::{Edit, EditReport};
use rawstride_metadata::read::MetadataRead;
use rawstride_metadata::safe_write::{OriginalState, WriteReport};
use rawstride_metadata::template_file::TemplateFile;
use rawstride_metadata::write_plan::WriteNotice;
use rawstride_metadata::{
    CaptureTimeChange, CaptureTimeReport, DeleteError, LeftInRun, MetadataWorker, Moved,
    PositionRead, PositionsCancel, PreparedDelete, Rating, RatingChange, RequestId, SubmitError,
    TimeAndPositionRead, ToTell, WorkerEvent, WriteError, WriteNote, supports_rating,
    supports_sidecar,
};

use crate::camera_data::{CameraAnswer, CameraDataCache};
use crate::focus_point::{CropAnswer, EditorCrops, FocusAnswer, FocusPoints};
use crate::inspector::{INSPECTOR_POLL_INTERVAL, INSPECTOR_READ_DELAY};

pub(crate) trait MetadataSubmit: RatingWriter + OrientationWriter {
    fn read_ratings(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError>;

    /// The values of one image again after its write, answered as `read_ratings` is; an image
    /// whose values cannot be read is a failed read and not one without a rating (T710).
    fn read_rating_again(&mut self, image: PathBuf) -> Result<RequestId, SubmitError>;

    /// All metadata of one image, for the metadata window (T98, T107).
    fn read_metadata(&mut self, image: PathBuf) -> Result<RequestId, SubmitError>;

    /// The camera's focus point of one image (ADR 0027 W9a).
    fn read_focus_point(&mut self, image: PathBuf) -> Result<RequestId, SubmitError>;

    /// The saved editor crop of one image (ADR 0027 W10).
    fn read_editor_crop(&mut self, image: PathBuf) -> Result<RequestId, SubmitError>;

    /// Every tag of one image (ADR 0023 A1).
    fn read_camera_data(&mut self, image: PathBuf) -> Result<RequestId, SubmitError>;

    /// The filter's IPTC values of some images, in one request (ADR 0022 S2, T336).
    fn read_filter_values(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError>;

    fn read_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> Result<(RequestId, PositionsCancel), SubmitError>;

    /// Capture times and positions for the Match GPX Track window (ADR 0028 L7).
    fn read_times_and_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> Result<(RequestId, PositionsCancel), SubmitError>;

    /// The editor's edits of one image (T98, T105).
    fn write_edits(&mut self, image: PathBuf, edits: Vec<Edit>) -> Result<RequestId, SubmitError>;

    fn write_capture_time(
        &mut self,
        image: PathBuf,
        change: CaptureTimeChange,
    ) -> Result<RequestId, SubmitError>;

    /// A template file written to one image, answered as `write_edits` is (ADR 0017 U13-Q8,
    /// U13-Q27; T299, T302).
    fn apply_template(
        &mut self,
        image: PathBuf,
        template: TemplateFile,
    ) -> Result<RequestId, SubmitError>;

    /// A move of `image` and its companion files into `target` (ADR 0017 U9b, T170, T173).
    fn move_image(
        &mut self,
        image: PathBuf,
        target: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError>;

    /// The files of `moved` moved back where they came from (ADR 0017 U9b, T170, T173).
    fn move_back(&mut self, moved: Vec<Moved>) -> Result<RequestId, SubmitError>;

    /// The groups of `images` and whether each can be deleted, for the confirmation (ADR 0018
    /// B2, T186, T188).
    fn prepare_delete(
        &mut self,
        images: Vec<PathBuf>,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError>;

    /// `image` and its companion files sent to the Recycle Bin (ADR 0018 B2, T186, T188).
    fn delete_image(
        &mut self,
        image: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError>;

    fn try_recv(&mut self) -> Result<WorkerEvent, TryRecvError>;
}

impl MetadataSubmit for MetadataWorker {
    fn write_capture_time(
        &mut self,
        image: PathBuf,
        change: CaptureTimeChange,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::write_capture_time(self, image, change)
    }

    fn read_ratings(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_ratings(self, images)
    }

    fn read_rating_again(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_rating_again(self, image)
    }

    fn read_metadata(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_metadata(self, image)
    }

    fn read_focus_point(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_focus_point(self, image)
    }

    fn read_editor_crop(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_editor_crop(self, image)
    }

    fn read_camera_data(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_camera_data(self, image)
    }

    fn read_filter_values(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError> {
        MetadataWorker::read_filter_values(self, images)
    }

    fn read_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> Result<(RequestId, PositionsCancel), SubmitError> {
        MetadataWorker::read_positions(self, images)
    }

    fn read_times_and_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> Result<(RequestId, PositionsCancel), SubmitError> {
        MetadataWorker::read_times_and_positions(self, images)
    }

    fn write_edits(&mut self, image: PathBuf, edits: Vec<Edit>) -> Result<RequestId, SubmitError> {
        MetadataWorker::write_edits(self, image, edits)
    }

    fn apply_template(
        &mut self,
        image: PathBuf,
        template: TemplateFile,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::apply_template(self, image, template)
    }

    fn move_image(
        &mut self,
        image: PathBuf,
        target: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::move_image(self, image, target, image_extensions, suffixes)
    }

    fn move_back(&mut self, moved: Vec<Moved>) -> Result<RequestId, SubmitError> {
        MetadataWorker::move_back(self, moved)
    }

    fn prepare_delete(
        &mut self,
        images: Vec<PathBuf>,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::prepare_delete(self, images, image_extensions, suffixes)
    }

    fn delete_image(
        &mut self,
        image: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::delete_image(self, image, image_extensions, suffixes)
    }

    fn try_recv(&mut self) -> Result<WorkerEvent, TryRecvError> {
        MetadataWorker::try_recv(self)
    }
}

#[derive(Clone, Debug)]
enum LoadState {
    Loading,
    Ready,
    Unsupported,
    Error(String),
}

#[derive(Clone, Debug)]
struct ImageMetadata {
    state: LoadState,
}

/// The metadata of the one image of the metadata window (ADR 0007 §5.1, D16, T107). It is asked
/// for at once when the window opens or moves to another image (ADR 0017 §2.3.1, T112), never
/// while moving between images behind a closed window. At most one
/// `read_metadata` is in flight; its result is kept only if it is for the window's image.
#[derive(Default)]
struct WindowRead {
    /// The window's image (absolute, supported), while the window is open.
    image: Option<PathBuf>,
    /// A result for `image` not yet taken by the window.
    result: Option<Result<MetadataRead, String>>,
    /// `image` must be read (again): the window opened, or RawStride wrote to it.
    needs_read: bool,
    /// The one read in flight, for whichever image it was asked for.
    in_flight: Option<RequestId>,
}

impl WindowRead {
    fn is_image(&self, path: &Path) -> bool {
        self.image.as_deref() == Some(path)
    }
}

/// What the inspector's Metadata section shows for its image (ADR 0017 §2.1, T110).
#[derive(Debug, PartialEq)]
pub(crate) enum InspectorState<'a> {
    /// The file kind has no metadata support.
    Unsupported,
    /// No result yet: the read waits for `INSPECTOR_READ_DELAY`, is in flight or not yet sent.
    Loading,
    Error(&'a str),
    Ready(&'a MetadataRead),
}

/// The metadata of the inspector's one image (ADR 0017 §2.1, T110), read with the rules of T103:
/// only while the Metadata section is shown, after the image has been the current one for
/// `INSPECTOR_READ_DELAY`, at most one `read_metadata` in flight, its result kept only if it is
/// for the inspector's image. It is apart from the metadata window's read (T107).
#[derive(Default)]
struct InspectorRead {
    /// The inspector's image (absolute, supported) and when it became the current one.
    image: Option<(PathBuf, Instant)>,
    /// The result for `image`, once one has come back.
    result: Option<Result<MetadataRead, String>>,
    /// `image` must be read (again): it is new, or RawStride wrote to it.
    needs_read: bool,
    /// The one read in flight, for whichever image it was asked for.
    in_flight: Option<RequestId>,
    /// `result` changed since the last `inspector_request` (it came back, or the worker
    /// stopped): the section was drawn before the results were taken in that frame, so one more
    /// frame is asked for at once (found with the Histogram section, T144).
    arrived: bool,
}

impl InspectorRead {
    fn is_image(&self, path: &Path) -> bool {
        self.image.as_ref().is_some_and(|(image, _)| image == path)
    }

    /// Empties the inspector's metadata. A read in flight stays in flight, so a second one is not
    /// sent before it is back; its result is then dropped.
    fn clear(&mut self) {
        *self = Self {
            in_flight: self.in_flight,
            ..Self::default()
        };
    }
}

/// What the editor window learns about its write (ADR 0007 I10l, D12, T105).
#[derive(Debug, PartialEq)]
#[allow(clippy::large_enum_variant)] // The editor takes ownership of the reloaded metadata by value.
pub(crate) enum EditorEvent {
    /// The write of `path` succeeded; a new read of it is asked for.
    Saved {
        path: PathBuf,
        notices: Vec<WriteNotice>,
        /// The file that keeps another program's version of the sidecar, if one was kept.
        kept: Option<PathBuf>,
        /// The lines of the write's note, without the image's name (T730).
        note: NoteLines,
        /// Something was left and nothing else was there to write: the file is as it was.
        is_nothing_saved: bool,
    },
    /// The write of `path` failed; `message` is the text the window shows.
    Failed { path: PathBuf, message: String },
    /// The new read of `path` after a write that succeeded, or after a batch.
    Reloaded {
        path: PathBuf,
        result: Result<MetadataRead, String>,
    },
    /// Every write of "Apply to All Marked" has answered (U12c-Q6, T126); a new read of the
    /// window's image is asked for.
    BatchDone(BatchSummary),
}

/// What a batch of "Apply to All Marked" gave (ADR 0017 §2.3.1, U12c-Q6, T126).
#[derive(Debug, PartialEq)]
pub(crate) struct BatchSummary {
    /// How many images were written; not one where something was left and nothing written, nor, in
    /// a position batch, one whose position was left.
    pub written: usize,
    /// How many images the batch had.
    pub total: usize,
    /// The failed files, each with its reason ("Could not save metadata for <file>: …").
    pub failed: Vec<String>,
    /// Every write notice of the other images, one line each ("Unresolved conflict kept: …",
    /// "Truncated in IIM: …" and so on; ADR 0017 U12d-Q10), in the order the answers and their
    /// notices came. Before an image's notices, the window's own among them, stands its line about
    /// another program's version that was kept (ADR 0032 Q-E32); not in a position batch, whose
    /// lines go to Tasks' error list, where that line is already.
    pub kept: Vec<String>,
    /// The notices of the window's own image, shown as after its own write; empty for a template
    /// batch, which has no window image and lists every image's notices in `kept` (T302).
    pub notices: Vec<WriteNotice>,
    /// The lines of every image's note (T730), the window's own among them; none in a position
    /// batch, as with `kept`.
    pub note: NoteLines,
    /// The last line, when something was left on more than one image; none in a position batch.
    pub left_count: Option<String>,
}

/// A line of the metadata window's status and whether it is drawn in the error colour (T290).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusLine {
    pub text: String,
    pub error: bool,
}

impl BatchSummary {
    /// The lines the window shows: the written count, the failed files, what was not saved, every
    /// notice of the other images, what else the notes say, the window's image's notices, and how
    /// many images were not saved completely. The window draws `status_lines`; the tests
    /// still use this one.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn lines(&self) -> Vec<String> {
        self.status_lines()
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    /// The lines of `lines` in the same order, each failed file marked as an error (T290), and what
    /// was not saved too.
    pub fn status_lines(&self) -> Vec<StatusLine> {
        let line = |text: String, error: bool| StatusLine { text, error };
        let written = editor_text(&EditorText::BatchWritten {
            written: self.written,
            total: self.total,
        });
        std::iter::once(line(written, false))
            .chain(self.failed.iter().map(|text| line(text.clone(), true)))
            .chain(
                self.note
                    .unsaved
                    .iter()
                    .map(|text| line(text.clone(), true)),
            )
            .chain(self.kept.iter().map(|text| line(text.clone(), false)))
            .chain(self.note.other.iter().map(|text| line(text.clone(), false)))
            .chain(
                self.notices
                    .iter()
                    .map(|notice| line(notice_text(notice), false)),
            )
            .chain(self.left_count.iter().map(|text| line(text.clone(), true)))
            .collect()
    }
}

/// What one write of a batch sends (T302): the editor's edits of "Apply to All Marked", or the
/// template file of a template batch, shared by every image of the batch and cloned only into the
/// request when it is sent.
enum BatchWrite {
    Edits(Vec<Edit>),
    Template(Arc<TemplateFile>),
}

/// What started a batch (T302, T593): "Apply to All Marked" in the metadata window, a template
/// file, or Set Position for Marked on the map (ADR 0028 L5-Q9). A template batch and a position
/// batch have no window image and each gives its own summary to the main window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BatchKind {
    Apply,
    Template,
    Position,
}

/// A batch of "Apply to All Marked" (ADR 0007 §9.5, U12c-Q5, T126), of a template file (ADR 0017
/// U13-Q8, U13-Q27, T302) or of a position set on the map (ADR 0028 L5-Q9, T593): each image its
/// own `write_edits` or `apply_template`, sent as the worker's queue takes them; one failure stops
/// nothing else.
struct EditorBatch {
    kind: BatchKind,
    /// The window's image, read again when every write has answered; `None` for a template or a
    /// position batch, which belongs to no metadata window and gives its summary to the main
    /// window.
    window_image: Option<PathBuf>,
    /// How many images the batch has.
    total: usize,
    /// The writes not yet sent, in order.
    queue: VecDeque<(PathBuf, BatchWrite)>,
    /// The writes sent and not yet answered.
    in_flight: Vec<(RequestId, PathBuf)>,
    written: usize,
    failed: Vec<String>,
    kept: Vec<String>,
    notices: Vec<WriteNotice>,
    note: NoteLines,
    /// How many images something was left on.
    left: usize,
}

impl EditorBatch {
    /// How many writes have answered (a write that could not be sent counts as answered).
    fn answered(&self) -> usize {
        self.total
            .saturating_sub(self.queue.len() + self.in_flight.len())
    }

    /// The files of the writes not yet answered, the sent ones first.
    fn pending_paths(&self) -> impl Iterator<Item = &PathBuf> {
        self.in_flight
            .iter()
            .map(|(_, path)| path)
            .chain(self.queue.iter().map(|(path, _)| path))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum CaptureOutcome {
    Answered(CaptureTimeReport),
    AlreadyShifted { found: String },
    Failed(WriteError),
}

impl CaptureOutcome {
    fn exit_failure(&self, path: &Path, change: &CaptureTimeChange) -> Option<String> {
        match self {
            Self::Answered(
                CaptureTimeReport::Written { .. }
                | CaptureTimeReport::WrittenAndKept { .. }
                | CaptureTimeReport::Unchanged,
            )
            | Self::AlreadyShifted { .. } => None,
            Self::Answered(report) => Some(capture_report_text(&file_name(path), change, report)),
            Self::Failed(error) => Some(capture_error_text(&file_name(path), error)),
        }
    }
}

pub(crate) struct CaptureBatchDone {
    pub total: usize,
    pub outcomes: Vec<(PathBuf, CaptureTimeChange, CaptureOutcome)>,
    /// The lines of the writes' notes (T730) by the index of their outcome, for those with any.
    pub notes: BTreeMap<usize, NoteLines>,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CaptureAnswer {
    pub path: PathBuf,
    pub new: Option<String>,
}

struct CaptureRow {
    path: PathBuf,
    change: CaptureTimeChange,
    outcome: Option<CaptureOutcome>,
    note: NoteLines,
}

/// How many of a capture-time batch's writes and the sent capture rereads may be unanswered
/// together before the batch sends its next row: four at work in the worker's processes and two
/// ready, below the worker's queue of 8 requests. So the batch leaves at least two places in the
/// queue for the window's reads, the ratings, the rotations and a save, also while a read holds the
/// writes back and they all lie in the queue.
const CAPTURE_IN_FLIGHT_LIMIT: usize = 6;

struct CaptureBatch {
    // Keep the original order even if the worker answers out of order.
    rows: Vec<CaptureRow>,
    next_to_send: usize,
    pending_counts: HashMap<PathBuf, usize>,
    in_flight: HashMap<RequestId, usize>,
}

impl CaptureBatch {
    fn complete_pending(&mut self, path: &Path) {
        if let Some(count) = self.pending_counts.get_mut(path) {
            *count -= 1;
            if *count == 0 {
                self.pending_counts.remove(path);
            }
        }
    }
}

/// Where a failed write of a matched position left the image's file (ADR 0028 L7-Q10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FileAfterFailure {
    /// Certainly unchanged.
    Unchanged,
    /// Written, but the final check failed; the earlier version is kept as a backup.
    Replaced,
    /// The original is under its backup's name, which the error holds.
    AtBackup,
    /// Sent, but no answer of its own came: the file may have been changed.
    NotKnown,
}

impl From<&WriteError> for FileAfterFailure {
    fn from(error: &WriteError) -> Self {
        match error {
            WriteError::NotSafe { original, .. } => match original {
                OriginalState::Intact => Self::Unchanged,
                OriginalState::AtBackup(_) => Self::AtBackup,
                OriginalState::Replaced => Self::Replaced,
            },
            WriteError::Lost(_) => Self::NotKnown,
            WriteError::ReadOnly
            | WriteError::Locked
            | WriteError::NotWritten(_)
            | WriteError::NoJournal
            | WriteError::ExifToolTooOld
            | WriteError::CaptureTimeChanged
            | WriteError::ChangedMeanwhile
            | WriteError::RemovedMeanwhile
            | WriteError::Other(_) => Self::Unchanged,
        }
    }
}

/// The answer for one image of a run that writes matched positions (ADR 0028 L7).
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MatchedOutcome {
    Written {
        notices: Vec<WriteNotice>,
        /// The file that keeps another program's version of the sidecar, if one was kept.
        kept: Option<PathBuf>,
        /// The lines of the write's note (T730).
        note: NoteLines,
    },
    /// The write left the position as it was, since something in the sidecar was in its way (T730).
    PositionLeft {
        notices: Vec<WriteNotice>,
        kept: Option<PathBuf>,
        /// The reason among them.
        note: NoteLines,
    },
    /// The write changed nothing (`WriteReport::Unchanged`).
    LeftAsItWas,
    /// Not sent: its position was changed in the metadata window before its turn.
    ChangedInWindow,
    Failed {
        error: WriteError,
        file: FileAfterFailure,
    },
    /// Not sent: the run was stopped before its turn.
    NotReached,
}

impl MatchedOutcome {
    /// `note` is the lines of the write's note.
    fn of(result: Result<EditReport, WriteError>, is_position_left: bool, note: NoteLines) -> Self {
        match result {
            Ok(EditReport { report, notices }) if is_position_left => Self::PositionLeft {
                kept: report.kept().map(Path::to_path_buf),
                notices,
                note,
            },
            Ok(EditReport { report, notices }) => match report {
                WriteReport::Written { .. } => Self::Written {
                    notices,
                    kept: None,
                    note,
                },
                WriteReport::WrittenAndKept { kept, .. } => Self::Written {
                    notices,
                    kept: Some(kept),
                    note,
                },
                WriteReport::Unchanged => Self::LeftAsItWas,
            },
            Err(error) => Self::Failed {
                file: FileAfterFailure::from(&error),
                error,
            },
        }
    }
}

/// Every image of a run that has ended, once and in the order given.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MatchedRunDone {
    pub outcomes: Vec<(PathBuf, MatchedOutcome)>,
}

impl MatchedRunDone {
    /// The lines for Tasks' error list. The failures come after the notices: the list shows the
    /// last line first, and when it is full it drops the first ones. Another program's kept version
    /// is not among them: it went there when its write answered ([`MetadataCache::take_kept_versions`]).
    /// Nor are the lines of a write's note ([`MetadataCache::take_note_lines`]).
    pub fn error_lines(&self) -> Vec<String> {
        let (mut lines, mut failures) = (Vec::new(), Vec::new());
        for (path, outcome) in &self.outcomes {
            match outcome {
                MatchedOutcome::Written { notices, .. }
                | MatchedOutcome::PositionLeft { notices, .. } => {
                    let notices = notices.iter();
                    lines.extend(notices.map(|notice| file_notice_text(path, notice)));
                }
                MatchedOutcome::Failed { error, file } => {
                    failures.push(matched_failure_text(path, error, *file));
                }
                MatchedOutcome::LeftAsItWas
                | MatchedOutcome::ChangedInWindow
                | MatchedOutcome::NotReached => {}
            }
        }
        lines.append(&mut failures);
        lines
    }
}

/// The last line about a matched run that left the position on more than one image. The images that
/// were left out or not reached have lines of their own.
pub(crate) fn matched_left_count(outcomes: &[(PathBuf, MatchedOutcome)]) -> Option<String> {
    let mut run = LeftInRun::default();
    for (_, outcome) in outcomes {
        match outcome {
            MatchedOutcome::PositionLeft { .. } => run.left += 1,
            MatchedOutcome::Failed { .. } => run.failed += 1,
            MatchedOutcome::Written { .. } | MatchedOutcome::LeftAsItWas => {}
            MatchedOutcome::ChangedInWindow | MatchedOutcome::NotReached => continue,
        }
        run.total += 1;
    }
    let (without, total) = run.to_tell()?;
    Some(no_position_count_text(without, total))
}

/// How far the run that writes matched positions has come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct MatchedProgress {
    /// The images that have their outcome, those left out or not reached among them.
    pub answered: usize,
    pub total: usize,
    /// Stop was asked for; the writes already sent are still waited for.
    pub stopping: bool,
}

struct MatchedRow {
    path: PathBuf,
    edit: Edit,
    outcome: Option<MatchedOutcome>,
}

/// The run that writes the positions matched to a track (ADR 0028 L7), in a slot of its own beside
/// the capture batch: in the editor's batch slot `save_edits` would drop the metadata window's
/// save.
struct MatchedRun {
    /// In the order given, whatever order the answers come in.
    rows: Vec<MatchedRow>,
    /// The row of each path, by `same_path_key`: the path it was given with, also when an image
    /// that has its outcome has followed its folder since (`matched_folder_moved`).
    by_key: HashMap<Vec<String>, usize>,
    /// The first row whose turn has not come; no row from here on has been sent.
    next_to_send: usize,
    in_flight: HashMap<RequestId, usize>,
    /// The rows that have an outcome.
    answered: usize,
    stopping: bool,
}

impl MatchedRun {
    /// The only place an outcome is given, so that each image gets one.
    fn answer(&mut self, index: usize, outcome: MatchedOutcome) {
        if let Some(row) = self.rows.get_mut(index)
            && row.outcome.is_none()
        {
            row.outcome = Some(outcome);
            self.answered += 1;
        }
    }

    /// Gives `outcome` to every row not sent, and sends no more.
    fn end_unsent(&mut self, outcome: impl Fn() -> MatchedOutcome) {
        for index in self.next_to_send..self.rows.len() {
            self.answer(index, outcome());
        }
        self.next_to_send = self.rows.len();
    }

    fn unanswered(&self) -> impl Iterator<Item = &PathBuf> {
        self.rows
            .iter()
            .filter(|row| row.outcome.is_none())
            .map(|row| &row.path)
    }

    fn is_pending(&self, path: &Path) -> bool {
        self.by_key
            .get(&same_path_key(path))
            .and_then(|&index| self.rows.get(index))
            .is_some_and(|row| row.outcome.is_none())
    }
}

/// The editor's write and the read after it (T105). One write at a time: the window is read-only
/// while it runs.
#[derive(Default)]
struct EditorSave {
    /// The write in flight.
    writing: Option<(RequestId, PathBuf)>,
    /// The image to read again after a write, while the read waits to be sent (queue full).
    reload: Option<PathBuf>,
    /// The read in flight after a write.
    reading: Option<(RequestId, PathBuf)>,
    /// The batch of "Apply to All Marked" (T126) or of a template file (T302) while it runs; one
    /// at a time, never at the same time as `writing`.
    batch: Option<EditorBatch>,
    /// What happened since the window last asked.
    events: Vec<EditorEvent>,
    /// The summary of the last template batch, until the main window takes it (T302).
    template_done: Option<BatchSummary>,
    /// The summary of the last position batch, until the main window takes it (T593).
    position_done: Option<BatchSummary>,
}

/// The kind of write whose failure came last (T237).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FailedWrite {
    Rating,
    Rotation,
}

pub(crate) struct PositionsRead {
    id: RequestId,
    cancel: PositionsCancel,
    pub images: Vec<PathBuf>,
    pub results: Vec<PositionRead>,
    pub done: usize,
    pub total: usize,
    pub finished: bool,
}

/// The read of the Match GPX Track window (ADR 0028 L7), apart from `PositionsRead`, which other
/// commands use.
struct TimesRead {
    /// Still to be sent; empty once it is.
    images: Vec<PathBuf>,
    sent: Option<(RequestId, PositionsCancel)>,
    /// What came since it was last taken.
    results: Vec<TimeAndPositionRead>,
    /// No more comes: it is done, or the worker has stopped.
    ended: bool,
}

#[derive(Default)]
pub(crate) struct MetadataCache {
    filter_read: Option<(RequestId, Vec<PathBuf>)>,
    filter_answers: Vec<(PathBuf, Result<FilterValues, String>)>,
    positions_read: Option<PositionsRead>,
    times_read: Option<TimesRead>,
    images: HashMap<PathBuf, ImageMetadata>,
    load_request: Option<RequestId>,
    pending_read: Option<Vec<PathBuf>>,
    /// The reads of only the files added after a listing (`add_files`, ADR 0026 §2 points 3 and
    /// 4, T250), by request id, each with its paths. Kept apart from `load_request`, so
    /// `ratings_ready` does not wait for them; forgotten by `begin`.
    added_reads: HashMap<RequestId, Vec<PathBuf>>,
    /// The paths of `add_files` whose read waits for room in the worker's queue, sent from
    /// `poll` in one request (as `pending_read` for the folder's read).
    pending_added: Vec<PathBuf>,
    /// Preserved file names by absolute path. A path outside the map is unread (ADR 0029 §2.3.2, T418).
    preserved: HashMap<PathBuf, Preserved>,
    /// The paths of each subfolder export read in flight (ADR 0029 §2.3.2, T418).
    export_reads: HashMap<RequestId, Vec<PathBuf>>,
    /// The export paths waiting for room in the worker's queue (ADR 0029 §2.3.2, T418).
    pending_exports: Vec<PathBuf>,
    /// Whether a preserved entry was added, removed or changed since it was last queried
    /// with `take_preserved_changed` (ADR 0029 §2.3.2, T418).
    preserved_changed: bool,
    /// The failures of an `add_files` read that could not be sent, given by the next `poll`.
    added_failures: Vec<String>,
    /// Why the last folder read failed (ADR 0014 Q7); cleared by the next `begin_load`.
    read_error: Option<String>,
    ratings: RatingStore,
    /// The turns of the images (ADR 0024 §2.4, §2.5; T232, T236, T237): the XMP orientations
    /// read with the ratings, the turns of Rotate Left and Rotate Right shown at once, and their
    /// ordered write queue, kept apart from the ratings' queue. Kept per path like the ratings,
    /// dropped by `prune`. Its changes are taken with `take_orientation_changes`.
    orientations: OrientationStore,
    /// The most recent XMP capture times by absolute image path (ADR 0020 C2), kept across loads
    /// until a reload, a new answer or pruning.
    capture_times: HashMap<PathBuf, String>,
    /// Completed XMP capture reads since `take_capture_reads`, including `None` when no time was
    /// available (ADR 0020 C2).
    capture_reads: Vec<(PathBuf, Option<String>)>,
    capture_batch: Option<CaptureBatch>,
    capture_batch_done: Option<CaptureBatchDone>,
    capture_answers: Vec<CaptureAnswer>,
    matched_run: Option<MatchedRun>,
    /// The last matched run, until it is taken; no other starts before that.
    matched_run_done: Option<MatchedRunDone>,
    /// The images to read again after a write: one that changed no capture time, met another
    /// program or left the file in doubt (ADR 0020 C5, ADR 0032 Q-E25).
    pending_capture_rereads: WaitingRereads,
    capture_rereads: HashMap<RequestId, (PathBuf, RereadReason)>,
    /// The program is closing: no image is read again (T710).
    closing: bool,
    /// A line for each write that kept another program's version of a sidecar, until taken.
    kept_versions: Vec<String>,
    /// The lines of the writes' notes (T730), with the images' names, until taken.
    note_lines: NoteLines,
    /// The last lines of the runs that left something on more than one image, until taken.
    left_counts: Vec<String>,
    /// Which store's write failed last, so `failure_text` names the right kind (T237).
    last_failure: Option<FailedWrite>,
    window: WindowRead,
    inspector: InspectorRead,
    focus_points: FocusPoints,
    editor_crops: EditorCrops,
    camera_data: CameraDataCache,
    editor: EditorSave,
    /// The answers of RawStride's metadata writes since the inspector's Histogram last asked, in
    /// the order they came (U7c-Q7, T145).
    written: Vec<WriteAnswer>,
    /// The answers of the moves and the moves back since `main.rs` last took them, in the order
    /// they came (ADR 0017 U9b, T173).
    moves: Vec<MoveAnswer>,
    #[cfg(windows)]
    folder_answer: Option<Result<PathBuf, rawstride_metadata::folder::Refusal>>,
    /// The answer of a folder change's undo (ADR 0035 §2.7, T639), taken by
    /// `take_folder_undo_answer`.
    #[cfg(windows)]
    folder_undo_answer: Option<Result<PathBuf, rawstride_metadata::folder::Refusal>>,
    /// The answer of a folder's delete (ADR 0035 §2.10, T649), taken by
    /// `take_folder_delete_answer`.
    #[cfg(windows)]
    folder_delete_answer: Option<FolderDeleteAnswer>,
    #[cfg(windows)]
    folder_worker_stopped: bool,
    /// The answers of the delete requests since `main.rs` last took them, in the order they came
    /// (ADR 0018 B3, T188).
    deletes: Vec<DeleteAnswer>,
}

/// Only a written time changed the file; the other answers of a capture-time write wrote nothing.
fn capture_time_changed(result: &Result<CaptureTimeReport, WriteError>) -> bool {
    matches!(
        result,
        Ok(CaptureTimeReport::Written { .. } | CaptureTimeReport::WrittenAndKept { .. })
    )
}

/// Why an image is read again after a write.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RereadReason {
    /// A capture-time write without a new time asked: a failed read clears the capture time.
    clears_time: bool,
    /// The write did not succeed, so the catalog's index has not been told of it.
    after_failure: bool,
}

/// The images waiting to be read again, in order, each once.
#[derive(Debug, Default)]
struct WaitingRereads {
    order: VecDeque<PathBuf>,
    reasons: HashMap<PathBuf, RereadReason>,
}

impl WaitingRereads {
    /// Queues `path` last. One that waits already keeps its place and gets the new reasons too.
    fn push(&mut self, path: &Path, reason: RereadReason) {
        if let Some(waiting) = self.reasons.get_mut(path) {
            waiting.clears_time |= reason.clears_time;
            waiting.after_failure |= reason.after_failure;
            return;
        }
        self.reasons.insert(path.to_owned(), reason);
        self.order.push_back(path.to_owned());
    }

    fn front(&self) -> Option<&PathBuf> {
        self.order.front()
    }

    fn pop_front(&mut self) -> Option<(PathBuf, RereadReason)> {
        let path = self.order.pop_front()?;
        let reason = self.reasons.remove(&path).unwrap_or_default();
        Some((path, reason))
    }

    fn contains(&self, path: &Path) -> bool {
        self.reasons.contains_key(path)
    }

    fn is_empty(&self) -> bool {
        self.order.is_empty()
    }

    fn retain(&mut self, keep: impl Fn(&Path) -> bool) {
        self.order.retain(|path| keep(path));
        self.reasons.retain(|path, _| keep(path));
    }
}

/// One answer of the metadata worker's delete requests (ADR 0018 B2, T186, T188), with the fields
/// of its event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum DeleteAnswer {
    /// The answer to `MetadataSubmit::prepare_delete`: one entry per image, in the order sent.
    Prepared {
        id: RequestId,
        images: Vec<PreparedDelete>,
    },
    /// The answer to `MetadataSubmit::delete_image`: the files sent to the Recycle Bin, or why
    /// the delete failed.
    Deleted {
        id: RequestId,
        image: PathBuf,
        result: Result<Vec<PathBuf>, DeleteError>,
    },
}

/// The worker's answer to the delete of a folder (ADR 0035 §2.10, T649).
#[cfg(windows)]
pub(crate) type FolderDeleteAnswer =
    Result<rawstride_metadata::folder_delete::Outcome, rawstride_metadata::folder_delete::Refused>;

/// One answer of the metadata worker's move or move back (ADR 0017 U9b, T170, T173), with the
/// fields of its event.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum MoveAnswer {
    /// The answer to `MetadataSubmit::move_image`: the files moved, or why the move failed.
    Moved {
        id: RequestId,
        image: PathBuf,
        result: Result<Vec<Moved>, String>,
    },
    /// The answer to `MetadataSubmit::move_back`, with `moved` as it was sent.
    MovedBack {
        id: RequestId,
        moved: Vec<Moved>,
        result: Result<(), String>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum WrittenValue {
    /// What the write changed, with the values that were written.
    Rating(RatingChange),
    Turn(u16),
    /// A successful write of the position batch's own edits (ADR 0028 L5-Q9, T593), not a
    /// rating's or a turn's write of the same file. Also a position that a matched run wrote
    /// (L7), never one it left as it was. Neither has it when the write left the position (T730).
    Position,
    /// Not a write's answer: the values in the file, read again after a write (T710), in their
    /// place among the writes' answers. The capture time is in the cache.
    ReadAgain {
        rating: Rating,
        /// The turn in the sidecar, `None` inside when it has none; `None` for a file that keeps
        /// its turn in itself, which the read does not give.
        turn: Option<Option<u16>>,
        /// The write before it did not succeed, so the catalog's index is to be told now.
        after_failure: bool,
    },
}

/// One answer of RawStride's metadata write: its file, whether it succeeded (U7c-Q7, T145),
/// and the value of a successful rating, label or turn write (T539).
/// A capture-time write succeeded only when it wrote the time (`CaptureTimeReport::Written`); its
/// other answers wrote nothing and count as not succeeded.
/// `WrittenValue::ReadAgain` is a read after a write, not a write, and always has succeeded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct WriteAnswer {
    pub path: PathBuf,
    pub succeeded: bool,
    pub value: Option<WrittenValue>,
}

impl MetadataCache {
    /// Sends one filter read; refused with `QueueFull` while another is in flight (ADR 0022 S2).
    pub(crate) fn request_filter_values(
        &mut self,
        worker: &mut impl MetadataSubmit,
        images: Vec<PathBuf>,
    ) -> Result<(), SubmitError> {
        if self.filter_read_in_flight() {
            return Err(SubmitError::QueueFull);
        }
        let id = worker.read_filter_values(images.clone())?;
        self.filter_read = Some((id, images));
        Ok(())
    }

    /// Whether a filter read has been sent and its answer has not come back.
    pub(crate) fn filter_read_in_flight(&self) -> bool {
        self.filter_read.is_some()
    }

    /// The entries of the filter read's answer (or its failure when the worker stopped).
    pub(crate) fn take_filter_answers(&mut self) -> Vec<(PathBuf, Result<FilterValues, String>)> {
        std::mem::take(&mut self.filter_answers)
    }

    /// Starts one position read; refused with `QueueFull` while another is in flight.
    pub(crate) fn request_positions(
        &mut self,
        worker: &mut impl MetadataSubmit,
        images: Vec<PathBuf>,
    ) -> Result<(), SubmitError> {
        if self
            .positions_read
            .as_ref()
            .is_some_and(|read| !read.finished)
        {
            return Err(SubmitError::QueueFull);
        }
        let (id, cancel) = worker.read_positions(images.clone())?;
        self.positions_read = Some(PositionsRead {
            id,
            cancel,
            total: images.len(),
            images,
            results: Vec::new(),
            done: 0,
            finished: false,
        });
        Ok(())
    }

    pub(crate) fn positions_read(&self) -> Option<&PositionsRead> {
        self.positions_read.as_ref()
    }

    pub(crate) fn cancel_positions(&mut self) {
        if let Some(read) = self.positions_read.take() {
            read.cancel.cancel();
        }
    }

    pub(crate) fn take_positions(&mut self) -> Option<Vec<PositionRead>> {
        self.positions_read.as_ref().filter(|read| read.finished)?;
        self.positions_read.take().map(|read| read.results)
    }

    /// Starts the read of the Match GPX Track window in place of an earlier one. `poll` sends it,
    /// and tries again while the worker's queue is full.
    pub(crate) fn start_times_read(&mut self, images: Vec<PathBuf>) {
        self.stop_times_read();
        self.times_read = Some(TimesRead {
            ended: images.is_empty(),
            images,
            sent: None,
            results: Vec::new(),
        });
    }

    /// Stops the read and forgets it: an answer that comes after is thrown away.
    pub(crate) fn stop_times_read(&mut self) {
        if let Some((_, cancel)) = self.times_read.take().and_then(|read| read.sent) {
            cancel.cancel();
        }
    }

    /// What has come since the last call, and whether that was all.
    pub(crate) fn take_times_read(&mut self) -> (Vec<TimeAndPositionRead>, bool) {
        match &mut self.times_read {
            Some(read) => (std::mem::take(&mut read.results), read.ended),
            None => (Vec::new(), true),
        }
    }

    fn times_read_of(&mut self, id: RequestId) -> Option<&mut TimesRead> {
        let sent = |read: &&mut TimesRead| read.sent.as_ref().is_some_and(|(sent, _)| *sent == id);
        self.times_read.as_mut().filter(sent)
    }

    fn send_times_read(&mut self, worker: &mut impl MetadataSubmit) {
        let Some(read) = &mut self.times_read else {
            return;
        };
        if read.ended || read.sent.is_some() {
            return;
        }
        match worker.read_times_and_positions(read.images.clone()) {
            Ok(sent) => {
                read.sent = Some(sent);
                read.images = Vec::new();
            }
            Err(SubmitError::QueueFull) => {}
            Err(SubmitError::Stopped) => read.ended = true,
        }
    }

    /// Keys metadata by absolute path so it matches the paths sent to the view core.
    pub fn begin_load(
        &mut self,
        files: Vec<PathBuf>,
        worker: &mut impl MetadataSubmit,
    ) -> Result<Vec<PathBuf>, String> {
        self.begin(files, worker, false, std::env::current_dir())
    }

    /// As [`Self::begin_load`], for "Reload Folder" (ADR 0026 §3.1): the inspector's metadata is
    /// always emptied, also when the same folder is loaded again, so a file changed by another
    /// program is read anew. A read in flight stays in flight, as `InspectorRead::clear` says.
    pub fn begin_reload(
        &mut self,
        files: Vec<PathBuf>,
        worker: &mut impl MetadataSubmit,
    ) -> Result<Vec<PathBuf>, String> {
        self.begin(files, worker, true, std::env::current_dir())
    }

    /// The body of `begin_load` and `begin_reload`; `reload` empties the inspector's metadata
    /// whatever the folder and forgets the embedded orientations of the files without a pending
    /// turn (ADR 0026 §3.1, T250), so the next turn of a file turned by another program asks for
    /// its value again.
    fn begin(
        &mut self,
        files: Vec<PathBuf>,
        worker: &mut impl MetadataSubmit,
        reload: bool,
        cwd: std::io::Result<PathBuf>,
    ) -> Result<Vec<PathBuf>, String> {
        let (files, _) = self.absolute_files(files, cwd)?;
        let supported = self.prepare_load(&files, reload);
        if !supported.is_empty() {
            match worker.read_ratings(supported.clone()) {
                Ok(id) => self.load_request = Some(id),
                Err(SubmitError::QueueFull) => self.pending_read = Some(supported),
                Err(error) => self.fail_read(&submit_error(error)),
            }
        }
        Ok(files)
    }

    /// Loads a catalog tab's metadata without asking the worker to read it.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn begin_known(
        &mut self,
        files: Vec<PathBuf>,
        known: Vec<(PathBuf, Rating, Option<u16>, Option<String>)>,
    ) -> Result<Vec<PathBuf>, String> {
        let (files, cwd) = self.absolute_files(files, std::env::current_dir())?;
        self.prepare_load(&files, false);
        self.add_catalog_details(known.into_iter().map(|(path, rating, turn, time)| {
            (Self::absolute_file(path, &cwd), rating, turn, time)
        }));
        Ok(files)
    }

    /// Installs a batch from the catalog without starting a metadata worker read.
    pub(crate) fn add_catalog_details(
        &mut self,
        known: impl IntoIterator<Item = (PathBuf, Rating, Option<u16>, Option<String>)>,
    ) {
        let known = known.into_iter();
        let mut paths = Vec::new();
        let mut ratings = HashMap::with_capacity(known.size_hint().0);
        let mut orientations = HashMap::new();
        let mut capture_times = HashMap::new();
        for (path, rating, turn, time) in known {
            if !supports_rating(&path) {
                continue;
            }
            paths.push(path.clone());
            self.images.insert(
                path.clone(),
                ImageMetadata {
                    state: LoadState::Loading,
                },
            );
            if let Some(turn) = turn {
                orientations.insert(path.clone(), turn);
            }
            if let Some(time) = time {
                capture_times.insert(path.clone(), time);
            }
            ratings.insert(path, rating);
        }
        // Worker request IDs start at 1, so a pending write keeps its optimistic value.
        self.ratings.read(0, &ratings, &paths);
        self.orientations.read(0, &orientations, &paths);
        self.mark_ready(&paths, capture_times, HashMap::new());
    }

    pub(crate) fn forget_catalog_details(&mut self, paths: &HashSet<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let paths: HashSet<&Path> = paths
            .iter()
            .filter(|path| !self.write_pending(path))
            .map(PathBuf::as_path)
            .collect();
        self.images
            .retain(|path, _| !paths.contains(path.as_path()));
        self.prune(|path| !paths.contains(path));
    }

    fn prepare_load(&mut self, files: &[PathBuf], reload: bool) -> Vec<PathBuf> {
        // A late answer of an earlier `add_files` read changes nothing (T250).
        self.added_reads.clear();
        self.pending_added.clear();
        if reload {
            self.orientations.forget_embedded(files);
            for path in files {
                self.capture_times.remove(path);
            }
        }
        self.images.clear();
        let mut supported = Vec::new();
        for path in files {
            if self.images.contains_key(path) {
                continue;
            }
            let state = if supports_rating(path) {
                supported.push(path.clone());
                LoadState::Loading
            } else {
                self.capture_unread(std::slice::from_ref(path));
                self.set_preserved(path, Preserved::Absent);
                LoadState::Unsupported
            };
            self.images.insert(path.clone(), ImageMetadata { state });
        }
        self.load_request = None;
        self.pending_read = None;
        self.read_error = None;
        // A loaded folder change empties the inspector; the same folder loaded again (a switch
        // between the contact sheet and the loupe) keeps it (T110); a reload always empties it
        // (ADR 0026 §3.1).
        if reload || !files.iter().any(|path| self.inspector.is_image(path)) {
            self.inspector.clear();
        }
        self.camera_data.folder_loaded(files, reload);
        supported
    }

    /// Reads the ratings of only the files a listing found new (ADR 0026 §2 points 3 and 4, §3.3;
    /// T250), leaving the files already read `Ready` with their ratings and `ratings_ready`
    /// unchanged. The paths are made absolute as `begin_load` does (same error). Each path not in
    /// the cache yet is added, `Loading` when it supports a rating, else `Unsupported`; paths
    /// already there are left as they are and not sent. The added supported paths are sent in one
    /// `read_ratings` request of their own; a full queue keeps them and `poll` sends them. Its
    /// answer makes them `Ready`; its failure makes them `Error` (`rating_known` is then true:
    /// shown and placed as unrated) and gives one failure through `poll`, without a `read_error`.
    /// The folder read's answer leaves them alone. Returns the absolute paths added.
    pub fn add_files(
        &mut self,
        files: Vec<PathBuf>,
        worker: &mut impl MetadataSubmit,
    ) -> Result<Vec<PathBuf>, String> {
        let (files, _) = self.absolute_files(files, std::env::current_dir())?;
        let mut added = Vec::new();
        let mut to_read = Vec::new();
        let mut seen = HashSet::new();
        for path in &files {
            if !seen.insert(path) {
                continue;
            }
            if let Some(image) = self.images.get(path) {
                if !matches!(&image.state, LoadState::Loading) {
                    self.push_capture_read(path);
                }
                continue;
            }
            let state = if supports_rating(path) {
                to_read.push(path.clone());
                LoadState::Loading
            } else {
                self.capture_unread(std::slice::from_ref(path));
                self.set_preserved(path, Preserved::Absent);
                LoadState::Unsupported
            };
            self.images.insert(path.clone(), ImageMetadata { state });
            added.push(path.clone());
        }
        if !to_read.is_empty() {
            match worker.read_ratings(to_read.clone()) {
                Ok(id) => {
                    self.added_reads.insert(id, to_read);
                }
                Err(SubmitError::QueueFull) => self.pending_added.extend(to_read),
                Err(error) => {
                    let failure = self.fail_added(&to_read, &submit_error(error));
                    self.added_failures.extend(failure);
                }
            }
        }
        Ok(added)
    }

    /// Whether a filter and a rating order can use the rating of `path` (absolute; ADR 0026 §2
    /// points 3 and 4, T250): true when its state is `Ready`, `Unsupported` or `Error` (an
    /// `Error` file counts as unrated), false while it is `Loading` or when the path is not in
    /// the cache. T251 asks it for a tab's unread files (`Tab::clear_read`).
    pub fn rating_known(&self, path: &Path) -> bool {
        self.images.get(path).is_some_and(|metadata| {
            matches!(
                &metadata.state,
                LoadState::Ready | LoadState::Unsupported | LoadState::Error(_)
            )
        })
    }

    /// An `add_files` read failed with `message`: its `paths` still loading become `Error`.
    /// Returns the one failure text (the folder read's notice text) when at least one did; the
    /// folder's `read_error` and `last_failure` are not touched.
    fn fail_added(&mut self, paths: &[PathBuf], message: &str) -> Option<String> {
        let mut failed = false;
        for path in paths {
            if let Some(metadata) = self.images.get_mut(path)
                && matches!(&metadata.state, LoadState::Loading)
            {
                metadata.state = LoadState::Error(message.to_owned());
                self.capture_times.remove(path);
                self.capture_reads.push((path.clone(), None));
                self.set_preserved(path, Preserved::Absent);
                failed = true;
            }
        }
        failed.then(|| {
            editor_text(&EditorText::MetadataError {
                error: message.to_owned(),
            })
        })
    }

    /// Sends the `add_files` paths that waited for room in the queue, in one request.
    fn retry_pending_added(&mut self, worker: &mut impl MetadataSubmit) {
        if self.pending_added.is_empty() {
            return;
        }
        match worker.read_ratings(self.pending_added.clone()) {
            Ok(id) => {
                let paths = std::mem::take(&mut self.pending_added);
                self.added_reads.insert(id, paths);
            }
            Err(SubmitError::QueueFull) => {}
            Err(error) => {
                let paths = std::mem::take(&mut self.pending_added);
                let failure = self.fail_added(&paths, &submit_error(error));
                self.added_failures.extend(failure);
            }
        }
    }

    /// The paths of the `add_files` reads still sent or waiting, which the folder read leaves
    /// alone.
    fn added_paths(&self) -> std::collections::HashSet<PathBuf> {
        self.added_reads
            .values()
            .flatten()
            .chain(self.pending_added.iter())
            .cloned()
            .collect()
    }

    /// An export in a subfolder gets a small read of its own (ADR 0029 §2.3.2, T418).
    /// The caller supplies absolute paths.
    pub fn request_export_values(&mut self, paths: Vec<PathBuf>, worker: &mut impl MetadataSubmit) {
        self.request_preserved_values(paths, worker, false);
    }

    /// Reads an export again when it was listed while its program was still writing it,
    /// or when it was written again. Keeps the cached value until the answer (T418).
    pub fn read_values_again(&mut self, paths: Vec<PathBuf>, worker: &mut impl MetadataSubmit) {
        self.request_preserved_values(paths, worker, true);
    }

    fn request_preserved_values(
        &mut self,
        mut paths: Vec<PathBuf>,
        worker: &mut impl MetadataSubmit,
        reread: bool,
    ) {
        let mut queued: HashSet<PathBuf> = self
            .export_reads
            .values()
            .flatten()
            .chain(&self.pending_exports)
            .cloned()
            .collect();
        paths.retain(|path| {
            (reread || !self.preserved.contains_key(path))
                && !self
                    .images
                    .get(path)
                    .is_some_and(|image| matches!(image.state, LoadState::Loading))
                && queued.insert(path.clone())
        });
        self.send_export_reads(paths, worker);
    }

    fn send_export_reads(&mut self, paths: Vec<PathBuf>, worker: &mut impl MetadataSubmit) {
        let mut by_parent = BTreeMap::<PathBuf, Vec<PathBuf>>::new();
        for path in paths {
            if let Some(parent) = path.parent().filter(|_| supports_rating(&path)) {
                by_parent.entry(parent.to_owned()).or_default().push(path);
            } else {
                self.set_preserved(&path, Preserved::Absent);
            }
        }
        // The metadata read matches its rows to paths by file name within a folder.
        for paths in by_parent.into_values() {
            match worker.read_ratings(paths.clone()) {
                Ok(id) => {
                    self.export_reads.insert(id, paths);
                }
                Err(SubmitError::QueueFull) => self.pending_exports.extend(paths),
                Err(_) => {
                    for path in paths {
                        self.set_preserved(&path, Preserved::Absent);
                    }
                }
            }
        }
    }

    /// The last preserved file name read for an absolute path (ADR 0029 §2.3.2, T418).
    pub fn preserved(&self, path: &Path) -> Preserved {
        self.preserved
            .get(path)
            .cloned()
            .unwrap_or(Preserved::Unread)
    }

    /// Takes whether a preserved entry was added, removed or changed (ADR 0029 §2.3.2, T418).
    pub fn take_preserved_changed(&mut self) -> bool {
        std::mem::take(&mut self.preserved_changed)
    }

    fn set_preserved(&mut self, path: &Path, value: Preserved) {
        if self.preserved.get(path) != Some(&value) {
            self.preserved.insert(path.to_owned(), value);
            self.preserved_changed = true;
        }
    }

    pub fn poll(&mut self, worker: &mut impl MetadataSubmit) -> Vec<String> {
        let mut failures = std::mem::take(&mut self.added_failures);
        self.drain(|| worker.try_recv(), &mut failures);
        self.retry_pending_read(worker);
        self.retry_pending_added(worker);
        let pending_exports = std::mem::take(&mut self.pending_exports);
        self.send_export_reads(pending_exports, worker);
        failures.append(&mut self.added_failures);
        self.send_batch(worker);
        self.send_capture_rereads(worker);
        self.send_capture_batch(worker);
        self.send_matched_run(worker);
        self.send_editor_reload(worker);
        self.send_window_read(worker);
        // The ratings before the rotations: a rating and a turn of the same frame are sent in
        // that order into the worker's one ordered queue (T237).
        let rating_failures = self.ratings.pump(worker);
        self.push_failures(&mut failures, rating_failures, FailedWrite::Rating);
        let rotation_failures = self.orientations.pump(worker);
        self.push_failures(&mut failures, rotation_failures, FailedWrite::Rotation);
        // Last: the worker makes the writes sent after this read wait until it is done.
        self.send_times_read(worker);
        failures
    }

    /// Adds `new` to `failures` and, when there is one, notes `kind` as the last failed write
    /// for `failure_text` (T237).
    fn push_failures(&mut self, failures: &mut Vec<String>, new: Vec<String>, kind: FailedWrite) {
        if !new.is_empty() {
            self.last_failure = Some(kind);
            failures.extend(new);
        }
    }

    fn retry_pending_read(&mut self, worker: &mut impl MetadataSubmit) {
        let Some(files) = self.pending_read.clone() else {
            return;
        };
        match worker.read_ratings(files) {
            Ok(id) => {
                self.load_request = Some(id);
                self.pending_read = None;
            }
            Err(SubmitError::QueueFull) => {}
            Err(error) => self.fail_read(&submit_error(error)),
        }
    }

    #[cfg(test)]
    pub fn keeps_rating(&self, path: &Path) -> bool {
        self.ratings.contains(path)
    }

    /// Drops what is kept for images no longer open: their ratings, their orientations, and the
    /// inspector's image. Each shown orientation dropped is a change to `None` (T232): the view
    /// cores keep told values per path, so a folder opened again whose sidecar lost the value
    /// would otherwise still be shown with the old turn. A path with a pending write is kept
    /// (`OrientationStore::prune`, T237). A path not kept also leaves the `add_files` paths
    /// waiting to be sent (T250; `forget_deleted` goes through here).
    pub fn prune(&mut self, keep: impl Fn(&Path) -> bool) {
        self.pending_added.retain(|path| keep(path));
        self.pending_exports.retain(|path| keep(path));
        let preserved_count = self.preserved.len();
        self.preserved.retain(|path, _| keep(path));
        self.preserved_changed |= self.preserved.len() != preserved_count;
        self.capture_times.retain(|path, _| keep(path));
        self.capture_reads.retain(|(path, _)| keep(path));
        self.camera_data.forget(&keep);
        if self
            .inspector
            .image
            .as_ref()
            .is_some_and(|(image, _)| !keep(image))
        {
            self.inspector.clear();
        }
        self.orientations.prune(&keep);
        self.ratings.prune(keep);
    }

    /// The orientation shown for `path` (an absolute path, as `begin_load` keys it), in `1..=8`:
    /// the XMP value read, or a turn made since; `None` means the file's own (ADR 0024 §2.4,
    /// §2.5; T232, T237).
    pub fn orientation(&self, path: &Path) -> Option<u16> {
        self.orientations.orientation(path)
    }

    /// The orientations that changed since the last call (a path and its new value, `None` when
    /// it was taken away), in the order they changed; empties the list (T232). The caller tells
    /// them to the view cores and makes the thumbnails again.
    pub fn take_orientation_changes(&mut self) -> Vec<(PathBuf, Option<u16>)> {
        self.orientations.take_changes()
    }

    /// The last XMP capture time read for an absolute image path (ADR 0020 C2).
    pub fn xmp_capture_time(&self, path: &Path) -> Option<&str> {
        self.capture_times.get(path).map(String::as_str)
    }

    /// Takes the completed XMP capture reads, including paths with no XMP time (ADR 0020 C2).
    pub fn take_capture_reads(&mut self) -> Vec<(PathBuf, Option<String>)> {
        std::mem::take(&mut self.capture_reads)
    }

    /// Completes XMP reads for paths that could not be resolved or sent (ADR 0020 C2).
    pub fn capture_unread(&mut self, paths: &[PathBuf]) {
        for path in paths {
            self.capture_times.remove(path);
            self.capture_reads.push((path.clone(), None));
        }
    }

    fn push_capture_read(&mut self, path: &Path) {
        let time = self.xmp_capture_time(path).map(str::to_owned);
        self.capture_reads.push((path.to_owned(), time));
    }

    pub fn capture_rereads_pending(&self) -> bool {
        !self.pending_capture_rereads.is_empty() || !self.capture_rereads.is_empty()
    }

    /// Drops the rereads that wait and sends no more (T710), as the program closes.
    fn stop_rereads(&mut self) {
        self.closing = true;
        self.pending_capture_rereads = WaitingRereads::default();
    }

    fn complete_capture_reread(&mut self, path: PathBuf, time: Option<String>) {
        if let Some(time) = time {
            self.capture_times.insert(path.clone(), time);
            self.push_capture_read(&path);
        } else {
            self.capture_unread(&[path]);
        }
    }

    fn send_capture_rereads(&mut self, worker: &mut impl MetadataSubmit) {
        while let Some(path) = self.pending_capture_rereads.front().cloned() {
            let sent = worker.read_rating_again(path);
            if matches!(sent, Err(SubmitError::QueueFull)) {
                break;
            }
            let Some((path, reason)) = self.pending_capture_rereads.pop_front() else {
                break;
            };
            match sent {
                Ok(id) => {
                    self.capture_rereads.insert(id, (path, reason));
                }
                Err(_) => self.fail_reread(path, reason),
            }
        }
    }

    /// Queues a read of `path` after its write (ADR 0032 Q-E25). One already sent may not have
    /// seen the write, so only one that waits serves this write too.
    fn read_again(&mut self, path: &Path, reason: RereadReason) {
        if !self.closing {
            self.pending_capture_rereads.push(path, reason);
        }
    }

    /// Reads `path` again after a write that met another program's change of the sidecar, or that
    /// left the file in doubt: the values shown may not be the file's. `succeeded` is the
    /// `WriteAnswer`'s.
    fn read_again_after<T>(
        &mut self,
        path: &Path,
        met_other: bool,
        result: &Result<T, WriteError>,
        succeeded: bool,
    ) {
        let in_doubt = result
            .as_ref()
            .is_err_and(|error| FileAfterFailure::from(error) != FileAfterFailure::Unchanged);
        if met_other || in_doubt {
            self.read_again(
                path,
                RereadReason {
                    clears_time: false,
                    after_failure: !succeeded,
                },
            );
        }
    }

    /// A read after a write failed: the values stay as they are, but the capture time is not known
    /// when a capture-time write asked.
    fn fail_reread(&mut self, path: PathBuf, reason: RereadReason) {
        if reason.clears_time {
            self.complete_capture_reread(path, None);
        }
    }

    /// The values of `path` read after its write, with the changes the read has not seen on top.
    fn reread_answered(
        &mut self,
        id: RequestId,
        path: PathBuf,
        reason: RereadReason,
        mut ratings: HashMap<PathBuf, Rating>,
        orientations: &HashMap<PathBuf, u16>,
        time: Option<String>,
    ) {
        let file = std::slice::from_ref(&path);
        if self.ratings.contains(&path) {
            self.ratings.read(id, &ratings, file);
        }
        // A JPEG's, a TIFF's or a DNG's turn is not among the read values.
        let sidecar = supports_sidecar(&path);
        if sidecar && self.orientations.contains(&path) {
            self.orientations.read(id, orientations, file);
        }
        self.written.push(WriteAnswer {
            path: path.clone(),
            succeeded: true,
            value: Some(WrittenValue::ReadAgain {
                rating: ratings.remove(&path).unwrap_or_default(),
                turn: sidecar.then(|| orientations.get(&path).copied()),
                after_failure: reason.after_failure,
            }),
        });
        // An unchanged time is nothing new to the sort and the filter.
        if reason.clears_time || self.capture_times.get(&path) != time.as_ref() {
            self.complete_capture_reread(path, time);
        }
    }

    /// Keys paths by the current directory, or completes their reads under the given paths if
    /// that directory is unavailable.
    fn absolute_files(
        &mut self,
        files: Vec<PathBuf>,
        cwd: std::io::Result<PathBuf>,
    ) -> Result<(Vec<PathBuf>, PathBuf), String> {
        let cwd = cwd.map_err(|error| {
            self.capture_unread(&files);
            for path in &files {
                self.set_preserved(path, Preserved::Absent);
            }
            path_resolution_error_text(&error.to_string())
        })?;
        let files = files
            .into_iter()
            .map(|path| Self::absolute_file(path, &cwd))
            .collect();
        Ok((files, cwd))
    }

    fn absolute_file(path: PathBuf, cwd: &Path) -> PathBuf {
        if path.is_absolute() {
            path
        } else {
            cwd.join(path)
        }
    }

    /// Rotate Left (`clockwise` false) or Rotate Right on `paths` (ADR 0024 §2.1, §2.5; T237):
    /// shown at once and queued; see `OrientationStore::turn_many`. Returns the paths whose
    /// embedded value the caller must read and give to `embedded_read`.
    pub fn turn(
        &mut self,
        paths: &[PathBuf],
        clockwise: bool,
    ) -> Result<Vec<PathBuf>, RatingRefused> {
        self.orientations.turn_many(paths, clockwise)
    }

    /// The file's own Exif orientation of `path` (absolute), read for a turn that waits for it
    /// (T237); see `OrientationStore::embedded_read`.
    pub fn embedded_read(&mut self, path: &Path, orientation: Option<u16>) {
        self.orientations.embedded_read(path, orientation);
    }

    /// The paths whose turn waits for its embedded value, sorted (T237): answered on the UI
    /// thread when the reader has stopped.
    pub fn waiting_orientations(&self) -> Vec<PathBuf> {
        self.orientations.waiting_paths()
    }

    /// Applies every available event. If the worker is gone, no outstanding operation can
    /// finish, so loading entries and writes become errors instead of remaining pending.
    fn drain(
        &mut self,
        mut next: impl FnMut() -> Result<WorkerEvent, TryRecvError>,
        failures: &mut Vec<String>,
    ) {
        loop {
            match next() {
                Ok(event) => self.apply(event, failures),
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    #[cfg(windows)]
                    {
                        self.folder_worker_stopped = true;
                    }
                    let message = submit_error(SubmitError::Stopped);
                    if let Some((_, paths)) = self.filter_read.take() {
                        self.filter_answers
                            .extend(paths.into_iter().map(|path| (path, Err(message.clone()))));
                    }
                    if let Some(read) = self.positions_read.as_mut().filter(|read| !read.finished) {
                        read.results.extend(
                            read.images
                                .iter()
                                .skip(read.done)
                                .cloned()
                                .map(|path| (path, Err(message.clone()))),
                        );
                        read.done = read.total;
                        read.finished = true;
                    }
                    if let Some(read) = &mut self.times_read {
                        read.ended = true;
                    }
                    // The `add_files` reads can never finish either: each fails on its own
                    // (T250), the sent ones in request order, then the waiting paths.
                    let mut added: Vec<(RequestId, Vec<PathBuf>)> =
                        self.added_reads.drain().collect();
                    added.sort_unstable_by_key(|(id, _)| *id);
                    let waiting = std::mem::take(&mut self.pending_added);
                    for paths in added
                        .into_iter()
                        .map(|(_, paths)| paths)
                        .chain(std::iter::once(waiting))
                    {
                        failures.extend(self.fail_added(&paths, &message));
                    }
                    if self.ratings_ready() {
                        self.fail_loading(&message);
                    } else {
                        // The folder read was sent or waiting to be sent: it can never finish.
                        self.fail_read(&message);
                    }
                    let exports = std::mem::take(&mut self.export_reads);
                    let waiting = std::mem::take(&mut self.pending_exports);
                    for path in exports.into_values().flatten().chain(waiting) {
                        self.set_preserved(&path, Preserved::Absent);
                    }
                    let rating_failures = self.ratings.fail_sent();
                    self.push_failures(failures, rating_failures, FailedWrite::Rating);
                    let rotation_failures = self.orientations.fail_sent();
                    self.push_failures(failures, rotation_failures, FailedWrite::Rotation);
                    // The window's read in flight can never come back either.
                    if self.window.in_flight.take().is_some() && self.window.image.is_some() {
                        self.window.result = Some(Err(message.clone()));
                        self.window.needs_read = false;
                    }
                    // Nor can the inspector's.
                    if self.inspector.in_flight.take().is_some() && self.inspector.image.is_some() {
                        self.inspector.result = Some(Err(message.clone()));
                        self.inspector.needs_read = false;
                        self.inspector.arrived = true;
                    }
                    self.focus_points.fail_in_flight();
                    self.editor_crops.worker_stopped();
                    self.camera_data.fail_in_flight(&message);
                    // Nor can the editor's write or the read after it.
                    if let Some((_, path)) = self.editor.writing.take() {
                        let message = save_failed_text(&path, message.clone());
                        self.editor
                            .events
                            .push(EditorEvent::Failed { path, message });
                    }
                    // Nor can the batch's writes, sent or not (T126); the batch then ends.
                    if let Some(batch) = self.editor.batch.as_mut() {
                        let paths: Vec<PathBuf> = batch
                            .in_flight
                            .drain(..)
                            .map(|(_, path)| path)
                            .chain(batch.queue.drain(..).map(|(path, _)| path))
                            .collect();
                        for path in paths {
                            batch.failed.push(save_failed_text(&path, message.clone()));
                        }
                    }
                    self.finish_batch();
                    self.stop_capture_batch(&message);
                    self.fail_matched_run(&message);
                    let rereads = std::mem::take(&mut self.capture_rereads);
                    let mut waiting = std::mem::take(&mut self.pending_capture_rereads);
                    let mut rereads: Vec<_> = rereads.into_iter().collect();
                    rereads.sort_unstable_by_key(|(id, _)| *id);
                    for (_, (path, reason)) in rereads {
                        self.fail_reread(path, reason);
                    }
                    while let Some((path, reason)) = waiting.pop_front() {
                        self.fail_reread(path, reason);
                    }
                    let reload = self.editor.reading.take().map(|(_, path)| path);
                    if let Some(path) = reload.or_else(|| self.editor.reload.take()) {
                        self.editor.events.push(EditorEvent::Reloaded {
                            path,
                            result: Err(message),
                        });
                    }
                    return;
                }
            }
        }
    }

    /// The folder read failed: remembers why (Q7), then fails every entry that is still loading.
    fn fail_read(&mut self, message: &str) {
        self.read_error = Some(message.to_owned());
        self.fail_loading(message);
    }

    /// Moves every entry that is still loading to the error state, except the paths of an
    /// `add_files` read still sent or waiting (T250): the folder read did not ask for them.
    fn fail_loading(&mut self, message: &str) {
        self.load_request = None;
        self.pending_read = None;
        let added = self.added_paths();
        for (path, metadata) in &mut self.images {
            if matches!(&metadata.state, LoadState::Loading) && !added.contains(path) {
                metadata.state = LoadState::Error(message.to_owned());
                self.capture_times.remove(path);
                self.capture_reads.push((path.clone(), None));
                self.preserved_changed |= self.preserved.insert(path.clone(), Preserved::Absent)
                    != Some(Preserved::Absent);
            }
        }
    }

    /// Makes `paths` that are still loading `Ready` and records their capture times and
    /// preserved file names.
    fn mark_ready(
        &mut self,
        paths: &[PathBuf],
        mut capture_times: HashMap<PathBuf, String>,
        mut preserved_names: HashMap<PathBuf, String>,
    ) {
        for path in paths {
            if let Some(metadata) = self.images.get_mut(path)
                && matches!(&metadata.state, LoadState::Loading)
            {
                metadata.state = LoadState::Ready;
                let time = capture_times.remove(path);
                if let Some(time) = &time {
                    self.capture_times.insert(path.clone(), time.clone());
                } else {
                    self.capture_times.remove(path);
                }
                self.capture_reads.push((path.clone(), time));
                let preserved = preserved_names
                    .remove(path)
                    .map_or(Preserved::Absent, Preserved::Name);
                self.set_preserved(path, preserved);
            }
        }
    }

    /// Whether the ratings of the loaded folder are read: false while the folder read is sent or
    /// waiting to be sent (ADR 0014 Q7), true otherwise. A failed read also ends the wait, so this
    /// is true then as well: the caller of `Tab::refilter` must treat a `read_error` as
    /// `ratings_ready == false`, so an active filter shows nothing.
    pub fn ratings_ready(&self) -> bool {
        self.load_request.is_none() && self.pending_read.is_none()
    }

    /// Why the folder read failed, if it did (ADR 0014 Q7: an active filter then shows nothing and
    /// the status line gives this error). Treat it as `ratings_ready == false` when calling
    /// `Tab::refilter`.
    pub fn read_error(&self) -> Option<String> {
        self.read_error.clone()
    }

    pub fn notice(&self, path: Option<&Path>) -> Option<String> {
        let metadata = self.images.get(path?)?;
        match &metadata.state {
            LoadState::Loading => Some(editor_text(&EditorText::ReadingMetadata)),
            LoadState::Ready => None,
            LoadState::Unsupported => Some(UNSUPPORTED_TEXT.into()),
            LoadState::Error(error) => Some(editor_text(&EditorText::MetadataError {
                error: error.clone(),
            })),
        }
    }

    pub fn is_loading(&self, path: Option<&Path>) -> bool {
        path.and_then(|path| self.images.get(path))
            .is_some_and(|metadata| matches!(&metadata.state, LoadState::Loading))
    }

    // Since T110 the status line is always shown, so the loupe no longer puts a metadata error
    // in the middle of the image; the tests still use this one.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn is_error(&self, path: Option<&Path>) -> bool {
        path.and_then(|path| self.images.get(path))
            .is_some_and(|metadata| matches!(&metadata.state, LoadState::Error(_)))
    }

    pub fn rating_summary(&self, path: Option<&Path>) -> Option<String> {
        let path = path?;
        self.images.get(path)?;
        self.ratings
            .contains(path)
            .then(|| status_text(self.ratings.shown(path)))
    }

    // Since T56 the program rates through `set_ratings` (one path equals `set`); the tests still
    // use this one.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn set_rating(&mut self, path: &Path, key: RatingKey) -> Result<(), RatingRefused> {
        self.ratings.set(path, key)
    }

    /// One rating key on several images (ADR 0014 §2.7); see `RatingStore::set_many`.
    pub fn set_ratings(
        &mut self,
        paths: &[PathBuf],
        key: RatingKey,
    ) -> Result<usize, RatingRefused> {
        self.ratings.set_many(paths, key)
    }

    /// The status-line text for the write failures since the last rating key (ADR 0014 Q6) or
    /// turn (T237): the text of the store whose failure came last, else the other store's.
    pub fn failure_text(&self) -> Option<String> {
        if self.last_failure == Some(FailedWrite::Rotation) {
            self.orientations
                .failure_text()
                .or_else(|| self.ratings.failure_text())
        } else {
            self.ratings
                .failure_text()
                .or_else(|| self.orientations.failure_text())
        }
    }

    pub fn shown_rating(&self, path: &Path) -> Option<&Rating> {
        self.images.get(path)?;
        self.ratings.shown(path)
    }

    /// Only actual writes count, never a turn waiting for its embedded orientation
    /// or a read back after a write (K-Q43).
    pub(crate) fn for_each_pending_write(&self, mut visit: impl FnMut(&Path)) {
        for path in self
            .ratings
            .pending_paths()
            .into_iter()
            .chain(self.orientations.pending_paths())
        {
            visit(&path);
        }
        if let Some((_, path)) = &self.editor.writing {
            visit(path);
        }
        if let Some(batch) = &self.editor.batch {
            for path in batch.pending_paths() {
                visit(path);
            }
        }
        if let Some(batch) = &self.capture_batch {
            for path in batch.pending_counts.keys() {
                visit(path);
            }
        }
        if let Some(run) = &self.matched_run {
            for path in run.unanswered() {
                visit(path);
            }
        }
    }

    /// Rating and rotation writes that are queued or sent but not yet confirmed (T237). A turn
    /// that waits for its embedded value has no write yet and is not counted.
    pub fn pending_writes(&self) -> usize {
        self.ratings.pending() + self.orientations.pending()
    }

    /// Rating writes that are queued or sent but not yet confirmed (T239): the Tasks area's
    /// "Writing ratings" line.
    pub fn pending_rating_writes(&self) -> usize {
        self.ratings.pending()
    }

    /// Whether a rating of `path` (absolute) waits to be written or for its answer. Unlike
    /// `is_pending` no other write counts.
    pub(crate) fn rating_pending(&self, path: &Path) -> bool {
        self.ratings.is_pending(path)
    }

    /// Rotation writes that are queued or sent but not yet confirmed (T239): the Tasks area's
    /// "Writing rotations" line. A turn that waits for its embedded value has no write yet and is
    /// not counted.
    pub fn pending_rotation_writes(&self) -> usize {
        self.orientations.pending()
    }

    /// Opens the metadata window's read of `image` (absolute path, ADR 0007 I10n, D16, T107): the
    /// read is asked for at once, unless a read is still in flight (its result is then dropped
    /// and this one sent by the next `poll`). False, and nothing asked for, when the file kind
    /// has no metadata support.
    pub fn open_window(&mut self, image: &Path, worker: &mut impl MetadataSubmit) -> bool {
        if !supports_rating(image) {
            return false;
        }
        self.set_window_image(image, worker);
        true
    }

    /// Moves the open metadata window's read to `image` (absolute path, ADR 0017 §2.3.1, T112)
    /// without closing it: the new image's read is asked for at once, as when the window opens,
    /// unless a read is still in flight (its result, for the earlier image, is then dropped and
    /// this one sent by the next `poll`). The editor's write of the earlier image is unaffected
    /// and still reads that image back. False, and nothing changed, when no window is open or the
    /// file kind has no metadata support.
    pub fn move_window(&mut self, image: &Path, worker: &mut impl MetadataSubmit) -> bool {
        if self.window.image.is_none() || !supports_rating(image) {
            return false;
        }
        self.set_window_image(image, worker);
        true
    }

    /// The window's image is now `image`: a result for the earlier one is dropped and the read of
    /// this one asked for at once. A read in flight stays in flight (one at a time).
    fn set_window_image(&mut self, image: &Path, worker: &mut impl MetadataSubmit) {
        self.window = WindowRead {
            image: Some(image.to_path_buf()),
            result: None,
            needs_read: true,
            in_flight: self.window.in_flight,
        };
        self.send_window_read(worker);
    }

    /// The window closed: a result still to come is dropped. A read in flight stays in flight,
    /// so a second one is not sent before it is back.
    pub fn close_window(&mut self) {
        self.window = WindowRead {
            in_flight: self.window.in_flight,
            ..WindowRead::default()
        };
    }

    /// Whether the window's read waits to be sent or is in flight (a frame is needed to go on).
    pub fn window_waiting(&self) -> bool {
        self.window.image.is_some() && (self.window.needs_read || self.window.in_flight.is_some())
    }

    /// The window's own image while `window_waiting`, also while the read in flight is an earlier
    /// image's: the catalog's index gives way on its disk (ADR 0030 K-Q43, T714).
    pub(crate) fn window_waiting_image(&self) -> Option<&Path> {
        self.window
            .image
            .as_deref()
            .filter(|_| self.window_waiting())
    }

    /// The newest result for the window's image, once: the window keeps it.
    pub fn take_window_read(&mut self) -> Option<Result<MetadataRead, String>> {
        self.window.result.take()
    }

    /// Sends the window's read when it is wanted and no read is in flight.
    fn send_window_read(&mut self, worker: &mut impl MetadataSubmit) {
        if !self.window.needs_read || self.window.in_flight.is_some() {
            return;
        }
        let Some(path) = self.window.image.clone() else {
            return;
        };
        match worker.read_metadata(path) {
            Ok(id) => {
                self.window.in_flight = Some(id);
                self.window.needs_read = false;
            }
            Err(SubmitError::QueueFull) => {}
            Err(error) => {
                self.window.result = Some(Err(submit_error(error)));
                self.window.needs_read = false;
            }
        }
    }

    /// The focus point answer for a path shown in the preview.
    pub fn focus_point(&self, path: &Path) -> Option<FocusAnswer> {
        self.focus_points.answer(path)
    }

    pub fn editor_crop(&self, path: &Path) -> Option<CropAnswer> {
        self.editor_crops.answer(path)
    }

    pub fn invalidate_editor_crops(&mut self) {
        self.editor_crops.invalidate();
    }

    pub fn editor_crop_request(
        &mut self,
        paths: [Option<&Path>; 2],
        now: Instant,
        worker: &mut impl MetadataSubmit,
    ) -> Option<Duration> {
        self.editor_crops
            .request(paths, now, |path| worker.read_editor_crop(path))
    }

    pub fn editor_crop_reads_pending(&self) -> bool {
        self.editor_crops.reads_pending()
    }

    /// Ask for the shown images' focus points and return when to repaint.
    pub fn focus_point_request(
        &mut self,
        paths: &[&Path],
        worker: &mut impl MetadataSubmit,
    ) -> Option<Duration> {
        self.focus_points
            .request(paths, Instant::now(), |path| worker.read_focus_point(path))
    }

    /// The camera data answer for a path whose All Camera Data section is shown (ADR 0023 A2).
    pub fn camera_data(&self, path: &Path) -> Option<&CameraAnswer> {
        self.camera_data.answer(path)
    }

    /// Ask for the shown sections' camera data and return when to repaint (ADR 0023 A-Q2).
    pub fn camera_data_request(
        &mut self,
        paths: &[&Path],
        worker: &mut impl MetadataSubmit,
    ) -> Option<Duration> {
        self.camera_data
            .request(paths, Instant::now(), |path| worker.read_camera_data(path))
    }

    /// Called every frame with the inspector's image (absolute path), whether its Metadata section
    /// is shown (the right column and the section open) and whether the metadata window is open
    /// (ADR 0017 §2.1, T110). Asks for the image's metadata when the section is shown, no read of
    /// the inspector is in flight and the image has been the current one for
    /// `INSPECTOR_READ_DELAY`. While the window is open the inspector keeps its image and asks for
    /// no new read. Returns how soon a frame is needed to go on (the rest of the delay, or a read
    /// in flight), if at all; at once (`Duration::ZERO`) when the shown section's result changed
    /// since the last call, since the section was drawn before the results were taken in that
    /// frame and would otherwise wait for the next input.
    pub fn inspector_request(
        &mut self,
        image: Option<&Path>,
        shown: bool,
        window_open: bool,
        now: Instant,
        worker: &mut impl MetadataSubmit,
    ) -> Option<Duration> {
        let arrived = std::mem::take(&mut self.inspector.arrived);
        let wait = self.inspector_ask(image, shown, window_open, now, worker);
        if shown && arrived {
            Some(Duration::ZERO)
        } else {
            wait
        }
    }

    /// The part of [`Self::inspector_request`] that follows the image and asks for its read when
    /// it is due.
    fn inspector_ask(
        &mut self,
        image: Option<&Path>,
        shown: bool,
        window_open: bool,
        now: Instant,
        worker: &mut impl MetadataSubmit,
    ) -> Option<Duration> {
        let image = image.filter(|path| supports_rating(path));
        let inspector = &mut self.inspector;
        if !window_open && inspector.image.as_ref().map(|(path, _)| path.as_path()) != image {
            inspector.image = image.map(|path| (path.to_path_buf(), now));
            inspector.result = None;
            inspector.needs_read = image.is_some();
        }
        if !shown {
            return None;
        }
        if inspector.in_flight.is_some() {
            return Some(INSPECTOR_POLL_INTERVAL);
        }
        if window_open || !inspector.needs_read {
            return None;
        }
        let (path, since) = inspector.image.clone()?;
        let waited = now.saturating_duration_since(since);
        if waited < INSPECTOR_READ_DELAY {
            return Some(INSPECTOR_READ_DELAY - waited);
        }
        match worker.read_metadata(path) {
            Ok(id) => {
                inspector.in_flight = Some(id);
                inspector.needs_read = false;
                Some(INSPECTOR_POLL_INTERVAL)
            }
            Err(SubmitError::QueueFull) => Some(INSPECTOR_POLL_INTERVAL),
            Err(error) => {
                inspector.result = Some(Err(submit_error(error)));
                inspector.needs_read = false;
                Some(Duration::ZERO)
            }
        }
    }

    /// What the inspector's Metadata section shows for `image` (absolute path).
    pub fn inspector_state(&self, image: &Path) -> InspectorState<'_> {
        if !supports_rating(image) {
            return InspectorState::Unsupported;
        }
        if !self.inspector.is_image(image) {
            return InspectorState::Loading;
        }
        match &self.inspector.result {
            None => InspectorState::Loading,
            Some(Ok(read)) => InspectorState::Ready(read),
            Some(Err(error)) => InspectorState::Error(error),
        }
    }

    /// Sends the editor's edits of `path` (absolute) to the worker (T105). An error is the text
    /// the window shows: the write could not be sent. Nothing is sent while a write runs. A save
    /// that is sent and changes the image's position takes the image out of the matched run, if
    /// that has not sent it yet (ADR 0028 L7).
    pub fn save_edits(
        &mut self,
        path: &Path,
        edits: Vec<Edit>,
        worker: &mut impl MetadataSubmit,
    ) -> Result<(), String> {
        if self.editor.writing.is_some() || self.editor.batch.is_some() {
            return Ok(());
        }
        let changes_position = edits
            .iter()
            .any(|edit| matches!(edit, Edit::Position { .. }));
        match worker.write_edits(path.to_path_buf(), edits) {
            Ok(id) => {
                self.editor.writing = Some((id, path.to_path_buf()));
                if changes_position {
                    self.position_changed_in_window(path);
                }
                Ok(())
            }
            Err(error) => Err(save_failed_text(path, submit_error(error))),
        }
    }

    /// Whether the editor's write is in flight.
    pub fn editor_saving(&self) -> bool {
        self.editor.writing.is_some()
    }

    /// Starts "Apply to All Marked" (ADR 0017 §2.3.1, U12c-Q5, T126): `this_image` written to the
    /// window's image (absolute) and each of `others` (absolute path, edits) to its image, each
    /// one its own `write_edits` (ADR 0007 §9.5), sent as the queue takes them, the window's image
    /// first. A write that cannot be sent fails that image only. When every write has answered,
    /// `EditorEvent::BatchDone` is given and the window's image is read again. False, and nothing
    /// sent, while the editor's write or another batch runs.
    pub fn start_batch(
        &mut self,
        window_image: &Path,
        this_image: Vec<Edit>,
        others: Vec<(PathBuf, Vec<Edit>)>,
        worker: &mut impl MetadataSubmit,
    ) -> bool {
        if self.editor.writing.is_some() || self.batch_running() {
            return false;
        }
        let queue: VecDeque<(PathBuf, BatchWrite)> =
            std::iter::once((window_image.to_path_buf(), this_image))
                .chain(others)
                .map(|(path, edits)| (path, BatchWrite::Edits(edits)))
                .collect();
        self.begin_batch(
            BatchKind::Apply,
            Some(window_image.to_path_buf()),
            queue,
            worker,
        );
        true
    }

    /// Starts Set Position for Marked's batch (ADR 0028 L5-Q9, T593): each of `images` (absolute
    /// path, edits) its own `write_edits`, sent as `start_batch` sends them, with no window image.
    /// A successful answer of its own writes is given by `take_written` with
    /// `WrittenValue::Position`; its `BatchSummary`, with every image's notices in `kept`, is taken
    /// with `take_position_batch_done`. False, and nothing sent, for no images or while the
    /// editor's write or any batch runs.
    pub fn start_position_batch(
        &mut self,
        images: Vec<(PathBuf, Vec<Edit>)>,
        worker: &mut impl MetadataSubmit,
    ) -> bool {
        if images.is_empty() || self.editor.writing.is_some() || self.batch_running() {
            return false;
        }
        let queue: VecDeque<(PathBuf, BatchWrite)> = images
            .into_iter()
            .map(|(path, edits)| (path, BatchWrite::Edits(edits)))
            .collect();
        self.begin_batch(BatchKind::Position, None, queue, worker);
        true
    }

    /// Starts a batch that writes `template` to each of `images` (absolute), in the order given
    /// (ADR 0017 U13-Q8, U13-Q27, T302): each image its own `apply_template`, sent as the queue
    /// takes them, one failure stopping nothing else, as `start_batch`. It has no window image:
    /// no image is read again at its end, and its `BatchSummary`, with every image's notices in
    /// `kept`, is taken with `take_template_batch_done`. False, and nothing sent, for no images or
    /// while the editor's write or any batch runs.
    pub fn start_template_batch(
        &mut self,
        images: Vec<PathBuf>,
        template: TemplateFile,
        worker: &mut impl MetadataSubmit,
    ) -> bool {
        if images.is_empty() || self.editor.writing.is_some() || self.batch_running() {
            return false;
        }
        let template = Arc::new(template);
        let queue: VecDeque<(PathBuf, BatchWrite)> = images
            .into_iter()
            .map(|path| (path, BatchWrite::Template(Arc::clone(&template))))
            .collect();
        self.begin_batch(BatchKind::Template, None, queue, worker);
        true
    }

    /// Puts a new batch in the one batch slot and sends what the queue takes.
    fn begin_batch(
        &mut self,
        kind: BatchKind,
        window_image: Option<PathBuf>,
        queue: VecDeque<(PathBuf, BatchWrite)>,
        worker: &mut impl MetadataSubmit,
    ) {
        self.editor.batch = Some(EditorBatch {
            kind,
            window_image,
            total: queue.len(),
            queue,
            in_flight: Vec::new(),
            written: 0,
            failed: Vec::new(),
            kept: Vec::new(),
            notices: Vec::new(),
            note: NoteLines::default(),
            left: 0,
        });
        self.send_batch(worker);
    }

    /// Whether an editor, template or capture-time batch or a matched run runs.
    pub fn batch_running(&self) -> bool {
        self.editor.batch.is_some() || self.capture_batch.is_some() || self.matched_run.is_some()
    }

    /// Starts the run that writes the positions matched to a track (ADR 0028 L7): each of `images`
    /// (absolute path, `Edit::MatchedPosition`) its own `write_edits`, in the order given, sent
    /// here and from `poll` as `start_capture_batch` sends its rows. One failure stops nothing
    /// else, and the editor's single write can run alongside. False, and nothing sent, for no
    /// images, for a path given twice, while the last run has not been taken, and while the
    /// editor's write or any batch runs.
    pub fn start_matched_run(
        &mut self,
        images: Vec<(PathBuf, Edit)>,
        worker: &mut impl MetadataSubmit,
    ) -> bool {
        if images.is_empty()
            || self.matched_run_done.is_some()
            || self.editor.writing.is_some()
            || self.batch_running()
        {
            return false;
        }
        let mut by_key = HashMap::with_capacity(images.len());
        for (index, (path, _)) in images.iter().enumerate() {
            if by_key.insert(same_path_key(path), index).is_some() {
                return false;
            }
        }
        self.matched_run = Some(MatchedRun {
            rows: images
                .into_iter()
                .map(|(path, edit)| MatchedRow {
                    path,
                    edit,
                    outcome: None,
                })
                .collect(),
            by_key,
            next_to_send: 0,
            in_flight: HashMap::new(),
            answered: 0,
            stopping: false,
        });
        self.send_matched_run(worker);
        true
    }

    /// Stop: the images of the matched run not sent yet are not reached, and the run ends when
    /// those sent have answered. Does nothing without a run or when it is stopped already.
    pub fn stop_matched_run(&mut self) {
        if let Some(run) = self.matched_run.as_mut() {
            run.stopping = true;
            run.end_unsent(|| MatchedOutcome::NotReached);
        }
        self.finish_matched_run();
    }

    /// `None` while no matched run runs.
    pub fn matched_run_progress(&self) -> Option<MatchedProgress> {
        self.matched_run.as_ref().map(|run| MatchedProgress {
            answered: run.answered,
            total: run.rows.len(),
            stopping: run.stopping,
        })
    }

    /// The folder `old` became `new`: the images of the matched run that have their outcome follow
    /// it, so that its summary finds them. One without an outcome keeps the path it was or will
    /// be sent with.
    pub fn matched_folder_moved(&mut self, old: &Path, new: &Path) {
        let rows = self.matched_run.iter_mut().flat_map(|run| &mut run.rows);
        let answered = rows
            .filter(|row| row.outcome.is_some())
            .map(|row| &mut row.path);
        let done = self.matched_run_done.iter_mut();
        let done = done.flat_map(|done| done.outcomes.iter_mut().map(|(path, _)| path));
        for path in answered.chain(done) {
            if let Some(followed) = followed_path(path, old, new) {
                *path = followed;
            }
        }
    }

    /// The matched run once every image has its outcome, taken once.
    pub fn take_matched_run_done(&mut self) -> Option<MatchedRunDone> {
        self.matched_run_done.take()
    }

    fn send_matched_run(&mut self, worker: &mut impl MetadataSubmit) {
        let rereads = self.capture_rereads.len();
        let Some(run) = self.matched_run.as_mut() else {
            return;
        };
        while run.in_flight.len() + rereads < CAPTURE_IN_FLIGHT_LIMIT
            && let Some(row) = run.rows.get(run.next_to_send)
        {
            let index = run.next_to_send;
            // One with an outcome was left out (`position_changed_in_window`).
            if row.outcome.is_none() {
                match worker.write_edits(row.path.clone(), vec![row.edit.clone()]) {
                    Ok(id) => {
                        run.in_flight.insert(id, index);
                    }
                    Err(SubmitError::QueueFull) => break,
                    Err(error) => {
                        let error = WriteError::Other(submit_error(error));
                        run.answer(
                            index,
                            MatchedOutcome::of(Err(error), false, NoteLines::default()),
                        );
                    }
                }
            }
            run.next_to_send += 1;
        }
        self.finish_matched_run();
    }

    /// The metadata window's save has been sent and changes the position of `path`: the matched
    /// run leaves the image out, unless it has sent it already.
    fn position_changed_in_window(&mut self, path: &Path) {
        if let Some(run) = self.matched_run.as_mut()
            && let Some(&index) = run.by_key.get(&same_path_key(path))
            && index >= run.next_to_send
        {
            run.answer(index, MatchedOutcome::ChangedInWindow);
        }
        self.finish_matched_run();
    }

    /// The worker has stopped: no answer comes for the writes sent, so nobody knows whether they
    /// changed their files; the others were never sent.
    fn fail_matched_run(&mut self, message: &str) {
        if let Some(run) = self.matched_run.as_mut() {
            let failed = |file| MatchedOutcome::Failed {
                error: WriteError::Other(message.to_owned()),
                file,
            };
            for index in std::mem::take(&mut run.in_flight).into_values() {
                run.answer(index, failed(FileAfterFailure::NotKnown));
            }
            run.end_unsent(|| failed(FileAfterFailure::Unchanged));
        }
        self.finish_matched_run();
    }

    fn finish_matched_run(&mut self) {
        let done = |run: &mut MatchedRun| run.answered == run.rows.len();
        if let Some(run) = self.matched_run.take_if(done) {
            let outcomes: Vec<_> = run
                .rows
                .into_iter()
                .filter_map(|row| row.outcome.map(|outcome| (row.path, outcome)))
                .collect();
            self.left_counts.extend(matched_left_count(&outcomes));
            self.matched_run_done = Some(MatchedRunDone { outcomes });
        }
    }

    /// The worker's answer to the matched run's write of the row `index`.
    fn matched_answered(
        &mut self,
        index: usize,
        result: Result<EditReport, WriteError>,
        note: &SaveNote,
    ) {
        if let Some(run) = self.matched_run.as_mut()
            && let Some(row) = run.rows.get(index)
        {
            let lines = note.lines_of(&row.path);
            run.answer(
                index,
                MatchedOutcome::of(result, note.is_position_left, lines),
            );
        }
        self.finish_matched_run();
    }

    /// Sends these absolute paths and fixed capture-time changes in the given order, as the
    /// worker's queue takes them, while fewer than `CAPTURE_IN_FLIGHT_LIMIT` of the batch's writes
    /// and the sent capture rereads together are unanswered; the next rows are sent from `poll` as
    /// answers come, so the window's reads, the ratings, the rotations and a save find room in the
    /// queue meanwhile. A row whose send is refused is not counted. The editor's single write can
    /// run alongside this batch.
    pub fn start_capture_batch(
        &mut self,
        rows: Vec<(PathBuf, CaptureTimeChange)>,
        worker: &mut impl MetadataSubmit,
    ) -> bool {
        if rows.is_empty() || self.batch_running() {
            return false;
        }
        let mut pending_counts = HashMap::new();
        for (path, _) in &rows {
            *pending_counts.entry(path.clone()).or_default() += 1;
        }
        self.capture_batch = Some(CaptureBatch {
            pending_counts,
            rows: rows
                .into_iter()
                .map(|(path, change)| CaptureRow {
                    path,
                    change,
                    outcome: None,
                    note: NoteLines::default(),
                })
                .collect(),
            next_to_send: 0,
            in_flight: HashMap::new(),
        });
        self.send_capture_batch(worker);
        true
    }

    /// The progress of the running capture-time batch: the write being waited for (the answered
    /// ones plus one, at most the total) and the total; `None` while no capture-time batch runs.
    pub fn capture_batch_progress(&self) -> Option<(usize, usize)> {
        self.capture_batch.as_ref().map(|batch| {
            let total = batch.rows.len();
            let answered = batch.next_to_send - batch.in_flight.len();
            ((answered + 1).min(total), total)
        })
    }

    pub fn take_capture_batch_done(&mut self) -> Option<CaptureBatchDone> {
        self.capture_batch_done.take()
    }

    pub fn take_capture_answers(&mut self) -> Vec<CaptureAnswer> {
        std::mem::take(&mut self.capture_answers)
    }

    fn send_capture_batch(&mut self, worker: &mut impl MetadataSubmit) {
        let rereads = self.capture_rereads.len();
        let Some(batch) = self.capture_batch.as_mut() else {
            return;
        };
        while batch.in_flight.len() + rereads < CAPTURE_IN_FLIGHT_LIMIT
            && let Some(row) = batch.rows.get_mut(batch.next_to_send)
        {
            match worker.write_capture_time(row.path.clone(), row.change.clone()) {
                Ok(id) => {
                    batch.in_flight.insert(id, batch.next_to_send);
                }
                Err(SubmitError::QueueFull) => break,
                Err(error) => {
                    row.outcome = Some(CaptureOutcome::Failed(WriteError::Other(submit_error(
                        error,
                    ))));
                    let path = row.path.clone();
                    batch.complete_pending(&path);
                }
            }
            batch.next_to_send += 1;
        }
        self.finish_capture_batch();
    }

    fn stop_capture_batch(&mut self, message: &str) {
        if let Some(batch) = self.capture_batch.as_mut() {
            for row in &mut batch.rows {
                row.outcome.get_or_insert_with(|| {
                    CaptureOutcome::Failed(WriteError::Other(message.to_owned()))
                });
            }
            batch.next_to_send = batch.rows.len();
            batch.in_flight.clear();
            batch.pending_counts.clear();
        }
        self.finish_capture_batch();
    }

    fn finish_capture_batch(&mut self) {
        let done = self.capture_batch.as_ref().is_some_and(|batch| {
            batch.next_to_send == batch.rows.len() && batch.in_flight.is_empty()
        });
        if let Some(batch) = self.capture_batch.take_if(|_| done) {
            let total = batch.rows.len();
            let mut outcomes = Vec::with_capacity(total);
            let mut notes = BTreeMap::new();
            for row in batch.rows {
                if let Some(outcome) = row.outcome {
                    if !row.note.is_empty() {
                        notes.insert(outcomes.len(), row.note);
                    }
                    outcomes.push((row.path, row.change, outcome));
                }
            }
            self.capture_batch_done = Some(CaptureBatchDone {
                total,
                outcomes,
                notes,
            });
        }
    }

    fn capture_written(
        &mut self,
        id: RequestId,
        path: PathBuf,
        change: &CaptureTimeChange,
        result: Result<CaptureTimeReport, WriteError>,
        note: &SaveNote,
    ) {
        let Some(batch) = self.capture_batch.as_mut() else {
            return;
        };
        let Some(row) = batch
            .in_flight
            .remove(&id)
            .and_then(|index| batch.rows.get_mut(index))
        else {
            return;
        };
        let succeeded = capture_time_changed(&result);
        let outcome = match result {
            Ok(CaptureTimeReport::Changed { found }) => {
                let shifted =
                    rawstride_metadata::date::shift_local(&change.expected, change.shift_seconds)
                        .and_then(|time| CaptureTime::parse(&time));
                if shifted.is_some() && CaptureTime::parse(&found) == shifted {
                    CaptureOutcome::AlreadyShifted { found }
                } else {
                    CaptureOutcome::Answered(CaptureTimeReport::Changed { found })
                }
            }
            Ok(report) => CaptureOutcome::Answered(report),
            Err(error) => CaptureOutcome::Failed(error),
        };
        // A missing value requests a reread; Unchanged needs no update at all.
        let update = match &outcome {
            CaptureOutcome::Answered(
                CaptureTimeReport::Written { new, .. }
                | CaptureTimeReport::WrittenAndKept { new, .. },
            )
            | CaptureOutcome::AlreadyShifted { found: new } => Some(Some(new.clone())),
            CaptureOutcome::Answered(CaptureTimeReport::Unchanged) => None,
            _ => Some(None),
        };
        row.outcome = Some(outcome);
        row.note = note.lines_of(&row.path);
        let row_path = row.path.clone();
        batch.complete_pending(&row_path);
        self.window_written(&path);
        self.inspector_written(&path);
        self.camera_data.written(&path);
        self.written.push(WriteAnswer {
            path: path.clone(),
            succeeded,
            value: None,
        });
        if let Some(new) = update {
            if let Some(time) = &new {
                self.capture_times.insert(path.clone(), time.clone());
                self.push_capture_read(&path);
            } else {
                self.read_again(
                    &path,
                    RereadReason {
                        clears_time: true,
                        after_failure: !succeeded,
                    },
                );
            }
            self.capture_answers.push(CaptureAnswer { path, new });
        }
        self.finish_capture_batch();
    }

    /// The progress of the running batch, of either kind, for "Writing {i} of {n} …": the write
    /// being waited for (the answered ones plus one, at most the total) and the total.
    pub fn batch_progress(&self) -> Option<(usize, usize)> {
        self.editor
            .batch
            .as_ref()
            .map(|batch| ((batch.answered() + 1).min(batch.total), batch.total))
    }

    /// The progress of a running template batch only, counted as `batch_progress` (T302), for the
    /// main window's status bar; `None` while no batch, "Apply to All Marked" or a position batch
    /// (T593) runs.
    pub fn template_batch_progress(&self) -> Option<(usize, usize)> {
        self.editor
            .batch
            .as_ref()
            .filter(|batch| batch.kind == BatchKind::Template)
            .map(|batch| ((batch.answered() + 1).min(batch.total), batch.total))
    }

    /// Whether Set Position for Marked's batch runs (T593).
    pub fn position_batch_running(&self) -> bool {
        self.editor
            .batch
            .as_ref()
            .is_some_and(|batch| batch.kind == BatchKind::Position)
    }

    /// The summary of the last template batch once every write has answered (T302), taken once.
    /// The metadata window's `take_editor_events` never gives it, nor a position batch's.
    pub fn take_template_batch_done(&mut self) -> Option<BatchSummary> {
        self.editor.template_done.take()
    }

    /// The summary of the last position batch once every write has answered (T593), taken once.
    pub fn take_position_batch_done(&mut self) -> Option<BatchSummary> {
        self.editor.position_done.take()
    }

    /// Sends the batch's writes not yet sent until the queue is full; a write the worker refuses
    /// otherwise fails its image. Ends the batch when every write has answered.
    fn send_batch(&mut self, worker: &mut impl MetadataSubmit) {
        let Some(batch) = self.editor.batch.as_mut() else {
            return;
        };
        while let Some((path, write)) = batch.queue.front() {
            let sent = match write {
                BatchWrite::Edits(edits) => worker.write_edits(path.clone(), edits.clone()),
                BatchWrite::Template(template) => {
                    worker.apply_template(path.clone(), TemplateFile::clone(template))
                }
            };
            match sent {
                Ok(id) => {
                    batch.in_flight.push((id, path.clone()));
                    batch.queue.pop_front();
                }
                Err(SubmitError::QueueFull) => break,
                Err(error) => {
                    let message = save_failed_text(path, submit_error(error));
                    batch.failed.push(message);
                    batch.queue.pop_front();
                }
            }
        }
        self.finish_batch();
    }

    /// Ends the batch when every write has answered: its summary is given and the window's image
    /// is read again (as after OK). A template batch's summary is kept for
    /// `take_template_batch_done` instead, and no image is read again (T302).
    fn finish_batch(&mut self) {
        let done = self
            .editor
            .batch
            .as_ref()
            .is_some_and(|batch| batch.queue.is_empty() && batch.in_flight.is_empty());
        if !done {
            return;
        }
        let Some(batch) = self.editor.batch.take() else {
            return;
        };
        let run = LeftInRun {
            left: batch.left,
            failed: batch.failed.len(),
            total: batch.total,
        };
        let is_position = batch.kind == BatchKind::Position;
        let left_count = run.to_tell().map(|(incomplete, total)| {
            if is_position {
                no_position_count_text(incomplete, total)
            } else {
                not_complete_count_text(incomplete, total)
            }
        });
        self.left_counts.extend(left_count.clone());
        let summary = BatchSummary {
            written: batch.written,
            total: batch.total,
            failed: batch.failed,
            kept: batch.kept,
            notices: batch.notices,
            note: batch.note,
            left_count: left_count.filter(|_| !is_position),
        };
        match (batch.window_image, batch.kind) {
            (Some(window_image), _) => {
                self.editor.reload = Some(window_image);
                self.editor.events.push(EditorEvent::BatchDone(summary));
            }
            (None, BatchKind::Position) => self.editor.position_done = Some(summary),
            (None, BatchKind::Apply | BatchKind::Template) => {
                self.editor.template_done = Some(summary);
            }
        }
    }

    /// One of the batch's writes answered (T126): counted as written or failed; every notice of
    /// another image than the window's is listed (T194, ADR 0017 U12d-Q10), and of every image
    /// of a template batch, which has no window image (T302).
    fn batch_written(
        &mut self,
        id: RequestId,
        path: &Path,
        result: Result<rawstride_metadata::edit::EditReport, WriteError>,
        note: &SaveNote,
    ) {
        let Some(batch) = self.editor.batch.as_mut() else {
            return;
        };
        let Some(index) = batch.in_flight.iter().position(|(sent, _)| *sent == id) else {
            return;
        };
        batch.in_flight.remove(index);
        match result {
            Ok(report) => {
                let is_left = batch.kind == BatchKind::Position && note.is_position_left;
                if !is_left && !note.is_nothing_saved() {
                    batch.written += 1;
                }
                if note.is_unsaved() {
                    batch.left += 1;
                }
                if batch.kind != BatchKind::Position {
                    batch.note.append(note.lines_of(path));
                }
                if batch.kind != BatchKind::Position
                    && let Some(kept) = report.report.kept()
                {
                    batch.kept.push(version_kept_text(path, kept));
                }
                if batch.window_image.as_deref() == Some(path) {
                    batch.notices = report.notices;
                } else {
                    let notices = report.notices.iter();
                    batch
                        .kept
                        .extend(notices.map(|notice| file_notice_text(path, notice)));
                }
            }
            Err(error) => batch
                .failed
                .push(save_failed_text(path, write_error_text(error))),
        }
        self.finish_batch();
    }

    /// The lines about another program's versions of sidecars that the writes of every kind have
    /// kept since the last call (ADR 0032 Q-E32), for the message line and Tasks' error list.
    pub fn take_kept_versions(&mut self) -> Vec<String> {
        std::mem::take(&mut self.kept_versions)
    }

    /// The lines of the notes of every kind of write since the last call (T730), in the order to
    /// tell them in, for the message line and Tasks' error list: those of what was not saved after
    /// the others, and last how many images a run left something on.
    pub fn take_note_lines(&mut self) -> Vec<String> {
        let lines = std::mem::take(&mut self.note_lines).into_unsaved_last();
        lines.chain(std::mem::take(&mut self.left_counts)).collect()
    }

    /// The answers of the metadata writes since the last call, in the order they came, so the
    /// inspector's kept histograms follow RawStride's own writes (U7c-Q7, T145).
    pub fn take_written(&mut self) -> Vec<WriteAnswer> {
        std::mem::take(&mut self.written)
    }

    /// Old answers must not mark the new listing as read, even for a case-only rename.
    #[cfg(windows)]
    pub(crate) fn forget_folder_reads(&mut self, old: &Path) {
        let keep = |path: &Path| !rawstride::at_or_under(path, old);
        self.capture_rereads.retain(|_, (path, _)| keep(path));
        self.pending_capture_rereads.retain(keep);
        for paths in self
            .export_reads
            .values_mut()
            .chain(self.added_reads.values_mut())
        {
            paths.retain(|path| keep(path));
        }
        if let Some((_, paths)) = &mut self.filter_read {
            paths.retain(|path| keep(path));
        }
        self.filter_answers.retain(|(path, _)| keep(path));
        self.prune(keep);
    }

    // Only one folder change can be outstanding. Drain its answer before reporting a disconnect.
    #[cfg(windows)]
    pub(crate) fn take_folder_answer(
        &mut self,
    ) -> Result<Option<Result<PathBuf, rawstride_metadata::folder::Refusal>>, TryRecvError> {
        if self.folder_answer.is_none() && self.folder_worker_stopped {
            return Err(TryRecvError::Disconnected);
        }
        Ok(self.folder_answer.take())
    }

    /// The answer of a folder change's undo (ADR 0035 §2.7, T639), as `take_folder_answer` gives
    /// the change's: the path the folder was put back to, or Windows' refusal; `Disconnected`
    /// once the worker has stopped with no answer left.
    #[cfg(windows)]
    pub(crate) fn take_folder_undo_answer(
        &mut self,
    ) -> Result<Option<Result<PathBuf, rawstride_metadata::folder::Refusal>>, TryRecvError> {
        if self.folder_undo_answer.is_none() && self.folder_worker_stopped {
            return Err(TryRecvError::Disconnected);
        }
        Ok(self.folder_undo_answer.take())
    }

    /// The answer of a folder's delete (ADR 0035 §2.10, T649), as `take_folder_answer` gives a
    /// change's; `Disconnected` once the worker has stopped with no answer left.
    #[cfg(windows)]
    pub(crate) fn take_folder_delete_answer(
        &mut self,
    ) -> Result<Option<FolderDeleteAnswer>, TryRecvError> {
        if self.folder_delete_answer.is_none() && self.folder_worker_stopped {
            return Err(TryRecvError::Disconnected);
        }
        Ok(self.folder_delete_answer.take())
    }

    /// Gives a folder's delete its answer as the worker's event does. Tests never let the request
    /// reach the worker (T649).
    #[cfg(all(test, windows))]
    pub(crate) fn answer_folder_delete(&mut self, folder: &Path, result: FolderDeleteAnswer) {
        let event = WorkerEvent::FolderDeleted {
            id: 0,
            folder: folder.to_owned(),
            result,
        };
        self.apply(event, &mut Vec::new());
    }

    /// The worker stopped, with no answer left to read.
    #[cfg(all(test, windows))]
    pub(crate) fn stop_worker_for_test(&mut self) {
        self.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
    }

    /// Forgets every image at or under `folder`, which is gone from the disk (ADR 0035 §2.10,
    /// T649): what is kept for them and the reads that wait or are on their way, whose answers
    /// find nothing to change when they come.
    #[cfg(windows)]
    pub(crate) fn forget_folder(&mut self, folder: &Path) {
        let keep = |path: &Path| !rawstride::at_or_under(path, folder);
        self.images.retain(|path, _| keep(path));
        if let Some(pending) = self.pending_read.as_mut() {
            pending.retain(|path| keep(path));
            if pending.is_empty() {
                self.pending_read = None;
            }
        }
        self.forget_folder_reads(folder);
        // Read again for the images shown next.
        self.focus_points = FocusPoints::default();
        self.editor_crops.invalidate();
    }

    /// The answers of the moves and the moves back since the last call, in the order they came
    /// (ADR 0017 U9b, T173).
    pub(crate) fn take_moves(&mut self) -> Vec<MoveAnswer> {
        std::mem::take(&mut self.moves)
    }

    /// The answers of the delete requests since the last call, in the order they came (ADR 0018
    /// B3, T188).
    pub(crate) fn take_deletes(&mut self) -> Vec<DeleteAnswer> {
        std::mem::take(&mut self.deletes)
    }

    /// Forgets `files` (absolute), which were sent to the Recycle Bin (ADR 0018 §2.7, T188):
    /// they leave the list of loaded images, the inspector's image is cleared when it is one of
    /// them, the rating store drops them, and a folder read or an `add_files` read waiting to be
    /// sent again no longer asks for them (the latter through `prune`, T250). A rating write still queued or sent is kept, as by `prune`; its answer for
    /// the missing file fails and is shown as any failed rating write.
    pub(crate) fn forget_deleted(&mut self, files: &[PathBuf]) {
        let files: HashSet<_> = files.iter().cloned().collect();
        let deleted = |path: &Path| files.contains(path);
        self.images.retain(|path, _| !deleted(path));
        // A file listed again under the same path waits for its new read.
        self.added_reads.retain(|_, paths| {
            paths.retain(|path| !deleted(path));
            !paths.is_empty()
        });
        self.capture_rereads.retain(|_, (path, _)| !deleted(path));
        self.pending_capture_rereads.retain(|path| !deleted(path));
        if let Some(pending) = self.pending_read.as_mut() {
            pending.retain(|path| !deleted(path));
            if pending.is_empty() {
                self.pending_read = None;
            }
        }
        self.prune(|path| !deleted(path));
    }

    /// Whether a rating, rotation, capture-time or matched-position write for `path` (absolute) is
    /// queued or unanswered, a turn waits for its embedded value, or a read of it after a write
    /// waits to be sent. Moves and deletes wait for it.
    pub(crate) fn is_pending(&self, path: &Path) -> bool {
        self.ratings.is_pending(path)
            || self.orientations.is_pending(path)
            || self.orientations.is_waiting(path)
            || self.pending_capture_rereads.contains(path)
            || self
                .capture_batch
                .as_ref()
                .is_some_and(|batch| batch.pending_counts.contains_key(path))
            || self
                .matched_run
                .as_ref()
                .is_some_and(|run| run.is_pending(path))
    }

    /// Whether a rating, rotation or metadata write of `path` (absolute) is waiting in the queue
    /// or running (ADR 0019 §2.4, T201, T237): a rating or rotation write or a turn waiting for
    /// its embedded value or a capture-time or matched-position write (`is_pending`), the editor's
    /// write in flight, or a write of the running batch ("Apply to All Marked" or a template file,
    /// T302) not yet sent or not yet answered. "Open in {name}" waits for it.
    pub(crate) fn write_pending(&self, path: &Path) -> bool {
        self.is_pending(path)
            || self
                .editor
                .writing
                .as_ref()
                .is_some_and(|(_, writing)| writing == path)
            || self
                .editor
                .batch
                .as_ref()
                .is_some_and(|batch| batch.pending_paths().any(|pending| pending == path))
    }

    /// The rating a key would start from for `path` (absolute), which the undo of a move restores
    /// (ADR 0017 U9-Q8, T172, T173).
    pub(crate) fn current_rating(&self, path: &Path) -> Rating {
        self.ratings.current_rating(path)
    }

    /// The rating of `path` (absolute) without the changes that have no answer yet.
    pub(crate) fn confirmed_rating(&self, path: &Path) -> Option<&Rating> {
        self.ratings.confirmed(path)
    }

    /// Whether a change of the stars of `path` (absolute) waits to be written.
    pub(crate) fn stars_pending(&self, path: &Path) -> bool {
        self.ratings.stars_pending(path)
    }

    /// An X of `path` (absolute) was queued that an undo may take back (`RatingStore::follow_stars`).
    pub(crate) fn follow_stars(&mut self, path: PathBuf) {
        self.ratings.follow_stars(path);
    }

    /// No undo needs the followed stars any more (`RatingStore::unfollow_stars`).
    pub(crate) fn unfollow_stars(&mut self) {
        self.ratings.unfollow_stars();
    }

    /// The stars that reads found in images whose own change of the stars was still to be written
    /// (`RatingStore::take_stars_found`).
    pub(crate) fn take_stars_found(&mut self) -> Vec<(PathBuf, Option<i8>)> {
        self.ratings.take_stars_found()
    }

    /// Shows and queues exactly `stars` for `path`, for the undo of a move (ADR 0017 U9-Q8, T172,
    /// T173). The label is not changed.
    pub(crate) fn restore_rating(
        &mut self,
        path: &Path,
        stars: Option<i8>,
    ) -> Result<(), RatingRefused> {
        self.ratings.restore(path, stars)
    }

    /// Whether `path` (absolute) is in the list of loaded images. A moved image stays in it until
    /// the tab is loaded again, so after an undo in the same tab its rating is still known (T173).
    pub(crate) fn has_image(&self, path: &Path) -> bool {
        self.images.contains_key(path)
    }

    /// Whether the read after the editor's write is waiting or in flight.
    pub fn editor_reloading(&self) -> bool {
        self.editor.reload.is_some() || self.editor.reading.is_some()
    }

    /// What happened to the editor's write since the last call.
    pub fn take_editor_events(&mut self) -> Vec<EditorEvent> {
        std::mem::take(&mut self.editor.events)
    }

    /// Sends the read after an editor write that succeeded, once the queue takes it.
    fn send_editor_reload(&mut self, worker: &mut impl MetadataSubmit) {
        if self.editor.reading.is_some() {
            return;
        }
        let Some(path) = self.editor.reload.clone() else {
            return;
        };
        match worker.read_metadata(path.clone()) {
            Ok(id) => {
                self.editor.reading = Some((id, path));
                self.editor.reload = None;
            }
            Err(SubmitError::QueueFull) => {}
            Err(error) => {
                self.editor.reload = None;
                self.editor.events.push(EditorEvent::Reloaded {
                    path,
                    result: Err(submit_error(error)),
                });
            }
        }
    }

    /// RawStride wrote to `path`: the window reads it again if it is the window's image. The
    /// values read before stay shown until the new ones come back.
    fn window_written(&mut self, path: &Path) {
        if self.window.is_image(path) {
            self.window.needs_read = true;
        }
    }

    /// RawStride wrote to `path`: the inspector reads it again if it is the inspector's image
    /// (T110). The values read before stay shown until the new ones come back.
    fn inspector_written(&mut self, path: &Path) {
        if self.inspector.is_image(path) {
            self.inspector.needs_read = true;
        }
    }

    fn apply(&mut self, event: WorkerEvent, failures: &mut Vec<String>) {
        // Whatever else becomes of the answer, a kept file is told.
        self.kept_versions
            .extend(kept_version(&event).map(|(path, kept)| version_kept_text(path, kept)));
        // So is what the write's note says, of every kind of write.
        let (written_path, save_note) = save_note(&event).unzip();
        let save_note = save_note.unwrap_or_default();
        if let Some(path) = written_path {
            self.note_lines.append(save_note.lines_of(path));
        }
        match event {
            WorkerEvent::RatingsRead {
                id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } if Some(id) == self.load_request => {
                self.load_request = None;
                match result {
                    Ok(ratings) => {
                        // The paths of an `add_files` read wait for their own answer (T250).
                        let added = self.added_paths();
                        let paths: Vec<PathBuf> = self
                            .images
                            .iter()
                            .filter(|(path, metadata)| {
                                matches!(&metadata.state, LoadState::Loading)
                                    && !added.contains(*path)
                            })
                            .map(|(path, _)| path.clone())
                            .collect();
                        self.ratings.read(id, &ratings, &paths);
                        self.orientations.read(id, &orientations, &paths);
                        self.mark_ready(&paths, capture_times, preserved_names);
                    }
                    Err(error) => self.fail_read(&error),
                }
            }
            // The read of only the new files (`add_files`, T250): its paths still loading get
            // their ratings and orientations as the folder read gives them.
            WorkerEvent::RatingsRead {
                id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } if self.added_reads.contains_key(&id) => {
                let sent = self.added_reads.remove(&id).unwrap_or_default();
                let paths: Vec<PathBuf> = sent
                    .into_iter()
                    .filter(|path| {
                        self.images
                            .get(path)
                            .is_some_and(|metadata| matches!(&metadata.state, LoadState::Loading))
                    })
                    .collect();
                match result {
                    Ok(ratings) => {
                        self.ratings.read(id, &ratings, &paths);
                        self.orientations.read(id, &orientations, &paths);
                        self.mark_ready(&paths, capture_times, preserved_names);
                    }
                    Err(error) => failures.extend(self.fail_added(&paths, &error)),
                }
            }
            WorkerEvent::RatingWritten {
                id,
                path,
                result,
                met_other,
                ..
            } => {
                self.read_again_after(&path, met_other, &result, result.is_ok());
                self.window_written(&path);
                self.inspector_written(&path);
                self.camera_data.written(&path);
                self.written.push(WriteAnswer {
                    path: path.clone(),
                    succeeded: result.is_ok(),
                    value: result
                        .as_ref()
                        .ok()
                        .and_then(|()| self.ratings.sent_change(id, &path))
                        .map(WrittenValue::Rating),
                });
                if let Some(message) =
                    self.ratings
                        .written(id, &path, result.map_err(write_error_text))
                {
                    self.last_failure = Some(FailedWrite::Rating);
                    failures.push(message);
                }
            }
            // A turn's write (T237), as a rating write.
            WorkerEvent::OrientationWritten {
                id,
                path,
                result,
                met_other,
                ..
            } => {
                self.read_again_after(&path, met_other, &result, result.is_ok());
                self.window_written(&path);
                self.inspector_written(&path);
                self.camera_data.written(&path);
                self.written.push(WriteAnswer {
                    path: path.clone(),
                    succeeded: result.is_ok(),
                    value: result
                        .as_ref()
                        .ok()
                        .and_then(|()| self.orientations.sent_turn(id, &path))
                        .map(WrittenValue::Turn),
                });
                if let Some(message) =
                    self.orientations
                        .written(id, &path, result.map_err(write_error_text))
                {
                    self.last_failure = Some(FailedWrite::Rotation);
                    failures.push(message);
                }
            }
            WorkerEvent::CaptureTimeWritten {
                id,
                path,
                change,
                result,
                met_other,
                note: _,
            } => {
                let succeeded = capture_time_changed(&result);
                self.read_again_after(&path, met_other, &result, succeeded);
                self.capture_written(id, path, &change, result, &save_note);
            }
            WorkerEvent::RatingsRead {
                id,
                result,
                orientations,
                mut capture_times,
                ..
            } if self.capture_rereads.contains_key(&id) => {
                if let Some((path, reason)) = self.capture_rereads.remove(&id) {
                    match result {
                        Ok(ratings) => {
                            let time = capture_times.remove(&path);
                            self.reread_answered(id, path, reason, ratings, &orientations, time);
                        }
                        Err(_) => self.fail_reread(path, reason),
                    }
                }
            }
            WorkerEvent::RatingsRead {
                id,
                result,
                mut preserved_names,
                ..
            } if self.export_reads.contains_key(&id) => {
                if result.is_err() {
                    preserved_names.clear();
                }
                if let Some(paths) = self.export_reads.remove(&id) {
                    for path in paths {
                        let preserved = preserved_names
                            .remove(&path)
                            .map_or(Preserved::Absent, Preserved::Name);
                        self.set_preserved(&path, preserved);
                    }
                }
            }
            // A read that no tab waits for any more.
            WorkerEvent::RatingsRead { id, result, .. } => {
                if let Ok(ratings) = result {
                    self.ratings.read_dropped(id, &ratings);
                }
            }
            WorkerEvent::CatalogValuesRead { .. } => {}
            WorkerEvent::TimesAndPositionsRead { id, results, .. } => {
                if let Some(read) = self.times_read_of(id) {
                    read.results.extend(results);
                }
            }
            WorkerEvent::TimesAndPositionsFinished { id, .. } => {
                if let Some(read) = self.times_read_of(id) {
                    read.ended = true;
                }
            }
            WorkerEvent::FilterValuesRead { id, values } => {
                if let Some((_, paths)) = self.filter_read.take_if(|(sent, _)| *sent == id) {
                    if paths.len() == values.len() {
                        self.filter_answers.extend(values);
                    } else {
                        let requested: HashSet<_> = paths.into_iter().collect();
                        self.filter_answers.extend(
                            values
                                .into_iter()
                                .filter(|(path, _)| requested.contains(path)),
                        );
                    }
                }
            }
            WorkerEvent::PositionsRead {
                id,
                results,
                done,
                total,
            } => {
                if let Some(read) = self
                    .positions_read
                    .as_mut()
                    .filter(|read| read.id == id && !read.finished)
                {
                    read.results.extend(results);
                    read.done = done;
                    read.total = total;
                }
            }
            WorkerEvent::PositionsFinished { id, cancelled } => {
                if let Some(read) = self.positions_read.as_mut().filter(|read| read.id == id) {
                    if cancelled {
                        self.positions_read = None;
                    } else {
                        read.finished = true;
                    }
                }
            }
            WorkerEvent::MetadataRead { id, path, result }
                if self
                    .editor
                    .reading
                    .as_ref()
                    .is_some_and(|(reading, _)| *reading == id) =>
            {
                self.editor.reading = None;
                self.editor
                    .events
                    .push(EditorEvent::Reloaded { path, result });
            }
            WorkerEvent::MetadataRead { id, path, result } => {
                if self.window.in_flight == Some(id) {
                    self.window.in_flight = None;
                    // A result for another image than the window's is dropped.
                    if self.window.is_image(&path) {
                        self.window.result = Some(result);
                    }
                } else if self.inspector.in_flight == Some(id) {
                    self.inspector.in_flight = None;
                    // A result for another image than the inspector's is dropped.
                    if self.inspector.is_image(&path) {
                        self.inspector.result = Some(result);
                        self.inspector.arrived = true;
                    }
                }
            }
            // The focus point's reads are keyed by the path sent with the request (ADR 0027 W9).
            WorkerEvent::FocusPointRead { id, result, .. } => {
                self.focus_points.answered(id, result)
            }
            WorkerEvent::EditorCropRead { id, result, .. } => {
                self.editor_crops.answered(id, result)
            }
            WorkerEvent::CameraDataRead { id, result, .. } => self.camera_data.answered(id, result),
            // The editor's write (T105): the window reads the image again after it, and after one
            // that succeeded the editor's form is filled from a new read.
            WorkerEvent::EditsWritten {
                id,
                path,
                result,
                met_other,
                note: _,
            } => {
                self.read_again_after(&path, met_other, &result, result.is_ok());
                self.window_written(&path);
                self.inspector_written(&path);
                self.camera_data.written(&path);
                // A position batch's own write is told apart from another write of the file
                // (ADR 0028 L5-Q9, T593).
                let position_batch = self.editor.batch.as_ref().is_some_and(|batch| {
                    batch.kind == BatchKind::Position
                        && batch.in_flight.iter().any(|(sent, _)| *sent == id)
                });
                // A matched run's own write, also told by the id. One that changed nothing
                // succeeded but has written no position.
                let matched = self
                    .matched_run
                    .as_mut()
                    .and_then(|run| run.in_flight.remove(&id));
                let position_written = match &result {
                    // It was not saved, whatever else was (T730).
                    Ok(_) if save_note.is_position_left => false,
                    Ok(answer) if matched.is_some() => {
                        !matches!(answer.report, WriteReport::Unchanged)
                    }
                    Ok(_) => position_batch,
                    Err(_) => false,
                };
                self.written.push(WriteAnswer {
                    path: path.clone(),
                    succeeded: result.is_ok(),
                    value: position_written.then_some(WrittenValue::Position),
                });
                if let Some(index) = matched {
                    self.matched_answered(index, result, &save_note);
                } else if self
                    .editor
                    .batch
                    .as_ref()
                    .is_some_and(|batch| batch.in_flight.iter().any(|(sent, _)| *sent == id))
                {
                    self.batch_written(id, &path, result, &save_note);
                } else if self
                    .editor
                    .writing
                    .as_ref()
                    .is_some_and(|(writing, _)| *writing == id)
                {
                    self.editor.writing = None;
                    match result {
                        Ok(report) => {
                            self.editor.reload = Some(path.clone());
                            self.editor.events.push(EditorEvent::Saved {
                                path,
                                kept: report.report.kept().map(Path::to_path_buf),
                                notices: report.notices,
                                note: NoteLines::of(None, &save_note.tell),
                                is_nothing_saved: save_note.is_nothing_saved(),
                            });
                        }
                        Err(error) => {
                            let message = save_failed_text(&path, write_error_text(error));
                            self.editor
                                .events
                                .push(EditorEvent::Failed { path, message });
                        }
                    }
                }
            }
            #[cfg(windows)]
            WorkerEvent::FolderChanged { result, .. } => self.folder_answer = Some(result),
            #[cfg(windows)]
            WorkerEvent::FolderChangeUndone { result, .. } => {
                self.folder_undo_answer = Some(result)
            }
            #[cfg(windows)]
            WorkerEvent::FolderDeleted { result, .. } => self.folder_delete_answer = Some(result),
            // The moves (T170): `main.rs` takes their answers with `take_moves` (T173).
            WorkerEvent::Moved { id, image, result } => {
                self.moves.push(MoveAnswer::Moved { id, image, result });
            }
            WorkerEvent::MovedBack { id, moved, result } => {
                self.moves.push(MoveAnswer::MovedBack { id, moved, result });
            }
            // The deletes (T186): `main.rs` takes their answers with `take_deletes` (T188, T189).
            WorkerEvent::DeletePrepared { id, images } => {
                self.deletes.push(DeleteAnswer::Prepared { id, images });
            }
            WorkerEvent::Deleted { id, image, result } => {
                self.deletes
                    .push(DeleteAnswer::Deleted { id, image, result });
            }
        }
    }
}

/// The image a write answered for and the file that keeps another program's version of its
/// sidecar, when the write kept one.
fn kept_version(event: &WorkerEvent) -> Option<(&Path, &Path)> {
    let (path, kept) = match event {
        WorkerEvent::RatingWritten { path, kept, .. }
        | WorkerEvent::OrientationWritten { path, kept, .. } => (path, kept.as_deref()),
        WorkerEvent::EditsWritten { path, result, .. } => (
            path,
            result.as_ref().ok().and_then(|edit| edit.report.kept()),
        ),
        WorkerEvent::CaptureTimeWritten { path, result, .. } => {
            (path, result.as_ref().ok().and_then(CaptureTimeReport::kept))
        }
        _ => return None,
    };
    kept.map(|kept| (path.as_path(), kept))
}

/// What a write's note says that the program must follow or tell (T730). Nothing for a write that
/// failed, whose reason is told.
#[derive(Debug, Default)]
struct SaveNote {
    tell: Vec<ToTell>,
    /// The image's position was to be changed and is as it was.
    is_position_left: bool,
    is_written: bool,
}

impl SaveNote {
    fn of(note: &WriteNote, notices: &[WriteNotice]) -> Self {
        Self {
            tell: note.to_tell(notices),
            is_position_left: note.is_position_left(),
            is_written: note.writer.is_some(),
        }
    }

    fn is_unsaved(&self) -> bool {
        self.tell.iter().any(ToTell::is_unsaved)
    }

    /// Something was left, and nothing else was there to write.
    fn is_nothing_saved(&self) -> bool {
        self.is_unsaved() && !self.is_written
    }

    fn lines_of(&self, path: &Path) -> NoteLines {
        NoteLines::of(Some(&file_name(path)), &self.tell)
    }
}

/// The image that a successful write answered for and what its note says.
fn save_note(event: &WorkerEvent) -> Option<(&Path, SaveNote)> {
    let (path, note, notices) = match event {
        WorkerEvent::RatingWritten {
            path,
            note,
            result: Ok(_),
            ..
        }
        | WorkerEvent::OrientationWritten {
            path,
            note,
            result: Ok(_),
            ..
        } => (path, note, &[][..]),
        WorkerEvent::EditsWritten {
            path,
            note,
            result: Ok(edit),
            ..
        } => (path, note, &edit.notices[..]),
        WorkerEvent::CaptureTimeWritten {
            path,
            note,
            result: Ok(_),
            ..
        } => (path, note, &[][..]),
        _ => return None,
    };
    let note = note.as_ref()?;
    Some((path.as_path(), SaveNote::of(note, notices)))
}

/// The longest wait for rating writes, the editor's write and the batch's writes when the program
/// exits (ADR 0013 Q6, T105, T126).
pub(crate) const EXIT_WAIT_LIMIT: Duration = Duration::from_secs(5);
/// The pause between two polls while waiting at exit.
pub(crate) const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(20);
/// The most lines listed in the exit message box before "… och {n} till".
const UNSAVED_LIST_LIMIT: usize = 20;
/// What is left after waiting for the rating writes and the editor's write at exit.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct UnsavedRatings {
    /// The files that were saved, but whose sidecar another program changed at the same moment: a
    /// line that names its kept version (ADR 0032 Q-E32).
    pub kept: Vec<String>,
    /// Messages for writes that failed during the wait; each names its file.
    pub failed: Vec<String>,
    /// Writes still pending when the wait ended: each file's name, or for an image of a matched
    /// run a line that names it.
    pub pending: Vec<String>,
    /// How many images a stopped matched run never reached (ADR 0028 L7-Q12); their files are as
    /// they were.
    pub not_reached: usize,
    /// What else the writes' notes say (T730): a detail that was kept, or who wrote the file. What
    /// was not saved is in `failed`.
    pub other: Vec<String>,
}

impl UnsavedRatings {
    pub fn is_empty(&self) -> bool {
        self.kept.is_empty() && self.other.is_empty() && self.all_saved()
    }

    /// Whether nothing is unsaved: what there is to tell is only of what was kept.
    fn all_saved(&self) -> bool {
        self.failed.is_empty() && self.pending.is_empty() && self.not_reached == 0
    }

    /// The message box's title, which says "unsaved" only when something is.
    pub fn title(&self) -> String {
        if self.all_saved() {
            rawstride::WINDOW_TITLE.to_string()
        } else {
            editor_text(&EditorText::UnsavedAtExitTitle)
        }
    }

    /// The lines of the message box after those of the kept versions: the failures first, then the
    /// files still pending, what else the notes say, and last the number of images not reached
    /// (ADR 0028 L7-Q44).
    pub fn lines(&self) -> Vec<String> {
        let files = self.failed.iter().chain(&self.pending);
        let files = files.chain(&self.other).cloned();
        files.chain(self.not_reached_line()).collect()
    }

    fn not_reached_line(&self) -> Option<String> {
        (self.not_reached > 0).then(|| match_gpx_not_reached_text(self.not_reached))
    }

    /// Adds what an import's event says of a write that has answered.
    pub fn add_import(&mut self, event: ImportEvent) {
        match event {
            ImportEvent::VersionKept { text } => self.kept.push(text),
            ImportEvent::SaveNote { lines } => self.add_note_lines(lines, Vec::new()),
            ImportEvent::LeftCount { text } => {
                self.add_note_lines(NoteLines::default(), vec![text]);
            }
            _ => {}
        }
    }

    /// Adds the lines of notes. The numbers of images come first, so that they are not cut away.
    fn add_note_lines(&mut self, lines: NoteLines, left_counts: Vec<String>) {
        self.failed.splice(0..0, left_counts);
        self.failed.extend(lines.unsaved);
        self.other.extend(lines.other);
    }

    /// Adds an image of a matched run; without an outcome its write is still unanswered. A position
    /// that was left is told by its write's note.
    fn add_matched(&mut self, path: &Path, outcome: Option<&MatchedOutcome>) {
        match outcome {
            None => self
                .pending
                .push(match_gpx_not_known_text(&file_name(path))),
            Some(MatchedOutcome::Failed { error, file }) => {
                self.failed.push(matched_failure_text(path, error, *file));
            }
            Some(MatchedOutcome::NotReached) => self.not_reached += 1,
            Some(
                MatchedOutcome::Written { .. }
                | MatchedOutcome::PositionLeft { .. }
                | MatchedOutcome::LeftAsItWas
                | MatchedOutcome::ChangedInWindow,
            ) => {}
        }
    }
}

/// Keeps sending and confirming rating and rotation writes and sending queued rows of editor,
/// template and capture-time batches. Waits for them and the editor's single write until they
/// finish or `EXIT_WAIT_LIMIT` passes. A batch's failed images are listed with the failures.
/// The clock and the sleep are passed in so the wait can be
/// tested without real time. The turns that wait for their embedded value are not waited for
/// (the reader's answers come through `main.rs`) but are listed as pending. The read of the Match
/// GPX Track window is stopped first, since the writes can lie behind it in the worker's queue.
/// So is a matched run (ADR 0028 L7-Q12): only its writes already sent are waited for. No image is
/// read again after its write (T710): the time is the writes'.
pub(crate) fn finish_pending_writes(
    cache: &mut MetadataCache,
    worker: &mut impl MetadataSubmit,
    mut now: impl FnMut() -> Instant,
    mut sleep: impl FnMut(Duration),
) -> UnsavedRatings {
    cache.stop_times_read();
    cache.stop_matched_run();
    cache.stop_rereads();
    let mut unsaved = UnsavedRatings::default();
    let waiting = |cache: &MetadataCache| {
        cache.pending_writes() > 0 || cache.editor_saving() || cache.batch_running()
    };
    if waiting(cache) {
        let start = now();
        loop {
            unsaved.failed.extend(cache.poll(worker));
            for event in cache.take_editor_events() {
                match event {
                    EditorEvent::Failed { message, .. } => unsaved.failed.push(message),
                    EditorEvent::BatchDone(summary) => unsaved.failed.extend(summary.failed),
                    EditorEvent::Saved { .. } | EditorEvent::Reloaded { .. } => {}
                }
            }
            if let Some(summary) = cache.take_template_batch_done() {
                unsaved.failed.extend(summary.failed);
            }
            if let Some(summary) = cache.take_position_batch_done() {
                unsaved.failed.extend(summary.failed);
            }
            if !waiting(cache) || now().saturating_duration_since(start) >= EXIT_WAIT_LIMIT {
                break;
            }
            sleep(EXIT_POLL_INTERVAL);
        }
    }
    // The rating and rotation writes and the waiting turns, each file once.
    let mut written: Vec<PathBuf> = Vec::new();
    for path in cache
        .ratings
        .pending_paths()
        .into_iter()
        .chain(cache.orientations.pending_paths())
        .chain(cache.orientations.waiting_paths())
    {
        if !written.contains(&path) {
            written.push(path);
        }
    }
    let editor = cache.editor.writing.as_ref().map(|(_, path)| path);
    unsaved.pending = written
        .iter()
        .chain(editor)
        .map(|path| file_name(path))
        .collect();
    if let Some(batch) = &cache.editor.batch {
        unsaved
            .pending
            .extend(batch.pending_paths().map(|path| file_name(path)));
    }
    if let Some(done) = cache.take_capture_batch_done() {
        unsaved.failed.extend(
            done.outcomes
                .iter()
                .filter_map(|(path, change, outcome)| outcome.exit_failure(path, change)),
        );
    }
    if let Some(batch) = &cache.capture_batch {
        for row in &batch.rows {
            if let Some(outcome) = &row.outcome {
                unsaved
                    .failed
                    .extend(outcome.exit_failure(&row.path, &row.change));
            } else {
                unsaved.pending.push(file_name(&row.path));
            }
        }
    }
    if let Some(done) = cache.take_matched_run_done() {
        for (path, outcome) in &done.outcomes {
            unsaved.add_matched(path, Some(outcome));
        }
    }
    if let Some(run) = &cache.matched_run {
        for row in &run.rows {
            unsaved.add_matched(&row.path, row.outcome.as_ref());
        }
    }
    unsaved.kept = cache.take_kept_versions();
    unsaved.add_note_lines(
        std::mem::take(&mut cache.note_lines),
        std::mem::take(&mut cache.left_counts),
    );
    unsaved
}

/// The text of the exit message box: at most `UNSAVED_LIST_LIMIT` lines, then how many more. The
/// line for the images not reached is not one of them and always stands last, and the lines of
/// the kept versions, none of which is left out, stand first.
pub(crate) fn unsaved_list_text(unsaved: &UnsavedRatings) -> String {
    let mut lines = unsaved.lines();
    let not_reached = unsaved.not_reached_line().and_then(|_| lines.pop());
    let more = lines.len().saturating_sub(UNSAVED_LIST_LIMIT);
    lines.truncate(UNSAVED_LIST_LIMIT);
    if more > 0 {
        lines.push(editor_text(&EditorText::MoreUnsaved { more }));
    }
    lines.extend(not_reached);
    let kept = unsaved.kept.iter().cloned();
    kept.chain(lines).collect::<Vec<_>>().join("\n")
}

/// The reason in the message for a failed rating write (its texts are in `editor.rs`, T116).
/// Other errors keep their own text.
fn write_error_text(error: WriteError) -> String {
    let reason = match error {
        WriteError::ReadOnly => WriteReason::ReadOnly,
        WriteError::Locked => WriteReason::Locked,
        WriteError::NotWritten(_) => WriteReason::NotWritten,
        WriteError::NoJournal => WriteReason::NoJournal,
        // The metadata worker refuses rating writes while ExifTool is too old or its version
        // could not be read (ADR 0007 §11, D9, T101).
        WriteError::ExifToolTooOld => WriteReason::ExifToolTooOld,
        WriteError::CaptureTimeChanged => WriteReason::CaptureTimeChanged,
        WriteError::Lost(_) => WriteReason::Lost,
        WriteError::ChangedMeanwhile => WriteReason::ChangedMeanwhile,
        WriteError::RemovedMeanwhile => WriteReason::RemovedMeanwhile,
        WriteError::Other(text) => return text,
        WriteError::NotSafe { original, .. } => match original {
            OriginalState::Intact => WriteReason::NotSafeIntact,
            OriginalState::AtBackup(backup) => {
                let name = backup.file_name().map_or_else(
                    || backup.display().to_string(),
                    |name| name.to_string_lossy().into_owned(),
                );
                WriteReason::NotSafeAtBackup { name }
            }
            OriginalState::Replaced => WriteReason::NotSafeReplaced,
        },
    };
    write_reason_text(&reason)
}

/// The file name of `path`, or the whole path when it has none.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

/// "Could not save metadata for <file>: <reason>" (T105).
fn save_failed_text(path: &Path, reason: String) -> String {
    editor_text(&EditorText::SaveFailed {
        file: file_name(path),
        reason,
    })
}

/// The write of `path` kept another program's version of its sidecar as the file `kept`.
pub(crate) fn version_kept_text(path: &Path, kept: &Path) -> String {
    editor_text(&EditorText::VersionKeptOf {
        file: file_name(path),
        kept: file_name(kept),
    })
}

/// A failed write of a matched position. One whose outcome nobody knows may have been written:
/// "Could not save" is said of it only with the text of a lost write, which says so itself.
pub(crate) fn matched_failure_text(
    path: &Path,
    error: &WriteError,
    file: FileAfterFailure,
) -> String {
    if file == FileAfterFailure::NotKnown && !matches!(error, WriteError::Lost(_)) {
        match_gpx_not_known_text(&file_name(path))
    } else {
        save_failed_text(path, write_error_text(error.clone()))
    }
}

/// A notice of the write of `path`, naming the file, for a list of several images.
fn file_notice_text(path: &Path, notice: &WriteNotice) -> String {
    let file = file_name(path);
    editor_text(&match notice {
        WriteNotice::ConflictKept { property } => EditorText::ConflictKept {
            file,
            property: property.clone(),
        },
        WriteNotice::QualifiersKept { property } => EditorText::QualifiersKept {
            file,
            property: property.clone(),
        },
        WriteNotice::Truncated { property } => EditorText::TruncatedInIim {
            file,
            property: property.clone(),
        },
        WriteNotice::IimConvertedToUtf8 => EditorText::IimRewrittenAsUtf8 { file },
        WriteNotice::DigestNotWritten => EditorText::NoDigestWritten { file },
    })
}

pub(crate) fn submit_error(error: SubmitError) -> String {
    match error {
        SubmitError::QueueFull => write_reason_text(&WriteReason::QueueFull),
        SubmitError::Stopped => write_reason_text(&WriteReason::WorkerStopped),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use rawstride_metadata::WriteSetup;
    use rawstride_metadata::edit::EditOptions;
    use rawstride_metadata::journal::Journal;
    use rawstride_metadata::safe_write::{NoImageCheck, Stage};
    use rawstride_metadata::{Rating, RatingChange};
    use std::collections::{HashMap, VecDeque};

    /// The folder of one test's temporary journal (T91), removed when the test ends. It is
    /// declared before the worker, so that the worker is dropped first.
    struct JournalFolder(PathBuf);

    impl JournalFolder {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            Self(std::env::temp_dir().join(format!(
                "rawstride-metadata-journal-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
            )))
        }
    }

    impl Drop for JournalFolder {
        fn drop(&mut self) {
            crate::tests::remove_when_closed(&self.0);
        }
    }

    /// A write setup with `NoImageCheck` and a journal in `folder`; these tests never write.
    fn test_setup(folder: &JournalFolder) -> WriteSetup {
        let folder = &folder.0;
        let journal = Journal::open(folder)
            .unwrap_or_else(|error| panic!("could not open {}: {error}", folder.display()));
        WriteSetup {
            journal,
            checks: std::sync::Arc::new(NoImageCheck),
            options: EditOptions::default(),
            write_processes: 1,
        }
    }

    /// One `move_image` call of `FakeSubmit`: its id, image, target, image extensions and
    /// suffixes (T173).
    type MoveImageCall = (RequestId, PathBuf, PathBuf, Vec<String>, Vec<String>);

    /// One `prepare_delete` call of `FakeSubmit`: its id, images, image extensions and suffixes
    /// (T188).
    type PrepareDeleteCall = (RequestId, Vec<PathBuf>, Vec<String>, Vec<String>);

    /// One `delete_image` call of `FakeSubmit`: its id, image, image extensions and suffixes
    /// (T188).
    type DeleteImageCall = (RequestId, PathBuf, Vec<String>, Vec<String>);

    pub(crate) struct FakeSubmit {
        read_responses: VecDeque<Result<RequestId, SubmitError>>,
        pub(crate) read_attempts: Vec<Vec<PathBuf>>,
        write_attempts: Vec<PathBuf>,
        /// The path and value of every `write_orientation` call (T237).
        orientation_writes: Vec<(PathBuf, u16)>,
        operations: Vec<&'static str>,
        pub(crate) events: VecDeque<WorkerEvent>,
        next_write_id: RequestId,
        /// When set, every accepted write is answered with this result on the next `try_recv`.
        pub(crate) write_result: Option<Result<(), String>>,
        /// The kept file in those answers.
        pub(crate) write_kept: Option<PathBuf>,
        /// The note that every answer of an image's write carries (T730).
        pub(crate) notes: HashMap<PathBuf, WriteNote>,
        /// The images of every `read_metadata` call, with the id each was given.
        metadata_reads: Vec<(RequestId, PathBuf)>,
        /// Why the next `read_metadata` calls are refused, in order (T714).
        pub(crate) metadata_refusals: VecDeque<SubmitError>,
        focus_reads: Vec<PathBuf>,
        focus_responses: VecDeque<Result<RequestId, SubmitError>>,
        crop_reads: Vec<PathBuf>,
        crop_responses: VecDeque<Result<RequestId, SubmitError>>,
        camera_reads: Vec<PathBuf>,
        camera_responses: VecDeque<Result<RequestId, SubmitError>>,
        filter_reads: Vec<(RequestId, Vec<PathBuf>)>,
        pub(crate) position_reads: Vec<(RequestId, Vec<PathBuf>, PositionsCancel)>,
        pub(crate) times_reads: Vec<(RequestId, Vec<PathBuf>, PositionsCancel)>,
        /// Why the next `read_times_and_positions` calls are refused, in order.
        pub(crate) times_refusals: VecDeque<SubmitError>,
        next_metadata_id: RequestId,
        /// The image and edits of every `write_edits` call, with the id each was given.
        pub(crate) edits_writes: Vec<(RequestId, PathBuf, Vec<Edit>)>,
        next_edits_id: RequestId,
        /// The image and template of every `apply_template` call, with the id each was given from
        /// the same count as `write_edits` (T302).
        template_writes: Vec<(RequestId, PathBuf, TemplateFile)>,
        capture_writes: Vec<(RequestId, PathBuf, CaptureTimeChange)>,
        /// When set, editor, template and capture-time writes share this limit of accepted writes.
        pub(crate) edits_capacity: Option<usize>,
        /// When set, editor, template and capture-time writes and rating and rotation writes share
        /// this limit of accepted writes (T392).
        shared_capacity: Option<usize>,
        /// When true, editor, template and capture-time writes answer `Stopped`.
        pub(crate) edits_stopped: bool,
        /// The image, target, image extensions and suffixes of every `move_image` call, with the
        /// id each was given (T173).
        move_images: Vec<MoveImageCall>,
        /// The files of every `move_back` call, with the id each was given (T173).
        move_backs: Vec<(RequestId, Vec<Moved>)>,
        next_move_id: RequestId,
        /// Every `prepare_delete` call, with the id each was given (T188).
        prepare_deletes: Vec<PrepareDeleteCall>,
        /// Every `delete_image` call, with the id each was given (T188).
        delete_images: Vec<DeleteImageCall>,
        next_delete_id: RequestId,
    }

    #[test]
    fn positions_read_accumulates_progress_and_can_be_taken_after_finish() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let images = vec![PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
        cache
            .request_positions(&mut worker, images.clone())
            .unwrap();
        let read = cache.positions_read().unwrap();
        assert_eq!(read.images, images);
        assert_eq!((read.done, read.total, read.finished), (0, 2, false));
        let id = worker.position_reads[0].0;
        let results = [
            (images[0].clone(), Ok((None, true, None))),
            (images[1].clone(), Err("unreadable image".into())),
        ];
        for (index, result) in results.iter().enumerate() {
            worker.events.push_back(WorkerEvent::PositionsRead {
                id,
                results: vec![result.clone()],
                done: index + 1,
                total: 2,
            });
            assert!(cache.poll(&mut worker).is_empty());
            let read = cache.positions_read().unwrap();
            assert_eq!(read.results, results[..=index]);
            assert_eq!(
                (read.done, read.total, read.finished),
                (index + 1, 2, false)
            );
            assert!(cache.take_positions().is_none());
        }
        worker.events.push_back(WorkerEvent::PositionsFinished {
            id,
            cancelled: false,
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.positions_read().unwrap().finished);
        assert_eq!(cache.take_positions().unwrap(), results);
        assert!(cache.positions_read().is_none());
    }

    #[test]
    fn positions_read_refuses_a_second_request_until_cancel_and_ignores_old_events() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let images = vec![PathBuf::from("a.jpg")];
        cache
            .request_positions(&mut worker, images.clone())
            .unwrap();
        assert_eq!(worker.position_reads[0].1, images);
        assert_eq!(
            cache.request_positions(&mut worker, images.clone()),
            Err(SubmitError::QueueFull)
        );
        assert_eq!(worker.position_reads.len(), 1);
        let (old_id, _, cancel) = &worker.position_reads[0];
        let (old_id, cancel) = (*old_id, cancel.clone());
        cache.cancel_positions();
        assert!(cancel.is_cancelled());
        assert!(cache.positions_read().is_none());

        cache
            .request_positions(&mut worker, images.clone())
            .unwrap();
        let (new_id, _, new_cancel) = worker.position_reads[1].clone();
        assert_ne!(new_id, old_id);
        worker.events.extend([
            WorkerEvent::PositionsRead {
                id: old_id,
                results: vec![(images[0].clone(), Ok((None, true, None)))],
                done: 1,
                total: 1,
            },
            WorkerEvent::PositionsFinished {
                id: old_id,
                cancelled: true,
            },
        ]);
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!new_cancel.is_cancelled());
        let read = cache.positions_read().unwrap();
        assert_eq!((read.done, read.total, read.finished), (0, 1, false));
        assert!(read.results.is_empty());
    }

    #[test]
    fn positions_read_reports_remaining_images_on_disconnect() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let images = vec![PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
        cache
            .request_positions(&mut worker, images.clone())
            .unwrap();
        let id = worker.position_reads[0].0;
        let first = (images[0].clone(), Ok((None, false, None)));
        cache.apply(
            WorkerEvent::PositionsRead {
                id,
                results: vec![first.clone()],
                done: 1,
                total: 2,
            },
            &mut Vec::new(),
        );
        cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
        assert_eq!(
            cache.take_positions().unwrap(),
            [
                first,
                (images[1].clone(), Err(submit_error(SubmitError::Stopped)))
            ]
        );
    }

    // --- The read of the Match GPX Track window (ADR 0028 L7, T679) ---

    fn time_read(path: &Path) -> TimeAndPositionRead {
        let held = rawstride_metadata::TimeAndPosition {
            capture_time: None,
            position: rawstride_metadata::ImagePosition::Missing,
        };
        (path.to_owned(), Ok(held))
    }

    fn times_part(id: RequestId, images: &[&PathBuf]) -> WorkerEvent {
        WorkerEvent::TimesAndPositionsRead {
            id,
            results: images.iter().map(|path| time_read(path)).collect(),
            done: images.len(),
            total: images.len(),
        }
    }

    fn times_paths(cache: &mut MetadataCache) -> (Vec<PathBuf>, bool) {
        let (results, ended) = cache.take_times_read();
        (results.into_iter().map(|(path, _)| path).collect(), ended)
    }

    #[test]
    fn the_times_read_is_given_part_by_part_beside_a_position_read() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let images = ["a.jpg", "b.jpg"].map(PathBuf::from);
        cache
            .request_positions(&mut worker, images.to_vec())
            .unwrap();
        cache.start_times_read(images.to_vec());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.times_reads.len(), 1);
        assert_eq!(worker.times_reads[0].1, images);
        assert_eq!(times_paths(&mut cache), (vec![], false));

        let id = worker.times_reads[0].0;
        for image in &images {
            worker.events.push_back(times_part(id, &[image]));
            assert!(cache.poll(&mut worker).is_empty());
            assert_eq!(times_paths(&mut cache), (vec![image.clone()], false));
        }
        worker
            .events
            .push_back(WorkerEvent::TimesAndPositionsFinished {
                id,
                cancelled: false,
            });
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(times_paths(&mut cache), (vec![], true));
        // It is sent once, and the position read of the other commands is as it was.
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.times_reads.len(), 1);
        assert!(!cache.positions_read().unwrap().finished);
        assert!(!worker.position_reads[0].2.is_cancelled());
    }

    #[test]
    fn a_times_read_waits_for_room_in_the_queue_and_ends_when_the_worker_stops() {
        let images = vec![PathBuf::from("a.jpg")];
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        worker
            .times_refusals
            .extend([SubmitError::QueueFull, SubmitError::QueueFull]);
        cache.start_times_read(images.clone());
        for _ in 0..2 {
            assert!(cache.poll(&mut worker).is_empty());
            assert!(worker.times_reads.is_empty());
            assert_eq!(times_paths(&mut cache), (vec![], false));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.times_reads[0].1, images);

        // Stopped after the read was sent: what had come is still given.
        let id = worker.times_reads[0].0;
        cache.apply(times_part(id, &[&images[0]]), &mut Vec::new());
        cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
        assert_eq!(times_paths(&mut cache), (images.clone(), true));

        // Stopped before it was sent.
        cache.start_times_read(images.clone());
        cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
        assert_eq!(times_paths(&mut cache), (vec![], true));
        cache.start_times_read(images);
        worker.times_refusals.push_back(SubmitError::Stopped);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(times_paths(&mut cache), (vec![], true));
        assert_eq!(worker.times_reads.len(), 1);

        // Nothing to read.
        cache.start_times_read(Vec::new());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(times_paths(&mut cache), (vec![], true));
        assert_eq!(worker.times_reads.len(), 1);
    }

    #[test]
    fn a_stopped_times_read_throws_its_late_answers_away_also_for_the_next_one() {
        let image = PathBuf::from("a.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        cache.start_times_read(vec![image.clone()]);
        assert!(cache.poll(&mut worker).is_empty());
        cache.stop_times_read();
        assert!(worker.times_reads[0].2.is_cancelled());

        cache.start_times_read(vec![image.clone()]);
        assert!(cache.poll(&mut worker).is_empty());
        let (old, new) = (worker.times_reads[0].0, worker.times_reads[1].0);
        worker.events.extend([
            times_part(old, &[&image]),
            WorkerEvent::TimesAndPositionsFinished {
                id: old,
                cancelled: true,
            },
        ]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(times_paths(&mut cache), (vec![], false));
        assert!(!worker.times_reads[1].2.is_cancelled());

        worker.events.push_back(times_part(new, &[&image]));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(times_paths(&mut cache), (vec![image.clone()], false));

        // Stopped while it waits for room: it is never sent.
        worker.times_refusals.push_back(SubmitError::QueueFull);
        cache.start_times_read(vec![image]);
        assert!(cache.poll(&mut worker).is_empty());
        cache.stop_times_read();
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.times_reads.len(), 2);
    }

    #[test]
    fn a_rating_that_waits_is_sent_before_the_times_read() {
        let path = PathBuf::from("rawstride-times-order.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        cache.set_rating(&path, RatingKey::Stars(4)).unwrap();
        cache.start_times_read(vec![path]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.operations, ["write", "read_times_and_positions"]);
    }

    #[test]
    fn closing_the_program_stops_the_times_read_before_it_waits_for_a_rating_behind_it() {
        let path = std::env::current_dir().unwrap().join("exit-times.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        cache.start_times_read(vec![path.clone()]);
        assert!(cache.poll(&mut worker).is_empty());
        cache.set_rating(&path, RatingKey::Stars(4)).unwrap();
        worker.write_result = Some(Ok(()));
        let cancel = worker.times_reads[0].2.clone();
        let mut asked = 0;

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || {
                asked += 1;
                assert!(cancel.is_cancelled(), "the wait began before the stop");
                Instant::now()
            },
            |_| {},
        );

        assert!(asked > 0);
        assert!(unsaved.is_empty(), "{unsaved:?}");
        assert_eq!(worker.write_attempts, [path]);
    }

    #[test]
    fn filter_read_accepts_only_the_outstanding_request() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let paths = vec![PathBuf::from("a.jpg")];
        cache
            .request_filter_values(&mut worker, paths.clone())
            .unwrap();
        let id = worker.filter_reads[0].0;
        assert!(matches!(
            cache.request_filter_values(&mut worker, paths.clone()),
            Err(SubmitError::QueueFull)
        ));
        assert_eq!(worker.filter_reads, [(id, paths.clone())]);
        let values = vec![(paths[0].clone(), Ok(FilterValues::default()))];
        cache.apply(
            WorkerEvent::FilterValuesRead {
                id: id + 1,
                values: values.clone(),
            },
            &mut Vec::new(),
        );
        assert!(cache.filter_read_in_flight());
        assert!(cache.take_filter_answers().is_empty());
        cache.apply(
            WorkerEvent::FilterValuesRead {
                id,
                values: values.clone(),
            },
            &mut Vec::new(),
        );
        assert!(!cache.filter_read_in_flight());
        assert_eq!(cache.take_filter_answers(), values);
        assert!(cache.take_filter_answers().is_empty());
        assert!(cache.request_filter_values(&mut worker, paths).is_ok());
    }

    #[test]
    fn filter_disconnect_returns_each_sent_path() {
        let paths = vec![PathBuf::from("a.jpg"), PathBuf::from("b.jpg")];
        let mut cache = MetadataCache::default();
        cache
            .request_filter_values(&mut FakeSubmit::new([]), paths.clone())
            .unwrap();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
        assert!(!cache.filter_read_in_flight());
        assert_eq!(
            cache.take_filter_answers(),
            paths
                .into_iter()
                .map(|p| (p, Err(submit_error(SubmitError::Stopped))))
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn focus_point_request_and_answer_use_the_requested_path() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = Path::new("image.ARW");
        let id = 42;
        worker.focus_responses.push_back(Ok(id));
        // Start the wait in the past so the public request can submit without sleeping.
        cache
            .focus_points
            .request(&[image], Instant::now() - INSPECTOR_READ_DELAY, |_| {
                unreachable!("the delay just began")
            });
        assert_eq!(
            cache.focus_point_request(&[image], &mut worker),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(worker.focus_reads, [image]);

        let mut failures = Vec::new();
        let event_path = PathBuf::from("another.ARW");
        cache.apply(
            WorkerEvent::FocusPointRead {
                id,
                path: event_path.clone(),
                result: Ok(None),
            },
            &mut failures,
        );
        assert_eq!(cache.focus_point(image), Some(FocusAnswer::NoPoint));
        assert_eq!(cache.focus_point(&event_path), None);
        assert!(failures.is_empty());
    }

    #[test]
    fn disconnected_worker_fails_the_focus_point_read_in_flight() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = Path::new("image.arw");
        cache
            .focus_points
            .request(&[image], Instant::now() - INSPECTOR_READ_DELAY, |_| {
                unreachable!("the delay just began")
            });
        cache.focus_point_request(&[image], &mut worker);
        assert_eq!(worker.focus_reads, [image]);
        assert_eq!(cache.focus_point(image), None);

        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert_eq!(cache.focus_point(image), Some(FocusAnswer::Failed));
    }

    #[test]
    fn editor_crop_retries_full_queue_and_uses_the_submitted_path() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        worker.crop_responses = VecDeque::from([Err(SubmitError::QueueFull), Ok(42)]);
        let a = Path::new("a.ARW");
        let other = PathBuf::from("other.jpg");
        let paths = [Some(a), None];
        let now = Instant::now();
        let due = now + INSPECTOR_READ_DELAY;
        assert_eq!(
            cache.editor_crop_request(paths, now, &mut worker),
            Some(INSPECTOR_READ_DELAY)
        );
        assert_eq!(
            cache.editor_crop_request(paths, due, &mut worker),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        cache.editor_crop_request(paths, due, &mut worker);
        assert_eq!(worker.crop_reads, [a]);
        let retry = due + INSPECTOR_POLL_INTERVAL;
        cache.editor_crop_request(paths, retry, &mut worker);
        assert_eq!(worker.crop_reads, [a, a]);
        worker.events.push_back(WorkerEvent::EditorCropRead {
            id: 42,
            path: other.clone(),
            result: Ok(None),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.editor_crop(a), Some(CropAnswer::NoCrop));
        assert_eq!(cache.editor_crop(&other), None);
        assert_eq!(cache.editor_crop_request(paths, retry, &mut worker), None);
    }

    #[test]
    fn crop_invalidation_drops_both_sessions_and_rejects_late_answers() {
        for reply_before_new in [true, false] {
            let mut cache = MetadataCache::default();
            let mut worker = FakeSubmit::new([]);
            worker.crop_responses = VecDeque::from([Ok(1), Ok(2), Ok(3)]);
            let [a, b] = ["a.ARW", "b.jpg"].map(Path::new);
            let mut now = Instant::now();
            cache.editor_crop_request([Some(a), Some(b)], now, &mut worker);
            now += INSPECTOR_READ_DELAY;
            cache.editor_crop_request([Some(a), Some(b)], now, &mut worker);
            worker.events.push_back(WorkerEvent::EditorCropRead {
                id: 2,
                path: b.to_owned(),
                result: Ok(None),
            });
            cache.poll(&mut worker);
            assert_eq!(cache.editor_crop(b), Some(CropAnswer::NoCrop));

            // Toggling off and reloading both invalidate the current and held sessions.
            cache.invalidate_editor_crops();
            assert_eq!(cache.editor_crop(b), None);
            assert!(cache.editor_crop_reads_pending());
            assert_eq!(
                cache.editor_crop_request([Some(a), None], now, &mut worker),
                Some(INSPECTOR_POLL_INTERVAL)
            );
            now += INSPECTOR_READ_DELAY;
            cache.editor_crop_request([Some(a), None], now, &mut worker);
            assert_eq!(worker.crop_reads, [a, b, a]);
            let old = WorkerEvent::EditorCropRead {
                id: 1,
                path: a.to_owned(),
                result: Ok(None),
            };
            if reply_before_new {
                worker.events.push_back(old);
                cache.poll(&mut worker);
                assert_eq!(cache.editor_crop(a), None);
            }
            worker.events.push_back(WorkerEvent::EditorCropRead {
                id: 3,
                path: a.to_owned(),
                result: Err("bad crop".to_owned()),
            });
            if !reply_before_new {
                worker.events.push_back(WorkerEvent::EditorCropRead {
                    id: 1,
                    path: a.to_owned(),
                    result: Ok(None),
                });
            }
            cache.poll(&mut worker);
            assert_eq!(cache.editor_crop(a), Some(CropAnswer::Failed));
            assert!(!cache.editor_crop_reads_pending());
        }
    }

    #[test]
    fn disconnected_worker_fails_unanswered_crops_and_keeps_known_answers() {
        for first_answered in [true, false] {
            let mut cache = MetadataCache::default();
            let mut worker = FakeSubmit::new([]);
            worker.crop_responses.push_back(Ok(7));
            let [a, b, c] = ["a.ARW", "b.jpg", "c.RW2"].map(Path::new);
            let now = Instant::now();
            cache.editor_crop_request([Some(a), None], now, &mut worker);
            let due = now + INSPECTOR_READ_DELAY;
            cache.editor_crop_request([Some(a), Some(b)], due, &mut worker);
            if first_answered {
                worker.events.push_back(WorkerEvent::EditorCropRead {
                    id: 7,
                    path: a.to_owned(),
                    result: Ok(None),
                });
                cache.poll(&mut worker);
            }
            cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
            let expected = if first_answered {
                CropAnswer::NoCrop
            } else {
                CropAnswer::Failed
            };
            assert_eq!(cache.editor_crop(a), Some(expected));
            assert_eq!(cache.editor_crop(b), Some(CropAnswer::Failed));
            assert!(!cache.editor_crop_reads_pending());
            assert_eq!(
                cache.editor_crop_request([Some(a), Some(b)], due, &mut worker),
                None
            );
            assert_eq!(
                cache.editor_crop_request([Some(a), Some(c)], due, &mut worker),
                Some(Duration::ZERO)
            );
            assert_eq!(cache.editor_crop(c), Some(CropAnswer::Failed));
            assert_eq!(
                cache.editor_crop_request([Some(a), Some(c)], due, &mut worker),
                None
            );
            assert_eq!(worker.crop_reads, [a]);
        }
    }

    fn send_camera_read(
        cache: &mut MetadataCache,
        worker: &mut FakeSubmit,
        image: &Path,
        id: RequestId,
    ) {
        worker.camera_responses.push_back(Ok(id));
        assert_eq!(
            cache.camera_data.request(
                &[image],
                Instant::now() - INSPECTOR_READ_DELAY,
                |_| unreachable!("the delay just began"),
            ),
            Some(INSPECTOR_READ_DELAY)
        );
        assert_eq!(
            cache.camera_data_request(&[image], worker),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        assert_eq!(
            worker.camera_reads.last().map(PathBuf::as_path),
            Some(image)
        );
    }

    fn answer_camera_read(cache: &mut MetadataCache, image: &Path, id: RequestId) {
        let mut failures = Vec::new();
        cache.apply(
            WorkerEvent::CameraDataRead {
                id,
                path: image.to_path_buf(),
                result: Ok(rawstride_metadata::CameraData::default()),
            },
            &mut failures,
        );
        assert!(failures.is_empty());
    }

    #[test]
    fn camera_data_request_and_answer_use_the_requested_path() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = Path::new("camera.jpg");
        send_camera_read(&mut cache, &mut worker, image, 42);
        assert_eq!(worker.camera_reads, [image]);
        assert!(cache.camera_data(image).is_none());
        let other = Path::new("another.jpg");
        answer_camera_read(&mut cache, other, 42);
        assert_eq!(
            cache.camera_data(image),
            Some(&CameraAnswer::Read(Arc::default()))
        );
        assert!(cache.camera_data(other).is_none());
    }

    #[test]
    fn each_metadata_write_answer_refreshes_camera_data() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = Path::new("camera.jpg");
        send_camera_read(&mut cache, &mut worker, image, 42);
        answer_camera_read(&mut cache, image, 42);
        for (index, write) in [
            WorkerEvent::RatingWritten {
                id: 1,
                path: image.into(),
                change: RatingChange::of_both(Rating::default()),
                result: Ok(()),
                kept: None,
                met_other: false,
                note: None,
            },
            WorkerEvent::OrientationWritten {
                id: 2,
                path: image.into(),
                orientation: 8,
                result: Ok(()),
                kept: None,
                met_other: false,
                note: None,
            },
            edits_written(3, image, Err(WriteError::Locked)),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(
                cache.camera_data_request(&[image], &mut worker),
                Some(Duration::ZERO)
            );
            assert_eq!(cache.camera_data_request(&[image], &mut worker), None);
            cache.apply(write, &mut Vec::new());
            assert!(matches!(
                cache.camera_data(image),
                Some(CameraAnswer::Read(_))
            ));
            let id = 43 + index as RequestId;
            send_camera_read(&mut cache, &mut worker, image, id);
            answer_camera_read(&mut cache, image, id);
        }
        assert_eq!(worker.camera_reads, [image; 4]);
    }

    #[test]
    fn camera_data_is_cleared_on_folder_change_or_reload() {
        for reload in [false, true] {
            let mut cache = MetadataCache::default();
            let mut worker = FakeSubmit::new([]);
            let image = image_path("camera-data.jpg");
            let other = image_path("other-camera-data.jpg");
            cache.begin_load(vec![image.clone()], &mut worker).unwrap();
            send_camera_read(&mut cache, &mut worker, &image, 42);
            answer_camera_read(&mut cache, &image, 42);
            cache.begin_load(vec![image.clone()], &mut worker).unwrap();
            assert!(cache.camera_data(&image).is_some());
            if reload {
                cache
                    .begin_reload(vec![image.clone()], &mut worker)
                    .unwrap();
            } else {
                cache.begin_load(vec![other], &mut worker).unwrap();
            }
            assert!(cache.camera_data(&image).is_none());
        }
    }

    #[test]
    fn forget_deleted_removes_camera_data() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = image_path("deleted-camera-data.jpg");
        cache.begin_load(vec![image.clone()], &mut worker).unwrap();
        send_camera_read(&mut cache, &mut worker, &image, 42);
        answer_camera_read(&mut cache, &image, 42);
        cache.forget_deleted(std::slice::from_ref(&image));
        assert!(cache.camera_data(&image).is_none());
    }

    #[test]
    fn disconnected_worker_fails_the_camera_data_read_in_flight() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let image = Path::new("camera.jpg");
        send_camera_read(&mut cache, &mut worker, image, 42);
        cache.drain(|| Err(TryRecvError::Disconnected), &mut Vec::new());
        assert_eq!(
            cache.camera_data(image),
            Some(&CameraAnswer::Failed(submit_error(SubmitError::Stopped))),
        );
    }

    impl FakeSubmit {
        pub(crate) fn new(
            read_responses: impl IntoIterator<Item = Result<RequestId, SubmitError>>,
        ) -> Self {
            Self {
                read_responses: read_responses.into_iter().collect(),
                read_attempts: Vec::new(),
                write_attempts: Vec::new(),
                orientation_writes: Vec::new(),
                operations: Vec::new(),
                events: VecDeque::new(),
                next_write_id: 100,
                write_result: None,
                write_kept: None,
                notes: HashMap::new(),
                metadata_reads: Vec::new(),
                focus_reads: Vec::new(),
                focus_responses: VecDeque::new(),
                crop_reads: Vec::new(),
                crop_responses: VecDeque::new(),
                camera_reads: Vec::new(),
                camera_responses: VecDeque::new(),
                filter_reads: Vec::new(),
                position_reads: Vec::new(),
                times_reads: Vec::new(),
                times_refusals: VecDeque::new(),
                metadata_refusals: VecDeque::new(),
                next_metadata_id: 500,
                edits_writes: Vec::new(),
                next_edits_id: 900,
                template_writes: Vec::new(),
                capture_writes: Vec::new(),
                edits_capacity: None,
                shared_capacity: None,
                edits_stopped: false,
                move_images: Vec::new(),
                move_backs: Vec::new(),
                next_move_id: 1300,
                prepare_deletes: Vec::new(),
                delete_images: Vec::new(),
                next_delete_id: 1700,
            }
        }

        /// The id of an accepted editor, template or capture-time write, or why it is refused.
        fn accept_write(&mut self) -> Result<RequestId, SubmitError> {
            if self.edits_stopped {
                return Err(SubmitError::Stopped);
            }
            let accepted =
                self.edits_writes.len() + self.template_writes.len() + self.capture_writes.len();
            if self
                .edits_capacity
                .is_some_and(|capacity| accepted >= capacity)
            {
                return Err(SubmitError::QueueFull);
            }
            if self.shared_full() {
                return Err(SubmitError::QueueFull);
            }
            let id = self.next_edits_id;
            self.next_edits_id += 1;
            Ok(id)
        }

        /// Whether `shared_capacity` is set and its writes have filled it (T392).
        fn shared_full(&self) -> bool {
            let accepted = self.edits_writes.len()
                + self.template_writes.len()
                + self.capture_writes.len()
                + self.write_attempts.len()
                + self.orientation_writes.len();
            self.shared_capacity
                .is_some_and(|capacity| accepted >= capacity)
        }
    }

    impl RatingWriter for FakeSubmit {
        fn write_rating(
            &mut self,
            path: PathBuf,
            change: RatingChange,
        ) -> Result<RequestId, SubmitError> {
            if self.shared_full() {
                return Err(SubmitError::QueueFull);
            }
            self.operations.push("write");
            self.write_attempts.push(path.clone());
            let id = self.next_write_id;
            self.next_write_id += 1;
            if let Some(result) = self.write_result.clone() {
                self.events.push_back(WorkerEvent::RatingWritten {
                    id,
                    path,
                    change,
                    result: result.map_err(WriteError::Other),
                    kept: self.write_kept.clone(),
                    met_other: self.write_kept.is_some(),
                    note: None,
                });
            }
            Ok(id)
        }
    }

    /// Answers as `write_rating` does (T237).
    impl OrientationWriter for FakeSubmit {
        fn write_orientation(
            &mut self,
            path: PathBuf,
            orientation: u16,
        ) -> Result<RequestId, SubmitError> {
            if self.shared_full() {
                return Err(SubmitError::QueueFull);
            }
            self.operations.push("write_orientation");
            self.orientation_writes.push((path.clone(), orientation));
            let id = self.next_write_id;
            self.next_write_id += 1;
            if let Some(result) = self.write_result.clone() {
                self.events.push_back(WorkerEvent::OrientationWritten {
                    id,
                    path,
                    orientation,
                    result: result.map_err(WriteError::Other),
                    kept: self.write_kept.clone(),
                    met_other: self.write_kept.is_some(),
                    note: None,
                });
            }
            Ok(id)
        }
    }

    impl MetadataSubmit for FakeSubmit {
        fn write_capture_time(
            &mut self,
            image: PathBuf,
            change: CaptureTimeChange,
        ) -> Result<RequestId, SubmitError> {
            let id = self.accept_write()?;
            self.capture_writes.push((id, image, change));
            Ok(id)
        }

        fn read_ratings(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError> {
            self.operations.push("read");
            self.read_attempts.push(images);
            self.read_responses
                .pop_front()
                .unwrap_or(Err(SubmitError::QueueFull))
        }

        /// Counts among the `read_ratings` calls.
        fn read_rating_again(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
            self.read_ratings(vec![image])
        }

        fn read_metadata(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
            self.operations.push("read_metadata");
            if let Some(refusal) = self.metadata_refusals.pop_front() {
                return Err(refusal);
            }
            let id = self.next_metadata_id;
            self.next_metadata_id += 1;
            self.metadata_reads.push((id, image));
            Ok(id)
        }

        fn read_focus_point(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
            self.focus_reads.push(image);
            self.focus_responses.pop_front().unwrap_or_else(|| {
                let id = self.next_metadata_id;
                self.next_metadata_id += 1;
                Ok(id)
            })
        }

        fn read_editor_crop(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
            self.crop_reads.push(image);
            self.crop_responses.pop_front().unwrap_or_else(|| {
                let id = self.next_metadata_id;
                self.next_metadata_id += 1;
                Ok(id)
            })
        }

        fn read_camera_data(&mut self, image: PathBuf) -> Result<RequestId, SubmitError> {
            self.camera_reads.push(image);
            self.camera_responses.pop_front().unwrap_or_else(|| {
                let id = self.next_metadata_id;
                self.next_metadata_id += 1;
                Ok(id)
            })
        }

        fn read_filter_values(&mut self, images: Vec<PathBuf>) -> Result<RequestId, SubmitError> {
            let id = self.next_metadata_id;
            self.next_metadata_id += 1;
            self.filter_reads.push((id, images));
            Ok(id)
        }

        fn read_positions(
            &mut self,
            images: Vec<PathBuf>,
        ) -> Result<(RequestId, PositionsCancel), SubmitError> {
            let id = self.next_metadata_id;
            self.next_metadata_id += 1;
            let cancel = PositionsCancel::default();
            self.position_reads.push((id, images, cancel.clone()));
            Ok((id, cancel))
        }

        fn read_times_and_positions(
            &mut self,
            images: Vec<PathBuf>,
        ) -> Result<(RequestId, PositionsCancel), SubmitError> {
            self.operations.push("read_times_and_positions");
            if let Some(refusal) = self.times_refusals.pop_front() {
                return Err(refusal);
            }
            let id = self.next_metadata_id;
            self.next_metadata_id += 1;
            let cancel = PositionsCancel::default();
            self.times_reads.push((id, images, cancel.clone()));
            Ok((id, cancel))
        }

        fn write_edits(
            &mut self,
            image: PathBuf,
            edits: Vec<Edit>,
        ) -> Result<RequestId, SubmitError> {
            let id = self.accept_write()?;
            self.operations.push("write_edits");
            self.edits_writes.push((id, image, edits));
            Ok(id)
        }

        fn apply_template(
            &mut self,
            image: PathBuf,
            template: TemplateFile,
        ) -> Result<RequestId, SubmitError> {
            let id = self.accept_write()?;
            self.operations.push("apply_template");
            self.template_writes.push((id, image, template));
            Ok(id)
        }

        fn move_image(
            &mut self,
            image: PathBuf,
            target: PathBuf,
            image_extensions: Vec<String>,
            suffixes: Vec<String>,
        ) -> Result<RequestId, SubmitError> {
            self.operations.push("move_image");
            let id = self.next_move_id;
            self.next_move_id += 1;
            self.move_images
                .push((id, image, target, image_extensions, suffixes));
            Ok(id)
        }

        fn move_back(&mut self, moved: Vec<Moved>) -> Result<RequestId, SubmitError> {
            self.operations.push("move_back");
            let id = self.next_move_id;
            self.next_move_id += 1;
            self.move_backs.push((id, moved));
            Ok(id)
        }

        fn prepare_delete(
            &mut self,
            images: Vec<PathBuf>,
            image_extensions: Vec<String>,
            suffixes: Vec<String>,
        ) -> Result<RequestId, SubmitError> {
            self.operations.push("prepare_delete");
            let id = self.next_delete_id;
            self.next_delete_id += 1;
            self.prepare_deletes
                .push((id, images, image_extensions, suffixes));
            Ok(id)
        }

        fn delete_image(
            &mut self,
            image: PathBuf,
            image_extensions: Vec<String>,
            suffixes: Vec<String>,
        ) -> Result<RequestId, SubmitError> {
            self.operations.push("delete_image");
            let id = self.next_delete_id;
            self.next_delete_id += 1;
            self.delete_images
                .push((id, image, image_extensions, suffixes));
            Ok(id)
        }

        fn try_recv(&mut self) -> Result<WorkerEvent, TryRecvError> {
            let mut event = self.events.pop_front().ok_or(TryRecvError::Empty)?;
            if let WorkerEvent::RatingWritten { path, note, .. }
            | WorkerEvent::OrientationWritten { path, note, .. }
            | WorkerEvent::CaptureTimeWritten { path, note, .. }
            | WorkerEvent::EditsWritten { path, note, .. } = &mut event
                && let Some(own) = self.notes.get(path)
            {
                *note = Some(own.clone());
            }
            Ok(event)
        }
    }

    #[test]
    fn metadata_cache_uses_absolute_paths_and_starts_loading() {
        let journal = JournalFolder::new();
        let program =
            std::env::temp_dir().join(format!("rawstride-missing-exiftool-{}", std::process::id()));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(&journal)),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        assert!(files[0].is_absolute());
        assert!(cache.is_loading(Some(&files[0])));
        assert!(!cache.is_error(Some(&files[0])));
        assert_eq!(
            cache.notice(Some(&files[0])).as_deref(),
            Some("Reading metadata…")
        );
    }

    #[test]
    fn metadata_state_queries_are_false_for_unsupported_files_and_missing_paths() {
        let journal = JournalFolder::new();
        let program =
            std::env::temp_dir().join(format!("rawstride-unsupported-{}", std::process::id()));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(&journal)),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("notes.txt")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };

        assert!(!cache.is_loading(Some(&files[0])));
        assert!(!cache.is_error(Some(&files[0])));
        assert!(!cache.is_loading(None));
        assert!(!cache.is_error(None));
        assert_eq!(
            cache.notice(Some(&files[0])).as_deref(),
            Some(UNSUPPORTED_TEXT)
        );
    }

    #[test]
    fn disconnected_worker_turns_loading_into_an_english_error() {
        let journal = JournalFolder::new();
        let program =
            std::env::temp_dir().join(format!("rawstride-stopped-worker-{}", std::process::id()));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(&journal)),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(
            vec![PathBuf::from("photo.ARW"), PathBuf::from("notes.txt")],
            &mut worker,
        ) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert!(failures.is_empty());
        assert!(!cache.is_loading(Some(&files[0])));
        assert!(cache.is_error(Some(&files[0])));
        assert_eq!(
            cache.notice(Some(&files[0])).as_deref(),
            Some("Metadata error: metadata writing has stopped")
        );
        assert_eq!(
            cache.notice(Some(&files[1])).as_deref(),
            Some(UNSUPPORTED_TEXT),
            "entries that were not loading keep their state"
        );
    }

    #[test]
    fn ratings_survive_loading_another_folder() {
        let journal = JournalFolder::new();
        let program =
            std::env::temp_dir().join(format!("rawstride-preserved-rating-{}", std::process::id()));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(&journal)),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let mut cache = MetadataCache::default();
        let old_path = std::env::temp_dir().join("rawstride-preserved.ARW");
        if let Err(error) = cache.begin_load(vec![old_path.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        if let Err(error) = cache.ratings.set(&old_path, rawstride::RatingKey::Stars(3)) {
            panic!("supported rating path should be accepted: {error}");
        }
        if let Err(error) = cache.begin_load(vec![PathBuf::from("notes.txt")], &mut worker) {
            panic!("current directory should be available: {error}");
        }

        assert_eq!(
            cache
                .ratings
                .shown(&old_path)
                .and_then(|rating| rating.stars),
            Some(3)
        );
    }

    #[test]
    fn rating_summary_uses_the_english_rating_text() {
        let journal = JournalFolder::new();
        let program =
            std::env::temp_dir().join(format!("rawstride-rating-summary-{}", std::process::id()));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(&journal)),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let mut cache = MetadataCache::default();
        let path = std::env::temp_dir().join("rawstride-summary.ARW");
        let files = match cache.begin_load(vec![path.clone()], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        let Some(id) = cache.load_request else {
            panic!("supported image should queue a metadata read");
        };
        let mut failures = Vec::new();
        cache.apply(
            WorkerEvent::RatingsRead {
                id,
                result: Ok(HashMap::from([(
                    files[0].clone(),
                    Rating {
                        stars: Some(3),
                        label: Some("Red".to_owned()),
                    },
                )])),
                orientations: HashMap::new(),
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            },
            &mut failures,
        );

        assert!(failures.is_empty());
        assert_eq!(cache.notice(Some(&files[0])), None);
        assert_eq!(
            cache.rating_summary(Some(&files[0])).as_deref(),
            Some("Rating: 3 stars, Red")
        );
    }

    #[test]
    fn queue_full_read_keeps_images_loading_without_an_error_notice() {
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull)]);
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };

        assert!(cache.is_loading(Some(&files[0])));
        assert!(!cache.is_error(Some(&files[0])));
        assert_eq!(
            cache.notice(Some(&files[0])).as_deref(),
            Some("Reading metadata…")
        );
        assert_eq!(cache.pending_read, Some(files));
    }

    #[test]
    fn pending_read_is_retried_and_its_result_marks_images_ready() {
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull), Ok(7)]);
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };

        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.load_request, Some(7));
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 7,
            result: Ok(HashMap::new()),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.is_loading(Some(&files[0])));
        assert!(!cache.is_error(Some(&files[0])));
        assert_eq!(cache.notice(Some(&files[0])), None);
    }

    /// Two images for the orientation tests (T232): absolute, supported paths.
    fn orientation_files() -> (PathBuf, PathBuf) {
        let folder = std::env::temp_dir();
        (
            folder.join("rawstride-orientation-a.ARW"),
            folder.join("rawstride-orientation-b.ARW"),
        )
    }

    /// A load of `files` and its read with `result` and `orientations`, given to `cache.apply`
    /// (T232). Returns the failures.
    fn load_and_read(
        cache: &mut MetadataCache,
        files: &[PathBuf],
        result: Result<HashMap<PathBuf, Rating>, String>,
        orientations: HashMap<PathBuf, u16>,
    ) -> Vec<String> {
        let mut worker = FakeSubmit::new([Ok(41)]);
        if let Err(error) = cache.begin_load(files.to_vec(), &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.load_request, Some(41));
        let mut failures = Vec::new();
        cache.apply(
            WorkerEvent::RatingsRead {
                id: 41,
                result,
                orientations,
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            },
            &mut failures,
        );
        failures
    }

    /// T232: a read with an orientation for one image (which has no rating) pushes one change and
    /// keeps the value; taking the changes empties the list.
    #[test]
    fn a_read_orientation_is_kept_and_pushed_once() {
        let (a, b) = orientation_files();
        let mut cache = MetadataCache::default();
        let ratings = HashMap::from([(
            b.clone(),
            Rating {
                stars: Some(2),
                label: None,
            },
        )]);
        let failures = load_and_read(
            &mut cache,
            &[a.clone(), b.clone()],
            Ok(ratings),
            HashMap::from([(a.clone(), 6)]),
        );

        assert!(failures.is_empty());
        assert_eq!(cache.orientation(&a), Some(6));
        assert_eq!(cache.orientation(&b), None);
        assert_eq!(cache.take_orientation_changes(), vec![(a, Some(6))]);
        assert!(cache.take_orientation_changes().is_empty());
    }

    /// T232: the same read again pushes nothing; a later read without the value pushes
    /// `(path, None)`.
    #[test]
    fn an_unchanged_read_pushes_nothing_and_a_lost_value_pushes_none() {
        let (a, _) = orientation_files();
        let mut cache = MetadataCache::default();
        let files = [a.clone()];
        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(a.clone(), 6)]),
        );
        assert_eq!(cache.take_orientation_changes(), vec![(a.clone(), Some(6))]);

        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(a.clone(), 6)]),
        );
        assert!(cache.take_orientation_changes().is_empty());
        assert_eq!(cache.orientation(&a), Some(6));

        load_and_read(&mut cache, &files, Ok(HashMap::new()), HashMap::new());
        assert_eq!(cache.take_orientation_changes(), vec![(a.clone(), None)]);
        assert_eq!(cache.orientation(&a), None);
    }

    /// T232: a failed read changes no orientation and pushes nothing.
    #[test]
    fn a_failed_read_changes_no_orientation() {
        let (a, _) = orientation_files();
        let mut cache = MetadataCache::default();
        let files = [a.clone()];
        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(a.clone(), 8)]),
        );
        assert_eq!(cache.take_orientation_changes().len(), 1);

        load_and_read(
            &mut cache,
            &files,
            Err("exiftool failed".to_owned()),
            HashMap::new(),
        );
        assert!(cache.take_orientation_changes().is_empty());
        assert_eq!(cache.orientation(&a), Some(8));
    }

    /// T232: `prune` drops the orientation of an image no longer open and pushes `(path, None)`;
    /// an image pruned without a value pushes nothing; the same folder loaded again, with the
    /// value still there, pushes it again.
    #[test]
    fn prune_drops_orientations_and_pushes_none() {
        let (a, b) = orientation_files();
        let mut cache = MetadataCache::default();
        let files = [a.clone(), b.clone()];
        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(a.clone(), 3)]),
        );
        assert_eq!(cache.take_orientation_changes(), vec![(a.clone(), Some(3))]);

        cache.prune(|_| false);
        assert_eq!(cache.orientation(&a), None);
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(a.clone(), None)],
            "b had no value, so only a is pushed"
        );

        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(a.clone(), 3)]),
        );
        assert_eq!(cache.orientation(&a), Some(3));
        assert_eq!(cache.take_orientation_changes(), vec![(a, Some(3))]);
    }

    /// An absolute, supported image for the turn tests (T237).
    fn turn_file(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    /// A cache whose folder read gave `path` the XMP orientation `value`, its change taken
    /// (T237).
    fn cache_with_orientation(path: &Path, value: u16) -> MetadataCache {
        let mut cache = MetadataCache::default();
        load_and_read(
            &mut cache,
            &[path.to_path_buf()],
            Ok(HashMap::new()),
            HashMap::from([(path.to_path_buf(), value)]),
        );
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.to_path_buf(), Some(value))]
        );
        cache
    }

    /// T237: a turn is shown at once, its write sent by the next `poll`, and its `Ok` answer keeps
    /// the value and is a `WriteAnswer`.
    #[test]
    fn a_turn_is_shown_at_once_written_and_confirmed() {
        let path = turn_file("rawstride-turn-confirmed.ARW");
        let mut cache = cache_with_orientation(&path, 6);
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Ok(()));

        assert_eq!(cache.turn(std::slice::from_ref(&path), true), Ok(vec![]));
        assert_eq!(cache.orientation(&path), Some(3));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(3))]
        );
        assert!(worker.orientation_writes.is_empty(), "sent by poll");

        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.orientation_writes, vec![(path.clone(), 3)]);
        assert_eq!(worker.operations, ["write_orientation"]);
        assert!(worker.write_attempts.is_empty(), "no rating write");

        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.orientation(&path), Some(3));
        assert!(cache.take_orientation_changes().is_empty());
        assert_eq!(
            cache.take_written(),
            vec![WriteAnswer {
                path,
                succeeded: true,
                value: Some(WrittenValue::Turn(3)),
            }]
        );
        assert_eq!(cache.pending_writes(), 0);
        assert_eq!(cache.failure_text(), None);
    }

    /// T237: a failed rotation write turns the image back and its text is the status text; a
    /// later failed rating write makes the rating's text the status text.
    #[test]
    fn a_failed_rotation_turns_back_and_its_text_is_the_status_text() {
        let path = turn_file("rawstride-turn-failed.ARW");
        let mut cache = cache_with_orientation(&path, 6);
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Err("read-only".to_owned()));

        assert_eq!(cache.turn(std::slice::from_ref(&path), true), Ok(vec![]));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(3))]
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.poll(&mut worker),
            ["Could not save the rotation for rawstride-turn-failed.ARW: read-only"]
        );
        assert_eq!(cache.orientation(&path), Some(6));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(6))]
        );
        assert_eq!(
            cache.failure_text().as_deref(),
            Some("Could not save the rotation for rawstride-turn-failed.ARW: read-only")
        );
        assert_eq!(
            cache.take_written(),
            vec![WriteAnswer {
                path: path.clone(),
                succeeded: false,
                value: None,
            }]
        );

        if let Err(error) = cache.set_rating(&path, RatingKey::Stars(2)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.poll(&mut worker),
            ["Could not save the rating for rawstride-turn-failed.ARW: read-only"]
        );
        assert_eq!(
            cache.failure_text().as_deref(),
            Some("Could not save the rating for rawstride-turn-failed.ARW: read-only")
        );
    }

    /// T237: a queued or sent rotation write, and a turn waiting for its embedded value, make the
    /// path pending (moves, deletes and "Open in" wait); only the writes are counted.
    #[test]
    fn a_queued_rotation_holds_back_a_move() {
        let path = turn_file("rawstride-turn-pending.ARW");
        let mut cache = cache_with_orientation(&path, 1);
        let mut worker = FakeSubmit::new([]);
        assert!(!cache.is_pending(&path));

        assert_eq!(cache.turn(std::slice::from_ref(&path), false), Ok(vec![]));
        assert!(cache.is_pending(&path), "queued");
        assert!(cache.write_pending(&path));
        assert_eq!(cache.pending_writes(), 1);

        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.orientation_writes, vec![(path.clone(), 8)]);
        assert!(cache.is_pending(&path), "sent, not answered");
        assert_eq!(cache.pending_writes(), 1);

        let mut failures = Vec::new();
        cache.apply(
            WorkerEvent::OrientationWritten {
                id: worker.next_write_id - 1,
                path: path.clone(),
                orientation: 8,
                result: Ok(()),
                kept: None,
                met_other: false,
                note: None,
            },
            &mut failures,
        );
        assert!(failures.is_empty());
        assert!(!cache.is_pending(&path));
        assert!(!cache.write_pending(&path));
        assert_eq!(cache.pending_writes(), 0);

        // An image without a known value: pending while its turn waits, with no write counted.
        let other = turn_file("rawstride-turn-waiting.ARW");
        assert_eq!(
            cache.turn(std::slice::from_ref(&other), true),
            Ok(vec![other.clone()])
        );
        assert!(cache.is_pending(&other));
        assert_eq!(cache.pending_writes(), 0);
        assert_eq!(cache.waiting_orientations(), vec![other.clone()]);
        assert_eq!(cache.turn(std::slice::from_ref(&other), false), Ok(vec![]));
        assert!(cache.is_pending(&other), "still waiting");
        cache.embedded_read(&other, Some(6));
        assert!(
            !cache.is_pending(&other),
            "the two turns cancel: nothing to write"
        );
        assert!(cache.waiting_orientations().is_empty());
        assert_eq!(cache.pending_writes(), 0);

        // A turn that waited is queued once its value comes.
        assert_eq!(cache.turn(std::slice::from_ref(&other), true), Ok(vec![]));
        assert_eq!(cache.orientation(&other), Some(3));
        assert!(cache.is_pending(&other));
        assert_eq!(cache.pending_writes(), 1);
    }

    /// T239: rating writes and rotation writes are counted apart for their two Tasks lines, and
    /// `pending_writes` is their sum; a turn waiting for its embedded value counts in neither.
    #[test]
    fn rating_and_rotation_writes_are_counted_apart() {
        let path = turn_file("rawstride-turn-counted.ARW");
        let mut cache = cache_with_orientation(&path, 6);
        assert_eq!(cache.pending_rating_writes(), 0);
        assert_eq!(cache.pending_rotation_writes(), 0);

        if let Err(error) = cache.set_rating(&path, RatingKey::Stars(2)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert_eq!(cache.turn(std::slice::from_ref(&path), true), Ok(vec![]));
        assert_eq!(cache.pending_rating_writes(), 1);
        assert_eq!(cache.pending_rotation_writes(), 1);
        assert_eq!(cache.pending_writes(), 2);

        // A turn of an image with no known value waits for its embedded value: no write yet.
        let other = turn_file("rawstride-turn-counted-waiting.ARW");
        assert_eq!(
            cache.turn(std::slice::from_ref(&other), true),
            Ok(vec![other.clone()])
        );
        assert_eq!(cache.waiting_orientations(), vec![other]);
        assert_eq!(cache.pending_rating_writes(), 1);
        assert_eq!(cache.pending_rotation_writes(), 1);
        assert_eq!(cache.pending_writes(), 2);
    }

    /// T237 (plan O3 row, need (a)): a folder read that lands while a turn is queued or sent does
    /// not undo the turn on screen.
    #[test]
    fn a_folder_read_while_a_rotation_is_sent_keeps_the_turn() {
        let path = turn_file("rawstride-turn-read.ARW");
        let mut cache = cache_with_orientation(&path, 6);
        let mut worker = FakeSubmit::new([]);
        let files = [path.clone()];

        assert_eq!(cache.turn(&files, true), Ok(vec![]));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(3))]
        );
        // Queued: the read of the old value keeps the turn.
        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(path.clone(), 6)]),
        );
        assert_eq!(cache.orientation(&path), Some(3));
        assert!(cache.take_orientation_changes().is_empty());

        // Sent after the read was asked for: the read keeps it too.
        assert!(cache.poll(&mut worker).is_empty());
        let id = worker.next_write_id - 1;
        load_and_read(
            &mut cache,
            &files,
            Ok(HashMap::new()),
            HashMap::from([(path.clone(), 6)]),
        );
        assert_eq!(cache.orientation(&path), Some(3));
        assert!(cache.take_orientation_changes().is_empty());

        let mut failures = Vec::new();
        cache.apply(
            WorkerEvent::OrientationWritten {
                id,
                path: path.clone(),
                orientation: 3,
                result: Ok(()),
                kept: None,
                met_other: false,
                note: None,
            },
            &mut failures,
        );
        assert!(failures.is_empty());
        assert_eq!(cache.orientation(&path), Some(3));
        assert!(cache.take_orientation_changes().is_empty());
    }

    /// T237: a stopped worker fails a sent rotation write, turns the image back and names the
    /// rotation in the status text.
    #[test]
    fn a_stopped_worker_fails_a_sent_rotation() {
        let path = turn_file("rawstride-turn-stopped.ARW");
        let mut cache = cache_with_orientation(&path, 6);
        let mut worker = FakeSubmit::new([]);
        assert_eq!(cache.turn(std::slice::from_ref(&path), false), Ok(vec![]));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(1))]
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.pending_writes(), 1);

        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);

        let message = format!(
            "Could not save the rotation for rawstride-turn-stopped.ARW: {}",
            rawstride::worker_stopped_text()
        );
        assert_eq!(failures, std::slice::from_ref(&message));
        assert_eq!(cache.orientation(&path), Some(6));
        assert_eq!(
            cache.take_orientation_changes(),
            vec![(path.clone(), Some(6))]
        );
        assert_eq!(cache.pending_writes(), 0);
        assert!(!cache.is_pending(&path));
        assert_eq!(cache.failure_text(), Some(message));
    }

    /// T237: the exit wait lists a rotation write that is never answered, and a turn still
    /// waiting for its embedded value (not waited for), each file once.
    #[test]
    fn the_exit_wait_lists_a_pending_rotation() {
        let sent = turn_file("rawstride-exit-turn-sent.ARW");
        let waiting = turn_file("rawstride-exit-turn-waiting.ARW");
        let mut cache = cache_with_orientation(&sent, 6);
        assert_eq!(cache.turn(std::slice::from_ref(&sent), true), Ok(vec![]));
        if let Err(error) = cache.set_rating(&sent, RatingKey::Stars(4)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert_eq!(
            cache.turn(std::slice::from_ref(&waiting), true),
            Ok(vec![waiting.clone()])
        );
        let mut worker = FakeSubmit::new([]);
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );

        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert!(unsaved.failed.is_empty());
        assert_eq!(
            unsaved.pending,
            [
                "rawstride-exit-turn-sent.ARW",
                "rawstride-exit-turn-waiting.ARW"
            ]
        );
        assert_eq!(worker.orientation_writes, vec![(sent, 3)]);

        // Only a waiting turn: nothing to wait for, but its file is listed.
        let mut cache = MetadataCache::default();
        assert_eq!(
            cache.turn(std::slice::from_ref(&waiting), false),
            Ok(vec![waiting.clone()])
        );
        let mut clock_reads = 0;
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || {
                clock_reads += 1;
                Instant::now()
            },
            |_| {},
        );
        assert_eq!(clock_reads, 0);
        assert_eq!(unsaved.pending, ["rawstride-exit-turn-waiting.ARW"]);
    }

    #[test]
    fn stopped_pending_read_fails_loading_with_the_existing_error() {
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull), Err(SubmitError::Stopped)]);
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };

        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.is_loading(Some(&files[0])));
        assert!(cache.is_error(Some(&files[0])));
        assert_eq!(
            cache.notice(Some(&files[0])).as_deref(),
            Some("Metadata error: metadata writing has stopped")
        );
    }

    #[test]
    fn a_new_load_replaces_the_pending_read() {
        let mut worker = FakeSubmit::new([
            Err(SubmitError::QueueFull),
            Err(SubmitError::QueueFull),
            Ok(9),
        ]);
        let mut cache = MetadataCache::default();
        let old_files = match cache.begin_load(vec![PathBuf::from("old.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        let new_files = match cache.begin_load(vec![PathBuf::from("new.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };

        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(
            worker.read_attempts,
            vec![old_files.clone(), new_files.clone(), new_files.clone(),]
        );
        assert!(cache.is_loading(Some(&new_files[0])));
        assert!(!cache.images.contains_key(&old_files[0]));
    }

    #[test]
    fn pending_read_is_submitted_before_queued_rating_writes() {
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull), Ok(11)]);
        let mut cache = MetadataCache::default();
        let files = match cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        if let Err(error) = cache.set_rating(&files[0], RatingKey::Stars(3)) {
            panic!("supported rating path should be accepted: {error}");
        }
        let operations_before_poll = worker.operations.len();

        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(
            &worker.operations[operations_before_poll..],
            ["read", "write"]
        );
    }

    /// A cache with one rating write queued for each named file (absolute paths, no load).
    fn cache_with_writes(names: &[&str]) -> MetadataCache {
        let mut cache = MetadataCache::default();
        for name in names {
            let path = std::env::temp_dir().join(name);
            if let Err(error) = cache.set_rating(&path, RatingKey::Stars(2)) {
                panic!("supported rating path should be accepted: {error}");
            }
        }
        cache
    }

    #[test]
    fn exit_wait_returns_at_once_when_nothing_is_pending() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let mut clock_reads = 0;
        let mut sleeps = 0;

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || {
                clock_reads += 1;
                Instant::now()
            },
            |_| sleeps += 1,
        );

        assert!(unsaved.is_empty());
        assert_eq!((clock_reads, sleeps), (0, 0));
        assert!(worker.operations.is_empty());
    }

    #[test]
    fn exit_wait_ends_when_the_last_write_is_confirmed() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Ok(()));
        let mut cache = cache_with_writes(&["rawstride-exit-a.ARW", "rawstride-exit-b.DNG"]);
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let mut sleeps = 0;

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| {
                sleeps += 1;
                clock.set(clock.get() + pause);
            },
        );

        assert_eq!(unsaved, UnsavedRatings::default());
        assert_eq!(cache.pending_writes(), 0);
        assert_eq!(worker.write_attempts.len(), 2);
        assert_eq!(sleeps, 1, "one poll sends, the next confirms");
        assert_eq!(clock.get() - start, EXIT_POLL_INTERVAL);
    }

    #[test]
    fn exit_wait_gives_up_after_five_seconds_and_lists_the_pending_files() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = cache_with_writes(&["rawstride-exit-c.ARW", "rawstride-exit-d.RW2"]);
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );

        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert!(unsaved.failed.is_empty());
        assert_eq!(
            unsaved.pending,
            ["rawstride-exit-c.ARW", "rawstride-exit-d.RW2"]
        );
        assert_eq!(cache.pending_writes(), 2, "the writes are still pending");
    }

    #[test]
    fn exit_wait_reports_writes_that_fail_during_the_wait() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Err("skrivskyddad".to_owned()));
        let mut cache = cache_with_writes(&["rawstride-exit-e.ARW"]);
        let clock = std::cell::Cell::new(Instant::now());

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );

        assert!(unsaved.pending.is_empty());
        assert_eq!(
            unsaved.failed,
            ["Could not save the rating for rawstride-exit-e.ARW: skrivskyddad"]
        );
        assert_eq!(unsaved.lines(), unsaved.failed);
    }

    fn unsaved_files(names: &[String]) -> UnsavedRatings {
        UnsavedRatings {
            pending: names.to_vec(),
            ..UnsavedRatings::default()
        }
    }

    #[test]
    fn unsaved_list_text_shows_at_most_twenty_lines_then_the_rest_as_a_count() {
        let lines: Vec<String> = (1..=23).map(|n| format!("bild{n}.ARW")).collect();

        let text = unsaved_list_text(&unsaved_files(&lines));

        let shown: Vec<&str> = text.lines().collect();
        assert_eq!(shown.len(), 21);
        assert_eq!(shown.first(), Some(&"bild1.ARW"));
        assert_eq!(shown.get(19), Some(&"bild20.ARW"));
        assert_eq!(shown.last(), Some(&"… and 3 more"));
        assert_eq!(
            unsaved_list_text(&unsaved_files(&lines[..20]))
                .lines()
                .count(),
            20,
            "exactly twenty lines need no count"
        );
    }

    #[test]
    fn write_error_texts_are_english_for_read_only_and_refused_writes() {
        assert_eq!(
            write_error_text(WriteError::ReadOnly),
            "the file is read-only"
        );
        assert_eq!(
            write_error_text(WriteError::NotWritten(
                "0 image files updated\n1 files weren't updated due to errors".into()
            )),
            "the file could not be written"
        );
        assert_eq!(
            write_error_text(WriteError::Other("ExifTool exited unexpectedly".into())),
            "ExifTool exited unexpectedly"
        );
    }

    #[test]
    fn write_error_texts_are_english_for_writes_that_were_not_safe() {
        assert_eq!(
            write_error_text(WriteError::NotSafe {
                stage: Stage::ImageCheck,
                original: OriginalState::Intact,
                reason: "preview 2 differs".into(),
            }),
            "the metadata could not be written safely; the file is unchanged"
        );
        let backup = std::env::temp_dir().join("bild.pwbak-0123.jpg");
        assert_eq!(
            write_error_text(WriteError::NotSafe {
                stage: Stage::Replace,
                original: OriginalState::AtBackup(backup),
                reason: "access denied".into(),
            }),
            "the metadata could not be written safely; the original is now bild.pwbak-0123.jpg"
        );
        assert_eq!(
            write_error_text(WriteError::NotSafe {
                stage: Stage::FinalCheck,
                original: OriginalState::Replaced,
                reason: "Rating is 2".into(),
            }),
            "the file was written but the final check failed; the earlier version is kept as a \
             backup"
        );
    }

    #[test]
    fn a_changed_capture_time_gives_the_reason() {
        assert_eq!(
            write_error_text(WriteError::CaptureTimeChanged),
            "its capture time has changed since it was matched"
        );
    }

    #[test]
    fn a_lost_write_never_says_that_the_file_is_unchanged() {
        assert_eq!(
            write_error_text(WriteError::Lost("a panic".into())),
            "the write stopped unexpectedly; the file may have been changed"
        );
    }

    #[test]
    fn a_write_to_a_file_open_in_another_program_gives_the_reason() {
        assert_eq!(
            write_error_text(WriteError::Locked),
            "the file is open in another program"
        );
        // The editor's message (T107's window).
        assert_eq!(
            save_failed_text(
                Path::new("konflikt-stad.jpg"),
                write_error_text(WriteError::Locked)
            ),
            "Could not save metadata for konflikt-stad.jpg: the file is open in another program"
        );
    }

    #[test]
    fn a_locked_rating_write_gives_the_reason_through_poll() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = cache_with_writes(&["rawstride-locked.JPG"]);
        assert!(cache.poll(&mut worker).is_empty(), "the first poll sends");
        assert_eq!(worker.write_attempts.len(), 1);
        let id = worker.next_write_id - 1;
        worker.events.push_back(WorkerEvent::RatingWritten {
            id,
            path: std::env::temp_dir().join("rawstride-locked.JPG"),
            change: RatingChange::of_stars(Some(2)),
            result: Err(WriteError::Locked),
            kept: None,
            met_other: false,
            note: None,
        });

        let failures = cache.poll(&mut worker);

        assert_eq!(
            failures,
            [
                "Could not save the rating for rawstride-locked.JPG: the file is open in another program"
            ]
        );
        assert_eq!(cache.pending_writes(), 0);
    }

    #[test]
    fn a_write_without_the_journal_gives_the_english_text() {
        assert_eq!(
            write_error_text(WriteError::NoJournal),
            "the write log could not be opened"
        );
    }

    #[test]
    fn a_write_refused_for_an_old_exiftool_gives_the_english_text() {
        assert_eq!(
            write_error_text(WriteError::ExifToolTooOld),
            "ExifTool is too old (at least 13.64 is needed)"
        );
    }

    #[test]
    fn a_read_only_write_result_gives_the_english_message_through_poll() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = cache_with_writes(&["rawstride-read-only.ARW"]);
        assert!(cache.poll(&mut worker).is_empty(), "the first poll sends");
        assert_eq!(worker.write_attempts.len(), 1);
        let id = worker.next_write_id - 1;
        worker.events.push_back(WorkerEvent::RatingWritten {
            id,
            path: std::env::temp_dir().join("rawstride-read-only.ARW"),
            change: RatingChange::of_stars(Some(2)),
            result: Err(WriteError::ReadOnly),
            kept: None,
            met_other: false,
            note: None,
        });

        let failures = cache.poll(&mut worker);

        assert_eq!(
            failures,
            ["Could not save the rating for rawstride-read-only.ARW: the file is read-only"]
        );
        assert_eq!(cache.pending_writes(), 0);
    }

    #[test]
    fn set_ratings_and_failure_text_pass_through_to_the_store() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Err("skrivskyddad".to_owned()));
        let mut cache = MetadataCache::default();
        let paths = [
            std::env::temp_dir().join("rawstride-cache-batch-a.ARW"),
            std::env::temp_dir().join("rawstride-cache-batch-b.png"),
            std::env::temp_dir().join("rawstride-cache-batch-c.DNG"),
        ];

        assert_eq!(cache.set_ratings(&paths, RatingKey::Stars(4)), Ok(2));
        assert_eq!(cache.failure_text(), None);
        assert!(cache.poll(&mut worker).is_empty(), "the first poll sends");
        assert_eq!(worker.write_attempts, [paths[0].clone(), paths[2].clone()]);

        let failures = cache.poll(&mut worker);

        assert_eq!(failures.len(), 2);
        assert_eq!(
            cache.failure_text().as_deref(),
            Some(
                "Could not save the rating for 2 images. Last: rawstride-cache-batch-c.DNG: skrivskyddad"
            )
        );
        assert_eq!(
            cache.set_ratings(&paths[1..2], RatingKey::Stars(1)),
            Err(RatingRefused::Unsupported)
        );
    }

    #[test]
    fn catalog_details_seed_metadata_and_evict_the_oldest_unshown_path() {
        use rawstride::{CATALOG_DETAILS_LIMIT, CatalogDetails, CatalogSearch};

        let mut cache = MetadataCache::default();
        let mut search = CatalogSearch::default();
        let paths: Vec<_> = (0..=CATALOG_DETAILS_LIMIT)
            .map(|index| PathBuf::from(format!("catalog-{index}.jpg")))
            .collect();
        let rating = Rating {
            stars: Some(3),
            label: Some("Green".into()),
        };
        let time = "2024:02:03 04:05:06";
        for path in &paths {
            search.detail_order.push_back(path.clone());
            search.details.insert(
                path.clone(),
                CatalogDetails {
                    rating: rating.clone(),
                    turn: Some(6),
                    xmp_capture_time: Some(time.into()),
                },
            );
        }
        cache.add_catalog_details(
            paths
                .iter()
                .map(|path| (path.clone(), rating.clone(), Some(6), Some(time.into()))),
        );
        let removed = search.trim_details(|path| path == paths[0]);
        cache.forget_catalog_details(&removed);
        assert_eq!(removed, HashSet::from([paths[1].clone()]));
        assert_eq!(search.details.len(), CATALOG_DETAILS_LIMIT);
        assert_eq!(cache.images.len(), CATALOG_DETAILS_LIMIT);
        assert_eq!(cache.shown_rating(&paths[0]), Some(&rating));
        assert_eq!(cache.orientation(&paths[0]), Some(6));
        assert_eq!(cache.xmp_capture_time(&paths[0]), Some(time));
        assert_eq!(cache.shown_rating(&paths[1]), None);
        assert_eq!(cache.orientation(&paths[1]), None);
        assert_eq!(cache.xmp_capture_time(&paths[1]), None);
    }

    #[test]
    fn begin_known_loads_catalog_metadata_without_reads_and_keeps_a_sent_rating() {
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let first = PathBuf::from("first.arw");
        let second = PathBuf::from("other").join("second.arw");
        let unsupported = PathBuf::from("notes.txt");
        let cwd = std::env::current_dir().unwrap();
        let rating = Rating {
            stars: Some(3),
            label: Some("Green".into()),
        };
        let time = "2024:02:03 04:05:06";
        let files = vec![first.clone(), cwd.join(&second), unsupported.clone()];
        let known = vec![
            (first.clone(), rating.clone(), Some(6), Some(time.into())),
            (second.clone(), Rating::default(), None, None),
        ];
        let paths = cache.begin_known(files.clone(), known.clone()).unwrap();
        assert_eq!(
            paths,
            [cwd.join(first), cwd.join(second), cwd.join(unsupported)]
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert!(worker.operations.is_empty());
        assert!(cache.ratings_ready());
        let image = &paths[0];
        assert_eq!(cache.shown_rating(image), Some(&rating));
        assert_eq!(cache.orientation(image), Some(6));
        assert_eq!(cache.xmp_capture_time(image), Some(time));
        assert_eq!(cache.preserved(image), Preserved::Absent);
        assert_eq!(cache.shown_rating(&paths[1]), Some(&Rating::default()));
        assert_eq!(cache.shown_rating(&paths[2]), None);
        assert!(matches!(
            cache.images[&paths[2]].state,
            LoadState::Unsupported
        ));

        cache.set_rating(image, RatingKey::Stars(5)).unwrap();
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.operations, ["write"]);
        assert_eq!(cache.pending_rating_writes(), 1);
        cache.begin_known(files, known).unwrap();
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.operations, ["write"]);
        assert_eq!(cache.shown_rating(image).unwrap().stars, Some(5));
        assert!(cache.ratings_ready());
    }

    #[test]
    fn ratings_are_not_ready_while_the_folder_read_is_sent_or_waiting() {
        let mut cache = MetadataCache::default();
        assert!(cache.ratings_ready(), "nothing loaded, nothing to wait for");

        // Waiting to be sent (queue full), then sent, then answered.
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull), Ok(7)]);
        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert!(!cache.ratings_ready(), "the read waits to be sent");
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.load_request, Some(7));
        assert!(!cache.ratings_ready(), "the read is sent");
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 7,
            result: Ok(HashMap::new()),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.ratings_ready());
        assert_eq!(cache.read_error(), None);

        // A folder without ratable files has nothing to read.
        let mut worker = FakeSubmit::new([]);
        if let Err(error) = cache.begin_load(vec![PathBuf::from("notes.txt")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert!(cache.ratings_ready());
        assert!(worker.read_attempts.is_empty());
    }

    #[test]
    fn a_failed_folder_read_gives_a_read_error_until_the_next_load() {
        let mut worker = FakeSubmit::new([Ok(3), Ok(4)]);
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.read_error(), None);
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 3,
            result: Err("exiftool saknas".to_owned()),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(cache.read_error().as_deref(), Some("exiftool saknas"));
        // The wait is over; the caller treats the error as "not ready" (doc comment).
        assert!(cache.ratings_ready());

        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.read_error(), None, "a new load clears the error");
        assert!(!cache.ratings_ready());
    }

    #[test]
    fn a_read_that_cannot_be_sent_or_a_stopped_worker_gives_a_read_error() {
        // The worker refuses the read at once.
        let mut worker = FakeSubmit::new([Err(SubmitError::Stopped)]);
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(
            cache.read_error().as_deref(),
            Some("metadata writing has stopped")
        );
        assert!(cache.ratings_ready());

        // The worker stops while the read is sent.
        let mut worker = FakeSubmit::new([Ok(5)]);
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert_eq!(
            cache.read_error().as_deref(),
            Some("metadata writing has stopped")
        );

        // The worker stops after the read was answered: the ratings were read, no read error.
        let mut worker = FakeSubmit::new([Ok(6)]);
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(vec![PathBuf::from("photo.ARW")], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 6,
            result: Ok(HashMap::new()),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert_eq!(cache.read_error(), None);
        assert!(cache.ratings_ready());
    }

    // --- the metadata window's read (ADR 0007 I10n, D16, T107) ---

    /// An empty read of a JPEG without IIM, as the worker could answer it.
    pub(crate) fn empty_read() -> MetadataRead {
        use rawstride_metadata::iim::CodedCharset;
        use rawstride_metadata::reconcile::{FileKind, IimDigest, Reconciled};
        use rawstride_metadata::value::Metadata;
        use rawstride_metadata::write_plan::{ExifPresent, FileState, XmpPresent};
        MetadataRead {
            reconciled: Reconciled {
                metadata: Metadata::new(),
                notices: Vec::new(),
                suggested_date_created: None,
            },
            file_notices: Vec::new(),
            state: FileState {
                kind: FileKind::Jpeg,
                iim_present: false,
                iim_charset: CodedCharset::Absent,
                iim_values: Vec::new(),
                digest: IimDigest::Missing,
                exif_present: ExifPresent::default(),
                xmp_present: XmpPresent::default(),
            },
        }
    }

    fn image_path(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    fn metadata_read(
        id: RequestId,
        path: &Path,
        result: Result<MetadataRead, String>,
    ) -> WorkerEvent {
        WorkerEvent::MetadataRead {
            id,
            path: path.to_path_buf(),
            result,
        }
    }

    #[test]
    fn opening_the_window_sends_its_read_at_once() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-open.ARW");

        // No window: polling asks for nothing.
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.window_waiting());
        assert!(worker.metadata_reads.is_empty());

        // Opened: the read is sent in the same call, without a wait.
        assert!(cache.open_window(&image, &mut worker));
        assert_eq!(worker.metadata_reads, [(500, image.clone())]);
        assert!(cache.window_waiting());
        assert_eq!(cache.take_window_read(), None, "nothing is back yet");

        // Polling while the read runs sends nothing more.
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads.len(), 1);

        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.window_waiting());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
        assert_eq!(
            cache.take_window_read(),
            None,
            "a result is handed over once"
        );

        // A read image is not read again.
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads.len(), 1);
    }

    #[test]
    fn an_unsupported_file_opens_no_window_and_is_never_read() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let text = image_path("rawstride-window-notes.txt");

        assert!(!cache.open_window(&text, &mut worker));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(worker.metadata_reads.is_empty());
        assert!(!cache.window_waiting());
        assert_eq!(cache.take_window_read(), None);
    }

    #[test]
    fn one_read_in_flight_and_a_stale_result_is_dropped() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-window-first.ARW");
        let second = image_path("rawstride-window-second.ARW");
        assert!(cache.open_window(&first, &mut worker));
        assert_eq!(worker.metadata_reads, [(500, first.clone())]);

        // Closed and opened on another image while the first read runs: nothing more is sent.
        cache.close_window();
        assert!(cache.open_window(&second, &mut worker));
        assert_eq!(worker.metadata_reads.len(), 1, "one read in flight");
        assert!(cache.window_waiting());

        // The first image's result comes back: it is dropped, and the second image is read.
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), None);
        assert_eq!(
            worker.metadata_reads,
            [(500, first.clone()), (501, second.clone())]
        );

        // Its result is kept.
        worker
            .events
            .push_back(metadata_read(501, &second, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
    }

    #[test]
    fn a_closed_window_drops_its_result() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-closed.jpg");
        assert!(cache.open_window(&image, &mut worker));
        cache.close_window();
        assert!(!cache.window_waiting());

        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(cache.take_window_read(), None);
        assert_eq!(worker.metadata_reads.len(), 1, "nothing is read again");
    }

    #[test]
    fn the_windows_own_image_waits_until_its_answer_and_never_as_a_write() {
        let mut worker = FakeSubmit::new([]);
        worker.metadata_refusals.push_back(SubmitError::QueueFull);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-window-waits-first.ARW");
        let second = image_path("rawstride-window-waits-second.ARW");
        assert_eq!(cache.window_waiting_image(), None, "no window");

        // The queue is full: it waits before its read is sent, and after.
        assert!(cache.open_window(&first, &mut worker));
        assert!(worker.metadata_reads.is_empty());
        assert_eq!(cache.window_waiting_image(), Some(first.as_path()));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads, [(500, first.clone())]);
        assert_eq!(cache.window_waiting_image(), Some(first.as_path()));
        assert!(for_each_pending(&cache).is_empty(), "a read is no write");

        // Moved while the first image's read is in flight: the window's own image waits.
        assert!(cache.move_window(&second, &mut worker));
        assert_eq!(worker.metadata_reads.len(), 1);
        assert_eq!(cache.window_waiting_image(), Some(second.as_path()));
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.window_waiting_image(), Some(second.as_path()));
        worker
            .events
            .push_back(metadata_read(501, &second, Err("filen saknas".to_owned())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.window_waiting_image(), None, "a failed read answers");

        // Closed with the read in flight: nothing waits.
        assert!(cache.move_window(&first, &mut worker));
        assert_eq!(cache.window_waiting_image(), Some(first.as_path()));
        cache.close_window();
        assert_eq!(cache.window_waiting_image(), None);
    }

    #[test]
    fn a_result_with_another_id_is_dropped_and_an_error_is_handed_over() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-error.jpg");
        assert!(cache.open_window(&image, &mut worker));

        worker
            .events
            .push_back(metadata_read(77, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), None);

        worker
            .events
            .push_back(metadata_read(500, &image, Err("filen saknas".to_owned())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_window_read(),
            Some(Err("filen saknas".to_owned()))
        );
    }

    #[test]
    fn a_stopped_worker_fails_the_windows_read() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-stopped.DNG");
        assert!(cache.open_window(&image, &mut worker));
        let mut failures = Vec::new();

        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);

        assert!(!cache.window_waiting());
        assert_eq!(
            cache.take_window_read(),
            Some(Err("metadata writing has stopped".to_owned()))
        );
    }

    #[test]
    fn the_window_reads_its_image_again_after_a_rating_write() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Ok(()));
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-rated.ARW");
        let other = image_path("rawstride-window-other.ARW");
        assert!(cache.open_window(&image, &mut worker));
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));

        // A rating write of another image changes nothing.
        if let Err(error) = cache.set_rating(&other, RatingKey::Stars(2)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty(), "the write is sent");
        assert!(cache.poll(&mut worker).is_empty(), "the write is confirmed");
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads.len(), 1);

        // A rating write of the window's image: read again.
        if let Err(error) = cache.set_rating(&image, RatingKey::Stars(4)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty(), "the write is sent");
        assert!(cache.poll(&mut worker).is_empty(), "the write is confirmed");
        assert_eq!(
            worker.metadata_reads,
            [(500, image.clone()), (501, image.clone())]
        );
    }

    #[test]
    fn a_folder_load_keeps_the_windows_image() {
        let mut worker = FakeSubmit::new([Ok(1), Ok(2)]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-window-folder.ARW");
        if let Err(error) = cache.begin_load(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert!(cache.open_window(&image, &mut worker));

        // The window is locked to its image: another folder loaded meanwhile does not drop it.
        let elsewhere = image_path("rawstride-window-elsewhere.ARW");
        if let Err(error) = cache.begin_load(vec![elsewhere], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
    }

    // --- moving the window to another image (ADR 0017 §2.3.1, T112) ---

    #[test]
    fn moving_the_window_asks_for_the_new_images_read_at_once() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-move-first.jpg");
        let second = image_path("rawstride-move-second.ARW");

        // No window open: nothing is moved or read.
        assert!(!cache.move_window(&second, &mut worker));
        assert!(worker.metadata_reads.is_empty());
        assert!(!cache.window_waiting());

        assert!(cache.open_window(&first, &mut worker));
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));

        // Moved: the new image's read is sent in the same call, without a wait.
        assert!(cache.move_window(&second, &mut worker));
        assert_eq!(
            worker.metadata_reads,
            [(500, first.clone()), (501, second.clone())]
        );
        assert!(cache.window_waiting());
        assert_eq!(cache.take_window_read(), None, "nothing is back yet");

        worker
            .events
            .push_back(metadata_read(501, &second, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));

        // A kind without metadata support: no move, the window keeps its image.
        let text = image_path("rawstride-move-notes.txt");
        assert!(!cache.move_window(&text, &mut worker));
        assert_eq!(worker.metadata_reads.len(), 2);
        assert!(cache.window.is_image(&second));
    }

    #[test]
    fn moving_the_window_drops_a_result_for_the_earlier_image() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-move-stale-first.jpg");
        let second = image_path("rawstride-move-stale-second.jpg");
        assert!(cache.open_window(&first, &mut worker));

        // Moved while the first read runs: one read in flight, nothing more is sent.
        assert!(cache.move_window(&second, &mut worker));
        assert_eq!(worker.metadata_reads, [(500, first.clone())]);
        assert!(cache.window_waiting());

        // The first image's result is dropped, and the second image is read.
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), None);
        assert_eq!(
            worker.metadata_reads,
            [(500, first.clone()), (501, second.clone())]
        );

        worker
            .events
            .push_back(metadata_read(501, &second, Err("filen saknas".to_owned())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_window_read(),
            Some(Err("filen saknas".to_owned()))
        );
    }

    #[test]
    fn the_write_of_the_earlier_image_still_reads_that_image_back_after_a_move() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-move-write-first.jpg");
        let second = image_path("rawstride-move-write-second.ARW");
        assert!(cache.open_window(&first, &mut worker));
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));

        // "Spara och nästa": the first image's edits are written, then the window moves.
        assert_eq!(cache.save_edits(&first, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &first, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Saved {
                path: first.clone(),
                notices: Vec::new(),
                kept: None,
                is_nothing_saved: false,
                note: NoteLines::default(),
            }]
        );
        // The write asked for the read after it (501) and, as the window still showed the first
        // image, the window's new read of it (502).
        assert_eq!(
            worker.metadata_reads,
            [
                (500, first.clone()),
                (501, first.clone()),
                (502, first.clone())
            ]
        );
        assert!(cache.move_window(&second, &mut worker));
        assert_eq!(worker.metadata_reads.len(), 3, "one window read in flight");

        // The read after the write still reads the first image back for the editor; the window's
        // result for the first image is dropped, and the second image is read.
        worker
            .events
            .push_back(metadata_read(501, &first, Ok(empty_read())));
        worker
            .events
            .push_back(metadata_read(502, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Reloaded {
                path: first.clone(),
                result: Ok(empty_read()),
            }]
        );
        assert!(!cache.editor_reloading());
        assert_eq!(cache.take_window_read(), None);
        assert_eq!(
            worker.metadata_reads,
            [
                (500, first.clone()),
                (501, first.clone()),
                (502, first),
                (503, second.clone())
            ]
        );
        worker
            .events
            .push_back(metadata_read(503, &second, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
    }

    // --- the editor's write (ADR 0007 I10l, D12, T105) ---

    /// The edits of a form of `empty_read` with a title typed in.
    fn title_edits() -> Vec<Edit> {
        let mut form = rawstride::EditorForm::from_read(&empty_read());
        match form.text_mut(rawstride::EditorField::Title) {
            Some(text) => *text = "Solnedgång".to_owned(),
            None => panic!("the form has a title field"),
        }
        match form.edits() {
            Ok(edits) => edits,
            Err(errors) => panic!("a title has no field error: {errors:?}"),
        }
    }

    fn edits_written(
        id: RequestId,
        path: &Path,
        result: Result<rawstride_metadata::edit::EditReport, WriteError>,
    ) -> WorkerEvent {
        WorkerEvent::EditsWritten {
            id,
            path: path.to_path_buf(),
            met_other: result
                .as_ref()
                .is_ok_and(|edit| edit.report.kept().is_some()),
            result,
            note: None,
        }
    }

    fn report(notices: Vec<WriteNotice>) -> rawstride_metadata::edit::EditReport {
        rawstride_metadata::edit::EditReport {
            report: rawstride_metadata::safe_write::WriteReport::Unchanged,
            notices,
        }
    }

    #[test]
    fn an_edits_request_is_sent_with_the_forms_edits() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-send.jpg");
        let edits = title_edits();
        assert!(!edits.is_empty());

        assert_eq!(cache.save_edits(&image, edits.clone(), &mut worker), Ok(()));

        assert_eq!(worker.edits_writes, [(900, image.clone(), edits.clone())]);
        assert!(cache.editor_saving());
        // A second save while the write runs sends nothing.
        assert_eq!(cache.save_edits(&image, edits, &mut worker), Ok(()));
        assert_eq!(worker.edits_writes.len(), 1);
        assert!(cache.take_editor_events().is_empty());
    }

    #[test]
    fn edits_written_ok_asks_for_a_new_read_of_the_image() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-ok.DNG");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker.events.push_back(edits_written(
            900,
            &image,
            Ok(report(vec![WriteNotice::DigestNotWritten])),
        ));

        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.editor_saving());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Saved {
                path: image.clone(),
                notices: vec![WriteNotice::DigestNotWritten],
                kept: None,
                is_nothing_saved: false,
                note: NoteLines::default(),
            }]
        );
        assert_eq!(worker.metadata_reads, [(500, image.clone())]);
        assert!(cache.editor_reloading());

        // The new read fills the form again.
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.editor_reloading());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Reloaded {
                path: image,
                result: Ok(empty_read()),
            }]
        );
    }

    #[test]
    fn edits_written_ok_also_renews_the_windows_read_of_the_image() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-window.jpg");
        assert!(cache.open_window(&image, &mut worker));
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &image, Ok(report(Vec::new()))));

        assert!(cache.poll(&mut worker).is_empty());

        // The window's first read, the read after the write (the form), the window's new read.
        assert_eq!(
            worker.metadata_reads,
            [
                (500, image.clone()),
                (501, image.clone()),
                (502, image.clone())
            ]
        );
    }

    #[test]
    fn edits_written_err_clears_the_pending_state_and_gives_the_english_text() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-err.ARW");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &image, Err(WriteError::ReadOnly)));

        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.editor_saving());
        assert!(!cache.editor_reloading());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Failed {
                path: image,
                message: "Could not save metadata for rawstride-editor-err.ARW: the file is \
                          read-only"
                    .to_owned(),
            }]
        );
        assert!(worker.metadata_reads.is_empty(), "nothing is read again");
    }

    #[test]
    fn an_edits_result_with_another_id_is_not_the_editors() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-other-id.jpg");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(17, &image, Err(WriteError::ReadOnly)));

        assert!(cache.poll(&mut worker).is_empty());

        assert!(cache.editor_saving());
        assert!(cache.take_editor_events().is_empty());
    }

    #[test]
    fn a_stopped_worker_fails_the_editors_write() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-editor-stopped.jpg");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        let mut failures = Vec::new();

        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);

        assert!(!cache.editor_saving());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Failed {
                path: image,
                message: "Could not save metadata for rawstride-editor-stopped.jpg: \
                          metadata writing has stopped"
                    .to_owned(),
            }]
        );
    }

    #[test]
    fn the_exit_wait_counts_a_running_edits_write() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-exit-editor.jpg");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        assert_eq!(cache.pending_writes(), 0, "no rating write is pending");
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();

        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );

        assert_eq!(
            clock.get() - start,
            EXIT_WAIT_LIMIT,
            "it waited the full limit"
        );
        assert!(unsaved.failed.is_empty());
        assert_eq!(unsaved.pending, ["rawstride-exit-editor.jpg"]);
    }

    #[test]
    fn the_exit_wait_ends_with_the_editors_write_and_lists_its_failure() {
        // Confirmed: nothing to list.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-exit-editor-ok.jpg");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &image, Ok(report(Vec::new()))));
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(unsaved, UnsavedRatings::default());
        assert_eq!(clock.get(), start, "no pause was needed");

        // Failed: listed with its reason.
        let image = image_path("rawstride-exit-editor-err.jpg");
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(901, &image, Err(WriteError::ReadOnly)));
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert!(unsaved.pending.is_empty());
        assert_eq!(
            unsaved.failed,
            ["Could not save metadata for rawstride-exit-editor-err.jpg: the file is read-only"]
        );
    }

    // --- the inspector's metadata (ADR 0017 §2.1, T110; the rules of T103) ---

    /// Makes `image` the inspector's image at `start` and sends its read at `start + 200 ms`;
    /// returns that time.
    fn inspector_read_sent(
        cache: &mut MetadataCache,
        image: &Path,
        start: Instant,
        worker: &mut FakeSubmit,
    ) -> Instant {
        cache.inspector_request(Some(image), true, false, start, worker);
        let t = start + INSPECTOR_READ_DELAY;
        cache.inspector_request(Some(image), true, false, t, worker);
        t
    }

    #[test]
    fn the_inspector_asks_for_nothing_before_200_ms_or_while_collapsed() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-wait.ARW");
        let start = Instant::now();

        // Collapsed (the column or the section): nothing, however long the image is current.
        assert_eq!(
            cache.inspector_request(Some(&image), false, false, start, &mut worker),
            None
        );
        let later = start + Duration::from_secs(5);
        assert_eq!(
            cache.inspector_request(Some(&image), false, false, later, &mut worker),
            None
        );
        assert!(worker.metadata_reads.is_empty());

        // Another image, shown: nothing before 200 ms, and the rest of the wait is returned.
        let other = image_path("rawstride-inspector-wait.jpg");
        assert_eq!(
            cache.inspector_request(Some(&other), true, false, later, &mut worker),
            Some(INSPECTOR_READ_DELAY)
        );
        let almost = later + Duration::from_millis(199);
        assert_eq!(
            cache.inspector_request(Some(&other), true, false, almost, &mut worker),
            Some(Duration::from_millis(1))
        );
        assert!(worker.metadata_reads.is_empty());
        assert_eq!(cache.inspector_state(&other), InspectorState::Loading);

        // At 200 ms the one read is sent.
        cache.inspector_request(
            Some(&other),
            true,
            false,
            later + INSPECTOR_READ_DELAY,
            &mut worker,
        );
        assert_eq!(worker.metadata_reads, [(500, other.clone())]);
    }

    #[test]
    fn moving_quickly_queues_nothing_and_an_unsupported_file_is_never_read_by_the_inspector() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let start = Instant::now();
        // A new image every 100 ms: none is current for 200 ms.
        for step in 0..5u32 {
            let image = image_path(&format!("rawstride-inspector-step-{step}.DNG"));
            let now = start + Duration::from_millis(100) * step;
            cache.inspector_request(Some(&image), true, false, now, &mut worker);
        }
        assert!(worker.metadata_reads.is_empty());

        let text = image_path("rawstride-inspector-notes.txt");
        cache.inspector_request(Some(&text), true, false, start, &mut worker);
        let later = start + Duration::from_secs(1);
        assert_eq!(
            cache.inspector_request(Some(&text), true, false, later, &mut worker),
            None
        );
        assert!(worker.metadata_reads.is_empty());
        assert_eq!(cache.inspector_state(&text), InspectorState::Unsupported);
    }

    #[test]
    fn the_inspector_has_one_read_in_flight_then_the_newest_image_and_drops_a_stale_result() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let first = image_path("rawstride-inspector-first.ARW");
        let second = image_path("rawstride-inspector-second.ARW");
        let third = image_path("rawstride-inspector-third.ARW");
        let start = Instant::now();
        inspector_read_sent(&mut cache, &first, start, &mut worker);
        assert_eq!(worker.metadata_reads, [(500, first.clone())]);

        // The image changes twice while the read runs: nothing more is sent.
        let t = start + Duration::from_millis(300);
        cache.inspector_request(Some(&second), true, false, t, &mut worker);
        let t = t + Duration::from_millis(300);
        assert_eq!(
            cache.inspector_request(Some(&third), true, false, t, &mut worker),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        let t = t + Duration::from_secs(1);
        cache.inspector_request(Some(&third), true, false, t, &mut worker);
        assert_eq!(worker.metadata_reads.len(), 1, "one read in flight");

        // The first image's result comes back: it is dropped.
        worker
            .events
            .push_back(metadata_read(500, &first, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.inspector_state(&third), InspectorState::Loading);
        assert_eq!(cache.inspector_state(&first), InspectorState::Loading);

        // Then the newest image is asked for, and its result is kept.
        cache.inspector_request(Some(&third), true, false, t, &mut worker);
        assert_eq!(
            worker.metadata_reads,
            [(500, first.clone()), (501, third.clone())]
        );
        worker
            .events
            .push_back(metadata_read(501, &third, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.inspector_state(&third),
            InspectorState::Ready(&empty_read())
        );
        // one more frame at once, so the result is drawn
        assert_eq!(
            cache.inspector_request(Some(&third), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );
        assert_eq!(
            cache.inspector_request(Some(&third), true, false, t, &mut worker),
            None
        );
        assert_eq!(
            worker.metadata_reads.len(),
            2,
            "a read image is not read again"
        );
    }

    /// The section is drawn before the worker's answers are taken in a frame, so the next
    /// request after the inspector's result came back (or the worker stopped) asks for one more
    /// frame at once, and only then; without it the result waited for the next input (found with
    /// the Histogram section, T144).
    #[test]
    fn the_inspector_asks_for_a_frame_at_once_when_its_result_comes() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-repaint.ARW");
        let t = inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            Some(INSPECTOR_POLL_INTERVAL)
        );
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            None
        );

        // a result for another image (dropped) asks for nothing
        let stale = image_path("rawstride-inspector-repaint-stale.ARW");
        let newest = image_path("rawstride-inspector-repaint-newest.ARW");
        let t = inspector_read_sent(&mut cache, &stale, t, &mut worker);
        cache.inspector_request(Some(&newest), true, false, t, &mut worker);
        worker
            .events
            .push_back(metadata_read(501, &stale, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_ne!(
            cache.inspector_request(Some(&newest), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );

        // collapsed: nothing is asked for
        let hidden = image_path("rawstride-inspector-repaint-hidden.ARW");
        let t = t + Duration::from_secs(1);
        let t = inspector_read_sent(&mut cache, &hidden, t, &mut worker);
        let Some(&(id, _)) = worker.metadata_reads.last() else {
            panic!("no read sent");
        };
        worker
            .events
            .push_back(metadata_read(id, &hidden, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.inspector_request(Some(&hidden), false, false, t, &mut worker),
            None
        );

        // the worker stops while the inspector's read is in flight
        let stopped = image_path("rawstride-inspector-repaint-stopped.ARW");
        let t = t + Duration::from_secs(1);
        let t = inspector_read_sent(&mut cache, &stopped, t, &mut worker);
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert_eq!(
            cache.inspector_request(Some(&stopped), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn the_inspector_shows_an_error_and_a_stopped_worker_fails_its_read() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-error.jpg");
        inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(77, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.inspector_state(&image), InspectorState::Loading);
        worker
            .events
            .push_back(metadata_read(500, &image, Err("filen saknas".to_owned())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Error("filen saknas")
        );

        let other = image_path("rawstride-inspector-stopped.jpg");
        inspector_read_sent(&mut cache, &other, Instant::now(), &mut worker);
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert_eq!(
            cache.inspector_state(&other),
            InspectorState::Error("metadata writing has stopped")
        );
    }

    #[test]
    fn the_inspector_reads_its_image_again_after_a_rating_write() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Ok(()));
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-rated.ARW");
        let other = image_path("rawstride-inspector-other.ARW");
        let t = inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        // the frame after the result asks for one more at once, so it is drawn
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );

        // A rating write of another image changes nothing.
        if let Err(error) = cache.set_rating(&other, RatingKey::Stars(2)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty(), "the write is sent");
        assert!(cache.poll(&mut worker).is_empty(), "the write is confirmed");
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            None
        );
        assert_eq!(worker.metadata_reads.len(), 1);

        // A rating write of the inspector's image: read again, the old values shown meanwhile.
        if let Err(error) = cache.set_rating(&image, RatingKey::Stars(4)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty(), "the write is sent");
        assert!(cache.poll(&mut worker).is_empty(), "the write is confirmed");
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Ready(&empty_read())
        );
        cache.inspector_request(Some(&image), true, false, t, &mut worker);
        assert_eq!(
            worker.metadata_reads,
            [(500, image.clone()), (501, image.clone())]
        );
    }

    #[test]
    fn the_inspector_reads_again_after_the_windows_save_once_the_window_closes() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-saved.jpg");
        let t = inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        // the frame after the result asks for one more at once, so it is drawn
        assert_eq!(
            cache.inspector_request(Some(&image), true, false, t, &mut worker),
            Some(Duration::ZERO)
        );

        // The window opens on the image: its own read is sent at once, the inspector's is not.
        assert!(cache.open_window(&image, &mut worker));
        assert_eq!(worker.metadata_reads.len(), 2);
        worker
            .events
            .push_back(metadata_read(501, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_window_read(),
            Some(Ok(empty_read())),
            "the window's read"
        );

        // A save in the window: the editor's read after it; the inspector asks for nothing while
        // the window is open, and keeps showing its image even when asked about another.
        assert_eq!(cache.save_edits(&image, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &image, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        let reads_while_open = worker.metadata_reads.len();
        let elsewhere = image_path("rawstride-inspector-elsewhere.jpg");
        let later = t + Duration::from_secs(1);
        assert_eq!(
            cache.inspector_request(Some(&elsewhere), true, true, later, &mut worker),
            None
        );
        assert_eq!(
            cache.inspector_request(Some(&image), true, true, later, &mut worker),
            None
        );
        assert_eq!(worker.metadata_reads.len(), reads_while_open);
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Ready(&empty_read())
        );

        // The window closes: the inspector reads its image again at once.
        cache.close_window();
        cache.inspector_request(Some(&image), true, false, later, &mut worker);
        assert_eq!(worker.metadata_reads.len(), reads_while_open + 1);
        assert_eq!(
            worker.metadata_reads.last().map(|(_, path)| path),
            Some(&image)
        );
    }

    #[test]
    fn the_windows_read_is_unaffected_by_the_inspectors() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let shown = image_path("rawstride-inspector-beside-a.ARW");
        let window = image_path("rawstride-inspector-beside-b.ARW");
        inspector_read_sent(&mut cache, &shown, Instant::now(), &mut worker);
        assert_eq!(worker.metadata_reads, [(500, shown.clone())]);

        // The window's read is sent at once although the inspector's is in flight.
        assert!(cache.open_window(&window, &mut worker));
        assert_eq!(
            worker.metadata_reads,
            [(500, shown.clone()), (501, window.clone())]
        );

        // Each result goes to its own reader.
        worker
            .events
            .push_back(metadata_read(501, &window, Err("fönstrets fel".to_owned())));
        worker
            .events
            .push_back(metadata_read(500, &shown, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_window_read(),
            Some(Err("fönstrets fel".to_owned()))
        );
        assert_eq!(
            cache.inspector_state(&shown),
            InspectorState::Ready(&empty_read())
        );
    }

    #[test]
    fn a_folder_change_empties_the_inspector_and_the_same_folder_keeps_it() {
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3)]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-folder.ARW");
        if let Err(error) = cache.begin_load(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());

        // The same folder loaded again (contact sheet ↔ loupe) keeps the values.
        if let Err(error) = cache.begin_load(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Ready(&empty_read())
        );

        // Pruning keeps an image still open.
        cache.prune(|path| path == image);
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Ready(&empty_read())
        );

        // Another folder empties them.
        let elsewhere = image_path("rawstride-inspector-elsewhere.ARW");
        if let Err(error) = cache.begin_load(vec![elsewhere], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.inspector_state(&image), InspectorState::Loading);
    }

    /// "Reload Folder" (ADR 0026 §3.1, T241): `begin_load` of the same files keeps the
    /// inspector's result, `begin_reload` empties it; both send the folder read again.
    #[test]
    fn a_reload_empties_the_inspector_and_a_load_of_the_same_folder_keeps_it() {
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3)]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-reload.ARW");
        if let Err(error) = cache.begin_load(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.read_attempts.len(), 1);

        if let Err(error) = cache.begin_load(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(
            cache.inspector_state(&image),
            InspectorState::Ready(&empty_read())
        );
        assert_eq!(worker.read_attempts.len(), 2, "the folder read sent again");
        assert_eq!(cache.load_request, Some(2));

        if let Err(error) = cache.begin_reload(vec![image.clone()], &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.inspector_state(&image), InspectorState::Loading);
        assert_eq!(worker.read_attempts.len(), 3, "the folder read sent again");
        assert_eq!(worker.read_attempts.last(), Some(&vec![image]));
        assert_eq!(cache.load_request, Some(3));
    }

    /// "Reload Folder" while writes are on their way (ADR 0026 §3.1, T241): with one rating write
    /// sent, one queued and one turn queued, the shown ratings and orientation stay the written
    /// ones after `begin_reload`, the answer of the folder read sent before the reload is
    /// ignored, and the reload's own read of the old values does not undo them either.
    #[test]
    fn a_reload_keeps_the_writes_on_their_way_and_ignores_the_earlier_read() {
        let a = turn_file("rawstride-reload-writes-a.ARW");
        let b = turn_file("rawstride-reload-writes-b.ARW");
        let files = vec![a.clone(), b.clone()];
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3)]);
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(files.clone(), &mut worker) {
            panic!("current directory should be available: {error}");
        }
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 1,
            result: Ok(HashMap::new()),
            orientations: HashMap::from([(a.clone(), 6)]),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_orientation_changes(), vec![(a.clone(), Some(6))]);

        // One rating write sent, one queued, one turn queued.
        if let Err(error) = cache.set_rating(&a, RatingKey::Stars(3)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.write_attempts, vec![a.clone()], "a's write sent");
        if let Err(error) = cache.set_rating(&b, RatingKey::Stars(2)) {
            panic!("supported rating path should be accepted: {error}");
        }
        assert_eq!(cache.turn(std::slice::from_ref(&a), true), Ok(vec![]));
        assert_eq!(cache.take_orientation_changes(), vec![(a.clone(), Some(3))]);
        assert_eq!(cache.pending_rating_writes(), 2);
        assert_eq!(cache.pending_rotation_writes(), 1);
        let shown_a = cache.shown_rating(&a).cloned();
        let shown_b = cache.shown_rating(&b).cloned();
        assert_eq!(shown_a.as_ref().and_then(|rating| rating.stars), Some(3));
        assert_eq!(shown_b.as_ref().and_then(|rating| rating.stars), Some(2));

        // A load of the same folder sends a read (2); the reload sends another (3).
        if let Err(error) = cache.begin_load(files.clone(), &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.load_request, Some(2));
        if let Err(error) = cache.begin_reload(files.clone(), &mut worker) {
            panic!("current directory should be available: {error}");
        }
        assert_eq!(cache.load_request, Some(3));
        assert_eq!(cache.shown_rating(&a).cloned(), shown_a);
        assert_eq!(cache.shown_rating(&b).cloned(), shown_b);
        assert_eq!(cache.orientation(&a), Some(3));
        assert_eq!(cache.pending_rating_writes(), 2);
        assert_eq!(cache.pending_rotation_writes(), 1);

        // The answer of the read sent before the reload is ignored.
        let old_values = HashMap::from([
            (
                a.clone(),
                Rating {
                    stars: Some(5),
                    label: None,
                },
            ),
            (
                b.clone(),
                Rating {
                    stars: Some(1),
                    label: None,
                },
            ),
        ]);
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 2,
            result: Ok(old_values.clone()),
            orientations: HashMap::from([(a.clone(), 8)]),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.load_request,
            Some(3),
            "still waiting for the reload's read"
        );
        assert!(cache.is_loading(Some(&a)));
        assert!(cache.is_loading(Some(&b)));
        assert_eq!(cache.shown_rating(&a).cloned(), shown_a);
        assert_eq!(cache.shown_rating(&b).cloned(), shown_b);
        assert_eq!(cache.orientation(&a), Some(3));
        assert!(cache.take_orientation_changes().is_empty());

        // The reload's own read of the values before the writes keeps the written ones too.
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 3,
            result: Ok(old_values),
            orientations: HashMap::from([(a.clone(), 6)]),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.ratings_ready());
        assert!(!cache.is_loading(Some(&a)));
        assert_eq!(cache.shown_rating(&a).cloned(), shown_a);
        assert_eq!(cache.shown_rating(&b).cloned(), shown_b);
        assert_eq!(cache.orientation(&a), Some(3));
        assert!(cache.take_orientation_changes().is_empty());
    }

    // --- "Apply to All Marked" (ADR 0017 §2.3.1, U12c, T126) ---

    /// The edits the other marked images get in these tests.
    fn headline_edits() -> Vec<Edit> {
        vec![Edit::Set {
            property: "photoshop:Headline".to_owned(),
            field: None,
            value: rawstride_metadata::value::Value::Text("Hav".to_owned()),
        }]
    }

    // T290: the window draws the failed images of a batch in the error colour.
    #[test]
    fn the_status_lines_of_a_batch_mark_only_the_failures_as_errors() {
        let summary = BatchSummary {
            written: 1,
            total: 2,
            failed: vec![
                "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                    .to_owned(),
            ],
            kept: vec![
                "Unresolved conflict kept: rawstride-batch-c.DNG (City)".to_owned(),
                "No new IIM checksum written: rawstride-batch-c.DNG".to_owned(),
            ],
            notices: vec![WriteNotice::IimConvertedToUtf8],
            left_count: None,
            note: NoteLines::default(),
        };
        let lines = summary.status_lines();
        assert_eq!(
            lines
                .iter()
                .map(|line| line.text.clone())
                .collect::<Vec<_>>(),
            summary.lines()
        );
        assert_eq!(
            lines.iter().map(|line| line.error).collect::<Vec<_>>(),
            [false, true, false, false, false]
        );
        assert_eq!(
            lines.get(1),
            Some(&StatusLine {
                text: "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                    .to_owned(),
                error: true,
            })
        );
    }

    /// The three images of a batch: the window's JPEG, an ARW and a DNG.
    fn batch_images() -> (PathBuf, PathBuf, PathBuf) {
        (
            image_path("rawstride-batch-a.jpg"),
            image_path("rawstride-batch-b.ARW"),
            image_path("rawstride-batch-c.DNG"),
        )
    }

    fn start_three(
        cache: &mut MetadataCache,
        worker: &mut FakeSubmit,
    ) -> (PathBuf, PathBuf, PathBuf) {
        let (a, b, c) = batch_images();
        let others = vec![(b.clone(), headline_edits()), (c.clone(), headline_edits())];
        assert!(cache.start_batch(&a, title_edits(), others, worker));
        (a, b, c)
    }

    #[test]
    fn a_batch_sends_one_write_per_file_as_the_queue_takes_them() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(2);
        let mut cache = MetadataCache::default();

        let (a, b, c) = start_three(&mut cache, &mut worker);

        // The window's image first with its own edits, then the others with the changed fields.
        assert_eq!(
            worker.edits_writes,
            [
                (900, a.clone(), title_edits()),
                (901, b.clone(), headline_edits())
            ]
        );
        assert!(cache.batch_running());
        assert_eq!(cache.batch_progress(), Some((1, 3)));
        // The queue is still full: nothing more is sent.
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.edits_writes.len(), 2);
        // The queue takes the third.
        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            worker.edits_writes.get(2),
            Some(&(902, c.clone(), headline_edits()))
        );

        // Neither the window's own write nor a second batch is sent while it runs.
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));
        assert!(!cache.start_batch(&a, title_edits(), Vec::new(), &mut worker));
        assert_eq!(worker.edits_writes.len(), 3);
        assert!(cache.take_editor_events().is_empty());
        assert!(cache.batch_running());
    }

    #[test]
    fn no_batch_starts_while_the_windows_write_runs() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, _) = batch_images();
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));

        assert!(!cache.start_batch(&a, title_edits(), vec![(b, headline_edits())], &mut worker));

        assert_eq!(worker.edits_writes.len(), 1);
        assert!(!cache.batch_running());
    }

    #[test]
    fn one_failure_stops_nothing_and_the_summary_counts_failures_and_kept_conflicts() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        assert_eq!(worker.edits_writes.len(), 3);
        assert_eq!(cache.batch_progress(), Some((1, 3)));

        // The ARW fails; the others still answer.
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.batch_progress(), Some((2, 3)));
        let window_notices = vec![
            WriteNotice::DigestNotWritten,
            WriteNotice::ConflictKept {
                property: "photoshop:State".to_owned(),
            },
        ];
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(window_notices.clone()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.batch_progress(), Some((3, 3)));
        assert!(cache.take_editor_events().is_empty());
        assert!(
            worker.metadata_reads.is_empty(),
            "the window's image is read again only when every write has answered"
        );

        worker.events.push_back(edits_written(
            902,
            &c,
            Ok(report(vec![
                WriteNotice::ConflictKept {
                    property: "photoshop:City".to_owned(),
                },
                WriteNotice::DigestNotWritten,
            ])),
        ));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.batch_running());
        assert_eq!(cache.batch_progress(), None);
        let summary = BatchSummary {
            written: 2,
            total: 3,
            failed: vec![
                "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                    .to_owned(),
            ],
            kept: vec![
                "Unresolved conflict kept: rawstride-batch-c.DNG (City)".to_owned(),
                "No new IIM checksum written: rawstride-batch-c.DNG".to_owned(),
            ],
            notices: window_notices,
            left_count: None,
            note: NoteLines::default(),
        };
        assert_eq!(
            summary.lines(),
            [
                "Written to 2 of 3 images.",
                "Could not save metadata for rawstride-batch-b.ARW: the file is read-only",
                "Unresolved conflict kept: rawstride-batch-c.DNG (City)",
                "No new IIM checksum written: rawstride-batch-c.DNG",
                "No new IIM checksum was written, because IIM and XMP still differ",
                "Province or State: the conflict is unresolved and was not written",
            ]
        );
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::BatchDone(summary)]
        );

        // Then the window's image is read again and the read refills the form.
        assert_eq!(worker.metadata_reads, [(500, a.clone())]);
        assert!(cache.editor_reloading());
        worker
            .events
            .push_back(metadata_read(500, &a, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.editor_reloading());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::Reloaded {
                path: a,
                result: Ok(empty_read()),
            }]
        );
    }

    #[test]
    fn a_list_with_qualifiers_kept_in_another_image_is_a_summary_line() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        assert_eq!(worker.edits_writes.len(), 3);

        let window_notices = vec![WriteNotice::QualifiersKept {
            property: "dc:subject".to_owned(),
        }];
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(window_notices.clone()))));
        assert!(cache.poll(&mut worker).is_empty());
        // The second image answers before the first other one.
        worker.events.push_back(edits_written(
            902,
            &c,
            Ok(report(vec![
                WriteNotice::ConflictKept {
                    property: "photoshop:City".to_owned(),
                },
                WriteNotice::QualifiersKept {
                    property: "dc:subject".to_owned(),
                },
            ])),
        ));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_editor_events().is_empty());
        worker.events.push_back(edits_written(
            901,
            &b,
            Ok(report(vec![WriteNotice::QualifiersKept {
                property: "dc:subject".to_owned(),
            }])),
        ));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.batch_running());
        let summary = BatchSummary {
            written: 3,
            total: 3,
            failed: Vec::new(),
            kept: vec![
                "Unresolved conflict kept: rawstride-batch-c.DNG (City)".to_owned(),
                "List with qualifiers not written: rawstride-batch-c.DNG (Keywords)".to_owned(),
                "List with qualifiers not written: rawstride-batch-b.ARW (Keywords)".to_owned(),
            ],
            notices: window_notices,
            left_count: None,
            note: NoteLines::default(),
        };
        assert_eq!(
            summary.lines(),
            [
                "Written to 3 of 3 images.",
                "Unresolved conflict kept: rawstride-batch-c.DNG (City)",
                "List with qualifiers not written: rawstride-batch-c.DNG (Keywords)",
                "List with qualifiers not written: rawstride-batch-b.ARW (Keywords)",
                "Keywords was not written: it has qualifiers RawStride cannot keep",
            ]
        );
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::BatchDone(summary)]
        );
    }

    #[test]
    fn every_notice_of_another_image_is_a_summary_line() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        assert_eq!(worker.edits_writes.len(), 3);

        let window_notices = vec![
            WriteNotice::Truncated {
                property: "photoshop:Headline".to_owned(),
            },
            WriteNotice::IimConvertedToUtf8,
        ];
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(window_notices.clone()))));
        assert!(cache.poll(&mut worker).is_empty());
        // The second other image answers before the first.
        worker.events.push_back(edits_written(
            902,
            &c,
            Ok(report(vec![
                WriteNotice::DigestNotWritten,
                WriteNotice::Truncated {
                    property: "dc:title".to_owned(),
                },
                WriteNotice::IimConvertedToUtf8,
            ])),
        ));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_editor_events().is_empty());
        worker.events.push_back(edits_written(
            901,
            &b,
            Ok(report(vec![
                WriteNotice::ConflictKept {
                    property: "photoshop:City".to_owned(),
                },
                WriteNotice::DigestNotWritten,
            ])),
        ));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.batch_running());
        let summary = BatchSummary {
            written: 3,
            total: 3,
            failed: Vec::new(),
            kept: vec![
                "No new IIM checksum written: rawstride-batch-c.DNG".to_owned(),
                "Truncated in IIM: rawstride-batch-c.DNG (Title)".to_owned(),
                "IIM texts rewritten as UTF-8: rawstride-batch-c.DNG".to_owned(),
                "Unresolved conflict kept: rawstride-batch-b.ARW (City)".to_owned(),
                "No new IIM checksum written: rawstride-batch-b.ARW".to_owned(),
            ],
            notices: window_notices,
            left_count: None,
            note: NoteLines::default(),
        };
        assert_eq!(
            summary.lines(),
            [
                "Written to 3 of 3 images.",
                "No new IIM checksum written: rawstride-batch-c.DNG",
                "Truncated in IIM: rawstride-batch-c.DNG (Title)",
                "IIM texts rewritten as UTF-8: rawstride-batch-c.DNG",
                "Unresolved conflict kept: rawstride-batch-b.ARW (City)",
                "No new IIM checksum written: rawstride-batch-b.ARW",
                "Headline was truncated in IIM; XMP has the whole text",
                "The IIM texts were rewritten as UTF-8",
            ]
        );
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::BatchDone(summary)]
        );
    }

    #[test]
    fn the_window_reads_its_image_again_after_the_batch_as_after_its_own_write() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, _) = batch_images();
        assert!(cache.open_window(&a, &mut worker));
        worker
            .events
            .push_back(metadata_read(500, &a, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.take_window_read(), Some(Ok(empty_read())));
        assert!(cache.start_batch(
            &a,
            title_edits(),
            vec![(b.clone(), headline_edits())],
            &mut worker
        ));

        // Another image written: the window reads nothing.
        worker
            .events
            .push_back(edits_written(901, &b, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads.len(), 1);

        // The window's image written, the last answer: the read after the batch (501) and the
        // window's own new read (502).
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            worker.metadata_reads,
            [(500, a.clone()), (501, a.clone()), (502, a)]
        );
    }

    #[test]
    fn a_stopped_worker_fails_the_rest_of_the_batch() {
        // Refused when sent: every image fails at once, and the batch ends.
        let mut worker = FakeSubmit::new([]);
        worker.edits_stopped = true;
        let mut cache = MetadataCache::default();
        let (a, _, _) = start_three(&mut cache, &mut worker);
        assert!(!cache.batch_running());
        assert_eq!(
            cache.take_editor_events(),
            [EditorEvent::BatchDone(BatchSummary {
                written: 0,
                total: 3,
                failed: vec![
                    "Could not save metadata for rawstride-batch-a.jpg: metadata writing has \
                     stopped"
                        .to_owned(),
                    "Could not save metadata for rawstride-batch-b.ARW: metadata writing has \
                     stopped"
                        .to_owned(),
                    "Could not save metadata for rawstride-batch-c.DNG: metadata writing has \
                     stopped"
                        .to_owned(),
                ],
                kept: Vec::new(),
                notices: Vec::new(),
                left_count: None,
                note: NoteLines::default(),
            })]
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.metadata_reads, [(500, a)]);

        // Stopped while one is sent and two wait: all three fail.
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        let (a, _, _) = start_three(&mut cache, &mut worker);
        assert_eq!(worker.edits_writes.len(), 1);
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert!(!cache.batch_running());
        let events = cache.take_editor_events();
        let Some(EditorEvent::BatchDone(summary)) = events.first() else {
            panic!("the batch should end: {events:?}");
        };
        assert_eq!(summary.written, 0);
        assert_eq!(summary.failed.len(), 3);
        assert_eq!(
            events.get(1),
            Some(&EditorEvent::Reloaded {
                path: a,
                result: Err("metadata writing has stopped".to_owned()),
            })
        );
    }

    #[test]
    fn the_exit_wait_counts_the_batch_and_lists_its_pending_and_failed_files() {
        // One sent and one waiting: the full wait, then both listed.
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        let (a, b, _) = batch_images();
        assert!(cache.start_batch(
            &a,
            title_edits(),
            vec![(b.clone(), headline_edits())],
            &mut worker
        ));
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert!(unsaved.failed.is_empty());
        assert_eq!(
            unsaved.pending,
            ["rawstride-batch-a.jpg", "rawstride-batch-b.ARW"]
        );

        // Both answered, one failed: it is listed with its reason and the wait ends.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_batch(
            &a,
            title_edits(),
            vec![(b.clone(), headline_edits())],
            &mut worker
        ));
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get(), start, "no pause was needed");
        assert!(unsaved.pending.is_empty());
        assert_eq!(
            unsaved.failed,
            ["Could not save metadata for rawstride-batch-b.ARW: the file is read-only"]
        );
    }

    // --- a batch that applies a template file (ADR 0017 U13-Q8, U13-Q27, T302) ---

    fn headline_template() -> TemplateFile {
        TemplateFile {
            fields: vec![(
                "photoshop:Headline".to_owned(),
                rawstride_metadata::value::Value::Text("Hav".to_owned()),
            )],
            add: Vec::new(),
        }
    }

    fn start_template_three(
        cache: &mut MetadataCache,
        worker: &mut FakeSubmit,
    ) -> (PathBuf, PathBuf, PathBuf) {
        let (a, b, c) = batch_images();
        assert!(cache.start_template_batch(
            vec![a.clone(), b.clone(), c.clone()],
            headline_template(),
            worker
        ));
        (a, b, c)
    }

    #[test]
    fn a_template_batch_sends_one_request_per_image_and_keeps_its_summary_for_the_main_window() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();

        let (a, b, c) = start_template_three(&mut cache, &mut worker);

        // One request per image, in the order given, each with the template.
        assert_eq!(
            worker.template_writes,
            [
                (900, a.clone(), headline_template()),
                (901, b.clone(), headline_template()),
                (902, c.clone(), headline_template()),
            ]
        );
        assert!(worker.edits_writes.is_empty());
        assert!(cache.batch_running());
        assert_eq!(cache.batch_progress(), Some((1, 3)));
        assert_eq!(cache.template_batch_progress(), Some((1, 3)));

        worker
            .events
            .push_back(edits_written(901, &b, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.template_batch_progress(), Some((2, 3)));
        assert_eq!(cache.take_template_batch_done(), None);

        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(902, &c, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.batch_running());
        assert_eq!(cache.batch_progress(), None);
        assert_eq!(cache.template_batch_progress(), None);
        assert_eq!(
            cache.take_template_batch_done(),
            Some(BatchSummary {
                written: 3,
                total: 3,
                failed: Vec::new(),
                kept: Vec::new(),
                notices: Vec::new(),
                left_count: None,
                note: NoteLines::default(),
            })
        );
        // Taken once, and never given to the metadata window.
        assert_eq!(cache.take_template_batch_done(), None);
        assert!(cache.take_editor_events().is_empty());
        // No image is read again: no window or inspector is open on them.
        assert!(!cache.editor_reloading());
        assert!(cache.poll(&mut worker).is_empty());
        assert!(worker.metadata_reads.is_empty());
    }

    // --- Set Position for Marked's batch (ADR 0028 L5-Q9, T593) ---

    fn position_edits(longitude: &str) -> Vec<Edit> {
        vec![Edit::Position {
            position: Some(rawstride_metadata::edit::PositionEdit {
                latitude: "20.000000".to_owned(),
                longitude: longitude.to_owned(),
                altitude: None,
            }),
            keep_other: true,
        }]
    }

    #[test]
    fn a_position_batch_is_kept_apart_from_a_template_batch_and_marks_its_own_answers() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = batch_images();
        assert!(!cache.start_position_batch(Vec::new(), &mut worker));
        assert!(!cache.batch_running());

        let images = vec![
            (a.clone(), position_edits("1.000000")),
            (b.clone(), position_edits("2.000000")),
            (c.clone(), position_edits("3.000000")),
        ];
        assert!(cache.start_position_batch(images, &mut worker));
        assert_eq!(
            worker.edits_writes,
            [
                (900, a.clone(), position_edits("1.000000")),
                (901, b.clone(), position_edits("2.000000")),
                (902, c.clone(), position_edits("3.000000")),
            ]
        );
        assert!(cache.batch_running());
        assert!(cache.position_batch_running());
        // Tasks counts it as every editor batch; the status line's template progress does not.
        assert_eq!(cache.batch_progress(), Some((1, 3)));
        assert_eq!(cache.template_batch_progress(), None);
        // No other batch or template batch starts meanwhile.
        assert!(!cache.start_template_batch(vec![c.clone()], headline_template(), &mut worker));
        assert!(
            !cache.start_position_batch(vec![(c.clone(), position_edits("4.000000"))], &mut worker)
        );

        // A rating answer for an image of the batch is not the batch's own answer.
        worker.events.push_back(WorkerEvent::RatingWritten {
            id: 77,
            path: a.clone(),
            change: RatingChange::of_stars(Some(2)),
            result: Ok(()),
            kept: None,
            met_other: false,
            note: None,
        });
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        cache.poll(&mut worker);
        let written = cache.take_written();
        let values: Vec<_> = written
            .iter()
            .map(|answer| (answer.path.clone(), answer.succeeded, answer.value.clone()))
            .collect();
        // Only the batch's own successful write is marked; a failed one is not.
        assert_eq!(
            values,
            [
                (a.clone(), true, None),
                (a.clone(), true, Some(WrittenValue::Position)),
                (b.clone(), false, None),
            ]
        );
        assert_eq!(cache.take_position_batch_done(), None);

        worker.events.push_back(edits_written(
            902,
            &c,
            Ok(report(vec![WriteNotice::DigestNotWritten])),
        ));
        cache.poll(&mut worker);
        let written = cache.take_written();
        assert_eq!(written.len(), 1, "{written:?}");
        assert_eq!(written[0].path, c);
        assert_eq!(written[0].value, Some(WrittenValue::Position));
        assert!(!cache.batch_running());
        assert!(!cache.position_batch_running());
        assert_eq!(cache.take_template_batch_done(), None);
        assert_eq!(
            cache.take_position_batch_done(),
            Some(BatchSummary {
                written: 2,
                total: 3,
                failed: vec![
                    "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                        .to_owned(),
                ],
                kept: vec!["No new IIM checksum written: rawstride-batch-c.DNG".to_owned()],
                notices: Vec::new(),
                left_count: None,
                note: NoteLines::default(),
            })
        );
        assert_eq!(cache.take_position_batch_done(), None);
        assert!(cache.take_editor_events().is_empty());

        // The editor's own write afterwards is no position batch's answer.
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));
        let id = worker.edits_writes.last().map(|(id, _, _)| *id).unwrap();
        worker
            .events
            .push_back(edits_written(id, &a, Ok(report(Vec::new()))));
        cache.poll(&mut worker);
        let written = cache.take_written();
        assert!(
            written.iter().all(|answer| answer.value.is_none()),
            "{written:?}"
        );
    }

    #[test]
    fn a_position_batch_waits_for_a_running_batch_and_the_exit_wait_lists_its_failure() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_template_three(&mut cache, &mut worker);
        assert!(
            !cache.start_position_batch(vec![(c.clone(), position_edits("1.000000"))], &mut worker)
        );
        assert!(!cache.position_batch_running());
        assert_eq!(worker.edits_writes.len(), 0);
        for (id, path) in [(900, &a), (901, &b), (902, &c)] {
            worker
                .events
                .push_back(edits_written(id, path, Ok(report(Vec::new()))));
        }
        cache.poll(&mut worker);
        assert_eq!(cache.take_position_batch_done(), None);

        assert!(
            cache.start_position_batch(vec![(a.clone(), position_edits("1.000000"))], &mut worker)
        );
        let id = worker.edits_writes.last().map(|(id, _, _)| *id).unwrap();
        worker
            .events
            .push_back(edits_written(id, &a, Err(WriteError::ReadOnly)));
        let clock = std::cell::Cell::new(Instant::now());
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert!(unsaved.pending.is_empty());
        assert_eq!(
            unsaved.failed,
            ["Could not save metadata for rawstride-batch-a.jpg: the file is read-only"]
        );
    }

    #[test]
    fn a_template_batch_of_no_images_is_refused() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();

        assert!(!cache.start_template_batch(Vec::new(), headline_template(), &mut worker));

        assert!(!cache.batch_running());
        assert!(worker.template_writes.is_empty());
        assert_eq!(cache.take_template_batch_done(), None);
    }

    #[test]
    fn a_failed_image_of_a_template_batch_is_listed_and_the_others_written() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_template_three(&mut cache, &mut worker);

        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        worker
            .events
            .push_back(edits_written(902, &c, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());

        assert!(!cache.batch_running());
        let Some(summary) = cache.take_template_batch_done() else {
            panic!("the batch should be done");
        };
        assert_eq!(
            summary,
            BatchSummary {
                written: 2,
                total: 3,
                failed: vec![
                    "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                        .to_owned(),
                ],
                kept: Vec::new(),
                notices: Vec::new(),
                left_count: None,
                note: NoteLines::default(),
            }
        );
        assert_eq!(
            summary.lines(),
            [
                "Written to 2 of 3 images.",
                "Could not save metadata for rawstride-batch-b.ARW: the file is read-only",
            ]
        );
        assert!(cache.take_editor_events().is_empty());
    }

    #[test]
    fn every_notice_of_every_image_of_a_template_batch_is_listed() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_template_three(&mut cache, &mut worker);

        // The first image has no window behind it: its notices are listed as the others'.
        worker.events.push_back(edits_written(
            900,
            &a,
            Ok(report(vec![
                WriteNotice::ConflictKept {
                    property: "photoshop:City".to_owned(),
                },
                WriteNotice::QualifiersKept {
                    property: "dc:subject".to_owned(),
                },
            ])),
        ));
        // The third answers before the second.
        worker.events.push_back(edits_written(
            902,
            &c,
            Ok(report(vec![
                WriteNotice::Truncated {
                    property: "dc:title".to_owned(),
                },
                WriteNotice::IimConvertedToUtf8,
            ])),
        ));
        worker.events.push_back(edits_written(
            901,
            &b,
            Ok(report(vec![WriteNotice::DigestNotWritten])),
        ));
        assert!(cache.poll(&mut worker).is_empty());

        let Some(summary) = cache.take_template_batch_done() else {
            panic!("the batch should be done");
        };
        assert_eq!(
            summary,
            BatchSummary {
                written: 3,
                total: 3,
                failed: Vec::new(),
                kept: vec![
                    "Unresolved conflict kept: rawstride-batch-a.jpg (City)".to_owned(),
                    "List with qualifiers not written: rawstride-batch-a.jpg (Keywords)".to_owned(),
                    "Truncated in IIM: rawstride-batch-c.DNG (Title)".to_owned(),
                    "IIM texts rewritten as UTF-8: rawstride-batch-c.DNG".to_owned(),
                    "No new IIM checksum written: rawstride-batch-b.ARW".to_owned(),
                ],
                notices: Vec::new(),
                left_count: None,
                note: NoteLines::default(),
            }
        );
        assert!(cache.take_editor_events().is_empty());
    }

    #[test]
    fn a_full_queue_holds_the_rest_of_a_template_batch_until_it_takes_them() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(2);
        let mut cache = MetadataCache::default();

        let (a, b, c) = start_template_three(&mut cache, &mut worker);

        assert_eq!(
            worker.template_writes,
            [(900, a, headline_template()), (901, b, headline_template())]
        );
        assert_eq!(cache.template_batch_progress(), Some((1, 3)));
        // The queue is still full: nothing more is sent.
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.template_writes.len(), 2);
        // The queue takes the third.
        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            worker.template_writes.get(2),
            Some(&(902, c, headline_template()))
        );
        assert!(cache.batch_running());
        assert_eq!(cache.take_template_batch_done(), None);
    }

    #[test]
    fn a_template_batch_and_apply_to_all_marked_never_run_together() {
        // A template batch runs: neither "Apply to All Marked" nor the window's own write is sent.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_template_three(&mut cache, &mut worker);
        assert!(!cache.start_batch(
            &a,
            title_edits(),
            vec![(b.clone(), headline_edits())],
            &mut worker
        ));
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));
        assert!(!cache.start_template_batch(vec![c.clone()], headline_template(), &mut worker));
        assert!(worker.edits_writes.is_empty());
        assert_eq!(worker.template_writes.len(), 3);
        // The window, if open, shows the progress as during its own batch.
        assert_eq!(cache.batch_progress(), Some((1, 3)));

        // "Apply to All Marked" runs: no template batch starts, and its progress is not a
        // template batch's.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        assert!(!cache.start_template_batch(vec![c], headline_template(), &mut worker));
        assert!(worker.template_writes.is_empty());
        assert_eq!(cache.template_batch_progress(), None);
        assert_eq!(cache.batch_progress(), Some((1, 3)));

        // The window's own write runs: no template batch starts.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));
        assert!(!cache.start_template_batch(vec![b], headline_template(), &mut worker));
        assert!(worker.template_writes.is_empty());
        assert!(!cache.batch_running());
    }

    #[test]
    fn write_pending_covers_a_template_batchs_images_until_their_answer() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        let (a, b, c) = batch_images();
        assert!(cache.start_template_batch(
            vec![a.clone(), b.clone()],
            headline_template(),
            &mut worker
        ));

        // One sent, one queued; an image outside the batch is not pending.
        assert!(cache.write_pending(&a));
        assert!(cache.write_pending(&b));
        assert!(!cache.write_pending(&c));

        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.write_pending(&a));
        assert!(cache.write_pending(&b));

        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.write_pending(&b));
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.write_pending(&b));
        assert!(!cache.batch_running());
    }

    #[test]
    fn the_exit_wait_waits_for_a_template_batch_and_lists_its_failed_image() {
        // One sent and one waiting: the full wait, then both listed.
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        let (a, b, _) = batch_images();
        assert!(cache.start_template_batch(
            vec![a.clone(), b.clone()],
            headline_template(),
            &mut worker
        ));
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert!(unsaved.failed.is_empty());
        assert_eq!(
            unsaved.pending,
            ["rawstride-batch-a.jpg", "rawstride-batch-b.ARW"]
        );

        // Both answered, one failed: it is listed with its reason and the wait ends.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_template_batch(
            vec![a.clone(), b.clone()],
            headline_template(),
            &mut worker
        ));
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(901, &b, Err(WriteError::ReadOnly)));
        let clock = std::cell::Cell::new(Instant::now());
        let start = clock.get();
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get(), start, "no pause was needed");
        assert!(unsaved.pending.is_empty());
        assert_eq!(
            unsaved.failed,
            ["Could not save metadata for rawstride-batch-b.ARW: the file is read-only"]
        );
        assert!(!cache.batch_running());
    }

    #[test]
    fn pruning_a_closed_image_empties_the_inspector() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-inspector-pruned.ARW");
        inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());

        cache.prune(|_| false);

        assert_eq!(cache.inspector_state(&image), InspectorState::Loading);
    }

    // --- the answers of the writes for the inspector's Histogram (U7c-Q7, T145) ---

    fn answer(path: &Path, succeeded: bool) -> WriteAnswer {
        WriteAnswer {
            path: path.to_path_buf(),
            succeeded,
            value: None,
        }
    }

    #[test]
    fn the_writes_of_an_editor_save_and_a_rating_key_hand_on_their_paths() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.take_written().is_empty());

        // an editor save that succeeded, then one that failed
        let saved = image_path("rawstride-written-saved.DNG");
        assert_eq!(cache.save_edits(&saved, title_edits(), &mut worker), Ok(()));
        worker
            .events
            .push_back(edits_written(900, &saved, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        let refused = image_path("rawstride-written-refused.jpg");
        assert_eq!(
            cache.save_edits(&refused, title_edits(), &mut worker),
            Ok(())
        );
        worker
            .events
            .push_back(edits_written(901, &refused, Err(WriteError::ReadOnly)));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_written(),
            [answer(&saved, true), answer(&refused, false)]
        );
        // taken once
        assert!(cache.take_written().is_empty());

        // a rating key that succeeded, then one that failed
        let rated = std::env::temp_dir().join("rawstride-written-rated.DNG");
        assert!(cache.set_rating(&rated, RatingKey::Stars(3)).is_ok());
        worker.write_result = Some(Ok(()));
        let _ = cache.poll(&mut worker);
        let _ = cache.poll(&mut worker);
        assert_eq!(
            cache.take_written(),
            [WriteAnswer {
                value: Some(WrittenValue::Rating(RatingChange::of_stars(Some(3)))),
                ..answer(&rated, true)
            }]
        );
        let failed = std::env::temp_dir().join("rawstride-written-failed.DNG");
        assert!(cache.set_rating(&failed, RatingKey::Stars(1)).is_ok());
        worker.write_result = Some(Err("refused".into()));
        let _ = cache.poll(&mut worker);
        let _ = cache.poll(&mut worker);
        let written = cache.take_written();
        assert_eq!(written, [answer(&failed, false)]);
        assert!(!written.iter().any(|written| written.succeeded));
    }

    #[test]
    fn each_rating_answer_carries_its_sent_value_even_with_a_newer_rating_shown() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let path = image_path("rawstride-written-twice.jpg");
        let first = worker.next_write_id;
        cache.set_rating(&path, RatingKey::Stars(2)).unwrap();
        assert!(cache.poll(&mut worker).is_empty());
        let second = worker.next_write_id;
        cache.set_rating(&path, RatingKey::Stars(5)).unwrap();
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.write_attempts, [path.clone(), path.clone()]);
        assert_eq!(cache.current_rating(&path).stars, Some(5));

        for (id, stars) in [(first, 2), (second, 5)] {
            let change = RatingChange::of_stars(Some(stars));
            worker.events.push_back(WorkerEvent::RatingWritten {
                id,
                path: path.clone(),
                change: change.clone(),
                result: Ok(()),
                kept: None,
                met_other: false,
                note: None,
            });
            assert!(cache.poll(&mut worker).is_empty());
            assert_eq!(
                cache.take_written(),
                [WriteAnswer {
                    value: Some(WrittenValue::Rating(change)),
                    ..answer(&path, true)
                }]
            );
            assert_eq!(cache.current_rating(&path).stars, Some(5));
        }
    }

    #[test]
    fn each_write_of_apply_to_all_marked_hands_on_its_path() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        for (id, path, result) in [
            (900, &a, Ok(report(Vec::new()))),
            (901, &b, Err(WriteError::ReadOnly)),
            (902, &c, Ok(report(Vec::new()))),
        ] {
            worker.events.push_back(edits_written(id, path, result));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_written(),
            [answer(&a, true), answer(&b, false), answer(&c, true)]
        );
    }

    // --- the moves and their undo through the cache (ADR 0017 U9b, T173) ---

    fn moved(from: &Path, to: &Path) -> Moved {
        Moved {
            from: from.to_path_buf(),
            to: to.to_path_buf(),
        }
    }

    #[test]
    fn the_fake_records_move_image_and_move_back() {
        let mut worker = FakeSubmit::new([]);
        let image = image_path("rawstride-move-record.ARW");
        let target = image_path("_rejected");
        let extensions = vec!["arw".to_owned(), "jpg".to_owned()];
        let suffixes = vec!["dop".to_owned()];
        assert_eq!(
            MetadataSubmit::move_image(
                &mut worker,
                image.clone(),
                target.clone(),
                extensions.clone(),
                suffixes.clone()
            ),
            Ok(1300)
        );
        let files = vec![moved(&image, &target.join("rawstride-move-record.ARW"))];
        assert_eq!(
            MetadataSubmit::move_back(&mut worker, files.clone()),
            Ok(1301)
        );
        assert_eq!(
            worker.move_images,
            [(1300, image, target, extensions, suffixes)]
        );
        assert_eq!(worker.move_backs, [(1301, files)]);
        assert_eq!(worker.operations, ["move_image", "move_back"]);
    }

    #[test]
    fn a_move_and_a_move_back_reach_take_moves_in_order_and_once() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.take_moves().is_empty());
        let image = image_path("rawstride-move-answer.ARW");
        let target = image_path("_rejected");
        let files = vec![moved(&image, &target.join("rawstride-move-answer.ARW"))];
        worker.events.push_back(WorkerEvent::Moved {
            id: 1300,
            image: image.clone(),
            result: Ok(files.clone()),
        });
        worker.events.push_back(WorkerEvent::MovedBack {
            id: 1301,
            moved: files.clone(),
            result: Err("the file is open in another program".to_owned()),
        });

        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(
            cache.take_moves(),
            [
                MoveAnswer::Moved {
                    id: 1300,
                    image,
                    result: Ok(files.clone()),
                },
                MoveAnswer::MovedBack {
                    id: 1301,
                    moved: files,
                    result: Err("the file is open in another program".to_owned()),
                },
            ]
        );
        // taken once
        assert!(cache.take_moves().is_empty());
        // a move answer is no write answer
        assert!(cache.take_written().is_empty());
    }

    #[test]
    fn is_pending_and_current_rating_follow_the_rating_store() {
        let mut worker = FakeSubmit::new([]);
        // each write's answer is queued when it is sent
        worker.write_result = Some(Ok(()));
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-move-queued.ARW");
        assert!(!cache.is_pending(&image));
        assert_eq!(cache.current_rating(&image), Rating::default());

        assert!(cache.set_rating(&image, RatingKey::Stars(4)).is_ok());
        assert!(cache.is_pending(&image));
        let _ = cache.poll(&mut worker);
        assert!(cache.is_pending(&image), "sent, waiting for its answer");
        let _ = cache.poll(&mut worker);
        assert!(!cache.is_pending(&image), "answered");
        assert!(cache.set_rating(&image, RatingKey::Reject).is_ok());

        // an X shows `is_pending` until `poll` applies its answer
        assert!(cache.is_pending(&image));
        assert_eq!(
            cache.current_rating(&image),
            Rating {
                stars: Some(-1),
                label: None,
            }
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.is_pending(&image), "sent, waiting for its answer");
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.is_pending(&image), "answered");
        assert_eq!(cache.current_rating(&image).stars, Some(-1));
        assert_eq!(worker.write_attempts, [image.clone(), image]);
    }

    #[test]
    fn write_pending_follows_rating_editor_and_batch_writes() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Ok(()));
        let mut cache = MetadataCache::default();
        let rated = image_path("rawstride-open-wait-rated.ARW");
        let other = image_path("rawstride-open-wait-other.jpg");
        assert!(!cache.write_pending(&rated));

        // a queued rating write, then sent, then answered
        assert!(cache.set_rating(&rated, RatingKey::Stars(3)).is_ok());
        assert!(cache.write_pending(&rated), "queued");
        assert!(!cache.write_pending(&other));
        let _ = cache.poll(&mut worker);
        assert!(cache.write_pending(&rated), "sent, waiting for its answer");
        let _ = cache.poll(&mut worker);
        assert!(!cache.write_pending(&rated), "answered");

        // the editor's write in flight, then answered
        let edited = image_path("rawstride-open-wait-edited.jpg");
        assert_eq!(
            cache.save_edits(&edited, title_edits(), &mut worker),
            Ok(())
        );
        assert!(cache.write_pending(&edited));
        assert!(!cache.write_pending(&other));
        worker
            .events
            .push_back(edits_written(900, &edited, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.editor_saving());
        assert!(!cache.write_pending(&edited), "answered");
    }

    #[test]
    fn write_pending_covers_a_batchs_queued_and_sent_images() {
        let mut worker = FakeSubmit::new([]);
        // the first write is taken, the later ones stay in the batch's queue
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        let other = image_path("rawstride-open-wait-batch-other.jpg");
        assert_eq!(worker.edits_writes.len(), 1);

        assert!(cache.write_pending(&a), "in flight");
        assert!(cache.write_pending(&b), "queued");
        assert!(cache.write_pending(&c), "queued");
        assert!(!cache.write_pending(&other));

        // a answers, the queue takes b and c
        worker.edits_capacity = None;
        worker
            .events
            .push_back(edits_written(900, &a, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.write_pending(&a), "answered");
        assert!(cache.write_pending(&b));
        assert!(cache.write_pending(&c));

        worker
            .events
            .push_back(edits_written(901, &b, Ok(report(Vec::new()))));
        worker
            .events
            .push_back(edits_written(902, &c, Ok(report(Vec::new()))));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.batch_running());
        assert!(!cache.write_pending(&b), "answered");
        assert!(!cache.write_pending(&c), "answered");
    }

    #[test]
    fn is_pending_lasts_until_a_failed_x_is_polled_and_rolled_back() {
        let mut worker = FakeSubmit::new([]);
        worker.write_result = Some(Err("read-only".to_owned()));
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-move-pending-failed.ARW");

        assert!(cache.set_rating(&image, RatingKey::Reject).is_ok());
        assert!(cache.is_pending(&image));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.is_pending(&image), "sent, waiting for its answer");
        assert_eq!(cache.current_rating(&image).stars, Some(-1));

        // the answer is polled: no longer pending, and the reject is rolled back
        assert_eq!(cache.poll(&mut worker).len(), 1);
        assert!(!cache.is_pending(&image));
        assert_ne!(cache.current_rating(&image).stars, Some(-1));
    }

    #[test]
    fn restore_rating_queues_the_rating() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-move-restored.ARW");
        // A label set after the X stays: only the stars are given back.
        assert!(cache.set_rating(&image, RatingKey::Reject).is_ok());
        assert!(cache.set_rating(&image, RatingKey::Label("Green")).is_ok());

        assert_eq!(cache.restore_rating(&image, Some(3)), Ok(()));

        assert!(cache.is_pending(&image));
        assert_eq!(
            cache.current_rating(&image),
            Rating {
                stars: Some(3),
                label: Some("Green".to_owned()),
            }
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.is_pending(&image));
        assert_eq!(worker.write_attempts, [image]);
        // an unsupported file is refused, as by a rating key
        assert_eq!(
            cache.restore_rating(&image_path("rawstride-move-notes.txt"), Some(3)),
            Err(RatingRefused::Unsupported)
        );
    }

    #[test]
    fn has_image_is_true_for_a_loaded_image_and_false_for_another() {
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = MetadataCache::default();
        let loaded = image_path("rawstride-move-loaded.ARW");
        let files = match cache.begin_load(vec![loaded.clone()], &mut worker) {
            Ok(files) => files,
            Err(error) => panic!("current directory should be available: {error}"),
        };
        assert_eq!(files, std::slice::from_ref(&loaded));

        assert!(cache.has_image(&loaded));
        assert!(!cache.has_image(&image_path("rawstride-move-other.ARW")));
    }

    // --- the deletes through the cache (ADR 0018 B3, T188) ---

    #[test]
    fn the_fake_records_prepare_delete_and_delete_image() {
        let mut worker = FakeSubmit::new([]);
        let a = image_path("rawstride-delete-record-a.ARW");
        let b = image_path("rawstride-delete-record-b.ARW");
        let extensions = vec!["arw".to_owned(), "jpg".to_owned()];
        let suffixes = vec!["dop".to_owned()];
        assert_eq!(
            MetadataSubmit::prepare_delete(
                &mut worker,
                vec![a.clone(), b.clone()],
                extensions.clone(),
                suffixes.clone()
            ),
            Ok(1700)
        );
        assert_eq!(
            MetadataSubmit::delete_image(
                &mut worker,
                a.clone(),
                extensions.clone(),
                suffixes.clone()
            ),
            Ok(1701)
        );
        assert_eq!(
            worker.prepare_deletes,
            [(
                1700,
                vec![a.clone(), b],
                extensions.clone(),
                suffixes.clone()
            )]
        );
        assert_eq!(worker.delete_images, [(1701, a, extensions, suffixes)]);
        assert_eq!(worker.operations, ["prepare_delete", "delete_image"]);
    }

    #[test]
    fn a_delete_prepared_and_a_deleted_reach_take_deletes_in_order_and_once() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.take_deletes().is_empty());
        let image = image_path("rawstride-delete-answer.ARW");
        let sidecar = image_path("rawstride-delete-answer.ARW.dop");
        let card = image_path("rawstride-delete-card.ARW");
        let prepared = vec![
            PreparedDelete {
                image: image.clone(),
                result: Ok(rawstride_metadata::DeleteGroup {
                    drive: "D:/".into(),
                    capacity: u64::MAX,
                    files: vec![image.clone(), sidecar.clone()],
                    bytes: 1234,
                }),
            },
            PreparedDelete {
                image: card.clone(),
                result: Err(DeleteError {
                    file: card,
                    reason: rawstride_metadata::DeleteRefusal::Card,
                    left: Vec::new(),
                    deleted: Vec::new(),
                }),
            },
        ];
        worker.events.push_back(WorkerEvent::DeletePrepared {
            id: 1700,
            images: prepared.clone(),
        });
        worker.events.push_back(WorkerEvent::Deleted {
            id: 1701,
            image: image.clone(),
            result: Ok(vec![image.clone(), sidecar.clone()]),
        });

        assert!(cache.poll(&mut worker).is_empty());

        assert_eq!(
            cache.take_deletes(),
            [
                DeleteAnswer::Prepared {
                    id: 1700,
                    images: prepared,
                },
                DeleteAnswer::Deleted {
                    id: 1701,
                    image: image.clone(),
                    result: Ok(vec![image, sidecar]),
                },
            ]
        );
        // taken once
        assert!(cache.take_deletes().is_empty());
        // a delete answer is no move answer and no write answer
        assert!(cache.take_moves().is_empty());
        assert!(cache.take_written().is_empty());
    }

    /// A cache with `files` loaded through `worker` (T188).
    fn loaded_cache(files: &[PathBuf], worker: &mut FakeSubmit) -> MetadataCache {
        let mut cache = MetadataCache::default();
        if let Err(error) = cache.begin_load(files.to_vec(), worker) {
            panic!("current directory should be available: {error}");
        }
        cache
    }

    #[test]
    fn forget_deleted_removes_a_loaded_image_and_keeps_the_others() {
        let mut worker = FakeSubmit::new([Ok(7)]);
        let deleted = image_path("rawstride-forget-loaded.ARW");
        let kept = image_path("rawstride-forget-kept.ARW");
        let mut cache = loaded_cache(&[deleted.clone(), kept.clone()], &mut worker);
        assert!(cache.has_image(&deleted));

        cache.forget_deleted(std::slice::from_ref(&deleted));

        assert!(!cache.has_image(&deleted));
        assert!(cache.has_image(&kept));
    }

    #[test]
    fn forget_deleted_clears_the_inspectors_image_only_when_it_is_deleted() {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-forget-inspector.ARW");
        inspector_read_sent(&mut cache, &image, Instant::now(), &mut worker);
        worker
            .events
            .push_back(metadata_read(500, &image, Ok(empty_read())));
        assert!(cache.poll(&mut worker).is_empty());

        // another image deleted: the inspector keeps its image and its result
        cache.forget_deleted(&[image_path("rawstride-forget-other.ARW")]);
        assert!(cache.inspector.image.is_some());
        assert!(matches!(
            cache.inspector_state(&image),
            InspectorState::Ready(_)
        ));

        // its own image deleted: cleared
        cache.forget_deleted(std::slice::from_ref(&image));
        assert!(cache.inspector.image.is_none());
    }

    #[test]
    fn forget_deleted_drops_the_rating_of_an_image_without_a_pending_write() {
        let mut worker = FakeSubmit::new([Ok(7)]);
        let deleted = image_path("rawstride-forget-rated.ARW");
        let kept = image_path("rawstride-forget-rated-kept.ARW");
        let mut cache = loaded_cache(&[deleted.clone(), kept.clone()], &mut worker);
        let ratings = HashMap::from([
            (deleted.clone(), Rating::default()),
            (kept.clone(), Rating::default()),
        ]);
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 7,
            result: Ok(ratings),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.ratings.contains(&deleted));
        assert!(!cache.is_pending(&deleted));

        cache.forget_deleted(std::slice::from_ref(&deleted));

        assert!(!cache.ratings.contains(&deleted));
        assert!(cache.ratings.contains(&kept));
    }

    #[test]
    fn forget_deleted_keeps_a_rating_write_that_is_still_queued() {
        let mut cache = MetadataCache::default();
        let image = image_path("rawstride-forget-queued.ARW");
        assert!(cache.set_rating(&image, RatingKey::Stars(2)).is_ok());
        assert!(cache.is_pending(&image));

        cache.forget_deleted(std::slice::from_ref(&image));

        assert!(cache.is_pending(&image));
        assert!(cache.ratings.contains(&image));
    }

    #[test]
    fn forget_deleted_takes_a_deleted_path_out_of_a_waiting_folder_read() {
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull), Ok(8)]);
        let deleted = image_path("rawstride-forget-pending-a.ARW");
        let kept = image_path("rawstride-forget-pending-b.ARW");
        let mut cache = loaded_cache(&[deleted.clone(), kept.clone()], &mut worker);
        assert!(cache.pending_read.is_some());

        cache.forget_deleted(std::slice::from_ref(&deleted));

        assert_eq!(cache.pending_read, Some(vec![kept.clone()]));
        // the retry asks only for the image that is left
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.read_attempts.last(), Some(&vec![kept]));
        assert!(cache.pending_read.is_none());

        // when every waiting path is deleted, nothing waits to be sent
        let mut worker = FakeSubmit::new([Err(SubmitError::QueueFull)]);
        let mut cache = loaded_cache(std::slice::from_ref(&deleted), &mut worker);
        cache.forget_deleted(std::slice::from_ref(&deleted));
        assert!(cache.pending_read.is_none());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.read_attempts.len(), 1, "no empty read is sent");
    }

    // --- the read of only the new files and Reload Folder's embedded turns (ADR 0026 F3, T250) ---

    /// A folder read answered for `cache` with `ratings` (T250).
    fn answer_read(
        cache: &mut MetadataCache,
        worker: &mut FakeSubmit,
        id: RequestId,
        result: Result<HashMap<PathBuf, Rating>, String>,
    ) -> Vec<String> {
        worker.events.push_back(WorkerEvent::RatingsRead {
            id,
            result,
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::new(),
        });
        cache.poll(worker)
    }

    fn preserved_read<const N: usize>(id: RequestId, names: [(PathBuf, &str); N]) -> WorkerEvent {
        WorkerEvent::RatingsRead {
            id,
            result: Ok(HashMap::new()),
            orientations: HashMap::new(),
            capture_times: HashMap::new(),
            preserved_names: HashMap::from(names.map(|(path, name)| (path, name.to_owned()))),
        }
    }

    #[test]
    fn folder_read_records_preserved_names_and_absences() {
        let named = image_path("named.jpg");
        let missing = image_path("missing.jpg");
        let unsupported = image_path("a.png");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1)]);
        cache
            .begin_load(
                vec![named.clone(), missing.clone(), unsupported.clone()],
                &mut worker,
            )
            .unwrap();
        assert_eq!(cache.preserved(&named), Preserved::Unread);
        assert_eq!(
            cache.preserved(&image_path("outside.jpg")),
            Preserved::Unread
        );
        assert_eq!(cache.preserved(&unsupported), Preserved::Absent);
        assert!(cache.take_preserved_changed());
        assert!(!cache.take_preserved_changed());

        worker
            .events
            .push_back(preserved_read(1, [(named.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.preserved(&named), Preserved::Name("IMG_1.ARW".into()));
        assert_eq!(cache.preserved(&missing), Preserved::Absent);
        assert!(cache.take_preserved_changed());
        assert!(!cache.take_preserved_changed());
    }

    #[test]
    fn failed_folder_read_records_preserved_absences() {
        let paths = vec![image_path("named.jpg"), image_path("missing.jpg")];
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1)]);
        cache.begin_load(paths.clone(), &mut worker).unwrap();
        assert!(answer_read(&mut cache, &mut worker, 1, Err("read failed".into())).is_empty());
        assert!(
            paths
                .iter()
                .all(|path| cache.preserved(path) == Preserved::Absent)
        );
        assert!(cache.take_preserved_changed());
    }

    #[test]
    fn reload_keeps_preserved_names_until_answer_and_other_loads_keep_them() {
        let path = image_path("folder/export.jpg");
        let other = image_path("other/image.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3)]);
        cache.begin_load(vec![path.clone()], &mut worker).unwrap();
        worker
            .events
            .push_back(preserved_read(1, [(path.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_preserved_changed());

        cache.begin_reload(vec![path.clone()], &mut worker).unwrap();
        assert_eq!(cache.preserved(&path), Preserved::Name("IMG_1.ARW".into()));
        assert!(!cache.take_preserved_changed());
        worker
            .events
            .push_back(preserved_read(2, [(path.clone(), "IMG_2.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_preserved_changed());

        cache.begin_load(vec![other], &mut worker).unwrap();
        worker.events.push_back(preserved_read(3, []));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.preserved(&path), Preserved::Name("IMG_2.ARW".into()));
        cache.prune(|kept| kept != path);
        assert_eq!(cache.preserved(&path), Preserved::Unread);
    }

    #[test]
    fn added_files_record_preserved_names_and_failures() {
        let named = image_path("added.jpg");
        let failed = image_path("failed.jpg");
        let unsupported = image_path("added.png");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1), Ok(2)]);
        cache
            .add_files(vec![named.clone(), unsupported.clone()], &mut worker)
            .unwrap();
        cache.add_files(vec![failed.clone()], &mut worker).unwrap();
        worker
            .events
            .push_back(preserved_read(1, [(named.clone(), "IMG_1.ARW")]));
        assert_eq!(
            answer_read(&mut cache, &mut worker, 2, Err("read failed".into())).len(),
            1
        );
        assert_eq!(cache.preserved(&named), Preserved::Name("IMG_1.ARW".into()));
        assert_eq!(cache.preserved(&failed), Preserved::Absent);
        assert_eq!(cache.preserved(&unsupported), Preserved::Absent);
    }

    #[test]
    fn unresolved_folder_files_record_preserved_absences() {
        let path = image_path("unresolved.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([]);
        let cwd = Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(
            cache
                .begin(vec![path.clone()], &mut worker, false, cwd)
                .is_err()
        );
        assert_eq!(cache.preserved(&path), Preserved::Absent);
        assert!(worker.read_attempts.is_empty());
    }

    #[test]
    fn export_reads_skip_known_and_loading_paths_and_group_by_parent() {
        let tab = image_path("tab.jpg");
        let known = image_path("first/known.jpg");
        let first = image_path("first/export.jpg");
        let missing = image_path("first/missing.jpg");
        let second = image_path("second/export.jpg");
        let failed = image_path("third/failed.jpg");
        let unsupported = image_path("first/export.png");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3), Ok(4), Ok(5)]);
        cache.request_export_values(vec![known.clone()], &mut worker);
        worker
            .events
            .push_back(preserved_read(1, [(known.clone(), "known.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        cache.begin_load(vec![tab.clone()], &mut worker).unwrap();

        cache.request_export_values(
            vec![
                first.clone(),
                tab.clone(),
                second.clone(),
                known.clone(),
                first.clone(),
                missing.clone(),
                failed.clone(),
                unsupported.clone(),
            ],
            &mut worker,
        );
        cache.request_export_values(vec![first.clone()], &mut worker);
        assert_eq!(
            worker.read_attempts,
            [
                vec![known.clone()],
                vec![tab.clone()],
                vec![first.clone(), missing.clone()],
                vec![second.clone()],
                vec![failed.clone()]
            ],
        );
        assert_eq!(cache.preserved(&unsupported), Preserved::Absent);
        assert_eq!(cache.preserved(&first), Preserved::Unread);
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 3,
            result: Ok(HashMap::from([(
                first.clone(),
                Rating {
                    stars: Some(5),
                    label: None,
                },
            )])),
            orientations: HashMap::from([(first.clone(), 6)]),
            capture_times: HashMap::from([(first.clone(), CAPTURE_TIME.into())]),
            preserved_names: HashMap::from([(first.clone(), "IMG_1.ARW".into())]),
        });
        worker
            .events
            .push_back(preserved_read(4, [(second.clone(), "IMG_2.ARW")]));
        assert!(answer_read(&mut cache, &mut worker, 5, Err("read failed".into())).is_empty());
        assert_eq!(cache.preserved(&first), Preserved::Name("IMG_1.ARW".into()));
        assert_eq!(cache.preserved(&missing), Preserved::Absent);
        assert_eq!(
            cache.preserved(&second),
            Preserved::Name("IMG_2.ARW".into())
        );
        assert_eq!(cache.preserved(&failed), Preserved::Absent);
        assert_eq!(cache.preserved(&tab), Preserved::Unread);
        assert_eq!(cache.shown_rating(&first), None);
        assert_eq!(cache.orientation(&first), None);
        assert_eq!(cache.xmp_capture_time(&first), None);
    }

    #[test]
    fn export_reread_keeps_old_value_and_flags_only_a_change() {
        let path = image_path("exports/export.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1), Ok(2), Ok(3)]);
        cache.request_export_values(vec![path.clone()], &mut worker);
        worker
            .events
            .push_back(preserved_read(1, [(path.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_preserved_changed());

        cache.read_values_again(vec![path.clone()], &mut worker);
        cache.read_values_again(vec![path.clone()], &mut worker);
        assert_eq!(
            worker.read_attempts,
            [vec![path.clone()], vec![path.clone()]]
        );
        assert_eq!(cache.preserved(&path), Preserved::Name("IMG_1.ARW".into()));
        assert!(!cache.take_preserved_changed());
        worker
            .events
            .push_back(preserved_read(2, [(path.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.take_preserved_changed());

        cache.read_values_again(vec![path.clone()], &mut worker);
        worker
            .events
            .push_back(preserved_read(3, [(path.clone(), "IMG_2.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.preserved(&path), Preserved::Name("IMG_2.ARW".into()));
        assert!(cache.take_preserved_changed());
    }

    #[test]
    fn poll_retries_export_reads_by_parent_after_a_full_queue() {
        let first = image_path("first/export.jpg");
        let second = image_path("second/export.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([
            Err(SubmitError::QueueFull),
            Err(SubmitError::QueueFull),
            Ok(1),
            Ok(2),
        ]);
        cache.request_export_values(vec![first.clone(), second.clone()], &mut worker);
        cache.read_values_again(vec![first.clone()], &mut worker);
        assert_eq!(worker.read_attempts.len(), 2);
        assert_eq!(cache.pending_exports, [first.clone(), second.clone()]);
        assert_eq!(cache.preserved(&first), Preserved::Unread);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            worker.read_attempts,
            [
                vec![first.clone()],
                vec![second.clone()],
                vec![first.clone()],
                vec![second]
            ]
        );
        assert!(cache.pending_exports.is_empty());
        worker
            .events
            .push_back(preserved_read(1, [(first.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.preserved(&first), Preserved::Name("IMG_1.ARW".into()));
    }

    #[test]
    fn stopped_worker_records_absences_for_export_reads() {
        let sent = image_path("first/export.jpg");
        let waiting = image_path("second/export.jpg");
        let refused = image_path("third/export.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([
            Ok(1),
            Err(SubmitError::QueueFull),
            Err(SubmitError::Stopped),
        ]);
        cache.request_export_values(
            vec![sent.clone(), waiting.clone(), refused.clone()],
            &mut worker,
        );
        assert_eq!(cache.preserved(&refused), Preserved::Absent);
        assert_eq!(cache.preserved(&sent), Preserved::Unread);
        assert_eq!(cache.preserved(&waiting), Preserved::Unread);
        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert!(failures.is_empty());
        assert_eq!(cache.preserved(&sent), Preserved::Absent);
        assert_eq!(cache.preserved(&waiting), Preserved::Absent);
        assert!(cache.export_reads.is_empty());
        assert!(cache.pending_exports.is_empty());
    }

    #[test]
    fn prune_drops_cached_and_waiting_exports_and_keeps_late_answers() {
        let cached = image_path("first/cached.jpg");
        let waiting = image_path("second/waiting.jpg");
        let sent = image_path("third/sent.jpg");
        let mut cache = MetadataCache::default();
        let mut worker = FakeSubmit::new([Ok(1), Err(SubmitError::QueueFull), Ok(2)]);
        cache.request_export_values(vec![cached.clone()], &mut worker);
        worker
            .events
            .push_back(preserved_read(1, [(cached.clone(), "IMG_1.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_preserved_changed());
        cache.read_values_again(vec![cached.clone()], &mut worker);
        cache.request_export_values(vec![sent.clone()], &mut worker);
        // A later poll would normally send this path again.
        cache.request_export_values(vec![waiting.clone()], &mut worker);
        assert_eq!(cache.pending_exports, [cached.clone(), waiting.clone()]);
        cache.prune(|_| false);
        assert_eq!(cache.preserved(&cached), Preserved::Unread);
        assert!(cache.pending_exports.is_empty());
        assert!(cache.take_preserved_changed());
        assert!(!cache.take_preserved_changed());

        worker
            .events
            .push_back(preserved_read(2, [(sent.clone(), "IMG_2.ARW")]));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.preserved(&sent), Preserved::Name("IMG_2.ARW".into()));
        assert_eq!(cache.preserved(&waiting), Preserved::Unread);
        assert_eq!(worker.read_attempts.len(), 4);
    }

    const CAPTURE_TIME: &str = "2026:11:29 10:00:00";
    const SHIFTED_TIME: &str = "2026:11:29 11:00:00+01:00";

    pub(crate) fn capture_change() -> CaptureTimeChange {
        CaptureTimeChange {
            expected: CAPTURE_TIME.into(),
            shift_seconds: 3600,
            zone_minutes: None,
        }
    }

    pub(crate) fn capture_written_report() -> CaptureTimeReport {
        CaptureTimeReport::Written {
            old: CAPTURE_TIME.into(),
            new: SHIFTED_TIME.into(),
            date_created: rawstride_metadata::DateCreatedChange::NotPresent,
            notices: Vec::new(),
        }
    }

    pub(crate) fn queue_capture_answer(
        worker: &mut FakeSubmit,
        index: usize,
        result: Result<CaptureTimeReport, WriteError>,
    ) {
        let (id, path, change) = worker.capture_writes[index].clone();
        worker.events.push_back(WorkerEvent::CaptureTimeWritten {
            id,
            path,
            change,
            met_other: result.as_ref().is_ok_and(|report| report.kept().is_some()),
            result,
            note: None,
        });
    }

    #[test]
    fn a_capture_batch_sends_its_fixed_changes_in_order_as_the_queue_takes_them() {
        let (a, b, c) = batch_images();
        let rows = vec![
            (a, capture_change()),
            (
                b,
                CaptureTimeChange {
                    shift_seconds: -60,
                    ..capture_change()
                },
            ),
            (
                c,
                CaptureTimeChange {
                    expected: "2026:12:01 06:12:03".into(),
                    shift_seconds: 0,
                    zone_minutes: Some(-90),
                },
            ),
        ];
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert_eq!(
            worker.capture_writes,
            [(900, rows[0].0.clone(), rows[0].1.clone())]
        );
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 1);

        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            worker
                .capture_writes
                .into_iter()
                .map(|(_, path, change)| (path, change))
                .collect::<Vec<_>>(),
            rows
        );
    }

    #[test]
    fn a_capture_batch_shares_the_batch_slot_but_allows_a_single_editor_write() {
        let (a, b, _) = batch_images();
        let rows = vec![(b.clone(), capture_change())];
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(!cache.start_capture_batch(Vec::new(), &mut worker));
        assert!(cache.start_template_batch(vec![a.clone()], headline_template(), &mut worker));
        assert!(!cache.start_capture_batch(rows.clone(), &mut worker));
        assert!(worker.capture_writes.is_empty());

        let mut cache = MetadataCache::default();
        assert!(cache.start_batch(&a, title_edits(), Vec::new(), &mut worker));
        assert!(!cache.start_capture_batch(rows.clone(), &mut worker));
        assert!(worker.capture_writes.is_empty());

        let mut cache = MetadataCache::default();
        assert_eq!(cache.save_edits(&a, title_edits(), &mut worker), Ok(()));
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert!(!cache.start_capture_batch(rows, &mut worker));
        assert!(!cache.start_batch(&a, title_edits(), Vec::new(), &mut worker));
        assert!(!cache.start_template_batch(vec![a], headline_template(), &mut worker));
        assert_eq!(worker.capture_writes.len(), 1);
        assert_eq!(worker.template_writes.len(), 1);
        assert_eq!(worker.edits_writes.len(), 2);
    }

    #[test]
    fn a_capture_batch_gives_every_outcome_once_in_the_order_of_its_rows() {
        use CaptureTimeReport::{Changed, NoCaptureTime, OutOfRange, Unchanged};

        let shifted = Changed {
            found: SHIFTED_TIME.into(),
        };
        let changed = Changed {
            found: "2026:11:29 09:59:59".into(),
        };
        let invalid = Changed {
            found: "invalid".into(),
        };
        let results = [
            Ok(capture_written_report()),
            Ok(Unchanged),
            Ok(NoCaptureTime),
            Ok(OutOfRange),
            Ok(shifted),
            Ok(changed.clone()),
            Ok(invalid.clone()),
            Err(WriteError::ReadOnly),
        ];
        let expected = [
            CaptureOutcome::Answered(capture_written_report()),
            CaptureOutcome::Answered(Unchanged),
            CaptureOutcome::Answered(NoCaptureTime),
            CaptureOutcome::Answered(OutOfRange),
            CaptureOutcome::AlreadyShifted {
                found: SHIFTED_TIME.into(),
            },
            CaptureOutcome::Answered(changed),
            CaptureOutcome::Answered(invalid),
            CaptureOutcome::Failed(WriteError::ReadOnly),
            CaptureOutcome::Failed(WriteError::Other(submit_error(SubmitError::Stopped))),
        ];
        let mut rows: Vec<_> = (0..expected.len())
            .map(|index| {
                (
                    image_path(&format!("capture-{index}.jpg")),
                    capture_change(),
                )
            })
            .collect();
        rows[6].1.expected = "invalid".into(); // Two unparseable times do not match.
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(results.len());
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert!(cache.take_capture_batch_done().is_none());
        // The answers are queued in rounds, as the rows are sent (T392), still out of order.
        let mut results = results.map(Some);
        for index in [5, 4, 3] {
            queue_capture_answer(&mut worker, index, results[index].take().unwrap());
        }
        assert!(cache.poll(&mut worker).is_empty());
        worker.edits_stopped = true;
        for index in [7, 6, 2, 1] {
            queue_capture_answer(&mut worker, index, results[index].take().unwrap());
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_capture_batch_done().is_none());
        queue_capture_answer(&mut worker, 0, results[0].take().unwrap());
        assert!(cache.poll(&mut worker).is_empty());
        let done = cache.take_capture_batch_done().unwrap();
        assert_eq!(done.total, rows.len());
        assert_eq!(
            done.outcomes,
            rows.into_iter()
                .zip(expected)
                .map(|((path, change), outcome)| (path, change, outcome))
                .collect::<Vec<_>>()
        );
        assert!(cache.take_capture_batch_done().is_none());
    }

    #[test]
    fn capture_answers_publish_written_and_already_shifted_times_but_skip_unchanged() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone(), c.clone()], &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &c);
        cache.take_capture_reads();
        assert!(
            cache.start_capture_batch(
                [a.clone(), b.clone(), c.clone()]
                    .into_iter()
                    .map(|path| (path, capture_change()))
                    .collect(),
                &mut worker,
            )
        );
        queue_capture_answer(
            &mut worker,
            1,
            Ok(CaptureTimeReport::Changed {
                found: SHIFTED_TIME.into(),
            }),
        );
        queue_capture_answer(&mut worker, 2, Ok(CaptureTimeReport::Unchanged));
        queue_capture_answer(&mut worker, 0, Ok(capture_written_report()));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.xmp_capture_time(&a), Some(SHIFTED_TIME));
        assert_eq!(cache.xmp_capture_time(&b), Some(SHIFTED_TIME));
        assert_eq!(cache.xmp_capture_time(&c), Some(CAPTURE_TIME));
        assert_eq!(
            cache.take_capture_reads(),
            [
                (b.clone(), Some(SHIFTED_TIME.into())),
                (a.clone(), Some(SHIFTED_TIME.into()))
            ]
        );
        assert_eq!(
            cache.take_capture_answers(),
            [b.clone(), a.clone()].map(|path| CaptureAnswer {
                path,
                new: Some(SHIFTED_TIME.into())
            })
        );
        assert!(cache.take_capture_answers().is_empty());
        assert_eq!(
            cache.take_written(),
            [answer(&b, false), answer(&c, false), answer(&a, true)]
        );
        assert_eq!(worker.read_attempts.len(), 1);
    }

    /// Twelve capture rows, each its own image (T392).
    fn twelve_capture_rows(name: &str) -> Vec<(PathBuf, CaptureTimeChange)> {
        (0..12)
            .map(|index| {
                (
                    image_path(&format!("rawstride-{name}-{index}.jpg")),
                    capture_change(),
                )
            })
            .collect()
    }

    /// The paths of the capture-time writes `worker` has accepted, in the order sent (T392).
    fn sent_capture_paths(worker: &FakeSubmit) -> Vec<PathBuf> {
        worker
            .capture_writes
            .iter()
            .map(|(_, path, _)| path.clone())
            .collect()
    }

    #[test]
    fn a_capture_batch_keeps_six_writes_unanswered_and_sends_the_next_rows_as_answers_come() {
        let rows = twelve_capture_rows("capture-limit");
        let paths: Vec<PathBuf> = rows.iter().map(|(path, _)| path.clone()).collect();
        let report = |index: usize| {
            if index.is_multiple_of(2) {
                Ok(capture_written_report())
            } else {
                Ok(CaptureTimeReport::Unchanged)
            }
        };
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert_eq!(sent_capture_paths(&worker), paths[..6]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(sent_capture_paths(&worker), paths[..6]);

        for index in [2, 0, 5] {
            queue_capture_answer(&mut worker, index, report(index));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(sent_capture_paths(&worker), paths[..9]);

        // The rest answer as they come, the newest sent first; never more than six unanswered.
        let mut answered = vec![2, 0, 5];
        while answered.len() < rows.len() {
            let sent = worker.capture_writes.len();
            assert!(sent - answered.len() <= 6);
            let Some(index) = (0..sent).rev().find(|index| !answered.contains(index)) else {
                panic!("a sent row is unanswered");
            };
            queue_capture_answer(&mut worker, index, report(index));
            answered.push(index);
            assert!(cache.poll(&mut worker).is_empty());
        }
        assert_eq!(sent_capture_paths(&worker), paths);
        let done = cache.take_capture_batch_done().unwrap();
        assert_eq!(done.total, 12);
        assert_eq!(
            done.outcomes,
            rows.into_iter()
                .enumerate()
                .map(|(index, (path, change))| {
                    let outcome = match report(index) {
                        Ok(report) => CaptureOutcome::Answered(report),
                        Err(error) => CaptureOutcome::Failed(error),
                    };
                    (path, change, outcome)
                })
                .collect::<Vec<_>>()
        );
        assert!(!cache.batch_running());
    }

    #[test]
    fn a_capture_batch_leaves_room_for_a_save_and_a_rating() {
        let rows = twelve_capture_rows("capture-room");
        let other = image_path("rawstride-capture-room-other.ARW");

        // A save of another image, with room for one more write in the queue.
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(7);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert_eq!(worker.capture_writes.len(), 6);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 6);
        assert_eq!(cache.save_edits(&other, title_edits(), &mut worker), Ok(()));
        assert_eq!(worker.edits_writes.len(), 1);
        assert_eq!(worker.edits_writes[0].1, other);
        assert!(cache.editor_saving());

        // A rating set while the batch runs is sent by the next poll.
        let mut worker = FakeSubmit::new([]);
        worker.shared_capacity = Some(7);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows, &mut worker));
        assert_eq!(worker.capture_writes.len(), 6);
        assert!(cache.set_rating(&other, RatingKey::Stars(2)).is_ok());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 6);
        assert_eq!(worker.write_attempts, [other]);
    }

    #[test]
    fn only_a_written_capture_time_is_a_write_that_succeeded() {
        use CaptureTimeReport::{Changed, NoCaptureTime, OutOfRange, Unchanged};

        let (a, _, _) = batch_images();
        let cases = [
            (Ok(capture_written_report()), true),
            (Ok(Unchanged), false),
            (Ok(NoCaptureTime), false),
            (
                Ok(Changed {
                    found: "2026:11:29 09:59:59".into(),
                }),
                false,
            ),
            (
                Ok(Changed {
                    found: SHIFTED_TIME.into(),
                }),
                false,
            ),
            (Ok(OutOfRange), false),
            (Err(WriteError::ReadOnly), false),
        ];
        for (result, succeeded) in cases {
            let mut worker = FakeSubmit::new([]);
            let mut cache = MetadataCache::default();
            assert!(cache.start_capture_batch(vec![(a.clone(), capture_change())], &mut worker));
            queue_capture_answer(&mut worker, 0, result.clone());
            assert!(cache.poll(&mut worker).is_empty());
            assert!(cache.take_capture_batch_done().is_some());
            assert_eq!(cache.take_written(), [answer(&a, succeeded)], "{result:?}");
        }
    }

    #[test]
    fn sent_capture_rereads_count_against_the_limit_and_refused_ones_do_not() {
        let rows = twelve_capture_rows("capture-rereads");
        let mut worker = FakeSubmit::new([Ok(8), Ok(9), Ok(10)]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(rows.clone(), &mut worker));
        assert_eq!(worker.capture_writes.len(), 6);

        // Three refused rows: their rereads are sent, and with the three writes left they fill
        // the limit.
        for index in [1, 0, 2] {
            queue_capture_answer(&mut worker, index, Err(WriteError::ReadOnly));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.read_attempts.len(), 3);
        assert_eq!(cache.capture_rereads.len(), 3);
        assert_eq!(worker.capture_writes.len(), 6);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 6);

        // The rereads answer: the next poll sends the next rows.
        for (id, (path, _)) in (8..).zip(&rows[..3]) {
            worker.events.push_back(WorkerEvent::RatingsRead {
                id,
                result: Ok(HashMap::new()),
                orientations: HashMap::new(),
                capture_times: HashMap::from([(path.clone(), CAPTURE_TIME.into())]),
                preserved_names: HashMap::new(),
            });
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.capture_rereads_pending());
        assert_eq!(worker.capture_writes.len(), 9);

        // Three more refused rows whose rereads the full queue refuses: the batch goes on.
        for index in [4, 3, 5] {
            queue_capture_answer(&mut worker, index, Err(WriteError::Locked));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.capture_rereads_pending());
        assert!(cache.capture_rereads.is_empty());
        assert_eq!(worker.capture_writes.len(), 12);

        for index in 6..12 {
            queue_capture_answer(&mut worker, index, Ok(CaptureTimeReport::Unchanged));
        }
        assert!(cache.poll(&mut worker).is_empty());
        let done = cache.take_capture_batch_done().unwrap();
        assert_eq!(done.total, 12);
        assert_eq!(done.outcomes.len(), 12);
        assert!(!cache.batch_running());
    }

    #[test]
    fn a_capture_reread_gives_every_value_and_a_stopped_read_clears_the_time() {
        let (a, b, _) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone()], &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &b);
        cache.take_capture_reads();
        cache.orientations.read(
            7,
            &HashMap::from([(a.clone(), 6)]),
            std::slice::from_ref(&a),
        );
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        queue_capture_answer(&mut worker, 0, Err(WriteError::ReadOnly));
        queue_capture_answer(&mut worker, 1, Err(WriteError::Locked));
        worker
            .read_responses
            .extend([Ok(8), Err(SubmitError::Stopped)]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            &worker.read_attempts[1..],
            &[vec![a.clone()], vec![b.clone()]]
        );
        assert!(cache.capture_rereads_pending());
        assert_eq!(cache.take_capture_reads(), [(b.clone(), None)]);
        assert_eq!(cache.xmp_capture_time(&b), None);
        assert_eq!(
            cache.take_capture_answers(),
            [a.clone(), b.clone()].map(|path| CaptureAnswer { path, new: None })
        );
        assert_eq!(cache.take_written(), [answer(&a, false), answer(&b, false)]);

        cache.restore_rating(&a, Some(3)).unwrap();
        worker.events.push_back(WorkerEvent::RatingsRead {
            id: 8,
            result: Ok(HashMap::from([(a.clone(), Rating::default())])),
            orientations: HashMap::from([(a.clone(), 3)]),
            capture_times: HashMap::from([(a.clone(), SHIFTED_TIME.into())]),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.capture_rereads_pending());
        assert_eq!(cache.xmp_capture_time(&a), Some(SHIFTED_TIME));
        assert_eq!(
            cache.take_capture_reads(),
            [(a.clone(), Some(SHIFTED_TIME.into()))]
        );
        assert_eq!(cache.shown_rating(&a), Some(&three_stars()));
        assert!(cache.is_pending(&a));
        assert_eq!(cache.orientation(&a), Some(6));
        assert!(matches!(cache.images[&a].state, LoadState::Ready));
    }

    #[test]
    fn disconnect_fails_sent_and_waiting_capture_rows_and_completes_the_rereads() {
        let paths = [
            "answered-a.jpg",
            "answered-b.jpg",
            "sent.jpg",
            "waiting.jpg",
        ]
        .map(image_path);
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&paths, &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &paths[0]);
        cache.take_capture_reads();
        worker.edits_capacity = Some(3);
        assert!(
            cache.start_capture_batch(
                paths
                    .iter()
                    .cloned()
                    .map(|path| (path, capture_change()))
                    .collect(),
                &mut worker
            )
        );
        queue_capture_answer(&mut worker, 0, Ok(CaptureTimeReport::NoCaptureTime));
        queue_capture_answer(&mut worker, 1, Ok(CaptureTimeReport::OutOfRange));
        worker.read_responses.push_back(Ok(8));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 3);
        assert_eq!(
            worker.read_attempts[1..],
            [vec![paths[0].clone()], vec![paths[1].clone()]]
        );
        assert!(cache.capture_rereads_pending());

        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        assert!(failures.is_empty());
        assert!(!cache.batch_running());
        let done = cache.take_capture_batch_done().unwrap();
        assert_eq!(done.total, 4);
        assert_eq!(done.outcomes.len(), 4);
        for (row, path) in done.outcomes[2..].iter().zip(&paths[2..]) {
            assert_eq!(row.0, *path);
            assert_eq!(
                row.2,
                CaptureOutcome::Failed(WriteError::Other(submit_error(SubmitError::Stopped)))
            );
            assert!(!cache.is_pending(path));
        }
        assert!(!cache.capture_rereads_pending());
        assert_eq!(cache.xmp_capture_time(&paths[0]), None);
        assert_eq!(
            cache.take_capture_reads(),
            [(paths[0].clone(), None), (paths[1].clone(), None)]
        );

        cache.take_capture_answers();
        cache.take_written();
        queue_capture_answer(&mut worker, 2, Ok(capture_written_report()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.take_capture_reads().is_empty());
        assert!(cache.take_capture_answers().is_empty());
        assert!(cache.take_written().is_empty());
    }

    #[test]
    fn capture_pending_and_delete_cleanup_use_exact_paths_with_duplicate_rows() {
        let file = image_path("same.ARW");
        let other_case = file.with_extension("arw");
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(
            vec![
                (file.clone(), capture_change()),
                (file.clone(), capture_change())
            ],
            &mut worker,
        ));
        for path in [&other_case, &file] {
            cache.read_again(path, RereadReason::default());
        }
        cache.forget_deleted(std::slice::from_ref(&file));
        assert!(cache.pending_capture_rereads.order.iter().eq([&other_case]));
        assert!(cache.is_pending(&other_case), "its reread waits (T710)");
        assert!(cache.is_pending(&file));
        cache.forget_deleted(std::slice::from_ref(&other_case));
        assert!(!cache.is_pending(&other_case));
        queue_capture_answer(&mut worker, 0, Ok(CaptureTimeReport::Unchanged));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(
            cache.is_pending(&file),
            "the second row is still unanswered"
        );
        queue_capture_answer(&mut worker, 1, Ok(CaptureTimeReport::Unchanged));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.is_pending(&file));
    }

    #[test]
    fn a_capture_batch_holds_each_path_until_its_outcome_and_has_its_own_progress() {
        let (a, b, _) = batch_images();
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        for path in [&a, &b] {
            assert!(cache.is_pending(path));
            assert!(cache.write_pending(path));
        }
        assert!(cache.batch_running());
        assert_eq!(cache.capture_batch_progress(), Some((1, 2)));
        assert_eq!(cache.batch_progress(), None);
        assert_eq!(cache.template_batch_progress(), None);

        queue_capture_answer(&mut worker, 0, Ok(CaptureTimeReport::Unchanged));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.is_pending(&a));
        assert!(!cache.write_pending(&a));
        assert!(cache.write_pending(&b));
        assert_eq!(cache.capture_batch_progress(), Some((2, 2)));
        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.is_pending(&b));

        queue_capture_answer(&mut worker, 1, Ok(CaptureTimeReport::Unchanged));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.is_pending(&b));
        assert!(!cache.write_pending(&b));
        assert!(!cache.batch_running());
        assert_eq!(cache.capture_batch_progress(), None);
    }

    #[test]
    fn the_exit_wait_sends_waiting_capture_rows_and_lists_failures_and_pending_names() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(2);
        let mut cache = MetadataCache::default();
        assert!(
            cache.start_capture_batch(
                [a.clone(), b, c.clone()]
                    .into_iter()
                    .map(|path| (path, capture_change()))
                    .collect(),
                &mut worker
            )
        );
        assert_eq!(worker.capture_writes.len(), 2);
        queue_capture_answer(&mut worker, 0, Err(WriteError::ReadOnly));
        queue_capture_answer(&mut worker, 1, Ok(CaptureTimeReport::Unchanged));
        worker.edits_capacity = None;
        let start = Instant::now();
        let clock = std::cell::Cell::new(start);
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert_eq!(worker.capture_writes.len(), 3);
        assert_eq!(worker.capture_writes[2].1, c);
        assert_eq!(
            unsaved.failed,
            ["rawstride-batch-a.jpg: not changed, the file is read-only"]
        );
        assert_eq!(unsaved.pending, [file_name(&c)]);

        queue_capture_answer(&mut worker, 2, Ok(CaptureTimeReport::NoCaptureTime));
        let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {
            panic!("the last answer has arrived")
        });
        assert_eq!(
            unsaved.failed,
            [
                "rawstride-batch-a.jpg: not changed, the file is read-only".to_owned(),
                format!(
                    "{}: not changed, the file has no capture time that can be changed",
                    file_name(&c)
                ),
            ]
        );
        assert!(unsaved.pending.is_empty());
        assert!(cache.take_capture_batch_done().is_none());
    }

    #[test]
    fn opening_another_folder_keeps_capture_outcomes_and_publishes_old_paths() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7), Ok(8)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone()], &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &a);
        cache.take_capture_reads();
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        cache.begin_load(vec![c], &mut worker).unwrap();
        worker.read_responses.push_back(Ok(9));
        assert!(!cache.has_image(&a));
        assert!(!cache.has_image(&b));
        assert!(cache.is_pending(&a));
        assert!(cache.is_pending(&b));
        queue_capture_answer(&mut worker, 0, Ok(capture_written_report()));
        queue_capture_answer(&mut worker, 1, Err(WriteError::Locked));
        assert!(cache.poll(&mut worker).is_empty());
        let done = cache.take_capture_batch_done().unwrap();
        assert_eq!(
            done.outcomes,
            [
                (
                    a.clone(),
                    capture_change(),
                    CaptureOutcome::Answered(capture_written_report())
                ),
                (
                    b.clone(),
                    capture_change(),
                    CaptureOutcome::Failed(WriteError::Locked)
                ),
            ]
        );
        assert_eq!(cache.xmp_capture_time(&a), Some(SHIFTED_TIME));
        assert_eq!(
            cache.take_capture_reads(),
            [(a.clone(), Some(SHIFTED_TIME.into()))]
        );
        assert_eq!(
            cache.take_capture_answers(),
            [
                CaptureAnswer {
                    path: a,
                    new: Some(SHIFTED_TIME.into())
                },
                CaptureAnswer {
                    path: b.clone(),
                    new: None
                },
            ]
        );
        assert_eq!(worker.read_attempts.len(), 3);
        assert_eq!(worker.read_attempts.last(), Some(&vec![b.clone()]));
        assert!(cache.capture_rereads_pending());
        answer_capture_read(&mut cache, &mut worker, 9, &b);
        assert_eq!(cache.take_capture_reads(), [(b, Some(CAPTURE_TIME.into()))]);
        assert!(!cache.capture_rereads_pending());
    }

    #[test]
    fn sent_and_queued_capture_rereads_complete_after_opening_another_folder() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone()], &mut worker);
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        queue_capture_answer(&mut worker, 0, Err(WriteError::Locked));
        queue_capture_answer(&mut worker, 1, Err(WriteError::Locked));
        worker
            .read_responses
            .extend([Ok(8), Err(SubmitError::QueueFull)]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            &worker.read_attempts[1..],
            &[vec![a.clone()], vec![b.clone()]]
        );

        worker.read_responses.push_back(Ok(9));
        cache.begin_load(vec![c], &mut worker).unwrap();
        worker.read_responses.push_back(Ok(10));
        answer_capture_read(&mut cache, &mut worker, 8, &a);
        assert_eq!(cache.take_capture_reads(), [(a, Some(CAPTURE_TIME.into()))]);
        assert_eq!(worker.read_attempts.len(), 5);
        assert_eq!(worker.read_attempts.last(), Some(&vec![b.clone()]));
        assert!(cache.capture_rereads_pending());
        assert!(answer_read(&mut cache, &mut worker, 10, Err("read failed".into())).is_empty());
        assert_eq!(cache.take_capture_reads(), [(b, None)]);
        assert!(!cache.capture_rereads_pending());
    }

    #[test]
    fn capture_answers_after_pruning_are_kept_until_the_next_prune() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7), Ok(8), Ok(9)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone()], &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &a);
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        cache.begin_load(vec![c.clone()], &mut worker).unwrap();
        cache.prune(|path| path == c);
        assert_eq!(cache.xmp_capture_time(&a), None);
        assert!(cache.take_capture_reads().is_empty());

        queue_capture_answer(&mut worker, 0, Ok(capture_written_report()));
        queue_capture_answer(&mut worker, 1, Err(WriteError::Locked));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            cache.take_capture_batch_done().unwrap().outcomes,
            [
                (
                    a.clone(),
                    capture_change(),
                    CaptureOutcome::Answered(capture_written_report())
                ),
                (
                    b.clone(),
                    capture_change(),
                    CaptureOutcome::Failed(WriteError::Locked)
                ),
            ]
        );
        assert!(cache.capture_rereads_pending());
        answer_capture_read(&mut cache, &mut worker, 9, &b);
        assert!(!cache.capture_rereads_pending());
        assert_eq!(cache.xmp_capture_time(&a), Some(SHIFTED_TIME));
        assert_eq!(cache.xmp_capture_time(&b), Some(CAPTURE_TIME));

        cache.prune(|path| path == c);
        assert_eq!(cache.xmp_capture_time(&a), None);
        assert_eq!(cache.xmp_capture_time(&b), None);
        assert!(cache.take_capture_reads().is_empty());
    }

    #[test]
    fn deleting_other_tabs_paths_cancels_sent_and_queued_capture_rereads() {
        let (a, b, c) = batch_images();
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&[a.clone(), b.clone()], &mut worker);
        assert!(cache.start_capture_batch(
            vec![(a.clone(), capture_change()), (b.clone(), capture_change())],
            &mut worker
        ));
        queue_capture_answer(&mut worker, 0, Err(WriteError::Locked));
        queue_capture_answer(&mut worker, 1, Err(WriteError::Locked));
        worker
            .read_responses
            .extend([Ok(8), Err(SubmitError::QueueFull)]);
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.capture_rereads_pending());
        assert_eq!(
            &worker.read_attempts[1..],
            &[vec![a.clone()], vec![b.clone()]]
        );

        worker.read_responses.push_back(Ok(9));
        cache.begin_load(vec![c], &mut worker).unwrap();
        cache.forget_deleted(&[a.clone(), b.clone()]);
        assert!(!cache.capture_rereads_pending());
        worker.read_responses.push_back(Ok(10));
        answer_capture_read(&mut cache, &mut worker, 8, &a);
        assert_eq!(worker.read_attempts.len(), 4);
        assert!(cache.take_capture_reads().is_empty());
        assert!(!cache.capture_rereads_pending());
    }

    #[test]
    fn capture_rereads_retry_after_a_full_queue_survive_reload_and_forget_deleted_paths() {
        let (a, b, c) = batch_images();
        let paths = vec![a.clone(), b.clone(), c.clone()];
        let mut worker = FakeSubmit::new([Ok(7)]);
        let mut cache = loaded_cache(&paths, &mut worker);
        answer_capture_read(&mut cache, &mut worker, 7, &a);
        cache.take_capture_reads();
        assert!(
            cache.start_capture_batch(
                paths
                    .iter()
                    .cloned()
                    .map(|path| (path, capture_change()))
                    .collect(),
                &mut worker
            )
        );
        for index in 0..paths.len() {
            queue_capture_answer(&mut worker, index, Err(WriteError::ReadOnly));
        }
        worker.read_responses.push_back(Ok(8));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.capture_rereads_pending());
        assert_eq!(
            &worker.read_attempts[1..],
            &[vec![a.clone()], vec![b.clone()]]
        );

        worker.read_responses.push_back(Ok(9));
        cache.begin_reload(paths, &mut worker).unwrap();
        cache.forget_deleted(std::slice::from_ref(&a));
        worker.read_responses.extend([Ok(10), Ok(11)]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(
            &worker.read_attempts[4..],
            &[vec![b.clone()], vec![c.clone()]]
        );
        answer_capture_read(&mut cache, &mut worker, 8, &a);
        assert!(cache.take_capture_reads().is_empty());
        assert!(answer_read(&mut cache, &mut worker, 10, Err("read failed".into())).is_empty());
        assert_eq!(cache.take_capture_reads(), [(b, None)]);
        answer_capture_read(&mut cache, &mut worker, 11, &c);
        assert_eq!(cache.take_capture_reads(), [(c, Some(CAPTURE_TIME.into()))]);
        assert!(!cache.capture_rereads_pending());
    }

    fn answer_capture_read(
        cache: &mut MetadataCache,
        worker: &mut FakeSubmit,
        id: RequestId,
        path: &Path,
    ) {
        worker.events.push_back(WorkerEvent::RatingsRead {
            id,
            result: Ok(HashMap::new()),
            orientations: HashMap::new(),
            capture_times: HashMap::from([(path.to_owned(), CAPTURE_TIME.into())]),
            preserved_names: HashMap::new(),
        });
        assert!(cache.poll(worker).is_empty());
    }

    #[test]
    fn folder_capture_reads_report_times_and_absences_once() {
        let (first, second) = orientation_files();
        let unsupported = image_path("capture.png");
        let mut worker = FakeSubmit::new([Ok(41)]);
        let mut cache = loaded_cache(
            &[first.clone(), second.clone(), unsupported.clone()],
            &mut worker,
        );
        assert_eq!(cache.take_capture_reads(), [(unsupported, None)]);

        answer_capture_read(&mut cache, &mut worker, 41, &first);
        assert_eq!(cache.xmp_capture_time(&first), Some(CAPTURE_TIME));
        assert_eq!(cache.xmp_capture_time(&second), None);
        let reads = cache.take_capture_reads();
        assert_eq!(reads.len(), 2);
        assert!(reads.contains(&(first, Some(CAPTURE_TIME.into()))));
        assert!(reads.contains(&(second, None)));
        assert!(cache.take_capture_reads().is_empty());
    }

    #[test]
    fn failed_folder_capture_reads_complete_every_path_and_drop_kept_times() {
        let (first, second) = orientation_files();
        let files = vec![first.clone(), second.clone()];
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = loaded_cache(&files, &mut worker);
        answer_capture_read(&mut cache, &mut worker, 41, &first);
        cache.take_capture_reads();

        cache.begin_load(files, &mut worker).unwrap();
        assert_eq!(cache.xmp_capture_time(&first), Some(CAPTURE_TIME));
        assert!(cache.take_capture_reads().is_empty());
        answer_capture_read(&mut cache, &mut worker, 41, &second);
        assert!(cache.take_capture_reads().is_empty());
        assert_eq!(cache.xmp_capture_time(&second), None);

        answer_read(&mut cache, &mut worker, 42, Err("ExifTool failed".into()));
        assert_eq!(cache.xmp_capture_time(&first), None);
        let reads = cache.take_capture_reads();
        assert_eq!(reads.len(), 2);
        assert!(reads.contains(&(first, None)));
        assert!(reads.contains(&(second, None)));
    }

    #[test]
    fn added_capture_reads_report_success_failure_and_already_known_paths() {
        let (first, second) = orientation_files();
        let unsupported = image_path("added.png");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = MetadataCache::default();
        cache
            .add_files(
                vec![
                    first.clone(),
                    second.clone(),
                    unsupported.clone(),
                    unsupported.clone(),
                ],
                &mut worker,
            )
            .unwrap();
        assert_eq!(cache.take_capture_reads(), [(unsupported, None)]);
        assert!(
            cache
                .add_files(vec![first.clone()], &mut worker)
                .unwrap()
                .is_empty()
        );
        assert!(cache.take_capture_reads().is_empty());
        answer_capture_read(&mut cache, &mut worker, 41, &first);
        assert_eq!(
            cache.take_capture_reads(),
            [(first.clone(), Some(CAPTURE_TIME.into())), (second, None)]
        );
        assert!(
            cache
                .add_files(vec![first.clone(), first.clone()], &mut worker)
                .unwrap()
                .is_empty()
        );
        assert_eq!(worker.read_attempts.len(), 1);
        assert_eq!(
            cache.take_capture_reads(),
            [(first, Some(CAPTURE_TIME.into()))]
        );

        let failed = [image_path("added-a.arw"), image_path("added-b.arw")];
        cache.add_files(failed.to_vec(), &mut worker).unwrap();
        let failures = answer_read(&mut cache, &mut worker, 42, Err("ExifTool failed".into()));
        assert_eq!(failures, ["Metadata error: ExifTool failed"]);
        assert_eq!(cache.take_capture_reads(), failed.map(|path| (path, None)));
    }

    #[test]
    fn unresolved_folder_capture_reads_use_the_original_paths() {
        let files = [PathBuf::from("a.arw"), PathBuf::from("album/b.jpg")];
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let cwd = Err(std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(
            cache
                .begin(files.to_vec(), &mut worker, false, cwd)
                .is_err()
        );
        assert!(worker.read_attempts.is_empty());
        assert_eq!(cache.take_capture_reads(), files.map(|path| (path, None)));
    }

    #[test]
    fn a_relisted_path_does_not_take_the_deleted_files_capture_answer() {
        let files = [image_path("capture-relisted.arw")];
        let path = &files[0];
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = MetadataCache::default();
        cache.add_files(files.to_vec(), &mut worker).unwrap();
        cache.forget_deleted(&files);
        cache.add_files(files.to_vec(), &mut worker).unwrap();

        answer_capture_read(&mut cache, &mut worker, 41, path);
        assert!(cache.take_capture_reads().is_empty());
        assert_eq!(cache.xmp_capture_time(path), None);
        assert!(answer_read(&mut cache, &mut worker, 42, Ok(HashMap::new())).is_empty());
        assert_eq!(cache.take_capture_reads(), [(path.clone(), None)]);
    }

    #[test]
    fn reload_prune_and_delete_forget_kept_xmp_capture_times() {
        let (first, second) = orientation_files();
        let files = vec![first.clone(), second.clone()];
        let mut worker = FakeSubmit::new([Ok(41), Ok(42), Ok(43)]);
        let mut cache = loaded_cache(&files, &mut worker);
        answer_capture_read(&mut cache, &mut worker, 41, &first);
        cache.take_capture_reads();
        cache.begin_reload(files.clone(), &mut worker).unwrap();
        assert_eq!(cache.xmp_capture_time(&first), None);

        answer_capture_read(&mut cache, &mut worker, 42, &second);
        assert_eq!(cache.xmp_capture_time(&second), Some(CAPTURE_TIME));
        cache.prune(|path| path == first);
        assert_eq!(cache.xmp_capture_time(&second), None);
        assert_eq!(cache.take_capture_reads(), [(first.clone(), None)]);

        cache.begin_load(files, &mut worker).unwrap();
        answer_capture_read(&mut cache, &mut worker, 43, &first);
        assert_eq!(cache.xmp_capture_time(&first), Some(CAPTURE_TIME));
        cache.forget_deleted(std::slice::from_ref(&first));
        assert_eq!(cache.xmp_capture_time(&first), None);
        assert_eq!(cache.take_capture_reads(), [(second, None)]);
    }

    fn stars_of(cache: &MetadataCache, path: &Path) -> Option<i8> {
        cache.shown_rating(path).and_then(|rating| rating.stars)
    }

    fn three_stars() -> Rating {
        Rating {
            stars: Some(3),
            label: None,
        }
    }

    /// T250: `add_files` sends one read of only the new supported paths (a path given twice
    /// once), keeps the files already read `Ready` with their ratings and `ratings_ready` true;
    /// its answer makes the new files `Ready` with their ratings.
    #[test]
    fn add_files_reads_only_the_new_supported_files_and_leaves_the_others_ready() {
        let read = image_path("rawstride-add-read.ARW");
        let new = image_path("rawstride-add-new.ARW");
        let notes = image_path("rawstride-add-notes.txt");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        let ratings = HashMap::from([(read.clone(), three_stars())]);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(ratings)).is_empty());

        let added = cache.add_files(
            vec![read.clone(), new.clone(), notes.clone(), new.clone()],
            &mut worker,
        );

        assert_eq!(added, Ok(vec![new.clone(), notes.clone()]));
        assert_eq!(worker.read_attempts.len(), 2);
        assert_eq!(worker.read_attempts.last(), Some(&vec![new.clone()]));
        assert!(cache.ratings_ready());
        assert!(cache.rating_known(&read));
        assert_eq!(stars_of(&cache, &read), Some(3));
        assert!(cache.is_loading(Some(&new)));
        assert!(!cache.rating_known(&new));
        assert!(
            cache.rating_known(&notes),
            "an unsupported file is never read"
        );

        let ratings = HashMap::from([(
            new.clone(),
            Rating {
                stars: Some(2),
                label: None,
            },
        )]);
        assert!(answer_read(&mut cache, &mut worker, 42, Ok(ratings)).is_empty());
        assert!(!cache.is_loading(Some(&new)));
        assert!(cache.rating_known(&new));
        assert_eq!(stars_of(&cache, &new), Some(2));
        assert_eq!(stars_of(&cache, &read), Some(3));
    }

    /// T250: a path already in the cache is not added and not sent again.
    #[test]
    fn add_files_does_not_send_a_path_already_in_the_cache() {
        let read = image_path("rawstride-add-again.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);

        assert_eq!(cache.add_files(vec![read.clone()], &mut worker), Ok(vec![]));
        assert_eq!(worker.read_attempts.len(), 1, "only the folder read");
        assert!(cache.is_loading(Some(&read)), "left as it was");
    }

    /// T250: an error answer makes the new files `Error` (read: shown and placed as unrated) and
    /// gives one failure with the folder read's text; the folder's `read_error` and the last
    /// failed write are not touched; the files already read stay `Ready`.
    #[test]
    fn a_failed_add_files_read_makes_its_files_errors_and_gives_one_failure() {
        let read = image_path("rawstride-add-fail-read.ARW");
        let first = image_path("rawstride-add-fail-a.ARW");
        let second = image_path("rawstride-add-fail-b.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());
        assert!(
            cache
                .add_files(vec![first.clone(), second.clone()], &mut worker)
                .is_ok()
        );

        let failures = answer_read(&mut cache, &mut worker, 42, Err("ExifTool failed".into()));

        assert_eq!(failures, ["Metadata error: ExifTool failed"]);
        assert!(cache.is_error(Some(&first)));
        assert!(cache.is_error(Some(&second)));
        assert!(cache.rating_known(&first));
        assert_eq!(cache.read_error(), None);
        assert_eq!(cache.last_failure, None);
        assert!(!cache.is_error(Some(&read)));
        assert!(cache.ratings_ready());
    }

    /// T250: a full queue keeps the new files `Loading` and `poll` sends them in one read; its
    /// answer makes them `Ready`.
    #[test]
    fn a_full_queue_sends_the_add_files_read_from_poll() {
        let read = image_path("rawstride-add-full-read.ARW");
        let new = image_path("rawstride-add-full-new.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Err(SubmitError::QueueFull), Ok(43)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());

        assert!(cache.add_files(vec![new.clone()], &mut worker).is_ok());
        assert!(cache.is_loading(Some(&new)));
        assert!(cache.ratings_ready());
        assert_eq!(cache.pending_added, std::slice::from_ref(&new));

        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.read_attempts.last(), Some(&vec![new.clone()]));
        assert!(cache.pending_added.is_empty());

        let ratings = HashMap::from([(new.clone(), three_stars())]);
        assert!(answer_read(&mut cache, &mut worker, 43, Ok(ratings)).is_empty());
        assert!(cache.rating_known(&new));
        assert_eq!(stars_of(&cache, &new), Some(3));
    }

    /// T250: the folder read's answer, or its failure, arriving while an `add_files` read is
    /// sent leaves that read's files `Loading`; its own answer then reads them.
    #[test]
    fn the_folder_read_leaves_the_files_of_an_add_files_read_alone() {
        let read = image_path("rawstride-add-folder-read.ARW");
        let new = image_path("rawstride-add-folder-new.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(cache.add_files(vec![new.clone()], &mut worker).is_ok());

        let ratings = HashMap::from([(read.clone(), three_stars()), (new.clone(), three_stars())]);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(ratings)).is_empty());
        assert!(cache.ratings_ready());
        assert!(cache.rating_known(&read));
        assert!(cache.is_loading(Some(&new)));
        assert_eq!(stars_of(&cache, &new), None);

        assert!(answer_read(&mut cache, &mut worker, 42, Ok(HashMap::new())).is_empty());
        assert!(cache.rating_known(&new));

        // The folder read fails while an `add_files` read is sent.
        let mut worker = FakeSubmit::new([Ok(51), Ok(52)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(cache.add_files(vec![new.clone()], &mut worker).is_ok());
        let failures = answer_read(&mut cache, &mut worker, 51, Err("folder failed".into()));
        assert!(failures.is_empty());
        assert!(cache.is_error(Some(&read)));
        assert!(cache.is_loading(Some(&new)));
        assert!(answer_read(&mut cache, &mut worker, 52, Ok(HashMap::new())).is_empty());
        assert!(cache.rating_known(&new));
        assert!(!cache.is_error(Some(&new)));
    }

    /// T250: a stopped worker fails an `add_files` read, sent or waiting, each with one failure.
    #[test]
    fn a_stopped_worker_fails_the_add_files_reads() {
        let read = image_path("rawstride-add-stopped-read.ARW");
        let sent = image_path("rawstride-add-stopped-sent.ARW");
        let waiting = image_path("rawstride-add-stopped-waiting.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42), Err(SubmitError::QueueFull)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());
        assert!(cache.add_files(vec![sent.clone()], &mut worker).is_ok());
        assert!(cache.add_files(vec![waiting.clone()], &mut worker).is_ok());

        let mut failures = Vec::new();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);

        let text = "Metadata error: metadata writing has stopped";
        assert_eq!(failures, [text, text]);
        assert!(cache.is_error(Some(&sent)));
        assert!(cache.is_error(Some(&waiting)));
        assert_eq!(cache.read_error(), None);
        assert!(cache.pending_added.is_empty());
    }

    /// T250: `begin_load` after `add_files` forgets its read, so a late answer changes nothing.
    #[test]
    fn a_load_after_add_files_makes_its_late_answer_change_nothing() {
        let read = image_path("rawstride-add-late-read.ARW");
        let new = image_path("rawstride-add-late-new.ARW");
        let mut worker = FakeSubmit::new([Ok(41), Ok(42), Ok(43)]);
        let mut cache = loaded_cache(std::slice::from_ref(&read), &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());
        assert!(cache.add_files(vec![new.clone()], &mut worker).is_ok());

        assert!(
            cache
                .begin_load(vec![read.clone(), new.clone()], &mut worker)
                .is_ok()
        );
        let ratings = HashMap::from([(new.clone(), three_stars())]);
        assert!(answer_read(&mut cache, &mut worker, 42, Ok(ratings)).is_empty());

        assert!(cache.is_loading(Some(&new)));
        assert_eq!(stars_of(&cache, &new), None);
        assert!(!cache.ratings_ready(), "the load's own read is still sent");
    }

    /// T250: `rating_known` is true for `Ready`, `Unsupported` and `Error`, false for `Loading`
    /// and a path not in the cache.
    #[test]
    fn rating_known_follows_the_state_of_the_file() {
        let loading = image_path("rawstride-known-loading.ARW");
        let notes = image_path("rawstride-known-notes.txt");
        let mut worker = FakeSubmit::new([Ok(41)]);
        let mut cache = loaded_cache(&[loading.clone(), notes.clone()], &mut worker);
        assert!(!cache.rating_known(&loading));
        assert!(cache.rating_known(&notes));
        assert!(!cache.rating_known(&image_path("rawstride-known-unknown.ARW")));

        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());
        assert!(cache.rating_known(&loading), "ready");

        let mut worker = FakeSubmit::new([Ok(51)]);
        let mut cache = loaded_cache(std::slice::from_ref(&loading), &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 51, Err("failed".into())).is_empty());
        assert!(cache.is_error(Some(&loading)));
        assert!(cache.rating_known(&loading), "an error counts as read");
    }

    /// A cache of three image files read without orientations (T250): `plain` with an embedded
    /// value read for turns that cancelled, `pending` with a queued turn (shown 6), `written`
    /// with a turn RawStride wrote into the file (6, confirmed by the write).
    fn cache_with_embedded_values() -> (MetadataCache, [PathBuf; 3]) {
        let plain = image_path("rawstride-reload-plain.jpg");
        let pending = image_path("rawstride-reload-pending.jpg");
        let written = image_path("rawstride-reload-written.tif");
        let files = [plain.clone(), pending.clone(), written.clone()];
        let mut worker = FakeSubmit::new([Ok(41)]);
        let mut cache = loaded_cache(&files, &mut worker);
        assert!(answer_read(&mut cache, &mut worker, 41, Ok(HashMap::new())).is_empty());

        assert_eq!(
            cache.turn(std::slice::from_ref(&written), true),
            Ok(vec![written.clone()])
        );
        cache.embedded_read(&written, Some(1));
        worker.write_result = Some(Ok(()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.pending_writes(), 0);
        assert_eq!(cache.orientation(&written), Some(6));

        assert_eq!(
            cache.turn(std::slice::from_ref(&plain), true),
            Ok(vec![plain.clone()])
        );
        assert_eq!(cache.turn(std::slice::from_ref(&plain), false), Ok(vec![]));
        cache.embedded_read(&plain, Some(6));
        assert_eq!(cache.orientation(&plain), None);

        assert_eq!(
            cache.turn(std::slice::from_ref(&pending), true),
            Ok(vec![pending.clone()])
        );
        cache.embedded_read(&pending, Some(1));
        assert_eq!(cache.orientation(&pending), Some(6));
        assert_eq!(cache.pending_writes(), 1);
        let _ = cache.take_orientation_changes();
        (cache, files)
    }

    /// T250: `begin_reload` forgets an embedded value, so the next turn asks for it again; it
    /// keeps a pending turn's value and a value RawStride wrote into the file. `begin_load`
    /// forgets nothing.
    #[test]
    fn a_reload_forgets_the_embedded_values_and_a_load_does_not() {
        let (mut cache, files) = cache_with_embedded_values();
        let [plain, pending, written] = files.clone();
        let mut worker = FakeSubmit::new([Ok(50)]);
        assert!(cache.begin_load(files.to_vec(), &mut worker).is_ok());
        assert_eq!(
            cache.turn(std::slice::from_ref(&plain), true),
            Ok(vec![]),
            "a load keeps the embedded value"
        );

        let (mut cache, files) = cache_with_embedded_values();
        let mut worker = FakeSubmit::new([Ok(51)]);
        assert!(cache.begin_reload(files.to_vec(), &mut worker).is_ok());
        assert!(cache.take_orientation_changes().is_empty());
        assert_eq!(cache.orientation(&pending), Some(6));
        assert_eq!(cache.orientation(&written), Some(6));
        assert_eq!(
            cache.turn(std::slice::from_ref(&plain), true),
            Ok(vec![plain.clone()]),
            "asked for again"
        );
        assert_eq!(cache.turn(std::slice::from_ref(&pending), true), Ok(vec![]));
        assert_eq!(cache.turn(std::slice::from_ref(&written), true), Ok(vec![]));
        assert_eq!(
            cache.orientation(&written),
            Some(3),
            "turned from the written 6"
        );
    }

    /// What an editor batch leaves (T268): its summary with the failed and kept lines sorted, the
    /// progress after each answer, the write answers sorted by file, the reads asked for and
    /// whether the window's image is being read again.
    type EditorBatchResult = (
        BatchSummary,
        Vec<Option<(usize, usize)>>,
        Vec<WriteAnswer>,
        Vec<(RequestId, PathBuf)>,
        bool,
    );

    /// A batch of three different images (the window's JPEG with a notice, a failed ARW, a DNG
    /// with notices), its answers given in `order` (indexes of the images).
    fn editor_batch_answered_in(order: [usize; 3]) -> EditorBatchResult {
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        let (a, b, c) = start_three(&mut cache, &mut worker);
        assert_eq!(worker.edits_writes.len(), 3);
        let answers = [
            edits_written(
                900,
                &a,
                Ok(report(vec![WriteNotice::Truncated {
                    property: "dc:title".to_owned(),
                }])),
            ),
            edits_written(901, &b, Err(WriteError::ReadOnly)),
            edits_written(
                902,
                &c,
                Ok(report(vec![
                    WriteNotice::ConflictKept {
                        property: "photoshop:City".to_owned(),
                    },
                    WriteNotice::DigestNotWritten,
                ])),
            ),
        ];
        let mut answers: Vec<Option<WorkerEvent>> = answers.into_iter().map(Some).collect();

        let mut progress = Vec::new();
        for index in order {
            let answer = answers[index].take().expect("each answer once");
            worker.events.push_back(answer);
            assert!(cache.poll(&mut worker).is_empty());
            progress.push(cache.batch_progress());
        }

        let mut events = cache.take_editor_events();
        assert_eq!(events.len(), 1, "{events:?}");
        let Some(EditorEvent::BatchDone(mut summary)) = events.pop() else {
            panic!("expected the batch's summary");
        };
        summary.failed.sort();
        summary.kept.sort();
        let mut written = cache.take_written();
        written.sort_by(|one, other| one.path.cmp(&other.path));
        (
            summary,
            progress,
            written,
            worker.metadata_reads.clone(),
            cache.editor_reloading(),
        )
    }

    /// ADR 0007 §9.6 point 2 (T268): with several write processes the metadata worker may answer
    /// an editor batch's writes of different images in another order than they were sent; the
    /// batch ends the same, its lists compared without regard to order.
    #[test]
    fn an_editor_batchs_answers_in_reverse_order_give_the_same_result() {
        let in_order = editor_batch_answered_in([0, 1, 2]);
        let reverse = editor_batch_answered_in([2, 1, 0]);

        assert_eq!(in_order, reverse);
        let (a, b, c) = batch_images();
        assert_eq!(
            in_order.0,
            BatchSummary {
                written: 2,
                total: 3,
                failed: vec![
                    "Could not save metadata for rawstride-batch-b.ARW: the file is read-only"
                        .to_owned()
                ],
                kept: vec![
                    "No new IIM checksum written: rawstride-batch-c.DNG".to_owned(),
                    "Unresolved conflict kept: rawstride-batch-c.DNG (City)".to_owned(),
                ],
                notices: vec![WriteNotice::Truncated {
                    property: "dc:title".to_owned(),
                }],
                left_count: None,
                note: NoteLines::default(),
            }
        );
        assert_eq!(in_order.1, [Some((2, 3)), Some((3, 3)), None]);
        assert_eq!(
            in_order.2,
            [
                WriteAnswer {
                    path: a.clone(),
                    succeeded: true,
                    value: None,
                },
                WriteAnswer {
                    path: b,
                    succeeded: false,
                    value: None,
                },
                WriteAnswer {
                    path: c,
                    succeeded: true,
                    value: None,
                },
            ]
        );
        assert_eq!(in_order.3, [(500, a)]);
        assert!(in_order.4);
    }

    // --- The run that writes matched positions (ADR 0028 L7, T685) ---

    fn matched_edit(latitude: usize) -> Edit {
        Edit::MatchedPosition {
            position: rawstride_metadata::edit::PositionEdit {
                latitude: format!("{latitude}.000000"),
                longitude: "18.000000".to_owned(),
                altitude: None,
            },
            capture_time: rawstride_metadata::ImageTime {
                year: 2026,
                month: 7,
                day: 15,
                hour: 12,
                minute: 0,
                second: 0,
                nanosecond: 0,
                zone: rawstride_metadata::ImageZone::Missing,
            },
            keep_existing: true,
        }
    }

    /// `count` images of a run, each with an edit of its own.
    fn matched_images(count: usize) -> Vec<(PathBuf, Edit)> {
        (0..count)
            .map(|index| {
                let path = image_path(&format!("rawstride-matched-{index}.jpg"));
                (path, matched_edit(index))
            })
            .collect()
    }

    fn started_run(count: usize, worker: &mut FakeSubmit) -> (MetadataCache, Vec<PathBuf>) {
        let images = matched_images(count);
        let paths = images.iter().map(|(path, _)| path.clone()).collect();
        let mut cache = MetadataCache::default();
        assert!(cache.start_matched_run(images, worker));
        (cache, paths)
    }

    fn position_written(notices: Vec<WriteNotice>) -> Result<EditReport, WriteError> {
        Ok(EditReport {
            report: WriteReport::Written {
                target: image_path("rawstride-matched-target.xmp"),
            },
            notices,
        })
    }

    fn written_outcome() -> MatchedOutcome {
        MatchedOutcome::Written {
            notices: Vec::new(),
            kept: None,
            note: NoteLines::default(),
        }
    }

    fn failed_outcome(error: WriteError, file: FileAfterFailure) -> MatchedOutcome {
        MatchedOutcome::Failed { error, file }
    }

    /// Queues the answer to the `index`th `write_edits` call.
    fn queue_edits_answer(
        worker: &mut FakeSubmit,
        index: usize,
        result: Result<EditReport, WriteError>,
    ) {
        let (id, path, _) = &worker.edits_writes[index];
        let event = edits_written(*id, path, result);
        worker.events.push_back(event);
    }

    fn sent_edits_paths(worker: &FakeSubmit) -> Vec<PathBuf> {
        let writes = worker.edits_writes.iter();
        writes.map(|(_, path, _)| path.clone()).collect()
    }

    /// The outcomes of the run that has ended, which must have each of `paths` once, in order.
    fn taken_outcomes(cache: &mut MetadataCache, paths: &[PathBuf]) -> Vec<MatchedOutcome> {
        assert!(!cache.batch_running());
        assert_eq!(cache.matched_run_progress(), None);
        let Some(done) = cache.take_matched_run_done() else {
            panic!("the run has ended");
        };
        assert_eq!(cache.take_matched_run_done(), None, "taken once");
        let (found, outcomes): (Vec<_>, Vec<_>) = done.outcomes.into_iter().unzip();
        assert_eq!(found, paths);
        outcomes
    }

    /// The same file for Windows, spelled another way.
    fn other_spelling(path: &Path) -> PathBuf {
        let other = PathBuf::from(path.to_string_lossy().to_uppercase());
        assert_ne!(other, path);
        other
    }

    fn for_each_pending(cache: &MetadataCache) -> Vec<PathBuf> {
        let mut pending = Vec::new();
        cache.for_each_pending_write(|path| pending.push(path.to_path_buf()));
        pending
    }

    #[test]
    fn a_matched_run_gives_each_image_its_own_answer_whatever_order_they_come_in() {
        let images = matched_images(12);
        let notices = vec![WriteNotice::DigestNotWritten];
        let result = |index: usize| match index % 3 {
            0 => position_written(notices.clone()),
            1 => Ok(report(Vec::new())),
            _ => Err(WriteError::NotWritten(format!("failure {index}"))),
        };
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(12, &mut worker);
        assert_eq!(sent_edits_paths(&worker), paths[..6]);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.edits_writes.len(), 6, "six unanswered at most");

        let mut answered = Vec::new();
        for index in [4, 0, 5] {
            queue_edits_answer(&mut worker, index, result(index));
            answered.push(index);
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(sent_edits_paths(&worker), paths[..9]);
        while answered.len() < 12 {
            assert_eq!(
                cache.matched_run_progress(),
                Some(MatchedProgress {
                    answered: answered.len(),
                    total: 12,
                    stopping: false,
                })
            );
            assert_eq!(cache.take_matched_run_done(), None);
            let sent = worker.edits_writes.len();
            assert_eq!(sent, (answered.len() + 6).min(12));
            let newest = (0..sent).rev().find(|index| !answered.contains(index));
            let Some(index) = newest else {
                panic!("a sent image is unanswered");
            };
            queue_edits_answer(&mut worker, index, result(index));
            answered.push(index);
            assert!(cache.poll(&mut worker).is_empty());
        }

        let sent: Vec<_> = worker
            .edits_writes
            .iter()
            .map(|(_, path, edits)| (path.clone(), edits.clone()))
            .collect();
        let expected: Vec<_> = images
            .into_iter()
            .map(|(path, edit)| (path, vec![edit]))
            .collect();
        assert_eq!(sent, expected);
        let written = cache.take_written();
        assert_eq!(written.len(), 12);
        for (answer, index) in written.iter().zip(answered) {
            assert_eq!(answer.path, paths[index]);
            assert_eq!(answer.succeeded, index % 3 != 2);
            let position = (index % 3 == 0).then_some(WrittenValue::Position);
            assert_eq!(answer.value, position, "{index}");
        }
        for (index, outcome) in taken_outcomes(&mut cache, &paths).into_iter().enumerate() {
            let expected = match index % 3 {
                0 => MatchedOutcome::Written {
                    notices: notices.clone(),
                    kept: None,
                    note: NoteLines::default(),
                },
                1 => MatchedOutcome::LeftAsItWas,
                _ => failed_outcome(
                    WriteError::NotWritten(format!("failure {index}")),
                    FileAfterFailure::Unchanged,
                ),
            };
            assert_eq!(outcome, expected, "{index}");
        }
    }

    #[test]
    fn only_the_answered_images_of_a_matched_run_follow_their_folder() {
        let (before, after) = (
            image_path("rawstride-before"),
            image_path("rawstride-after"),
        );
        let elsewhere = image_path("rawstride-before 2");
        let paths = [
            before.join("0.jpg"),
            elsewhere.join("1.jpg"),
            before.join("sub").join("2.jpg"),
            before.join("3.jpg"),
            elsewhere.join("4.jpg"),
        ];
        let images = paths.iter().cloned().enumerate();
        let images = images.map(|(index, path)| (path, matched_edit(index)));
        let mut worker = FakeSubmit::new([]);
        // The last one waits for its turn.
        worker.edits_capacity = Some(4);
        let mut cache = MetadataCache::default();
        assert!(cache.start_matched_run(images.collect(), &mut worker));
        for index in [2, 0] {
            queue_edits_answer(&mut worker, index, position_written(Vec::new()));
        }
        assert!(cache.poll(&mut worker).is_empty());
        let answered = |cache: &MetadataCache| cache.matched_run_progress().unwrap().answered;
        assert_eq!(answered(&cache), 2);

        cache.matched_folder_moved(&before, &after);
        assert_eq!(answered(&cache), 2);
        assert_eq!(
            for_each_pending(&cache),
            [1, 3, 4].map(|i| paths[i].clone())
        );
        assert!(cache.is_pending(&paths[3]) && !cache.is_pending(&after.join("3.jpg")));
        assert!(!cache.is_pending(&paths[0]) && !cache.is_pending(&after.join("0.jpg")));

        // The answers that come later reach their images, and so does the metadata window's save.
        cache.position_changed_in_window(&paths[4]);
        let failure = || WriteError::NotWritten("no".to_owned());
        queue_edits_answer(&mut worker, 3, Err(failure()));
        queue_edits_answer(&mut worker, 1, position_written(Vec::new()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.batch_running());

        // Ended and not taken yet: every image has its outcome.
        let third = image_path("rawstride-third");
        cache.matched_folder_moved(&after, &third);
        let followed = [
            third.join("0.jpg"),
            paths[1].clone(),
            third.join("sub").join("2.jpg"),
            paths[3].clone(),
            paths[4].clone(),
        ];
        assert_eq!(
            taken_outcomes(&mut cache, &followed),
            [
                written_outcome(),
                written_outcome(),
                written_outcome(),
                failed_outcome(failure(), FileAfterFailure::Unchanged),
                MatchedOutcome::ChangedInWindow,
            ]
        );
        // Nothing to follow.
        cache.matched_folder_moved(&third, &before);
    }

    #[test]
    fn no_matched_run_starts_without_images_with_one_twice_or_beside_another_write() {
        let (a, b, _) = batch_images();
        let run = || vec![(a.clone(), matched_edit(1)), (b.clone(), matched_edit(2))];
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(!cache.start_matched_run(Vec::new(), &mut worker));
        for twice in [a.clone(), other_spelling(&a)] {
            let mut images = run();
            images.push((twice, matched_edit(3)));
            assert!(!cache.start_matched_run(images, &mut worker));
        }
        assert!(!cache.batch_running());
        assert!(!cache.is_pending(&a));
        assert!(worker.edits_writes.is_empty());

        type Start = fn(&mut MetadataCache, &Path, &mut FakeSubmit) -> bool;
        let others: [(&str, Start); 5] = [
            ("the editor's write", |cache, path, worker| {
                cache.save_edits(path, title_edits(), worker).is_ok()
            }),
            ("apply to all marked", |cache, path, worker| {
                cache.start_batch(path, title_edits(), Vec::new(), worker)
            }),
            ("a template batch", |cache, path, worker| {
                cache.start_template_batch(vec![path.to_owned()], headline_template(), worker)
            }),
            ("a position batch", |cache, path, worker| {
                cache.start_position_batch(vec![(path.to_owned(), position_edits("30"))], worker)
            }),
            ("a capture-time batch", |cache, path, worker| {
                cache.start_capture_batch(vec![(path.to_owned(), capture_change())], worker)
            }),
        ];
        for (name, start) in others {
            let mut worker = FakeSubmit::new([]);
            let mut cache = MetadataCache::default();
            assert!(start(&mut cache, &a, &mut worker), "{name}");
            let sent = worker.edits_writes.len();
            assert!(!cache.start_matched_run(run(), &mut worker), "{name}");
            assert_eq!(worker.edits_writes.len(), sent, "{name}");
            assert_eq!(cache.matched_run_progress(), None, "{name}");
        }

        // No batch, nor another run, starts beside it, and the position batch never shows it.
        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_matched_run(run(), &mut worker));
        assert!(cache.batch_running());
        for (name, start) in &others[1..] {
            assert!(!start(&mut cache, &a, &mut worker), "{name}");
        }
        assert!(!cache.start_matched_run(matched_images(1), &mut worker));
        assert_eq!(sent_edits_paths(&worker), [a.clone(), b.clone()]);
        assert!(!cache.position_batch_running());
        assert_eq!(cache.batch_progress(), None);
        for index in [0, 1] {
            queue_edits_answer(&mut worker, index, position_written(Vec::new()));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.batch_running());
        assert_eq!(cache.take_position_batch_done(), None);
        assert_eq!(cache.take_template_batch_done(), None);
        assert!(cache.take_editor_events().is_empty());

        // The done run is taken before another starts.
        assert!(!cache.start_matched_run(matched_images(1), &mut worker));
        assert_eq!(worker.edits_writes.len(), 2);
        assert_eq!(
            taken_outcomes(&mut cache, &[a.clone(), b.clone()]),
            [written_outcome(), written_outcome()]
        );
        assert!(cache.start_matched_run(run(), &mut worker));
        assert_eq!(worker.edits_writes.len(), 4);
    }

    #[test]
    fn a_full_queue_holds_the_rest_of_a_matched_run_until_a_later_poll() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(2);
        let (mut cache, paths) = started_run(4, &mut worker);
        assert_eq!(sent_edits_paths(&worker), paths[..2]);
        queue_edits_answer(&mut worker, 0, Err(WriteError::Locked));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.edits_writes.len(), 2);
        assert!(cache.is_pending(&paths[2]), "waits, has not failed");
        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(sent_edits_paths(&worker), paths);
    }

    #[test]
    fn sent_capture_rereads_count_against_a_matched_runs_limit() {
        let mut worker = FakeSubmit::new([Ok(7), Ok(8)]);
        let mut cache = MetadataCache::default();
        for number in 0..3 {
            let reread = image_path(&format!("rawstride-matched-reread-{number}.jpg"));
            cache.read_again(&reread, RereadReason::default());
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(cache.capture_rereads.len(), 2, "the third was refused");
        assert!(cache.start_matched_run(matched_images(12), &mut worker));
        assert_eq!(worker.edits_writes.len(), 4);
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.edits_writes.len(), 4);

        for id in [7, 8] {
            worker.events.push_back(WorkerEvent::RatingsRead {
                id,
                result: Ok(HashMap::new()),
                orientations: HashMap::new(),
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            });
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.capture_rereads.is_empty());
        assert_eq!(worker.edits_writes.len(), 6);
    }

    #[test]
    fn a_matched_run_leaves_room_for_a_rating_a_rotation_and_a_save() {
        let other = image_path("rawstride-matched-room.ARW");
        let start = |cache: &mut MetadataCache| {
            let mut worker = FakeSubmit::new([]);
            worker.shared_capacity = Some(7);
            assert!(cache.start_matched_run(matched_images(12), &mut worker));
            assert!(cache.poll(&mut worker).is_empty());
            assert_eq!(worker.edits_writes.len(), 6);
            worker
        };

        let mut cache = MetadataCache::default();
        let mut worker = start(&mut cache);
        assert!(cache.set_rating(&other, RatingKey::Stars(2)).is_ok());
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.write_attempts, std::slice::from_ref(&other));
        assert_eq!(worker.edits_writes.len(), 6);

        let mut cache = cache_with_orientation(&other, 1);
        let mut worker = start(&mut cache);
        let turned = cache.turn(std::slice::from_ref(&other), true);
        assert_eq!(turned, Ok(Vec::new()));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.orientation_writes, [(other.clone(), 6)]);
        assert_eq!(worker.edits_writes.len(), 6);

        // The save's answer is the editor's, and the run goes on.
        let mut cache = MetadataCache::default();
        let mut worker = start(&mut cache);
        assert_eq!(cache.save_edits(&other, title_edits(), &mut worker), Ok(()));
        assert!(cache.editor_saving());
        assert_eq!(worker.edits_writes.len(), 7);
        assert_eq!(worker.edits_writes[6].1, other);
        queue_edits_answer(&mut worker, 6, position_written(Vec::new()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.editor_saving());
        assert_eq!(cache.take_written(), [answer(&other, true)]);
        let progress = cache.matched_run_progress();
        assert_eq!(progress.map(|run| (run.answered, run.total)), Some((0, 12)));
    }

    #[test]
    fn a_matched_run_holds_its_images_until_each_has_its_outcome() {
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(9, &mut worker);
        let assert_held = |cache: &MetadataCache, held: &[usize]| {
            for (index, path) in paths.iter().enumerate() {
                let expected = held.contains(&index);
                assert_eq!(cache.is_pending(path), expected, "{index}");
                assert_eq!(cache.is_pending(&other_spelling(path)), expected, "{index}");
                assert_eq!(cache.write_pending(path), expected, "{index}");
            }
            let expected: Vec<_> = held.iter().map(|&index| paths[index].clone()).collect();
            assert_eq!(for_each_pending(cache), expected);
        };
        assert_held(&cache, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);

        // One written, one failed; the next two are sent and still wait.
        queue_edits_answer(&mut worker, 1, position_written(Vec::new()));
        queue_edits_answer(&mut worker, 3, Err(WriteError::Locked));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.edits_writes.len(), 8);
        assert_held(&cache, &[0, 2, 4, 5, 6, 7, 8]);

        cache.stop_matched_run();
        assert_held(&cache, &[0, 2, 4, 5, 6, 7]);
        for index in [0, 2, 4, 5, 6, 7] {
            queue_edits_answer(&mut worker, index, Ok(report(Vec::new())));
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert_held(&cache, &[]);

        // One left out for the metadata window's save is held by that save alone.
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(8, &mut worker);
        let saved = cache.save_edits(&paths[7], position_edits("30"), &mut worker);
        assert_eq!(saved, Ok(()));
        assert!(!cache.is_pending(&paths[7]));
        assert!(cache.write_pending(&paths[7]));
        assert!(cache.is_pending(&paths[6]));
        assert!(cache.write_pending(&paths[6]));
    }

    #[test]
    fn a_save_that_changes_the_position_takes_the_image_out_of_a_matched_run() {
        let removed = vec![Edit::Position {
            position: None,
            keep_other: false,
        }];
        let location = vec![Edit::Set {
            property: "Iptc4xmpExt:LocationCreated".to_owned(),
            field: None,
            value: rawstride_metadata::value::Value::StructList(Vec::new()),
        }];
        let mut with_title = title_edits();
        with_title.extend(position_edits("30"));
        let same = Path::to_path_buf;
        type Spelled = fn(&Path) -> PathBuf;
        type Case = (&'static str, usize, Spelled, Vec<Edit>, bool, bool);
        // The saved image, its edits, whether the queue takes the save, and whether the run
        // leaves the image out. Images 0 to 5 are sent when the save comes.
        let cases: [Case; 8] = [
            ("set", 7, same, position_edits("30"), true, true),
            ("set with others", 7, same, with_title, true, true),
            ("removed", 7, same, removed, true, true),
            (
                "spelled",
                7,
                other_spelling,
                position_edits("30"),
                true,
                true,
            ),
            ("refused", 7, same, position_edits("30"), false, false),
            ("Location Created", 7, same, location, true, false),
            ("another field", 7, same, title_edits(), true, false),
            ("already sent", 5, same, position_edits("30"), true, false),
        ];
        for (name, saved, spelled, edits, room, left_out) in cases {
            let mut worker = FakeSubmit::new([]);
            let (mut cache, paths) = started_run(9, &mut worker);
            worker.edits_capacity = (!room).then_some(6);
            let result = cache.save_edits(&spelled(&paths[saved]), edits, &mut worker);
            assert_eq!(result.is_ok(), room, "{name}");
            worker.edits_capacity = None;
            let save = room.then_some(6);
            let progress = cache.matched_run_progress().map(|run| run.answered);
            assert_eq!(progress, Some(usize::from(left_out)), "{name}");

            // The save fails later; that changes nothing in the run.
            for index in 0..6 {
                queue_edits_answer(&mut worker, index, position_written(Vec::new()));
            }
            if let Some(save) = save {
                queue_edits_answer(&mut worker, save, Err(WriteError::ReadOnly));
            }
            assert!(cache.poll(&mut worker).is_empty());
            let first_new = 6 + usize::from(room);
            let sent = sent_edits_paths(&worker)[first_new..].to_vec();
            let expected: Vec<_> = (6..9)
                .filter(|&index| !(left_out && index == saved))
                .map(|index| paths[index].clone())
                .collect();
            assert_eq!(sent, expected, "{name}");
            for index in first_new..worker.edits_writes.len() {
                queue_edits_answer(&mut worker, index, position_written(Vec::new()));
            }
            assert!(cache.poll(&mut worker).is_empty());
            for (index, outcome) in taken_outcomes(&mut cache, &paths).into_iter().enumerate() {
                let expected = if left_out && index == saved {
                    MatchedOutcome::ChangedInWindow
                } else {
                    written_outcome()
                };
                assert_eq!(outcome, expected, "{name}, {index}");
            }
        }
    }

    #[test]
    fn a_matched_run_ends_with_a_save_that_leaves_out_its_last_image() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(1);
        let (mut cache, paths) = started_run(2, &mut worker);
        queue_edits_answer(&mut worker, 0, position_written(Vec::new()));
        assert!(cache.poll(&mut worker).is_empty());
        assert!(cache.batch_running());
        worker.edits_capacity = None;
        let saved = cache.save_edits(&paths[1], position_edits("30"), &mut worker);
        assert_eq!(saved, Ok(()));
        assert_eq!(
            taken_outcomes(&mut cache, &paths),
            [written_outcome(), MatchedOutcome::ChangedInWindow]
        );
    }

    #[test]
    fn stop_reaches_no_more_images_and_waits_for_those_sent() {
        // Before the first answer, in the middle, and after the last was sent: how many answers
        // came before Stop.
        for before in [0, 2, 4] {
            let mut worker = FakeSubmit::new([]);
            let (mut cache, paths) = started_run(10, &mut worker);
            for index in 0..before {
                queue_edits_answer(&mut worker, index, position_written(Vec::new()));
            }
            assert!(cache.poll(&mut worker).is_empty());
            let sent = before + 6;
            assert_eq!(worker.edits_writes.len(), sent);

            // Stop again changes nothing.
            for _ in 0..2 {
                cache.stop_matched_run();
                assert_eq!(
                    cache.matched_run_progress(),
                    Some(MatchedProgress {
                        answered: before + 10 - sent,
                        total: 10,
                        stopping: true,
                    })
                );
            }
            assert_eq!(cache.take_matched_run_done(), None);

            // The answers after Stop, the last a failure; none makes room for a new write.
            for index in before..sent {
                assert!(cache.batch_running());
                let last = index + 1 == sent;
                let result = if last {
                    Err(WriteError::Locked)
                } else {
                    position_written(Vec::new())
                };
                queue_edits_answer(&mut worker, index, result);
                assert!(cache.poll(&mut worker).is_empty());
                assert_eq!(worker.edits_writes.len(), sent);
            }
            for (index, outcome) in taken_outcomes(&mut cache, &paths).into_iter().enumerate() {
                let expected = if index + 1 < sent {
                    written_outcome()
                } else if index + 1 == sent {
                    failed_outcome(WriteError::Locked, FileAfterFailure::Unchanged)
                } else {
                    MatchedOutcome::NotReached
                };
                assert_eq!(outcome, expected, "{before} before Stop, {index}");
            }
        }
    }

    #[test]
    fn stop_ends_a_matched_run_at_once_when_nothing_is_sent_and_touches_no_other_batch() {
        let mut worker = FakeSubmit::new([]);
        worker.edits_capacity = Some(0);
        let (mut cache, paths) = started_run(2, &mut worker);
        cache.stop_matched_run();
        // Stop again does not lose the run that is done.
        cache.stop_matched_run();
        assert_eq!(
            taken_outcomes(&mut cache, &paths),
            [MatchedOutcome::NotReached, MatchedOutcome::NotReached]
        );
        cache.stop_matched_run();
        assert_eq!(cache.take_matched_run_done(), None);

        worker.edits_capacity = Some(1);
        let position = paths
            .iter()
            .map(|path| (path.clone(), position_edits("30")));
        assert!(cache.start_position_batch(position.collect(), &mut worker));
        cache.stop_matched_run();
        assert!(cache.position_batch_running());
        worker.edits_capacity = None;
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(sent_edits_paths(&worker), paths);

        let mut worker = FakeSubmit::new([]);
        let mut cache = MetadataCache::default();
        assert!(cache.start_capture_batch(twelve_capture_rows("matched-stop"), &mut worker));
        cache.stop_matched_run();
        queue_capture_answer(&mut worker, 0, Ok(CaptureTimeReport::Unchanged));
        assert!(cache.poll(&mut worker).is_empty());
        assert_eq!(worker.capture_writes.len(), 7);
    }

    #[test]
    fn a_failed_image_says_where_its_file_is() {
        use FileAfterFailure::{AtBackup, NotKnown, Replaced, Unchanged};

        let not_safe = |stage, original| WriteError::NotSafe {
            stage,
            original,
            reason: "the reason".into(),
        };
        let backup = OriginalState::AtBackup(image_path("a.pwbak-1.jpg"));
        let cases = [
            (WriteError::ReadOnly, Unchanged),
            (WriteError::Locked, Unchanged),
            (WriteError::NotWritten("refused".into()), Unchanged),
            (WriteError::NoJournal, Unchanged),
            (WriteError::ExifToolTooOld, Unchanged),
            (WriteError::CaptureTimeChanged, Unchanged),
            (WriteError::Other("could not read".into()), Unchanged),
            (not_safe(Stage::Verify, OriginalState::Intact), Unchanged),
            (not_safe(Stage::Replace, backup), AtBackup),
            (
                not_safe(Stage::FinalCheck, OriginalState::Replaced),
                Replaced,
            ),
            (WriteError::Lost("a panic".into()), NotKnown),
        ];
        for (error, file) in cases {
            let mut worker = FakeSubmit::new([]);
            let (mut cache, paths) = started_run(2, &mut worker);
            queue_edits_answer(&mut worker, 0, Err(error.clone()));
            queue_edits_answer(&mut worker, 1, position_written(Vec::new()));
            assert!(cache.poll(&mut worker).is_empty());
            assert_eq!(
                taken_outcomes(&mut cache, &paths),
                [failed_outcome(error, file), written_outcome()]
            );
        }
    }

    #[test]
    fn a_stopped_worker_leaves_a_matched_runs_sent_images_not_known_and_the_rest_unchanged() {
        let stopped = || WriteError::Other(submit_error(SubmitError::Stopped));
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(8, &mut worker);
        // One answer is still in the channel.
        queue_edits_answer(&mut worker, 2, position_written(Vec::new()));
        let mut failures = Vec::new();
        cache.drain(
            || worker.events.pop_front().ok_or(TryRecvError::Disconnected),
            &mut failures,
        );
        assert!(failures.is_empty());
        for (index, outcome) in taken_outcomes(&mut cache, &paths).into_iter().enumerate() {
            let expected = match index {
                2 => written_outcome(),
                0..6 => failed_outcome(stopped(), FileAfterFailure::NotKnown),
                _ => failed_outcome(stopped(), FileAfterFailure::Unchanged),
            };
            assert_eq!(outcome, expected, "{index}");
            assert!(!cache.is_pending(&paths[index]));
        }

        // Stop was asked for before: those not sent stay not reached.
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(7, &mut worker);
        cache.stop_matched_run();
        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
        let outcomes = taken_outcomes(&mut cache, &paths);
        assert_eq!(outcomes[6], MatchedOutcome::NotReached);
        assert_eq!(
            outcomes[5],
            failed_outcome(stopped(), FileAfterFailure::NotKnown)
        );

        // The worker refuses the next writes before the cache has seen that it stopped.
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(8, &mut worker);
        worker.edits_stopped = true;
        for index in 0..6 {
            queue_edits_answer(&mut worker, index, position_written(Vec::new()));
        }
        assert!(cache.poll(&mut worker).is_empty());
        for (index, outcome) in taken_outcomes(&mut cache, &paths).into_iter().enumerate() {
            let expected = if index < 6 {
                written_outcome()
            } else {
                failed_outcome(stopped(), FileAfterFailure::Unchanged)
            };
            assert_eq!(outcome, expected, "{index}");
        }
    }

    #[test]
    fn a_matched_runs_lines_for_tasks_are_its_notices_and_then_its_failures() {
        let property = || "photoshop:City".to_owned();
        let failed = |error, file| failed_outcome(error, file);
        let unknown = FileAfterFailure::NotKnown;
        let outcomes = [
            failed(WriteError::ReadOnly, FileAfterFailure::Unchanged),
            // Nobody knows whether these were written: only the lost one's own text says so.
            failed(WriteError::Other("the worker stopped".into()), unknown),
            failed(WriteError::Lost("a panic".into()), unknown),
            MatchedOutcome::Written {
                notices: vec![
                    WriteNotice::ConflictKept {
                        property: property(),
                    },
                    WriteNotice::DigestNotWritten,
                ],
                kept: None,
                note: NoteLines::default(),
            },
            written_outcome(),
            MatchedOutcome::LeftAsItWas,
            MatchedOutcome::ChangedInWindow,
            MatchedOutcome::NotReached,
        ];
        let done = MatchedRunDone {
            outcomes: matched_images(outcomes.len())
                .into_iter()
                .map(|(path, _)| path)
                .zip(outcomes)
                .collect(),
        };
        let file = |index: usize| format!("rawstride-matched-{index}.jpg");
        let failures = [
            "Could not save metadata for rawstride-matched-0.jpg: the file is read-only",
            "rawstride-matched-1.jpg: the position may or may not have been written.",
            "Could not save metadata for rawstride-matched-2.jpg: the write stopped \
             unexpectedly; the file may have been changed",
        ];
        let notices = [
            editor_text(&EditorText::ConflictKept {
                file: file(3),
                property: property(),
            }),
            editor_text(&EditorText::NoDigestWritten { file: file(3) }),
        ];
        let expected = [notices.to_vec(), failures.map(str::to_owned).to_vec()].concat();
        assert_eq!(done.error_lines(), expected);

        // The box at exit says the same of each failure.
        let mut unsaved = UnsavedRatings::default();
        for (path, outcome) in &done.outcomes {
            unsaved.add_matched(path, Some(outcome));
        }
        assert_eq!(unsaved.failed, failures);
        assert!(unsaved.pending.is_empty());
        assert_eq!(unsaved.not_reached, 1);
    }

    #[test]
    fn closing_the_program_stops_a_matched_run_and_waits_only_for_the_writes_sent() {
        let mut worker = FakeSubmit::new([]);
        let (mut cache, paths) = started_run(12, &mut worker);
        queue_edits_answer(&mut worker, 0, position_written(Vec::new()));
        queue_edits_answer(&mut worker, 1, Err(WriteError::ReadOnly));
        queue_edits_answer(&mut worker, 3, Err(WriteError::Lost("a panic".into())));
        let start = Instant::now();
        let clock = std::cell::Cell::new(start);
        let unsaved = finish_pending_writes(
            &mut cache,
            &mut worker,
            || clock.get(),
            |pause| clock.set(clock.get() + pause),
        );
        assert_eq!(clock.get() - start, EXIT_WAIT_LIMIT);
        assert_eq!(worker.edits_writes.len(), 6, "no new write is sent");
        let failed = [
            "Could not save metadata for rawstride-matched-1.jpg: the file is read-only",
            "Could not save metadata for rawstride-matched-3.jpg: the write stopped \
             unexpectedly; the file may have been changed",
        ];
        assert_eq!(unsaved.failed, failed);
        let not_known = [2, 4, 5].map(|index| {
            let file = file_name(&paths[index]);
            format!("{file}: the position may or may not have been written.")
        });
        assert_eq!(unsaved.pending, not_known);
        assert_eq!(unsaved.not_reached, 6);
        let mut lines = [failed.map(str::to_owned).to_vec(), not_known.to_vec()].concat();
        lines.push(
            "6 images were not reached when positions were written, and are unchanged.".to_owned(),
        );
        assert_eq!(unsaved.lines(), lines);
        assert_eq!(unsaved_list_text(&unsaved), lines.join("\n"));

        // The last answers come while it waits.
        for index in [5, 2, 4] {
            queue_edits_answer(&mut worker, index, Ok(report(Vec::new())));
        }
        let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {
            panic!("the last answer has arrived")
        });
        assert_eq!(unsaved.failed, failed);
        assert!(unsaved.pending.is_empty());
        assert_eq!(unsaved.not_reached, 6);
        assert_eq!(cache.take_matched_run_done(), None);
    }

    #[test]
    fn closing_the_program_counts_a_matched_run_that_is_done_but_not_taken() {
        let mut worker = FakeSubmit::new([]);
        let (mut cache, _) = started_run(9, &mut worker);
        cache.stop_matched_run();
        for index in 0..6 {
            let result = if index == 4 {
                Err(WriteError::CaptureTimeChanged)
            } else {
                position_written(Vec::new())
            };
            queue_edits_answer(&mut worker, index, result);
        }
        assert!(cache.poll(&mut worker).is_empty());
        assert!(!cache.batch_running());
        let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {
            panic!("nothing is waited for")
        });
        assert_eq!(
            unsaved,
            UnsavedRatings {
                failed: vec![
                    "Could not save metadata for rawstride-matched-4.jpg: its capture time has \
                     changed since it was matched"
                        .to_owned()
                ],
                pending: Vec::new(),
                not_reached: 3,
                kept: Vec::new(),
                other: Vec::new(),
            }
        );

        // The number alone is shown too.
        let only_not_reached = UnsavedRatings {
            not_reached: 3,
            ..UnsavedRatings::default()
        };
        assert!(!only_not_reached.is_empty());
        let line = "3 images were not reached when positions were written, and are unchanged.";
        assert_eq!(only_not_reached.lines(), [line]);
        assert_eq!(unsaved_list_text(&only_not_reached), line);
    }

    const KEPT_NAME: &str = "rawstride-kept.pwbak-1.xmp";

    /// The image every write of the tests below keeps a version for.
    fn kept_image() -> PathBuf {
        image_path("rawstride-kept.ARW")
    }

    fn kept_line() -> String {
        "rawstride-kept.ARW: saved, but another program changed the file at the same moment; its \
         version is kept as rawstride-kept.pwbak-1.xmp"
            .to_owned()
    }

    fn kept_report(notices: Vec<WriteNotice>) -> Result<EditReport, WriteError> {
        Ok(EditReport {
            report: WriteReport::WrittenAndKept {
                target: image_path("rawstride-kept.xmp"),
                kept: image_path(KEPT_NAME),
            },
            notices,
        })
    }

    type SendKept = fn(&mut MetadataCache, &mut FakeSubmit);

    /// Every kind of write, sent, with an answer waiting that says that a version was kept.
    fn kept_writes() -> [(&'static str, SendKept); 8] {
        [
            ("rating", |cache, worker| {
                worker.write_result = Some(Ok(()));
                worker.write_kept = Some(image_path(KEPT_NAME));
                assert!(cache.set_rating(&kept_image(), RatingKey::Stars(4)).is_ok());
            }),
            ("turn", |cache, worker| {
                worker.write_result = Some(Ok(()));
                worker.write_kept = Some(image_path(KEPT_NAME));
                *cache = cache_with_orientation(&kept_image(), 6);
                assert_eq!(cache.turn(&[kept_image()], true), Ok(vec![]));
            }),
            ("window", |cache, worker| {
                assert_eq!(
                    cache.save_edits(&kept_image(), title_edits(), worker),
                    Ok(())
                );
                queue_edits_answer(worker, 0, kept_report(Vec::new()));
            }),
            ("batch", |cache, worker| {
                let window = image_path("rawstride-kept-window.jpg");
                let others = vec![(kept_image(), title_edits())];
                assert!(cache.start_batch(&window, title_edits(), others, worker));
                queue_edits_answer(worker, 0, Ok(report(Vec::new())));
                queue_edits_answer(worker, 1, kept_report(vec![WriteNotice::DigestNotWritten]));
            }),
            ("template", |cache, worker| {
                let images = vec![kept_image()];
                assert!(cache.start_template_batch(images, headline_template(), worker));
                let id = worker.template_writes[0].0;
                let answer = edits_written(id, &kept_image(), kept_report(Vec::new()));
                worker.events.push_back(answer);
            }),
            ("position", |cache, worker| {
                let images = vec![(kept_image(), position_edits("1.000000"))];
                assert!(cache.start_position_batch(images, worker));
                queue_edits_answer(worker, 0, kept_report(Vec::new()));
            }),
            ("matched", |cache, worker| {
                assert!(cache.start_matched_run(vec![(kept_image(), matched_edit(0))], worker));
                queue_edits_answer(worker, 0, kept_report(Vec::new()));
            }),
            ("capture time", |cache, worker| {
                assert!(cache.start_capture_batch(vec![(kept_image(), capture_change())], worker));
                queue_capture_answer(
                    worker,
                    0,
                    Ok(CaptureTimeReport::WrittenAndKept {
                        old: CAPTURE_TIME.into(),
                        new: SHIFTED_TIME.into(),
                        date_created: rawstride_metadata::DateCreatedChange::NotPresent,
                        notices: Vec::new(),
                        kept: image_path(KEPT_NAME),
                    }),
                );
            }),
        ]
    }

    #[test]
    fn every_kind_of_write_tells_once_of_a_kept_version_and_has_succeeded() {
        for (name, send) in kept_writes() {
            let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
            send(&mut cache, &mut worker);
            for _ in 0..3 {
                assert_eq!(cache.poll(&mut worker), [""; 0], "{name}");
            }
            assert_eq!(cache.take_kept_versions(), [kept_line()], "{name}");
            assert_eq!(cache.take_kept_versions(), [""; 0], "{name}");
            assert_eq!(cache.failure_text(), None, "{name}");
            assert_eq!(cache.pending_writes(), 0, "{name}");
            let written = cache.take_written();
            let written = written.iter().find(|answer| answer.path == kept_image());
            assert!(written.is_some_and(|answer| answer.succeeded), "{name}");
            // Where else it is told.
            match name {
                "rating" => assert_eq!(cache.current_rating(&kept_image()).stars, Some(4)),
                "turn" => assert_eq!(cache.orientation(&kept_image()), Some(3)),
                "window" => assert_eq!(
                    cache.take_editor_events(),
                    [EditorEvent::Saved {
                        path: kept_image(),
                        notices: Vec::new(),
                        kept: Some(image_path(KEPT_NAME)),
                        is_nothing_saved: false,
                        note: NoteLines::default(),
                    }]
                ),
                "batch" => {
                    let events = cache.take_editor_events();
                    let [EditorEvent::BatchDone(summary)] = &events[..] else {
                        panic!("{events:?}")
                    };
                    assert_eq!((summary.written, summary.failed.len()), (2, 0));
                    assert_eq!(summary.kept.len(), 2);
                    assert_eq!(summary.kept[0], kept_line());
                }
                "template" => assert_eq!(
                    cache.take_template_batch_done().map(|summary| summary.kept),
                    Some(vec![kept_line()])
                ),
                // Its lines go to the list that has the line already.
                "position" => assert_eq!(
                    cache.take_position_batch_done().map(|summary| summary.kept),
                    Some(Vec::new())
                ),
                "matched" => {
                    let Some(done) = cache.take_matched_run_done() else {
                        panic!("the run has ended")
                    };
                    assert_eq!(done.error_lines(), [""; 0]);
                    assert_eq!(
                        done.outcomes,
                        [(
                            kept_image(),
                            MatchedOutcome::Written {
                                notices: Vec::new(),
                                kept: Some(image_path(KEPT_NAME)),
                                note: NoteLines::default(),
                            }
                        )]
                    );
                }
                _ => assert_eq!(
                    cache.take_capture_answers(),
                    [CaptureAnswer {
                        path: kept_image(),
                        new: Some(SHIFTED_TIME.into()),
                    }]
                ),
            }
        }
    }

    #[test]
    fn closing_the_program_tells_of_a_kept_version_of_every_kind() {
        for (name, send) in kept_writes() {
            // Answered during the wait, and before it but not yet shown.
            for answered in [false, true] {
                let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
                send(&mut cache, &mut worker);
                if answered {
                    for _ in 0..3 {
                        cache.poll(&mut worker);
                    }
                }
                let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {});
                assert_eq!(
                    unsaved,
                    UnsavedRatings {
                        kept: vec![kept_line()],
                        ..UnsavedRatings::default()
                    },
                    "{name}, {answered}"
                );
                assert!(!unsaved.is_empty());
                assert_eq!(unsaved_list_text(&unsaved), kept_line());
                // Nothing is unsaved, and the title does not say so.
                assert_eq!(unsaved.title(), "RawStride");
            }
        }
    }

    #[test]
    fn at_exit_no_kept_version_is_left_out_of_a_long_list() {
        let names = |count: usize| (0..count).map(|n| format!("{n}.ARW")).collect::<Vec<_>>();
        let unsaved = UnsavedRatings {
            kept: names(25),
            failed: names(21),
            not_reached: 1,
            ..UnsavedRatings::default()
        };
        assert_eq!(unsaved.title(), "Unsaved Changes");
        let text = unsaved_list_text(&unsaved);
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[..25], names(25));
        assert_eq!(lines[25..45], names(20));
        assert_eq!(lines[45], "… and 1 more");
        assert_eq!(lines.len(), 47);
    }

    /// A write another program stopped is a failure as any other: nothing else of a batch stops.
    #[test]
    fn a_write_another_program_stopped_is_a_failure_with_its_reason() {
        let (a, b, c) = batch_images();
        let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
        let others = vec![(b, title_edits()), (c, title_edits())];
        assert!(cache.start_batch(&a, title_edits(), others, &mut worker));
        queue_edits_answer(&mut worker, 0, Err(WriteError::ChangedMeanwhile));
        queue_edits_answer(&mut worker, 1, Ok(report(Vec::new())));
        queue_edits_answer(&mut worker, 2, Err(WriteError::RemovedMeanwhile));
        assert!(cache.poll(&mut worker).is_empty());
        let events = cache.take_editor_events();
        let [EditorEvent::BatchDone(summary)] = &events[..] else {
            panic!("{events:?}")
        };
        assert_eq!(summary.written, 1);
        assert_eq!(
            summary.failed,
            [
                "Could not save metadata for rawstride-batch-a.jpg: another program was saving \
                 the file at the same time; nothing was saved",
                "Could not save metadata for rawstride-batch-c.DNG: another program removed the \
                 file while it was being saved; nothing was saved",
            ]
        );
        for error in [WriteError::ChangedMeanwhile, WriteError::RemovedMeanwhile] {
            assert_eq!(FileAfterFailure::from(&error), FileAfterFailure::Unchanged);
        }
    }

    #[test]
    fn the_images_not_reached_stand_last_and_are_not_among_the_twenty_lines() {
        let not_reached = "1 image was not reached when positions were written, and is unchanged.";
        for (files, more) in [(19, None), (20, None), (21, Some("… and 1 more"))] {
            let names: Vec<_> = (1..=files).map(|n| format!("image{n}.ARW")).collect();
            let unsaved = UnsavedRatings {
                failed: names[..3].to_vec(),
                pending: names[3..].to_vec(),
                not_reached: 1,
                kept: Vec::new(),
                other: Vec::new(),
            };
            let text = unsaved_list_text(&unsaved);
            let mut expected: Vec<_> = names.iter().take(20).map(String::as_str).collect();
            expected.extend(more);
            expected.push(not_reached);
            assert_eq!(text.lines().collect::<Vec<_>>(), expected, "{files}");
        }
    }

    #[test]
    fn closing_after_stop_says_only_how_many_images_were_not_reached() {
        let mut worker = FakeSubmit::new([]);
        let (mut cache, _) = started_run(8, &mut worker);
        cache.stop_matched_run();
        // One keeps the position it has, which is no line of its own and not among the others.
        for index in 0..6 {
            let result = if index == 2 {
                Ok(report(Vec::new()))
            } else {
                position_written(Vec::new())
            };
            queue_edits_answer(&mut worker, index, result);
        }
        let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {
            panic!("every answer has arrived")
        });
        assert!(!unsaved.is_empty());
        assert_eq!(
            unsaved_list_text(&unsaved),
            "2 images were not reached when positions were written, and are unchanged."
        );

        // A run that reached every image leaves nothing to say.
        let mut worker = FakeSubmit::new([]);
        let (mut cache, _) = started_run(2, &mut worker);
        queue_edits_answer(&mut worker, 0, position_written(Vec::new()));
        queue_edits_answer(&mut worker, 1, Ok(report(Vec::new())));
        let unsaved = finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {
            panic!("every answer has arrived")
        });
        assert!(unsaved.is_empty());
        assert_eq!(unsaved.lines(), [""; 0]);
    }

    /// Notes of writes for the tests of what is told of them (T730).
    pub(crate) mod notes {
        use rawstride_metadata::{
            Detail, EntryDetails, LeftList, LeftReason, RefusalReason, Report, SidecarWriter,
            WriteNote,
        };

        pub(crate) const CREATED: &str = "Iptc4xmpExt:LocationCreated";
        const ARTWORKS: &str = "Iptc4xmpExt:ArtworkOrObject";

        pub(crate) const KEPT: &str = "Location Created (Umeå) kept \"Venue: Umeå stadshus\", which \
                                       RawStride does not know. To remove it, remove the whole \
                                       entry.";
        pub(crate) const BY_EXIFTOOL: &str =
            "saved by ExifTool, because RawStride's own copy was not accepted (why).";
        pub(crate) const LEFT: &str = "Artwork or Object in the Image was not saved, because \
                                       \"Venue: Umeå stadshus\" would have been lost. The other \
                                       changes were saved.";
        pub(crate) const NOTHING_SAVED: &str = "Artwork or Object in the Image was not saved, \
                                                because \"Venue: Umeå stadshus\" would have been \
                                                lost.";
        pub(crate) const POSITION_LEFT: &str = "The position was not saved, because \"Venue: Umeå \
                                                stadshus\" in Location Created would have been \
                                                lost.";

        pub(crate) fn of(name: &str, text: &str) -> String {
            format!("{name}: {text}")
        }

        fn venue() -> Vec<Detail> {
            vec![Detail {
                name: "Venue".into(),
                text: "Umeå stadshus".into(),
                known: None,
                is_empty: false,
            }]
        }

        fn left(property: &'static str) -> LeftList {
            LeftList {
                property,
                texts: Vec::new(),
                field: None,
                reason: LeftReason::WouldBeLost,
                details: venue(),
                is_unreadable: false,
                is_only_position: property == CREATED,
            }
        }

        fn kept() -> Vec<EntryDetails> {
            vec![EntryDetails {
                property: CREATED,
                texts: vec!["Umeå".into()],
                outer_texts: 0,
                field: None,
                details: venue(),
            }]
        }

        /// RawStride wrote, and there is nothing to tell.
        pub(crate) fn ordinary() -> WriteNote {
            WriteNote {
                writer: Some(SidecarWriter::RawStride),
                refusal: None,
                report: Report::default(),
            }
        }

        pub(crate) fn detail_kept() -> WriteNote {
            WriteNote {
                report: Report {
                    kept: kept(),
                    ..Report::default()
                },
                ..ordinary()
            }
        }

        /// Everything that can be told of one write: [`LEFT`], [`KEPT`] and [`BY_EXIFTOOL`].
        pub(crate) fn everything() -> WriteNote {
            WriteNote {
                writer: Some(SidecarWriter::ExifTool),
                refusal: Some(RefusalReason::Copy("why".into())),
                report: Report {
                    kept: kept(),
                    left: vec![left(ARTWORKS)],
                    ..Report::default()
                },
            }
        }

        /// [`NOTHING_SAVED`]: the list was all that was to be written.
        pub(crate) fn nothing_saved() -> WriteNote {
            WriteNote {
                writer: None,
                ..everything()
            }
        }

        /// [`POSITION_LEFT`]. Something else was written too when `is_written`.
        pub(crate) fn position_left(is_written: bool) -> WriteNote {
            WriteNote {
                writer: is_written.then_some(SidecarWriter::ExifTool),
                refusal: None,
                report: Report {
                    left: vec![left(CREATED)],
                    is_position_left: true,
                    ..Report::default()
                },
            }
        }

        /// The places were left, but the position in them, all that was asked for, was written.
        pub(crate) fn position_written() -> WriteNote {
            WriteNote {
                report: Report {
                    left: vec![left(CREATED)],
                    ..Report::default()
                },
                ..ordinary()
            }
        }
    }

    /// What a write's note says is told once for each kind of write, in every place it has (T730).
    mod save_notes {
        use super::notes::{self, BY_EXIFTOOL, KEPT, LEFT, POSITION_LEFT};
        use super::*;

        fn name() -> String {
            file_name(&kept_image())
        }

        fn everything_lines() -> NoteLines {
            NoteLines {
                unsaved: vec![notes::of(&name(), LEFT)],
                other: vec![notes::of(&name(), KEPT), notes::of(&name(), BY_EXIFTOOL)],
            }
        }

        /// The write of that kind has answered with `note`.
        fn answered(send: SendKept, note: WriteNote) -> MetadataCache {
            let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
            worker.notes.insert(kept_image(), note);
            send(&mut cache, &mut worker);
            for _ in 0..3 {
                assert_eq!(cache.poll(&mut worker), [""; 0]);
            }
            cache
        }

        /// Beside a kept version of another program, which is told as before.
        #[test]
        fn every_kind_of_write_tells_its_note_once_in_each_of_its_places() {
            let lines = everything_lines();
            for (kind, send) in kept_writes() {
                let mut cache = answered(send, notes::everything());
                assert_eq!(cache.take_kept_versions(), [kept_line()], "{kind}");
                let queued = [&lines.other[..], &lines.unsaved[..]].concat();
                assert_eq!(cache.take_note_lines(), queued, "{kind}");
                assert_eq!(cache.take_note_lines(), [""; 0], "{kind}");
                assert_eq!(cache.take_kept_versions(), [""; 0], "{kind}");
                let answers = cache.take_written();
                let answer = answers.iter().find(|answer| answer.path == kept_image());
                assert!(answer.is_some_and(|answer| answer.succeeded), "{kind}");
                let summary = |summary: BatchSummary| {
                    assert_eq!(summary.failed, [""; 0], "{kind}");
                    assert_eq!(summary.left_count, None, "{kind}: one image");
                    summary.note
                };
                match kind {
                    "rating" | "turn" => {}
                    "window" => {
                        let events = cache.take_editor_events();
                        let [
                            EditorEvent::Saved {
                                note,
                                is_nothing_saved,
                                ..
                            },
                        ] = &events[..]
                        else {
                            panic!("{events:?}")
                        };
                        // Without the image's name.
                        assert_eq!(note.unsaved, [LEFT]);
                        assert_eq!(note.other, [KEPT, BY_EXIFTOOL]);
                        assert!(!is_nothing_saved);
                    }
                    "batch" => {
                        let mut events = cache.take_editor_events();
                        let Some(EditorEvent::BatchDone(done)) = events.pop() else {
                            panic!("the batch has ended")
                        };
                        assert_eq!(done.written, 2);
                        assert_eq!(summary(done), lines);
                    }
                    "template" => {
                        let done = cache.take_template_batch_done().unwrap();
                        assert_eq!(done.written, 1);
                        assert_eq!(summary(done), lines);
                    }
                    // Its lines go to the list that has them already.
                    "position" => {
                        let done = cache.take_position_batch_done().unwrap();
                        assert_eq!(summary(done), NoteLines::default());
                    }
                    "matched" => {
                        let done = cache.take_matched_run_done().unwrap();
                        assert_eq!(done.error_lines(), [""; 0]);
                        let [(_, MatchedOutcome::Written { note, .. })] = &done.outcomes[..] else {
                            panic!("{done:?}")
                        };
                        assert_eq!(note, &lines);
                    }
                    "capture time" => {
                        let done = cache.take_capture_batch_done().unwrap();
                        assert_eq!(done.notes, BTreeMap::from([(0, lines.clone())]));
                    }
                    other => panic!("a new kind of write: {other}"),
                }
            }
        }

        /// The answer without a note is that of the writer that is chosen today.
        #[test]
        fn an_ordinary_write_tells_nothing_and_gives_what_it_gave_without_a_note() {
            for (kind, send) in kept_writes() {
                let seen = |mut cache: MetadataCache| {
                    assert_eq!(cache.take_note_lines(), [""; 0], "{kind}");
                    let summaries = [
                        cache.take_template_batch_done(),
                        cache.take_position_batch_done(),
                    ];
                    let matched = cache.take_matched_run_done();
                    let capture = cache.take_capture_batch_done();
                    let capture = capture.map(|done| (done.outcomes, done.notes));
                    format!(
                        "{:?}",
                        (
                            cache.take_editor_events(),
                            cache.take_written(),
                            summaries,
                            matched,
                            capture
                        )
                    )
                };
                let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
                send(&mut cache, &mut worker);
                for _ in 0..3 {
                    cache.poll(&mut worker);
                }
                let without = seen(cache);
                for note in [notes::ordinary(), notes::position_written()] {
                    assert_eq!(seen(answered(send, note)), without, "{kind}");
                }
            }
        }

        #[test]
        fn at_exit_what_was_not_saved_stands_with_the_failures() {
            for (kind, send) in kept_writes() {
                for is_answered in [false, true] {
                    let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
                    worker.notes.insert(kept_image(), notes::everything());
                    send(&mut cache, &mut worker);
                    if is_answered {
                        for _ in 0..3 {
                            cache.poll(&mut worker);
                        }
                    }
                    let unsaved =
                        finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {});
                    let lines = everything_lines();
                    assert_eq!(unsaved.failed, lines.unsaved, "{kind}, {is_answered}");
                    assert_eq!(unsaved.other, lines.other, "{kind}, {is_answered}");
                    assert_eq!(unsaved.title(), "Unsaved Changes");
                    let mut expected = vec![kept_line()];
                    expected.extend(lines.unsaved);
                    expected.extend(lines.other);
                    assert_eq!(unsaved_list_text(&unsaved), expected.join("\n"));

                    // Only something kept: it is told, and nothing is unsaved.
                    let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
                    worker.notes.insert(kept_image(), notes::detail_kept());
                    send(&mut cache, &mut worker);
                    cache.poll(&mut worker);
                    cache.take_kept_versions();
                    let unsaved =
                        finish_pending_writes(&mut cache, &mut worker, Instant::now, |_| {});
                    let kept = notes::of(&name(), KEPT);
                    let list = unsaved_list_text(&unsaved);
                    assert!(list.ends_with(&kept), "{kind}: {list}");
                    assert!(!unsaved.is_empty());
                    assert_eq!(unsaved.title(), "RawStride", "{kind}");
                }
            }
        }

        /// A long list at exit has the numbers of images first, then what was not saved, and what was
        /// kept is cut away before that.
        #[test]
        fn at_exit_the_numbers_and_what_was_not_saved_are_cut_last() {
            let line = |text: &str, count: usize| -> Vec<String> {
                (0..count).map(|n| format!("{n}: {text}")).collect()
            };
            let mut unsaved = UnsavedRatings {
                failed: vec!["failed".into()],
                ..UnsavedRatings::default()
            };
            unsaved.add_import(ImportEvent::VersionKept {
                text: "version".into(),
            });
            unsaved.add_import(ImportEvent::SaveNote {
                lines: NoteLines {
                    unsaved: line("left", 15),
                    other: line("kept", 15),
                },
            });
            unsaved.add_import(ImportEvent::LeftCount {
                text: "15 of 15".into(),
            });
            let mut expected = vec!["version".to_owned(), "15 of 15".into(), "failed".into()];
            expected.extend(line("left", 15));
            expected.extend(line("kept", 3));
            expected.push("… and 12 more".into());
            assert_eq!(unsaved_list_text(&unsaved), expected.join("\n"));
            assert_eq!(unsaved.title(), "Unsaved Changes");
        }

        /// The metadata window's save, the position batch and the matched run: the position was not
        /// saved, whatever else was written.
        #[test]
        fn a_position_that_was_left_is_no_written_position() {
            for (kind, send) in kept_writes() {
                if !["window", "position", "matched"].contains(&kind) {
                    continue;
                }
                for is_written in [false, true] {
                    let mut cache = answered(send, notes::position_left(is_written));
                    let line = notes::of(&name(), POSITION_LEFT);
                    assert_eq!(
                        cache.take_note_lines(),
                        std::slice::from_ref(&line),
                        "{kind}"
                    );
                    let answers = cache.take_written();
                    assert_eq!(answers.len(), 1);
                    assert_eq!((answers[0].succeeded, &answers[0].value), (true, &None));
                    match kind {
                        "window" => {
                            let events = cache.take_editor_events();
                            let [
                                EditorEvent::Saved {
                                    note,
                                    is_nothing_saved,
                                    ..
                                },
                            ] = &events[..]
                            else {
                                panic!("{events:?}")
                            };
                            assert_eq!(note.unsaved, [POSITION_LEFT]);
                            assert_eq!(*is_nothing_saved, !is_written);
                        }
                        "position" => {
                            let done = cache.take_position_batch_done().unwrap();
                            assert_eq!((done.written, done.total), (0, 1));
                            assert_eq!(done.lines(), ["Written to 0 of 1 image."]);
                        }
                        _ => {
                            let done = cache.take_matched_run_done().unwrap();
                            assert_eq!(done.error_lines(), [""; 0]);
                            let [(_, MatchedOutcome::PositionLeft { note, .. })] =
                                &done.outcomes[..]
                            else {
                                panic!("{done:?}")
                            };
                            assert_eq!(note.unsaved, [line]);
                        }
                    }
                }
                // Written though the places are left otherwise.
                let mut cache = answered(send, notes::position_written());
                let position = (kind != "window").then_some(WrittenValue::Position);
                assert_eq!(cache.take_written()[0].value, position, "{kind}");
            }
        }

        /// A matched image that changed nothing, since its position was left, has not kept the
        /// position by its own; a notice of such a write is still told.
        #[test]
        fn a_matched_image_that_was_left_is_an_outcome_of_its_own() {
            let mut worker = FakeSubmit::new([]);
            let (mut cache, paths) = started_run(5, &mut worker);
            for index in [0, 1, 3] {
                let note = notes::position_left(false);
                worker.notes.insert(paths[index].clone(), note);
            }
            let notice = || vec![WriteNotice::DigestNotWritten];
            queue_edits_answer(&mut worker, 3, Ok(report(notice())));
            queue_edits_answer(&mut worker, 0, Ok(report(Vec::new())));
            queue_edits_answer(&mut worker, 1, Err(WriteError::ReadOnly));
            queue_edits_answer(&mut worker, 2, Ok(report(Vec::new())));
            queue_edits_answer(&mut worker, 4, position_written(Vec::new()));
            assert_eq!(cache.poll(&mut worker), [""; 0]);
            let done = cache.take_matched_run_done().unwrap();
            let kinds: Vec<_> = done
                .outcomes
                .iter()
                .map(|(path, outcome)| match outcome {
                    MatchedOutcome::PositionLeft { note, .. } => {
                        assert_eq!(note.unsaved, [notes::of(&file_name(path), POSITION_LEFT)]);
                        "left"
                    }
                    MatchedOutcome::Failed { .. } => "failed",
                    MatchedOutcome::LeftAsItWas => "as it was",
                    MatchedOutcome::Written { .. } => "written",
                    _ => "other",
                })
                .collect();
            assert_eq!(kinds, ["left", "failed", "as it was", "left", "written"]);
            // The failed one, whose write said the same, is told by its failure alone.
            let queued = cache.take_note_lines();
            assert_eq!(queued.len(), 3, "{queued:?}");
            assert_eq!(
                queued.last().map(String::as_str),
                Some("3 of 5 images did not get their position.")
            );
            let errors = done.error_lines();
            assert_eq!(errors.len(), 2, "{errors:?}");
            assert!(errors.iter().all(|line| !line.contains("The position was")));
        }

        /// Images that the stopped run never came to are not in the number.
        #[test]
        fn a_stopped_run_counts_the_images_it_came_to() {
            let mut worker = FakeSubmit::new([]);
            let (mut cache, paths) = started_run(8, &mut worker);
            let sent = worker.edits_writes.len();
            assert!(sent < 8);
            cache.stop_matched_run();
            for path in &paths[..2] {
                worker
                    .notes
                    .insert(path.clone(), notes::position_left(false));
            }
            for index in 0..sent {
                queue_edits_answer(&mut worker, index, position_written(Vec::new()));
            }
            cache.poll(&mut worker);
            let expected = format!("2 of {sent} images did not get their position.");
            assert_eq!(cache.take_note_lines().last(), Some(&expected));
        }

        /// The window's own image and two others; each line names its own image, and an image where
        /// nothing was written is not counted as written.
        #[test]
        fn a_batch_lists_each_images_lines_and_how_many_were_left() {
            for (own, second, third, written, count) in [
                (Some(notes::everything()), None, None, 3, None),
                (
                    Some(notes::everything()),
                    Some(notes::nothing_saved()),
                    None,
                    2,
                    Some("2 of 3 images were not saved completely."),
                ),
                (
                    Some(notes::nothing_saved()),
                    Some(notes::nothing_saved()),
                    Some(notes::nothing_saved()),
                    0,
                    Some("3 of 3 images were not saved completely."),
                ),
                (
                    Some(notes::detail_kept()),
                    Some(notes::detail_kept()),
                    None,
                    3,
                    None,
                ),
            ] {
                let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
                let (a, b, c) = start_three(&mut cache, &mut worker);
                let mut expected = NoteLines::default();
                for (path, note) in [(&a, own), (&b, second), (&c, third)] {
                    if let Some(note) = note {
                        let told = note.to_tell(&[]);
                        expected.append(NoteLines::of(Some(&file_name(path)), &told));
                        worker.notes.insert(path.clone(), note);
                    }
                }
                for index in 0..3 {
                    queue_edits_answer(&mut worker, index, Ok(report(Vec::new())));
                }
                assert_eq!(cache.poll(&mut worker), [""; 0]);
                let mut events = cache.take_editor_events();
                let Some(EditorEvent::BatchDone(summary)) = events.pop() else {
                    panic!("the batch has ended")
                };
                assert_eq!(summary.written, written);
                assert_eq!(summary.note, expected);
                assert_eq!(summary.left_count.as_deref(), count);
                let line = |text: &str, error| StatusLine {
                    text: text.into(),
                    error,
                };
                let mut lines = vec![line(&format!("Written to {written} of 3 images."), false)];
                lines.extend(expected.unsaved.iter().map(|text| line(text, true)));
                lines.extend(expected.other.iter().map(|text| line(text, false)));
                lines.extend(count.map(|text| line(text, true)));
                assert_eq!(summary.status_lines(), lines);
                let mut queued = expected.other;
                queued.extend(expected.unsaved);
                queued.extend(count.map(str::to_owned));
                assert_eq!(cache.take_note_lines(), queued);
            }
        }

        /// A failed image did not get everything either.
        #[test]
        fn the_failed_images_are_in_the_number_when_two_were_left() {
            let (mut cache, mut worker) = (MetadataCache::default(), FakeSubmit::new([]));
            let images: Vec<_> = (0..4)
                .map(|index| image_path(&format!("rawstride-left-{index}.ARW")))
                .collect();
            assert!(cache.start_template_batch(images.clone(), headline_template(), &mut worker));
            for path in &images[..2] {
                worker.notes.insert(path.clone(), notes::everything());
            }
            for (index, path) in images.iter().enumerate() {
                let id = worker.template_writes[index].0;
                let result = match index {
                    2 => Err(WriteError::ReadOnly),
                    _ => Ok(report(Vec::new())),
                };
                worker.events.push_back(edits_written(id, path, result));
            }
            cache.poll(&mut worker);
            let summary = cache.take_template_batch_done().unwrap();
            let count = "3 of 4 images were not saved completely.";
            assert_eq!((summary.written, summary.failed.len()), (3, 1));
            assert_eq!(summary.left_count.as_deref(), Some(count));
            assert_eq!(
                cache.take_note_lines().last().map(String::as_str),
                Some(count)
            );
        }
    }

    /// The values of an image are read again after a write that met another program, or that left
    /// the file in doubt (ADR 0032 Q-E25, Q-E38, Q-E39, T710).
    mod read_again {
        use super::*;
        use rawstride_metadata::safe_write::Stage;

        const FIRST_READ: RequestId = 7;
        const REREAD: RequestId = 110;
        const THEIR_TIME: &str = "2026:11:29 12:30:00";

        fn rating(stars: i8, label: &str) -> Rating {
            Rating {
                stars: Some(stars),
                label: Some(label.into()),
            }
        }

        /// The answer of the read `id` of one image: stars, label, turn and capture time.
        fn values(id: RequestId, path: &Path, stars: i8, turn: u16, time: &str) -> WorkerEvent {
            WorkerEvent::RatingsRead {
                id,
                result: Ok(HashMap::from([(path.to_owned(), rating(stars, "Red"))])),
                orientations: HashMap::from([(path.to_owned(), turn)]),
                capture_times: HashMap::from([(path.to_owned(), time.to_owned())]),
                preserved_names: HashMap::new(),
            }
        }

        fn their_values(id: RequestId, path: &Path) -> WorkerEvent {
            values(id, path, 2, 8, THEIR_TIME)
        }

        /// The answer of a read of an image whose sidecar is gone.
        fn no_values(id: RequestId) -> WorkerEvent {
            WorkerEvent::RatingsRead {
                id,
                result: Ok(HashMap::new()),
                orientations: HashMap::new(),
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            }
        }

        fn failed_read(id: RequestId) -> WorkerEvent {
            WorkerEvent::RatingsRead {
                id,
                result: Err("no values were read".into()),
                orientations: HashMap::new(),
                capture_times: HashMap::new(),
                preserved_names: HashMap::new(),
            }
        }

        fn stars_written(
            id: RequestId,
            path: &Path,
            result: Result<(), WriteError>,
            met_other: bool,
        ) -> WorkerEvent {
            WorkerEvent::RatingWritten {
                id,
                path: path.to_owned(),
                change: RatingChange::of_stars(Some(5)),
                result,
                kept: None,
                met_other,
                note: None,
            }
        }

        fn in_doubt(original: OriginalState) -> WriteError {
            WriteError::NotSafe {
                stage: Stage::Replace,
                original,
                reason: "the reason".into(),
            }
        }

        /// `files` read with four stars, Blue, the turn 6 and `CAPTURE_TIME`.
        fn loaded(files: &[PathBuf]) -> (MetadataCache, FakeSubmit) {
            let mut worker = FakeSubmit::new([Ok(FIRST_READ)]);
            let mut cache = loaded_cache(files, &mut worker);
            let of = |path: &PathBuf| path.clone();
            worker.events.push_back(WorkerEvent::RatingsRead {
                id: FIRST_READ,
                result: Ok(files
                    .iter()
                    .map(|path| (of(path), rating(4, "Blue")))
                    .collect()),
                orientations: files.iter().map(|path| (of(path), 6)).collect(),
                capture_times: files
                    .iter()
                    .map(|path| (of(path), CAPTURE_TIME.into()))
                    .collect(),
                preserved_names: HashMap::new(),
            });
            assert!(cache.poll(&mut worker).is_empty());
            cache.take_capture_reads();
            cache.take_orientation_changes();
            worker.read_attempts.clear();
            (cache, worker)
        }

        type Shown = (Option<Rating>, Option<u16>, Option<String>);

        fn shown(cache: &MetadataCache, path: &Path) -> Shown {
            (
                cache.shown_rating(path).cloned(),
                cache.orientation(path),
                cache.xmp_capture_time(path).map(str::to_owned),
            )
        }

        fn first_values() -> Shown {
            (Some(rating(4, "Blue")), Some(6), Some(CAPTURE_TIME.into()))
        }

        fn new_values() -> Shown {
            (Some(rating(2, "Red")), Some(8), Some(THEIR_TIME.into()))
        }

        fn read_again(
            rating: Rating,
            turn: Option<Option<u16>>,
            after_failure: bool,
        ) -> WrittenValue {
            WrittenValue::ReadAgain {
                rating,
                turn,
                after_failure,
            }
        }

        /// Points 1 to 3: for every kind of write and every answer, one read or none, sent after
        /// the answer; then the values in the file are shown and told.
        #[test]
        fn a_write_that_met_another_program_or_left_doubt_is_followed_by_one_read() {
            let raw = image_path("rawstride-again-each.ARW");
            let backup = || OriginalState::AtBackup("backup.xmp".into());
            // The error, whether the write met another program, and whether the image is read.
            let cases = [
                (None, false, false),
                (None, true, true),
                (Some(WriteError::Locked), false, false),
                (Some(WriteError::Locked), true, true),
                (Some(WriteError::ChangedMeanwhile), true, true),
                (Some(WriteError::RemovedMeanwhile), true, true),
                (Some(in_doubt(OriginalState::Intact)), false, false),
                (Some(in_doubt(OriginalState::Replaced)), false, true),
                (Some(in_doubt(backup())), false, true),
                (Some(WriteError::Lost("lost".into())), false, true),
            ];
            for kind in ["rating", "turn", "edits", "time"] {
                for (error, met_other, read) in cases.clone() {
                    let what = format!("{kind}, {error:?}, {met_other}");
                    let fails = error.is_some();
                    let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                    let id = 100;
                    let path = raw.clone();
                    let result = error.map_or(Ok(()), Err);
                    let event = match kind {
                        "rating" => stars_written(id, &path, result, met_other),
                        "turn" => WorkerEvent::OrientationWritten {
                            id,
                            path,
                            orientation: 3,
                            result,
                            kept: None,
                            met_other,
                            note: None,
                        },
                        "edits" => WorkerEvent::EditsWritten {
                            id,
                            path,
                            result: result.map(|()| report(Vec::new())),
                            met_other,
                            note: None,
                        },
                        _ => {
                            let rows = vec![(path.clone(), capture_change())];
                            assert!(cache.start_capture_batch(rows, &mut worker));
                            WorkerEvent::CaptureTimeWritten {
                                id: worker.capture_writes[0].0,
                                path,
                                change: capture_change(),
                                result: result.map(|()| CaptureTimeReport::Unchanged),
                                met_other,
                                note: None,
                            }
                        }
                    };
                    // A failed capture-time write is followed by a read already (ADR 0020 C5).
                    let read = read || (kind == "time" && fails);
                    worker.events.push_back(event);
                    worker.read_responses.push_back(Ok(REREAD));
                    cache.poll(&mut worker);
                    assert_eq!(shown(&cache, &raw), first_values(), "{what}");
                    assert_eq!(cache.take_written().len(), 1, "{what}");
                    let expected = if read {
                        vec![vec![raw.clone()]]
                    } else {
                        vec![]
                    };
                    assert_eq!(worker.read_attempts, expected, "{what}");
                    assert_eq!(cache.capture_rereads_pending(), read, "{what}");
                    if !read {
                        continue;
                    }

                    worker.events.push_back(their_values(REREAD, &raw));
                    assert!(cache.poll(&mut worker).is_empty());
                    assert_eq!(shown(&cache, &raw), new_values(), "{what}");
                    assert_eq!(
                        cache.take_written(),
                        [WriteAnswer {
                            path: raw.clone(),
                            succeeded: true,
                            // "Unchanged" of a capture time has not written it.
                            value: Some(read_again(
                                rating(2, "Red"),
                                Some(Some(8)),
                                fails || kind == "time"
                            )),
                        }],
                        "{what}"
                    );
                    assert_eq!(
                        cache.take_orientation_changes(),
                        [(raw.clone(), Some(8))],
                        "{what}"
                    );
                    assert_eq!(
                        cache.take_capture_reads(),
                        [(raw.clone(), Some(THEIR_TIME.into()))],
                        "{what}"
                    );
                    // Nothing goes on: the read is the last thing.
                    cache.poll(&mut worker);
                    assert_eq!(worker.read_attempts.len(), 1, "{what}");
                    assert!(!cache.capture_rereads_pending(), "{what}");
                }
            }
        }

        /// A key pressed before the read's answer stays on top, whenever it was pressed: before the
        /// write's answer, while the read waits, and after it was sent; also one the queue has not
        /// taken. The other half and the turn are the file's.
        #[test]
        fn a_key_pressed_before_the_answer_of_the_read_stays_on_top() {
            for moment in ["before the answer", "read waits", "read sent", "not sent"] {
                let raw = image_path("rawstride-again-key.ARW");
                let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                let turn_file = std::slice::from_ref(&raw);
                let press = |cache: &mut MetadataCache| {
                    cache.set_rating(&raw, RatingKey::Stars(5)).unwrap();
                    assert_eq!(cache.turn(turn_file, true), Ok(Vec::new()));
                };
                // The write that meets the other program: the label.
                cache.set_rating(&raw, RatingKey::Label("Green")).unwrap();
                cache.poll(&mut worker);
                assert_eq!(worker.write_attempts.len(), 1);
                worker.next_write_id = REREAD + 1;
                let answer = |met_other| WorkerEvent::RatingWritten {
                    id: 100,
                    path: raw.clone(),
                    change: RatingChange::default(),
                    result: Err(WriteError::ChangedMeanwhile),
                    kept: None,
                    met_other,
                    note: None,
                };
                let sent_in_time = moment != "not sent";
                if moment == "before the answer" {
                    press(&mut cache);
                }
                worker.events.push_back(answer(true));
                if moment != "read waits" {
                    worker.read_responses.push_back(Ok(REREAD));
                }
                cache.poll(&mut worker);
                if moment != "before the answer" {
                    if !sent_in_time {
                        worker.shared_capacity = Some(0);
                    }
                    press(&mut cache);
                    if moment == "read waits" {
                        assert!(cache.is_pending(&raw));
                        worker.read_responses.push_back(Ok(REREAD));
                    }
                    cache.poll(&mut worker);
                }
                let sent = if sent_in_time { 2 } else { 1 };
                assert_eq!(worker.write_attempts.len(), sent, "{moment}");

                worker.events.push_back(their_values(REREAD, &raw));
                assert!(cache.poll(&mut worker).is_empty(), "{moment}");
                assert_eq!(
                    cache.shown_rating(&raw),
                    Some(&rating(5, "Red")),
                    "{moment}"
                );
                assert_eq!(cache.confirmed_rating(&raw), Some(&rating(2, "Red")));
                assert_eq!(cache.orientation(&raw), Some(3), "{moment}: 6 turned once");
                assert_eq!(cache.pending_writes(), 2, "{moment}: neither is lost");

                worker.shared_capacity = None;
                cache.poll(&mut worker);
                assert_eq!(worker.orientation_writes, [(raw.clone(), 3)], "{moment}");
                worker
                    .events
                    .push_back(stars_written(REREAD + 1, &raw, Ok(()), false));
                assert!(cache.poll(&mut worker).is_empty());
                assert_eq!(cache.confirmed_rating(&raw), Some(&rating(5, "Red")));
                assert_eq!(
                    cache.shown_rating(&raw),
                    Some(&rating(5, "Red")),
                    "{moment}"
                );
            }
        }

        /// The turn's own store: a turn made while the read is under way is not turned back.
        #[test]
        fn a_turn_made_before_the_answer_of_the_read_stays_on_top() {
            let raw = image_path("rawstride-again-turn.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            worker.next_write_id = REREAD + 1;
            worker
                .events
                .push_back(stars_written(100, &raw, Ok(()), true));
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            assert_eq!(cache.turn(std::slice::from_ref(&raw), true), Ok(Vec::new()));
            cache.poll(&mut worker);
            cache.take_orientation_changes();
            worker
                .events
                .push_back(values(REREAD, &raw, 2, 1, THEIR_TIME));
            cache.poll(&mut worker);
            assert_eq!(cache.orientation(&raw), Some(3), "6 turned to the right");
            assert!(cache.take_orientation_changes().is_empty());
        }

        /// The read and the answer of a key sent after it, in one poll: told in the order they
        /// came, so that what follows them does not cover the key.
        #[test]
        fn the_read_and_a_later_keys_answer_in_one_poll_are_told_in_their_order() {
            let raw = image_path("rawstride-again-order.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            worker.next_write_id = REREAD + 1;
            worker
                .events
                .push_back(stars_written(100, &raw, Ok(()), true));
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            cache.set_rating(&raw, RatingKey::Stars(5)).unwrap();
            cache.poll(&mut worker);
            cache.take_written();

            // The answer of another write before the read, which is not the cache's.
            worker
                .events
                .push_back(stars_written(REREAD - 1, &raw, Ok(()), false));
            worker.events.push_back(their_values(REREAD, &raw));
            worker
                .events
                .push_back(stars_written(REREAD + 1, &raw, Ok(()), false));
            assert!(cache.poll(&mut worker).is_empty());
            assert_eq!(cache.shown_rating(&raw), Some(&rating(5, "Red")));
            let values: Vec<_> = cache
                .take_written()
                .into_iter()
                .map(|answer| answer.value)
                .collect();
            let key = WrittenValue::Rating(RatingChange::of_stars(Some(5)));
            assert_eq!(
                values,
                [
                    None,
                    Some(read_again(rating(2, "Red"), Some(Some(8)), false)),
                    Some(key)
                ]
            );
        }

        /// Two collisions after each other: a read that waits serves both, one that is sent does
        /// not have the second in it, so another follows.
        #[test]
        fn a_second_collision_is_followed_by_a_read_that_has_seen_it() {
            let raw = image_path("rawstride-again-twice.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            // The queue is full: both writes are answered before the read is sent.
            for (id, result) in [(100, Ok(())), (101, Err(WriteError::ChangedMeanwhile))] {
                worker
                    .events
                    .push_back(stars_written(id, &raw, result, true));
                cache.poll(&mut worker);
                assert!(cache.is_pending(&raw));
            }
            worker.read_attempts.clear();
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            assert_eq!(worker.read_attempts, [vec![raw.clone()]]);
            assert!(!cache.is_pending(&raw), "sent");

            // The third is answered while the read is under way.
            worker
                .events
                .push_back(stars_written(102, &raw, Ok(()), true));
            worker.read_responses.push_back(Ok(REREAD + 2));
            cache.poll(&mut worker);
            assert_eq!(worker.read_attempts.len(), 2);
            cache.take_written();
            worker.events.push_back(their_values(REREAD, &raw));
            cache.poll(&mut worker);
            assert_eq!(shown(&cache, &raw), new_values());
            assert_eq!(
                cache.take_written()[0].value,
                Some(read_again(rating(2, "Red"), Some(Some(8)), true)),
                "one of the two was refused"
            );
            assert!(cache.capture_rereads_pending(), "the second read");
            worker
                .events
                .push_back(values(REREAD + 2, &raw, 1, 3, CAPTURE_TIME));
            cache.poll(&mut worker);
            assert_eq!(
                shown(&cache, &raw),
                (Some(rating(1, "Red")), Some(3), Some(CAPTURE_TIME.into()))
            );
            assert!(!cache.capture_rereads_pending());
            assert_eq!(worker.read_attempts.len(), 2);
        }

        /// A read that failed changes nothing, however it failed; only a capture-time write's own
        /// read clears the capture time, also when it shares its place with a star key's.
        #[test]
        fn a_failed_read_changes_nothing_but_the_time_a_capture_write_asked_for() {
            let raw = image_path("rawstride-again-failed.ARW");
            for (keys, times) in [(true, false), (false, true), (true, true)] {
                for failure in ["answer", "refused", "disconnected", "never sent"] {
                    let what = format!("{keys}, {times}, {failure}");
                    let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                    if keys {
                        let refused = Err(WriteError::ChangedMeanwhile);
                        worker
                            .events
                            .push_back(stars_written(100, &raw, refused, true));
                    }
                    if times {
                        let rows = vec![(raw.clone(), capture_change())];
                        assert!(cache.start_capture_batch(rows, &mut worker));
                        queue_capture_answer(&mut worker, 0, Err(WriteError::Locked));
                    }
                    if failure == "refused" {
                        worker.read_responses.push_back(Err(SubmitError::Stopped));
                    } else if failure != "never sent" {
                        worker.read_responses.push_back(Ok(REREAD));
                    }
                    cache.poll(&mut worker);
                    assert_eq!(worker.read_attempts.len(), 1, "{what}");
                    let writes = cache.take_written().len();
                    assert_eq!(writes, usize::from(keys) + usize::from(times));
                    let mut failures = Vec::new();
                    if failure == "answer" {
                        worker.events.push_back(failed_read(REREAD));
                        failures = cache.poll(&mut worker);
                    } else if failure != "refused" {
                        cache.drain(|| Err(TryRecvError::Disconnected), &mut failures);
                    }
                    assert!(failures.is_empty(), "nothing is said: {failures:?}");
                    let (stars, turn, time) = first_values();
                    let time = time.filter(|_| !times);
                    assert_eq!(shown(&cache, &raw), (stars, turn, time), "{what}");
                    let cleared = if times {
                        vec![(raw.clone(), None)]
                    } else {
                        vec![]
                    };
                    assert_eq!(cache.take_capture_reads(), cleared, "{what}");
                    assert!(cache.take_written().is_empty(), "{what}");
                    assert!(!cache.capture_rereads_pending(), "{what}");
                    assert!(!cache.is_pending(&raw), "{what}");
                }
            }
        }

        /// The sidecar was removed: the image has no stars, and a RAW's own turn holds.
        #[test]
        fn an_image_without_a_sidecar_when_read_again_has_no_values() {
            let raw = image_path("rawstride-again-gone.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            let removed = Err(WriteError::RemovedMeanwhile);
            worker
                .events
                .push_back(stars_written(100, &raw, removed, true));
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            cache.take_written();
            worker.events.push_back(no_values(REREAD));
            cache.poll(&mut worker);
            assert_eq!(shown(&cache, &raw), (None, None, None));
            assert_eq!(cache.take_orientation_changes(), [(raw.clone(), None)]);
            assert_eq!(cache.take_capture_reads(), [(raw.clone(), None)]);
            assert_eq!(
                cache.take_written()[0].value,
                Some(read_again(Rating::default(), Some(None), true))
            );
        }

        /// Point 7: the turn of a file that keeps it in itself is not in the answer, so it stays.
        #[test]
        fn the_turn_of_a_jpeg_a_tiff_and_a_dng_stays() {
            for name in ["again.jpg", "again.tif", "again.dng"] {
                let file = image_path(&format!("rawstride-{name}"));
                let (mut cache, mut worker) = loaded(std::slice::from_ref(&file));
                let doubt = Err(in_doubt(OriginalState::Replaced));
                worker
                    .events
                    .push_back(stars_written(100, &file, doubt, false));
                worker.read_responses.push_back(Ok(REREAD));
                cache.poll(&mut worker);
                cache.take_written();
                let mut answer = their_values(REREAD, &file);
                if let WorkerEvent::RatingsRead { orientations, .. } = &mut answer {
                    orientations.clear();
                }
                worker.events.push_back(answer);
                cache.poll(&mut worker);
                assert_eq!(
                    shown(&cache, &file),
                    (Some(rating(2, "Red")), Some(6), Some(THEIR_TIME.into())),
                    "{name}"
                );
                assert!(cache.take_orientation_changes().is_empty(), "{name}");
                assert_eq!(
                    cache.take_written()[0].value,
                    Some(read_again(rating(2, "Red"), None, true)),
                    "{name}"
                );
            }
        }

        /// An image that has left gets no rating and no turn, and one that was deleted is not read
        /// at all.
        #[test]
        fn an_image_that_has_left_is_not_taken_up_again() {
            let raw = image_path("rawstride-again-left.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            worker
                .events
                .push_back(stars_written(100, &raw, Ok(()), true));
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            cache.prune(|_| false);
            cache.take_orientation_changes();
            worker.events.push_back(their_values(REREAD, &raw));
            assert!(cache.poll(&mut worker).is_empty());
            assert!(!cache.keeps_rating(&raw));
            assert!(!cache.orientations.contains(&raw));
            assert!(cache.take_orientation_changes().is_empty());
            assert_eq!(cache.xmp_capture_time(&raw), Some(THEIR_TIME), "as today");

            for sent in [false, true] {
                let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                worker
                    .events
                    .push_back(stars_written(100, &raw, Ok(()), true));
                worker.read_responses.extend(sent.then_some(Ok(REREAD)));
                cache.poll(&mut worker);
                assert_eq!(cache.is_pending(&raw), !sent);
                cache.forget_deleted(std::slice::from_ref(&raw));
                assert!(!cache.is_pending(&raw));
                assert!(!cache.capture_rereads_pending());
                cache.take_written();
                worker.read_attempts.clear();
                worker.events.push_back(their_values(REREAD, &raw));
                cache.poll(&mut worker);
                assert!(worker.read_attempts.is_empty());
                assert_eq!(shown(&cache, &raw), (None, None, None));
                assert!(cache.take_written().is_empty());
            }
        }

        /// A folder read under way with the same image is older than the reread, whose values stay.
        #[test]
        fn a_folder_read_under_way_does_not_bring_the_old_values_back() {
            let raw = image_path("rawstride-again-folder.ARW");
            let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
            worker.read_responses.push_back(Ok(90));
            cache.begin_reload(vec![raw.clone()], &mut worker).unwrap();
            worker
                .events
                .push_back(values(90, &raw, 4, 6, CAPTURE_TIME));
            worker
                .events
                .push_back(stars_written(100, &raw, Ok(()), true));
            worker.read_responses.push_back(Ok(REREAD));
            cache.poll(&mut worker);
            worker.events.push_back(their_values(REREAD, &raw));
            cache.poll(&mut worker);
            assert_eq!(shown(&cache, &raw), new_values());
            assert!(cache.ratings_ready());
        }

        /// Each image of a batch that met another program is read once, in the order of the
        /// answers, however few the queue takes at a time.
        #[test]
        fn many_images_with_a_collision_are_each_read_once() {
            let files: Vec<_> = (0..40)
                .map(|number| image_path(&format!("rawstride-again-many-{number}.ARW")))
                .collect();
            let (mut cache, mut worker) = loaded(&files);
            for (id, path) in (100..).zip(&files) {
                worker
                    .events
                    .push_back(stars_written(id, path, Ok(()), true));
            }
            let mut read = Vec::new();
            for id in (200..).step_by(10).take(files.len()) {
                // Three places, then a full queue.
                worker.read_responses.clear();
                worker.read_responses.extend((id..id + 3).map(Ok));
                worker.read_attempts.clear();
                cache.poll(&mut worker);
                let sent: Vec<_> = worker.read_attempts.iter().take(3).cloned().collect();
                for (id, images) in (id..).zip(&sent) {
                    assert!(!cache.is_pending(&images[0]));
                    worker.events.push_back(their_values(id, &images[0]));
                }
                read.extend(sent.into_iter().flatten());
                let waits = files.get(read.len());
                assert_eq!(
                    waits.is_some(),
                    cache.pending_capture_rereads.front().is_some()
                );
                assert!(waits.is_none_or(|path| cache.is_pending(path)));
            }
            assert_eq!(read, files);
            assert!(!cache.capture_rereads_pending());
            for path in &files {
                assert_eq!(shown(&cache, path), new_values());
            }
        }

        /// A capture time that is as it was is not given to the sort and the filter again; the read
        /// a capture-time write asked for is always completed.
        #[test]
        fn an_unchanged_capture_time_is_told_only_to_a_capture_time_write() {
            let raw = image_path("rawstride-again-same-time.ARW");
            for times in [false, true] {
                let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                if times {
                    let rows = vec![(raw.clone(), capture_change())];
                    assert!(cache.start_capture_batch(rows, &mut worker));
                    queue_capture_answer(&mut worker, 0, Err(WriteError::Locked));
                } else {
                    let written = stars_written(100, &raw, Ok(()), true);
                    worker.events.push_back(written);
                }
                worker.read_responses.push_back(Ok(REREAD));
                cache.poll(&mut worker);
                worker
                    .events
                    .push_back(values(REREAD, &raw, 2, 8, CAPTURE_TIME));
                cache.poll(&mut worker);
                let told = cache.take_capture_reads();
                let expected = times.then(|| (raw.clone(), Some(CAPTURE_TIME.to_owned())));
                assert_eq!(told, Vec::from_iter(expected));
                assert_eq!(cache.shown_rating(&raw), Some(&rating(2, "Red")));
            }
        }

        /// Point 4: a reread after an X finds the X itself, which is not what the undo gives back.
        /// One sent before the X was written finds what the X replaces.
        #[test]
        fn a_reread_gives_the_stars_an_x_replaces_but_never_the_x() {
            let raw = image_path("rawstride-again-x.ARW");
            for (reread, expected) in [(REREAD, vec![]), (99, vec![(raw.clone(), Some(2))])] {
                let (mut cache, mut worker) = loaded(std::slice::from_ref(&raw));
                let rows = vec![(raw.clone(), capture_change())];
                assert!(cache.start_capture_batch(rows, &mut worker));
                let x_first = reread == REREAD;
                let press = |cache: &mut MetadataCache| {
                    cache.set_rating(&raw, RatingKey::Reject).unwrap();
                    cache.follow_stars(raw.clone());
                };
                if x_first {
                    press(&mut cache);
                    cache.poll(&mut worker);
                    assert_eq!(worker.write_attempts.len(), 1);
                }
                queue_capture_answer(&mut worker, 0, Err(WriteError::Locked));
                worker.read_responses.push_back(Ok(reread));
                if !x_first {
                    press(&mut cache);
                }
                cache.poll(&mut worker);
                let stars = if x_first { -1 } else { 2 };
                worker
                    .events
                    .push_back(values(reread, &raw, stars, 8, CAPTURE_TIME));
                cache.poll(&mut worker);
                assert_eq!(cache.current_rating(&raw).stars, Some(-1));
                assert_eq!(cache.take_stars_found(), expected);
            }
        }

        /// Point 8: at exit the reads that wait are dropped, and a write that meets another program
        /// during the wait is not followed by one; the writes are still sent and waited for.
        #[test]
        fn at_exit_no_image_is_read_again() {
            let raw = image_path("rawstride-again-exit.ARW");
            let other = image_path("rawstride-again-exit-other.ARW");
            let (mut cache, mut worker) = loaded(&[raw.clone(), other.clone()]);
            worker
                .events
                .push_back(stars_written(100, &raw, Ok(()), true));
            cache.poll(&mut worker);
            assert!(cache.is_pending(&raw), "its reread waits");
            cache.set_rating(&other, RatingKey::Stars(5)).unwrap();
            worker.read_attempts.clear();
            worker.read_responses.extend([Ok(REREAD), Ok(REREAD + 1)]);
            worker.write_result = Some(Ok(()));
            worker.write_kept = Some("kept.xmp".into());

            let now = Instant::now();
            let unsaved = finish_pending_writes(&mut cache, &mut worker, || now, |_| ());

            assert!(unsaved.pending.is_empty(), "{:?}", unsaved.pending);
            assert!(unsaved.failed.is_empty(), "{:?}", unsaved.failed);
            assert_eq!(worker.write_attempts, [other]);
            assert!(worker.read_attempts.is_empty());
            assert!(!cache.capture_rereads_pending());
        }
    }

    /// Every kind of write with the app's own options, through ExifTool and the worker (T731). The safe
    /// write uses Windows file operations.
    #[cfg(windows)]
    pub(crate) mod sidecar_writer {
        use rawstride::{EditorForm, Settings, load_settings};
        use rawstride_metadata::edit::PositionEdit;
        use rawstride_metadata::template_file::TemplateFile;
        use rawstride_metadata::value::Value;
        use rawstride_metadata::{MetadataWorker, SidecarWriter, WriteNote};

        use super::*;

        const START: &str = "<x:xmpmeta xmlns:x='adobe:ns:meta/'>\
            <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\
            <rdf:Description rdf:about='' \
            xmlns:Iptc4xmpExt='http://iptc.org/std/Iptc4xmpExt/2008-02-29/' \
            xmlns:exif='http://ns.adobe.com/exif/1.0/' xmlns:z='http://example.com/z/'>";
        const END: &str = "</rdf:Description></rdf:RDF></x:xmpmeta>";
        /// Another program's property, written as ExifTool would not write it.
        const THEIRS: &str = "<z:Own   z:a = '1' >\n<!-- theirs --></z:Own>";
        const CREATED: &str = EditorForm::LOCATION_CREATED;
        const VENUE: &str = "<z:Venue>Hall</z:Venue>";
        const CITY: &str = "Iptc4xmpExt:City";
        const HEADLINE: &str = "photoshop:Headline";

        /// A JPEG as short as ExifTool takes.
        const JPEG: &[u8] = b"\xff\xd8\xff\xfe\x00\x04ab\xff\xda\x00\x02\x00\xff\xd9";
        const RAW: &[u8] = b"not really a raw file";

        fn sidecar() -> String {
            format!(
                "{START}<{CREATED}><rdf:Bag><rdf:li rdf:parseType='Resource'>\
                 <{CITY}>Lund</{CITY}>{VENUE}</rdf:li></rdf:Bag></{CREATED}>{THEIRS}\
                 <exif:DateTimeOriginal>2026-05-01T10:00:00</exif:DateTimeOriginal>{END}"
            )
        }

        /// A folder with a RAW, its sidecar and a JPEG. Declared before the worker, so that the worker
        /// is dropped first.
        struct Files {
            _folder: JournalFolder,
            raw: PathBuf,
            jpeg: PathBuf,
        }

        impl Files {
            fn new(folder: JournalFolder) -> Self {
                let path = |name| folder.0.join(name);
                let (raw, jpeg) = (path("A001.ARW"), path("A002.jpg"));
                std::fs::write(&jpeg, JPEG).unwrap();
                let files = Self {
                    _folder: folder,
                    raw,
                    jpeg,
                };
                files.reset();
                files
            }

            fn reset(&self) {
                std::fs::write(&self.raw, RAW).unwrap();
                std::fs::write(self.raw.with_extension("xmp"), sidecar()).unwrap();
            }

            fn sidecar(&self) -> String {
                std::fs::read_to_string(self.raw.with_extension("xmp")).unwrap()
            }
        }

        fn start(settings: &Settings) -> (Files, MetadataWorker) {
            let folder = JournalFolder::new();
            let setup = WriteSetup {
                options: settings.edit_options(),
                ..test_setup(&folder)
            };
            let files = Files::new(folder);
            let worker = MetadataWorker::start(Some(setup))
                .expect("ExifTool is required for this test (docs/TESTING.md §4.5)");
            (files, worker)
        }

        /// The answer to the one request that was sent.
        fn answer(worker: &MetadataWorker, what: &str) -> WorkerEvent {
            let deadline = Instant::now() + Duration::from_secs(120);
            loop {
                match worker.try_recv() {
                    Ok(event) => return event,
                    Err(error) => assert!(
                        error == TryRecvError::Empty && Instant::now() < deadline,
                        "no answer to {what}: {error}"
                    ),
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        }

        /// The note of the one write that was sent, which was made.
        fn note(worker: &MetadataWorker, what: &str) -> WriteNote {
            let (is_written, note) = match answer(worker, what) {
                WorkerEvent::RatingWritten { result, note, .. }
                | WorkerEvent::OrientationWritten { result, note, .. } => {
                    result.unwrap_or_else(|error| panic!("{what}: {error:?}"));
                    (true, note)
                }
                WorkerEvent::CaptureTimeWritten { result, note, .. } => (
                    matches!(result, Ok(CaptureTimeReport::Written { .. })),
                    note,
                ),
                WorkerEvent::EditsWritten { result, note, .. } => (
                    matches!(result, Ok(report) if matches!(report.report, WriteReport::Written { .. })),
                    note,
                ),
                event => panic!("{what}: {event:?}"),
            };
            assert!(is_written, "{what}");
            note.unwrap_or_else(|| panic!("{what}: no note"))
        }

        /// A changed text in the place, as the metadata window sends it.
        fn changed_place(worker: &mut MetadataWorker, raw: &Path) -> Vec<Edit> {
            worker.read_metadata(raw.to_path_buf()).unwrap();
            let WorkerEvent::MetadataRead { result, .. } = answer(worker, "the read") else {
                panic!("not the read's answer");
            };
            let mut form = EditorForm::from_read(&result.unwrap());
            *form.location_text_mut(CREATED, 0, CITY).unwrap() = "Oslo".into();
            form.edits().unwrap()
        }

        fn headline() -> Value {
            Value::Text("News".into())
        }

        fn change_of_both() -> RatingChange {
            RatingChange {
                stars: Some(Some(4)),
                label: Some(Some("Green".into())),
            }
        }

        fn template() -> TemplateFile {
            TemplateFile::new(vec![(HEADLINE.into(), headline())], Vec::new())
        }

        /// The new values as ExifTool reads them.
        fn values(
            tool: &mut rawstride_metadata::ExifTool,
            file: &Path,
            tags: &[&str],
        ) -> Vec<String> {
            let mut args: Vec<String> = vec!["-s3".into(), "-n".into()];
            args.extend(tags.iter().map(|tag| format!("-{tag}")));
            args.push(file.to_string_lossy().into_owned());
            let answer = tool.execute(&args).unwrap();
            answer.lines().map(|line| line.trim().to_owned()).collect()
        }

        type Send = fn(&mut MetadataWorker, &Path);

        #[test]
        fn rawstride_makes_every_kind_of_write_and_keeps_what_it_does_not_know() {
            let writes: [(&str, Send, &[&str], &[&str]); 6] = [
                (
                    "rating and label",
                    |worker, raw| {
                        worker.write_rating(raw.into(), change_of_both()).unwrap();
                    },
                    &["XMP-xmp:Rating", "XMP-xmp:Label"],
                    &["4", "Green"],
                ),
                (
                    "rotation",
                    |worker, raw| {
                        worker.write_orientation(raw.into(), 6).unwrap();
                    },
                    &["XMP-tiff:Orientation"],
                    &["6"],
                ),
                (
                    "capture time",
                    |worker, raw| {
                        let change = CaptureTimeChange {
                            expected: "2026:05:01 10:00:00".into(),
                            shift_seconds: 3600,
                            zone_minutes: None,
                        };
                        worker.write_capture_time(raw.into(), change).unwrap();
                    },
                    &["XMP-exif:DateTimeOriginal"],
                    &["2026:05:01 11:00:00"],
                ),
                (
                    "a place's text",
                    |worker, raw| {
                        let edits = changed_place(worker, raw);
                        worker.write_edits(raw.into(), edits).unwrap();
                    },
                    &["XMP-iptcExt:LocationCreatedCity"],
                    &["Oslo"],
                ),
                (
                    "position",
                    |worker, raw| {
                        let position = PositionEdit {
                            latitude: "59.5".into(),
                            longitude: "18.25".into(),
                            altitude: None,
                        };
                        let edit = Edit::Position {
                            position: Some(position),
                            keep_other: false,
                        };
                        worker.write_edits(raw.into(), vec![edit]).unwrap();
                    },
                    &[
                        "XMP-exif:GPSLatitude",
                        "XMP-exif:GPSLongitude",
                        "XMP-iptcExt:LocationCreatedCity",
                    ],
                    &["59.5", "18.25", "Lund"],
                ),
                (
                    "template",
                    |worker, raw| {
                        worker.apply_template(raw.into(), template()).unwrap();
                    },
                    &["XMP-photoshop:Headline"],
                    &["News"],
                ),
            ];
            let mut tool = rawstride_metadata::ExifTool::start()
                .expect("ExifTool is required for this test (docs/TESTING.md §4.5)");
            let (files, mut worker) = start(&Settings::default());
            for (what, send, tags, expected) in writes {
                files.reset();
                send(&mut worker, &files.raw);
                let note = note(&worker, what);
                assert_eq!(
                    note.writer,
                    Some(SidecarWriter::RawStride),
                    "{what}: {note:?}"
                );
                assert_eq!(note.refusal, None, "{what}");
                let now = files.sidecar();
                assert!(now.contains(THEIRS), "{what}: {now}");
                let (_, places) = now.split_once("<rdf:li").unwrap();
                let (place, rest) = places.split_once("</rdf:li>").unwrap();
                assert!(
                    place.contains(VENUE) && !rest.contains("<rdf:li"),
                    "{what}: {now}"
                );
                assert_eq!(std::fs::read(&files.raw).unwrap(), RAW, "{what}");
                let sidecar = files.raw.with_extension("xmp");
                assert_eq!(values(&mut tool, &sidecar, tags), expected, "{what}: {now}");
            }
        }

        /// `sidecar_writer = exiftool` gives the write to ExifTool, which writes the file in its own form.
        #[test]
        fn exiftool_writes_when_the_settings_file_says_so() {
            let folder = JournalFolder::new();
            std::fs::create_dir_all(&folder.0).unwrap();
            let path = folder.0.join("settings.txt");
            std::fs::write(&path, "sidecar_writer = ExifTool\n").unwrap();
            let (settings, problems) = load_settings(&path);
            assert!(problems.is_empty(), "{problems:?}");
            let (files, mut worker) = start(&settings);
            worker
                .write_rating(files.raw.clone(), change_of_both())
                .unwrap();
            let note = note(&worker, "the rating");
            assert_eq!(
                (note.writer, note.refusal),
                (Some(SidecarWriter::ExifTool), None)
            );
            assert!(!files.sidecar().contains(THEIRS));
        }

        #[test]
        fn a_jpeg_is_still_written_by_exiftool() {
            let (files, mut worker) = start(&Settings::default());
            worker
                .apply_template(files.jpeg.clone(), template())
                .unwrap();
            let note = note(&worker, "the JPEG");
            assert_eq!(
                (note.writer, note.refusal),
                (Some(SidecarWriter::ExifTool), None)
            );
            assert!(!files.jpeg.with_extension("xmp").exists());
        }
    }
}
