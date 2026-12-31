//! A background thread that owns a metadata backend and runs metadata requests.
//!
//! [`MetadataWorker::start_with_backend`] supplies the [`BackendFactory`] for the worker's own
//! instance and the write pool's instances (ADR 0032 Q-E2). The ExifTool constructors select an
//! [`ExifToolFactory`].
//!
//! Several write processes (ADR 0007 §9.6 point 2, Q18; T266): [`WriteSetup::write_processes`]
//! is the number of ExifTool processes that write (1..=4). With 1 the worker thread runs every
//! request itself, one at a time and in order, except for a metadata read during a folder's read
//! (below). With more, and a setup, the worker thread starts a [`WritePool`] of that many processes
//! at its first write and gives it the rating, orientation, capture time, edit and template writes,
//! each its own safe-write transaction, keyed by its image ([`write_key`]); it keeps its own process for everything else. Writes of different images may
//! then answer in another order than they were asked; writes of one image keep their order, and a
//! request that is not a write starts only when every earlier write has answered and its event
//! has been sent.
//!
//! A folder's read ([`MetadataWorker::read_ratings`]) opens many files, so it is done in chunks of
//! 10 images and answered once, when all are read (T712). Between two chunks the worker takes what
//! has come into its queue, at most as many commands as the queue holds, and keeps it in order. One
//! [`MetadataWorker::read_metadata`] then runs at once, if only reads were sent between the
//! folder's read and it. Everything else runs after the folder's read, in order; nothing goes
//! before a write, a move, a delete or new options sent earlier.
//!
//! When the worker is dropped, a folder's read ends after the chunk being read, without an answer,
//! and no request that has not started is run, with one write process or several.
//!
//! A rating is written through the write plan and the safe write (ADR 0007 §9, §15; T91):
//! [`ExifTool::write_rating_safely`](crate::ExifTool::write_rating_safely) with the [`WriteSetup`]
//! given at the start. Without a setup (the program could not open its write journal), every
//! rating write fails with [`WriteError::NoJournal`] and nothing is written; reading ratings works
//! either way.
//!
//! The ExifTool version (ADR 0007 §11, D9; T94): the worker thread starts ExifTool at once and
//! asks [`ExifTool::version`](crate::ExifTool::version) each time it starts a process. The first
//! result is kept for [`MetadataWorker::exiftool_version`]. While the running process is older than
//! [`MIN_EXIFTOOL_VERSION`] or its version could not be read, every rating write fails with
//! [`WriteError::ExifToolTooOld`] and nothing is written; reading ratings works as before.
//!
//! All metadata, edits and options (ADR 0007 I10e; T98):
//! - [`MetadataWorker::read_metadata`] reads and reconciles all metadata of one image
//!   ([`ExifTool::read_metadata`](crate::ExifTool::read_metadata)) and answers with
//!   [`Event::MetadataRead`].
//! - [`MetadataWorker::read_filter_values`] reads the reconciled filter values for many images.
//! - [`MetadataWorker::read_positions`] reads positions in chunks, with progress and cancellation.
//! - [`MetadataWorker::read_times_and_positions`] reads capture times with fraction and zone, and
//!   positions, in the same way (ADR 0028 L7).
//! - [`MetadataWorker::read_focus_point`] reads the camera's focus point (ADR 0027 W9a).
//! - [`MetadataWorker::read_editor_crop`] reads the editor's crop without ExifTool (ADR 0027 W10).
//! - [`MetadataWorker::read_camera_data`] reads the grouped tags of one image file (ADR 0023 A1).
//! - [`MetadataWorker::write_edits`] writes the editor's edits through
//!   [`ExifTool::write_edits_safely`](crate::ExifTool::write_edits_safely) and answers with
//!   [`Event::EditsWritten`]. It fails as a rating write does: [`WriteError::NoJournal`] without a
//!   setup, [`WriteError::ExifToolTooOld`] with a too old ExifTool.
//! - [`MetadataWorker::apply_template`] applies a [`TemplateFile`] through
//!   [`ExifTool::apply_template_file_safely`](crate::ExifTool::apply_template_file_safely)
//!   (ADR 0017 U13-Q8, U13-Q27; T299) and answers with the same [`Event::EditsWritten`] and
//!   [`EditReport`], so a batch can take both kinds. It is a write like the edits: in the same
//!   queue and pool, one image's writes in order, with the current options, and it fails as an
//!   edit write does.
//! - [`MetadataWorker::write_orientation`] writes an Exif orientation through
//!   [`ExifTool::write_orientation_safely`](crate::ExifTool::write_orientation_safely) in the same
//!   queue as the ratings (ADR 0024 §2.5) and answers with [`Event::OrientationWritten`]; it fails
//!   as a rating write does.
//! - [`MetadataWorker::write_capture_time`] corrects the capture time through
//!   [`ExifTool::write_capture_time_safely`](crate::ExifTool::write_capture_time_safely) in the
//!   same queue and pool (ADR 0020 C3-Q13), with the current options, and answers with
//!   [`Event::CaptureTimeWritten`]; it fails as a rating write does.
//! - The answers of these writes say whether the write met another program's change of the sidecar
//!   (`met_other`, ADR 0032 Q-E25). [`MetadataWorker::read_rating_again`] then reads the image's
//!   values again.
//! - [`MetadataWorker::set_options`] changes the [`EditOptions`] without an event. The worker
//!   starts with the setup's options (the default without a setup); every request queued after
//!   `set_options` uses the new options for rating writes, capture time writes, edits, template
//!   writes and reads (the `fallback`). They change when its turn in the queue comes, so a request
//!   queued before it uses the old options (with several write processes too: a write takes the
//!   options current when its turn comes).
//!
//! Moving an image with its companion files (ADR 0017 §2.6, step U9b; T170):
//! - [`MetadataWorker::move_image`] finds the image's group with [`relocate::companions`],
//!   releases the view cores' sessions of the image files in it
//!   ([`ImageCheck::release_for_move`], T177: no write follows, so nothing is noted for one) and
//!   moves the group with [`relocate::move_group`]; answered with [`Event::Moved`].
//! - [`MetadataWorker::move_back`] releases every moved file (also with
//!   [`ImageCheck::release_for_move`]) and moves the files back with
//!   [`relocate::move_back`]; answered with [`Event::MovedBack`].
//!
//! Deleting an image with its companion files to the Recycle Bin (ADR 0018 §2.3, step B2; T186):
//! - [`MetadataWorker::prepare_delete`] reads one folder at a time for the confirmation, finds
//!   each image's group and its size with [`recycle::inspect_group`], and answers in request order
//!   with [`Event::DeletePrepared`]. It releases nothing and changes nothing on disk.
//! - [`MetadataWorker::delete_image`] finds the image's group, releases the view cores' sessions
//!   of the image files in it as a move does ([`ImageCheck::release_for_move`]) and sends the
//!   group to the Recycle Bin with [`recycle::delete_group`]; answered with [`Event::Deleted`].
//!
//! Both check the image itself and answer with a structured [`DeleteError`]. On NTFS, successive
//! deletes can reuse one listing read at delete time. A write, move, or new preparation drops it.
//! A folder change or a different modified time also forces a fresh listing. The worker removes
//! recycled files from the listing and updates its time after its own changes. An external
//! addition within the same clock tick can go unseen (ADR 0030 K-Q167).
//!
//! Deleting a whole folder to the Recycle Bin (ADR 0035 §2.10, step FO5; T646):
//! - [`MetadataWorker::delete_folder`] takes the look [`folder_delete::look`] gave the
//!   confirmation, looks again and sends the folder to the Recycle Bin with
//!   [`folder_delete::delete`]; answered with [`Event::FolderDeleted`]. The look itself is not a
//!   request here: a large folder would hold back the writes.
//!
//! A move or a delete sent after a rating write of the same image runs after it, and its event
//! comes after the write's: with one write process because nothing goes before a write, with
//! several because a request that is not a write waits for every earlier write's event. Moves and
//! deletes do not use ExifTool; without a [`WriteSetup`] (no `checks` to release the sessions) the moves
//! and `delete_image` fail with [`NO_JOURNAL`] and nothing is moved or deleted. `prepare_delete`
//! and `delete_folder` work without a setup; `delete_folder` releases nothing, its caller does.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError, TrySendError};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, SystemTime};

use crate::backend::{BackendFactory, ExifToolFactory, MetadataBackend};
use crate::capture_time::{CaptureTimeChange, CaptureTimeReport};
use crate::edit::{Edit, EditError, EditOptions, EditReport};
use crate::exiftool::{ProcessInterrupt, ToolVersion};
use crate::fileops;
#[cfg(windows)]
use crate::folder::{self, Change, Refusal};
#[cfg(windows)]
use crate::folder_delete::{self, Look, Outcome, Refused};
use crate::journal::Journal;
use crate::read::MetadataRead;
use crate::recycle::{self, DeleteError, DeleteRefusal};
use crate::relocate::{self, FolderListing, Moved};
use crate::safe_write::{ImageCheck, WriteReport};
use crate::sidecar_write::WriteNote;
use crate::template_file::TemplateFile;
use crate::write_pool::{
    JobAnswer, Running, Ticket, VersionResult, WritePool, start_backend, write_key,
};
use crate::{
    CameraData, CatalogValues, EditorCrop, FilterValues, FocusPoint, FolderValues, Position,
    Rating, RatingChange, Result, TimeAndPosition, WriteError,
};

const REQUEST_CAPACITY: usize = 8;

/// The images in one chunk of a read with progress.
const READ_CHUNK: usize = 50;

/// The images in one chunk of a folder's read. A metadata read waits for at most the chunk being
/// read, so this is smaller than [`READ_CHUNK`] (T712).
const FOLDER_READ_CHUNK: usize = 10;

type CatalogRead = (PathBuf, std::result::Result<CatalogValues, String>);

/// The most write processes of a worker (ADR 0007 §9.6 point 2).
const MAX_WRITE_PROCESSES: usize = 4;

/// How long the worker waits for a pool answer before it looks at the request queue again, while
/// writes are outstanding (T266).
const ANSWER_POLL: Duration = Duration::from_millis(5);

/// The text of [`WriteError::NoJournal`]: a write when the worker has no [`WriteSetup`].
pub const NO_JOURNAL: &str = "the write journal could not be opened";

/// The text of [`WriteError::ExifToolTooOld`]: a write while the running ExifTool is older than
/// [`MIN_EXIFTOOL_VERSION`](crate::MIN_EXIFTOOL_VERSION) or its version could not be read (D9).
pub const EXIFTOOL_TOO_OLD: &str = "ExifTool is older than 13.64";

/// What a rating write needs (T91): the app's write journal, its image checks and the edit
/// options. `options` are the options the worker starts with; [`MetadataWorker::set_options`]
/// changes them later (T98).
pub struct WriteSetup {
    pub journal: Journal,
    /// Shared by the write processes' threads when there are several (T266).
    pub checks: Arc<dyn ImageCheck + Send + Sync>,
    pub options: EditOptions,
    /// The number of ExifTool processes that write (ADR 0007 §9.6 point 2, Q18; T266), clamped
    /// to 1..=4 when the worker starts (0 counts as 1). With 1 the worker writes with its own
    /// process, one request at a time, as before; with more it gives its writes to a
    /// [`WritePool`] of that many processes.
    pub write_processes: usize,
}

impl fmt::Debug for WriteSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WriteSetup")
            .field("journal", &self.journal)
            .field("options", &self.options)
            .field("write_processes", &self.write_processes)
            .finish_non_exhaustive()
    }
}

pub type RequestId = u64;

/// One image's position, its primary XMP GPS tag presence and its usable camera position (T594),
/// or the read error.
pub type PositionRead = (
    PathBuf,
    std::result::Result<(Option<Position>, bool, Option<Position>), String>,
);

/// One image's capture time and position (ADR 0028 L7), or the read error.
pub type TimeAndPositionRead = (PathBuf, std::result::Result<TimeAndPosition, String>);

/// Shared cancellation flag for a queued position read, or time and position read.
#[derive(Clone, Debug, Default)]
pub struct PositionsCancel {
    cancelled: Arc<AtomicBool>,
    /// Orders cancellation and publication of a chunk. Held only for a nonblocking send.
    publishing: Arc<Mutex<()>>,
}

impl PositionsCancel {
    pub fn cancel(&self) {
        let _publishing = self
            .publishing
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        self.cancelled.store(true, Ordering::Release);
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }
}

/// One image's group for a delete (T186): its files as [`relocate::companions`] gives them, the
/// image first, with its size, resolved volume root and bin capacity from [`recycle::inspect_group`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteGroup {
    pub files: Vec<PathBuf>,
    pub bytes: u64,
    pub drive: PathBuf,
    pub capacity: u64,
}

/// The answer for one image of [`MetadataWorker::prepare_delete`] (T186): the image as sent, and
/// its group or why it cannot be deleted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreparedDelete {
    pub image: PathBuf,
    pub result: std::result::Result<DeleteGroup, DeleteError>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SubmitError {
    QueueFull,
    Stopped,
}

/// A folder operation owned by the worker queue (ADR 0035 FO4a).
#[cfg(windows)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderAction {
    Rename(String),
    MoveTo(PathBuf),
}

/// Which part of the original path to restore when undoing a folder change.
#[cfg(windows)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderChangeKind {
    Rename,
    Move,
}

#[derive(Debug)]
pub enum Event {
    /// One entry per image sent, in order, with each image's error as text.
    FilterValuesRead {
        id: RequestId,
        values: Vec<(PathBuf, std::result::Result<FilterValues, String>)>,
    },
    /// One chunk in input order, with cumulative progress.
    PositionsRead {
        id: RequestId,
        results: Vec<PositionRead>,
        done: usize,
        total: usize,
    },
    PositionsFinished {
        id: RequestId,
        cancelled: bool,
    },
    /// One chunk of [`MetadataWorker::read_times_and_positions`] in input order, with cumulative
    /// progress.
    TimesAndPositionsRead {
        id: RequestId,
        results: Vec<TimeAndPositionRead>,
        done: usize,
        total: usize,
    },
    TimesAndPositionsFinished {
        id: RequestId,
        cancelled: bool,
    },
    /// A batch error, or one entry per image in input order with each image's error as text.
    CatalogValuesRead {
        id: RequestId,
        values: std::result::Result<Vec<CatalogRead>, String>,
    },
    RatingsRead {
        id: RequestId,
        result: std::result::Result<HashMap<PathBuf, Rating>, String>,
        /// The `XMP-tiff:Orientation` (1–8) of the images that have one, read in the same call
        /// (ADR 0024 §2.4); empty when the read failed.
        orientations: HashMap<PathBuf, u16>,
        /// Local XMP capture times read in the same call (ADR 0020 C2); empty when the read failed.
        capture_times: HashMap<PathBuf, String>,
        /// XMP preserved file names read in the same call (ADR 0029 §2.3.2, T418);
        /// empty when the read failed.
        preserved_names: HashMap<PathBuf, String>,
    },
    /// The answer to [`MetadataWorker::write_rating`], with `path` and `change` as they were sent.
    RatingWritten {
        id: RequestId,
        path: PathBuf,
        change: RatingChange,
        /// The kind of failure is kept, so the program can show its own text (T49).
        result: std::result::Result<(), WriteError>,
        /// Another program's version of the sidecar, kept beside it by a write that succeeded
        /// ([`WriteReport::WrittenAndKept`]).
        kept: Option<PathBuf>,
        /// The write met another program's change of the sidecar, so other values than those
        /// written may be new in it: it started over, whatever came of it then, a version was kept,
        /// or it was refused because the sidecar was changed or removed. False for a write that
        /// never reached the backend.
        met_other: bool,
        /// How the file was written and what became of what RawStride does not know in it; what the
        /// user is to be told of that is [`WriteNote::to_tell`]. `None` when the write failed.
        note: Option<WriteNote>,
    },
    /// The answer to [`MetadataWorker::write_orientation`] (ADR 0024 §2.5, T233), with `path` and
    /// `orientation` as they were sent. `Ok` also when the value was already in the file.
    OrientationWritten {
        id: RequestId,
        path: PathBuf,
        orientation: u16,
        result: std::result::Result<(), WriteError>,
        /// As [`Event::RatingWritten`]'s.
        kept: Option<PathBuf>,
        /// As [`Event::RatingWritten`]'s.
        met_other: bool,
        /// As [`Event::RatingWritten`]'s.
        note: Option<WriteNote>,
    },
    /// The answer to [`MetadataWorker::write_capture_time`] (ADR 0020 C3-Q13, T382), with `path`
    /// and `change` as they were sent. `Ok` also when nothing was written; the report says why.
    CaptureTimeWritten {
        id: RequestId,
        path: PathBuf,
        change: CaptureTimeChange,
        result: std::result::Result<CaptureTimeReport, WriteError>,
        /// As [`Event::RatingWritten`]'s.
        met_other: bool,
        /// As [`Event::RatingWritten`]'s.
        note: Option<WriteNote>,
    },
    /// The answer to [`MetadataWorker::read_metadata`] (T98).
    MetadataRead {
        id: RequestId,
        path: PathBuf,
        result: std::result::Result<MetadataRead, String>,
    },
    /// The answer to [`MetadataWorker::read_focus_point`] (ADR 0027 W9, T365): the point, `None`
    /// when the file has none, or the error as text.
    FocusPointRead {
        id: RequestId,
        path: PathBuf,
        result: std::result::Result<Option<FocusPoint>, String>,
    },
    /// The answer to [`MetadataWorker::read_editor_crop`], including when ExifTool is unavailable.
    EditorCropRead {
        id: RequestId,
        path: PathBuf,
        result: std::result::Result<Option<EditorCrop>, String>,
    },
    /// The answer to [`MetadataWorker::read_camera_data`] (ADR 0023 A1, T369): every tag of the
    /// file, or the error as text.
    CameraDataRead {
        id: RequestId,
        path: PathBuf,
        result: std::result::Result<CameraData, String>,
    },
    /// The answer to [`MetadataWorker::write_edits`] (T98).
    EditsWritten {
        id: RequestId,
        path: PathBuf,
        result: std::result::Result<EditReport, WriteError>,
        /// As [`Event::RatingWritten`]'s.
        met_other: bool,
        /// As [`Event::RatingWritten`]'s.
        note: Option<WriteNote>,
    },
    /// The answer to [`MetadataWorker::move_image`] (T170): the moves in order, or the error as
    /// text (the folder read's error with the image's name, or [`relocate::MoveError`]'s text).
    Moved {
        id: RequestId,
        image: PathBuf,
        result: std::result::Result<Vec<Moved>, String>,
    },
    /// The answer to [`MetadataWorker::move_back`] (T170), with `moved` as it was sent.
    MovedBack {
        id: RequestId,
        moved: Vec<Moved>,
        result: std::result::Result<(), String>,
    },
    /// The sent source and action, with the destination in the shell's spelling or a refusal.
    #[cfg(windows)]
    FolderChanged {
        id: RequestId,
        from: PathBuf,
        action: FolderAction,
        result: std::result::Result<PathBuf, Refusal>,
    },
    /// The undo starts at `from` (the sent new path). Its destination may differ from
    /// `original` (the sent old path) after a later rename.
    #[cfg(windows)]
    FolderChangeUndone {
        id: RequestId,
        original: PathBuf,
        from: PathBuf,
        kind: FolderChangeKind,
        result: std::result::Result<PathBuf, Refusal>,
    },
    /// The answer to [`MetadataWorker::delete_folder`] (T646), with `folder` as it was sent: what
    /// happened, or the check that refused it with nothing deleted.
    #[cfg(windows)]
    FolderDeleted {
        id: RequestId,
        folder: PathBuf,
        result: std::result::Result<Outcome, Refused>,
    },
    /// The answer to [`MetadataWorker::prepare_delete`] (T186): one entry per image, in the order
    /// sent.
    DeletePrepared {
        id: RequestId,
        images: Vec<PreparedDelete>,
    },
    /// The answer to [`MetadataWorker::delete_image`] (T186), with `image` as it was sent: the
    /// files that went to the Recycle Bin, or the error.
    Deleted {
        id: RequestId,
        image: PathBuf,
        result: std::result::Result<Vec<PathBuf>, DeleteError>,
    },
}

/// What the worker thread receives: a request with an event, or new options without one (T98).
#[derive(Debug)]
enum Command {
    Run(Request),
    SetOptions(EditOptions),
}

impl Command {
    fn invalidates_delete_listing(&self) -> bool {
        match self {
            Self::SetOptions(_) => false,
            Self::Run(request) => match request {
                Request::Write { .. }
                | Request::WriteOrientation { .. }
                | Request::WriteCaptureTime { .. }
                | Request::WriteEdits { .. }
                | Request::ApplyTemplate { .. }
                | Request::Move { .. }
                | Request::MoveBack { .. }
                | Request::PrepareDelete { .. } => true,
                #[cfg(windows)]
                Request::ChangeFolder { .. }
                | Request::UndoFolderChange { .. }
                | Request::DeleteFolder { .. } => true,
                Request::ReadFilterValues { .. }
                | Request::ReadPositions { .. }
                | Request::ReadTimesAndPositions { .. }
                | Request::ReadCatalogValues { .. }
                | Request::Read { .. }
                | Request::ReadAgain { .. }
                | Request::ReadMetadata { .. }
                | Request::ReadFocusPoint { .. }
                | Request::ReadEditorCrop { .. }
                | Request::ReadCameraData { .. }
                | Request::Delete { .. } => false,
            },
        }
    }

    /// Whether a metadata read sent after this command may run before it, during a folder's read
    /// (T712): only when it changes neither files nor options.
    fn is_read(&self) -> bool {
        match self {
            Self::SetOptions(_) => false,
            Self::Run(request) => match request {
                Request::ReadFilterValues { .. }
                | Request::ReadPositions { .. }
                | Request::ReadTimesAndPositions { .. }
                | Request::ReadCatalogValues { .. }
                | Request::Read { .. }
                | Request::ReadAgain { .. }
                | Request::ReadMetadata { .. }
                | Request::ReadFocusPoint { .. }
                | Request::ReadEditorCrop { .. }
                | Request::ReadCameraData { .. } => true,
                #[cfg(windows)]
                Request::ChangeFolder { .. }
                | Request::UndoFolderChange { .. }
                | Request::DeleteFolder { .. } => false,
                Request::Write { .. }
                | Request::WriteOrientation { .. }
                | Request::WriteCaptureTime { .. }
                | Request::WriteEdits { .. }
                | Request::ApplyTemplate { .. }
                | Request::Move { .. }
                | Request::MoveBack { .. }
                | Request::PrepareDelete { .. }
                | Request::Delete { .. } => false,
            },
        }
    }
}

#[derive(Debug)]
enum Request {
    ReadFilterValues {
        id: RequestId,
        images: Vec<PathBuf>,
    },
    ReadPositions {
        id: RequestId,
        images: Vec<PathBuf>,
        cancel: PositionsCancel,
    },
    ReadTimesAndPositions {
        id: RequestId,
        images: Vec<PathBuf>,
        cancel: PositionsCancel,
    },
    ReadCatalogValues {
        id: RequestId,
        images: Vec<PathBuf>,
    },
    Read {
        id: RequestId,
        images: Vec<PathBuf>,
    },
    ReadAgain {
        id: RequestId,
        path: PathBuf,
    },
    Write {
        id: RequestId,
        path: PathBuf,
        change: RatingChange,
    },
    WriteOrientation {
        id: RequestId,
        path: PathBuf,
        orientation: u16,
    },
    WriteCaptureTime {
        id: RequestId,
        path: PathBuf,
        change: CaptureTimeChange,
    },
    ReadMetadata {
        id: RequestId,
        path: PathBuf,
    },
    ReadFocusPoint {
        id: RequestId,
        path: PathBuf,
    },
    ReadEditorCrop {
        id: RequestId,
        path: PathBuf,
    },
    ReadCameraData {
        id: RequestId,
        path: PathBuf,
    },
    WriteEdits {
        id: RequestId,
        path: PathBuf,
        edits: Vec<Edit>,
    },
    ApplyTemplate {
        id: RequestId,
        path: PathBuf,
        template: TemplateFile,
    },
    Move {
        id: RequestId,
        image: PathBuf,
        target: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    },
    MoveBack {
        id: RequestId,
        moved: Vec<Moved>,
    },
    #[cfg(windows)]
    ChangeFolder {
        id: RequestId,
        folder: PathBuf,
        action: FolderAction,
    },
    #[cfg(windows)]
    UndoFolderChange {
        id: RequestId,
        old: PathBuf,
        new: PathBuf,
        kind: FolderChangeKind,
    },
    #[cfg(windows)]
    DeleteFolder {
        id: RequestId,
        look: Box<Look>,
    },
    PrepareDelete {
        id: RequestId,
        images: Vec<PathBuf>,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    },
    Delete {
        id: RequestId,
        image: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    },
}

/// Bounded metadata I/O for UI clients. The ExifTool process starts on this worker.
///
/// With one write process ([`WriteSetup::write_processes`]) every request runs in order. With
/// several (T266), writes of different images may answer in another order than they were asked,
/// while one image's writes, and everything sent after a write, keep their order. In both cases
/// [`MetadataWorker::read_metadata`] may answer before a folder's read sent earlier (T712).
///
/// The worker recovers on its own: if ExifTool cannot be started, the start is retried with the
/// next request, and if it crashes or its output stream breaks, the process is discarded and a
/// new one is started for the next request. Each failed request is still reported as an error.
#[derive(Debug)]
pub struct MetadataWorker {
    requests: Option<SyncSender<Command>>,
    events: Receiver<Event>,
    thread: Option<JoinHandle<()>>,
    next_id: RequestId,
    /// Set once by the worker thread after its first start (T94).
    version: Arc<OnceLock<VersionResult>>,
    /// Set when the worker is dropped: the worker thread then runs no further request, and ends a
    /// folder's read after the chunk being read (T266, T712).
    stopped: Arc<AtomicBool>,
    interrupt: Option<Arc<ProcessInterrupt>>,
}

impl MetadataWorker {
    /// Starts a worker with [`ExifToolFactory::shipped`], using the program selected by
    /// [`exiftool_program`](crate::exiftool_program).
    pub fn start(setup: Option<WriteSetup>) -> Result<Self> {
        Self::start_with_backend(Arc::new(ExifToolFactory::shipped()), setup)
    }

    /// Starts a read-only worker with a separate ExifTool at below-normal CPU priority on Windows.
    pub fn start_low_priority() -> Result<Self> {
        Self::start_interruptible(ExifToolFactory::shipped().low_priority())
    }

    fn start_interruptible(factory: ExifToolFactory) -> Result<Self> {
        let interrupt = Arc::new(ProcessInterrupt::default());
        let mut worker =
            Self::start_with_backend(Arc::new(factory.interruptible(interrupt.clone())), None)?;
        worker.interrupt = Some(interrupt);
        Ok(worker)
    }

    /// Terminates the read-only low-priority process and prevents that worker from starting
    /// another one. Call on the background thread that owns the worker.
    pub fn interrupt_low_priority(&self) -> std::io::Result<()> {
        if let Some(interrupt) = &self.interrupt {
            interrupt.interrupt()?;
        }
        Ok(())
    }

    /// Starts a worker with an [`ExifToolFactory`] for the given program and leading arguments.
    pub fn start_with(program: &str, pre_args: &[&str], setup: Option<WriteSetup>) -> Result<Self> {
        Self::start_with_backend(Arc::new(ExifToolFactory::new(program, pre_args)), setup)
    }

    /// Starts a worker using one factory for its own backend and the write pool.
    /// `setup` is `None` when the write journal could not be opened; rating writes then fail
    /// with [`WriteError::NoJournal`].
    pub fn start_with_backend(
        factory: Arc<dyn BackendFactory>,
        setup: Option<WriteSetup>,
    ) -> Result<Self> {
        let (request_tx, request_rx) = mpsc::sync_channel(REQUEST_CAPACITY);
        let (event_tx, event_rx) = mpsc::sync_channel(REQUEST_CAPACITY);
        let version = Arc::new(OnceLock::new());
        let first_version = Arc::clone(&version);
        let stopped = Arc::new(AtomicBool::new(false));
        let thread_stopped = Arc::clone(&stopped);
        let thread = std::thread::Builder::new()
            .name("rawstride-metadata".into())
            .spawn(move || {
                run(
                    factory,
                    setup.as_ref(),
                    &first_version,
                    &request_rx,
                    &event_tx,
                    &thread_stopped,
                );
            })?;
        Ok(Self {
            requests: Some(request_tx),
            events: event_rx,
            thread: Some(thread),
            next_id: 0,
            version,
            stopped,
            interrupt: None,
        })
    }

    /// The version of the first ExifTool process the worker started: `None` until the first
    /// start has been tried, then the version, or the start or version error as text. Later
    /// restarts do not change it.
    pub fn exiftool_version(&self) -> Option<std::result::Result<ToolVersion, String>> {
        self.version.get().cloned()
    }

    /// Queues the filter's reconciled IPTC values for a batch of images (ADR 0022 S2-Q1).
    pub fn read_filter_values(
        &mut self,
        images: Vec<PathBuf>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadFilterValues { id, images })?;
        Ok(id)
    }

    /// Queues a position read after earlier writes. Later writes wait until the read finishes
    /// or is cancelled. Apply to All Marked submits no writes while it waits for the read.
    pub fn read_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> std::result::Result<(RequestId, PositionsCancel), SubmitError> {
        let id = self.next_request_id();
        let cancel = PositionsCancel::default();
        self.submit(Request::ReadPositions {
            id,
            images,
            cancel: cancel.clone(),
        })?;
        Ok((id, cancel))
    }

    /// Queues a read of capture times and positions (ADR 0028 L7), as
    /// [`MetadataWorker::read_positions`] does. Answered with [`Event::TimesAndPositionsRead`] and
    /// [`Event::TimesAndPositionsFinished`].
    pub fn read_times_and_positions(
        &mut self,
        images: Vec<PathBuf>,
    ) -> std::result::Result<(RequestId, PositionsCancel), SubmitError> {
        let id = self.next_request_id();
        let cancel = PositionsCancel::default();
        self.submit(Request::ReadTimesAndPositions {
            id,
            images,
            cancel: cancel.clone(),
        })?;
        Ok((id, cancel))
    }

    /// Queues a catalog metadata read for a batch of images in one folder (ADR 0030 K3b).
    pub fn read_catalog_values(
        &mut self,
        images: Vec<PathBuf>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadCatalogValues { id, images })?;
        Ok(id)
    }

    /// Queues a batch read without blocking. The bounded queue reports back-pressure explicitly.
    /// It is read in chunks and answered once with [`Event::RatingsRead`], when all are read; a
    /// [`MetadataWorker::read_metadata`] sent after it may be answered first (T712).
    pub fn read_ratings(
        &mut self,
        images: Vec<PathBuf>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Read { id, images })?;
        Ok(id)
    }

    /// Queues a read of the values of one image after a write that met another program. It is
    /// answered with [`Event::RatingsRead`] as [`MetadataWorker::read_ratings`] is, but an image
    /// whose values cannot be read is a failed read and not one without a rating
    /// ([`ExifTool::read_values_again`](crate::ExifTool::read_values_again)).
    pub fn read_rating_again(
        &mut self,
        path: PathBuf,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadAgain { id, path })?;
        Ok(id)
    }

    /// Queues a change of the stars, the label or both without blocking. Writes of one image run in
    /// request order (with one write process, all writes do).
    pub fn write_rating(
        &mut self,
        path: PathBuf,
        change: RatingChange,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Write { id, path, change })?;
        Ok(id)
    }

    /// Queues an orientation write without blocking. Writes of one image run in request order
    /// (ADR 0024 §2.5); answered with [`Event::OrientationWritten`].
    pub fn write_orientation(
        &mut self,
        path: PathBuf,
        orientation: u16,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::WriteOrientation {
            id,
            path,
            orientation,
        })?;
        Ok(id)
    }

    /// Queues a correction of the capture time without blocking (ADR 0020 C3-Q13, T382), run with
    /// [`ExifTool::write_capture_time_safely`](crate::ExifTool::write_capture_time_safely) and the
    /// current options, and answered with [`Event::CaptureTimeWritten`]. Writes of one image run in
    /// request order.
    pub fn write_capture_time(
        &mut self,
        path: PathBuf,
        change: CaptureTimeChange,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::WriteCaptureTime { id, path, change })?;
        Ok(id)
    }

    /// Queues a read of all metadata of `path` without blocking (T98). It is read with the
    /// current options' `fallback` and answered with [`Event::MetadataRead`]. During a folder's
    /// read it does not wait for the whole folder, unless something other than a read was sent
    /// between the two (T712).
    pub fn read_metadata(&mut self, path: PathBuf) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadMetadata { id, path })?;
        Ok(id)
    }

    /// Queues a focus point read without blocking (ADR 0027 W9-Q2). The worker's own process
    /// runs it after every earlier write and answers with [`Event::FocusPointRead`].
    pub fn read_focus_point(
        &mut self,
        path: PathBuf,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadFocusPoint { id, path })?;
        Ok(id)
    }

    /// Queues an editor crop read after earlier writes and answers with [`Event::EditorCropRead`].
    pub fn read_editor_crop(
        &mut self,
        path: PathBuf,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadEditorCrop { id, path })?;
        Ok(id)
    }

    /// Queues a camera data read without blocking (ADR 0023 A-Q2). The worker's own process
    /// runs it after every earlier write and answers with [`Event::CameraDataRead`].
    pub fn read_camera_data(
        &mut self,
        path: PathBuf,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ReadCameraData { id, path })?;
        Ok(id)
    }

    /// Queues a safe write of the editor's `edits` to `path` without blocking (T98), answered
    /// with [`Event::EditsWritten`]. Writes of one image run in request order.
    pub fn write_edits(
        &mut self,
        path: PathBuf,
        edits: Vec<Edit>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::WriteEdits { id, path, edits })?;
        Ok(id)
    }

    /// Queues a safe write of the metadata template `template` to `path` without blocking
    /// (ADR 0017 U13-Q8, U13-Q27; T299), run with
    /// [`ExifTool::apply_template_file_safely`](crate::ExifTool::apply_template_file_safely) and
    /// the current options, and answered with [`Event::EditsWritten`] as an edit write is.
    /// Writes of one image run in request order.
    pub fn apply_template(
        &mut self,
        path: PathBuf,
        template: TemplateFile,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ApplyTemplate { id, path, template })?;
        Ok(id)
    }

    /// Queues a move of `image` and its companion files into `target` without blocking (T170),
    /// answered with [`Event::Moved`]. `image_extensions` are the image formats' extensions (the
    /// image's RAW+JPEG partners and the files whose sessions are released), `suffixes` the
    /// sidecar suffixes besides `xmp`; both without the leading dot, in any case.
    pub fn move_image(
        &mut self,
        image: PathBuf,
        target: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Move {
            id,
            image,
            target,
            image_extensions,
            suffixes,
        })?;
        Ok(id)
    }

    /// Queues moving the files of `moved` back where they came from without blocking (T170),
    /// answered with [`Event::MovedBack`].
    pub fn move_back(&mut self, moved: Vec<Moved>) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::MoveBack { id, moved })?;
        Ok(id)
    }

    /// Queues a folder rename or move after earlier writes, answered with [`Event::FolderChanged`].
    /// The shell holds the folder before submitting either folder request.
    #[cfg(windows)]
    pub fn change_folder(
        &mut self,
        folder: PathBuf,
        action: FolderAction,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::ChangeFolder { id, folder, action })?;
        Ok(id)
    }

    /// Queues the inverse using the shell's current paths, answered with [`Event::FolderChangeUndone`].
    #[cfg(windows)]
    pub fn undo_folder_change(
        &mut self,
        old: PathBuf,
        new: PathBuf,
        kind: FolderChangeKind,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::UndoFolderChange { id, old, new, kind })?;
        Ok(id)
    }

    /// Queues sending the folder of `look` with everything in it to the Recycle Bin after earlier
    /// writes, answered with [`Event::FolderDeleted`]. `look` is what the user answered to: contents
    /// that differ from it delete nothing. No [`WriteSetup`] is needed and nothing is released: the
    /// shell releases the folder before submitting.
    #[cfg(windows)]
    pub fn delete_folder(&mut self, look: Look) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::DeleteFolder {
            id,
            look: Box::new(look),
        })?;
        Ok(id)
    }

    /// Queues finding the groups of `images` and their sizes without blocking (T186), for the
    /// confirmation before a delete; answered with [`Event::DeletePrepared`], one entry per image
    /// in the order given. Nothing is released or changed on disk, and no [`WriteSetup`] is
    /// needed. `image_extensions` and `suffixes` are as for [`MetadataWorker::move_image`].
    pub fn prepare_delete(
        &mut self,
        images: Vec<PathBuf>,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::PrepareDelete {
            id,
            images,
            image_extensions,
            suffixes,
        })?;
        Ok(id)
    }

    /// Queues sending `image` and its companion files to the Recycle Bin without blocking (T186),
    /// answered with [`Event::Deleted`]. The sessions of the group's image files are released
    /// first, as for a move; `image_extensions` and `suffixes` are as for
    /// [`MetadataWorker::move_image`]. Without a [`WriteSetup`] it fails with [`NO_JOURNAL`] and
    /// nothing is deleted.
    pub fn delete_image(
        &mut self,
        image: PathBuf,
        image_extensions: Vec<String>,
        suffixes: Vec<String>,
    ) -> std::result::Result<RequestId, SubmitError> {
        let id = self.next_request_id();
        self.submit(Request::Delete {
            id,
            image,
            image_extensions,
            suffixes,
        })?;
        Ok(id)
    }

    /// Queues new options without blocking (T98). There is no event; every request queued after
    /// this one uses `options`, a request queued before it the old ones.
    pub fn set_options(&mut self, options: EditOptions) -> std::result::Result<(), SubmitError> {
        self.send(Command::SetOptions(options))
    }

    /// Returns the next completed operation, if one is available.
    pub fn try_recv(&self) -> std::result::Result<Event, TryRecvError> {
        self.events.try_recv()
    }

    /// Drops the worker as `Drop` does but keeps its events (T266, tests only), so the worker
    /// thread can still send them and only the stop flag keeps it from running queued requests.
    #[cfg(test)]
    fn drop_keeping_events(mut self) -> Receiver<Event> {
        let (_unused, empty) = mpsc::sync_channel(0);
        std::mem::replace(&mut self.events, empty)
    }

    fn next_request_id(&mut self) -> RequestId {
        self.next_id = self.next_id.wrapping_add(1);
        self.next_id
    }

    fn submit(&self, request: Request) -> std::result::Result<(), SubmitError> {
        self.send(Command::Run(request))
    }

    fn send(&self, command: Command) -> std::result::Result<(), SubmitError> {
        let Some(requests) = &self.requests else {
            return Err(SubmitError::Stopped);
        };
        match requests.try_send(command) {
            Ok(()) => Ok(()),
            Err(TrySendError::Full(_)) => Err(SubmitError::QueueFull),
            Err(TrySendError::Disconnected(_)) => Err(SubmitError::Stopped),
        }
    }
}

impl Drop for MetadataWorker {
    fn drop(&mut self) {
        // Requests still in the queue are not run (T266); set before the queue is closed.
        self.stopped.store(true, Ordering::Release);
        self.requests.take();
        let _ = self.interrupt_low_priority();
        // Do not wait for an in-progress ExifTool operation on the UI thread.
        self.thread.take();
    }
}

/// The worker thread's own backend instance (T266: kept apart from the pool's).
struct OwnProcess<'a> {
    factory: Arc<dyn BackendFactory>,
    first_version: &'a OnceLock<VersionResult>,
    running: Option<Running>,
    delete_listing: DeleteListing,
}

impl OwnProcess<'_> {
    fn backend(&mut self) -> std::result::Result<&mut Running, String> {
        match &mut self.running {
            Some(running) => Ok(running),
            empty => Ok(empty.insert(start_backend(
                self.factory.as_ref(),
                Some(self.first_version),
            )?)),
        }
    }

    fn discard_broken(&mut self) {
        // A broken process cannot be trusted with another command; dropping it shuts it down.
        self.running.take_if(|running| running.tool.is_broken());
    }

    /// Runs `request` with the worker thread's backend when needed. A failed start is retried
    /// with the next backend request, and a broken instance is dropped after the request. `false`
    /// when the worker is to end: the event receiver is gone, or a folder's read was stopped.
    fn handle(
        &mut self,
        setup: Option<&WriteSetup>,
        options: &EditOptions,
        request: Request,
        incoming: &mut Incoming<'_>,
        events: &SyncSender<Event>,
    ) -> bool {
        let event = handle(self, setup, options, request, incoming, events);
        self.discard_broken();
        event.is_some_and(|event| events.send(event).is_ok())
    }
}

/// The commands sent to the worker thread: those it has taken from the queue and kept during a
/// folder's read, then the queue itself (T712).
struct Incoming<'a> {
    requests: &'a Receiver<Command>,
    /// Oldest first, all older than what is in the queue; at most [`REQUEST_CAPACITY`]. What a
    /// command does when it is taken is done when [`Incoming::next`] or [`Incoming::try_next`]
    /// gives it.
    kept: VecDeque<Command>,
    /// Set when the worker is dropped.
    stopped: &'a AtomicBool,
}

impl<'a> Incoming<'a> {
    fn new(requests: &'a Receiver<Command>, stopped: &'a AtomicBool) -> Self {
        Self {
            requests,
            kept: VecDeque::new(),
            stopped,
        }
    }

    fn is_stopped(&self) -> bool {
        self.stopped.load(Ordering::Acquire)
    }

    /// The next command in order, waited for; `None` when there is none and the sender is gone.
    fn next(&mut self) -> Option<Command> {
        match self.kept.pop_front() {
            Some(command) => Some(command),
            None => self.requests.recv().ok(),
        }
    }

    /// The next command in order, if there is one now.
    fn try_next(&mut self) -> std::result::Result<Command, TryRecvError> {
        match self.kept.pop_front() {
            Some(command) => Ok(command),
            None => self.requests.try_recv(),
        }
    }

    /// Between two chunks of a folder's read: keeps what is in the queue, as far as there is room,
    /// and takes out the first metadata read that only reads stand before.
    fn metadata_read_now(&mut self) -> Option<Request> {
        while self.kept.len() < REQUEST_CAPACITY {
            // A sender that is gone is met again by `next`, after the kept commands have run.
            let Ok(command) = self.requests.try_recv() else {
                break;
            };
            self.kept.push_back(command);
        }
        let index = self
            .kept
            .iter()
            .take_while(|command| command.is_read())
            .position(|command| matches!(command, Command::Run(Request::ReadMetadata { .. })))?;
        match self.kept.remove(index)? {
            Command::Run(request) => Some(request),
            Command::SetOptions(_) => None,
        }
    }
}

/// The worker loop: runs until the worker is dropped (`stopped`), the request sender is dropped or
/// the event receiver is gone.
fn run(
    factory: Arc<dyn BackendFactory>,
    setup: Option<&WriteSetup>,
    first_version: &OnceLock<VersionResult>,
    requests: &Receiver<Command>,
    events: &SyncSender<Event>,
    stopped: &AtomicBool,
) {
    // Start at once, so the version is known before the first request (T94). A failed start is
    // tried again with the next request that uses the backend.
    let running = start_backend(factory.as_ref(), Some(first_version)).ok();
    let mut own = OwnProcess {
        factory,
        first_version,
        running,
        delete_listing: DeleteListing::default(),
    };
    let mut incoming = Incoming::new(requests, stopped);
    // Without a setup there is no pool: writes answer `NoJournal` (T266).
    let processes = setup.map_or(1, |setup| {
        setup.write_processes.clamp(1, MAX_WRITE_PROCESSES)
    });
    match setup {
        Some(setup) if processes > 1 => {
            run_pooled(&mut own, setup, processes, &mut incoming, events);
        }
        _ => run_serial(&mut own, setup, &mut incoming, events),
    }
}

/// The worker with one write process: every request in order with the worker's own process; only a
/// metadata read may run during a folder's read sent before it ([`read_folder`]). Once the worker
/// was dropped no request taken from the queue or kept is run.
fn run_serial(
    own: &mut OwnProcess<'_>,
    setup: Option<&WriteSetup>,
    incoming: &mut Incoming<'_>,
    events: &SyncSender<Event>,
) {
    // The current options (T98): the setup's, the default without a setup.
    let mut options = setup.map_or_else(EditOptions::default, |setup| setup.options);
    while let Some(command) = incoming.next() {
        if command.invalidates_delete_listing() {
            own.delete_listing.kept = None;
        }
        let request = match command {
            Command::Run(request) => request,
            Command::SetOptions(new) => {
                options = new;
                continue;
            }
        };
        if incoming.is_stopped() {
            break;
        }
        if !own.handle(setup, &options, request, incoming, events) {
            break;
        }
    }
}

/// The worker with `processes` (2..=4) write processes (T266): writes go to a [`WritePool`]
/// started at the first write; every other request waits until every earlier write has answered
/// and its event has been sent, then runs with the worker's own process. So no write is
/// outstanding during a folder's read, where a metadata read sent after it may run
/// ([`read_folder`]). At most `processes` writes are given at once, so the request queue still
/// fills and gives back-pressure. Once the worker was dropped no request taken from the queue, kept
/// or held back is run, as with one process. When the loop ends the pool is dropped here: writes
/// that started finish, the rest are not run.
fn run_pooled(
    own: &mut OwnProcess<'_>,
    setup: &WriteSetup,
    processes: usize,
    incoming: &mut Incoming<'_>,
    events: &SyncSender<Event>,
) {
    let mut options = setup.options;
    let mut pool: Option<WritePool<Event>> = None;
    // What each outstanding write's event names, for an answer without one.
    let mut writes: HashMap<Ticket, WriteHeader> = HashMap::new();
    // A request taken from the queue that has to wait: a write while `processes` are given, or
    // anything else while a write is outstanding.
    let mut held: Option<Request> = None;
    loop {
        if let Some(pool) = pool.as_mut().filter(|pool| pool.outstanding() > 0) {
            let mut answer = pool.answer_timeout(ANSWER_POLL);
            while let Some((ticket, job)) = answer {
                let Some(header) = writes.remove(&ticket) else {
                    answer = pool.try_answer();
                    continue;
                };
                if events.send(header.answered(job)).is_err() {
                    return;
                }
                answer = pool.try_answer();
            }
        }
        let outstanding = pool.as_ref().map_or(0, WritePool::outstanding);
        let request = match held.take() {
            Some(request) => request,
            None => {
                let command = if outstanding == 0 {
                    match incoming.next() {
                        Some(command) => command,
                        None => return,
                    }
                } else {
                    match incoming.try_next() {
                        Ok(command) => command,
                        Err(TryRecvError::Empty) => continue,
                        Err(TryRecvError::Disconnected) => return,
                    }
                };
                if command.invalidates_delete_listing() {
                    own.delete_listing.kept = None;
                }
                match command {
                    Command::Run(request) => request,
                    Command::SetOptions(new) => {
                        options = new;
                        continue;
                    }
                }
            }
        };
        // The worker was dropped: neither this request nor any later one is run.
        if incoming.is_stopped() {
            return;
        }
        let request = match Write::from_request(request) {
            Ok(write) => {
                if outstanding >= processes {
                    held = Some(write.into_request());
                    continue;
                }
                if pool.is_none() {
                    match WritePool::start_with_backend(Arc::clone(&own.factory), processes) {
                        Ok(started) => pool = Some(started),
                        Err(error) => {
                            // Tried again with the next write.
                            let event = write.failed(WriteError::Other(error.to_string()));
                            if events.send(event).is_err() {
                                return;
                            }
                            continue;
                        }
                    }
                }
                let Some(pool) = pool.as_mut() else {
                    continue;
                };
                let header = write.header.clone();
                let key = write_key(header.path());
                let checks = Arc::clone(&setup.checks);
                let journal = setup.journal.clone();
                let write_options = options;
                let ticket = pool.submit(
                    key,
                    Box::new(move |tool: &mut dyn MetadataBackend| {
                        write.run(tool, &*checks, &journal, &write_options)
                    }),
                );
                writes.insert(ticket, header);
                continue;
            }
            Err(request) => request,
        };
        if outstanding > 0 {
            held = Some(request);
            continue;
        }
        if !own.handle(Some(setup), &options, request, incoming, events) {
            return;
        }
    }
}

/// What a write's event names besides its result (T266).
#[derive(Clone, Debug)]
enum WriteHeader {
    Rating {
        id: RequestId,
        path: PathBuf,
        change: RatingChange,
    },
    Orientation {
        id: RequestId,
        path: PathBuf,
        orientation: u16,
    },
    CaptureTime {
        id: RequestId,
        path: PathBuf,
        change: CaptureTimeChange,
    },
    /// An edit or a template write (T299): both answer with [`Event::EditsWritten`].
    Edits { id: RequestId, path: PathBuf },
}

impl WriteHeader {
    fn path(&self) -> &Path {
        match self {
            WriteHeader::Rating { path, .. }
            | WriteHeader::Orientation { path, .. }
            | WriteHeader::CaptureTime { path, .. }
            | WriteHeader::Edits { path, .. } => path,
        }
    }

    /// The write's event with `error`.
    fn failed(self, error: WriteError) -> Event {
        match self {
            WriteHeader::Rating { id, path, change } => Event::RatingWritten {
                id,
                path,
                change,
                result: Err(error),
                kept: None,
                met_other: false,
                note: None,
            },
            WriteHeader::Orientation {
                id,
                path,
                orientation,
            } => Event::OrientationWritten {
                id,
                path,
                orientation,
                result: Err(error),
                kept: None,
                met_other: false,
                note: None,
            },
            WriteHeader::CaptureTime { id, path, change } => Event::CaptureTimeWritten {
                id,
                path,
                change,
                result: Err(error),
                met_other: false,
                note: None,
            },
            WriteHeader::Edits { id, path } => Event::EditsWritten {
                id,
                path,
                result: Err(error),
                met_other: false,
                note: None,
            },
        }
    }

    /// The write's event from the pool's answer (T266): a too old ExifTool is
    /// [`WriteError::ExifToolTooOld`], a failed start [`WriteError::Other`] with its text, as with
    /// the worker's own process. A lost job is [`WriteError::Lost`]: it may have changed the file.
    fn answered(self, answer: JobAnswer<Event>) -> Event {
        match answer {
            JobAnswer::Done(event) => event,
            JobAnswer::TooOld(_) => self.failed(WriteError::ExifToolTooOld),
            JobAnswer::StartFailed(text) => self.failed(WriteError::Other(text)),
            JobAnswer::Lost(text) => self.failed(WriteError::Lost(text)),
            // The worker never discards; said all the same rather than lost.
            JobAnswer::Discarded => {
                self.failed(WriteError::Other("the write was not started".into()))
            }
        }
    }
}

/// What an edit write ([`WriteHeader::Edits`]) writes: the editor's edits, or a template file
/// (T299), kept apart from the header so the pool's copy of the header clones neither.
#[derive(Debug)]
enum Changes {
    Edits(Vec<Edit>),
    Template(TemplateFile),
}

/// A rating, orientation, capture time, edit or template write taken from a request (T266, T299,
/// T382).
#[derive(Debug)]
struct Write {
    header: WriteHeader,
    /// The edits of an edit write or the template of a template write; no edits for the others.
    changes: Changes,
}

impl Write {
    /// The write in `request`, or the request back when it is not a write.
    fn from_request(request: Request) -> std::result::Result<Write, Request> {
        match request {
            Request::Write { id, path, change } => Ok(Write {
                header: WriteHeader::Rating { id, path, change },
                changes: Changes::Edits(Vec::new()),
            }),
            Request::WriteOrientation {
                id,
                path,
                orientation,
            } => Ok(Write {
                header: WriteHeader::Orientation {
                    id,
                    path,
                    orientation,
                },
                changes: Changes::Edits(Vec::new()),
            }),
            Request::WriteCaptureTime { id, path, change } => Ok(Write {
                header: WriteHeader::CaptureTime { id, path, change },
                changes: Changes::Edits(Vec::new()),
            }),
            Request::WriteEdits { id, path, edits } => Ok(Write {
                header: WriteHeader::Edits { id, path },
                changes: Changes::Edits(edits),
            }),
            Request::ApplyTemplate { id, path, template } => Ok(Write {
                header: WriteHeader::Edits { id, path },
                changes: Changes::Template(template),
            }),
            other => Err(other),
        }
    }

    /// The request this write came from.
    fn into_request(self) -> Request {
        match self.header {
            WriteHeader::Rating { id, path, change } => Request::Write { id, path, change },
            WriteHeader::Orientation {
                id,
                path,
                orientation,
            } => Request::WriteOrientation {
                id,
                path,
                orientation,
            },
            WriteHeader::CaptureTime { id, path, change } => {
                Request::WriteCaptureTime { id, path, change }
            }
            WriteHeader::Edits { id, path } => match self.changes {
                Changes::Edits(edits) => Request::WriteEdits { id, path, edits },
                Changes::Template(template) => Request::ApplyTemplate { id, path, template },
            },
        }
    }

    fn failed(self, error: WriteError) -> Event {
        self.header.failed(error)
    }

    /// Runs the write's safe write with `tool` and gives its event.
    fn run(
        self,
        tool: &mut dyn MetadataBackend,
        checks: &dyn ImageCheck,
        journal: &Journal,
        options: &EditOptions,
    ) -> Event {
        // The note is taken also after a failure, so that the next write's is never this one's.
        match self.header {
            WriteHeader::Rating { id, path, change } => {
                let result = tool.write_rating_safely(&path, &change, options, checks, journal);
                let (result, kept) = without_report(result);
                Event::RatingWritten {
                    id,
                    path,
                    change,
                    met_other: met_other(tool, kept.as_deref(), result.as_ref().err()),
                    note: tool.take_write_note(),
                    result,
                    kept,
                }
            }
            WriteHeader::Orientation {
                id,
                path,
                orientation,
            } => {
                let result =
                    tool.write_orientation_safely(&path, orientation, options, checks, journal);
                let (result, kept) = without_report(result);
                Event::OrientationWritten {
                    id,
                    path,
                    orientation,
                    met_other: met_other(tool, kept.as_deref(), result.as_ref().err()),
                    note: tool.take_write_note(),
                    result,
                    kept,
                }
            }
            WriteHeader::CaptureTime { id, path, change } => {
                let result = tool
                    .write_capture_time_safely(&path, &change, options, checks, journal)
                    .map_err(WriteError::from);
                let kept = result.as_ref().ok().and_then(CaptureTimeReport::kept);
                Event::CaptureTimeWritten {
                    id,
                    path,
                    change,
                    met_other: met_other(tool, kept, result.as_ref().err()),
                    note: tool.take_write_note(),
                    result,
                }
            }
            WriteHeader::Edits { id, path } => {
                let result = match &self.changes {
                    Changes::Edits(edits) => {
                        tool.write_edits_safely(&path, edits, options, checks, journal)
                    }
                    Changes::Template(template) => {
                        tool.apply_template_file_safely(&path, template, options, checks, journal)
                    }
                }
                .map_err(WriteError::from);
                let kept = result.as_ref().ok().and_then(|edit| edit.report.kept());
                Event::EditsWritten {
                    id,
                    path,
                    met_other: met_other(tool, kept, result.as_ref().err()),
                    note: tool.take_write_note(),
                    result,
                }
            }
        }
    }
}

/// Whether the write `tool` has just answered met another program's change of the sidecar; `kept`
/// and `error` are its answer's.
fn met_other(
    tool: &mut dyn MetadataBackend,
    kept: Option<&Path>,
    error: Option<&WriteError>,
) -> bool {
    // Taken whatever the answer is, so that the next write's does not carry it.
    let started_over = tool.take_started_over();
    let refused = matches!(
        error,
        Some(WriteError::ChangedMeanwhile | WriteError::RemovedMeanwhile)
    );
    started_over || kept.is_some() || refused
}

/// The answer of a rating's or an orientation's write: whether it succeeded, and the file with
/// another program's version when it kept one.
fn without_report(
    result: std::result::Result<WriteReport, EditError>,
) -> (std::result::Result<(), WriteError>, Option<PathBuf>) {
    match result {
        Ok(report) => (Ok(()), report.kept().map(Path::to_path_buf)),
        Err(error) => (Err(error.into()), None),
    }
}

#[cfg(windows)]
fn check_folder_path(path: &Path) -> std::result::Result<(), Refusal> {
    if !path.is_absolute()
        || path
            .components()
            .any(|c| c == std::path::Component::ParentDir)
    {
        return Err(Refusal::Other(
            "Expected an absolute folder path without '..'".into(),
        ));
    }
    Ok(())
}

#[cfg(windows)]
fn inverse_folder_change(
    old: &Path,
    kind: FolderChangeKind,
) -> std::result::Result<Change<'_>, Refusal> {
    // Validate the entire path before discarding its parent or name.
    check_folder_path(old)?;
    match kind {
        FolderChangeKind::Rename => old
            .file_name()
            .and_then(|name| name.to_str())
            .map(Change::Rename)
            .ok_or_else(|| Refusal::Other(io::Error::from(io::ErrorKind::InvalidData).to_string())),
        FolderChangeKind::Move => Ok(Change::MoveTo(old.parent().ok_or(Refusal::Root)?)),
    }
}

#[cfg(windows)]
fn apply_folder_change(from: &Path, change: Change<'_>) -> std::result::Result<PathBuf, Refusal> {
    check_folder_path(from)?;
    // Derive the shell path before moving. The canonical paths used for disk access
    // would not match the tabs or the catalog.
    let to = match change {
        Change::Rename(name) => from.parent().ok_or(Refusal::Root)?.join(name),
        Change::MoveTo(target) => {
            check_folder_path(target)?;
            target.join(from.file_name().ok_or(Refusal::Root)?)
        }
    };
    folder::apply(from, change)?;
    Ok(to)
}

fn handle(
    own: &mut OwnProcess<'_>,
    setup: Option<&WriteSetup>,
    options: &EditOptions,
    request: Request,
    incoming: &mut Incoming<'_>,
    events: &SyncSender<Event>,
) -> Option<Event> {
    let (running, start_error) = match &request {
        Request::Read { .. }
        | Request::ReadEditorCrop { .. }
        | Request::ReadPositions { .. }
        | Request::ReadTimesAndPositions { .. } => (None, None),
        #[cfg(windows)]
        Request::ChangeFolder { .. }
        | Request::UndoFolderChange { .. }
        | Request::DeleteFolder { .. } => (None, None),
        _ => match own.backend() {
            Ok(running) => (Some(running), None),
            Err(error) => (None, Some(error)),
        },
    };
    let unavailable = || start_error.unwrap_or_else(|| "ExifTool worker is unavailable".into());
    let event = match request {
        Request::ReadPositions { id, images, cancel } => {
            return read_positions(own, options, events, id, &images, &cancel);
        }
        Request::ReadTimesAndPositions { id, images, cancel } => {
            return read_times_and_positions(own, options, events, id, &images, &cancel);
        }
        Request::ReadFilterValues { id, images } => {
            let values = match running {
                Some(running) => running
                    .tool
                    .read_metadata_many(&images, options.fallback)
                    .into_iter()
                    .map(|(path, read)| {
                        (
                            path,
                            read.map(|read| FilterValues::from_metadata(&read))
                                .map_err(|e| e.to_string()),
                        )
                    })
                    .collect(),
                None => {
                    let reason = unavailable();
                    images
                        .into_iter()
                        .map(|image| (image, Err(reason.clone())))
                        .collect()
                }
            };
            Event::FilterValuesRead { id, values }
        }
        Request::ReadCatalogValues { id, images } => {
            let values = match running {
                Some(running) => running
                    .tool
                    .read_catalog_values(&images)
                    .map(|reads| {
                        reads
                            .into_iter()
                            .map(|(path, read)| (path, read.map_err(|error| error.to_string())))
                            .collect()
                    })
                    .map_err(|error| error.to_string()),
                None => Err(unavailable()),
            };
            Event::CatalogValuesRead { id, values }
        }
        Request::Read { id, images } => {
            let read = read_folder(own, setup, options, incoming, events, &images)?;
            ratings_read(id, read)
        }
        Request::ReadAgain { id, path } => {
            let read = match running {
                Some(running) => running
                    .tool
                    .read_values_again(&path)
                    .map_err(|e| e.to_string()),
                None => Err(unavailable()),
            };
            ratings_read(id, read)
        }
        Request::Write { id, path, change } => handle_write(
            running,
            unavailable,
            setup,
            options,
            Write {
                header: WriteHeader::Rating { id, path, change },
                changes: Changes::Edits(Vec::new()),
            },
        ),
        Request::WriteOrientation {
            id,
            path,
            orientation,
        } => handle_write(
            running,
            unavailable,
            setup,
            options,
            Write {
                header: WriteHeader::Orientation {
                    id,
                    path,
                    orientation,
                },
                changes: Changes::Edits(Vec::new()),
            },
        ),
        Request::WriteCaptureTime { id, path, change } => handle_write(
            running,
            unavailable,
            setup,
            options,
            Write {
                header: WriteHeader::CaptureTime { id, path, change },
                changes: Changes::Edits(Vec::new()),
            },
        ),
        Request::ReadMetadata { id, path } => {
            let result = match running {
                Some(running) => running
                    .tool
                    .read_metadata(&path, options.fallback)
                    .map_err(|e| e.to_string()),
                None => Err(unavailable()),
            };
            Event::MetadataRead { id, path, result }
        }
        Request::ReadFocusPoint { id, path } => {
            let result = match running {
                Some(running) => running
                    .tool
                    .read_focus_point(&path)
                    .map_err(|e| e.to_string()),
                None => Err(unavailable()),
            };
            Event::FocusPointRead { id, path, result }
        }
        Request::ReadEditorCrop { id, path } => {
            let result = crate::editor_crop::read_editor_crop(&path);
            Event::EditorCropRead { id, path, result }
        }
        Request::ReadCameraData { id, path } => {
            let result = match running {
                Some(running) => running
                    .tool
                    .read_camera_data(&path)
                    .map_err(|e| e.to_string()),
                None => Err(unavailable()),
            };
            Event::CameraDataRead { id, path, result }
        }
        Request::WriteEdits { id, path, edits } => handle_write(
            running,
            unavailable,
            setup,
            options,
            Write {
                header: WriteHeader::Edits { id, path },
                changes: Changes::Edits(edits),
            },
        ),
        Request::ApplyTemplate { id, path, template } => handle_write(
            running,
            unavailable,
            setup,
            options,
            Write {
                header: WriteHeader::Edits { id, path },
                changes: Changes::Template(template),
            },
        ),
        // A move does not use ExifTool (T170), so `running` and `start_error` do not matter.
        Request::Move {
            id,
            image,
            target,
            image_extensions,
            suffixes,
        } => {
            let result = match setup {
                None => Err(NO_JOURNAL.to_string()),
                Some(setup) => move_image(
                    &*setup.checks,
                    &image,
                    &target,
                    &image_extensions,
                    &suffixes,
                ),
            };
            Event::Moved { id, image, result }
        }
        Request::MoveBack { id, moved } => {
            let result = match setup {
                None => Err(NO_JOURNAL.to_string()),
                Some(setup) => {
                    for step in &moved {
                        setup.checks.release_for_move(&step.to);
                    }
                    relocate::move_back(&moved).map_err(|error| error.to_string())
                }
            };
            Event::MovedBack { id, moved, result }
        }
        #[cfg(windows)]
        Request::ChangeFolder { id, folder, action } => {
            let change = match &action {
                FolderAction::Rename(name) => Change::Rename(name),
                FolderAction::MoveTo(target) => Change::MoveTo(target),
            };
            let result = apply_folder_change(&folder, change);
            Event::FolderChanged {
                id,
                from: folder,
                action,
                result,
            }
        }
        #[cfg(windows)]
        Request::UndoFolderChange { id, old, new, kind } => {
            let result = inverse_folder_change(&old, kind)
                .and_then(|change| apply_folder_change(&new, change));
            Event::FolderChangeUndone {
                id,
                original: old,
                from: new,
                kind,
                result,
            }
        }
        #[cfg(windows)]
        Request::DeleteFolder { id, look } => {
            let result = folder_delete::delete(&look);
            Event::FolderDeleted {
                id,
                folder: look.folder,
                result,
            }
        }
        // Neither delete request uses ExifTool (T186), as for a move.
        Request::PrepareDelete {
            id,
            images,
            image_extensions,
            suffixes,
        } => {
            let images = prepare_delete(&DiskDeleteFiles, images, &image_extensions, &suffixes);
            Event::DeletePrepared { id, images }
        }
        Request::Delete {
            id,
            image,
            image_extensions,
            suffixes,
        } => {
            let result = match setup {
                None => Err(delete_error(
                    &image,
                    DeleteRefusal::Failed(NO_JOURNAL.to_string()),
                )),
                Some(setup) => {
                    let extensions: Vec<_> = image_extensions.iter().map(String::as_str).collect();
                    let suffixes: Vec<_> = suffixes.iter().map(String::as_str).collect();
                    own.delete_listing.delete(
                        &DiskDeleteFiles,
                        &*setup.checks,
                        &image,
                        &extensions,
                        &suffixes,
                    )
                }
            };
            Event::Deleted { id, image, result }
        }
    };
    Some(event)
}

fn read_positions(
    own: &mut OwnProcess<'_>,
    options: &EditOptions,
    events: &SyncSender<Event>,
    id: RequestId,
    images: &[PathBuf],
    cancel: &PositionsCancel,
) -> Option<Event> {
    read_chunks(
        own,
        events,
        images,
        cancel,
        |running, chunk| {
            running
                .tool
                .read_metadata_many(chunk, options.fallback)
                .into_iter()
                .map(|(path, read)| {
                    let result = read
                        .map(|read| {
                            let metadata = &read.reconciled.metadata;
                            (
                                metadata.position().cloned(),
                                metadata.has_xmp_gps(),
                                metadata.camera_position().cloned(),
                            )
                        })
                        .map_err(|error| error.to_string());
                    (path, result)
                })
                .collect()
        },
        |results, done, total| Event::PositionsRead {
            id,
            results,
            done,
            total,
        },
    )?;
    Some(Event::PositionsFinished {
        id,
        cancelled: cancel.is_cancelled(),
    })
}

fn read_times_and_positions(
    own: &mut OwnProcess<'_>,
    options: &EditOptions,
    events: &SyncSender<Event>,
    id: RequestId,
    images: &[PathBuf],
    cancel: &PositionsCancel,
) -> Option<Event> {
    read_chunks(
        own,
        events,
        images,
        cancel,
        |running, chunk| match running
            .tool
            .read_times_and_positions(chunk, options.fallback)
        {
            Ok(reads) => reads
                .into_iter()
                .map(|(path, read)| (path, read.map_err(|error| error.to_string())))
                .collect(),
            Err(error) => failed_chunk(chunk, &error.to_string()),
        },
        |results, done, total| Event::TimesAndPositionsRead {
            id,
            results,
            done,
            total,
        },
    )?;
    Some(Event::TimesAndPositionsFinished {
        id,
        cancelled: cancel.is_cancelled(),
    })
}

/// The same error for every image of a chunk.
fn failed_chunk<T>(
    chunk: &[PathBuf],
    reason: &str,
) -> Vec<(PathBuf, std::result::Result<T, String>)> {
    chunk
        .iter()
        .map(|path| (path.clone(), Err(reason.to_owned())))
        .collect()
}

/// Reads `images` in chunks and publishes `event` for each, until all are read or `cancel` is set.
/// No chunk is published after [`PositionsCancel::cancel`] has returned. `None` when the event
/// receiver is gone.
fn read_chunks<T>(
    own: &mut OwnProcess<'_>,
    events: &SyncSender<Event>,
    images: &[PathBuf],
    cancel: &PositionsCancel,
    read: impl Fn(&mut Running, &[PathBuf]) -> Vec<(PathBuf, std::result::Result<T, String>)>,
    event: impl Fn(Vec<(PathBuf, std::result::Result<T, String>)>, usize, usize) -> Event,
) -> Option<()> {
    let total = images.len();
    let mut done = 0;
    for chunk in images.chunks(READ_CHUNK) {
        if cancel.is_cancelled() {
            break;
        }
        own.discard_broken();
        let results = match own.backend() {
            Ok(running) => read(running, chunk),
            Err(reason) => failed_chunk(chunk, &reason),
        };
        done += chunk.len();
        let mut event = event(results, done, total);
        // A full event queue must not hold an obsolete chunk until after cancellation.
        loop {
            let sent = {
                let _publishing = cancel
                    .publishing
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                if cancel.is_cancelled() {
                    return Some(());
                }
                events.try_send(event)
            };
            match sent {
                Ok(()) => break,
                Err(TrySendError::Disconnected(_)) => return None,
                Err(TrySendError::Full(pending)) => {
                    event = pending;
                    std::thread::sleep(ANSWER_POLL);
                }
            }
        }
    }
    Some(())
}

/// Reads the values of a folder's images in chunks and gives them together; the first chunk that
/// fails fails the read. Between two chunks at most one metadata read sent meanwhile is run and
/// answered (T712). `None` when the worker was dropped or the event receiver is gone.
fn read_folder(
    own: &mut OwnProcess<'_>,
    setup: Option<&WriteSetup>,
    options: &EditOptions,
    incoming: &mut Incoming<'_>,
    events: &SyncSender<Event>,
    images: &[PathBuf],
) -> Option<std::result::Result<FolderValues, String>> {
    let mut chunks = images.chunks(FOLDER_READ_CHUNK);
    // A read of no images still asks the backend, so that a failed start is told.
    let mut chunk = chunks.next().unwrap_or_default();
    let mut values = FolderValues::default();
    loop {
        let read = own.backend().and_then(|running| {
            running
                .tool
                .read_folder_values(chunk)
                .map_err(|error| error.to_string())
        });
        own.discard_broken();
        if incoming.is_stopped() {
            return None;
        }
        let FolderValues {
            ratings,
            orientations,
            capture_times,
            preserved_names,
        } = match read {
            Ok(read) => read,
            Err(error) => return Some(Err(error)),
        };
        values.ratings.extend(ratings);
        values.orientations.extend(orientations);
        values.capture_times.extend(capture_times);
        values.preserved_names.extend(preserved_names);
        let Some(next) = chunks.next() else {
            return Some(Ok(values));
        };
        chunk = next;
        if let Some(request) = incoming.metadata_read_now() {
            let sent = own.handle(setup, options, request, incoming, events);
            if !sent || incoming.is_stopped() {
                return None;
            }
        }
    }
}

/// The answer of a read of the ratings and what is read with them.
fn ratings_read(id: RequestId, read: std::result::Result<FolderValues, String>) -> Event {
    let (values, error) = match read {
        Ok(values) => (values, None),
        Err(error) => (FolderValues::default(), Some(error)),
    };
    Event::RatingsRead {
        id,
        result: error.map_or(Ok(values.ratings), Err),
        orientations: values.orientations,
        capture_times: values.capture_times,
        preserved_names: values.preserved_names,
    }
}

/// A write with the worker's own process: without a setup [`WriteError::NoJournal`], with a too
/// old ExifTool [`WriteError::ExifToolTooOld`], without a process [`WriteError::Other`] with
/// `unavailable`'s text, otherwise the safe write.
fn handle_write(
    running: Option<&mut Running>,
    unavailable: impl FnOnce() -> String,
    setup: Option<&WriteSetup>,
    options: &EditOptions,
    write: Write,
) -> Event {
    match (setup, running) {
        (None, _) => write.failed(WriteError::NoJournal),
        (Some(_), Some(running)) if !running.may_write => write.failed(WriteError::ExifToolTooOld),
        (Some(setup), Some(running)) => write.run(
            running.tool.as_mut(),
            &*setup.checks,
            &setup.journal,
            options,
        ),
        (Some(_), None) => write.failed(WriteError::Other(unavailable())),
    }
}

/// Finds `image`'s group, releases the sessions of its image files and moves the group into
/// `target` (T170).
fn move_image(
    checks: &dyn ImageCheck,
    image: &Path,
    target: &Path,
    image_extensions: &[String],
    suffixes: &[String],
) -> std::result::Result<Vec<Moved>, String> {
    let extensions: Vec<&str> = image_extensions.iter().map(String::as_str).collect();
    let suffixes: Vec<&str> = suffixes.iter().map(String::as_str).collect();
    let files = relocate::companions(image, &extensions, &suffixes).map_err(|error| {
        let name = image.file_name().map_or_else(
            || image.display().to_string(),
            |n| n.to_string_lossy().into_owned(),
        );
        format!("Could not move {name}: {error}.")
    })?;
    release_image_files(checks, image, &files, &extensions);
    relocate::move_group(&files, target).map_err(|error| error.to_string())
}

/// Releases the sessions of the image files among `files`, `image`'s group, with
/// [`ImageCheck::release_for_move`]: `image` itself, and every file whose extension is in
/// `image_extensions`, without regard to case (T170, T186).
fn release_image_files(
    checks: &dyn ImageCheck,
    image: &Path,
    files: &[PathBuf],
    image_extensions: &[&str],
) {
    let lower: Vec<String> = image_extensions.iter().map(|e| e.to_lowercase()).collect();
    for file in files {
        // The image itself is always released, whether or not its extension is in the list.
        let is_image = file == image
            || file
                .extension()
                .map(|e| e.to_string_lossy().to_lowercase())
                .is_some_and(|e| lower.contains(&e));
        if is_image {
            checks.release_for_move(file);
        }
    }
}

/// A [`DeleteError`] for `file` with nothing deleted and nothing left.
fn delete_error(file: &Path, reason: DeleteRefusal) -> DeleteError {
    DeleteError {
        file: file.to_path_buf(),
        reason,
        left: Vec::new(),
        deleted: Vec::new(),
    }
}

/// Keeps the image path and refusal mapping used by the single-image companion lookup (T186).
fn companion_error(image: &Path, error: &io::Error) -> DeleteError {
    let reason = match error.kind() {
        io::ErrorKind::NotFound => DeleteRefusal::Missing,
        io::ErrorKind::InvalidInput => DeleteRefusal::NotAFile,
        _ => DeleteRefusal::Failed(error.to_string()),
    };
    let file = std::path::absolute(image).unwrap_or_else(|_| image.to_path_buf());
    delete_error(&file, reason)
}

trait DeleteFiles {
    fn check_image(&self, image: &Path) -> io::Result<()>;
    fn list(&self, folder: &Path) -> io::Result<FolderListing>;
    fn modified(&self, folder: &Path) -> io::Result<SystemTime>;
    fn is_ntfs(&self, folder: &Path) -> bool;
    fn inspect(&self, group: &[PathBuf]) -> std::result::Result<recycle::DriveTotal, DeleteError>;
    fn delete(&self, group: &[PathBuf]) -> std::result::Result<(), DeleteError>;
}

struct DiskDeleteFiles;

impl DeleteFiles for DiskDeleteFiles {
    fn check_image(&self, image: &Path) -> io::Result<()> {
        relocate::check_image(image)
    }

    fn list(&self, folder: &Path) -> io::Result<FolderListing> {
        FolderListing::read(folder)
    }

    fn modified(&self, folder: &Path) -> io::Result<SystemTime> {
        std::fs::metadata(folder)?.modified()
    }

    fn is_ntfs(&self, folder: &Path) -> bool {
        fileops::is_ntfs_volume(folder)
    }

    fn inspect(&self, group: &[PathBuf]) -> std::result::Result<recycle::DriveTotal, DeleteError> {
        recycle::inspect_group(group)
    }

    fn delete(&self, group: &[PathBuf]) -> std::result::Result<(), DeleteError> {
        recycle::delete_group(group)
    }
}

/// Finds each group's size for confirmation, keeping only the current folder's listing.
fn prepare_delete(
    disk: &dyn DeleteFiles,
    images: Vec<PathBuf>,
    image_extensions: &[String],
    suffixes: &[String],
) -> Vec<PreparedDelete> {
    let extensions: Vec<_> = image_extensions.iter().map(String::as_str).collect();
    let suffixes: Vec<_> = suffixes.iter().map(String::as_str).collect();
    let mut by_folder = HashMap::<PathBuf, Vec<_>>::new();
    let mut prepared = Vec::with_capacity(images.len());
    for (index, image) in images.into_iter().enumerate() {
        by_folder
            .entry(relocate::read_folder(&image).to_path_buf())
            .or_default()
            .push((index, image));
    }
    for (folder, images) in by_folder {
        let mut listing = None;
        for (index, image) in images {
            let result = (|| {
                disk.check_image(&image)
                    .map_err(|error| companion_error(&image, &error))?;
                let listing = listing
                    .get_or_insert_with(|| disk.list(&folder))
                    .as_ref()
                    .map_err(|error| companion_error(&image, error))?;
                let files = listing.companions(&image, &extensions, &suffixes);
                let recycle::DriveTotal {
                    drive,
                    bytes,
                    capacity,
                } = disk.inspect(&files)?;
                Ok(DeleteGroup {
                    files,
                    bytes,
                    drive,
                    capacity,
                })
            })();
            prepared.push((index, PreparedDelete { image, result }));
        }
    }
    prepared.sort_unstable_by_key(|(index, _)| *index);
    prepared.into_iter().map(|(_, entry)| entry).collect()
}

#[derive(Default)]
struct DeleteListing {
    kept: Option<KeptListing>,
}

struct KeptListing {
    folder: PathBuf,
    modified: SystemTime,
    listing: FolderListing,
}

impl DeleteListing {
    fn group(
        &mut self,
        disk: &dyn DeleteFiles,
        image: &Path,
        extensions: &[&str],
        suffixes: &[&str],
    ) -> std::result::Result<Vec<PathBuf>, DeleteError> {
        let folder = relocate::read_folder(image);
        self.kept.take_if(|kept| kept.folder != folder);
        disk.check_image(image)
            .map_err(|error| companion_error(image, &error))?;
        if let Some(kept) = &self.kept
            && disk.modified(folder).ok() == Some(kept.modified)
        {
            return Ok(kept.listing.companions(image, extensions, suffixes));
        }
        self.kept = None;
        let modified = if disk.is_ntfs(folder) {
            disk.modified(folder).ok()
        } else {
            None
        };
        let listing = disk
            .list(folder)
            .map_err(|error| companion_error(image, &error))?;
        let files = listing.companions(image, extensions, suffixes);
        if let Some(modified) = modified {
            self.kept = Some(KeptListing {
                folder: folder.to_path_buf(),
                modified,
                listing,
            });
        }
        Ok(files)
    }

    fn delete(
        &mut self,
        disk: &dyn DeleteFiles,
        checks: &dyn ImageCheck,
        image: &Path,
        extensions: &[&str],
        suffixes: &[&str],
    ) -> std::result::Result<Vec<PathBuf>, DeleteError> {
        let mut files = self.group(disk, image, extensions, suffixes)?;
        release_image_files(checks, image, &files, extensions);
        let mut result = disk.delete(&files);
        // recycle::delete_group uses these refusals only before calling Windows.
        if let Err(error) = &result
            && matches!(
                error.reason,
                DeleteRefusal::Missing | DeleteRefusal::NotAFile
            )
            && error.file != image
            && error.deleted.is_empty()
            && error.left.is_empty()
        {
            self.kept = None;
            files = self.group(disk, image, extensions, suffixes)?;
            release_image_files(checks, image, &files, extensions);
            result = disk.delete(&files);
        }
        let deleted = match &result {
            Ok(()) => &files,
            Err(error) => &error.deleted,
        };
        if !deleted.is_empty()
            && let Some(kept) = &mut self.kept
        {
            if deleted.iter().all(|file| kept.listing.remove(file))
                && let Ok(modified) = disk.modified(&kept.folder)
            {
                kept.modified = modified;
            } else {
                self.kept = None;
            }
        }
        result.map(|()| files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::edit::PositionEdit;
    use crate::safe_write::{Meanwhile, NoImageCheck, OriginalState, SafeWriteError, Stage};
    use crate::sidecar_settle::Report;
    use crate::sidecar_write::{RefusalReason, SidecarWriter};
    use crate::test_support::{FakeFactory, FakeWrite, fake_args, fake_exiftool};
    use crate::value::{Metadata, PositionSource};
    use crate::{ImagePosition, ImageTime, ImageZone, PositionOrigin};
    use std::io::Write as _;
    use std::path::Path;
    use std::time::{Duration, Instant};

    /// Removes `path`, a folder or file the test made itself. The program's threads and ExifTool
    /// can keep a file open for a moment after the test has dropped them, so a removal that fails is
    /// tried again. The time limit, far above the 2 s ExifTool gets to end, only stops a removal that
    /// would never end; the test then says what is left and does not fail, since this also runs while
    /// a failed test unwinds.
    fn remove_when_closed(path: &Path) {
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let removed = if path.is_dir() {
                std::fs::remove_dir_all(path)
            } else {
                std::fs::remove_file(path)
            };
            let error = match removed {
                Ok(()) => return,
                Err(error) => error,
            };
            if matches!(path.try_exists(), Ok(false)) {
                return;
            }
            if Instant::now() >= deadline {
                // Not `eprintln!`: its text is hidden when the test passes.
                let _ = writeln!(
                    std::io::stderr(),
                    "a test could not remove {}: {error}",
                    path.display()
                );
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// A temporary folder for one test, removed at the end.
    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> TempDir {
            let path = std::env::temp_dir().join(format!(
                "rawstride-metadata-worker-{name}-{}",
                std::process::id()
            ));
            let _ = std::fs::remove_dir_all(&path);
            std::fs::create_dir_all(&path).expect("create the temporary folder");
            TempDir(path)
        }

        fn path(&self) -> &Path {
            &self.0
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            remove_when_closed(&self.0);
        }
    }

    /// A setup with `checks`, a journal in `folder` and one write process.
    fn setup_with(folder: &Path, checks: Arc<dyn ImageCheck + Send + Sync>) -> WriteSetup {
        WriteSetup {
            journal: Journal::open(folder).expect("open the temporary journal"),
            checks,
            options: EditOptions::default(),
            write_processes: 1,
        }
    }

    /// A setup with `NoImageCheck` and a journal in `folder`.
    fn test_setup(folder: &Path) -> WriteSetup {
        setup_with(folder, Arc::new(NoImageCheck))
    }

    fn next_event(worker: &MetadataWorker) -> Event {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            match worker.try_recv() {
                Ok(event) => return event,
                Err(TryRecvError::Disconnected) => panic!("worker disconnected unexpectedly"),
                Err(TryRecvError::Empty) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryRecvError::Empty) => panic!("worker did not answer in time"),
            }
        }
    }

    fn write_result(
        worker: &mut MetadataWorker,
        path: &std::path::Path,
    ) -> std::result::Result<(), WriteError> {
        let rating = RatingChange::of_stars(Some(3));
        let id = worker
            .write_rating(path.to_path_buf(), rating)
            .expect("request should be accepted");
        match next_event(worker) {
            Event::RatingWritten {
                id: event_id,
                result,
                ..
            } => {
                assert_eq!(event_id, id);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Writes `orientation` to `path` through the worker (T233) and checks that the answer
    /// carries the id, path and orientation as sent.
    fn orientation_result(
        worker: &mut MetadataWorker,
        path: &std::path::Path,
        orientation: u16,
    ) -> std::result::Result<(), WriteError> {
        let id = worker
            .write_orientation(path.to_path_buf(), orientation)
            .expect("request should be accepted");
        match next_event(worker) {
            Event::OrientationWritten {
                id: event_id,
                path: event_path,
                orientation: event_orientation,
                result,
                ..
            } => {
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                assert_eq!(event_orientation, orientation);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// A capture time change of `shift_seconds` without a zone.
    fn shift(expected: &str, shift_seconds: i64) -> CaptureTimeChange {
        CaptureTimeChange {
            expected: expected.to_string(),
            shift_seconds,
            zone_minutes: None,
        }
    }

    /// The result of the next event, which must be a capture time write (T382) with `id`, `path`
    /// and `change` as sent.
    fn next_capture_time(
        worker: &MetadataWorker,
        id: RequestId,
        path: &Path,
        change: &CaptureTimeChange,
    ) -> std::result::Result<CaptureTimeReport, WriteError> {
        match next_event(worker) {
            Event::CaptureTimeWritten {
                id: event_id,
                path: event_path,
                change: event_change,
                result,
                met_other,
                note: _,
            } => {
                assert!(!met_other, "no other program is there");
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                assert_eq!(&event_change, change);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Writes `change` to `path` through the worker (T382) and checks that the answer carries the
    /// id, path and change as sent.
    fn capture_time_result(
        worker: &mut MetadataWorker,
        path: &Path,
        change: &CaptureTimeChange,
    ) -> std::result::Result<CaptureTimeReport, WriteError> {
        let id = worker
            .write_capture_time(path.to_path_buf(), change.clone())
            .expect("request should be accepted");
        next_capture_time(worker, id, path, change)
    }

    /// Reads the ratings of `images` through the worker.
    fn read_result(
        worker: &mut MetadataWorker,
        images: &[PathBuf],
    ) -> std::result::Result<HashMap<PathBuf, Rating>, String> {
        let id = worker
            .read_ratings(images.to_vec())
            .expect("request should be accepted");
        match next_event(worker) {
            Event::RatingsRead {
                id: event_id,
                result,
                ..
            } => {
                assert_eq!(event_id, id);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Reads all metadata of `path` through the worker (T98).
    fn metadata_result(
        worker: &mut MetadataWorker,
        path: &Path,
    ) -> std::result::Result<MetadataRead, String> {
        let id = worker
            .read_metadata(path.to_path_buf())
            .expect("request should be accepted");
        match next_event(worker) {
            Event::MetadataRead {
                id: event_id,
                path: event_path,
                result,
            } => {
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Writes `edits` to `path` through the worker (T98).
    fn edits_result(
        worker: &mut MetadataWorker,
        path: &Path,
        edits: Vec<Edit>,
    ) -> std::result::Result<EditReport, WriteError> {
        let id = worker
            .write_edits(path.to_path_buf(), edits)
            .expect("request should be accepted");
        match next_event(worker) {
            Event::EditsWritten {
                id: event_id,
                path: event_path,
                result,
                met_other,
                note: _,
            } => {
                assert!(!met_other, "no other program is there");
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Applies `template` to `path` through the worker (T299), and checks that the answer is an
    /// [`Event::EditsWritten`] with the id and path as sent.
    fn template_result(
        worker: &mut MetadataWorker,
        path: &Path,
        template: TemplateFile,
    ) -> std::result::Result<EditReport, WriteError> {
        let id = worker
            .apply_template(path.to_path_buf(), template)
            .expect("request should be accepted");
        match next_event(worker) {
            Event::EditsWritten {
                id: event_id,
                path: event_path,
                result,
                met_other,
                note: _,
            } => {
                assert!(!met_other, "no other program is there");
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// A template file with only the Headline `value`.
    fn headline_template(value: &str) -> TemplateFile {
        let template = TemplateFile::new(
            vec![(
                "photoshop:Headline".to_string(),
                crate::value::Value::Text(value.to_string()),
            )],
            Vec::new(),
        );
        assert_eq!(template.fields.len(), 1, "precondition: {template:?}");
        template
    }

    /// An edit that sets the text `value` on `property`.
    fn set_text(property: &str, value: &str) -> Edit {
        Edit::Set {
            property: property.to_string(),
            field: None,
            value: crate::value::Value::Text(value.to_string()),
        }
    }

    /// A fake RAW with a sidecar in `folder`, so that a read of it runs an ExifTool command.
    fn raw_with_sidecar(folder: &Path) -> PathBuf {
        let raw = folder.join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").expect("write the fake RAW");
        std::fs::write(folder.join("TN0001.xmp"), b"<x:xmpmeta/>").expect("write the sidecar");
        raw
    }

    fn positions_factory() -> FakeFactory {
        FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION))
    }

    fn position_paths(count: usize) -> Vec<PathBuf> {
        (0..count)
            .map(|i| PathBuf::from(format!("{i}.jpg")))
            .collect()
    }

    fn position(source: PositionSource) -> Position {
        Position {
            latitude: "59.5".into(),
            longitude: "18.25".into(),
            altitude: None,
            source,
        }
    }

    fn positions_chunk(
        worker: &MetadataWorker,
        expected_id: RequestId,
        progress: (usize, usize),
    ) -> Vec<PositionRead> {
        let Event::PositionsRead {
            id,
            results,
            done,
            total,
        } = next_event(worker)
        else {
            panic!("expected a position chunk");
        };
        assert_eq!(id, expected_id);
        assert_eq!((done, total), progress);
        results
    }

    fn positions_finished(
        worker: &MetadataWorker,
        expected_id: RequestId,
        expected_cancelled: bool,
    ) {
        assert!(matches!(
            next_event(worker),
            Event::PositionsFinished { id, cancelled }
                if id == expected_id && cancelled == expected_cancelled
        ));
    }

    #[test]
    fn positions_read_reports_three_ordered_chunks_and_finishes() {
        let images = position_paths(120);
        for breaks_after_read in [false, true] {
            let failed_path = breaks_after_read.then(|| &images[0]);
            let failure = "fake backend: process exited while reading this image";
            let factory = positions_factory().with_images(
                images
                    .iter()
                    .map(|path| {
                        let metadata = if Some(path) == failed_path {
                            Err(failure.into())
                        } else {
                            Ok(Metadata::new())
                        };
                        (path.clone(), metadata)
                    })
                    .collect(),
            );
            let factory = if breaks_after_read {
                factory.with_broken_after(1)
            } else {
                factory
            };
            let starts = factory.starts();
            let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
            let (id, _) = worker.read_positions(images.clone()).unwrap();

            for (paths, done) in images.chunks(50).zip([50, 100, 120]) {
                let results = positions_chunk(&worker, id, (done, 120));
                let expected: Vec<_> = paths
                    .iter()
                    .map(|path| {
                        let read = if Some(path) == failed_path {
                            Err(crate::Error::ExifTool(failure.into()).to_string())
                        } else {
                            Ok((None, false, None))
                        };
                        (path.clone(), read)
                    })
                    .collect();
                assert_eq!(results, expected);
            }
            positions_finished(&worker, id, false);
            assert_eq!(
                starts.load(Ordering::Relaxed),
                if breaks_after_read { 3 } else { 1 }
            );
            let (empty_id, _) = worker.read_positions(Vec::new()).unwrap();
            positions_finished(&worker, empty_id, false);
        }
    }

    #[test]
    fn cancelling_positions_after_first_chunk_discards_the_in_flight_chunk() {
        let images = position_paths(120);
        let second_chunk = images[50].clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let resume_rx = Mutex::new(resume_rx);
        let factory = positions_factory().before_read(move |paths| {
            if paths.first() == Some(&second_chunk) {
                entered_tx.send(()).unwrap();
                resume_rx
                    .lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap();
            }
        });
        let log = factory.log();
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, cancel) = worker.read_positions(images).unwrap();
        assert_eq!(positions_chunk(&worker, id, (50, 120)).len(), 50);
        entered_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        cancel.cancel();
        resume_tx.send(()).unwrap();
        positions_finished(&worker, id, true);
        let (empty_id, _) = worker.read_positions(Vec::new()).unwrap();
        positions_finished(&worker, empty_id, false);
        assert_eq!(
            *log.lock().unwrap(),
            ["read_metadata_many 0.jpg", "read_metadata_many 50.jpg"]
        );
    }

    #[test]
    fn positions_read_keeps_per_image_errors_and_unusable_xmp_gps() {
        let images = position_paths(3);
        let xmp = position(PositionSource::Xmp);
        let mut first = Metadata::new();
        first.insert_position(xmp.clone(), true);
        let mut last = Metadata::new();
        last.set_has_xmp_gps(true);
        let factory = positions_factory().with_images(
            images
                .iter()
                .cloned()
                .zip([Ok(first), Err("unreadable image".into()), Ok(last)])
                .collect(),
        );
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, _) = worker.read_positions(images.clone()).unwrap();
        let results = positions_chunk(&worker, id, (3, 3));
        assert_eq!(
            results.iter().map(|(path, _)| path).collect::<Vec<_>>(),
            images.iter().collect::<Vec<_>>()
        );
        assert_eq!(results[0].1, Ok((Some(xmp), true, None)));
        assert!(
            results[1]
                .1
                .as_ref()
                .unwrap_err()
                .contains("unreadable image")
        );
        assert_eq!(results[2].1, Ok((None, true, None)));
        positions_finished(&worker, id, false);
    }

    #[test]
    fn positions_read_gives_the_camera_position_beside_an_added_one() {
        let images = position_paths(2);
        let xmp = position(PositionSource::Xmp);
        let camera = Position {
            latitude: "55.5".into(),
            longitude: "13.25".into(),
            altitude: None,
            source: PositionSource::Camera,
        };
        let mut with_camera = Metadata::new();
        with_camera.insert_position(xmp.clone(), true);
        with_camera.insert_camera_position(camera.clone());
        let mut added_only = Metadata::new();
        added_only.insert_position(xmp.clone(), true);
        let factory = positions_factory().with_images(
            images
                .iter()
                .cloned()
                .zip([Ok(with_camera), Ok(added_only)])
                .collect(),
        );
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, _) = worker.read_positions(images.clone()).unwrap();
        let results = positions_chunk(&worker, id, (2, 2));
        assert_eq!(results[0].1, Ok((Some(xmp.clone()), true, Some(camera))));
        assert_eq!(results[1].1, Ok((Some(xmp), true, None)));
        positions_finished(&worker, id, false);
    }

    #[test]
    fn positions_read_queued_after_a_write_sees_the_new_position() {
        let journal = TempDir::new("positions-write-journal");
        let image = journal.path().join("a.jpg");
        let expected = position(PositionSource::Xmp);
        for processes in [1, 2] {
            let factory =
                positions_factory().with_images([(image.clone(), Ok(Metadata::new()))].into());
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let mut worker =
                MetadataWorker::start_with_backend(Arc::new(factory), Some(setup)).unwrap();
            let write = worker
                .write_edits(
                    image.clone(),
                    vec![Edit::Position {
                        position: Some(PositionEdit {
                            latitude: expected.latitude.clone(),
                            longitude: expected.longitude.clone(),
                            altitude: expected.altitude.clone(),
                        }),
                        keep_other: false,
                    }],
                )
                .unwrap();
            let (id, _) = worker.read_positions(vec![image.clone()]).unwrap();
            assert!(
                matches!(next_event(&worker), Event::EditsWritten { id, result: Ok(_), .. } if id == write)
            );
            assert_eq!(
                positions_chunk(&worker, id, (1, 1)),
                [(image.clone(), Ok((Some(expected.clone()), true, None)))]
            );
            positions_finished(&worker, id, false);
        }
    }

    fn capture_time(zone: ImageZone) -> ImageTime {
        ImageTime {
            year: 2026,
            month: 10,
            day: 27,
            hour: 15,
            minute: 28,
            second: 37,
            nanosecond: 250_000_000,
            zone,
        }
    }

    const NOTHING: TimeAndPosition = TimeAndPosition {
        capture_time: None,
        position: ImagePosition::Missing,
    };

    fn times_chunk(
        worker: &MetadataWorker,
        expected_id: RequestId,
        progress: (usize, usize),
    ) -> Vec<TimeAndPositionRead> {
        match next_event(worker) {
            Event::TimesAndPositionsRead {
                id,
                results,
                done,
                total,
            } => {
                assert_eq!(id, expected_id);
                assert_eq!((done, total), progress);
                results
            }
            other => panic!("expected a chunk of times and positions, got {other:?}"),
        }
    }

    fn times_finished(worker: &MetadataWorker, expected_id: RequestId, expected_cancelled: bool) {
        match next_event(worker) {
            Event::TimesAndPositionsFinished { id, cancelled } => {
                assert_eq!((id, cancelled), (expected_id, expected_cancelled));
            }
            other => panic!("expected the end of the read, got {other:?}"),
        }
    }

    fn empty_images(images: &[PathBuf]) -> HashMap<PathBuf, std::result::Result<Metadata, String>> {
        images
            .iter()
            .map(|path| (path.clone(), Ok(Metadata::new())))
            .collect()
    }

    /// Each image's own answer, with an unreadable image between two others.
    #[test]
    fn times_and_positions_are_answered_per_image_in_order() {
        let images: Vec<_> = ["d.jpg", "a.arw", "c.jpg", "b.arw", "e.jpg"]
            .map(PathBuf::from)
            .into();
        let mut camera = Metadata::new();
        camera.insert_position(position(PositionSource::Camera), false);
        let mut added = Metadata::new();
        added.insert_position(position(PositionSource::Xmp), true);
        let mut unusable = Metadata::new();
        unusable.set_has_xmp_gps(true);
        let factory = positions_factory()
            .with_images(
                images
                    .iter()
                    .cloned()
                    .zip([
                        Ok(camera),
                        Ok(added),
                        Err("unreadable image".into()),
                        Ok(unusable),
                        Ok(Metadata::new()),
                    ])
                    .collect(),
            )
            .with_capture_times(
                [
                    (images[0].clone(), capture_time(ImageZone::Minutes(-330))),
                    (images[1].clone(), capture_time(ImageZone::Missing)),
                    (images[3].clone(), capture_time(ImageZone::Unreadable)),
                ]
                .into(),
            );
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, _) = worker.read_times_and_positions(images.clone()).unwrap();
        let found = |origin| ImagePosition::Found {
            latitude: 59.5,
            longitude: 18.25,
            origin,
        };
        let answers = [
            Ok(TimeAndPosition {
                capture_time: Some(capture_time(ImageZone::Minutes(-330))),
                position: found(PositionOrigin::Camera),
            }),
            Ok(TimeAndPosition {
                capture_time: Some(capture_time(ImageZone::Missing)),
                position: found(PositionOrigin::Added),
            }),
            Err(crate::Error::ExifTool("unreadable image".into()).to_string()),
            Ok(TimeAndPosition {
                capture_time: Some(capture_time(ImageZone::Unreadable)),
                position: ImagePosition::Unusable,
            }),
            Ok(NOTHING),
        ];
        let expected: Vec<_> = images.into_iter().zip(answers).collect();
        assert_eq!(times_chunk(&worker, id, (5, 5)), expected);
        times_finished(&worker, id, false);
    }

    #[test]
    fn a_failed_batch_of_times_and_positions_fails_each_of_its_images() {
        let images = position_paths(120);
        let factory = positions_factory()
            .with_images(empty_images(&images))
            .with_failed_batch(images[50].clone());
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, _) = worker.read_times_and_positions(images.clone()).unwrap();
        let failure = crate::Error::ExifTool("fake backend: batch failed".into()).to_string();
        for (paths, done) in images.chunks(50).zip([50, 100, 120]) {
            let answer = if done == 100 {
                Err(failure.clone())
            } else {
                Ok(NOTHING)
            };
            let expected: Vec<_> = paths
                .iter()
                .map(|path| (path.clone(), answer.clone()))
                .collect();
            assert_eq!(times_chunk(&worker, id, (done, 120)), expected);
        }
        times_finished(&worker, id, false);
        let (empty_id, _) = worker.read_times_and_positions(Vec::new()).unwrap();
        times_finished(&worker, empty_id, false);
    }

    #[test]
    fn times_and_positions_report_a_failed_start_for_each_image() {
        let images = position_paths(2);
        let factory = positions_factory().with_start_error("no backend");
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, _) = worker.read_times_and_positions(images.clone()).unwrap();
        let results = times_chunk(&worker, id, (2, 2));
        assert_eq!(results.len(), images.len());
        for ((path, result), image) in results.iter().zip(&images) {
            assert_eq!(path, image);
            assert!(result.as_ref().unwrap_err().contains("no backend"));
        }
        times_finished(&worker, id, false);
    }

    #[test]
    fn cancelling_times_and_positions_discards_the_chunk_being_read() {
        let images = position_paths(120);
        let second_chunk = images[50].clone();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (resume_tx, resume_rx) = mpsc::channel();
        let resume_rx = Mutex::new(resume_rx);
        let factory = positions_factory()
            .with_images(empty_images(&images))
            .before_read(move |paths| {
                if paths.first() == Some(&second_chunk) {
                    entered_tx.send(()).unwrap();
                    resume_rx
                        .lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(10))
                        .expect("the test did not let the second chunk go on");
                }
            });
        let log = factory.log();
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        let (id, cancel) = worker.read_times_and_positions(images).unwrap();
        assert_eq!(times_chunk(&worker, id, (50, 120)).len(), 50);
        entered_rx
            .recv_timeout(Duration::from_secs(10))
            .expect("the read of the second chunk did not begin");
        cancel.cancel();
        resume_tx.send(()).unwrap();
        times_finished(&worker, id, true);
        assert_eq!(
            *log.lock().unwrap(),
            [
                "read_times_and_positions 0.jpg",
                "read_times_and_positions 50.jpg"
            ]
        );
    }

    #[test]
    fn times_and_positions_queued_after_a_write_see_the_new_position() {
        let journal = TempDir::new("times-write-journal");
        let image = journal.path().join("a.jpg");
        let written = position(PositionSource::Xmp);
        for processes in [1, 2] {
            let factory =
                positions_factory().with_images(empty_images(std::slice::from_ref(&image)));
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let mut worker =
                MetadataWorker::start_with_backend(Arc::new(factory), Some(setup)).unwrap();
            let write = worker
                .write_edits(
                    image.clone(),
                    vec![Edit::Position {
                        position: Some(PositionEdit {
                            latitude: written.latitude.clone(),
                            longitude: written.longitude.clone(),
                            altitude: None,
                        }),
                        keep_other: false,
                    }],
                )
                .unwrap();
            let (id, _) = worker
                .read_times_and_positions(vec![image.clone()])
                .unwrap();
            assert!(
                matches!(next_event(&worker), Event::EditsWritten { id, result: Ok(_), .. } if id == write)
            );
            let expected = TimeAndPosition {
                capture_time: None,
                position: ImagePosition::Found {
                    latitude: 59.5,
                    longitude: 18.25,
                    origin: PositionOrigin::Added,
                },
            };
            assert_eq!(
                times_chunk(&worker, id, (1, 1)),
                [(image.clone(), Ok(expected))]
            );
            times_finished(&worker, id, false);
        }
    }

    #[test]
    fn a_read_of_times_and_positions_keeps_the_delete_listing() {
        let request = Request::ReadTimesAndPositions {
            id: 1,
            images: Vec::new(),
            cancel: PositionsCancel::default(),
        };
        assert!(!Command::Run(request).invalidates_delete_listing());
    }

    #[test]
    fn filter_read_reports_start_errors_per_image_and_accepts_empty_requests() {
        let program = std::env::temp_dir().join(format!(
            "rawstride-metadata-missing-exiftool-{}",
            std::process::id()
        ));
        let mut worker = MetadataWorker::start_with(&program.to_string_lossy(), &[], None).unwrap();
        for images in [
            vec![PathBuf::from("a.jpg"), PathBuf::from("b.arw")],
            Vec::new(),
        ] {
            let id = worker.read_filter_values(images.clone()).unwrap();
            let Event::FilterValuesRead {
                id: received,
                values,
            } = next_event(&worker)
            else {
                panic!("expected filter values")
            };
            assert_eq!(id, received);
            assert_eq!(images.len(), values.len());
            for (image, (path, result)) in images.into_iter().zip(values) {
                assert_eq!(path, image);
                assert!(result.unwrap_err().contains("could not start"));
            }
        }
    }

    #[test]
    fn reports_exiftool_start_errors_asynchronously() {
        let journal = TempDir::new("start-errors-journal");
        let program = std::env::temp_dir().join(format!(
            "rawstride-metadata-missing-exiftool-{}",
            std::process::id()
        ));
        let mut worker = match MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(journal.path())),
        ) {
            Ok(worker) => worker,
            Err(error) => panic!("worker thread should start: {error}"),
        };
        let id = match worker.read_ratings(Vec::new()) {
            Ok(id) => id,
            Err(error) => panic!("request should be accepted: {error:?}"),
        };
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            match worker.try_recv() {
                Ok(Event::RatingsRead {
                    id: event_id,
                    result: Err(error),
                    ..
                }) => {
                    assert_eq!(event_id, id);
                    assert!(error.contains("could not start"));
                    break;
                }
                Ok(Event::RatingsRead { result: Ok(_), .. }) => {
                    panic!("missing ExifTool unexpectedly succeeded")
                }
                Ok(Event::RatingWritten { .. }) => panic!("unexpected write result"),
                #[cfg(windows)]
                Ok(
                    other @ (Event::FolderChanged { .. }
                    | Event::FolderChangeUndone { .. }
                    | Event::FolderDeleted { .. }),
                ) => {
                    panic!("unexpected event {other:?}")
                }
                Ok(
                    other @ (Event::MetadataRead { .. }
                    | Event::FocusPointRead { .. }
                    | Event::EditorCropRead { .. }
                    | Event::CameraDataRead { .. }
                    | Event::FilterValuesRead { .. }
                    | Event::PositionsRead { .. }
                    | Event::PositionsFinished { .. }
                    | Event::TimesAndPositionsRead { .. }
                    | Event::TimesAndPositionsFinished { .. }
                    | Event::CatalogValuesRead { .. }
                    | Event::OrientationWritten { .. }
                    | Event::CaptureTimeWritten { .. }
                    | Event::EditsWritten { .. }
                    | Event::Moved { .. }
                    | Event::MovedBack { .. }
                    | Event::DeletePrepared { .. }
                    | Event::Deleted { .. }),
                ) => {
                    panic!("unexpected event {other:?}")
                }
                Err(TryRecvError::Disconnected) => panic!("worker disconnected unexpectedly"),
                Err(TryRecvError::Empty) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryRecvError::Empty) => panic!("worker did not report startup failure"),
            }
        }
    }

    /// A failed read gives an `Err` result, no orientations (T230) and no capture times (T375).
    #[test]
    fn a_failed_read_gives_no_orientations() {
        let mut worker = start_without_exiftool("read-orientations", None);
        let id = worker
            .read_ratings(Vec::new())
            .expect("request should be accepted");
        match next_event(&worker) {
            Event::RatingsRead {
                id: event_id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } => {
                assert_eq!(event_id, id);
                assert!(result.is_err(), "a read without ExifTool should fail");
                assert!(orientations.is_empty());
                assert!(capture_times.is_empty());
                assert!(preserved_names.is_empty());
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    #[test]
    fn editor_crop_reads_answer_without_exiftool_in_both_worker_modes() {
        let folder = TempDir::new("editor-crop");
        let journal = TempDir::new("editor-crop-journal");
        let crop = r#"Sidecar = { Source = { Items = {
            { Name = "crop.tif", Settings = { Base = {
                CropActive = true, CropRect = { 0, 0, 0.5, 0.5 },
            } } },
        } } }"#;
        let malformed = "Sidecar = {";
        let inputs = [
            ("crop.tif", Some(crop)),
            ("absent.jpg", None),
            ("malformed.arw", Some(malformed)),
        ];
        let image_bytes = b"synthetic image bytes";
        for (name, sidecar) in inputs {
            std::fs::write(folder.path().join(name), image_bytes).unwrap();
            if let Some(text) = sidecar {
                std::fs::write(folder.path().join(format!("{name}.dop")), text).unwrap();
            }
        }

        let pooled_setup = WriteSetup {
            write_processes: 2,
            ..test_setup(journal.path())
        };
        for setup in [None, Some(pooled_setup)] {
            let mut worker = start_without_exiftool("editor-crop", setup);
            let requests = inputs.map(|(name, sidecar)| {
                let path = folder.path().join(name);
                let id = worker.read_editor_crop(path.clone()).unwrap();
                (id, path, sidecar)
            });
            for (id, path, sidecar) in requests {
                let Event::EditorCropRead {
                    id: event_id,
                    path: event_path,
                    result,
                } = next_event(&worker)
                else {
                    panic!("expected editor crop reply");
                };
                assert_eq!(event_id, id);
                assert_eq!(event_path, path);
                match sidecar {
                    None => assert_eq!(result, Ok(None)),
                    Some(text) if text == crop => assert_eq!(
                        result,
                        Ok(Some(EditorCrop {
                            rect: [0.0, 0.0, 0.5, 0.5],
                            horizon_degrees: 0.0,
                        }))
                    ),
                    Some(_) => assert!(result.is_err()),
                }
            }
        }

        for (name, sidecar) in inputs {
            assert_eq!(
                std::fs::read(folder.path().join(name)).unwrap(),
                image_bytes
            );
            let sibling = folder.path().join(format!("{name}.dop"));
            match sidecar {
                Some(text) => assert_eq!(std::fs::read(sibling).unwrap(), text.as_bytes()),
                None => assert!(!sibling.exists()),
            }
        }
    }

    // The fake ExifTool answers every command with "1 image files updated", which a safe write
    // cannot use (it reads the file as JSON first), so the two tests below drive the worker with
    // reads of a RAW that has a sidecar (owner's decision in T91).
    #[test]
    fn restarts_exiftool_after_it_exits() {
        let folder = TempDir::new("restart");
        let journal = TempDir::new("restart-journal");
        let raw = raw_with_sidecar(folder.path());
        // T94 (owner's decision): the worker asks `-ver` when it starts a process, so this fake
        // answers `-ver` and exits at the second other command.
        let (program, args) = fake_exiftool("exit-after-first-request");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, Some(test_setup(journal.path())))
                .expect("worker should start");
        let images = [raw];
        assert_eq!(read_result(&mut worker, &images), Ok(HashMap::new()));
        let failed = read_result(&mut worker, &images);
        assert!(failed.is_err(), "the crashed process must report an error");
        assert_eq!(
            read_result(&mut worker, &images),
            Ok(HashMap::new()),
            "a new process should serve the next request"
        );
    }

    #[test]
    fn retries_a_failed_start_with_the_next_request() {
        let folder = TempDir::new("retry");
        let journal = TempDir::new("retry-journal");
        let raw = raw_with_sidecar(folder.path());
        // A folder of its own, removed when the copy no longer runs.
        let install = TempDir::new("late-exiftool");
        let program = install
            .path()
            .join(format!("exiftool{}", std::env::consts::EXE_SUFFIX));
        let args = fake_args("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker = MetadataWorker::start_with(
            &program.to_string_lossy(),
            &args,
            Some(test_setup(journal.path())),
        )
        .expect("worker should start");
        let images = [raw];
        let first = read_result(&mut worker, &images);
        assert!(
            first.as_ref().is_err_and(|e| e.contains("could not start")),
            "{first:?}"
        );
        // "Install" ExifTool: the fake is a copy of this test binary.
        let exe = std::env::current_exe().expect("test binary path");
        std::fs::copy(&exe, &program).expect("copy fake ExifTool");
        assert_eq!(read_result(&mut worker, &images), Ok(HashMap::new()));
    }

    #[test]
    fn without_a_setup_a_rating_write_fails_and_writes_nothing() {
        let folder = TempDir::new("no-journal");
        let raw = folder.path().join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").expect("write the fake RAW");
        let (program, args) = fake_exiftool("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, None).expect("worker should start");

        assert_eq!(write_result(&mut worker, &raw), Err(WriteError::NoJournal));
        assert!(!folder.path().join("TN0001.xmp").exists());
    }

    #[test]
    fn without_a_setup_an_orientation_write_fails_and_writes_nothing() {
        let folder = TempDir::new("no-journal-orientation");
        let raw = folder.path().join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").expect("write the fake RAW");
        let (program, args) = fake_exiftool("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, None).expect("worker should start");

        assert_eq!(
            orientation_result(&mut worker, &raw, 6),
            Err(WriteError::NoJournal)
        );
        assert!(!folder.path().join("TN0001.xmp").exists());
    }

    #[test]
    fn without_a_setup_a_capture_time_write_fails_and_writes_nothing() {
        let folder = TempDir::new("no-journal-capture-time");
        let raw = folder.path().join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").expect("write the fake RAW");
        let (program, args) = fake_exiftool("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, None).expect("worker should start");

        assert_eq!(
            capture_time_result(&mut worker, &raw, &shift("2026:11:04 10:15:30", 3600)),
            Err(WriteError::NoJournal)
        );
        assert!(!folder.path().join("TN0001.xmp").exists());
        assert_eq!(
            std::fs::read(&raw).expect("read the RAW"),
            b"not really a raw file"
        );
    }

    #[test]
    fn a_capture_time_write_without_exiftool_is_other_with_the_start_error() {
        let folder = TempDir::new("no-exiftool-capture-time");
        let journal = TempDir::new("no-exiftool-capture-time-journal");
        let raw = raw_with_sidecar(folder.path());
        let mut worker = start_without_exiftool("capture-time", Some(test_setup(journal.path())));

        match capture_time_result(&mut worker, &raw, &shift("2026:11:04 10:15:30", 3600)) {
            Err(WriteError::Other(text)) => assert!(text.contains("could not start"), "{text}"),
            other => panic!("expected the start error, got {other:?}"),
        }
        assert_eq!(
            std::fs::read(folder.path().join("TN0001.xmp")).expect("read the sidecar"),
            b"<x:xmpmeta/>"
        );
    }

    #[test]
    fn without_a_setup_edits_fail_and_the_file_is_unchanged() {
        let folder = TempDir::new("no-journal-edits");
        let image = folder.path().join("bild.jpg");
        std::fs::write(&image, b"not really a jpeg").expect("write the fake JPEG");
        let (program, args) = fake_exiftool("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, None).expect("worker should start");

        assert_eq!(
            edits_result(
                &mut worker,
                &image,
                vec![set_text("photoshop:Headline", "Rubrik")]
            ),
            Err(WriteError::NoJournal)
        );
        assert_eq!(
            std::fs::read(&image).expect("read the file"),
            b"not really a jpeg"
        );
        assert_eq!(
            std::fs::read_dir(folder.path())
                .expect("read the folder")
                .count(),
            1
        );
    }

    #[test]
    fn without_a_setup_a_template_fails_and_the_file_is_unchanged() {
        let folder = TempDir::new("no-journal-template");
        let image = folder.path().join("bild.jpg");
        std::fs::write(&image, b"not really a jpeg").expect("write the fake JPEG");
        let (program, args) = fake_exiftool("normal");
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut worker =
            MetadataWorker::start_with(&program, &args, None).expect("worker should start");

        assert_eq!(
            template_result(&mut worker, &image, headline_template("Rubrik")),
            Err(WriteError::NoJournal)
        );
        assert_eq!(
            std::fs::read(&image).expect("read the file"),
            b"not really a jpeg"
        );
        assert_eq!(
            std::fs::read_dir(folder.path())
                .expect("read the folder")
                .count(),
            1
        );
    }

    /// Waits up to `limit` for the first start's result of `worker`.
    fn wait_for_version(
        worker: &MetadataWorker,
        limit: Duration,
    ) -> Option<std::result::Result<ToolVersion, String>> {
        let deadline = Instant::now() + limit;
        loop {
            if let Some(version) = worker.exiftool_version() {
                return Some(version);
            }
            if Instant::now() >= deadline {
                return None;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn interrupt_ends_a_low_priority_process_waiting_for_a_ready_marker() {
        use crate::test_support::{LOG_PREFIX, SLOW_MARKER};

        let folder = TempDir::new("interrupt-read");
        let log = folder.path().join("requests.txt");
        let (program, mut args) = fake_exiftool("hang-request");
        args.push(format!("{LOG_PREFIX}{}", log.display()));
        let args: Vec<_> = args.iter().map(String::as_str).collect();
        let mut worker = MetadataWorker::start_interruptible(
            ExifToolFactory::new(&program, &args).low_priority(),
        )
        .unwrap();
        let limit = Duration::from_secs(5);
        let version = wait_for_version(&worker, limit);
        assert_eq!(
            version,
            Some(Ok(crate::MIN_EXIFTOOL_VERSION)),
            "the first start's version within {limit:?} (None: the wait ran out)"
        );
        let image = folder.path().join(format!("{SLOW_MARKER}.jpg"));
        std::fs::write(&image, b"synthetic image").unwrap();
        let id = worker.read_catalog_values(vec![image.clone()]).unwrap();
        let deadline = Instant::now() + limit;
        while !std::fs::read_to_string(&log).is_ok_and(|text| text.contains(SLOW_MARKER)) {
            assert!(
                Instant::now() < deadline,
                "ExifTool did not receive the request"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let early = worker.try_recv();
        assert!(
            matches!(early, Err(TryRecvError::Empty)),
            "an event came while ExifTool held the request, before the interrupt: {early:?}"
        );
        worker.interrupt_low_priority().unwrap();
        let interrupted = worker.events.recv_timeout(limit);
        assert!(
            matches!(
                &interrupted,
                Ok(Event::CatalogValuesRead { id: reply, values: Err(_) }) if *reply == id
            ),
            "the interrupted read's failed reply within {limit:?}: {interrupted:?}"
        );
        let id = worker.read_catalog_values(vec![image]).unwrap();
        let stopped = worker.events.recv_timeout(limit);
        assert!(
            matches!(
                &stopped,
                Ok(Event::CatalogValuesRead { id: reply, values: Err(error) })
                    if *reply == id && error.contains("The ExifTool worker was stopped.")
            ),
            "the next read's \"worker was stopped\" reply within {limit:?}: {stopped:?}"
        );
    }

    #[test]
    fn a_factory_supplies_the_worker_and_its_write_pool() {
        let journal = TempDir::new("backend-factory-journal");
        let path = journal.path().join("photo.jpg");
        let version = ToolVersion {
            major: 13,
            minor: 64,
        };
        for (processes, expected_starts) in [(1, 1), (4, 2)] {
            let factory = FakeFactory::new(Ok(version));
            let starts = factory.starts();
            let log = factory.log();
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), Some(setup))
                .expect("worker should start");
            assert_eq!(
                wait_for_version(&worker, Duration::from_secs(10)),
                Some(Ok(version)),
            );
            assert_eq!(starts.load(Ordering::Relaxed), 1);

            let id = worker.read_ratings(vec![path.clone()]).unwrap();
            let Event::RatingsRead {
                id: event_id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } = next_event(&worker)
            else {
                panic!("expected a RatingsRead event");
            };
            assert_eq!(event_id, id);
            assert_eq!(result, Ok(HashMap::new()));
            assert!(orientations.is_empty());
            assert!(capture_times.is_empty());
            assert!(preserved_names.is_empty());

            assert_eq!(
                write_result(&mut worker, &path),
                Err(WriteError::Other(
                    "ExifTool: fake backend: write_rating_safely".into(),
                )),
            );
            assert_eq!(
                starts.load(Ordering::Relaxed),
                expected_starts,
                "{processes} processes"
            );
            assert_eq!(
                log.lock().unwrap().as_slice(),
                [
                    "read_folder_values photo.jpg",
                    "write_rating_safely photo.jpg",
                ],
            );
            assert_eq!(worker.exiftool_version(), Some(Ok(version)));
        }
    }

    #[test]
    fn an_old_backend_refuses_writes_but_the_worker_still_reads() {
        let journal = TempDir::new("backend-factory-old-journal");
        let path = journal.path().join("photo.jpg");
        let version = ToolVersion {
            major: 13,
            minor: 0,
        };
        for processes in [1, 4] {
            let factory = FakeFactory::new(Ok(version));
            let log = factory.log();
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), Some(setup))
                .expect("worker should start");
            assert_eq!(
                wait_for_version(&worker, Duration::from_secs(10)),
                Some(Ok(version)),
            );
            assert_eq!(
                write_result(&mut worker, &path),
                Err(WriteError::ExifToolTooOld),
            );
            assert_eq!(
                read_result(&mut worker, std::slice::from_ref(&path)),
                Ok(HashMap::new()),
            );
            assert_eq!(
                log.lock().unwrap().as_slice(),
                ["read_folder_values photo.jpg"]
            );
        }
    }

    #[test]
    fn a_read_retries_a_failed_backend_start_and_reports_the_error() {
        let factory = FakeFactory::new(Ok(ToolVersion {
            major: 13,
            minor: 64,
        }))
        .with_start_error("text");
        let starts = factory.starts();
        let log = factory.log();
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None)
            .expect("worker should start");
        assert_eq!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Err("I/O error: text".into())),
        );
        assert_eq!(starts.load(Ordering::Relaxed), 1);

        assert_eq!(
            read_result(&mut worker, &[PathBuf::from("photo.jpg")]),
            Err("I/O error: text".into()),
        );
        assert_eq!(starts.load(Ordering::Relaxed), 2);
        assert!(log.lock().unwrap().is_empty());
    }

    /// A rating and an orientation have no report of their own: the answer itself names the file
    /// that keeps another program's version.
    #[test]
    fn a_kept_version_is_in_the_answer_of_a_rating_and_an_orientation() {
        let journal = TempDir::new("kept-version-journal");
        let kept = PathBuf::from("TN0001.pwbak-1.xmp");
        let factory = FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_kept(kept.clone());
        let mut worker =
            MetadataWorker::start_with_backend(Arc::new(factory), Some(test_setup(journal.path())))
                .expect("worker should start");
        let raw = PathBuf::from("TN0001.ARW");
        worker
            .write_rating(raw.clone(), RatingChange::of_stars(Some(3)))
            .expect("request should be accepted");
        worker
            .write_orientation(raw, 6)
            .expect("request should be accepted");
        for _ in 0..2 {
            match next_event(&worker) {
                Event::RatingWritten {
                    result, kept: name, ..
                }
                | Event::OrientationWritten {
                    result, kept: name, ..
                } => {
                    assert_eq!(result, Ok(()));
                    assert_eq!(name.as_ref(), Some(&kept));
                }
                other => panic!("unexpected event {other:?}"),
            }
        }
    }

    /// Sends the five writes of `path`, one of each kind, and gives their numbers.
    fn send_every_write(worker: &mut MetadataWorker, path: &Path) -> [RequestId; 5] {
        let path = || path.to_path_buf();
        let time = shift("2026:07:15 12:00:00", 3600);
        [
            worker.write_rating(path(), RatingChange::of_stars(Some(3))),
            worker.write_orientation(path(), 6),
            worker.write_capture_time(path(), time),
            worker.write_edits(path(), vec![set_text("photoshop:City", "Lund")]),
            worker.apply_template(path(), headline_template("Lund")),
        ]
        .map(|sent| sent.expect("request should be accepted"))
    }

    /// The number of a write's answer, whether it met another program and whether it succeeded.
    fn met(event: &Event) -> (RequestId, bool, bool) {
        match event {
            Event::RatingWritten {
                id,
                met_other,
                result,
                ..
            }
            | Event::OrientationWritten {
                id,
                met_other,
                result,
                ..
            } => (*id, *met_other, result.is_ok()),
            Event::CaptureTimeWritten {
                id,
                met_other,
                result,
                ..
            } => (*id, *met_other, result.is_ok()),
            Event::EditsWritten {
                id,
                met_other,
                result,
                ..
            } => (*id, *met_other, result.is_ok()),
            other => panic!("expected a write's answer, got {other:?}"),
        }
    }

    /// Every kind of write says whether it met another program's change of the sidecar (ADR 0032
    /// Q-E25, T710), whatever its answer is, and the next write's answer does not carry it.
    #[test]
    fn every_write_says_whether_it_met_another_program() {
        let raw = PathBuf::from("TN0001.ARW");
        let target = || crate::sidecar_path(&raw);
        let error = |meanwhile| SafeWriteError {
            file: target(),
            stage: Stage::Replace,
            original: OriginalState::Intact,
            reason: "the reason".into(),
            locked: false,
            meanwhile,
            left_over: false,
        };
        let written = Ok(WriteReport::Written { target: target() });
        let kept = Ok(WriteReport::WrittenAndKept {
            target: target(),
            kept: "TN0001.pwbak-1.xmp".into(),
        });
        let cases = [
            ("written", false, written.clone(), false),
            ("unchanged", false, Ok(WriteReport::Unchanged), false),
            ("failed", false, Err(error(None)), false),
            ("kept", false, kept.clone(), true),
            ("changed", false, Err(error(Some(Meanwhile::Changed))), true),
            ("removed", false, Err(error(Some(Meanwhile::Removed))), true),
            ("over, written", true, written.clone(), true),
            ("over, unchanged", true, Ok(WriteReport::Unchanged), true),
            ("over, failed", true, Err(error(None)), true),
            ("over, kept", true, kept, true),
            (
                "over, changed",
                true,
                Err(error(Some(Meanwhile::Changed))),
                true,
            ),
        ];
        let journal = TempDir::new("met-other-journal");
        for processes in [1, 2] {
            for (name, started_over, result, expected) in cases.clone() {
                let succeeds = result.is_ok();
                // Each write of the round has the outcome, and each of the next round is ordinary.
                let writes = [
                    FakeWrite {
                        started_over,
                        note: None,
                        result,
                    },
                    FakeWrite {
                        started_over: false,
                        note: None,
                        result: written.clone(),
                    },
                ];
                let writes = writes.into_iter().flat_map(|write| vec![write; 5]);
                let factory = FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_writes(writes);
                let notes_taken = factory.notes_taken();
                let mut setup = test_setup(journal.path());
                setup.write_processes = processes;
                let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), Some(setup))
                    .expect("worker should start");
                for (expected, succeeds) in [(expected, succeeds), (false, true)] {
                    for id in send_every_write(&mut worker, &raw) {
                        assert_eq!(
                            met(&next_event(&worker)),
                            (id, expected, succeeds),
                            "{name}, {processes} processes"
                        );
                    }
                }
                // How each write was made is taken too, also when it failed (T728).
                let taken = notes_taken.load(Ordering::Relaxed);
                assert_eq!(taken, 10, "{name}, {processes} processes");
            }
        }
    }

    /// The note of a new start is gone with the answer of the write itself, also when that one and
    /// an ordinary one take turns.
    #[test]
    fn an_ordinary_write_between_two_new_starts_met_nobody() {
        let raw = PathBuf::from("TN0001.ARW");
        let writes = [true, false, true, false, true].map(|started_over| FakeWrite {
            started_over,
            note: None,
            result: Ok(WriteReport::Unchanged),
        });
        let journal = TempDir::new("met-other-turns-journal");
        let factory = FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_writes(writes);
        let mut worker =
            MetadataWorker::start_with_backend(Arc::new(factory), Some(test_setup(journal.path())))
                .expect("worker should start");
        let ids = send_every_write(&mut worker, &raw);
        let answers = ids.map(|_| met(&next_event(&worker)));
        let expected = [true, false, true, false, true];
        assert_eq!(
            answers.map(|(id, met, _)| (id, met)),
            std::array::from_fn(|index| (ids[index], expected[index]))
        );
    }

    /// Each write's answer carries its own note (T730), and the next one's does not carry it, with one
    /// process and with several. The writes of one image are made in their order.
    #[test]
    fn every_write_answers_with_its_own_note() {
        let raw = PathBuf::from("TN0001.ARW");
        let note = |number: usize| WriteNote {
            writer: Some(SidecarWriter::ExifTool),
            refusal: Some(RefusalReason::Copy(number.to_string())),
            report: Report::default(),
        };
        let notes: Vec<_> = (0..15)
            .map(|number| (number % 3 != 1).then(|| note(number)))
            .collect();
        let journal = TempDir::new("notes-journal");
        for processes in [1, 2] {
            let writes = notes.iter().map(|note| FakeWrite {
                started_over: false,
                note: note.clone(),
                result: Ok(WriteReport::Unchanged),
            });
            let factory = FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_writes(writes);
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), Some(setup))
                .expect("worker should start");
            let mut notes = notes.iter();
            for _ in 0..3 {
                for sent in send_every_write(&mut worker, &raw) {
                    let (id, note) = match next_event(&worker) {
                        Event::RatingWritten { id, note, .. }
                        | Event::OrientationWritten { id, note, .. }
                        | Event::CaptureTimeWritten { id, note, .. }
                        | Event::EditsWritten { id, note, .. } => (id, note),
                        other => panic!("expected a write's answer, got {other:?}"),
                    };
                    assert_eq!(id, sent, "{processes} processes");
                    assert_eq!(&note, notes.next().unwrap(), "{processes} processes");
                }
            }
        }
    }

    /// A write that never reached a backend met nobody.
    #[test]
    fn a_write_without_a_journal_or_a_backend_met_nobody() {
        let raw = PathBuf::from("TN0001.ARW");
        let journal = TempDir::new("met-nobody-journal");
        let started = |setup| {
            let factory =
                FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_start_error("no start");
            MetadataWorker::start_with_backend(Arc::new(factory), setup).unwrap()
        };
        for mut worker in [started(None), started(Some(test_setup(journal.path())))] {
            for id in send_every_write(&mut worker, &raw) {
                assert_eq!(met(&next_event(&worker)), (id, false, false));
            }
        }
    }

    /// The read of an image again has its own request, so that its failure is told from an image
    /// without a rating; the answer is a read's.
    #[test]
    fn an_image_read_again_answers_with_its_values_or_the_failure() {
        let raw = PathBuf::from("TN0001.ARW");
        let rating = Rating {
            stars: Some(4),
            label: Some("Red".into()),
        };
        let values = FolderValues {
            ratings: HashMap::from([(raw.clone(), rating)]),
            orientations: HashMap::from([(raw.clone(), 6)]),
            capture_times: HashMap::from([(raw.clone(), "2026:07:15 12:00:00".into())]),
            preserved_names: HashMap::from([(raw.clone(), "TN0001.ARW".into())]),
        };
        for again in [Ok(values), Err("no values".to_string())] {
            let factory =
                FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_read_again(again.clone());
            let log = factory.log();
            let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
            let sent = worker
                .read_rating_again(raw.clone())
                .expect("request should be accepted");
            let Event::RatingsRead {
                id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } = next_event(&worker)
            else {
                panic!("expected a read's answer");
            };
            assert_eq!(id, sent);
            let error = result.as_ref().err().cloned();
            let read = FolderValues {
                ratings: result.unwrap_or_default(),
                orientations,
                capture_times,
                preserved_names,
            };
            assert_eq!(read, again.clone().unwrap_or_default());
            assert_eq!(error, again.err().map(|text| format!("ExifTool: {text}")));
            assert_eq!(
                log.lock().unwrap().as_slice(),
                ["read_values_again TN0001.ARW"]
            );
        }

        // Without a backend it has failed too.
        let factory =
            FakeFactory::new(Ok(crate::MIN_EXIFTOOL_VERSION)).with_start_error("no start");
        let mut worker = MetadataWorker::start_with_backend(Arc::new(factory), None).unwrap();
        worker.read_rating_again(raw).unwrap();
        assert!(matches!(
            next_event(&worker),
            Event::RatingsRead { result: Err(_), .. }
        ));
    }

    /// A worker with a fake ExifTool that answers `-ver` with `answer`, and a journal in `journal`.
    fn start_with_version(answer: &str, journal: &Path) -> MetadataWorker {
        let (program, args) = fake_exiftool(&format!("version={answer}"));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        MetadataWorker::start_with(&program, &args, Some(test_setup(journal)))
            .expect("worker should start")
    }

    #[test]
    fn the_version_is_known_without_any_request() {
        let journal = TempDir::new("version-new-journal");
        let worker = start_with_version("13.59", journal.path());
        assert_eq!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(ToolVersion {
                major: 13,
                minor: 59
            }))
        );
    }

    #[test]
    fn an_old_exiftool_refuses_rating_writes_but_reads() {
        let folder = TempDir::new("version-old");
        let journal = TempDir::new("version-old-journal");
        let raw = raw_with_sidecar(folder.path());
        let sidecar = folder.path().join("TN0001.xmp");
        let mut worker = start_with_version("12.40", journal.path());
        assert_eq!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(ToolVersion {
                major: 12,
                minor: 40
            }))
        );

        assert_eq!(
            write_result(&mut worker, &raw),
            Err(WriteError::ExifToolTooOld)
        );
        assert_eq!(
            std::fs::read(&sidecar).expect("read the sidecar"),
            b"<x:xmpmeta/>"
        );
        assert_eq!(
            read_result(&mut worker, std::slice::from_ref(&raw)),
            Ok(HashMap::new())
        );
    }

    #[test]
    fn an_old_exiftool_refuses_orientation_writes() {
        let folder = TempDir::new("version-old-orientation");
        let journal = TempDir::new("version-old-orientation-journal");
        let raw = raw_with_sidecar(folder.path());
        let sidecar = folder.path().join("TN0001.xmp");
        let mut worker = start_with_version("12.40", journal.path());
        assert!(matches!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(_))
        ));

        assert_eq!(
            orientation_result(&mut worker, &raw, 6),
            Err(WriteError::ExifToolTooOld)
        );
        assert_eq!(
            std::fs::read(&sidecar).expect("read the sidecar"),
            b"<x:xmpmeta/>"
        );
    }

    #[test]
    fn an_old_exiftool_refuses_capture_time_writes() {
        let folder = TempDir::new("version-old-capture-time");
        let journal = TempDir::new("version-old-capture-time-journal");
        let raw = raw_with_sidecar(folder.path());
        let sidecar = folder.path().join("TN0001.xmp");
        let mut worker = start_with_version("12.40", journal.path());
        assert!(matches!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(_))
        ));

        assert_eq!(
            capture_time_result(&mut worker, &raw, &shift("2026:11:04 10:15:30", 3600)),
            Err(WriteError::ExifToolTooOld)
        );
        assert_eq!(
            std::fs::read(&sidecar).expect("read the sidecar"),
            b"<x:xmpmeta/>"
        );
    }

    #[test]
    fn an_old_exiftool_refuses_edits_with_the_typed_kind() {
        let folder = TempDir::new("version-old-edits");
        let journal = TempDir::new("version-old-edits-journal");
        let image = folder.path().join("bild.jpg");
        std::fs::write(&image, b"not really a jpeg").expect("write the fake JPEG");
        let mut worker = start_with_version("12.40", journal.path());
        assert!(matches!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(_))
        ));

        let result = edits_result(
            &mut worker,
            &image,
            vec![set_text("photoshop:Headline", "Headline")],
        );
        assert_eq!(result, Err(WriteError::ExifToolTooOld));
        assert_eq!(
            result.err().map(|error| error.to_string()).as_deref(),
            Some(EXIFTOOL_TOO_OLD)
        );
        assert_eq!(
            std::fs::read(&image).expect("read the file"),
            b"not really a jpeg"
        );
    }

    #[test]
    fn an_old_exiftool_refuses_a_template_with_the_typed_kind() {
        let folder = TempDir::new("version-old-template");
        let journal = TempDir::new("version-old-template-journal");
        let image = folder.path().join("bild.jpg");
        std::fs::write(&image, b"not really a jpeg").expect("write the fake JPEG");
        let mut worker = start_with_version("12.40", journal.path());
        assert!(matches!(
            wait_for_version(&worker, Duration::from_secs(10)),
            Some(Ok(_))
        ));

        let result = template_result(&mut worker, &image, headline_template("Headline"));
        assert_eq!(result, Err(WriteError::ExifToolTooOld));
        assert_eq!(
            result.err().map(|error| error.to_string()).as_deref(),
            Some(EXIFTOOL_TOO_OLD)
        );
        assert_eq!(
            std::fs::read(&image).expect("read the file"),
            b"not really a jpeg"
        );
    }

    #[test]
    fn an_unreadable_version_counts_as_too_old() {
        let folder = TempDir::new("version-abc");
        let journal = TempDir::new("version-abc-journal");
        let raw = raw_with_sidecar(folder.path());
        let mut worker = start_with_version("abc", journal.path());
        match wait_for_version(&worker, Duration::from_secs(10)) {
            Some(Err(error)) => assert_eq!(error, "ExifTool: unreadable ExifTool version: abc"),
            other => panic!("expected an unreadable version, got {other:?}"),
        }

        assert_eq!(
            write_result(&mut worker, &raw),
            Err(WriteError::ExifToolTooOld)
        );
        assert_eq!(
            read_result(&mut worker, std::slice::from_ref(&raw)),
            Ok(HashMap::new())
        );
    }

    #[test]
    fn a_missing_program_gives_the_start_error_as_the_version() {
        let journal = TempDir::new("version-missing-journal");
        let program = std::env::temp_dir().join(format!(
            "rawstride-metadata-no-exiftool-version-{}",
            std::process::id()
        ));
        let worker = MetadataWorker::start_with(
            &program.to_string_lossy(),
            &[],
            Some(test_setup(journal.path())),
        )
        .expect("worker thread should start");
        match wait_for_version(&worker, Duration::from_secs(10)) {
            Some(Err(error)) => assert!(error.contains("could not start"), "{error}"),
            other => panic!("expected the start error, got {other:?}"),
        }
    }

    /// An image check that records the paths given to `release` (T170) and, in a second list,
    /// those given to `release_for_move` (T177).
    #[derive(Clone, Default)]
    struct RecordingCheck(
        Arc<std::sync::Mutex<Vec<PathBuf>>>,
        Arc<std::sync::Mutex<Vec<PathBuf>>>,
    );

    impl RecordingCheck {
        fn released(&self) -> Vec<PathBuf> {
            self.0.lock().expect("the recorded paths").clone()
        }

        fn released_for_move(&self) -> Vec<PathBuf> {
            self.1.lock().expect("the recorded paths").clone()
        }
    }

    impl ImageCheck for RecordingCheck {
        fn release(&self, image: &Path) {
            self.0
                .lock()
                .expect("the recorded paths")
                .push(image.to_path_buf());
        }

        fn release_for_move(&self, image: &Path) {
            self.1
                .lock()
                .expect("the recorded paths")
                .push(image.to_path_buf());
        }

        fn check_copy(
            &self,
            _original: &Path,
            _copy: &Path,
            _kind: crate::reconcile::FileKind,
        ) -> std::result::Result<(), String> {
            Ok(())
        }
    }

    /// A worker whose ExifTool program is missing (T170: a move does not need ExifTool).
    fn start_without_exiftool(name: &str, setup: Option<WriteSetup>) -> MetadataWorker {
        let program = std::env::temp_dir().join(format!(
            "rawstride-metadata-no-exiftool-{name}-{}",
            std::process::id()
        ));
        MetadataWorker::start_with(&program.to_string_lossy(), &[], setup)
            .expect("worker thread should start")
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_string()).collect()
    }

    /// Moves `image` into `target` through the worker, with ARW and JPG as image extensions and
    /// no suffixes.
    fn move_result(
        worker: &mut MetadataWorker,
        image: &Path,
        target: &Path,
    ) -> std::result::Result<Vec<Moved>, String> {
        let id = worker
            .move_image(
                image.to_path_buf(),
                target.to_path_buf(),
                strings(&["ARW", "jpg"]),
                Vec::new(),
            )
            .expect("request should be accepted");
        match next_event(worker) {
            Event::Moved {
                id: event_id,
                image: event_image,
                result,
            } => {
                assert_eq!(event_id, id);
                assert_eq!(event_image, image);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Moves the files of `moved` back through the worker.
    fn move_back_result(
        worker: &mut MetadataWorker,
        moved: &[Moved],
    ) -> std::result::Result<(), String> {
        let id = worker
            .move_back(moved.to_vec())
            .expect("request should be accepted");
        match next_event(worker) {
            Event::MovedBack {
                id: event_id,
                moved: event_moved,
                result,
            } => {
                assert_eq!(event_id, id);
                assert_eq!(event_moved, moved);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// The names of the entries in `folder`, sorted.
    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .expect("read the folder")
            .map(|entry| {
                entry
                    .expect("folder entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }

    #[test]
    fn move_image_moves_the_image_and_its_sidecar_and_releases_the_image() {
        let folder = TempDir::new("move");
        let journal = TempDir::new("move-journal");
        let raw = raw_with_sidecar(folder.path());
        let target = folder.path().join("_rejected");
        let check = RecordingCheck::default();
        let mut worker = start_without_exiftool(
            "move",
            Some(setup_with(journal.path(), Arc::new(check.clone()))),
        );

        let moved = move_result(&mut worker, &raw, &target).expect("the move should succeed");

        assert_eq!(
            moved,
            vec![
                Moved {
                    from: raw.clone(),
                    to: target.join("TN0001.ARW"),
                },
                Moved {
                    from: folder.path().join("TN0001.xmp"),
                    to: target.join("TN0001.xmp"),
                },
            ]
        );
        assert_eq!(names(&target), ["TN0001.ARW", "TN0001.xmp"]);
        assert_eq!(names(folder.path()), ["_rejected"]);
        assert_eq!(check.released_for_move(), vec![raw]);
        assert!(check.released().is_empty());
    }

    #[test]
    fn a_move_sent_after_a_rating_write_is_answered_after_it() {
        let folder = TempDir::new("move-order");
        let journal = TempDir::new("move-order-journal");
        let raw = raw_with_sidecar(folder.path());
        let target = folder.path().join("_rejected");
        let mut worker = start_without_exiftool("move-order", Some(test_setup(journal.path())));

        let write = worker
            .write_rating(raw.clone(), RatingChange::of_stars(Some(1)))
            .expect("request should be accepted");
        let moving = worker
            .move_image(raw, target, strings(&["arw"]), Vec::new())
            .expect("request should be accepted");

        match next_event(&worker) {
            Event::RatingWritten { id, .. } => assert_eq!(id, write),
            other => panic!("expected the rating write first, got {other:?}"),
        }
        match next_event(&worker) {
            Event::Moved { id, result, .. } => {
                assert_eq!(id, moving);
                assert!(result.is_ok(), "{result:?}");
            }
            other => panic!("expected the move second, got {other:?}"),
        }
    }

    #[test]
    fn a_failing_move_names_the_file_and_moves_nothing() {
        let folder = TempDir::new("move-fails");
        let journal = TempDir::new("move-fails-journal");
        let raw = raw_with_sidecar(folder.path());
        let target = folder.path().join("_rejected");
        std::fs::create_dir(&target).expect("create the target");
        std::fs::write(target.join("TN0001.xmp"), b"already here").expect("write the taken name");
        let mut worker = start_without_exiftool("move-fails", Some(test_setup(journal.path())));

        let result = move_result(&mut worker, &raw, &target);

        let error = result.expect_err("the move should fail");
        assert!(error.contains("TN0001.xmp"), "{error}");
        assert_eq!(names(&target), ["TN0001.xmp"]);
        assert_eq!(
            std::fs::read(target.join("TN0001.xmp")).expect("read the taken name"),
            b"already here"
        );
        assert_eq!(
            names(folder.path()),
            ["TN0001.ARW", "TN0001.xmp", "_rejected"]
        );
    }

    #[test]
    fn move_back_returns_the_files() {
        let folder = TempDir::new("move-back");
        let journal = TempDir::new("move-back-journal");
        let raw = raw_with_sidecar(folder.path());
        let target = folder.path().join("_rejected");
        let check = RecordingCheck::default();
        let mut worker = start_without_exiftool(
            "move-back",
            Some(setup_with(journal.path(), Arc::new(check.clone()))),
        );
        let moved = move_result(&mut worker, &raw, &target).expect("the move should succeed");

        assert_eq!(move_back_result(&mut worker, &moved), Ok(()));

        assert_eq!(
            names(folder.path()),
            ["TN0001.ARW", "TN0001.xmp", "_rejected"]
        );
        assert_eq!(names(&target), Vec::<String>::new());
        let mut released = vec![raw];
        released.extend(moved.iter().map(|m| m.to.clone()));
        assert_eq!(check.released_for_move(), released);
        assert!(check.released().is_empty());
    }

    #[test]
    fn the_image_is_released_even_when_its_extension_is_not_listed() {
        let folder = TempDir::new("move-unlisted");
        let journal = TempDir::new("move-unlisted-journal");
        let image = folder.path().join("TN0001.tiff");
        std::fs::write(&image, b"image").expect("write the image");
        let target = folder.path().join("_rejected");
        let check = RecordingCheck::default();
        let mut worker = start_without_exiftool(
            "move-unlisted",
            Some(setup_with(journal.path(), Arc::new(check.clone()))),
        );

        move_result(&mut worker, &image, &target).expect("the move should succeed");

        assert_eq!(check.released_for_move(), vec![image]);
        assert!(check.released().is_empty());
        assert_eq!(names(&target), ["TN0001.tiff"]);
    }

    #[test]
    fn a_missing_image_fails_with_its_name() {
        let folder = TempDir::new("move-missing");
        let journal = TempDir::new("move-missing-journal");
        let image = folder.path().join("TN0009.ARW");
        let target = folder.path().join("_rejected");
        let mut worker = start_without_exiftool("move-missing", Some(test_setup(journal.path())));

        let error = move_result(&mut worker, &image, &target).expect_err("the move should fail");

        assert!(error.starts_with("Could not move TN0009.ARW: "), "{error}");
        assert!(!target.exists());
    }

    #[test]
    fn without_a_setup_moves_fail_and_nothing_moves() {
        let folder = TempDir::new("move-no-journal");
        let raw = raw_with_sidecar(folder.path());
        let target = folder.path().join("_rejected");
        std::fs::create_dir(&target).expect("create the target");
        let moved_file = target.join("TN0002.ARW");
        std::fs::write(&moved_file, b"moved earlier").expect("write the moved file");
        let mut worker = start_without_exiftool("move-no-journal", None);

        assert_eq!(
            move_result(&mut worker, &raw, &target),
            Err(NO_JOURNAL.to_string())
        );
        let back = [Moved {
            from: folder.path().join("TN0002.ARW"),
            to: moved_file,
        }];
        assert_eq!(
            move_back_result(&mut worker, &back),
            Err(NO_JOURNAL.to_string())
        );

        assert_eq!(
            names(folder.path()),
            ["TN0001.ARW", "TN0001.xmp", "_rejected"]
        );
        assert_eq!(names(&target), ["TN0002.ARW"]);
    }

    /// Finds the groups of `images` through the worker (T186), with ARW and JPG as image
    /// extensions and `dop` as the suffix.
    fn prepare_result(worker: &mut MetadataWorker, images: &[PathBuf]) -> Vec<PreparedDelete> {
        let id = worker
            .prepare_delete(images.to_vec(), strings(&["arw", "jpg"]), strings(&["dop"]))
            .expect("request should be accepted");
        match next_event(worker) {
            Event::DeletePrepared {
                id: event_id,
                images,
            } => {
                assert_eq!(event_id, id);
                images
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Deletes `image` through the worker (T186), with ARW and JPG as image extensions and `dop`
    /// as the suffix.
    fn delete_result(
        worker: &mut MetadataWorker,
        image: &Path,
    ) -> std::result::Result<Vec<PathBuf>, DeleteError> {
        let id = worker
            .delete_image(
                image.to_path_buf(),
                strings(&["arw", "jpg"]),
                strings(&["dop"]),
            )
            .expect("request should be accepted");
        match next_event(worker) {
            Event::Deleted {
                id: event_id,
                image: event_image,
                result,
            } => {
                assert_eq!(event_id, id);
                assert_eq!(event_image, image);
                result
            }
            other => panic!("unexpected event {other:?}"),
        }
    }

    /// Writes `name` in `folder` with its own name as its content and returns its path.
    fn file_in(folder: &Path, name: &str) -> PathBuf {
        let path = folder.join(name);
        std::fs::write(&path, name.as_bytes()).expect("write the file");
        path
    }

    /// The total size of `files`.
    fn size_of(files: &[PathBuf]) -> u64 {
        files
            .iter()
            .map(|file| std::fs::metadata(file).expect("the file's metadata").len())
            .sum()
    }

    #[test]
    fn without_a_setup_delete_image_fails_and_nothing_is_deleted() {
        let folder = TempDir::new("delete-no-journal");
        let raw = file_in(folder.path(), "TN0001.ARW");
        let dop = file_in(folder.path(), "TN0001.ARW.dop");
        let mut worker = start_without_exiftool("delete-no-journal", None);

        assert_eq!(
            delete_result(&mut worker, &raw),
            Err(DeleteError {
                file: raw.clone(),
                reason: DeleteRefusal::Failed(NO_JOURNAL.to_string()),
                left: Vec::new(),
                deleted: Vec::new(),
            })
        );
        assert!(raw.is_file() && dop.is_file());
    }

    #[cfg(windows)]
    mod folders {
        use super::*;
        use FolderAction::{MoveTo, Rename};
        use FolderChangeKind::{Move, Rename as Renamed};
        use std::fs;

        fn populate(path: &Path, file: &str) {
            fs::create_dir_all(path).unwrap();
            file_in(path, file);
        }

        fn intact(path: &Path, file: &str) {
            assert_eq!(names(path), [file]);
            assert_eq!(fs::read(path.join(file)).unwrap(), file.as_bytes());
        }

        pub(super) fn answer(worker: &MetadataWorker, id: RequestId) -> Event {
            worker
                .events
                .recv_timeout(Duration::from_secs(10))
                .unwrap_or_else(|e| panic!("waiting for request {id}, event channel: {e:?}"))
        }

        type Destination = std::result::Result<PathBuf, Refusal>;

        fn change(worker: &mut MetadataWorker, folder: &Path, action: FolderAction) -> Destination {
            let id = worker
                .change_folder(folder.to_owned(), action.clone())
                .unwrap();
            match answer(worker, id) {
                Event::FolderChanged {
                    id: got,
                    from,
                    action: sent,
                    result,
                } => {
                    assert_eq!(got, id);
                    assert_eq!(from, folder);
                    assert_eq!(sent, action);
                    result
                }
                other => panic!("expected folder change {id}, got {other:?}"),
            }
        }

        fn undo(
            worker: &mut MetadataWorker,
            old: &Path,
            new: &Path,
            kind: FolderChangeKind,
        ) -> Destination {
            let id = worker
                .undo_folder_change(old.to_owned(), new.to_owned(), kind)
                .unwrap();
            match answer(worker, id) {
                Event::FolderChangeUndone {
                    id: got,
                    original,
                    from,
                    kind: sent,
                    result,
                } => {
                    assert_eq!(got, id);
                    assert_eq!(original, old);
                    assert_eq!(from, new);
                    assert_eq!(sent, kind);
                    result
                }
                other => panic!("expected folder undo {id}, got {other:?}"),
            }
        }

        #[test]
        fn rename_and_move_and_their_undos_use_shell_paths_without_a_write_setup() {
            let root = TempDir::new("folder-round-trip");
            let old = root.path().join("source");
            let target = root.path().join("target");
            populate(&old, "photo.jpg");
            populate(&target, "other.jpg");
            let mut worker = start_without_exiftool("folder-round-trip", None);
            for (action, kind, expected) in [
                (Rename("new".into()), Renamed, root.path().join("new")),
                (MoveTo(target.clone()), Move, target.join("source")),
            ] {
                let new = change(&mut worker, &old, action).unwrap();
                assert_eq!(new, expected);
                assert!(!new.to_string_lossy().starts_with(r"\\?\"));
                assert!(!old.exists());
                intact(&new, "photo.jpg");
                let restored = undo(&mut worker, &old, &new, kind).unwrap();
                assert_eq!(restored, old);
                assert!(!restored.to_string_lossy().starts_with(r"\\?\"));
                assert!(!new.exists());
                intact(&old, "photo.jpg");
                intact(&target, "other.jpg");
            }
        }

        #[test]
        fn case_only_rename_changes_the_directory_entry() {
            let root = TempDir::new("folder-case");
            let old = root.path().join("photos");
            populate(&old, "photo.jpg");
            let mut worker = start_without_exiftool("folder-case", None);
            let new = change(&mut worker, &old, Rename("Photos".into())).unwrap();
            assert_eq!(new, root.path().join("Photos"));
            assert_eq!(names(root.path()), ["Photos"]);
            intact(&new, "photo.jpg");
        }

        #[test]
        fn undo_move_keeps_a_later_name() {
            let root = TempDir::new("folder-current-name");
            let old = root.path().join("source");
            let target = root.path().join("target");
            populate(&old, "photo.jpg");
            populate(&target, "other.jpg");
            let mut worker = start_without_exiftool("folder-current-name", None);
            let moved = change(&mut worker, &old, MoveTo(target.clone())).unwrap();
            let renamed = change(&mut worker, &moved, Rename("current".into())).unwrap();
            let back = undo(&mut worker, &old, &renamed, Move).unwrap();
            assert_eq!(back, root.path().join("current"));
            assert!(!old.exists());
            intact(&back, "photo.jpg");
            intact(&target, "other.jpg");
        }

        #[test]
        fn taken_rename_and_move_leave_both_folders_intact() {
            let root = TempDir::new("folder-taken");
            let old = root.path().join("source");
            let target = root.path().join("target");
            populate(&old, "photo.jpg");
            populate(&target, "other.jpg");
            let mut worker = start_without_exiftool("folder-taken", None);
            assert_eq!(
                change(&mut worker, &old, Rename("target".into())),
                Err(Refusal::Taken)
            );
            intact(&old, "photo.jpg");
            intact(&target, "other.jpg");
            let taken = target.join("source");
            populate(&taken, "taken.jpg");
            assert_eq!(
                change(&mut worker, &old, MoveTo(target.clone())),
                Err(Refusal::Taken)
            );
            intact(&old, "photo.jpg");
            intact(&taken, "taken.jpg");
            assert_eq!(fs::read(target.join("other.jpg")).unwrap(), b"other.jpg");
        }

        #[test]
        fn undo_refuses_a_name_taken_since_the_rename() {
            let root = TempDir::new("folder-undo-taken");
            let old = root.path().join("source");
            populate(&old, "photo.jpg");
            let mut worker = start_without_exiftool("folder-undo-taken", None);
            let new = change(&mut worker, &old, Rename("new".into())).unwrap();
            populate(&old, "other.jpg");
            assert_eq!(undo(&mut worker, &old, &new, Renamed), Err(Refusal::Taken));
            intact(&old, "other.jpg");
            intact(&new, "photo.jpg");
        }

        #[test]
        fn relative_and_parent_components_are_refused_in_every_path_position() {
            let root = TempDir::new("folder-invalid");
            let source = root.path().join("source");
            let target = root.path().join("target");
            populate(&source, "photo.jpg");
            populate(&target, "other.jpg");
            let mut worker = start_without_exiftool("folder-invalid", None);
            let refused = |result: Destination| {
                assert!(matches!(result, Err(Refusal::Other(_))), "{result:?}");
                intact(&source, "photo.jpg");
                intact(&target, "other.jpg");
            };
            for bad in [PathBuf::from("relative"), target.join("..").join("source")] {
                refused(change(&mut worker, &bad, Rename("new".into())));
                refused(change(&mut worker, &source, MoveTo(bad.clone())));
                for kind in [Renamed, Move] {
                    refused(undo(&mut worker, &bad, &source, kind));
                    refused(undo(&mut worker, &target.join("old"), &bad, kind));
                }
            }
        }
    }

    #[cfg(windows)]
    #[test]
    #[ignore = "puts one small folder in the real Recycle Bin (B-Q15); run by hand"]
    fn delete_folder_sends_one_folder_whole_to_the_recycle_bin() {
        let root = TempDir::new("folder-delete-real");
        let folder = root.path().join("rawstride-metadata-folder-delete-test");
        std::fs::create_dir_all(folder.join("sub").join("empty")).unwrap();
        file_in(&folder, "photo.jpg");
        file_in(&folder.join("sub"), "notes.txt");
        let look = folder_delete::look(
            &folder,
            &strings(&["jpg"]),
            &root.path().join("data"),
            &AtomicBool::new(false),
        )
        .unwrap();
        let mut worker = start_without_exiftool("folder-delete-real", None);
        let id = worker.delete_folder(look).unwrap();
        let answer = worker
            .events
            .recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|e| panic!("waiting for the delete {id}, event channel: {e:?}"));
        match answer {
            Event::FolderDeleted {
                id: got,
                folder: sent,
                result,
            } => {
                assert_eq!((got, sent), (id, folder.clone()));
                assert_eq!(result, Ok(Outcome::Gone));
            }
            other => panic!("expected the folder delete {id}, got {other:?}"),
        }
        assert!(!folder.exists());
        assert_eq!(names(root.path()), Vec::<String>::new());
    }

    /// The tests below expect a group to pass T185's drive check, so the system's temporary
    /// folder must be on a fixed drive with the Recycle Bin on; if it is not, they fail with the
    /// refusal. Nothing goes to the Recycle Bin except in the ignored test.
    #[cfg(windows)]
    mod deletes {
        use super::*;
        use std::cell::{Cell, RefCell};
        use std::collections::{BTreeSet, VecDeque};
        use std::os::windows::fs::OpenOptionsExt;
        use std::time::UNIX_EPOCH;

        struct FakeDeleteFiles {
            files: RefCell<BTreeSet<PathBuf>>,
            lists: RefCell<Vec<PathBuf>>,
            calls: RefCell<Vec<Vec<PathBuf>>>,
            results: RefCell<VecDeque<std::result::Result<(), DeleteError>>>,
            time: Cell<u64>,
            ntfs: bool,
            unreadable: Option<PathBuf>,
        }

        impl FakeDeleteFiles {
            fn new(files: &[&Path]) -> Self {
                Self {
                    files: RefCell::new(files.iter().map(|file| file.to_path_buf()).collect()),
                    lists: RefCell::default(),
                    calls: RefCell::default(),
                    results: RefCell::default(),
                    time: Cell::new(0),
                    ntfs: true,
                    unreadable: None,
                }
            }

            fn remove(&self, files: &[PathBuf]) {
                for file in files {
                    self.files.borrow_mut().remove(file);
                }
                if !files.is_empty() {
                    self.time.set(self.time.get() + 1);
                }
            }
        }

        impl DeleteFiles for FakeDeleteFiles {
            fn check_image(&self, image: &Path) -> io::Result<()> {
                if self.files.borrow().contains(image) {
                    Ok(())
                } else {
                    Err(io::ErrorKind::NotFound.into())
                }
            }

            fn list(&self, folder: &Path) -> io::Result<FolderListing> {
                self.lists.borrow_mut().push(folder.to_path_buf());
                if self.unreadable.as_deref() == Some(folder) {
                    return Err(io::Error::new(
                        io::ErrorKind::PermissionDenied,
                        "folder refused",
                    ));
                }
                let mut listing = FolderListing::default();
                for file in self
                    .files
                    .borrow()
                    .iter()
                    .filter(|file| file.parent() == Some(folder))
                {
                    listing.insert(file.file_name().unwrap().to_os_string());
                }
                Ok(listing)
            }

            fn modified(&self, _folder: &Path) -> io::Result<SystemTime> {
                Ok(UNIX_EPOCH + Duration::from_secs(self.time.get()))
            }

            fn is_ntfs(&self, _folder: &Path) -> bool {
                self.ntfs
            }

            fn inspect(
                &self,
                group: &[PathBuf],
            ) -> std::result::Result<recycle::DriveTotal, DeleteError> {
                Ok(recycle::DriveTotal {
                    drive: "D:/".into(),
                    bytes: group.len() as u64 * 10,
                    capacity: u64::MAX,
                })
            }

            fn delete(&self, group: &[PathBuf]) -> std::result::Result<(), DeleteError> {
                self.calls.borrow_mut().push(group.to_vec());
                let result = self.results.borrow_mut().pop_front().unwrap_or(Ok(()));
                match &result {
                    Ok(()) => self.remove(group),
                    Err(error)
                        if matches!(
                            error.reason,
                            DeleteRefusal::Missing | DeleteRefusal::NotAFile
                        ) =>
                    {
                        self.remove(std::slice::from_ref(&error.file));
                    }
                    Err(error) => self.remove(&error.deleted),
                }
                result
            }
        }

        #[test]
        fn preparation_reads_interleaved_folders_once_and_answers_in_input_order() {
            let a = Path::new("one/a.arw");
            let sidecar = Path::new("one/a.XMP");
            let b = Path::new("two/b.jpg");
            let c = Path::new("one/c.arw");
            let disk = FakeDeleteFiles::new(&[a, sidecar, b, c]);
            let prepared = prepare_delete(
                &disk,
                [a, b, c].map(Path::to_path_buf).to_vec(),
                &strings(&["arw", "jpg"]),
                &[],
            );
            let mut lists = disk.lists.into_inner();
            lists.sort();
            assert_eq!(lists, [Path::new("one"), Path::new("two")]);
            assert_eq!(
                prepared,
                [(a, vec![a, sidecar]), (b, vec![b]), (c, vec![c])].map(|(image, files)| {
                    PreparedDelete {
                        image: image.to_path_buf(),
                        result: Ok(DeleteGroup {
                            drive: "D:/".into(),
                            capacity: u64::MAX,
                            bytes: files.len() as u64 * 10,
                            files: files.into_iter().map(Path::to_path_buf).collect(),
                        }),
                    }
                })
            );
        }

        #[test]
        fn preparation_names_each_image_when_one_folder_read_is_refused() {
            let a = Path::new(r"C:\photos\a.arw");
            let b = Path::new(r"C:\photos\b.arw");
            let missing = Path::new(r"C:\photos\missing.jpg");
            let mut disk = FakeDeleteFiles::new(&[a, b]);
            disk.unreadable = Some(PathBuf::from(r"C:\photos"));
            let prepared = prepare_delete(
                &disk,
                [a, missing, b].map(Path::to_path_buf).to_vec(),
                &[],
                &[],
            );
            assert_eq!(*disk.lists.borrow(), [Path::new(r"C:\photos")]);
            let refused = DeleteRefusal::Failed("folder refused".into());
            assert_eq!(
                prepared,
                [
                    (a, refused.clone()),
                    (missing, DeleteRefusal::Missing),
                    (b, refused)
                ]
                .map(|(image, reason)| PreparedDelete {
                    image: image.to_path_buf(),
                    result: Err(delete_error(image, reason)),
                })
            );
        }

        #[test]
        fn every_command_classifies_whether_it_drops_the_delete_listing() {
            let id = 1;
            let path = PathBuf::new;
            let images = Vec::new;
            for (request, clears) in [
                (
                    Request::ReadFilterValues {
                        id,
                        images: images(),
                    },
                    false,
                ),
                (
                    Request::ReadPositions {
                        id,
                        images: images(),
                        cancel: PositionsCancel::default(),
                    },
                    false,
                ),
                (
                    Request::ReadCatalogValues {
                        id,
                        images: images(),
                    },
                    false,
                ),
                (
                    Request::Read {
                        id,
                        images: images(),
                    },
                    false,
                ),
                (Request::ReadAgain { id, path: path() }, false),
                (Request::ReadMetadata { id, path: path() }, false),
                (Request::ReadFocusPoint { id, path: path() }, false),
                (Request::ReadEditorCrop { id, path: path() }, false),
                (Request::ReadCameraData { id, path: path() }, false),
                (
                    Request::Write {
                        id,
                        path: path(),
                        change: RatingChange::of_stars(None),
                    },
                    true,
                ),
                (
                    Request::WriteOrientation {
                        id,
                        path: path(),
                        orientation: 1,
                    },
                    true,
                ),
                (
                    Request::WriteCaptureTime {
                        id,
                        path: path(),
                        change: shift("2026:12:19 09:00:00", 1),
                    },
                    true,
                ),
                (
                    Request::WriteEdits {
                        id,
                        path: path(),
                        edits: Vec::new(),
                    },
                    true,
                ),
                (
                    Request::ApplyTemplate {
                        id,
                        path: path(),
                        template: headline_template("Test"),
                    },
                    true,
                ),
                (
                    Request::Move {
                        id,
                        image: path(),
                        target: path(),
                        image_extensions: Vec::new(),
                        suffixes: Vec::new(),
                    },
                    true,
                ),
                (
                    Request::MoveBack {
                        id,
                        moved: Vec::new(),
                    },
                    true,
                ),
                (
                    Request::ChangeFolder {
                        id,
                        folder: path(),
                        action: FolderAction::MoveTo(path()),
                    },
                    true,
                ),
                (
                    Request::UndoFolderChange {
                        id,
                        old: path(),
                        new: path(),
                        kind: FolderChangeKind::Rename,
                    },
                    true,
                ),
                (
                    Request::DeleteFolder {
                        id,
                        look: Box::default(),
                    },
                    true,
                ),
                (
                    Request::PrepareDelete {
                        id,
                        images: images(),
                        image_extensions: Vec::new(),
                        suffixes: Vec::new(),
                    },
                    true,
                ),
                (
                    Request::Delete {
                        id,
                        image: path(),
                        image_extensions: Vec::new(),
                        suffixes: Vec::new(),
                    },
                    false,
                ),
            ] {
                let command = Command::Run(request);
                assert_eq!(command.invalidates_delete_listing(), clears, "{command:?}");
            }
            assert!(!Command::SetOptions(EditOptions::default()).invalidates_delete_listing());
        }

        #[test]
        fn ntfs_reuses_the_listing_after_its_own_delete_but_rereads_for_a_folder_or_time_change() {
            let a = Path::new("one/a.arw");
            let b = Path::new("one/b.arw");
            let c = Path::new("two/c.arw");
            let d = Path::new("two/d.arw");
            let sidecar = d.with_extension("xmp");
            let disk = FakeDeleteFiles::new(&[a, b, c, d]);
            let mut listing = DeleteListing::default();
            for image in [a, b, c] {
                assert_eq!(
                    listing
                        .delete(&disk, &NoImageCheck, image, &["arw"], &[])
                        .unwrap(),
                    [image]
                );
            }
            assert_eq!(*disk.lists.borrow(), [Path::new("one"), Path::new("two")]);
            disk.files.borrow_mut().insert(sidecar.clone());
            disk.time.set(disk.time.get() + 1);
            assert_eq!(
                listing
                    .delete(&disk, &NoImageCheck, d, &["arw"], &[])
                    .unwrap(),
                [d.to_path_buf(), sidecar],
            );
            assert_eq!(
                *disk.lists.borrow(),
                [Path::new("one"), Path::new("two"), Path::new("two")]
            );
        }

        #[test]
        fn another_filesystem_lists_the_folder_for_each_delete() {
            let a = Path::new("one/a.arw");
            let b = Path::new("one/b.arw");
            let mut disk = FakeDeleteFiles::new(&[a, b]);
            disk.ntfs = false;
            let mut listing = DeleteListing::default();
            for image in [a, b] {
                assert_eq!(
                    listing
                        .delete(&disk, &NoImageCheck, image, &["arw"], &[])
                        .unwrap(),
                    [image]
                );
            }
            assert_eq!(*disk.lists.borrow(), [Path::new("one"), Path::new("one")]);
        }

        #[test]
        fn a_partial_delete_removes_the_deleted_partner_and_keeps_the_files_left() {
            let image = Path::new("one/a.arw");
            let partner = image.with_extension("jpg");
            let sidecar = image.with_extension("xmp");
            let disk = FakeDeleteFiles::new(&[image, &partner, &sidecar]);
            let error = DeleteError {
                file: image.to_path_buf(),
                reason: DeleteRefusal::Failed("Windows stopped the operation".into()),
                left: vec![image.to_path_buf(), sidecar.clone()],
                deleted: vec![partner.clone()],
            };
            disk.results.borrow_mut().push_back(Err(error.clone()));
            let mut listing = DeleteListing::default();
            let extensions = &["arw", "jpg"];
            assert_eq!(
                listing.delete(&disk, &NoImageCheck, image, extensions, &[]),
                Err(error)
            );
            assert_eq!(
                listing
                    .delete(&disk, &NoImageCheck, image, extensions, &[])
                    .unwrap(),
                [image.to_path_buf(), sidecar.clone()],
            );
            assert_eq!(*disk.lists.borrow(), [Path::new("one")]);
            assert_eq!(
                *disk.calls.borrow(),
                [
                    vec![image.to_path_buf(), partner, sidecar.clone()],
                    vec![image.to_path_buf(), sidecar]
                ]
            );
        }

        #[test]
        fn a_missing_or_non_file_companion_gets_one_fresh_lookup_and_release() {
            let image = Path::new("one/a.arw");
            let partner = image.with_extension("jpg");
            for reason in [DeleteRefusal::Missing, DeleteRefusal::NotAFile] {
                let disk = FakeDeleteFiles::new(&[image, &partner]);
                disk.results
                    .borrow_mut()
                    .push_back(Err(delete_error(&partner, reason)));
                let check = RecordingCheck::default();
                let mut listing = DeleteListing::default();
                assert_eq!(
                    listing
                        .delete(&disk, &check, image, &["arw", "jpg"], &[])
                        .unwrap(),
                    [image]
                );
                assert_eq!(*disk.lists.borrow(), [Path::new("one"), Path::new("one")]);
                assert_eq!(
                    *disk.calls.borrow(),
                    [
                        vec![image.to_path_buf(), partner.clone()],
                        vec![image.to_path_buf()]
                    ]
                );
                assert_eq!(check.released_for_move(), [image, partner.as_path(), image]);
            }
        }

        #[test]
        fn the_delete_does_not_retry_a_second_refusal_the_image_or_a_failed_windows_call() {
            let image = Path::new("one/a.arw");
            let partner = image.with_extension("jpg");
            let sidecar = image.with_extension("xmp");
            for (refusals, attempts) in [
                (vec![delete_error(image, DeleteRefusal::Missing)], 1),
                (
                    vec![delete_error(
                        &partner,
                        DeleteRefusal::Failed("Windows stopped the operation".into()),
                    )],
                    1,
                ),
                (
                    vec![
                        delete_error(&partner, DeleteRefusal::Missing),
                        delete_error(&sidecar, DeleteRefusal::NotAFile),
                    ],
                    2,
                ),
            ] {
                let disk = FakeDeleteFiles::new(&[image, &partner, &sidecar]);
                let expected = refusals.last().unwrap().clone();
                disk.results
                    .borrow_mut()
                    .extend(refusals.into_iter().map(Err));
                let mut listing = DeleteListing::default();
                assert_eq!(
                    listing.delete(&disk, &NoImageCheck, image, &["arw", "jpg"], &[]),
                    Err(expected)
                );
                assert_eq!(disk.lists.borrow().len(), attempts);
                assert_eq!(disk.calls.borrow().len(), attempts);
            }
        }

        // FILE_SHARE_READ | FILE_SHARE_WRITE, without FILE_SHARE_DELETE.
        const SHARE_READ_WRITE: u32 = 0x1 | 0x2;

        /// Opens `file` as another program would: reading and writing shared, deleting not.
        fn hold_open(file: &Path) -> std::fs::File {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .share_mode(SHARE_READ_WRITE)
                .open(file)
                .expect("open the file")
        }

        #[test]
        fn prepare_delete_gives_each_group_and_its_size_and_changes_nothing() {
            let folder = TempDir::new("prepare");
            let journal = TempDir::new("prepare-journal");
            let raw = file_in(folder.path(), "TN0001.ARW");
            let dop = file_in(folder.path(), "TN0001.ARW.dop");
            let xmp = file_in(folder.path(), "TN0001.XMP");
            let jpg = file_in(folder.path(), "TN0002.jpg");
            let check = RecordingCheck::default();
            let mut worker = start_without_exiftool(
                "prepare",
                Some(setup_with(journal.path(), Arc::new(check.clone()))),
            );

            let prepared = prepare_result(&mut worker, &[jpg.clone(), raw.clone()]);

            let raw_group = vec![raw.clone(), dop.clone(), xmp.clone()];
            let volume = recycle::inspect_group(&raw_group).unwrap();
            assert_eq!(
                prepared,
                vec![
                    PreparedDelete {
                        image: jpg.clone(),
                        result: Ok(DeleteGroup {
                            drive: volume.drive.clone(),
                            capacity: volume.capacity,
                            files: vec![jpg.clone()],
                            bytes: size_of(std::slice::from_ref(&jpg)),
                        }),
                    },
                    PreparedDelete {
                        image: raw.clone(),
                        result: Ok(DeleteGroup {
                            drive: volume.drive.clone(),
                            capacity: volume.capacity,
                            bytes: size_of(&raw_group),
                            files: raw_group,
                        }),
                    },
                ]
            );
            assert!([raw, dop, xmp, jpg].iter().all(|file| file.is_file()));
            assert!(check.released().is_empty());
            assert!(check.released_for_move().is_empty());
        }

        #[test]
        fn prepare_delete_of_a_missing_image_is_missing_and_the_other_is_answered() {
            let folder = TempDir::new("prepare-missing");
            let journal = TempDir::new("prepare-missing-journal");
            let missing = folder.path().join("TN0009.ARW");
            let jpg = file_in(folder.path(), "TN0002.jpg");
            let mut worker =
                start_without_exiftool("prepare-missing", Some(test_setup(journal.path())));

            let prepared = prepare_result(&mut worker, &[missing.clone(), jpg.clone()]);
            let volume = recycle::inspect_group(std::slice::from_ref(&jpg)).unwrap();

            assert_eq!(
                prepared,
                vec![
                    PreparedDelete {
                        image: missing.clone(),
                        result: Err(DeleteError {
                            file: missing,
                            reason: DeleteRefusal::Missing,
                            left: Vec::new(),
                            deleted: Vec::new(),
                        }),
                    },
                    PreparedDelete {
                        image: jpg.clone(),
                        result: Ok(DeleteGroup {
                            drive: volume.drive.clone(),
                            capacity: volume.capacity,
                            files: vec![jpg.clone()],
                            bytes: size_of(std::slice::from_ref(&jpg)),
                        }),
                    },
                ]
            );
        }

        #[test]
        fn prepare_delete_works_without_a_setup() {
            let folder = TempDir::new("prepare-no-journal");
            let raw = file_in(folder.path(), "TN0001.ARW");
            let dop = file_in(folder.path(), "TN0001.ARW.dop");
            let mut worker = start_without_exiftool("prepare-no-journal", None);

            let prepared = prepare_result(&mut worker, std::slice::from_ref(&raw));

            let group = vec![raw.clone(), dop.clone()];
            let volume = recycle::inspect_group(&group).unwrap();
            assert_eq!(
                prepared,
                vec![PreparedDelete {
                    image: raw.clone(),
                    result: Ok(DeleteGroup {
                        drive: volume.drive.clone(),
                        capacity: volume.capacity,
                        bytes: size_of(&group),
                        files: group,
                    }),
                }]
            );
            assert!(raw.is_file() && dop.is_file());
        }

        #[test]
        fn delete_image_with_a_sidecar_held_open_is_refused_and_nothing_is_deleted() {
            let folder = TempDir::new("delete-held");
            let journal = TempDir::new("delete-held-journal");
            let raw = file_in(folder.path(), "TN0001.ARW");
            let dop = file_in(folder.path(), "TN0001.ARW.dop");
            let xmp = file_in(folder.path(), "TN0001.XMP");
            let check = RecordingCheck::default();
            let mut worker = start_without_exiftool(
                "delete-held",
                Some(setup_with(journal.path(), Arc::new(check.clone()))),
            );

            let held = hold_open(&xmp);
            let result = delete_result(&mut worker, &raw);
            drop(held);

            assert_eq!(
                result,
                Err(DeleteError {
                    file: xmp.clone(),
                    reason: DeleteRefusal::OpenElsewhere,
                    left: Vec::new(),
                    deleted: Vec::new(),
                })
            );
            assert_eq!(check.released_for_move(), vec![raw.clone()]);
            assert!(check.released().is_empty());
            assert!([raw, dop, xmp].iter().all(|file| file.is_file()));
        }

        #[test]
        fn a_delete_sent_after_a_rating_write_is_answered_after_it() {
            let folder = TempDir::new("delete-order");
            let journal = TempDir::new("delete-order-journal");
            let raw = file_in(folder.path(), "TN0001.ARW");
            let xmp = file_in(folder.path(), "TN0001.XMP");
            let mut worker =
                start_without_exiftool("delete-order", Some(test_setup(journal.path())));

            let held = hold_open(&xmp);
            let write = worker
                .write_rating(raw.clone(), RatingChange::of_stars(Some(1)))
                .expect("request should be accepted");
            let deleting = worker
                .delete_image(raw.clone(), strings(&["arw", "jpg"]), strings(&["dop"]))
                .expect("request should be accepted");
            let first = next_event(&worker);
            let second = next_event(&worker);
            drop(held);

            match first {
                Event::RatingWritten { id, .. } => assert_eq!(id, write),
                other => panic!("expected the rating write first, got {other:?}"),
            }
            match second {
                Event::Deleted { id, result, .. } => {
                    assert_eq!(id, deleting);
                    let reason = result.map_err(|error| error.reason);
                    assert_eq!(reason, Err(DeleteRefusal::OpenElsewhere));
                }
                other => panic!("expected the delete second, got {other:?}"),
            }
            assert!(raw.is_file() && xmp.is_file());
        }

        #[test]
        #[ignore = "puts two small files in the real Recycle Bin (B-Q15); run by hand"]
        fn delete_to_recycle_bin_sends_the_image_and_its_dop_and_releases_the_image() {
            let folder = TempDir::new("delete-real");
            let journal = TempDir::new("delete-real-journal");
            let raw = file_in(folder.path(), "rawstride-metadata-recycle-test-TN0040.ARW");
            let dop = file_in(
                folder.path(),
                "rawstride-metadata-recycle-test-TN0040.ARW.dop",
            );
            let check = RecordingCheck::default();
            let mut worker = start_without_exiftool(
                "delete-real",
                Some(setup_with(journal.path(), Arc::new(check.clone()))),
            );

            let id = worker
                .delete_image(raw.clone(), strings(&["arw", "jpg"]), strings(&["dop"]))
                .expect("request should be accepted");
            let deadline = Instant::now() + Duration::from_secs(30);
            let event = loop {
                match worker.try_recv() {
                    Ok(event) => break event,
                    Err(TryRecvError::Disconnected) => panic!("worker disconnected unexpectedly"),
                    Err(TryRecvError::Empty) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(TryRecvError::Empty) => {
                        panic!("no answer within 30 seconds: a Windows dialog may be open")
                    }
                }
            };

            match event {
                Event::Deleted {
                    id: event_id,
                    image,
                    result,
                } => {
                    assert_eq!(event_id, id);
                    assert_eq!(image, raw);
                    assert_eq!(result, Ok(vec![raw.clone(), dop.clone()]));
                }
                other => panic!("unexpected event {other:?}"),
            }
            assert!(!raw.exists() && !dop.exists());
            assert_eq!(check.released_for_move(), vec![raw]);
            assert!(check.released().is_empty());
        }
    }

    /// Only a lost job may have changed its file; the others were never started.
    #[test]
    fn a_lost_job_is_told_from_one_that_never_started() {
        let path = PathBuf::from("a.jpg");
        let headers = [
            WriteHeader::Rating {
                id: 1,
                path: path.clone(),
                change: RatingChange::of_stars(Some(1)),
            },
            WriteHeader::Orientation {
                id: 1,
                path: path.clone(),
                orientation: 6,
            },
            WriteHeader::CaptureTime {
                id: 1,
                path: path.clone(),
                change: CaptureTimeChange {
                    expected: "2026:07:15 12:00:00".into(),
                    shift_seconds: 0,
                    zone_minutes: None,
                },
            },
            WriteHeader::Edits { id: 1, path },
        ];
        let text = || "the text".to_string();
        for header in headers {
            let error = |answer| match header.clone().answered(answer) {
                Event::RatingWritten { result, .. } => result.err(),
                Event::OrientationWritten { result, .. } => result.err(),
                Event::CaptureTimeWritten { result, .. } => result.err(),
                Event::EditsWritten { result, .. } => result.err(),
                other => panic!("expected a write's answer, got {other:?}"),
            };
            assert_eq!(
                error(JobAnswer::Lost(text())),
                Some(WriteError::Lost(text()))
            );
            assert_eq!(
                error(JobAnswer::StartFailed(text())),
                Some(WriteError::Other(text()))
            );
            assert!(matches!(
                error(JobAnswer::Discarded),
                Some(WriteError::Other(_))
            ));
        }
    }

    /// T266: the worker with several write processes, over the fake ExifTool's `slow` mode (a
    /// command naming a file with [`SLOW_MARKER`] is answered after [`SLOW_WAIT`]). The fake
    /// cannot be written through, so every write answers an error; what is checked is when and
    /// in which order the events come.
    mod pooled {
        use super::*;
        use crate::test_support::{LOG_PREFIX, SLOW_MARKER, SLOW_WAIT};
        use crate::write_pool::tests::FAIL_START_WHILE;

        /// A setup with `NoImageCheck`, a journal in `folder` and `n` write processes.
        fn pooled_setup(folder: &Path, n: usize) -> WriteSetup {
            WriteSetup {
                write_processes: n,
                ..test_setup(folder)
            }
        }

        /// A worker over the fake's `slow` mode with `n` write processes and `extra` leading
        /// arguments after the fake's own.
        fn start_slow(journal: &Path, n: usize, extra: &[String]) -> MetadataWorker {
            let (program, mut args) = fake_exiftool("slow");
            args.extend(extra.iter().cloned());
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            MetadataWorker::start_with(&program, &args, Some(pooled_setup(journal, n)))
                .expect("worker should start")
        }

        /// A file `name` in `folder` (`slow` puts the marker in its name).
        fn image(folder: &Path, name: &str, slow: bool) -> PathBuf {
            let name = if slow {
                let (stem, extension) = name.rsplit_once('.').expect("a name with an extension");
                format!("{stem}-{SLOW_MARKER}.{extension}")
            } else {
                name.to_string()
            };
            let path = folder.join(name);
            std::fs::write(&path, b"not really an image").expect("write the file");
            path
        }

        fn rate(worker: &mut MetadataWorker, path: &Path) -> RequestId {
            worker
                .write_rating(path.to_path_buf(), RatingChange::of_stars(Some(2)))
                .expect("request should be accepted")
        }

        pub(super) fn id_of(event: &Event) -> RequestId {
            match event {
                Event::RatingsRead { id, .. }
                | Event::FilterValuesRead { id, .. }
                | Event::PositionsRead { id, .. }
                | Event::PositionsFinished { id, .. }
                | Event::TimesAndPositionsRead { id, .. }
                | Event::TimesAndPositionsFinished { id, .. }
                | Event::CatalogValuesRead { id, .. }
                | Event::RatingWritten { id, .. }
                | Event::OrientationWritten { id, .. }
                | Event::CaptureTimeWritten { id, .. }
                | Event::MetadataRead { id, .. }
                | Event::FocusPointRead { id, .. }
                | Event::EditorCropRead { id, .. }
                | Event::CameraDataRead { id, .. }
                | Event::EditsWritten { id, .. }
                | Event::Moved { id, .. }
                | Event::MovedBack { id, .. }
                | Event::DeletePrepared { id, .. }
                | Event::Deleted { id, .. } => *id,
                #[cfg(windows)]
                Event::FolderChanged { id, .. }
                | Event::FolderChangeUndone { id, .. }
                | Event::FolderDeleted { id, .. } => *id,
            }
        }

        /// The ids of the next `count` events, in the order they came.
        fn next_ids(worker: &MetadataWorker, count: usize) -> Vec<RequestId> {
            (0..count).map(|_| id_of(&next_event(worker))).collect()
        }

        #[test]
        fn writes_of_different_images_overlap_and_may_answer_out_of_order() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-overlap-{n}"));
                let journal = TempDir::new(&format!("pooled-overlap-{n}-journal"));
                let first = image(folder.path(), "a.jpg", true);
                let second = image(folder.path(), "b.jpg", false);
                let mut worker = start_slow(journal.path(), n, &[]);

                let slow_id = rate(&mut worker, &first);
                let quick_id = rate(&mut worker, &second);

                // The quick write, asked second, answered while the slow one still ran.
                assert_eq!(
                    next_ids(&worker, 2),
                    vec![quick_id, slow_id],
                    "{n} processes"
                );
            }
        }

        #[test]
        fn two_writes_of_one_image_answer_in_order() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-one-image-{n}"));
                let journal = TempDir::new(&format!("pooled-one-image-{n}-journal"));
                let file = image(folder.path(), "a.jpg", true);
                let mut worker = start_slow(journal.path(), n, &[]);

                let started = Instant::now();
                let first = rate(&mut worker, &file);
                let second = worker
                    .write_orientation(file.clone(), 6)
                    .expect("request should be accepted");

                assert_eq!(next_ids(&worker, 2), vec![first, second], "{n} processes");
                // One after the other: two slow commands.
                assert!(started.elapsed() >= SLOW_WAIT * 2, "{n} processes");
            }
        }

        #[test]
        fn a_template_and_edits_of_different_images_overlap() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-template-overlap-{n}"));
                let journal = TempDir::new(&format!("pooled-template-overlap-{n}-journal"));
                let slow = image(folder.path(), "a.jpg", true);
                let quick = image(folder.path(), "b.jpg", false);
                let mut worker = start_slow(journal.path(), n, &[]);

                let started = Instant::now();
                let template_id = worker
                    .apply_template(slow.clone(), headline_template("Rubrik"))
                    .expect("request should be accepted");
                let edits_id = worker
                    .write_edits(quick.clone(), vec![set_text("photoshop:City", "Lund")])
                    .expect("request should be accepted");

                // The edits, asked second, answered while the template still ran: the template
                // went through the pool, not the worker's own process.
                assert_eq!(
                    next_ids(&worker, 2),
                    vec![edits_id, template_id],
                    "{n} processes"
                );
                assert!(started.elapsed() < SLOW_WAIT * 2, "{n} processes");
            }
        }

        #[test]
        fn a_template_and_edits_of_one_image_answer_in_order() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-template-{n}"));
                let journal = TempDir::new(&format!("pooled-template-{n}-journal"));
                let file = image(folder.path(), "a.jpg", true);
                let mut worker = start_slow(journal.path(), n, &[]);

                let started = Instant::now();
                let first = worker
                    .apply_template(file.clone(), headline_template("Rubrik"))
                    .expect("request should be accepted");
                let second = worker
                    .write_edits(file.clone(), vec![set_text("photoshop:City", "Lund")])
                    .expect("request should be accepted");

                assert_eq!(next_ids(&worker, 2), vec![first, second], "{n} processes");
                // One after the other: each reads the image with a slow command first.
                assert!(started.elapsed() >= SLOW_WAIT * 2, "{n} processes");
            }
        }

        #[test]
        fn a_shift_and_a_rating_of_different_images_overlap() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-shift-overlap-{n}"));
                let journal = TempDir::new(&format!("pooled-shift-overlap-{n}-journal"));
                let slow = image(folder.path(), "a.jpg", true);
                let quick = image(folder.path(), "b.jpg", false);
                let mut worker = start_slow(journal.path(), n, &[]);

                let started = Instant::now();
                let shift_id = worker
                    .write_capture_time(slow.clone(), shift("2026:11:04 10:15:30", 3600))
                    .expect("request should be accepted");
                let rating_id = rate(&mut worker, &quick);

                // The rating, asked second, answered while the shift still ran: the shift went
                // through the pool, not the worker's own process.
                assert_eq!(
                    next_ids(&worker, 2),
                    vec![rating_id, shift_id],
                    "{n} processes"
                );
                assert!(started.elapsed() < SLOW_WAIT * 2, "{n} processes");
            }
        }

        #[test]
        fn a_shift_and_a_rating_of_one_image_answer_in_order() {
            for n in [2, 4] {
                let folder = TempDir::new(&format!("pooled-shift-{n}"));
                let journal = TempDir::new(&format!("pooled-shift-{n}-journal"));
                let file = image(folder.path(), "a.jpg", true);
                let mut worker = start_slow(journal.path(), n, &[]);

                let started = Instant::now();
                let first = worker
                    .write_capture_time(file.clone(), shift("2026:11:04 10:15:30", 3600))
                    .expect("request should be accepted");
                let second = rate(&mut worker, &file);

                assert_eq!(next_ids(&worker, 2), vec![first, second], "{n} processes");
                // One after the other: two slow commands.
                assert!(started.elapsed() >= SLOW_WAIT * 2, "{n} processes");
            }
        }

        #[test]
        fn writes_queued_when_the_worker_is_dropped_are_never_given_to_the_pool() {
            let folder = TempDir::new("pooled-drop-queued");
            let journal = TempDir::new("pooled-drop-queued-journal");
            let files: Vec<PathBuf> = ["q0.jpg", "q1.jpg", "q2.jpg", "q3.jpg"]
                .iter()
                .map(|name| image(folder.path(), name, true))
                .collect();
            // The fake logs every file a write's command names: which writes reached a process.
            let log = folder.path().join("commands.log");
            let mut worker = start_slow(
                journal.path(),
                2,
                &[format!("{LOG_PREFIX}{}", log.display())],
            );
            let ids: Vec<RequestId> = files.iter().map(|file| rate(&mut worker, file)).collect();
            // The first two are given to the pool and run; the third is held back, the fourth
            // waits in the queue.
            std::thread::sleep(SLOW_WAIT / 2);

            // The events are kept, so the worker thread can still send the first two writes'
            // events and go on: only the drop keeps it from giving the other two to the pool.
            let events = worker.drop_keeping_events();

            let mut answered = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(20);
            loop {
                match events.try_recv() {
                    Ok(event) => answered.push(id_of(&event)),
                    // The worker thread has ended, after its pool's threads.
                    Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => {
                        assert!(Instant::now() < deadline, "the worker thread did not end");
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            }
            assert!(
                answered.iter().all(|id| ids[..2].contains(id)),
                "a write queued at the drop was answered: {answered:?} of {ids:?}"
            );
            let logged = std::fs::read_to_string(&log).expect("read the fake's log");
            let reached = |file: &PathBuf| logged.contains(&*file.to_string_lossy());
            assert!(reached(&files[0]) && reached(&files[1]), "{logged}");
            assert!(
                !reached(&files[2]) && !reached(&files[3]),
                "a write queued at the drop reached ExifTool: {logged}"
            );
        }

        #[cfg(windows)]
        #[test]
        fn folder_change_and_undo_wait_for_the_rating_write_and_its_event() {
            for n in [1, 2] {
                let root = TempDir::new(&format!("folder-order-{n}"));
                let journal = TempDir::new(&format!("folder-order-journal-{n}"));
                let old = root.path().join("old");
                let new = root.path().join("new");
                std::fs::create_dir(&old).unwrap();
                let file = image(&old, "photo.jpg", true);
                let name = file.file_name().unwrap();
                for (from, to, log_name) in [(&old, &new, "change.log"), (&new, &old, "undo.log")] {
                    // The fake can only create its log while the source still exists.
                    let log = from.join(log_name);
                    let mut worker = start_slow(
                        journal.path(),
                        n,
                        &[format!("{LOG_PREFIX}{}", log.display())],
                    );
                    let write = rate(&mut worker, &from.join(name));
                    let changing = if from == &old {
                        worker.change_folder(old.clone(), FolderAction::Rename("new".into()))
                    } else {
                        worker.undo_folder_change(
                            old.clone(),
                            new.clone(),
                            FolderChangeKind::Rename,
                        )
                    }
                    .unwrap();
                    let first = folders::answer(&worker, write);
                    assert!(
                        matches!(first, Event::RatingWritten { id, .. } if id == write),
                        "{first:?}"
                    );
                    let second = folders::answer(&worker, changing);
                    assert_eq!(id_of(&second), changing);
                    match second {
                        Event::FolderChanged { result, .. }
                        | Event::FolderChangeUndone { result, .. } => {
                            assert_eq!(result.as_ref().unwrap(), to)
                        }
                        other => panic!("expected folder event, got {other:?}"),
                    }
                    assert!(!from.exists());
                    assert!(to.join(name).is_file());
                    let logged = std::fs::read_to_string(to.join(log_name)).unwrap();
                    assert!(
                        logged.contains(&*from.join(name).to_string_lossy()),
                        "{logged}"
                    );
                }
            }
        }

        /// The look is taken before the write, and the write leaves a new file in the folder. A
        /// delete that did not wait would not find it. The held file keeps such a mistake from
        /// reaching the real Recycle Bin: it would be refused instead.
        #[cfg(windows)]
        #[test]
        fn a_folder_delete_waits_for_the_rating_write_and_finds_its_new_file() {
            use crate::folder_delete::{Kind, Outcome, look};
            use std::os::windows::fs::OpenOptionsExt;

            for n in [1, 2] {
                let root = TempDir::new(&format!("folder-delete-order-{n}"));
                let journal = TempDir::new(&format!("folder-delete-order-journal-{n}"));
                let folder = root.path().join("summer");
                std::fs::create_dir(&folder).unwrap();
                let photo = image(&folder, "photo.jpg", true);
                let held = image(&folder, "held.txt", false);
                let _held = std::fs::OpenOptions::new()
                    .read(true)
                    .share_mode(3)
                    .open(held)
                    .unwrap();
                let first = look(
                    &folder,
                    &strings(&["jpg"]),
                    &root.path().join("data"),
                    &AtomicBool::new(false),
                )
                .unwrap();
                assert_eq!((first.images, first.other_files), (1, 1));

                let log = folder.join("write.log");
                let mut worker = start_slow(
                    journal.path(),
                    n,
                    &[format!("{LOG_PREFIX}{}", log.display())],
                );
                let write = rate(&mut worker, &photo);
                let deleting = worker.delete_folder(first).unwrap();
                let answered = folders::answer(&worker, write);
                assert!(
                    matches!(answered, Event::RatingWritten { id, .. } if id == write),
                    "{answered:?}"
                );
                match folders::answer(&worker, deleting) {
                    Event::FolderDeleted {
                        id,
                        folder: sent,
                        result: Ok(Outcome::Differs(new)),
                    } => {
                        assert_eq!(id, deleting);
                        assert_eq!(sent, folder);
                        assert!(
                            new.items
                                .iter()
                                .any(|item| item.path == Path::new("write.log")
                                    && item.kind == Kind::File),
                            "{new:?}"
                        );
                    }
                    other => panic!("expected different contents, got {other:?}"),
                }
                assert!(photo.is_file() && log.is_file());
            }
        }

        #[test]
        fn a_move_and_a_read_after_a_write_come_after_its_event() {
            let folder = TempDir::new("pooled-after-write");
            let journal = TempDir::new("pooled-after-write-journal");
            let raw = image(folder.path(), "TN0001.ARW", true);
            let other = image(folder.path(), "TN0002.jpg", false);
            let target = folder.path().join("_rejected");
            let mut worker = start_slow(journal.path(), 2, &[]);

            let write = rate(&mut worker, &raw);
            let quick = rate(&mut worker, &other);
            let read = worker
                .read_metadata(raw.clone())
                .expect("request should be accepted");
            let moving = worker
                .move_image(raw.clone(), target.clone(), strings(&["arw"]), Vec::new())
                .expect("request should be accepted");

            let events: Vec<Event> = (0..4).map(|_| next_event(&worker)).collect();
            let ids: Vec<RequestId> = events.iter().map(id_of).collect();
            assert_eq!(ids, vec![quick, write, read, moving]);
            match &events[3] {
                Event::Moved { result, .. } => assert!(result.is_ok(), "{result:?}"),
                other => panic!("expected the move, got {other:?}"),
            }
            assert!(target.join(raw.file_name().expect("a name")).is_file());
        }

        #[test]
        fn a_failed_pool_start_answers_the_write_other_and_the_next_write_tries_again() {
            let folder = TempDir::new("pooled-start-fails");
            let journal = TempDir::new("pooled-start-fails-journal");
            let file = image(folder.path(), "a.jpg", false);
            let marker = folder.path().join("fail-the-pool-start");
            std::fs::write(&marker, b"").expect("write the marker");
            let extra = [format!("{FAIL_START_WHILE}{}", marker.display())];
            let mut worker = start_slow(journal.path(), 2, &extra);

            let first = write_result(&mut worker, &file);
            assert_eq!(
                first,
                Err(WriteError::Other(
                    "I/O error: the test asks the pool start to fail".to_string()
                ))
            );
            std::fs::remove_file(&marker).expect("remove the marker");
            let second = write_result(&mut worker, &file);
            // The pool started and its process answered: the fake's answer is not a file's
            // metadata, so the safe write stops there, with another error than the start's.
            assert!(second.is_err());
            assert_ne!(second, first);
        }

        /// Sends slow writes of different images until the queue is full; the number accepted.
        fn accepted_until_full(worker: &mut MetadataWorker, folder: &Path) -> usize {
            for number in 0..40 {
                let file = image(folder, &format!("f{number}.jpg"), true);
                match worker.write_rating(file, RatingChange::of_stars(Some(1))) {
                    Ok(_) => {}
                    Err(SubmitError::QueueFull) => return number,
                    Err(SubmitError::Stopped) => panic!("the worker stopped"),
                }
            }
            panic!("the queue never filled");
        }

        #[test]
        fn more_writes_than_processes_fill_the_queue_as_with_one() {
            for n in [1, 2, 4] {
                let folder = TempDir::new(&format!("pooled-full-{n}"));
                let journal = TempDir::new(&format!("pooled-full-{n}-journal"));
                let mut worker = start_slow(journal.path(), n, &[]);

                let accepted = accepted_until_full(&mut worker, folder.path());

                // The queue, the writes given (one with one process) and one held back.
                assert!(
                    (REQUEST_CAPACITY..=REQUEST_CAPACITY + n + 1).contains(&accepted),
                    "{accepted} accepted with {n} processes"
                );
                for _ in 0..accepted {
                    next_event(&worker);
                }
            }
        }
    }

    /// T712: a folder's read in chunks, and what runs between two of them. The fake backend is held
    /// in each chunk by a channel, so a test decides what has been sent when the chunk ends.
    mod folder_reads {
        use super::pooled::id_of;
        use super::*;
        use crate::iim::Fallback;
        use crate::write_plan::WriteSettings;

        /// Only stops a test that would otherwise hang.
        const LIMIT: Duration = Duration::from_secs(30);

        /// A worker whose backend waits in every read of many images until the test goes on.
        struct Held {
            worker: MetadataWorker,
            /// The first image of each read of many, when it starts. Closed when the worker thread
            /// has ended.
            entered: Receiver<Option<PathBuf>>,
            /// One message lets one read go on; dropped, they all do.
            resume: mpsc::Sender<()>,
            log: Arc<Mutex<Vec<String>>>,
            _journal: TempDir,
        }

        /// Starts a [`Held`] with `processes` write processes; `name` is the test's own.
        fn start_held(factory: FakeFactory, name: &str, processes: usize) -> Held {
            let journal = TempDir::new(&format!("folder-read-{name}-{processes}-journal"));
            let (entered_tx, entered) = mpsc::channel();
            let (resume, resume_rx) = mpsc::channel();
            let resume_rx = Mutex::new(resume_rx);
            let factory = factory.before_read(move |images| {
                // The test may have seen what it needs and be gone.
                let _ = entered_tx.send(images.first().cloned());
                let resumed = resume_rx.lock().unwrap().recv_timeout(LIMIT);
                assert_ne!(
                    resumed,
                    Err(mpsc::RecvTimeoutError::Timeout),
                    "the test did not let the read of {images:?} go on"
                );
            });
            let log = factory.log();
            let mut setup = test_setup(journal.path());
            setup.write_processes = processes;
            let worker = MetadataWorker::start_with_backend(Arc::new(factory), Some(setup))
                .expect("worker should start");
            Held {
                worker,
                entered,
                resume,
                log,
                _journal: journal,
            }
        }

        impl Held {
            /// Waits until the read that starts with image number `first` is held.
            fn wait_in(&self, first: usize) {
                assert_eq!(
                    self.entered.recv_timeout(LIMIT),
                    Ok(Some(PathBuf::from(format!("{first}.jpg")))),
                    "waited for the read from {first}.jpg; the calls were {:?}",
                    self.log.lock().unwrap()
                );
            }

            /// Lets the read held now go on.
            fn go_on(&self) {
                self.resume.send(()).expect("the backend should wait");
            }

            /// Lets every read go on from now.
            fn go_on_to_the_end(&mut self) {
                self.resume = mpsc::channel().0;
            }

            fn metadata(&mut self, image: &str) -> RequestId {
                self.worker
                    .read_metadata(image.into())
                    .expect("request should be accepted")
            }

            /// Asks for a folder of `count` images as soon as the queue has room: the requests
            /// before it leave the queue as they are run.
            fn read_when_there_is_room(&mut self, count: usize) -> RequestId {
                let deadline = Instant::now() + LIMIT;
                loop {
                    match self.worker.read_ratings(position_paths(count)) {
                        Ok(id) => return id,
                        Err(error) => assert!(
                            error == SubmitError::QueueFull && Instant::now() < deadline,
                            "{error:?}; the calls were {:?}",
                            self.calls()
                        ),
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
            }

            fn ids(&self, count: usize) -> Vec<RequestId> {
                (0..count)
                    .map(|_| id_of(&next_event(&self.worker)))
                    .collect()
            }

            fn calls(&self) -> Vec<String> {
                self.log.lock().unwrap().clone()
            }

            /// Waits until the backend has been asked `call`.
            fn wait_for_call(&self, call: &str) {
                let deadline = Instant::now() + LIMIT;
                while !self.calls().iter().any(|made| made == call) {
                    assert!(
                        Instant::now() < deadline,
                        "waited for {call}; the calls were {:?}",
                        self.calls()
                    );
                    std::thread::sleep(Duration::from_millis(2));
                }
            }
        }

        /// The fake's log line of a folder's chunk that starts with image number `first`.
        fn chunk(first: usize) -> String {
            format!("read_folder_values {first}.jpg")
        }

        /// The fake's log line of a metadata read of `image`.
        fn metadata_of(image: &str) -> String {
            format!("read_metadata {image}")
        }

        /// Values for `images`, with images that lack each of them.
        fn values_of(images: &[PathBuf]) -> FolderValues {
            let mut values = FolderValues::default();
            for (number, image) in images.iter().enumerate() {
                if number % 3 != 1 {
                    let rating = Rating {
                        stars: Some((number % 5) as i8 + 1),
                        label: (number % 2 == 0).then(|| format!("label {number}")),
                    };
                    values.ratings.insert(image.clone(), rating);
                }
                if number % 4 != 1 {
                    let orientation = (number % 8) as u16 + 1;
                    values.orientations.insert(image.clone(), orientation);
                }
                if number % 5 != 1 {
                    let time = format!("2026:12:29 10:00:{number:02}");
                    values.capture_times.insert(image.clone(), time);
                }
                if number % 7 != 1 {
                    let name = format!("name {number}");
                    values.preserved_names.insert(image.clone(), name);
                }
            }
            values
        }

        /// The values of a folder's read, which must be the next event.
        fn next_values(
            worker: &MetadataWorker,
            expected_id: RequestId,
        ) -> std::result::Result<FolderValues, String> {
            match next_event(worker) {
                Event::RatingsRead {
                    id,
                    result,
                    orientations,
                    capture_times,
                    preserved_names,
                } => {
                    assert_eq!(id, expected_id);
                    let rest = FolderValues {
                        ratings: HashMap::new(),
                        orientations,
                        capture_times,
                        preserved_names,
                    };
                    match result {
                        Ok(ratings) => Ok(FolderValues { ratings, ..rest }),
                        Err(error) => {
                            assert_eq!(rest, FolderValues::default(), "a failed read has none");
                            Err(error)
                        }
                    }
                }
                other => panic!("expected the folder's values, got {other:?}"),
            }
        }

        #[test]
        fn a_folder_is_read_in_chunks_of_ten_and_answered_once() {
            for processes in [1, 2] {
                for count in [0, 1, 10, 11, 25] {
                    let images = position_paths(count);
                    let values = values_of(&images);
                    let factory = positions_factory().with_folder_values(values.clone());
                    let mut held = start_held(factory, &format!("chunks-{count}"), processes);
                    held.go_on_to_the_end();

                    let id = held.worker.read_ratings(images).unwrap();
                    assert_eq!(next_values(&held.worker, id), Ok(values), "{count} images");
                    // No second answer comes before the next request's.
                    let next = held.metadata("next.jpg");
                    assert_eq!(held.ids(1), [next]);
                    let mut expected: Vec<String> = match count {
                        // A read of no images asks once, so that a failed start is told.
                        0 => vec!["read_folder_values".to_string()],
                        _ => (0..count).step_by(10).map(chunk).collect(),
                    };
                    expected.push(metadata_of("next.jpg"));
                    assert_eq!(held.calls(), expected, "{count} images");
                }
            }
        }

        #[test]
        fn a_metadata_read_runs_between_two_chunks_and_one_at_a_time() {
            for processes in [1, 2] {
                let images = position_paths(31);
                let values = values_of(&images);
                let factory = positions_factory()
                    .with_folder_values(values.clone())
                    .with_images(HashMap::from([(images[25].clone(), Ok(Metadata::new()))]));
                let mut held = start_held(factory, "between", processes);
                let read = held.worker.read_ratings(images).unwrap();
                held.wait_in(0);
                // One of the folder's own images, one that is gone and one more.
                let own = held.metadata("25.jpg");
                let gone = held.metadata("gone.jpg");
                let third = held.metadata("3.jpg");
                held.go_on_to_the_end();

                match next_event(&held.worker) {
                    Event::MetadataRead { id, path, result } => {
                        assert_eq!((id, path), (own, PathBuf::from("25.jpg")));
                        assert!(result.is_ok(), "{result:?}");
                    }
                    other => panic!("expected the metadata, got {other:?}"),
                }
                match next_event(&held.worker) {
                    Event::MetadataRead { id, result, .. } => {
                        assert_eq!(id, gone);
                        assert!(result.is_err(), "{result:?}");
                    }
                    other => panic!("expected the metadata, got {other:?}"),
                }
                assert_eq!(held.ids(1), [third]);
                assert_eq!(next_values(&held.worker, read), Ok(values));
                assert_eq!(
                    held.calls(),
                    [
                        chunk(0),
                        metadata_of("25.jpg"),
                        chunk(10),
                        metadata_of("gone.jpg"),
                        chunk(20),
                        metadata_of("3.jpg"),
                        chunk(30),
                    ]
                );
            }
        }

        type Ask = fn(&mut MetadataWorker) -> std::result::Result<Option<RequestId>, SubmitError>;

        /// Every read; each gives one event.
        const READS: [(&str, Ask); 9] = [
            ("filter values", |w| {
                w.read_filter_values(Vec::new()).map(Some)
            }),
            ("positions", |w| {
                w.read_positions(Vec::new()).map(|(id, _)| Some(id))
            }),
            ("times and positions", |w| {
                w.read_times_and_positions(Vec::new())
                    .map(|(id, _)| Some(id))
            }),
            ("catalog values", |w| {
                w.read_catalog_values(Vec::new()).map(Some)
            }),
            ("a folder", |w| w.read_ratings(Vec::new()).map(Some)),
            ("one image again", |w| {
                w.read_rating_again("a.jpg".into()).map(Some)
            }),
            ("the focus point", |w| {
                w.read_focus_point("a.jpg".into()).map(Some)
            }),
            ("the editor's crop", |w| {
                w.read_editor_crop("missing.jpg".into()).map(Some)
            }),
            ("the camera's data", |w| {
                w.read_camera_data("a.jpg".into()).map(Some)
            }),
        ];

        /// A path that does not exist, so that a command that would change files changes none.
        fn missing(name: &str) -> PathBuf {
            std::env::temp_dir().join(format!(
                "rawstride-metadata-folder-read-missing-{}/{name}",
                std::process::id()
            ))
        }

        /// Everything that is not a read. Only the new options give no event.
        fn barriers() -> Vec<(&'static str, Ask)> {
            let barriers: [(&'static str, Ask); 10] = [
                ("options", |w| {
                    w.set_options(EditOptions::default()).map(|()| None)
                }),
                ("a rating", |w| {
                    w.write_rating(missing("a.jpg"), RatingChange::of_stars(Some(1)))
                        .map(Some)
                }),
                ("an orientation", |w| {
                    w.write_orientation(missing("a.jpg"), 6).map(Some)
                }),
                ("a capture time", |w| {
                    w.write_capture_time(missing("a.jpg"), shift("2026:12:29 10:00:00", 1))
                        .map(Some)
                }),
                ("edits", |w| {
                    w.write_edits(missing("a.jpg"), Vec::new()).map(Some)
                }),
                ("a template", |w| {
                    w.apply_template(missing("a.jpg"), headline_template("Test"))
                        .map(Some)
                }),
                ("a move", |w| {
                    w.move_image(missing("a.jpg"), missing("b"), Vec::new(), Vec::new())
                        .map(Some)
                }),
                ("a move back", |w| w.move_back(Vec::new()).map(Some)),
                ("a delete's preparation", |w| {
                    w.prepare_delete(vec![missing("a.jpg")], Vec::new(), Vec::new())
                        .map(Some)
                }),
                ("a delete", |w| {
                    w.delete_image(missing("a.jpg"), Vec::new(), Vec::new())
                        .map(Some)
                }),
            ];
            #[cfg(windows)]
            let folders: [(&'static str, Ask); 3] = [
                ("a folder's change", |w| {
                    w.change_folder(missing("a"), FolderAction::Rename("b".into()))
                        .map(Some)
                }),
                ("a folder's change undone", |w| {
                    w.undo_folder_change(missing("a"), missing("b"), FolderChangeKind::Rename)
                        .map(Some)
                }),
                ("a folder's delete", |w| {
                    w.delete_folder(Look {
                        folder: missing("a"),
                        ..Look::default()
                    })
                    .map(Some)
                }),
            ];
            #[cfg(not(windows))]
            let folders: [(&'static str, Ask); 0] = [];
            barriers.into_iter().chain(folders).collect()
        }

        #[test]
        fn a_metadata_read_goes_before_every_other_read() {
            for processes in [1, 2] {
                for (name, send) in READS {
                    let mut held = start_held(positions_factory(), "passes-reads", processes);
                    let read = held.worker.read_ratings(position_paths(21)).unwrap();
                    held.wait_in(0);
                    let other = send(&mut held.worker).unwrap().expect("a read has an id");
                    let metadata = held.metadata("m.jpg");
                    held.go_on_to_the_end();

                    assert_eq!(held.ids(3), [metadata, read, other], "{name}");
                    assert_eq!(
                        held.calls()[..4],
                        [chunk(0), metadata_of("m.jpg"), chunk(10), chunk(20)],
                        "{name}"
                    );
                }
            }
        }

        #[test]
        fn nothing_goes_before_a_write_a_move_a_delete_or_new_options() {
            for processes in [1, 2] {
                for (name, send) in barriers() {
                    let mut held = start_held(positions_factory(), "barriers", processes);
                    let read = held.worker.read_ratings(position_paths(31)).unwrap();
                    held.wait_in(0);
                    // One before it goes first; the one after it waits, also for the next chunks.
                    let before = held.metadata("before.jpg");
                    let barrier = send(&mut held.worker).unwrap();
                    let after = held.metadata("after.jpg");
                    held.go_on_to_the_end();

                    let expected: Vec<RequestId> = [Some(before), Some(read), barrier, Some(after)]
                        .into_iter()
                        .flatten()
                        .collect();
                    assert_eq!(held.ids(expected.len()), expected, "{name}");
                    let calls = held.calls();
                    assert_eq!(
                        calls[..5],
                        [
                            chunk(0),
                            metadata_of("before.jpg"),
                            chunk(10),
                            chunk(20),
                            chunk(30)
                        ],
                        "{name}"
                    );
                    assert_eq!(calls.last(), Some(&metadata_of("after.jpg")), "{name}");
                }
            }
        }

        #[test]
        fn a_metadata_read_after_a_write_of_the_image_sees_it() {
            for processes in [1, 2] {
                let images = position_paths(21);
                let stored = HashMap::from([(images[4].clone(), Ok(Metadata::new()))]);
                let factory = positions_factory().with_images(stored);
                let mut held = start_held(factory, "sees-the-write", processes);
                let read = held.worker.read_ratings(images.clone()).unwrap();
                held.wait_in(0);
                let edits = vec![set_text("photoshop:Headline", "New")];
                let write = held.worker.write_edits(images[4].clone(), edits).unwrap();
                let metadata = held.metadata("4.jpg");
                held.go_on_to_the_end();

                assert_eq!(held.ids(2), [read, write]);
                let Event::MetadataRead { id, result, .. } = next_event(&held.worker) else {
                    panic!("expected the metadata");
                };
                assert_eq!(id, metadata);
                let headline = result
                    .expect("the read should succeed")
                    .reconciled
                    .metadata
                    .get("photoshop:Headline")
                    .map(|property| property.value.clone());
                assert_eq!(headline, Some(crate::value::Value::Text("New".into())));
            }
        }

        /// With several write processes a write still waits for its turn when it was kept: the next
        /// is looked for among the commands kept while another write runs.
        #[test]
        fn kept_writes_go_before_those_still_in_the_queue() {
            let (writing_tx, writing) = mpsc::channel();
            let (resume_tx, resume_rx) = mpsc::channel::<()>();
            let resume_rx = Mutex::new(resume_rx);
            let factory = positions_factory().before_orientation(move |image| {
                let _ = writing_tx.send(image.to_path_buf());
                // Until the test drops the sender.
                let resumed = resume_rx.lock().unwrap().recv_timeout(LIMIT);
                assert_eq!(resumed, Err(mpsc::RecvTimeoutError::Disconnected));
            });
            let mut held = start_held(factory, "kept-writes", 2);
            let read = held.worker.read_ratings(position_paths(11)).unwrap();
            held.wait_in(0);
            let mut writes = Vec::new();
            for image in ["a.jpg", "b.jpg"] {
                writes.push(held.worker.write_orientation(image.into(), 6).unwrap());
            }
            held.go_on();
            held.wait_in(10);
            writes.push(held.worker.write_orientation("c.jpg".into(), 6).unwrap());
            held.go_on_to_the_end();

            assert_eq!(held.ids(1), [read]);
            // Both processes are busy with the first two.
            let mut busy: Vec<PathBuf> = (0..2)
                .map(|_| writing.recv_timeout(LIMIT).expect("a write should start"))
                .collect();
            busy.sort_unstable();
            assert_eq!(busy, [PathBuf::from("a.jpg"), PathBuf::from("b.jpg")]);
            drop(resume_tx);
            let mut answered = held.ids(3);
            answered.sort_unstable();
            assert_eq!(answered, writes);
        }

        #[test]
        fn new_options_sent_during_the_read_apply_from_their_turn() {
            for processes in [1, 2] {
                let factory = positions_factory();
                let fallbacks = factory.fallbacks();
                let mut held = start_held(factory, "options", processes);
                let read = held.worker.read_ratings(position_paths(21)).unwrap();
                held.wait_in(0);
                let before = held.metadata("before.jpg");
                held.worker
                    .set_options(EditOptions {
                        settings: WriteSettings::default(),
                        fallback: Fallback::Latin1,
                        ..EditOptions::default()
                    })
                    .unwrap();
                let after = held.metadata("after.jpg");
                held.go_on_to_the_end();

                assert_eq!(held.ids(3), [before, read, after]);
                assert_eq!(
                    *fallbacks.lock().unwrap(),
                    [Fallback::Windows1252, Fallback::Latin1]
                );
            }
        }

        #[test]
        fn a_second_folder_read_kept_during_the_first_lets_metadata_reads_through_too() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "two-folders", processes);
                let first = held.worker.read_ratings(position_paths(21)).unwrap();
                held.wait_in(0);
                let other: Vec<PathBuf> = (100..121)
                    .map(|number| PathBuf::from(format!("{number}.jpg")))
                    .collect();
                let second = held.worker.read_ratings(other).unwrap();
                let early = held.metadata("early.jpg");
                held.go_on();
                assert_eq!(held.ids(1), [early]);
                held.wait_in(10);
                held.go_on();
                held.wait_in(20);
                held.go_on();
                held.wait_in(100);
                let late = held.metadata("late.jpg");
                held.go_on_to_the_end();

                assert_eq!(held.ids(3), [first, late, second]);
                assert_eq!(
                    held.calls(),
                    [
                        chunk(0),
                        metadata_of("early.jpg"),
                        chunk(10),
                        chunk(20),
                        chunk(100),
                        metadata_of("late.jpg"),
                        chunk(110),
                        chunk(120),
                    ]
                );
            }
        }

        /// Sends focus point reads until the queue is full; their ids.
        fn fill(held: &mut Held) -> Vec<RequestId> {
            let mut sent = Vec::new();
            loop {
                match held.worker.read_focus_point("f.jpg".into()) {
                    Ok(id) => sent.push(id),
                    Err(SubmitError::QueueFull) => return sent,
                    Err(SubmitError::Stopped) => panic!("the worker stopped"),
                }
                assert!(sent.len() <= REQUEST_CAPACITY, "the queue never filled");
            }
        }

        #[test]
        fn no_more_commands_are_kept_than_the_queue_holds() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "full-of-others", processes);
                let read = held.worker.read_ratings(position_paths(41)).unwrap();
                held.wait_in(0);
                let mut expected = vec![read];
                expected.extend(fill(&mut held));
                assert_eq!(expected.len(), 1 + REQUEST_CAPACITY);
                held.go_on();
                held.wait_in(10);
                // All are kept, so the queue is empty: it takes as many again, one of them M.
                expected.push(held.metadata("m.jpg"));
                expected.extend(fill(&mut held));
                assert_eq!(expected.len(), 1 + 2 * REQUEST_CAPACITY);
                for first in [20, 30] {
                    held.go_on();
                    held.wait_in(first);
                    assert_eq!(
                        held.worker.read_focus_point("f.jpg".into()),
                        Err(SubmitError::QueueFull),
                        "before the chunk from {first}"
                    );
                }
                // The refused ones took numbers but were never sent.
                held.go_on_to_the_end();

                // M is not among the commands kept, so it waits for its turn.
                assert_eq!(held.ids(expected.len()), expected);
                assert_eq!(
                    held.calls()[..5],
                    [chunk(0), chunk(10), chunk(20), chunk(30), chunk(40)]
                );
            }
        }

        #[test]
        fn a_kept_metadata_read_that_runs_makes_room_for_one_command() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "room-for-one", processes);
                let read = held.worker.read_ratings(position_paths(31)).unwrap();
                held.wait_in(0);
                let metadata = held.metadata("m.jpg");
                let mut expected = vec![metadata, read];
                expected.extend(fill(&mut held));
                held.go_on();
                held.wait_in(10);
                // Seven are kept; the worker takes no more before the next chunk is read.
                let more = fill(&mut held);
                assert_eq!(more.len(), REQUEST_CAPACITY);
                expected.extend(more);
                held.go_on();
                held.wait_in(20);
                let one = fill(&mut held);
                assert_eq!(one.len(), 1);
                expected.extend(one);
                held.go_on_to_the_end();

                assert_eq!(held.ids(expected.len()), expected);
            }
        }

        #[test]
        fn a_full_event_queue_only_holds_the_worker() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "events-full", processes);
                // Answered and not taken: the event queue is full when the folder's read starts.
                let mut expected: Vec<RequestId> = (0..REQUEST_CAPACITY)
                    .map(|_| held.worker.read_focus_point("f.jpg".into()).unwrap())
                    .collect();
                let read = held.read_when_there_is_room(21);
                held.wait_in(0);
                expected.push(held.metadata("m.jpg"));
                expected.push(read);
                held.go_on_to_the_end();
                held.wait_for_call(&metadata_of("m.jpg"));

                assert_eq!(held.ids(expected.len()), expected);
                let calls = held.calls();
                assert_eq!(
                    calls[REQUEST_CAPACITY..],
                    [chunk(0), metadata_of("m.jpg"), chunk(10), chunk(20)]
                );
            }
        }

        #[test]
        fn a_failed_chunk_fails_the_whole_read_and_the_rest_is_not_read() {
            for processes in [1, 2] {
                let images = position_paths(31);
                let factory = positions_factory()
                    .with_folder_values(values_of(&images))
                    .with_failed_batch(images[10].clone());
                let mut held = start_held(factory, "failed-chunk", processes);
                let read = held.worker.read_ratings(images).unwrap();
                held.wait_in(0);
                let first = held.metadata("first.jpg");
                let second = held.metadata("second.jpg");
                held.go_on_to_the_end();

                assert_eq!(held.ids(1), [first]);
                assert_eq!(
                    next_values(&held.worker, read),
                    Err(crate::Error::ExifTool("fake backend: batch failed".into()).to_string())
                );
                assert_eq!(held.ids(1), [second]);
                assert_eq!(
                    held.calls(),
                    [
                        chunk(0),
                        metadata_of("first.jpg"),
                        chunk(10),
                        metadata_of("second.jpg")
                    ]
                );
            }
        }

        #[test]
        fn exiftool_that_ends_between_two_chunks_is_started_again() {
            // After every chunk, or after a chunk and the metadata read that follows it.
            for (calls, expected_starts) in [(1, 5), (2, 3)] {
                for processes in [1, 2] {
                    let images = position_paths(31);
                    let values = values_of(&images);
                    let factory = positions_factory()
                        .with_folder_values(values.clone())
                        .with_images(HashMap::from([(images[0].clone(), Ok(Metadata::new()))]))
                        .with_broken_after(calls);
                    let starts = factory.starts();
                    let name = format!("ends-between-{calls}");
                    let mut held = start_held(factory, &name, processes);
                    let read = held.worker.read_ratings(images).unwrap();
                    held.wait_in(0);
                    // With 1 the read of the metadata itself has a whole process.
                    let metadata = held.metadata(if calls == 1 { "0.jpg" } else { "gone.jpg" });
                    held.go_on_to_the_end();

                    let Event::MetadataRead { id, result, .. } = next_event(&held.worker) else {
                        panic!("expected the metadata");
                    };
                    assert_eq!(id, metadata);
                    assert_eq!(result.is_ok(), calls == 1, "{result:?}");
                    assert_eq!(next_values(&held.worker, read), Ok(values));
                    assert_eq!(starts.load(Ordering::Relaxed), expected_starts);
                }
            }
        }

        /// The same with the real protocol: the process ends without an answer to the second chunk.
        #[test]
        fn exiftool_that_ends_in_a_chunk_fails_the_read_and_the_next_read_works() {
            let folder = TempDir::new("folder-read-ends");
            let images: Vec<PathBuf> = (0..21)
                .map(|number| {
                    let raw = folder.path().join(format!("TN{number:04}.ARW"));
                    std::fs::write(&raw, b"not really a raw file").expect("write the fake RAW");
                    std::fs::write(raw.with_extension("xmp"), b"<x:xmpmeta/>")
                        .expect("write the sidecar");
                    raw
                })
                .collect();
            let (program, args) = fake_exiftool("exit-after-first-request");
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut worker =
                MetadataWorker::start_with(&program, &args, None).expect("worker should start");
            assert!(read_result(&mut worker, &images).is_err());
            assert_eq!(read_result(&mut worker, &images[..10]), Ok(HashMap::new()));
        }

        /// The events until the worker thread has ended.
        fn rest_of(events: &Receiver<Event>) -> Vec<RequestId> {
            let mut ids = Vec::new();
            loop {
                match events.recv_timeout(LIMIT) {
                    Ok(event) => ids.push(id_of(&event)),
                    Err(mpsc::RecvTimeoutError::Disconnected) => return ids,
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        panic!("the worker thread did not end; it answered {ids:?}")
                    }
                }
            }
        }

        #[test]
        fn dropping_the_worker_ends_the_read_after_its_chunk_and_runs_nothing_kept() {
            for processes in [1, 2] {
                // In the first chunk, in the second with commands kept, and in the last.
                for (count, chunks) in [(31, 1), (31, 2), (10, 1)] {
                    let name = format!("dropped-{count}-{chunks}");
                    let mut held = start_held(positions_factory(), &name, processes);
                    held.worker.read_ratings(position_paths(count)).unwrap();
                    held.wait_in(0);
                    held.worker.read_focus_point("f.jpg".into()).unwrap();
                    held.worker.write_orientation("w.jpg".into(), 6).unwrap();
                    held.metadata("m.jpg");
                    if chunks == 2 {
                        held.go_on();
                        held.wait_in(10);
                    }
                    let Held {
                        worker,
                        resume,
                        log,
                        _journal,
                        ..
                    } = held;
                    let events = worker.drop_keeping_events();
                    drop(resume);

                    assert_eq!(rest_of(&events), [] as [RequestId; 0], "{name}");
                    let read: Vec<String> = (0..chunks).map(|number| chunk(number * 10)).collect();
                    assert_eq!(*log.lock().unwrap(), read, "{name}");
                }
            }
        }

        #[test]
        fn a_worker_dropped_as_the_shell_does_it_ends_after_the_chunk() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "dropped-whole", processes);
                held.worker.read_ratings(position_paths(31)).unwrap();
                held.wait_in(0);
                held.metadata("m.jpg");
                let Held {
                    worker,
                    entered,
                    resume,
                    log,
                    _journal,
                } = held;
                drop(worker);
                drop(resume);
                assert_eq!(
                    entered.recv_timeout(LIMIT),
                    Err(mpsc::RecvTimeoutError::Disconnected),
                    "the worker thread should end without another chunk"
                );
                assert_eq!(*log.lock().unwrap(), [chunk(0)]);
            }
        }

        #[test]
        fn a_worker_dropped_during_a_metadata_read_between_two_chunks_reads_no_more() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "dropped-between", processes);
                let mut expected: Vec<RequestId> = (0..REQUEST_CAPACITY)
                    .map(|_| held.worker.read_focus_point("f.jpg".into()).unwrap())
                    .collect();
                held.read_when_there_is_room(21);
                held.wait_in(0);
                expected.push(held.metadata("m.jpg"));
                held.go_on_to_the_end();
                // Its answer finds no room before the worker is dropped and its events are taken.
                held.wait_for_call(&metadata_of("m.jpg"));
                let Held {
                    worker,
                    log,
                    _journal,
                    ..
                } = held;
                let events = worker.drop_keeping_events();

                assert_eq!(rest_of(&events), expected);
                assert_eq!(
                    log.lock().unwrap()[REQUEST_CAPACITY..],
                    [chunk(0), metadata_of("m.jpg")]
                );
            }
        }

        #[test]
        fn a_dropped_worker_runs_no_queued_request_with_one_process_either() {
            for processes in [1, 2] {
                let mut held = start_held(positions_factory(), "dropped-queued", processes);
                let filter = held.worker.read_filter_values(position_paths(1)).unwrap();
                held.wait_in(0);
                held.worker.read_focus_point("f.jpg".into()).unwrap();
                let Held {
                    worker,
                    resume,
                    log,
                    _journal,
                    ..
                } = held;
                let events = worker.drop_keeping_events();
                drop(resume);
                assert_eq!(rest_of(&events), [filter]);
                assert_eq!(*log.lock().unwrap(), ["read_metadata_many 0.jpg"]);
            }
        }

        /// Runs `commands` on this thread as the worker thread does with `processes` write
        /// processes, until all have run: their sender is gone from the start, `stopped` is not
        /// set. Gives the ids answered, and whether `kept` was still kept at the end.
        fn run_all(
            factory: FakeFactory,
            setup: &WriteSetup,
            kept: Option<KeptListing>,
            commands: Vec<Request>,
        ) -> (Vec<RequestId>, bool) {
            let (request_tx, requests) = mpsc::sync_channel(REQUEST_CAPACITY);
            for command in commands {
                request_tx.try_send(Command::Run(command)).unwrap();
            }
            drop(request_tx);
            let (event_tx, events) = mpsc::sync_channel(REQUEST_CAPACITY);
            let stopped = AtomicBool::new(false);
            let version = OnceLock::new();
            let mut own = OwnProcess {
                factory: Arc::new(factory),
                first_version: &version,
                running: None,
                delete_listing: DeleteListing { kept },
            };
            let mut incoming = Incoming::new(&requests, &stopped);
            match setup.write_processes {
                1 => run_serial(&mut own, Some(setup), &mut incoming, &event_tx),
                processes => run_pooled(&mut own, setup, processes, &mut incoming, &event_tx),
            }
            drop(event_tx);
            let ids = events.iter().map(|event| id_of(&event)).collect();
            (ids, own.delete_listing.kept.is_some())
        }

        #[test]
        fn what_was_kept_runs_when_the_request_sender_is_gone() {
            for processes in [1, 2] {
                let journal = TempDir::new(&format!("folder-read-sender-gone-{processes}"));
                let mut setup = test_setup(journal.path());
                setup.write_processes = processes;
                let metadata = |id, name: &str| Request::ReadMetadata {
                    id,
                    path: name.into(),
                };
                let factory = positions_factory();
                let log = factory.log();
                let (ids, _) = run_all(
                    factory,
                    &setup,
                    None,
                    vec![
                        Request::Read {
                            id: 1,
                            images: position_paths(21),
                        },
                        Request::ReadFocusPoint {
                            id: 2,
                            path: "f.jpg".into(),
                        },
                        metadata(3, "a.jpg"),
                        Request::WriteOrientation {
                            id: 4,
                            path: "w.jpg".into(),
                            orientation: 6,
                        },
                        metadata(5, "b.jpg"),
                    ],
                );
                assert_eq!(ids, [3, 1, 2, 4, 5]);
                assert_eq!(
                    *log.lock().unwrap(),
                    [
                        chunk(0),
                        metadata_of("a.jpg"),
                        chunk(10),
                        chunk(20),
                        "read_focus_point f.jpg".to_string(),
                        "write_orientation_safely w.jpg".to_string(),
                        metadata_of("b.jpg"),
                    ]
                );
            }
        }

        /// Notes the images released for a delete and takes the deleted image away, so that the
        /// delete stops there and nothing reaches the Recycle Bin.
        struct TakesTheImage {
            image: PathBuf,
            released: Arc<Mutex<Vec<PathBuf>>>,
        }

        impl ImageCheck for TakesTheImage {
            fn release(&self, _image: &Path) {}

            fn release_for_move(&self, image: &Path) {
                self.released.lock().unwrap().push(image.to_path_buf());
                if image == self.image {
                    std::fs::remove_file(image).expect("take the image away");
                }
            }

            fn check_copy(
                &self,
                _original: &Path,
                _copy: &Path,
                _kind: crate::reconcile::FileKind,
            ) -> std::result::Result<(), String> {
                Ok(())
            }
        }

        #[test]
        fn a_kept_write_drops_the_delete_listing_when_its_turn_comes() {
            for processes in [1, 2] {
                let journal = TempDir::new(&format!("folder-read-listing-{processes}-journal"));
                let folder = TempDir::new(&format!("folder-read-listing-{processes}"));
                let image = folder.path().join("a.jpg");
                std::fs::write(&image, b"a").unwrap();
                // Only the listing kept from an earlier delete holds the RAW beside the image: a
                // delete that releases it has used that listing.
                let raw = folder.path().join("a.arw");
                let kept = || {
                    let mut listing = FolderListing::default();
                    listing.insert("a.jpg".into());
                    listing.insert("a.arw".into());
                    KeptListing {
                        folder: folder.path().to_path_buf(),
                        modified: DiskDeleteFiles.modified(folder.path()).unwrap(),
                        listing,
                    }
                };
                let released = Arc::new(Mutex::new(Vec::new()));
                let checks = TakesTheImage {
                    image: image.clone(),
                    released: Arc::clone(&released),
                };
                let mut setup = setup_with(journal.path(), Arc::new(checks));
                setup.write_processes = processes;
                let delete = |id| Request::Delete {
                    id,
                    image: image.clone(),
                    image_extensions: strings(&["jpg", "arw"]),
                    suffixes: Vec::new(),
                };
                let commands = |write: bool| {
                    let mut commands = vec![
                        Request::Read {
                            id: 1,
                            images: position_paths(11),
                        },
                        delete(2),
                    ];
                    if write {
                        commands.push(Request::WriteOrientation {
                            id: 3,
                            path: "w.jpg".into(),
                            orientation: 6,
                        });
                        // The image is gone, so this one is refused before it looks for others.
                        commands.push(delete(4));
                    }
                    commands.push(Request::ReadFocusPoint {
                        id: 5,
                        path: "f.jpg".into(),
                    });
                    commands
                };
                // Without the write the listing is still kept at the end.
                let (ids, is_kept) =
                    run_all(positions_factory(), &setup, Some(kept()), commands(false));
                assert_eq!((ids, is_kept), (vec![1, 2, 5], true));
                assert_eq!(*released.lock().unwrap(), [image.clone(), raw.clone()]);

                // With it, the delete before it still uses the listing, and one after it cannot.
                released.lock().unwrap().clear();
                std::fs::write(&image, b"a").unwrap();
                let (ids, is_kept) =
                    run_all(positions_factory(), &setup, Some(kept()), commands(true));
                assert_eq!((ids, is_kept), (vec![1, 2, 3, 4, 5], false));
                assert_eq!(*released.lock().unwrap(), [image.clone(), raw]);
            }
        }
    }

    /// The tests below write through a real ExifTool (`exiftool` on PATH, or `PW_EXIFTOOL_PL`
    /// run through `perl`) and fail with an explanation when it is missing (docs/TESTING.md
    /// §4.5). The safe write uses Windows file operations.
    #[cfg(windows)]
    mod real_exiftool {
        use super::*;
        use crate::DateCreatedChange;
        use crate::ExifTool;
        use crate::MIN_EXIFTOOL_VERSION;
        use crate::iim::Fallback;
        use crate::reconcile::FileKind;
        use crate::safe_write::{OriginalState, Stage, WriteReport};
        use crate::write_plan::WriteSettings;

        #[path = "../../../../../rawstride-thumbcache/src/jpeg_fixture.rs"]
        mod jpeg_fixture;

        /// The ExifTool program and its leading arguments; panics when ExifTool does not answer.
        fn exiftool() -> (String, Vec<String>) {
            let (program, args, source) = match std::env::var("PW_EXIFTOOL_PL") {
                Ok(pl) => (
                    "perl".to_string(),
                    vec![pl.clone()],
                    format!("perl {pl} (PW_EXIFTOOL_PL)"),
                ),
                Err(_) => (
                    "exiftool".to_string(),
                    Vec::new(),
                    "exiftool on PATH".into(),
                ),
            };
            let pre_args: Vec<&str> = args.iter().map(String::as_str).collect();
            let answered = ExifTool::start_with(&program, &pre_args)
                .and_then(|mut tool| tool.execute(&["-ver".to_string()]));
            if let Err(error) = answered {
                panic!(
                    "ExifTool is required for this test but does not answer from {source}: \
                     {error}. Install ExifTool or set PW_EXIFTOOL_PL (docs/TESTING.md §4.5)."
                );
            }
            (program, args)
        }

        fn start(checks: Arc<dyn ImageCheck + Send + Sync>, journal: &Path) -> MetadataWorker {
            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            MetadataWorker::start_with(&program, &args, Some(setup_with(journal, checks)))
                .expect("worker should start")
        }

        fn jpeg(folder: &Path) -> PathBuf {
            let path = folder.join("bild.jpg");
            std::fs::write(&path, jpeg_fixture::SMALL).expect("write the JPEG");
            path
        }

        #[test]
        #[ignore = "requires ExifTool"]
        fn positions_read_preserves_xmp_and_location_created_sources() {
            let folder = TempDir::new("position-sources");
            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut tool = ExifTool::start_with(&program, &args).unwrap();
            let xmp = folder.path().join("xmp.jpg");
            let location = folder.path().join("location.jpg");
            let empty = folder.path().join("empty.jpg");
            for path in [&xmp, &location, &empty] {
                std::fs::write(path, jpeg_fixture::SMALL).unwrap();
            }
            for (path, tags) in [
                (
                    &xmp,
                    &["-XMP-exif:GPSLatitude=59.5", "-XMP-exif:GPSLongitude=18.25"][..],
                ),
                (
                    &location,
                    &["-XMP-iptcExt:LocationCreated#=[{GPSLatitude=59.5,GPSLongitude=18.25}]"][..],
                ),
            ] {
                let mut command = vec!["-overwrite_original".to_owned()];
                command.extend(tags.iter().map(|tag| (*tag).to_owned()));
                command.push(path.to_str().unwrap().to_owned());
                tool.execute(&command).unwrap();
            }
            let mut worker = MetadataWorker::start_with(&program, &args, None).unwrap();
            let (id, _) = worker
                .read_positions(vec![xmp.clone(), location.clone(), empty.clone()])
                .unwrap();
            assert_eq!(
                positions_chunk(&worker, id, (3, 3)),
                [
                    (xmp, Ok((Some(position(PositionSource::Xmp)), true, None))),
                    (
                        location,
                        Ok((Some(position(PositionSource::LocationCreated)), false, None))
                    ),
                    (empty, Ok((None, false, None))),
                ]
            );
            positions_finished(&worker, id, false);
        }

        fn entries(folder: &Path) -> Vec<PathBuf> {
            std::fs::read_dir(folder)
                .expect("read the folder")
                .map(|entry| entry.expect("folder entry").path())
                .collect()
        }

        /// An image check whose copy check always fails.
        struct FailingCheck;

        impl ImageCheck for FailingCheck {
            fn release(&self, _image: &Path) {}

            fn release_for_move(&self, _image: &Path) {}

            fn check_copy(
                &self,
                _original: &Path,
                _copy: &Path,
                _kind: FileKind,
            ) -> std::result::Result<(), String> {
                Err("the test check refuses the copy".to_string())
            }
        }

        #[test]
        fn the_real_exiftool_is_new_enough_within_five_seconds() {
            let journal = TempDir::new("real-version-journal");
            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let worker =
                MetadataWorker::start_with(&program, &args, Some(test_setup(journal.path())))
                    .expect("worker should start");
            match wait_for_version(&worker, Duration::from_secs(5)) {
                Some(Ok(version)) => assert!(
                    version >= MIN_EXIFTOOL_VERSION,
                    "ExifTool {version} is older than {MIN_EXIFTOOL_VERSION}"
                ),
                other => panic!("expected the version within 5 s, got {other:?}"),
            }
        }

        #[test]
        fn a_rating_is_written_safely_and_leaves_an_empty_journal() {
            let folder = TempDir::new("safe-jpeg");
            let journal = TempDir::new("safe-jpeg-journal");
            let image = jpeg(folder.path());
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            assert_eq!(write_result(&mut worker, &image), Ok(()));

            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
            assert_eq!(entries(folder.path()), vec![image.clone()]);
            let ratings = read_result(&mut worker, std::slice::from_ref(&image))
                .expect("the ratings should be read");
            assert_eq!(ratings.get(&image).and_then(|rating| rating.stars), Some(3));
        }

        #[test]
        fn an_orientation_sent_after_a_rating_is_answered_after_it() {
            let folder = TempDir::new("orientation-after-rating");
            let journal = TempDir::new("orientation-after-rating-journal");
            let raw = folder.path().join("TN0001.ARW");
            std::fs::write(&raw, b"FAKE_RAW").expect("write the fake RAW");
            let sidecar = folder.path().join("TN0001.xmp");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let rating = RatingChange::of_stars(Some(3));
            let rating_id = worker
                .write_rating(raw.clone(), rating)
                .expect("request should be accepted");
            let orientation_id = worker
                .write_orientation(raw.clone(), 6)
                .expect("request should be accepted");

            match next_event(&worker) {
                Event::RatingWritten { id, result, .. } => {
                    assert_eq!(id, rating_id);
                    assert_eq!(result, Ok(()));
                }
                other => panic!("expected the rating first, got {other:?}"),
            }
            match next_event(&worker) {
                Event::OrientationWritten {
                    id,
                    orientation,
                    result,
                    ..
                } => {
                    assert_eq!(id, orientation_id);
                    assert_eq!(orientation, 6);
                    assert_eq!(result, Ok(()));
                }
                other => panic!("expected the orientation second, got {other:?}"),
            }
            let mut et = direct();
            assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "3");
            assert_eq!(tag(&mut et, &sidecar, "XMP-tiff:Orientation#"), "6");
            assert_eq!(std::fs::read(&raw).expect("read the RAW"), b"FAKE_RAW");
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        #[test]
        fn a_read_only_jpeg_is_read_only() {
            let folder = TempDir::new("read-only-jpeg");
            let journal = TempDir::new("read-only-jpeg-journal");
            let image = jpeg(folder.path());
            let writable = std::fs::metadata(&image).expect("metadata").permissions();
            let mut read_only = writable.clone();
            read_only.set_readonly(true);
            std::fs::set_permissions(&image, read_only).expect("set read-only");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let result = write_result(&mut worker, &image);

            std::fs::set_permissions(&image, writable).expect("restore the permissions");
            assert_eq!(result, Err(WriteError::ReadOnly));
            assert_eq!(std::fs::read(&image).expect("read"), jpeg_fixture::SMALL);
        }

        #[test]
        fn a_failing_image_check_is_not_safe_and_the_file_is_intact() {
            let folder = TempDir::new("failing-check");
            let journal = TempDir::new("failing-check-journal");
            let image = jpeg(folder.path());
            let mut worker = start(Arc::new(FailingCheck), journal.path());

            let result = write_result(&mut worker, &image);

            match result {
                Err(WriteError::NotSafe {
                    stage, original, ..
                }) => {
                    assert_eq!(stage, Stage::ImageCheck);
                    assert_eq!(original, OriginalState::Intact);
                }
                other => panic!("expected NotSafe with Intact, got {other:?}"),
            }
            assert_eq!(std::fs::read(&image).expect("read"), jpeg_fixture::SMALL);
            assert_eq!(entries(folder.path()), vec![image.clone()]);
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        /// An ExifTool of the test's own, to prepare and inspect files beside the worker's.
        fn direct() -> ExifTool {
            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            ExifTool::start_with(&program, &args).expect("ExifTool should start")
        }

        /// Writes `tags` to `file` with `et`.
        fn write_tags(et: &mut ExifTool, file: &Path, tags: &[&str]) {
            let mut args = vec!["-overwrite_original".to_string()];
            args.extend(tags.iter().map(|tag| (*tag).to_string()));
            args.push(file.to_string_lossy().into_owned());
            let out = et.execute(&args).expect("ExifTool should answer");
            assert!(
                out.contains("1 image files updated"),
                "ExifTool did not write {}: {out}",
                file.display()
            );
        }

        /// The value of the tag `name` in `file` as ExifTool prints it, `-` when it is missing.
        fn tag(et: &mut ExifTool, file: &Path, name: &str) -> String {
            et.execute(&[
                "-s3".to_string(),
                "-f".to_string(),
                format!("-{name}"),
                file.to_string_lossy().into_owned(),
            ])
            .expect("ExifTool should answer")
            .trim()
            .to_string()
        }

        /// T712: the worker's chunks give what one ExifTool call for the whole folder gives.
        #[test]
        fn a_folder_read_in_chunks_gives_the_same_as_one_call() {
            let folder = TempDir::new("folder-read-real");
            let mut tool = direct();
            let mut images: Vec<PathBuf> = Vec::new();
            for number in 0..23 {
                let image = folder.path().join(format!("TN{number:04} \u{e5}.jpg"));
                std::fs::write(&image, jpeg_fixture::SMALL).expect("write the JPEG");
                let tags: &[&str] = match number % 5 {
                    0 => &["-XMP-xmp:Rating=4", "-XMP-xmp:Label=Red"],
                    1 => &["-XMP-tiff:Orientation#=6"],
                    2 => &["-XMP-exif:DateTimeOriginal=2026:12:29 10:00:00.12+01:00"],
                    3 => &[
                        "-XMP-xmpMM:PreservedFileName=IMG_1.JPG",
                        "-XMP-xmp:Rating=-1",
                    ],
                    _ => &[],
                };
                if !tags.is_empty() {
                    write_tags(&mut tool, &image, tags);
                }
                images.push(image);
            }
            // Two RAW files with one sidecar, in different chunks; a RAW without a sidecar, a file
            // that is not an image, one that is gone and one ExifTool cannot read.
            let first = folder.path().join("pair.ARW");
            let second = folder.path().join("pair.CR3");
            let bare = folder.path().join("bare.ARW");
            let broken = folder.path().join("broken.jpg");
            for file in [&first, &second, &bare, &broken] {
                std::fs::write(file, b"not really an image").expect("write the file");
            }
            let sidecar = folder.path().join("pair.xmp");
            write_new_sidecar(&mut tool, &sidecar);
            images.insert(1, first.clone());
            images.insert(12, second.clone());
            images.extend([
                bare,
                folder.path().join("notes.txt"),
                folder.path().join("gone.jpg"),
                broken,
            ]);
            assert_eq!(images.len(), 29);

            let expected = tool.read_folder_values(&images).expect("one call");
            for image in [&first, &second] {
                assert_eq!(expected.ratings[image].stars, Some(2), "{image:?}");
            }
            assert!(!expected.orientations.is_empty());
            assert!(!expected.capture_times.is_empty());
            assert!(!expected.preserved_names.is_empty());

            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let mut worker = MetadataWorker::start_with(&program, &args, None).unwrap();
            let sent = worker.read_ratings(images).unwrap();
            let Event::RatingsRead {
                id,
                result,
                orientations,
                capture_times,
                preserved_names,
            } = next_event(&worker)
            else {
                panic!("expected the folder's values");
            };
            assert_eq!(id, sent);
            assert_eq!(result, Ok(expected.ratings));
            assert_eq!(orientations, expected.orientations);
            assert_eq!(capture_times, expected.capture_times);
            assert_eq!(preserved_names, expected.preserved_names);
        }

        /// Makes a sidecar with two stars.
        fn write_new_sidecar(et: &mut ExifTool, sidecar: &Path) {
            let out = et
                .execute(&[
                    "-XMP-xmp:Rating=2".to_string(),
                    sidecar.to_string_lossy().into_owned(),
                ])
                .expect("ExifTool should answer");
            assert!(out.contains("1 image files created"), "{out}");
        }

        /// The value `read` holds for `property`.
        fn value(read: &MetadataRead, property: &str) -> Option<crate::value::Value> {
            read.reconciled
                .metadata
                .get(property)
                .map(|stored| stored.value.clone())
        }

        fn text(text: &str) -> Option<crate::value::Value> {
            Some(crate::value::Value::Text(text.to_string()))
        }

        #[test]
        fn read_metadata_gives_the_headline_of_a_jpeg() {
            let folder = TempDir::new("read-headline");
            let journal = TempDir::new("read-headline-journal");
            let image = jpeg(folder.path());
            write_tags(&mut direct(), &image, &["-XMP-photoshop:Headline=Rubrik"]);
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let read = metadata_result(&mut worker, &image).expect("the metadata should be read");

            assert_eq!(value(&read, "photoshop:Headline"), text("Rubrik"));
        }

        #[test]
        fn read_metadata_of_a_missing_file_is_an_error() {
            let folder = TempDir::new("read-missing");
            let journal = TempDir::new("read-missing-journal");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let result = metadata_result(&mut worker, &folder.path().join("saknas.jpg"));

            assert!(result.is_err(), "{result:?}");
        }

        fn focus_point_result(
            worker: &mut MetadataWorker,
            path: &Path,
        ) -> std::result::Result<Option<FocusPoint>, String> {
            let id = worker
                .read_focus_point(path.to_path_buf())
                .expect("request should be accepted");
            match next_event(worker) {
                Event::FocusPointRead {
                    id: event_id,
                    path: event_path,
                    result,
                } => {
                    assert_eq!(event_id, id);
                    assert_eq!(event_path, path);
                    result
                }
                other => panic!("unexpected event {other:?}"),
            }
        }

        #[test]
        fn read_focus_point_skips_unsupported_paths() {
            let folder = TempDir::new("focus-point-png");
            let journal = TempDir::new("focus-point-png-journal");
            let image = folder.path().join("bild.png");
            std::fs::write(&image, jpeg_fixture::SMALL).expect("write the JPEG as a PNG");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            assert_eq!(focus_point_result(&mut worker, &image), Ok(None));
            // ExifTool would return an error for a missing file if the read reached it.
            std::fs::remove_file(&image).expect("remove the PNG");
            assert_eq!(focus_point_result(&mut worker, &image), Ok(None));
        }

        #[test]
        fn read_focus_point_of_jpeg_without_sony_tags_has_no_point() {
            let folder = TempDir::new("focus-point-jpeg");
            let journal = TempDir::new("focus-point-jpeg-journal");
            let image = jpeg(folder.path());
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            assert_eq!(focus_point_result(&mut worker, &image), Ok(None));
        }

        #[test]
        fn read_focus_point_of_arw_without_sony_tags_has_no_point() {
            let folder = TempDir::new("focus-point-no-tags");
            let journal = TempDir::new("focus-point-no-tags-journal");
            let image = folder.path().join("bild.arw");
            std::fs::write(&image, jpeg_fixture::SMALL).expect("write the JPEG as an ARW");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            assert_eq!(focus_point_result(&mut worker, &image), Ok(None));
        }

        #[test]
        fn read_focus_point_of_a_missing_arw_is_an_error() {
            let folder = TempDir::new("focus-point-missing");
            let journal = TempDir::new("focus-point-missing-journal");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let result = focus_point_result(&mut worker, &folder.path().join("saknas.arw"));

            assert!(result.is_err(), "{result:?}");
        }

        fn camera_data_result(
            worker: &mut MetadataWorker,
            path: &Path,
        ) -> std::result::Result<CameraData, String> {
            let id = worker
                .read_camera_data(path.to_path_buf())
                .expect("request should be accepted");
            match next_event(worker) {
                Event::CameraDataRead {
                    id: event_id,
                    path: event_path,
                    result,
                } => {
                    assert_eq!(event_id, id);
                    assert_eq!(event_path, path);
                    result
                }
                other => panic!("unexpected event {other:?}"),
            }
        }

        #[test]
        fn reads_camera_data_of_a_jpeg() {
            let folder = TempDir::new("camera-data-jpeg");
            let journal = TempDir::new("camera-data-jpeg-journal");
            let image = jpeg(folder.path());
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let data = camera_data_result(&mut worker, &image).expect("read JPEG camera data");

            assert_eq!(
                data.groups.first().map(|group| group.name.as_str()),
                Some("System")
            );
            assert!(data.groups.iter().any(|group| group.name == "File"));
        }

        #[test]
        fn read_camera_data_of_a_missing_jpeg_is_an_error() {
            let folder = TempDir::new("camera-data-missing");
            let journal = TempDir::new("camera-data-missing-journal");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let result = camera_data_result(&mut worker, &folder.path().join("saknas.jpg"));

            assert!(result.is_err(), "{result:?}");
        }

        #[test]
        fn a_headline_edit_is_written_and_read_back() {
            let folder = TempDir::new("edits-headline");
            let journal = TempDir::new("edits-headline-journal");
            let image = jpeg(folder.path());
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let report = edits_result(
                &mut worker,
                &image,
                vec![set_text("photoshop:Headline", "Rubrik")],
            )
            .expect("the edits should be written");

            assert_eq!(
                report.report,
                WriteReport::Written {
                    target: image.clone()
                }
            );
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
            let read = metadata_result(&mut worker, &image).expect("the metadata should be read");
            assert_eq!(value(&read, "photoshop:Headline"), text("Rubrik"));
        }

        #[test]
        fn set_options_with_create_iim_writes_the_city_to_iim() {
            let folder = TempDir::new("options-create-iim");
            let journal = TempDir::new("options-create-iim-journal");
            let image = jpeg(folder.path());
            let mut et = direct();
            assert_eq!(
                tag(&mut et, &image, "IPTC:City"),
                "-",
                "the fixture has IIM"
            );
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            worker
                .set_options(EditOptions {
                    settings: WriteSettings { create_iim: true },
                    fallback: Fallback::default(),
                    ..EditOptions::default()
                })
                .expect("the options should be accepted");
            edits_result(
                &mut worker,
                &image,
                vec![set_text("photoshop:City", "Lund")],
            )
            .expect("the edits should be written");

            assert_eq!(tag(&mut et, &image, "IPTC:City"), "Lund");
        }

        /// T266: a worker over the real ExifTool with `n` write processes.
        fn start_pooled(journal: &Path, n: usize) -> MetadataWorker {
            let (program, args) = exiftool();
            let args: Vec<&str> = args.iter().map(String::as_str).collect();
            let setup = WriteSetup {
                write_processes: n,
                ..test_setup(journal)
            };
            MetadataWorker::start_with(&program, &args, Some(setup)).expect("worker should start")
        }

        #[test]
        fn eight_copies_are_written_with_four_processes() {
            let folder = TempDir::new("pooled-eight");
            let journal = TempDir::new("pooled-eight-journal");
            let images: Vec<PathBuf> = (0..8)
                .map(|number| {
                    let path = folder.path().join(format!("bild{number}.jpg"));
                    std::fs::write(&path, jpeg_fixture::SMALL).expect("write the JPEG");
                    path
                })
                .collect();
            let mut worker = start_pooled(journal.path(), 4);

            let mut ids = Vec::new();
            for (number, image) in images.iter().enumerate() {
                let stars = i8::try_from(number % 5 + 1).expect("a small number");
                let rating = RatingChange::of_stars(Some(stars));
                let deadline = Instant::now() + Duration::from_secs(60);
                loop {
                    match worker.write_rating(image.clone(), rating.clone()) {
                        Ok(id) => {
                            ids.push((id, image.clone(), stars));
                            break;
                        }
                        Err(SubmitError::QueueFull) if Instant::now() < deadline => {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        Err(error) => panic!("the write was not accepted: {error:?}"),
                    }
                }
            }
            let mut answered = Vec::new();
            let deadline = Instant::now() + Duration::from_secs(120);
            while answered.len() < ids.len() {
                match worker.try_recv() {
                    Ok(Event::RatingWritten { id, result, .. }) => {
                        assert_eq!(result, Ok(()), "write {id}");
                        answered.push(id);
                    }
                    Ok(other) => panic!("unexpected event {other:?}"),
                    Err(TryRecvError::Empty) if Instant::now() < deadline => {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    Err(error) => panic!("not every write answered: {error:?}"),
                }
            }

            answered.sort_unstable();
            let mut sent: Vec<RequestId> = ids.iter().map(|(id, _, _)| *id).collect();
            sent.sort_unstable();
            assert_eq!(answered, sent);
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
            let mut et = direct();
            for (_, image, stars) in &ids {
                assert_eq!(tag(&mut et, image, "XMP-xmp:Rating"), stars.to_string());
            }
            let mut left = entries(folder.path());
            left.sort();
            assert_eq!(left, images);
        }

        #[test]
        fn dropping_the_worker_while_writes_run_leaves_each_file_unchanged_or_written() {
            let folder = TempDir::new("pooled-drop");
            let journal = TempDir::new("pooled-drop-journal");
            let images: Vec<PathBuf> = (0..8)
                .map(|number| {
                    let path = folder.path().join(format!("drop{number}.jpg"));
                    std::fs::write(&path, jpeg_fixture::SMALL).expect("write the JPEG");
                    path
                })
                .collect();
            let mut worker = start_pooled(journal.path(), 4);
            let rating = RatingChange::of_stars(Some(4));
            for image in &images {
                let deadline = Instant::now() + Duration::from_secs(60);
                loop {
                    match worker.write_rating(image.clone(), rating.clone()) {
                        Ok(_) => break,
                        Err(SubmitError::QueueFull) if Instant::now() < deadline => {
                            std::thread::sleep(Duration::from_millis(20));
                        }
                        Err(error) => panic!("the write was not accepted: {error:?}"),
                    }
                }
            }
            // The first answer: the pool's processes are writing now.
            match next_event(&worker) {
                Event::RatingWritten { result, .. } => assert_eq!(result, Ok(())),
                other => panic!("unexpected event {other:?}"),
            }

            drop(worker);

            // The worker thread is not joined: wait until the journal is empty and only the
            // images are left, and still so two seconds later (the started writes have ended).
            let settled = || {
                entries(journal.path()).is_empty() && entries(folder.path()).len() == images.len()
            };
            let deadline = Instant::now() + Duration::from_secs(60);
            loop {
                if settled() {
                    std::thread::sleep(Duration::from_secs(2));
                    if settled() {
                        break;
                    }
                }
                assert!(
                    Instant::now() < deadline,
                    "journal entries or temporary files left: {:?}, {:?}",
                    entries(journal.path()),
                    entries(folder.path())
                );
                std::thread::sleep(Duration::from_millis(50));
            }
            let mut et = direct();
            let mut written = 0;
            for image in &images {
                let bytes = std::fs::read(image).expect("read the image");
                if bytes != jpeg_fixture::SMALL {
                    assert_eq!(
                        tag(&mut et, image, "XMP-xmp:Rating"),
                        "4",
                        "{} is changed but not written",
                        image.display()
                    );
                    written += 1;
                }
            }
            assert!(
                written >= 1,
                "the write answered before the drop is missing"
            );
        }

        #[test]
        fn set_options_between_two_writes_with_two_processes() {
            let folder = TempDir::new("pooled-options");
            let journal = TempDir::new("pooled-options-journal");
            let before = folder.path().join("before.jpg");
            let after = folder.path().join("after.jpg");
            std::fs::write(&before, jpeg_fixture::SMALL).expect("write the JPEG");
            std::fs::write(&after, jpeg_fixture::SMALL).expect("write the JPEG");
            let mut worker = start_pooled(journal.path(), 2);

            let first = worker
                .write_edits(before.clone(), vec![set_text("photoshop:City", "Lund")])
                .expect("request should be accepted");
            worker
                .set_options(EditOptions {
                    settings: WriteSettings { create_iim: true },
                    fallback: Fallback::default(),
                    ..EditOptions::default()
                })
                .expect("the options should be accepted");
            let second = worker
                .write_edits(after.clone(), vec![set_text("photoshop:City", "Lund")])
                .expect("request should be accepted");
            let mut answered = Vec::new();
            for _ in 0..2 {
                match next_event(&worker) {
                    Event::EditsWritten { id, result, .. } => {
                        assert!(result.is_ok(), "{result:?}");
                        answered.push(id);
                    }
                    other => panic!("unexpected event {other:?}"),
                }
            }
            answered.sort_unstable();
            assert_eq!(answered, vec![first, second]);

            let mut et = direct();
            assert_eq!(tag(&mut et, &before, "XMP-photoshop:City"), "Lund");
            assert_eq!(tag(&mut et, &before, "IPTC:City"), "-");
            assert_eq!(tag(&mut et, &after, "XMP-photoshop:City"), "Lund");
            assert_eq!(tag(&mut et, &after, "IPTC:City"), "Lund");
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        const T0: &str = "2026:11:04 10:15:30";
        const T1: &str = "2026:11:04 11:15:30";
        const T2: &str = "2026:11:04 12:15:30";

        /// A fake RAW whose sidecar holds the capture time [`T0`]; the RAW and the sidecar.
        fn raw_with_capture_time(folder: &Path) -> (PathBuf, PathBuf) {
            let raw = folder.join("TN0001.ARW");
            std::fs::write(&raw, b"FAKE_RAW").expect("write the fake RAW");
            let sidecar = folder.join("TN0001.xmp");
            std::fs::write(
                &sidecar,
                r#"<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>
<x:xmpmeta xmlns:x='adobe:ns:meta/'>
  <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>
    <rdf:Description rdf:about='' xmlns:exif='http://ns.adobe.com/exif/1.0/'>
      <exif:DateTimeOriginal>2026-11-04T10:15:30</exif:DateTimeOriginal>
    </rdf:Description>
  </rdf:RDF>
</x:xmpmeta>
<?xpacket end='w'?>"#,
            )
            .expect("write the sidecar");
            (raw, sidecar)
        }

        /// The fixture as `name` in `folder` with the capture time [`T0`] and `tags`.
        fn jpeg_with_capture_time(
            et: &mut ExifTool,
            folder: &Path,
            name: &str,
            tags: &[&str],
        ) -> PathBuf {
            let path = folder.join(name);
            std::fs::write(&path, jpeg_fixture::SMALL).expect("write the JPEG");
            let mut all = vec!["-ExifIFD:DateTimeOriginal=2026:11:04 10:15:30"];
            all.extend_from_slice(tags);
            write_tags(et, &path, &all);
            path
        }

        /// The report of a write from `old` to `new` without a notice.
        fn written(old: &str, new: &str, date_created: DateCreatedChange) -> CaptureTimeReport {
            CaptureTimeReport::Written {
                old: old.to_string(),
                new: new.to_string(),
                date_created,
                notices: Vec::new(),
            }
        }

        #[test]
        fn three_shifts_of_one_raw_run_in_order_and_the_stale_one_is_changed() {
            let folder = TempDir::new("three-shifts");
            let journal = TempDir::new("three-shifts-journal");
            let (raw, sidecar) = raw_with_capture_time(folder.path());
            let mut worker = start_pooled(journal.path(), 2);

            let sent: Vec<(RequestId, CaptureTimeChange)> = [T0, T1, T0]
                .into_iter()
                .map(|expected| {
                    let change = shift(expected, 3600);
                    let id = worker
                        .write_capture_time(raw.clone(), change.clone())
                        .expect("request should be accepted");
                    (id, change)
                })
                .collect();
            let results: Vec<_> = sent
                .iter()
                .map(|(id, change)| next_capture_time(&worker, *id, &raw, change))
                .collect();

            assert_eq!(
                results,
                vec![
                    Ok(written(T0, T1, DateCreatedChange::NotPresent)),
                    Ok(written(T1, T2, DateCreatedChange::NotPresent)),
                    Ok(CaptureTimeReport::Changed {
                        found: T2.to_string()
                    }),
                ]
            );
            let mut et = direct();
            assert_eq!(tag(&mut et, &sidecar, "XMP-exif:DateTimeOriginal"), T2);
            assert_eq!(std::fs::read(&raw).expect("read the RAW"), b"FAKE_RAW");
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        #[test]
        fn a_rating_a_shift_and_an_orientation_of_one_raw_are_answered_in_order() {
            let folder = TempDir::new("shift-between");
            let journal = TempDir::new("shift-between-journal");
            let (raw, sidecar) = raw_with_capture_time(folder.path());
            let mut worker = start_pooled(journal.path(), 2);

            let rating = RatingChange::of_stars(Some(3));
            let change = shift(T0, 3600);
            let rating_id = worker
                .write_rating(raw.clone(), rating)
                .expect("request should be accepted");
            let shift_id = worker
                .write_capture_time(raw.clone(), change.clone())
                .expect("request should be accepted");
            let orientation_id = worker
                .write_orientation(raw.clone(), 6)
                .expect("request should be accepted");

            match next_event(&worker) {
                Event::RatingWritten { id, result, .. } => {
                    assert_eq!(id, rating_id);
                    assert_eq!(result, Ok(()));
                }
                other => panic!("expected the rating first, got {other:?}"),
            }
            assert_eq!(
                next_capture_time(&worker, shift_id, &raw, &change),
                Ok(written(T0, T1, DateCreatedChange::NotPresent))
            );
            match next_event(&worker) {
                Event::OrientationWritten { id, result, .. } => {
                    assert_eq!(id, orientation_id);
                    assert_eq!(result, Ok(()));
                }
                other => panic!("expected the orientation third, got {other:?}"),
            }
            let mut et = direct();
            assert_eq!(tag(&mut et, &sidecar, "XMP-xmp:Rating"), "3");
            assert_eq!(tag(&mut et, &sidecar, "XMP-exif:DateTimeOriginal"), T1);
            assert_eq!(tag(&mut et, &sidecar, "XMP-tiff:Orientation#"), "6");
            assert_eq!(std::fs::read(&raw).expect("read the RAW"), b"FAKE_RAW");
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        #[test]
        fn a_shift_of_a_read_only_jpeg_fails_and_the_other_is_written() {
            let folder = TempDir::new("shift-read-only");
            let journal = TempDir::new("shift-read-only-journal");
            let mut et = direct();
            let locked = jpeg_with_capture_time(&mut et, folder.path(), "locked.jpg", &[]);
            let open = jpeg_with_capture_time(&mut et, folder.path(), "open.jpg", &[]);
            let bytes = std::fs::read(&locked).expect("read the JPEG");
            let writable = std::fs::metadata(&locked).expect("metadata").permissions();
            let mut read_only = writable.clone();
            read_only.set_readonly(true);
            std::fs::set_permissions(&locked, read_only).expect("set read-only");
            let mut worker = start_pooled(journal.path(), 2);

            let locked_id = worker
                .write_capture_time(locked.clone(), shift(T0, 3600))
                .expect("request should be accepted");
            let open_id = worker
                .write_capture_time(open.clone(), shift(T0, 3600))
                .expect("request should be accepted");
            let events = [next_event(&worker), next_event(&worker)];

            let after = std::fs::read(&locked);
            std::fs::set_permissions(&locked, writable).expect("restore the permissions");
            let mut results = HashMap::new();
            for event in events {
                match event {
                    Event::CaptureTimeWritten {
                        id,
                        path,
                        change,
                        result,
                        met_other,
                        note: _,
                    } => {
                        assert!(!met_other, "no other program is there");
                        assert_eq!(change, shift(T0, 3600));
                        results.insert(id, (path, result));
                    }
                    other => panic!("unexpected event {other:?}"),
                }
            }
            assert_eq!(
                results.remove(&locked_id),
                Some((locked, Err(WriteError::ReadOnly)))
            );
            assert_eq!(after.expect("read the JPEG"), bytes);
            assert_eq!(
                results.remove(&open_id),
                Some((
                    open.clone(),
                    Ok(written(T0, T1, DateCreatedChange::NotPresent))
                ))
            );
            assert_eq!(tag(&mut et, &open, "ExifIFD:DateTimeOriginal"), T1);
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        #[test]
        fn a_shift_uses_the_options_current_when_it_is_sent() {
            let folder = TempDir::new("shift-options");
            let journal = TempDir::new("shift-options-journal");
            let mut et = direct();
            let created = ["-XMP-photoshop:DateCreated=2026-11-04T10:15:30"];
            let before = jpeg_with_capture_time(&mut et, folder.path(), "before.jpg", &created);
            let after = jpeg_with_capture_time(&mut et, folder.path(), "after.jpg", &created);
            for file in [&before, &after] {
                assert_eq!(tag(&mut et, file, "IPTC:all"), "", "the JPEG has IIM");
            }
            let mut worker = start_pooled(journal.path(), 2);

            let first = worker
                .write_capture_time(before.clone(), shift(T0, 3600))
                .expect("request should be accepted");
            worker
                .set_options(EditOptions {
                    settings: WriteSettings { create_iim: true },
                    fallback: Fallback::default(),
                    ..EditOptions::default()
                })
                .expect("the options should be accepted");
            let second = worker
                .write_capture_time(after.clone(), shift(T0, 3600))
                .expect("request should be accepted");
            let mut answered = Vec::new();
            for _ in 0..2 {
                match next_event(&worker) {
                    Event::CaptureTimeWritten { id, result, .. } => {
                        assert_eq!(result, Ok(written(T0, T1, DateCreatedChange::Moved)));
                        answered.push(id);
                    }
                    other => panic!("unexpected event {other:?}"),
                }
            }
            answered.sort_unstable();
            assert_eq!(answered, vec![first, second]);

            assert_eq!(tag(&mut et, &before, "XMP-photoshop:DateCreated"), T1);
            assert_eq!(tag(&mut et, &before, "IPTC:DateCreated"), "-");
            assert_eq!(tag(&mut et, &after, "XMP-photoshop:DateCreated"), T1);
            assert_eq!(tag(&mut et, &after, "IPTC:DateCreated"), "2026:11:04");

            // The JPEG shifted before the new options, shifted again with them.
            assert_eq!(
                capture_time_result(&mut worker, &before, &shift(T1, 3600)),
                Ok(written(T1, T2, DateCreatedChange::Moved))
            );
            assert_eq!(tag(&mut et, &before, "IPTC:DateCreated"), "2026:11:04");
            assert_eq!(entries(journal.path()), Vec::<PathBuf>::new());
        }

        #[test]
        fn without_set_options_the_city_is_not_written_to_iim() {
            let folder = TempDir::new("options-no-iim");
            let journal = TempDir::new("options-no-iim-journal");
            let image = jpeg(folder.path());
            let mut et = direct();
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            edits_result(
                &mut worker,
                &image,
                vec![set_text("photoshop:City", "Lund")],
            )
            .expect("the edits should be written");

            assert_eq!(tag(&mut et, &image, "XMP-photoshop:City"), "Lund");
            assert_eq!(tag(&mut et, &image, "IPTC:City"), "-");
        }

        #[test]
        fn set_options_with_latin1_changes_how_iim_text_is_read() {
            let folder = TempDir::new("options-latin1");
            let journal = TempDir::new("options-latin1-journal");
            let image = jpeg(folder.path());
            let mut et = direct();
            // ExifTool writes IIM in Windows-1252 without 1:90 by default: `€` is the byte 0x80.
            write_tags(&mut et, &image, &["-IPTC:City=€"]);
            assert_eq!(tag(&mut et, &image, "IPTC:CodedCharacterSet"), "-");
            let mut worker = start(Arc::new(NoImageCheck), journal.path());

            let before = metadata_result(&mut worker, &image).expect("the metadata should be read");
            worker
                .set_options(EditOptions {
                    settings: WriteSettings::default(),
                    fallback: Fallback::Latin1,
                    ..EditOptions::default()
                })
                .expect("the options should be accepted");
            let after = metadata_result(&mut worker, &image).expect("the metadata should be read");

            assert_eq!(value(&before, "photoshop:City"), text("€"));
            assert_eq!(value(&after, "photoshop:City"), text("\u{80}"));
        }
    }
}
