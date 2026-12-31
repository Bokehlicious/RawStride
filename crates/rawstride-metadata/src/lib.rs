//! Metadata handling for RawStride.
//!
//! Milestone 3 (first part): star ratings and colour labels in XMP sidecar files, written and
//! read through a persistent ExifTool process (`-stay_open`), so there is one process for the
//! whole session instead of one per file.
//!
//! Scope decided with the project owner (2026-11-03):
//! - Proprietary RAW (ARW, RW2, …): an XMP sidecar next to the file (`<stem>.xmp`), as
//!   `xmp:Rating` and `xmp:Label`. The RAW file is never modified.
//! - DNG, JPEG and TIFF: written *into the file* (embedded XMP), like Photo Mechanic does for DNG
//!   and as Lightroom expects for these formats. Only the metadata is rewritten, never the image
//!   data.
//! - Every write goes through the write plan and the safe write ([`edit`], [`safe_write`]; ADR
//!   0007 §9): a verified temporary copy replaces the original, so everything else in the file is
//!   preserved. The in-place write of the first milestone was removed (T211, ADR 0007 D7).
//! - `properties`: the IPTC property table generated from the TechReference (ADR 0007 §3).
//! - [`focus_point`]: the camera's focus point read through ExifTool (ADR 0027 W9a).
//! - [`camera_data`]: the grouped tags of one image file (ADR 0023 A1).

pub mod backend;
pub mod camera_data;
pub mod capture_time;
mod catalog_values;
mod cr3_layout;
pub mod date;
pub mod edit;
mod editor_crop;
mod exiftool;
mod fileops;
pub mod filter_values;
pub mod focus_point;
pub mod folder;
#[cfg(windows)]
pub mod folder_delete;
pub mod iim;
pub mod iim_read;
mod iptc_table;
pub mod journal;
pub mod properties;
pub mod read;
pub mod reconcile;
pub mod recycle;
#[cfg(all(test, windows))]
mod recycle_folder;
pub mod relocate;
pub mod safe_write;
pub mod sidecar_build;
pub mod sidecar_changes;
pub mod sidecar_entries;
pub mod sidecar_settle;
mod sidecar_write;
pub mod template;
pub mod template_file;
#[cfg(test)]
mod test_support;
mod time_and_position;
pub mod validate;
pub mod value;
pub mod variables;
pub mod verify;
pub mod vocabulary;
mod worker;
pub mod write_plan;
pub mod write_pool;

use std::collections::HashMap;
use std::fmt;
use std::path::{Path, PathBuf};

pub use backend::{BackendFactory, ExifToolFactory, MetadataBackend};
pub use camera_data::{CameraData, CameraGroup, CameraTag, CameraValue};
pub use capture_time::{CaptureTimeChange, CaptureTimeReport, DateCreatedChange};
pub use catalog_values::{CatalogValues, LanguageTexts};
pub use editor_crop::EditorCrop;
pub use exiftool::{ExifTool, MIN_EXIFTOOL_VERSION, ToolVersion, exiftool_program};
pub use filter_values::FilterValues;
pub use focus_point::{FocusPoint, reads_focus_point};
pub use recycle::{DeleteError, DeleteRefusal, DriveTotal, first_over_capacity};
pub use relocate::{MoveError, Moved};
pub use sidecar_settle::{Detail, EntryDetails, LeftList, LeftReason, Report};
pub use sidecar_write::{
    EntryName, HowToRemove, LeftInRun, RefusalReason, SidecarWriter, ToTell, WhyLeft, WriteNote,
};
pub use time_and_position::{ImagePosition, ImageTime, ImageZone, TimeAndPosition};
pub use value::{Position, PositionOrigin, PositionSource, position_origin, same_position};
pub use worker::{
    DeleteGroup, EXIFTOOL_TOO_OLD, Event as WorkerEvent, MetadataWorker, NO_JOURNAL, PositionRead,
    PositionsCancel, PreparedDelete, RequestId, SubmitError, TimeAndPositionRead, WriteSetup,
};
#[cfg(windows)]
pub use worker::{FolderAction, FolderChangeKind};

use date::XmpCaptureTime;
use edit::EditError;
use safe_write::{Meanwhile, OriginalState, SafeWriteError, Stage};

/// Errors from metadata operations.
#[derive(Debug)]
pub enum Error {
    Io(std::io::Error),
    /// ExifTool ran but reported a problem.
    ExifTool(String),
    /// The file type cannot carry ratings yet (DNG, JPEG, …).
    Unsupported(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "I/O error: {e}"),
            Error::ExifTool(m) => write!(f, "ExifTool: {m}"),
            Error::Unsupported(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Why a rating write from the worker failed, kept as a kind so a program can show its own text
/// (T49).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The file that holds the rating is read-only.
    ReadOnly,
    /// Another program holds the file open, so the safe write refused before writing (T108).
    Locked,
    /// ExifTool refused the write for another reason; holds ExifTool's answer.
    NotWritten(String),
    /// The worker has no write setup: the write journal could not be opened, so nothing is
    /// written ([`NO_JOURNAL`] is its text; T118).
    NoJournal,
    /// The running ExifTool is older than [`MIN_EXIFTOOL_VERSION`] or its version could not be
    /// read, so the worker refuses the write (D9; [`EXIFTOOL_TOO_OLD`] is its text; T118).
    ExifToolTooOld,
    /// Anything else (ExifTool could not start or crashed, I/O); holds the error text. The file
    /// is unchanged.
    Other(String),
    /// The write stopped in the middle and gave no answer of its own, so nobody knows whether the
    /// file was changed (ADR 0028 L7-Q10); holds what is known of why.
    Lost(String),
    /// The safe write (ADR 0007 §9) failed at `stage`; `original` says where the original is
    /// now, `reason` why the step failed (T91).
    NotSafe {
        stage: Stage,
        original: OriginalState,
        reason: String,
    },
    /// The image no longer has the capture time its position was matched by, so nothing was
    /// written (ADR 0028 L7-Q37).
    CaptureTimeChanged,
    /// Another program changed the image's sidecar, or made one, while it was being written, also
    /// when the write had started over (ADR 0032 Q-E25). Nothing was written.
    ChangedMeanwhile,
    /// Another program removed the image's sidecar while it was being written (ADR 0032 Q-E35).
    /// Nothing was written, and no new sidecar was made.
    RemovedMeanwhile,
}

impl From<Error> for WriteError {
    fn from(error: Error) -> Self {
        WriteError::Other(error.to_string())
    }
}

/// The kind of a failed safe edit (T91): a read error keeps its kind as [`From<Error>`] does; a
/// safe write refused before writing because another program holds the target open is
/// [`WriteError::Locked`] (from the refusal's kind carried on the error, T108); one refused
/// before writing because the target exists and is read-only is [`WriteError::ReadOnly`]; one that
/// another program's change of the sidecar stopped is [`WriteError::ChangedMeanwhile`] or
/// [`WriteError::RemovedMeanwhile`], whatever step it stopped; any other failed safe write is
/// [`WriteError::NotSafe`];
/// everything else is [`WriteError::Other`] with the error's text.
impl From<EditError> for WriteError {
    fn from(error: EditError) -> Self {
        match error {
            EditError::Read(error) => WriteError::from(error),
            EditError::Write(SafeWriteError {
                meanwhile: Some(meanwhile),
                ..
            }) => match meanwhile {
                Meanwhile::Changed => WriteError::ChangedMeanwhile,
                Meanwhile::Removed => WriteError::RemovedMeanwhile,
            },
            EditError::Write(error) => {
                let read_only = error.stage == Stage::Precheck
                    && std::fs::metadata(&error.file)
                        .is_ok_and(|meta| meta.permissions().readonly());
                if error.stage == Stage::Precheck && error.locked {
                    WriteError::Locked
                } else if read_only {
                    WriteError::ReadOnly
                } else {
                    WriteError::NotSafe {
                        stage: error.stage,
                        original: error.original,
                        reason: error.reason,
                    }
                }
            }
            EditError::CaptureTimeChanged => WriteError::CaptureTimeChanged,
            other @ (EditError::Unsupported(_)
            | EditError::Value(_)
            | EditError::Plan(_)
            | EditError::Template(_)
            | EditError::Variable(_)) => WriteError::Other(other.to_string()),
        }
    }
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::ReadOnly => write!(f, "the file is read-only"),
            WriteError::Locked => write!(f, "the file is open in another program"),
            WriteError::NotWritten(m) => write!(f, "ExifTool did not write the file: {m}"),
            WriteError::NoJournal => f.write_str(NO_JOURNAL),
            WriteError::ExifToolTooOld => f.write_str(EXIFTOOL_TOO_OLD),
            WriteError::Other(m) => write!(f, "{m}"),
            WriteError::Lost(m) => write!(f, "{m}; the file may have been changed"),
            WriteError::CaptureTimeChanged => EditError::CaptureTimeChanged.fmt(f),
            WriteError::ChangedMeanwhile => Meanwhile::Changed.fmt(f),
            WriteError::RemovedMeanwhile => Meanwhile::Removed.fmt(f),
            WriteError::NotSafe {
                stage,
                original,
                reason,
            } => {
                write!(
                    f,
                    "metadata could not be written safely: {stage} failed: {reason}; "
                )?;
                match original {
                    OriginalState::Intact => write!(f, "the original is unchanged"),
                    OriginalState::AtBackup(backup) => write!(
                        f,
                        "the original could not be put back and is now {}",
                        backup.display()
                    ),
                    OriginalState::Replaced => write!(f, "the original has been replaced"),
                }
            }
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e)
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// Colour labels, written as the Adobe/Lightroom label names.
pub const LABELS: &[&str] = &["Red", "Yellow", "Green", "Blue", "Purple"];

/// Rating and colour label of one image.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Rating {
    /// 1–5 stars, -1 = rejected (Lightroom convention), `None` = unrated.
    pub stars: Option<i8>,
    /// Label text, e.g. "Red". Any text found in an existing sidecar is kept as-is.
    pub label: Option<String>,
}

/// What a rating write changes: the stars, the label, or both. A half that is `None` is not changed,
/// so the file keeps what it has there; `Some(None)` removes the value.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RatingChange {
    /// The new stars as [`Rating::stars`], when the stars are changed.
    pub stars: Option<Option<i8>>,
    /// The new label as [`Rating::label`], when the label is changed.
    pub label: Option<Option<String>>,
}

impl RatingChange {
    /// Changes the stars only.
    pub fn of_stars(stars: Option<i8>) -> Self {
        Self {
            stars: Some(stars),
            label: None,
        }
    }

    /// Changes the label only.
    pub fn of_label(label: Option<String>) -> Self {
        Self {
            stars: None,
            label: Some(label),
        }
    }

    /// Changes both halves to those of `rating`.
    pub fn of_both(rating: Rating) -> Self {
        Self {
            stars: Some(rating.stars),
            label: Some(rating.label),
        }
    }

    /// Adds a later change: it holds for the halves it changes.
    pub fn add(&mut self, later: RatingChange) {
        if later.stars.is_some() {
            self.stars = later.stars;
        }
        if later.label.is_some() {
            self.label = later.label;
        }
    }

    /// Makes the change in `rating`, whose other half stays.
    pub fn apply_to(&self, rating: &mut Rating) {
        if let Some(stars) = self.stars {
            rating.stars = stars;
        }
        if let Some(label) = &self.label {
            rating.label.clone_from(label);
        }
    }
}

/// The values one batch read of a folder gives: ratings, XMP orientation (ADR 0024 §2.4) and
/// XMP capture time (ADR 0020 C2), read in the same ExifTool call.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FolderValues {
    /// As `read_ratings` returns them: unrated images are absent.
    pub ratings: HashMap<PathBuf, Rating>,
    /// `XMP-tiff:Orientation` (1–8) of the images whose rating file holds one; others absent.
    pub orientations: HashMap<PathBuf, u16>,
    /// Local Exif form of XMP `exif:DateTimeOriginal` from the image's rating file, when readable.
    /// Other images are absent.
    pub capture_times: HashMap<PathBuf, String>,
    /// `XMP-xmpMM:PreservedFileName` from the image's rating file, when it has a value;
    /// other images are absent (ADR 0029 §2.3.2, P-Q26, T418).
    pub preserved_names: HashMap<PathBuf, String>,
}

impl Rating {
    pub fn is_empty(&self) -> bool {
        self.stars.is_none() && self.label.is_none()
    }
}

/// RAW extensions (lower case) whose ratings go to an XMP sidecar.
const SIDECAR_EXTENSIONS: &[&str] = &[
    "arw", "rw2", "nef", "cr2", "orf", "pef", "srw", "raf", "cr3",
];
/// Extensions whose ratings are embedded in the file itself.
const EMBEDDED_EXTENSIONS: &[&str] = &["dng", "jpg", "jpeg", "tif", "tiff"];

fn ext_in(path: &Path, list: &[&str]) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| list.contains(&e.to_ascii_lowercase().as_str()))
}

/// True if ratings for `path` are written to an XMP sidecar (proprietary RAW).
pub fn supports_sidecar(path: &Path) -> bool {
    ext_in(path, SIDECAR_EXTENSIONS)
}

/// True if ratings for `path` are written into the file itself (DNG, JPEG, TIFF).
pub fn supports_embedded(path: &Path) -> bool {
    ext_in(path, EMBEDDED_EXTENSIONS)
}

/// True if ratings can be stored for `path` at all.
pub fn supports_rating(path: &Path) -> bool {
    supports_sidecar(path) || supports_embedded(path)
}

/// The file that holds the rating of `image`: its sidecar, or the image itself.
pub fn rating_file(image: &Path) -> PathBuf {
    if supports_embedded(image) {
        image.to_path_buf()
    } else {
        sidecar_path(image)
    }
}

/// True if ExifTool's answer to a write says that at least one file was created, updated or left
/// unchanged and that no file failed (T48). The summary lines are read as numbers, because a
/// refused write also prints "0 image files updated" next to "1 files weren't updated due to
/// errors".
fn write_succeeded(out: &str) -> bool {
    let mut written = 0u64;
    let mut failed = 0u64;
    for line in out.lines() {
        let Some((count, rest)) = line.trim().split_once(' ') else {
            continue;
        };
        let Ok(count) = count.parse::<u64>() else {
            continue;
        };
        if matches!(
            rest,
            "image files created" | "image files updated" | "image files unchanged"
        ) {
            written = written.saturating_add(count);
        } else if rest.starts_with("files weren't ") && rest.ends_with(" due to errors") {
            failed = failed.saturating_add(count);
        }
    }
    written > 0 && failed == 0
}

/// The sidecar path for an image: same folder and stem, extension `.xmp`.
pub fn sidecar_path(image: &Path) -> PathBuf {
    image.with_extension("xmp")
}

impl ExifTool {
    /// Reads rating and label for the given images (from sidecars, or from the files themselves
    /// for DNG, JPEG and TIFF). Returns a map keyed by image path; unrated images are absent.
    pub fn read_ratings(&mut self, images: &[PathBuf]) -> Result<HashMap<PathBuf, Rating>> {
        self.read_folder_values(images).map(|values| values.ratings)
    }

    /// Reads rating, label, XMP orientation (ADR 0024 §2.4), XMP capture time (ADR 0020 C2)
    /// and XMP preserved file name (ADR 0029 §2.3.2) for images in a folder in one ExifTool
    /// call, from the same files as
    /// [`ExifTool::read_ratings`]. An orientation is kept only when it is 1–8; `1` is kept,
    /// because a sidecar saying 1 overrides an embedded turn.
    pub fn read_folder_values(&mut self, images: &[PathBuf]) -> Result<FolderValues> {
        self.read_value_rows(images).map(|(values, _)| values)
    }

    /// Reads the values of one image as [`ExifTool::read_folder_values`] does, after a write that
    /// met another program (ADR 0032 Q-E25). There an image without an answer has no rating; here
    /// that is so only when the image is there and has no sidecar. Anything else is an error, so
    /// that a file another program still holds is not taken for one without values.
    pub fn read_values_again(&mut self, image: &Path) -> Result<FolderValues> {
        let (values, rows) = self.read_value_rows(&[image.to_path_buf()])?;
        if rows == 0 && (rating_file(image).try_exists()? || !image.try_exists()?) {
            return Err(Error::ExifTool(format!(
                "no values were read for {}",
                image.display()
            )));
        }
        Ok(values)
    }

    /// The body of [`ExifTool::read_folder_values`]; also gives how many of the files answered.
    fn read_value_rows(&mut self, images: &[PathBuf]) -> Result<(FolderValues, usize)> {
        let mut by_sidecar: HashMap<String, Vec<&Path>> = HashMap::new();
        let mut args = vec![
            "-T".to_string(),
            "-f".to_string(),
            "-FileName".to_string(),
            "-XMP-xmp:Rating".to_string(),
            "-XMP-xmp:Label".to_string(),
            "-XMP-tiff:Orientation#".to_string(),
            "-XMP-exif:DateTimeOriginal".to_string(),
            "-XMP-xmpMM:PreservedFileName".to_string(),
        ];
        for img in images.iter().filter(|p| supports_rating(p)) {
            let sc = rating_file(img);
            if sc.exists() {
                let name = sc.file_name().map(|n| n.to_string_lossy().to_lowercase());
                if let Some(name) = name {
                    by_sidecar
                        .entry(name)
                        .or_insert_with(|| {
                            args.push(sc.to_string_lossy().into_owned());
                            Vec::new()
                        })
                        .push(img.as_path());
                }
            }
        }
        let mut values = FolderValues::default();
        let mut rows = 0;
        if by_sidecar.is_empty() {
            return Ok((values, rows));
        }
        let out = self.execute(&args)?;
        for line in out.lines() {
            let cols: Vec<&str> = line.split('\t').collect();
            let [file_name, stars, label, ..] = cols.as_slice() else {
                continue;
            };
            let Some(images) = by_sidecar.get(&file_name.to_lowercase()) else {
                continue;
            };
            rows += 1;
            let stars = stars.trim().parse::<i8>().ok().filter(|s| *s != 0);
            let label = Some(label.trim())
                .filter(|l| !l.is_empty() && *l != "-")
                .map(String::from);
            let rating = Rating { stars, label };
            let orientation = cols
                .get(3)
                .and_then(|col| col.trim().parse::<u16>().ok())
                .filter(|o| (1..=8).contains(o));
            let capture_time = cols
                .get(4)
                .and_then(|col| XmpCaptureTime::parse(col))
                .map(|time| time.local);
            let preserved_name = cols
                .get(5)
                .map(|col| col.trim())
                .filter(|name| !name.is_empty() && *name != "-");
            for &image in images {
                if !rating.is_empty() {
                    values.ratings.insert(image.to_path_buf(), rating.clone());
                }
                if let Some(orientation) = orientation {
                    values.orientations.insert(image.to_path_buf(), orientation);
                }
                if let Some(local) = &capture_time {
                    values
                        .capture_times
                        .insert(image.to_path_buf(), local.clone());
                }
                if let Some(name) = preserved_name {
                    values
                        .preserved_names
                        .insert(image.to_path_buf(), name.to_owned());
                }
            }
        }
        Ok((values, rows))
    }
}

#[cfg(test)]
mod write_result_tests {
    use super::write_succeeded;

    #[test]
    fn created_updated_and_unchanged_answers_are_success() {
        assert!(write_succeeded("    1 image files created\n"));
        assert!(write_succeeded("    1 image files updated\n"));
        assert!(write_succeeded("    1 image files unchanged\n"));
    }

    #[test]
    fn a_refused_write_on_a_read_only_file_is_a_failure() {
        let sidecar = "    0 image files updated\n    1 files weren't updated due to errors\n\
                       --- stderr ---\nError renaming temporary file to C:/temp/test.xmp\n";
        let jpeg = "    0 image files updated\n    1 files weren't updated due to errors\n\
                    --- stderr ---\nError opening C:/temp/test.jpg for writing\n";

        assert!(!write_succeeded(sidecar));
        assert!(!write_succeeded(jpeg));
    }

    #[test]
    fn zero_files_updated_alone_or_an_empty_answer_is_a_failure() {
        assert!(!write_succeeded("    0 image files updated\n"));
        assert!(!write_succeeded(""));
    }
}

#[cfg(test)]
mod write_error_tests {
    use super::{Error, WriteError};

    #[test]
    fn remaining_error_variants_become_other_write_errors() {
        assert_eq!(
            WriteError::from(Error::ExifTool("ExifTool exited unexpectedly".into())),
            WriteError::Other("ExifTool: ExifTool exited unexpectedly".into())
        );
        assert_eq!(
            WriteError::from(Error::Unsupported("ratings are not supported".into())),
            WriteError::Other("ratings are not supported".into())
        );
    }

    /// The two kinds that replaced `WriteError::Other` with a fixed text (T118) keep that text.
    #[test]
    fn the_typed_worker_refusals_keep_their_texts() {
        assert_eq!(WriteError::NoJournal.to_string(), crate::NO_JOURNAL);
        assert_eq!(
            WriteError::ExifToolTooOld.to_string(),
            crate::EXIFTOOL_TOO_OLD
        );
        assert_eq!(crate::NO_JOURNAL, "the write journal could not be opened");
        assert_eq!(crate::EXIFTOOL_TOO_OLD, "ExifTool is older than 13.64");
    }

    #[test]
    fn a_lost_write_says_that_the_file_may_have_been_changed() {
        assert_eq!(
            WriteError::Lost("the write stopped unexpectedly: a panic".into()).to_string(),
            "the write stopped unexpectedly: a panic; the file may have been changed"
        );
    }
}

#[cfg(test)]
mod edit_error_tests {
    use super::{Error, WriteError};
    use crate::edit::EditError;
    use crate::safe_write::{OriginalState, SafeWriteError, Stage};
    use crate::template::TemplateError;
    use crate::value::ValueError;
    use crate::variables::VariableError;
    use crate::write_plan::PlanError;
    use std::path::{Path, PathBuf};

    fn temp_file(name: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "rawstride-metadata-edit-error-{name}-{}.jpg",
            std::process::id()
        ));
        std::fs::write(&path, b"not really a jpeg").unwrap();
        path
    }

    fn set_read_only(path: &Path, read_only: bool) {
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    fn write_error(file: &Path, stage: Stage, original: OriginalState) -> EditError {
        EditError::Write(SafeWriteError {
            file: file.to_path_buf(),
            stage,
            original,
            reason: "the reason".to_string(),
            locked: false,
            meanwhile: None,
            left_over: false,
        })
    }

    /// A safe write refused before writing, with `reason` and the refusal's kind `locked`.
    fn precheck_refusal(file: &Path, reason: &str, locked: bool) -> EditError {
        EditError::Write(SafeWriteError {
            file: file.to_path_buf(),
            stage: Stage::Precheck,
            original: OriginalState::Intact,
            reason: reason.to_string(),
            locked,
            meanwhile: None,
            left_over: false,
        })
    }

    #[test]
    fn a_precheck_refusal_for_a_file_open_in_another_program_is_locked() {
        let path = temp_file("locked");
        let error = WriteError::from(precheck_refusal(
            &path,
            "the file is open in another program",
            true,
        ));
        let _ = std::fs::remove_file(&path);
        assert_eq!(error, WriteError::Locked);
        assert_eq!(error.to_string(), "the file is open in another program");
    }

    #[test]
    fn another_precheck_refusal_is_not_safe() {
        // The kind decides, not the text: the same reason without the kind is not Locked.
        let path = temp_file("other-refusal");
        let cases = [
            "not enough free space on the volume: 10 bytes needed, 5 free",
            "the volume is read-only or write-protected",
            "the file is open in another program",
        ];
        let results: Vec<_> = cases
            .iter()
            .map(|reason| {
                (
                    WriteError::from(precheck_refusal(&path, reason, false)),
                    *reason,
                )
            })
            .collect();
        let _ = std::fs::remove_file(&path);
        for (error, reason) in results {
            assert_eq!(
                error,
                WriteError::NotSafe {
                    stage: Stage::Precheck,
                    original: OriginalState::Intact,
                    reason: reason.to_string(),
                }
            );
        }
    }

    #[test]
    fn unsupported_value_plan_and_template_are_other_with_the_error_text() {
        let cases = [
            EditError::Unsupported("ratings are not supported for a.txt".to_string()),
            EditError::Value(ValueError::Empty("xmp:Label".to_string())),
            EditError::Plan(PlanError::NotEditable("photoshop:Urgency".to_string())),
            EditError::Template(TemplateError::UnknownProperty("foo:Bar".to_string())),
            EditError::Variable(VariableError::Unknown("job".to_string())),
        ];
        for error in cases {
            let text = error.to_string();
            assert_eq!(WriteError::from(error), WriteError::Other(text));
        }
    }

    #[test]
    fn a_changed_capture_time_keeps_its_kind() {
        let error = WriteError::from(EditError::CaptureTimeChanged);
        assert_eq!(error, WriteError::CaptureTimeChanged);
        assert_eq!(
            error.to_string(),
            "its capture time has changed since it was matched"
        );
    }

    #[test]
    fn a_read_error_uses_the_write_error_conversion() {
        assert_eq!(
            WriteError::from(EditError::Read(Error::ExifTool("no answer".into()))),
            WriteError::Other("ExifTool: no answer".into())
        );
        assert_eq!(
            WriteError::from(EditError::Read(Error::Unsupported("unsupported".into()))),
            WriteError::Other("unsupported".into())
        );
    }

    #[test]
    fn a_precheck_failure_on_a_read_only_target_is_read_only() {
        let path = temp_file("read-only");
        set_read_only(&path, true);

        let error = WriteError::from(write_error(&path, Stage::Precheck, OriginalState::Intact));

        set_read_only(&path, false);
        let _ = std::fs::remove_file(&path);
        assert_eq!(error, WriteError::ReadOnly);
    }

    #[test]
    fn any_other_write_failure_is_not_safe() {
        let writable = temp_file("writable");
        let read_only = temp_file("later-stage");
        set_read_only(&read_only, true);
        let missing = std::env::temp_dir().join(format!(
            "rawstride-metadata-edit-error-missing-{}.jpg",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);

        let cases = [
            (&writable, Stage::Precheck, OriginalState::Intact),
            (&missing, Stage::Precheck, OriginalState::Intact),
            (&read_only, Stage::Verify, OriginalState::Intact),
            (
                &writable,
                Stage::Replace,
                OriginalState::AtBackup(PathBuf::from("a.pwbak-1.jpg")),
            ),
            (&writable, Stage::FinalCheck, OriginalState::Replaced),
        ];
        let results: Vec<_> = cases
            .iter()
            .map(|(path, stage, original)| {
                let error = write_error(path, *stage, original.clone());
                (WriteError::from(error), *stage, original.clone())
            })
            .collect();

        set_read_only(&read_only, false);
        let _ = std::fs::remove_file(&writable);
        let _ = std::fs::remove_file(&read_only);
        for (error, stage, original) in results {
            assert_eq!(
                error,
                WriteError::NotSafe {
                    stage,
                    original,
                    reason: "the reason".to_string(),
                }
            );
        }
    }

    #[test]
    fn not_safe_is_shown_in_english() {
        let error = WriteError::NotSafe {
            stage: Stage::ImageCheck,
            original: OriginalState::Intact,
            reason: "preview 2 differs".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "metadata could not be written safely: the image check of the copy failed: preview 2 \
             differs; the original is unchanged"
        );
        let error = WriteError::NotSafe {
            stage: Stage::Replace,
            original: OriginalState::AtBackup(PathBuf::from("a.pwbak-1.jpg")),
            reason: "access denied".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "metadata could not be written safely: replacing the original failed: access denied; \
             the original could not be put back and is now a.pwbak-1.jpg"
        );
        let error = WriteError::NotSafe {
            stage: Stage::FinalCheck,
            original: OriginalState::Replaced,
            reason: "Rating is 2".to_string(),
        };
        assert_eq!(
            error.to_string(),
            "metadata could not be written safely: the final check of the written file failed: \
             Rating is 2; the original has been replaced"
        );
    }
}
