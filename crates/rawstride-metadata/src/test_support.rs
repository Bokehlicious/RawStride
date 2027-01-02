//! Test-only stand-in for ExifTool, so process and protocol failures can be tested without
//! ExifTool, Perl or any other external program.
//!
//! The unit-test binary re-runs itself with `--ignored --exact` so that only
//! [`fake_exiftool_entry`] runs in the child. That function speaks the `-stay_open` protocol on
//! stdin/stdout and behaves according to the `fake-exiftool-mode=…` argument.
//!
//! [`FakeFactory`] supplies an in-process backend for tests of metadata callers.

use std::collections::{HashMap, VecDeque};
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::edit::{Edit, EditError, EditOptions, EditReport, apply_edits};
use crate::iim::{CodedCharset, Fallback};
use crate::journal::Journal;
use crate::read::MetadataRead;
use crate::reconcile::{FileKind, IimDigest, Reconciled};
use crate::safe_write::{ImageCheck, SafeWriteError, WriteReport};
use crate::template_file::TemplateFile;
use crate::value::{Metadata, PositionChange};
use crate::write_plan::FileState;
use crate::{
    BackendFactory, CameraData, CaptureTimeChange, CaptureTimeReport, DateCreatedChange, Error,
    ExifTool, FocusPoint, FolderValues, ImagePosition, ImageTime, MetadataBackend, RatingChange,
    Result, TimeAndPosition, ToolVersion, WriteNote,
};

const ENTRY: &str = "test_support::fake_exiftool_entry";
const MODE_PREFIX: &str = "fake-exiftool-mode=";

/// In the `slow` mode, a command with a line holding this (a file's name) is answered only after
/// [`SLOW_WAIT`] (T266).
pub(crate) const SLOW_MARKER: &str = "pwslowmarker";
/// In the `slow` mode, a command with a line holding this makes the fake exit without answering
/// (T266: a process that breaks).
pub(crate) const EXIT_MARKER: &str = "pwexitmarker";
/// How long the `slow` mode waits before it answers a command naming [`SLOW_MARKER`].
pub(crate) const SLOW_WAIT: Duration = Duration::from_millis(500);
/// In the `late-warnings` mode, a command with a line holding this is warned of.
pub(crate) const WARNING_MARKER: &str = "pwwarningmarker";
/// A leading argument after the fake's own, `<prefix><file>`: in the `slow` mode the fake appends
/// each line holding [`SLOW_MARKER`] to the file when it reads it (T266: which writes reached an
/// ExifTool process).
pub(crate) const LOG_PREFIX: &str = "fake-exiftool-log=";

/// Program and leading arguments that start the fake ExifTool in `mode`:
/// - `normal`: answers every command with "1 image files updated".
/// - `invalid-utf8`: like `normal`, but the first answer also contains invalid UTF-8.
/// - `exit-after-first`: answers the first command, then exits without answering.
/// - `hang`: answers commands but ignores `-stay_open False` and end-of-input.
/// - `hang-request`: answers `-ver` but never sends the ready marker for later commands.
/// - `version=<text>`: answers a `-ver` command with `<text>` and every other command like
///   `normal` (T94).
/// - `exit-after-first-request`: answers every `-ver` command with `13.64`, answers the first
///   other command, then exits at the next other command without answering (T94: the worker
///   asks `-ver` when it starts a process).
/// - `slow`: answers every `-ver` command with `13.64` and every other command like `normal`, but
///   a command with a line holding [`SLOW_MARKER`] only after [`SLOW_WAIT`], and at a command
///   with a line holding [`EXIT_MARKER`] it exits without answering (T266). With a leading
///   argument [`LOG_PREFIX`]`<file>` it logs the lines holding [`SLOW_MARKER`] to that file.
/// - `late-warnings`: a command with `-o` makes that file, any other is answered as a read of an XMP
///   file. All that a command has on standard error, with a warning of each line holding
///   [`WARNING_MARKER`], comes [`SLOW_WAIT`] after the ready marker (T734).
/// - `exit-before-stderr-end`: answers on standard output, then exits without the line of `-echo4`.
/// - `hang-stderr`: as that, but it does not exit: it makes the file of the leading argument
///   [`LOG_PREFIX`]`<file>` once the ready marker is written, and waits.
/// - `invalid-utf8-warnings`: warns of every command by its number; before the first warning is a
///   line that is not valid UTF-8.
pub(crate) fn fake_exiftool(mode: &str) -> (String, Vec<String>) {
    let exe = std::env::current_exe().expect("test binary path");
    (exe.to_string_lossy().into_owned(), fake_args(mode))
}

/// Leading arguments for the fake, for use with a copy of the test binary.
pub(crate) fn fake_args(mode: &str) -> Vec<String> {
    vec![
        "--ignored".into(),
        "--exact".into(),
        "--test-threads=1".into(),
        "--quiet".into(),
        // Everything after `--` is a test-name filter for libtest, including the
        // `-stay_open True -@ -` that `ExifTool::start_with` appends; only ENTRY matches.
        "--".into(),
        ENTRY.into(),
        format!("{MODE_PREFIX}{mode}"),
    ]
}

/// Starts the fake ExifTool in `mode`.
pub(crate) fn start_fake(mode: &str) -> ExifTool {
    let (program, args) = fake_exiftool(mode);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    ExifTool::start_with(&program, &args).expect("fake ExifTool should start")
}

/// What `-echo4` in the lines of a command asks for. ExifTool writes it on standard error after the
/// command's warnings, just before the ready marker on standard output.
pub(crate) fn echo4(command: &[String]) -> String {
    command
        .windows(2)
        .filter(|pair| pair[0] == "-echo4")
        .map(|pair| format!("{}\n", pair[1]))
        .collect()
}

/// The answer of the `late-warnings` mode, which has made the file of `-o`.
fn answer_about_a_file(command: &[String]) -> String {
    if let Some(at) = command.iter().position(|line| line == "-o") {
        std::fs::write(&command[at + 1], b"the copy").unwrap();
        return "    1 image files created".to_owned();
    }
    serde_json::json!([{"SourceFile": command.last(), "File:FileType": "XMP"}]).to_string()
}

#[test]
#[ignore = "helper process for other tests; they start it, it is not a test itself"]
fn fake_exiftool_entry() {
    let Some(mode) = std::env::args().find_map(|a| a.strip_prefix(MODE_PREFIX).map(str::to_owned))
    else {
        return;
    };
    run(&mode);
    std::process::exit(0);
}

fn run(mode: &str) {
    // Write through the raw handle: libtest only captures the print! macros.
    let mut out = std::io::stdout();
    let mut err = std::io::stderr();
    let mut command: Vec<String> = Vec::new();
    let version = mode.strip_prefix("version=");
    let mut commands = 0u32;
    let mut other_commands = 0u32;
    let mut asks_version = false;
    let mut names_slow = false;
    let mut names_exit = false;
    let log = std::env::args().find_map(|a| a.strip_prefix(LOG_PREFIX).map(str::to_owned));
    for line in std::io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        if line == "False" && mode != "hang" {
            return;
        }
        if line == "-ver" {
            asks_version = true;
        }
        if matches!(mode, "slow" | "hang-request")
            && line.contains(SLOW_MARKER)
            && let Some(log) = &log
        {
            let logged = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(log)
                .and_then(|mut file| file.write_all(format!("{line}\n").as_bytes()));
            if logged.is_err() {
                return;
            }
        }
        names_slow |= line.contains(SLOW_MARKER);
        names_exit |= line.contains(EXIT_MARKER);
        let Some(seq) = line.strip_prefix("-execute") else {
            command.push(line);
            continue;
        };
        let command = std::mem::take(&mut command);
        let is_version = std::mem::take(&mut asks_version);
        let is_slow = std::mem::take(&mut names_slow);
        let is_exit = std::mem::take(&mut names_exit);
        commands += 1;
        if mode == "exit-after-first" && commands > 1 {
            return;
        }
        if mode == "slow" && is_exit {
            return;
        }
        if mode == "slow" && is_slow {
            std::thread::sleep(SLOW_WAIT);
        }
        if mode == "hang-request" && !is_version {
            std::thread::sleep(Duration::from_secs(30));
            return;
        }
        let version = match (mode, version) {
            (_, Some(text)) if is_version => Some(text),
            ("exit-after-first-request" | "slow" | "hang-request", _) if is_version => {
                Some("13.64")
            }
            _ => None,
        };
        if mode == "exit-after-first-request" && !is_version {
            other_commands += 1;
            if other_commands > 1 {
                return;
            }
        }
        let mut answer = Vec::new();
        if mode == "invalid-utf8" && commands == 1 {
            answer.extend_from_slice(b"first-only \xff\xfe\n");
        }
        let text = match version {
            Some(text) => text.to_owned(),
            None if mode == "late-warnings" => answer_about_a_file(&command),
            None => "    1 image files updated".to_owned(),
        };
        answer.extend_from_slice(format!("{text}\n{{ready{seq}}}\n").as_bytes());

        let mut messages = Vec::new();
        if mode == "invalid-utf8-warnings" {
            if commands == 1 {
                messages.extend_from_slice(b"Warning: not valid \xff\xfe\n");
            }
            messages.extend_from_slice(format!("Warning: command {commands}\n").as_bytes());
        }
        if mode == "late-warnings" {
            for line in command.iter().filter(|line| line.contains(WARNING_MARKER)) {
                messages.extend_from_slice(format!("Warning: {line}\n").as_bytes());
            }
        }
        messages.extend_from_slice(echo4(&command).as_bytes());

        let is_late = matches!(
            mode,
            "late-warnings" | "exit-before-stderr-end" | "hang-stderr"
        );
        if !is_late && err.write_all(&messages).is_err() {
            return;
        }
        if out.write_all(&answer).and_then(|()| out.flush()).is_err() {
            return;
        }
        match mode {
            "late-warnings" => {
                std::thread::sleep(SLOW_WAIT);
                if err.write_all(&messages).is_err() {
                    return;
                }
            }
            "exit-before-stderr-end" => return,
            "hang-stderr" => {
                if let Some(log) = &log {
                    std::fs::write(log, b"").unwrap();
                }
                std::thread::sleep(Duration::from_secs(30));
                return;
            }
            _ => {}
        }
    }
    if mode == "hang" {
        loop {
            std::thread::sleep(Duration::from_secs(60));
        }
    }
}

type FakeImages = HashMap<PathBuf, std::result::Result<Metadata, String>>;
type BeforeRead = Arc<dyn Fn(&[PathBuf]) + Send + Sync>;
type BeforeOrientation = Arc<dyn Fn(&Path) + Send + Sync>;

/// What a write of the fake does: whether it says that it started over, its note, and its answer.
#[derive(Clone, Debug)]
pub(crate) struct FakeWrite {
    pub(crate) started_over: bool,
    pub(crate) note: Option<WriteNote>,
    pub(crate) result: std::result::Result<WriteReport, SafeWriteError>,
}

/// The values of a read of one image again, or its error.
type FakeAgain = std::result::Result<FolderValues, String>;

pub(crate) struct FakeFactory {
    version: std::result::Result<ToolVersion, String>,
    start_error: Option<String>,
    broken_after: Option<usize>,
    starts: Arc<AtomicUsize>,
    log: Arc<Mutex<Vec<String>>>,
    images: Arc<Mutex<FakeImages>>,
    capture_times: HashMap<PathBuf, ImageTime>,
    failed_batch: Option<PathBuf>,
    before_read: Option<BeforeRead>,
    before_orientation: Option<BeforeOrientation>,
    kept: Option<PathBuf>,
    writes: Arc<Mutex<VecDeque<FakeWrite>>>,
    notes_taken: Arc<AtomicUsize>,
    again: Option<FakeAgain>,
    folder_values: Arc<FolderValues>,
    fallbacks: Arc<Mutex<Vec<Fallback>>>,
}

impl FakeFactory {
    pub(crate) fn new(version: std::result::Result<ToolVersion, String>) -> Self {
        Self {
            version,
            start_error: None,
            broken_after: None,
            starts: Arc::new(AtomicUsize::new(0)),
            log: Arc::new(Mutex::new(Vec::new())),
            images: Arc::default(),
            capture_times: HashMap::new(),
            failed_batch: None,
            before_read: None,
            before_orientation: None,
            kept: None,
            writes: Arc::default(),
            notes_taken: Arc::default(),
            again: None,
            folder_values: Arc::default(),
            fallbacks: Arc::default(),
        }
    }

    /// What a folder's read gives, for the images it asks for.
    pub(crate) fn with_folder_values(mut self, values: FolderValues) -> Self {
        self.folder_values = Arc::new(values);
        self
    }

    /// The next writes, of any kind and by any instance, do these things in turn.
    pub(crate) fn with_writes(self, writes: impl IntoIterator<Item = FakeWrite>) -> Self {
        self.writes.lock().unwrap().extend(writes);
        self
    }

    /// What a read of one image again gives; without it, what a folder read gives.
    pub(crate) fn with_read_again(mut self, again: FakeAgain) -> Self {
        self.again = Some(again);
        self
    }

    /// Every rating and orientation is written, and keeps another program's version as `kept`.
    pub(crate) fn with_kept(mut self, kept: PathBuf) -> Self {
        self.kept = Some(kept);
        self
    }

    pub(crate) fn with_start_error(mut self, text: impl Into<String>) -> Self {
        self.start_error = Some(text.into());
        self
    }

    pub(crate) fn with_broken_after(mut self, calls: usize) -> Self {
        self.broken_after = Some(calls);
        self
    }

    pub(crate) fn with_images(mut self, images: FakeImages) -> Self {
        self.images = Arc::new(Mutex::new(images));
        self
    }

    pub(crate) fn with_capture_times(mut self, times: HashMap<PathBuf, ImageTime>) -> Self {
        self.capture_times = times;
        self
    }

    /// Fails the whole batch of a folder's read, or of times and positions, whose first image is
    /// `first`.
    pub(crate) fn with_failed_batch(mut self, first: PathBuf) -> Self {
        self.failed_batch = Some(first);
        self
    }

    /// Called with the images of a read of many (a folder's values, metadata, or times and
    /// positions) after it is logged and before it is answered.
    pub(crate) fn before_read(
        mut self,
        before_read: impl Fn(&[PathBuf]) + Send + Sync + 'static,
    ) -> Self {
        self.before_read = Some(Arc::new(before_read));
        self
    }

    /// Called with the image of an orientation write before the write is done.
    pub(crate) fn before_orientation(
        mut self,
        before_orientation: impl Fn(&Path) + Send + Sync + 'static,
    ) -> Self {
        self.before_orientation = Some(Arc::new(before_orientation));
        self
    }

    /// Counts calls to `start`, including failed starts.
    pub(crate) fn starts(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.starts)
    }

    /// How often a note of a write was taken.
    pub(crate) fn notes_taken(&self) -> Arc<AtomicUsize> {
        Arc::clone(&self.notes_taken)
    }

    pub(crate) fn log(&self) -> Arc<Mutex<Vec<String>>> {
        Arc::clone(&self.log)
    }

    /// The fallback each read of one image's metadata was given, in order.
    pub(crate) fn fallbacks(&self) -> Arc<Mutex<Vec<Fallback>>> {
        Arc::clone(&self.fallbacks)
    }
}

impl BackendFactory for FakeFactory {
    fn start(&self) -> Result<Box<dyn MetadataBackend>> {
        self.starts.fetch_add(1, Ordering::Relaxed);
        if let Some(text) = &self.start_error {
            return Err(Error::Io(std::io::Error::other(text.clone())));
        }
        Ok(Box::new(FakeBackend {
            version: self.version.clone(),
            broken_after: self.broken_after,
            calls: 0,
            log: Arc::clone(&self.log),
            images: Arc::clone(&self.images),
            capture_times: self.capture_times.clone(),
            failed_batch: self.failed_batch.clone(),
            before_read: self.before_read.clone(),
            before_orientation: self.before_orientation.clone(),
            kept: self.kept.clone(),
            writes: Arc::clone(&self.writes),
            started_over: false,
            note: None,
            notes_taken: Arc::clone(&self.notes_taken),
            again: self.again.clone(),
            folder_values: Arc::clone(&self.folder_values),
            fallbacks: Arc::clone(&self.fallbacks),
        }))
    }
}

pub(crate) struct FakeBackend {
    version: std::result::Result<ToolVersion, String>,
    broken_after: Option<usize>,
    calls: usize,
    log: Arc<Mutex<Vec<String>>>,
    images: Arc<Mutex<FakeImages>>,
    capture_times: HashMap<PathBuf, ImageTime>,
    failed_batch: Option<PathBuf>,
    before_read: Option<BeforeRead>,
    before_orientation: Option<BeforeOrientation>,
    kept: Option<PathBuf>,
    writes: Arc<Mutex<VecDeque<FakeWrite>>>,
    started_over: bool,
    note: Option<WriteNote>,
    notes_taken: Arc<AtomicUsize>,
    again: Option<FakeAgain>,
    folder_values: Arc<FolderValues>,
    fallbacks: Arc<Mutex<Vec<Fallback>>>,
}

impl FakeBackend {
    fn record(&mut self, method: &str, image: Option<&Path>) {
        let line = match image.and_then(Path::file_name) {
            Some(name) => format!("{method} {}", name.to_string_lossy()),
            None => method.to_owned(),
        };
        self.log.lock().unwrap().push(line);
        self.calls += 1;
    }

    fn write_error(&mut self, method: &str, image: &Path) -> EditError {
        self.record(method, Some(image));
        EditError::Read(Error::ExifTool(format!("fake backend: {method}")))
    }

    /// The next of [`FakeFactory::with_writes`], done.
    fn next_write(
        &mut self,
        method: &str,
        image: &Path,
    ) -> Option<std::result::Result<WriteReport, EditError>> {
        let write = self.writes.lock().unwrap().pop_front()?;
        self.record(method, Some(image));
        self.started_over |= write.started_over;
        if write.note.is_some() {
            self.note = write.note;
        }
        Some(write.result.map_err(EditError::Write))
    }

    fn written(
        &mut self,
        method: &str,
        image: &Path,
    ) -> std::result::Result<WriteReport, EditError> {
        if let Some(result) = self.next_write(method, image) {
            return result;
        }
        let error = self.write_error(method, image);
        match self.kept.clone() {
            Some(kept) => Ok(WriteReport::WrittenAndKept {
                target: crate::sidecar_path(image),
                kept,
            }),
            None => Err(error),
        }
    }
}

/// The entries of `values` for `images`.
fn asked<T: Clone>(values: &HashMap<PathBuf, T>, images: &[PathBuf]) -> HashMap<PathBuf, T> {
    images
        .iter()
        .filter_map(|image| Some((image.clone(), values.get(image)?.clone())))
        .collect()
}

/// The answer for an image with this entry in [`FakeFactory::with_images`].
fn metadata_read(stored: Option<&std::result::Result<Metadata, String>>) -> Result<MetadataRead> {
    match stored {
        Some(Ok(metadata)) => Ok(MetadataRead {
            reconciled: Reconciled {
                metadata: metadata.clone(),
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
                exif_present: Default::default(),
                xmp_present: Default::default(),
            },
        }),
        Some(Err(error)) => Err(Error::ExifTool(error.clone())),
        None => Err(Error::ExifTool("fake backend".to_string())),
    }
}

impl MetadataBackend for FakeBackend {
    fn version(&mut self) -> Result<ToolVersion> {
        self.version.clone().map_err(Error::ExifTool)
    }

    fn is_broken(&self) -> bool {
        self.broken_after.is_some_and(|limit| self.calls >= limit)
    }

    fn read_folder_values(&mut self, images: &[PathBuf]) -> Result<FolderValues> {
        let already_broken = self.is_broken();
        self.record("read_folder_values", images.first().map(PathBuf::as_path));
        if already_broken {
            return Err(Error::ExifTool("fake backend: process is broken".into()));
        }
        if let Some(before_read) = &self.before_read {
            before_read(images);
        }
        if self.failed_batch.is_some() && images.first() == self.failed_batch.as_ref() {
            return Err(Error::ExifTool("fake backend: batch failed".into()));
        }
        Ok(FolderValues {
            ratings: asked(&self.folder_values.ratings, images),
            orientations: asked(&self.folder_values.orientations, images),
            capture_times: asked(&self.folder_values.capture_times, images),
            preserved_names: asked(&self.folder_values.preserved_names, images),
        })
    }

    fn read_values_again(&mut self, image: &Path) -> Result<FolderValues> {
        match self.again.clone() {
            Some(again) => {
                self.record("read_values_again", Some(image));
                again.map_err(Error::ExifTool)
            }
            None => self.read_folder_values(&[image.to_path_buf()]),
        }
    }

    fn take_started_over(&mut self) -> bool {
        std::mem::take(&mut self.started_over)
    }

    fn take_write_note(&mut self) -> Option<WriteNote> {
        self.notes_taken.fetch_add(1, Ordering::Relaxed);
        self.note.take()
    }

    fn read_metadata(&mut self, image: &Path, fallback: Fallback) -> Result<MetadataRead> {
        self.record("read_metadata", Some(image));
        self.fallbacks.lock().unwrap().push(fallback);
        metadata_read(self.images.lock().unwrap().get(image))
    }

    fn read_metadata_many(
        &mut self,
        images: &[PathBuf],
        _fallback: Fallback,
    ) -> Vec<(PathBuf, Result<MetadataRead>)> {
        let already_broken = self.is_broken();
        self.record("read_metadata_many", images.first().map(PathBuf::as_path));
        if already_broken {
            return images
                .iter()
                .map(|image| {
                    (
                        image.clone(),
                        Err(Error::ExifTool("fake backend: process is broken".into())),
                    )
                })
                .collect();
        }
        if let Some(before_read) = &self.before_read {
            before_read(images);
        }
        let stored = self.images.lock().unwrap();
        images
            .iter()
            .map(|image| {
                let result = metadata_read(stored.get(image));
                (image.clone(), result)
            })
            .collect()
    }

    fn read_times_and_positions(
        &mut self,
        images: &[PathBuf],
        _fallback: Fallback,
    ) -> Result<Vec<(PathBuf, Result<TimeAndPosition>)>> {
        self.record(
            "read_times_and_positions",
            images.first().map(PathBuf::as_path),
        );
        if let Some(before_read) = &self.before_read {
            before_read(images);
        }
        if self.failed_batch.is_some() && images.first() == self.failed_batch.as_ref() {
            return Err(Error::ExifTool("fake backend: batch failed".into()));
        }
        let stored = self.images.lock().unwrap();
        Ok(images
            .iter()
            .map(|image| {
                let result = match stored.get(image) {
                    Some(Ok(metadata)) => Ok(TimeAndPosition {
                        capture_time: self.capture_times.get(image).copied(),
                        position: ImagePosition::from_metadata(
                            metadata,
                            metadata.has_xmp_gps(),
                            false,
                        ),
                    }),
                    Some(Err(error)) => Err(Error::ExifTool(error.clone())),
                    None => Err(Error::ExifTool("fake backend".to_string())),
                };
                (image.clone(), result)
            })
            .collect())
    }

    fn read_focus_point(&mut self, image: &Path) -> Result<Option<FocusPoint>> {
        self.record("read_focus_point", Some(image));
        Ok(None)
    }

    fn read_camera_data(&mut self, image: &Path) -> Result<CameraData> {
        self.record("read_camera_data", Some(image));
        Ok(CameraData::default())
    }

    fn write_rating_safely(
        &mut self,
        image: &Path,
        _change: &RatingChange,
        _options: &EditOptions,
        _checks: &dyn ImageCheck,
        _journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError> {
        self.written("write_rating_safely", image)
    }

    fn write_orientation_safely(
        &mut self,
        image: &Path,
        _orientation: u16,
        _options: &EditOptions,
        _checks: &dyn ImageCheck,
        _journal: &Journal,
    ) -> std::result::Result<WriteReport, EditError> {
        if let Some(before_orientation) = &self.before_orientation {
            before_orientation(image);
        }
        self.written("write_orientation_safely", image)
    }

    fn write_capture_time_safely(
        &mut self,
        image: &Path,
        _change: &CaptureTimeChange,
        _options: &EditOptions,
        _checks: &dyn ImageCheck,
        _journal: &Journal,
    ) -> std::result::Result<CaptureTimeReport, EditError> {
        let method = "write_capture_time_safely";
        let Some(result) = self.next_write(method, image) else {
            return Err(self.write_error(method, image));
        };
        let time = || "2026:07:15 12:00:00".to_string();
        Ok(match result? {
            WriteReport::Written { .. } => CaptureTimeReport::Written {
                old: time(),
                new: time(),
                date_created: DateCreatedChange::NotPresent,
                notices: Vec::new(),
            },
            WriteReport::WrittenAndKept { kept, .. } => CaptureTimeReport::WrittenAndKept {
                old: time(),
                new: time(),
                date_created: DateCreatedChange::NotPresent,
                notices: Vec::new(),
                kept,
            },
            WriteReport::Unchanged => CaptureTimeReport::Unchanged,
        })
    }

    fn write_edits_safely(
        &mut self,
        image: &Path,
        edits: &[Edit],
        _options: &EditOptions,
        _checks: &dyn ImageCheck,
        _journal: &Journal,
    ) -> std::result::Result<EditReport, EditError> {
        if let Some(result) = self.next_write("write_edits_safely", image) {
            return edit_report(result);
        }
        self.record("write_edits_safely", Some(image));
        let mut stored = self.images.lock().unwrap();
        let Some(Ok(metadata)) = stored.get_mut(image) else {
            return Err(EditError::Read(Error::ExifTool(
                "fake backend: write_edits_safely".to_string(),
            )));
        };
        let mut updated = metadata.clone();
        apply_edits(&mut updated, edits)?;
        match updated.position_change().cloned() {
            Some(PositionChange::Set(position)) => updated.insert_position(*position, true),
            Some(PositionChange::Remove) => updated.set_has_xmp_gps(false),
            None => {}
        }
        *metadata = updated;
        Ok(EditReport {
            report: WriteReport::Written {
                target: image.to_owned(),
            },
            notices: Vec::new(),
        })
    }

    fn apply_template_file_safely(
        &mut self,
        image: &Path,
        _template: &TemplateFile,
        _options: &EditOptions,
        _checks: &dyn ImageCheck,
        _journal: &Journal,
    ) -> std::result::Result<EditReport, EditError> {
        let method = "apply_template_file_safely";
        match self.next_write(method, image) {
            Some(result) => edit_report(result),
            None => Err(self.write_error(method, image)),
        }
    }
}

fn edit_report(
    result: std::result::Result<WriteReport, EditError>,
) -> std::result::Result<EditReport, EditError> {
    result.map(|report| EditReport {
        report,
        notices: Vec::new(),
    })
}

#[test]
fn fake_factory_counts_starts_and_tracks_calls_per_instance() {
    let version = ToolVersion {
        major: 12,
        minor: 75,
    };
    let factory = FakeFactory::new(Ok(version)).with_broken_after(2);
    let starts = factory.starts();
    let log = factory.log();
    let factory: Arc<dyn BackendFactory> = Arc::new(factory);
    let mut first = factory.start().unwrap();
    let mut second = factory.start().unwrap();
    assert_eq!(starts.load(Ordering::Relaxed), 2);

    let image = Path::new("images/sample.jpg");
    assert_eq!(first.version().unwrap(), version);
    assert_eq!(first.read_focus_point(image).unwrap(), None);
    assert!(!first.is_broken());

    let folder = std::env::temp_dir().join(format!(
        "rawstride-metadata-fake-journal-{}",
        crate::fileops::unique_number()
    ));
    let journal = Journal::open(&folder).unwrap();
    let write = first.write_orientation_safely(
        image,
        6,
        &EditOptions::default(),
        &crate::safe_write::NoImageCheck,
        &journal,
    );
    std::fs::remove_dir(&folder).unwrap();
    assert!(matches!(write, Err(EditError::Read(Error::ExifTool(text)))
        if text == "fake backend: write_orientation_safely"));
    assert!(first.is_broken());
    assert_eq!(first.read_focus_point(image).unwrap(), None);

    assert_eq!(second.version().unwrap(), version);
    second.read_folder_values(&[]).unwrap();
    assert!(!second.is_broken());
    assert_eq!(
        log.lock().unwrap().as_slice(),
        [
            "read_focus_point sample.jpg",
            "write_orientation_safely sample.jpg",
            "read_focus_point sample.jpg",
            "read_folder_values",
        ],
    );
}

#[test]
fn fake_factory_returns_configured_errors() {
    let factory = FakeFactory::new(Err("version failed".into()));
    assert!(
        matches!(factory.start().unwrap().version(), Err(Error::ExifTool(text))
        if text == "version failed")
    );

    let factory = factory.with_start_error("start failed");
    assert!(matches!(factory.start(), Err(Error::Io(error))
        if error.to_string() == "start failed"));
    assert_eq!(factory.starts().load(Ordering::Relaxed), 2);
}
