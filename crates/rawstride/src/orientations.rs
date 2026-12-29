//! The turns of images in RawStride (ADR 0024 §2.5, O-Q8; T236): the optimistic store of the
//! orientations shown, its ordered write queue, and the reader of a file's own Exif orientation.
//! A turn works as a rating key: the shown value changes at once, its write goes into an ordered
//! queue, and a failed write turns the image back. Plain Rust without drawing (GR11); the keys,
//! the menu, the metadata cache and the view are wired to it in T237. Its texts are in
//! `rating_text.rs`.

use crate::FileRequests;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use rawstride_metadata::{
    MetadataWorker, RequestId, SubmitError, supports_embedded, supports_rating,
};
use rawstride_viewcore::geometry::turned;

use crate::rating_text::{rotation_failure_message, rotation_failures_text, worker_stopped_text};
use crate::ratings::{RatingRefused, WriteQueue, absolute_path};

/// A metadata request writer for orientations, separated from ExifTool so the queue can be tested
/// directly (as `RatingWriter`).
pub trait OrientationWriter {
    fn write_orientation(
        &mut self,
        path: PathBuf,
        orientation: u16,
    ) -> Result<RequestId, SubmitError>;
}

impl OrientationWriter for MetadataWorker {
    fn write_orientation(
        &mut self,
        path: PathBuf,
        orientation: u16,
    ) -> Result<RequestId, SubmitError> {
        MetadataWorker::write_orientation(self, path, orientation)
    }
}

#[derive(Clone, Debug)]
struct SentWrite {
    path: PathBuf,
    orientation: u16,
}

#[derive(Clone, Debug, Default)]
struct OrientationEntry {
    /// Read from XMP, or written by RawStride and answered `Ok`.
    confirmed: Option<u16>,
    /// The confirmed value was written by RawStride into a file that holds its own metadata
    /// (JPEG, TIFF, DNG). Such a value lives in IFD0, which the folder read does not read, so a
    /// read without an XMP value keeps it. It must stay: the thumbnail cache's key has no file
    /// time and the view core keeps the flip it read before the write, so a written value going
    /// back to "the file's own" would show a stale thumbnail and flip until a restart.
    confirmed_by_write: bool,
    /// The value told to the view cores and the thumbnails; `None` means "the file's own".
    shown: Option<u16>,
    /// The file's own Exif orientation, once read.
    embedded: Option<u16>,
    /// Clockwise quarter turns (0–3) pressed before the value to start from was known.
    waiting: u8,
    /// The embedded value was asked for and has not come.
    requested: bool,
}

impl OrientationEntry {
    /// The value a turn starts from: the shown one, else the confirmed one, else the embedded one.
    fn start(&self) -> Option<u16> {
        self.shown.or(self.confirmed).or(self.embedded)
    }
}

/// The file name and the error text of the last failed write.
#[derive(Clone, Debug)]
struct WriteFailure {
    name: String,
    error: String,
}

/// Optimistic per-image orientations and their ordered, non-blocking write queue (ADR 0024 §2.5),
/// keyed by absolute path, with the shown-versus-confirmed rule of `RatingStore`.
#[derive(Clone, Debug, Default)]
pub struct OrientationStore {
    entries: HashMap<PathBuf, OrientationEntry>,
    queued: WriteQueue<u16>,
    sent: BTreeMap<RequestId, SentWrite>,
    // Queued and sent writes can coexist for the same path.
    pending_counts: HashMap<PathBuf, usize>,
    // Keep the order used to report removed shown values when pruning.
    shown_paths: BTreeSet<PathBuf>,
    /// The changes of the shown values since the last `take_changes`, in order.
    changes: Vec<(PathBuf, Option<u16>)>,
    /// Write failures since the last accepted turn.
    failure_count: usize,
    last_failure: Option<WriteFailure>,
}

/// A value outside `1..=8` is taken as missing.
fn valid(orientation: u16) -> Option<u16> {
    (1..=8).contains(&orientation).then_some(orientation)
}

/// Sets the shown value of `entry` and records a change when it changed.
fn show(
    entry: &mut OrientationEntry,
    shown_paths: &mut BTreeSet<PathBuf>,
    changes: &mut Vec<(PathBuf, Option<u16>)>,
    path: &Path,
    value: Option<u16>,
) {
    if entry.shown != value {
        entry.shown = value;
        if value.is_some() {
            shown_paths.insert(path.to_path_buf());
        } else {
            shown_paths.remove(path);
        }
        changes.push((path.to_path_buf(), value));
    }
}

impl OrientationStore {
    /// Turns the images 90° clockwise (`clockwise`) or anticlockwise. Files that cannot carry
    /// metadata are skipped; when none is left, the turn is refused and nothing changes. A path
    /// given twice is turned once. An image with a known value turns at once and its write is
    /// queued; an image without one keeps the turn waiting until its embedded value comes
    /// (`embedded_read`). Returns the paths whose embedded value the caller must ask for.
    pub fn turn_many(
        &mut self,
        paths: &[PathBuf],
        clockwise: bool,
    ) -> Result<Vec<PathBuf>, RatingRefused> {
        let supported: Vec<&PathBuf> = paths.iter().filter(|path| supports_rating(path)).collect();
        if supported.is_empty() {
            return Err(RatingRefused::Unsupported);
        }
        let mut targets: Vec<PathBuf> = Vec::with_capacity(supported.len());
        let mut seen = HashSet::with_capacity(supported.len());
        for path in supported {
            let path = absolute_path(path)?;
            if seen.insert(path.clone()) {
                targets.push(path);
            }
        }

        self.reset_failures();
        let mut ask = Vec::new();
        for path in targets {
            let entry = self.entries.entry(path.clone()).or_default();
            match entry.start() {
                Some(start) => self.put(path, turned(start, clockwise)),
                None => {
                    entry.waiting = (entry.waiting + if clockwise { 1 } else { 3 }) % 4;
                    if !entry.requested {
                        entry.requested = true;
                        ask.push(path);
                    }
                }
            }
        }
        Ok(ask)
    }

    /// The answer of the embedded-orientation reader for `path` (absolute). A value outside
    /// `1..=8`, or none, is taken as 1. Turns that waited for it are applied now. A path not in
    /// the store is ignored.
    pub fn embedded_read(&mut self, path: &Path, orientation: Option<u16>) {
        let Some(entry) = self.entries.get_mut(path) else {
            return;
        };
        let embedded = orientation.and_then(valid).unwrap_or(1);
        entry.embedded = Some(embedded);
        entry.requested = false;
        if entry.waiting != 0 {
            let mut value = entry.shown.or(entry.confirmed).unwrap_or(embedded);
            for _ in 0..entry.waiting {
                value = turned(value, true);
            }
            entry.waiting = 0;
            self.put(path.to_path_buf(), value);
        }
    }

    /// Shows `orientation` at once and queues it, replacing an unsent queued write for the path.
    fn put(&mut self, path: PathBuf, orientation: u16) {
        let entry = self.entries.entry(path.clone()).or_default();
        show(
            entry,
            &mut self.shown_paths,
            &mut self.changes,
            &path,
            Some(orientation),
        );

        if self.queued.put(path.clone(), orientation) {
            *self.pending_counts.entry(path).or_default() += 1;
        }
    }

    fn reset_failures(&mut self) {
        self.failure_count = 0;
        self.last_failure = None;
    }

    /// Sends writes in turn order. Back-pressure keeps the remaining writes queued.
    pub fn pump(&mut self, writer: &mut impl OrientationWriter) -> Vec<String> {
        let mut failures = Vec::new();
        while let Some((path, orientation)) = self.queued.front().cloned() {
            match writer.write_orientation(path.clone(), orientation) {
                Ok(id) => {
                    self.queued.pop_front();
                    if let Some(replaced) = self.sent.insert(id, SentWrite { path, orientation }) {
                        self.complete_pending(&replaced.path);
                    }
                }
                Err(SubmitError::QueueFull) => break,
                Err(SubmitError::Stopped) => {
                    self.queued.pop_front();
                    self.complete_pending(&path);
                    if let Some(message) =
                        self.fail_write(&path, None, worker_stopped_text().to_owned())
                    {
                        failures.push(message);
                    }
                }
            }
        }
        failures
    }

    /// Returns the turn sent for this request and path.
    pub fn sent_turn(&self, id: RequestId, path: &Path) -> Option<u16> {
        self.sent
            .get(&id)
            .filter(|write| write.path == path)
            .map(|write| write.orientation)
    }

    /// Completes a sent write and returns a user-facing message when it failed (then the image
    /// turns back unless a newer write of it is queued or sent).
    pub fn written(
        &mut self,
        id: RequestId,
        path: &Path,
        result: Result<(), String>,
    ) -> Option<String> {
        let write = self.sent.remove(&id)?;
        if write.path != path {
            let _ = self.sent.insert(id, write);
            return None;
        }
        self.complete_pending(path);
        match result {
            Ok(()) => {
                let has_newer = self.has_newer_pending(path, id);
                let own_metadata = supports_embedded(path);
                if let Some(entry) = self.entries.get_mut(path) {
                    entry.confirmed = Some(write.orientation);
                    if own_metadata {
                        // Now the file's own Exif value; a RAW's sidecar is read again instead.
                        entry.confirmed_by_write = true;
                        entry.embedded = Some(write.orientation);
                    }
                    if !has_newer {
                        let confirmed = entry.confirmed;
                        show(
                            entry,
                            &mut self.shown_paths,
                            &mut self.changes,
                            path,
                            confirmed,
                        );
                    }
                }
                None
            }
            Err(error) => self.fail_write(path, Some(id), error),
        }
    }

    /// Applies a folder read's XMP orientations without replacing a newer optimistic value: a
    /// path with a queued write, or with a write sent after `read_id` and not answered, keeps
    /// its shown value. A path missing from the map loses its confirmed value unless RawStride
    /// wrote it into the file itself.
    pub fn read(
        &mut self,
        read_id: RequestId,
        orientations: &HashMap<PathBuf, u16>,
        paths: &[PathBuf],
    ) {
        for path in paths {
            let entry = self.entries.entry(path.clone()).or_default();
            match orientations.get(path).copied().and_then(valid) {
                Some(value) => {
                    entry.confirmed = Some(value);
                    entry.confirmed_by_write = false;
                }
                None => {
                    if !entry.confirmed_by_write {
                        entry.confirmed = None;
                    }
                }
            }
            let queued = self.queued.contains(path);
            let newer_sent = self
                .sent
                .iter()
                .any(|(id, write)| *id > read_id && write.path == *path);
            if !queued && !newer_sent {
                let confirmed = entry.confirmed;
                show(
                    entry,
                    &mut self.shown_paths,
                    &mut self.changes,
                    path,
                    confirmed,
                );
            }
        }
    }

    /// "Reload Folder" (ADR 0026 §3.1, T250): forgets the embedded value of each of `paths`
    /// (absolute) whose entry has no write queued or sent (`is_pending`) and no turn waiting for
    /// its embedded value (`is_waiting`), so the next turn of a file turned by another program
    /// asks for its value again. The confirmed value, `confirmed_by_write` and the shown value
    /// are not changed: a value RawStride wrote is kept (see `confirmed_by_write`), and a turn
    /// starts from it before the embedded one.
    pub fn forget_embedded(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if self.is_pending(path) || self.is_waiting(path) {
                continue;
            }
            if let Some(entry) = self.entries.get_mut(path) {
                entry.embedded = None;
            }
        }
    }

    /// Whether something is kept for `path` (absolute).
    pub fn contains(&self, path: &Path) -> bool {
        self.entries.contains_key(path)
    }

    /// The shown value of `path` (absolute); `None` means "the file's own".
    pub fn orientation(&self, path: &Path) -> Option<u16> {
        self.entries.get(path)?.shown
    }

    /// The changes of the shown values since the last call, in order; empties the list.
    pub fn take_changes(&mut self) -> Vec<(PathBuf, Option<u16>)> {
        std::mem::take(&mut self.changes)
    }

    /// The status-line text for the write failures since the last turn: `None` without
    /// failures, the message of the failed image for one, and the count plus the last failure
    /// for more.
    pub fn failure_text(&self) -> Option<String> {
        let last = self.last_failure.as_ref()?;
        match self.failure_count {
            0 => None,
            1 => Some(rotation_failure_message(&last.name, &last.error)),
            count => Some(rotation_failures_text(count, &last.name, &last.error)),
        }
    }

    /// Whether a write for `path` (absolute) is queued or sent and has no answer yet. A path
    /// that only waits for its embedded value has no write yet and is not pending.
    pub fn is_pending(&self, path: &Path) -> bool {
        self.pending_counts.contains_key(path)
    }

    /// The number of writes queued or sent and not answered.
    pub fn pending(&self) -> usize {
        self.queued.len() + self.sent.len()
    }

    /// The paths with a pending write: the sent ones in request order, then the queued ones.
    pub fn pending_paths(&self) -> Vec<PathBuf> {
        let mut seen = HashSet::new();
        self.sent
            .values()
            .map(|write| &write.path)
            .chain(self.queued.paths())
            .filter(|path| seen.insert(*path))
            .cloned()
            .collect()
    }

    /// Whether a turn of `path` (absolute) waits for its embedded value: asked for and not
    /// come, or turns kept that are not applied yet.
    pub fn is_waiting(&self, path: &Path) -> bool {
        self.entries
            .get(path)
            .is_some_and(|entry| entry.requested || entry.waiting != 0)
    }

    /// The paths that wait for their embedded value, sorted.
    pub fn waiting_paths(&self) -> Vec<PathBuf> {
        let mut paths: Vec<PathBuf> = self
            .entries
            .iter()
            .filter(|(_, entry)| entry.requested || entry.waiting != 0)
            .map(|(path, _)| path.clone())
            .collect();
        paths.sort();
        paths
    }

    /// Drops the paths not kept and not pending. Each dropped path that had a shown value
    /// records `(path, None)`, the dropped paths sorted. A path that only waits for its embedded
    /// value is dropped with its waiting turns.
    pub fn prune(&mut self, keep: impl Fn(&Path) -> bool) {
        let pending = &self.pending_counts;
        self.entries
            .retain(|path, _| keep(path) || pending.contains_key(path));
        self.shown_paths.retain(|path| {
            let kept = self.entries.contains_key(path);
            if !kept {
                self.changes.push((path.clone(), None));
            }
            kept
        });
    }

    /// Fails every sent write, as when the metadata worker has stopped.
    pub fn fail_sent(&mut self) -> Vec<String> {
        let ids: Vec<_> = self.sent.keys().copied().collect();
        ids.into_iter()
            .filter_map(|id| {
                let write = self.sent.remove(&id)?;
                self.complete_pending(&write.path);
                self.fail_write(&write.path, Some(id), worker_stopped_text().to_owned())
            })
            .collect()
    }

    fn complete_pending(&mut self, path: &Path) {
        if let Some(count) = self.pending_counts.get_mut(path) {
            *count -= 1;
            if *count == 0 {
                self.pending_counts.remove(path);
            }
        }
    }

    fn has_newer_pending(&self, path: &Path, id: RequestId) -> bool {
        self.queued.contains(path)
            || self
                .sent
                .iter()
                .any(|(sent_id, write)| *sent_id > id && write.path == path)
    }

    fn fail_write(
        &mut self,
        path: &Path,
        newer_than: Option<RequestId>,
        error: String,
    ) -> Option<String> {
        let has_newer = newer_than.is_some_and(|id| self.has_newer_pending(path, id));
        if let Some(entry) = self.entries.get_mut(path)
            && !has_newer
        {
            let confirmed = entry.confirmed;
            show(
                entry,
                &mut self.shown_paths,
                &mut self.changes,
                path,
                confirmed,
            );
        }
        let name = path
            .file_name()
            .unwrap_or(path.as_os_str())
            .to_string_lossy()
            .into_owned();
        let message = rotation_failure_message(&name, &error);
        self.failure_count = self.failure_count.saturating_add(1);
        self.last_failure = Some(WriteFailure { name, error });
        Some(message)
    }
}

/// The embedded-orientation reader has stopped: no answer will come.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReaderStopped;

/// The reader of a file's own Exif orientation: one thread it owns, which reads one file at a
/// time with `rawstride_raw::inspect` (as `CaptureReader`). Asked only for an image turned without a
/// known value. The thread ends when the reader is dropped.
#[derive(Debug)]
pub struct EmbeddedOrientationReader {
    requests: FileRequests<()>,
    results: Receiver<(PathBuf, Option<u16>)>,
}

impl EmbeddedOrientationReader {
    pub fn start() -> Self {
        Self::start_with(rawstride_raw::inspect)
    }

    fn start_with(
        inspect: impl Fn(&Path) -> rawstride_raw::Result<rawstride_raw::ImageInfo> + Send + 'static,
    ) -> Self {
        let (requests, results) = FileRequests::start("pw-orientation-reader", move |path, ()| {
            let orientation = inspect(&path).ok().map(|info| info.orientation);
            (path, orientation)
        });
        Self { requests, results }
    }

    /// Defer reads under this folder without waiting for a running read.
    pub fn hold_folder(&self, folder: &Path) {
        self.requests.hold_folder(folder);
    }

    /// Whether a read in the held folder is still running.
    pub fn folder_busy(&self) -> bool {
        self.requests.folder_busy()
    }

    /// Resume deferred reads.
    pub fn end_folder_hold(&self) {
        self.requests.end_folder_hold();
    }

    /// Asks for the embedded orientation of `path`; false when the reader has stopped (the
    /// caller then reads the value itself).
    pub fn request(&self, path: PathBuf) -> bool {
        self.requests.send(path, ())
    }

    /// An answer that has come back: `Ok(None)` when none has come yet, `Err(ReaderStopped)`
    /// when the thread has ended and no answer will come.
    pub fn try_recv(&self) -> Result<Option<(PathBuf, Option<u16>)>, ReaderStopped> {
        match self.results.try_recv() {
            Ok(answer) => Ok(Some(answer)),
            Err(TryRecvError::Empty) => Ok(None),
            Err(TryRecvError::Disconnected) => Err(ReaderStopped),
        }
    }
}

/// The rotation keys (ADR 0024 §2.1, O-Q1; T237): Ctrl+← turns 90° anticlockwise
/// (`Some(false)`), Ctrl+→ 90° clockwise (`Some(true)`). With Shift or Alt, or any other key,
/// `None`.
pub fn rotation_key_action(key: egui::Key, ctrl: bool, shift: bool, alt: bool) -> Option<bool> {
    if !ctrl || shift || alt {
        return None;
    }
    match key {
        egui::Key::ArrowLeft => Some(false),
        egui::Key::ArrowRight => Some(true),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EmbeddedOrientationReader, OrientationEntry, OrientationStore, OrientationWriter,
        rotation_key_action,
    };
    use crate::rating_text::{
        rotation_failure_message, rotation_failures_text, worker_stopped_text,
    };
    use crate::ratings::RatingRefused;
    use rawstride_metadata::{RequestId, SubmitError, supports_embedded};
    use rawstride_viewcore::geometry::turned;
    use std::collections::{BTreeMap, HashMap, VecDeque};
    use std::path::{Path, PathBuf};
    use std::time::Duration;

    #[derive(Clone, Copy)]
    enum WriteResponse {
        Accept,
        QueueFull,
        Stopped,
    }

    struct FakeWriter {
        responses: VecDeque<WriteResponse>,
        next_id: RequestId,
        requests: Vec<(RequestId, PathBuf, u16)>,
    }

    impl Default for FakeWriter {
        fn default() -> Self {
            Self {
                responses: VecDeque::new(),
                next_id: 1,
                requests: Vec::new(),
            }
        }
    }

    impl OrientationWriter for FakeWriter {
        fn write_orientation(
            &mut self,
            path: PathBuf,
            orientation: u16,
        ) -> Result<RequestId, SubmitError> {
            match self.responses.pop_front().unwrap_or(WriteResponse::Accept) {
                WriteResponse::Accept => {
                    let id = self.next_id;
                    self.next_id += 1;
                    self.requests.push((id, path, orientation));
                    Ok(id)
                }
                WriteResponse::QueueFull => Err(SubmitError::QueueFull),
                WriteResponse::Stopped => Err(SubmitError::Stopped),
            }
        }
    }

    fn image(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    fn read_value(store: &mut OrientationStore, path: &Path, id: RequestId, value: u16) {
        let orientations = [(path.to_path_buf(), value)].into();
        store.read(id, &orientations, &[path.to_path_buf()]);
    }

    fn read_none(store: &mut OrientationStore, path: &Path, id: RequestId) {
        store.read(id, &HashMap::new(), &[path.to_path_buf()]);
    }

    fn turn(store: &mut OrientationStore, path: &Path, clockwise: bool) -> Vec<PathBuf> {
        store
            .turn_many(&[path.to_path_buf()], clockwise)
            .expect("the turn is accepted")
    }

    fn written_values(writer: &FakeWriter) -> Vec<u16> {
        writer.requests.iter().map(|(_, _, value)| *value).collect()
    }

    #[test]
    fn a_turn_from_a_read_value_is_shown_at_once_and_queued() {
        let path = image("rawstride-turn-read.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 6);
        assert_eq!(store.take_changes(), [(path.clone(), Some(6))]);

        assert!(turn(&mut store, &path, true).is_empty());

        assert_eq!(store.orientation(&path), Some(3));
        assert_eq!(store.take_changes(), [(path.clone(), Some(3))]);
        assert!(store.is_pending(&path));
        assert!(store.pump(&mut writer).is_empty());
        assert_eq!(writer.requests, [(1, path, 3)]);
    }

    #[test]
    fn a_turn_without_a_known_value_asks_for_the_embedded_one_once() {
        let path = image("rawstride-turn-unknown.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();

        assert_eq!(turn(&mut store, &path, true), std::slice::from_ref(&path));
        assert!(turn(&mut store, &path, true).is_empty());
        assert_eq!(store.orientation(&path), None);
        assert_eq!(store.pending(), 0);
        assert!(store.take_changes().is_empty());

        store.embedded_read(&path, Some(1));

        assert_eq!(store.orientation(&path), Some(3));
        assert_eq!(store.take_changes(), [(path.clone(), Some(3))]);
        assert_eq!(store.pending(), 1);
        store.pump(&mut writer);
        assert_eq!(written_values(&writer), [3]);
        assert_eq!(store.entries[&path].waiting, 0);
    }

    #[test]
    fn turns_that_cancel_before_the_embedded_value_comes_write_nothing() {
        let path = image("rawstride-turn-cancel.ARW");
        let mut store = OrientationStore::default();
        assert_eq!(turn(&mut store, &path, true), std::slice::from_ref(&path));
        assert!(turn(&mut store, &path, false).is_empty());

        store.embedded_read(&path, Some(6));

        assert_eq!(store.orientation(&path), None);
        assert_eq!(store.pending(), 0);
        assert!(store.take_changes().is_empty());
        assert!(!store.is_waiting(&path));
    }

    #[test]
    fn a_path_waits_from_the_turn_until_its_embedded_value_comes() {
        let path = image("rawstride-turn-waits.ARW");
        let other = image("rawstride-turn-waits-other.ARW");
        let mut store = OrientationStore::default();
        read_value(&mut store, &other, 1, 1);
        assert!(!store.is_waiting(&path));
        assert!(store.waiting_paths().is_empty());

        assert_eq!(turn(&mut store, &path, true), std::slice::from_ref(&path));
        assert!(store.is_waiting(&path));
        assert!(!store.is_waiting(&other));
        assert_eq!(store.waiting_paths(), std::slice::from_ref(&path));
        assert!(!store.is_pending(&path), "no write exists yet");

        store.embedded_read(&path, Some(1));
        assert!(!store.is_waiting(&path));
        assert!(store.waiting_paths().is_empty());
    }

    #[test]
    fn a_failed_embedded_read_starts_from_1() {
        let path = image("rawstride-turn-unreadable.ARW");
        let mut store = OrientationStore::default();
        assert_eq!(turn(&mut store, &path, true), std::slice::from_ref(&path));

        store.embedded_read(&path, None);

        assert_eq!(store.orientation(&path), Some(6));
    }

    #[test]
    fn an_embedded_value_for_a_path_not_in_the_store_is_ignored() {
        let path = image("rawstride-turn-ignored.ARW");
        let mut store = OrientationStore::default();
        store.embedded_read(&path, Some(6));
        assert!(!store.entries.contains_key(&path));
        assert!(store.take_changes().is_empty());
    }

    #[test]
    fn a_mirrored_value_stays_mirrored() {
        let path = image("rawstride-turn-mirrored.ARW");
        let mut store = OrientationStore::default();
        read_value(&mut store, &path, 1, 2);

        let _ = turn(&mut store, &path, true);

        assert_eq!(store.orientation(&path), Some(7));
    }

    #[test]
    fn queued_turns_coalesce_into_the_last_value() {
        let path = image("rawstride-turn-coalesce.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);
        for _ in 0..3 {
            let _ = turn(&mut store, &path, true);
        }

        assert_eq!(store.pending(), 1);
        store.pump(&mut writer);
        assert_eq!(written_values(&writer), [8]);
        assert_eq!(store.orientation(&path), Some(8));
    }

    #[test]
    fn a_path_given_twice_is_turned_once() {
        let path = image("rawstride-turn-twice.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);

        assert_eq!(
            store.turn_many(&[path.clone(), path.clone()], true),
            Ok(vec![])
        );

        assert_eq!(store.orientation(&path), Some(6));
        store.pump(&mut writer);
        assert_eq!(written_values(&writer), [6]);
    }

    #[test]
    fn a_failed_write_turns_back_to_the_confirmed_value() {
        let path = image("rawstride-turn-failed.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 6);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        let _ = store.take_changes();
        let id = writer.requests[0].0;

        assert_eq!(
            store.written(id, &path, Err("write failed".to_owned())),
            Some(
                "Could not save the rotation for rawstride-turn-failed.ARW: write failed"
                    .to_owned()
            )
        );

        assert_eq!(store.orientation(&path), Some(6));
        assert_eq!(store.take_changes(), [(path.clone(), Some(6))]);
        assert_eq!(
            store.failure_text().as_deref(),
            Some("Could not save the rotation for rawstride-turn-failed.ARW: write failed")
        );
    }

    #[test]
    fn a_failed_write_of_an_image_without_a_read_value_turns_back_to_its_own() {
        let path = image("rawstride-turn-failed-own.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        let _ = turn(&mut store, &path, true);
        store.embedded_read(&path, Some(1));
        assert_eq!(store.orientation(&path), Some(6));
        store.pump(&mut writer);
        let _ = store.take_changes();
        let id = writer.requests[0].0;

        assert!(
            store
                .written(id, &path, Err("write failed".to_owned()))
                .is_some()
        );

        assert_eq!(store.orientation(&path), None);
        assert_eq!(store.take_changes(), [(path, None)]);
    }

    #[test]
    fn a_failed_write_keeps_a_newer_queued_value() {
        let path = image("rawstride-turn-newer.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        let _ = turn(&mut store, &path, true);
        let id = writer.requests[0].0;

        assert_eq!(
            store.written(id, &path, Err("write failed".to_owned())),
            Some(
                "Could not save the rotation for rawstride-turn-newer.ARW: write failed".to_owned()
            )
        );
        assert_eq!(store.orientation(&path), Some(3));
    }

    #[test]
    fn a_failed_write_keeps_a_newer_sent_value() {
        let path = image("rawstride-turn-newer-sent.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        let first_id = writer.requests[0].0;

        assert!(
            store
                .written(first_id, &path, Err("write failed".to_owned()))
                .is_some()
        );
        assert_eq!(store.orientation(&path), Some(3));
    }

    #[test]
    fn a_stopped_worker_turns_back_and_reports_the_rotation_text() {
        let path = image("rawstride-turn-stopped.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter {
            responses: [WriteResponse::Stopped].into(),
            ..FakeWriter::default()
        };
        read_value(&mut store, &path, 1, 1);
        let _ = turn(&mut store, &path, true);

        assert_eq!(
            store.pump(&mut writer),
            [
                "Could not save the rotation for rawstride-turn-stopped.ARW: metadata writing has stopped"
            ]
        );
        assert_eq!(store.orientation(&path), Some(1));
        assert_eq!(store.pending(), 0);

        // A sent write failed by `fail_sent` turns back as well.
        let _ = turn(&mut store, &path, false);
        store.pump(&mut writer);
        assert_eq!(store.orientation(&path), Some(8));
        assert_eq!(store.fail_sent().len(), 1);
        assert_eq!(store.orientation(&path), Some(1));
        assert_eq!(store.pending(), 0);
    }

    #[test]
    fn a_folder_read_does_not_undo_a_queued_or_newer_sent_turn() {
        let path = image("rawstride-turn-read-order.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter {
            next_id: 10,
            ..FakeWriter::default()
        };
        read_value(&mut store, &path, 1, 6);
        let _ = turn(&mut store, &path, true);
        assert_eq!(store.orientation(&path), Some(3));

        read_value(&mut store, &path, 2, 6);
        assert_eq!(store.orientation(&path), Some(3), "queued");

        store.pump(&mut writer);
        assert_eq!(writer.requests[0].0, 10);
        read_value(&mut store, &path, 5, 6);
        assert_eq!(store.orientation(&path), Some(3), "sent after the read");

        read_value(&mut store, &path, 11, 6);
        assert_eq!(store.orientation(&path), Some(6));
    }

    #[test]
    fn a_written_value_is_kept_when_a_later_read_has_no_xmp_value() {
        let path = image("rawstride-turn-written.jpg");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        let _ = turn(&mut store, &path, true);
        store.embedded_read(&path, Some(1));
        assert_eq!(store.orientation(&path), Some(6));
        store.pump(&mut writer);
        let id = writer.requests[0].0;

        assert_eq!(store.written(id, &path, Ok(())), None);
        assert_eq!(store.entries[&path].confirmed, Some(6));
        assert_eq!(store.entries[&path].embedded, Some(6));
        assert!(store.entries[&path].confirmed_by_write);

        read_none(&mut store, &path, id + 1);
        assert_eq!(store.orientation(&path), Some(6));
        assert_eq!(store.entries[&path].confirmed, Some(6));

        read_value(&mut store, &path, id + 2, 8);
        assert_eq!(store.orientation(&path), Some(8));
    }

    #[test]
    fn a_written_sidecar_value_is_taken_away_by_a_read_without_it() {
        let path = image("rawstride-turn-written.arw");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        let _ = turn(&mut store, &path, true);
        store.embedded_read(&path, Some(1));
        store.pump(&mut writer);
        let id = writer.requests[0].0;

        assert_eq!(store.written(id, &path, Ok(())), None);
        assert_eq!(store.entries[&path].confirmed, Some(6));
        assert_eq!(
            store.entries[&path].embedded,
            Some(1),
            "the RAW is unchanged"
        );
        assert!(!store.entries[&path].confirmed_by_write);

        read_none(&mut store, &path, id + 1);
        assert_eq!(store.orientation(&path), None);
    }

    #[test]
    fn a_successful_write_records_a_change_only_when_the_shown_value_changes() {
        let path = image("rawstride-turn-ok-change.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        let _ = store.take_changes();

        assert_eq!(store.written(writer.requests[0].0, &path, Ok(())), None);

        assert_eq!(store.orientation(&path), Some(6));
        assert!(store.take_changes().is_empty());
        assert!(!store.is_pending(&path));
    }

    #[test]
    fn a_read_without_a_value_takes_a_read_value_away() {
        let path = image("rawstride-turn-read-away.ARW");
        let mut store = OrientationStore::default();
        read_value(&mut store, &path, 1, 6);
        let _ = store.take_changes();

        read_none(&mut store, &path, 2);

        assert_eq!(store.orientation(&path), None);
        assert_eq!(store.take_changes(), [(path, None)]);
    }

    #[test]
    fn a_read_value_outside_1_to_8_is_taken_as_missing() {
        let path = image("rawstride-turn-read-invalid.ARW");
        let mut store = OrientationStore::default();
        read_value(&mut store, &path, 1, 9);
        assert_eq!(store.orientation(&path), None);
        read_value(&mut store, &path, 2, 0);
        assert_eq!(store.orientation(&path), None);
        assert!(store.take_changes().is_empty());
    }

    #[test]
    fn pending_turns_keep_the_first_request_order_and_all_outstanding_writes() {
        let a = image("a.ARW");
        let b = image("b.ARW");
        let c = image("c.ARW");
        let mut writer = FakeWriter::default();
        let mut store = OrientationStore::default();
        for path in [&a, &b, &c] {
            read_value(&mut store, path, 0, 1);
        }
        store.turn_many(&[a.clone(), b.clone()], true).unwrap();
        assert!(store.pump(&mut writer).is_empty());
        store.turn_many(std::slice::from_ref(&a), true).unwrap();
        assert!(store.pump(&mut writer).is_empty());
        store.turn_many(std::slice::from_ref(&c), true).unwrap();
        assert_eq!(store.pending_paths(), [a.clone(), b.clone(), c.clone()]);
        assert!(!store.is_pending(&a.with_extension("arw")));
        assert!(store.written(1, &a, Ok(())).is_none());
        assert_eq!(store.pending_paths(), [b.clone(), a.clone(), c.clone()]);
        assert!(store.is_pending(&a));
        store.prune(|_| false);
        assert!(store.orientation(&a).is_some());
        assert!(store.written(3, &a, Ok(())).is_none());
        assert!(!store.is_pending(&a));
        store.take_changes();
        store.prune(|_| false);
        assert_eq!(store.take_changes(), [(a, None)]);
        assert_eq!(store.pending_paths(), [b, c]);
    }

    #[test]
    fn prune_drops_shown_values_as_changes_to_none_and_keeps_pending_paths() {
        let a = image("rawstride-turn-prune-a.ARW");
        let b = image("rawstride-turn-prune-b.ARW");
        let c = image("rawstride-turn-prune-c.ARW");
        let waiting = image("rawstride-turn-prune-waiting.ARW");
        let mut store = OrientationStore::default();
        let orientations = [(c.clone(), 8), (a.clone(), 6), (b.clone(), 1)].into();
        store.read(1, &orientations, &[c.clone(), a.clone(), b.clone()]);
        let _ = turn(&mut store, &b, true);
        let _ = turn(&mut store, &waiting, true);
        let _ = store.take_changes();

        store.prune(|_| false);

        assert_eq!(store.take_changes(), [(a.clone(), None), (c.clone(), None)]);
        assert_eq!(store.orientation(&b), Some(6));
        assert!(store.is_pending(&b));
        assert!(!store.entries.contains_key(&a));
        assert!(!store.entries.contains_key(&c));
        assert!(!store.is_waiting(&waiting), "its waiting turns are lost");
        store.embedded_read(&waiting, Some(1));
        assert_eq!(store.orientation(&waiting), None);
    }

    #[test]
    fn unsupported_files_are_skipped_and_only_unsupported_is_refused() {
        let a = image("rawstride-turn-skip-a.ARW");
        let png = image("rawstride-turn-skip.png");
        let b = image("rawstride-turn-skip-b.DNG");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        let orientations = [(a.clone(), 1), (b.clone(), 1)].into();
        store.read(1, &orientations, &[a.clone(), b.clone()]);

        assert_eq!(
            store.turn_many(&[a.clone(), png.clone(), b.clone()], true),
            Ok(vec![])
        );
        store.pump(&mut writer);
        let written: Vec<&PathBuf> = writer.requests.iter().map(|(_, path, _)| path).collect();
        assert_eq!(written, [&a, &b]);
        assert!(!store.entries.contains_key(&png));

        let mut empty = OrientationStore::default();
        assert_eq!(
            empty.turn_many(&[png.clone(), PathBuf::from("notes.txt")], true),
            Err(RatingRefused::Unsupported)
        );
        assert_eq!(empty.turn_many(&[], false), Err(RatingRefused::Unsupported));
        assert_eq!(empty.pending(), 0);
        assert!(empty.entries.is_empty());
        assert!(empty.take_changes().is_empty());
        assert!(empty.waiting_paths().is_empty());
    }

    #[test]
    fn a_turn_resets_the_failures_also_when_it_only_waits() {
        let path = image("rawstride-turn-reset.ARW");
        let unknown = image("rawstride-turn-reset-unknown.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        read_value(&mut store, &path, 1, 1);
        let _ = turn(&mut store, &path, true);
        store.pump(&mut writer);
        assert!(
            store
                .written(writer.requests[0].0, &path, Err("disk full".to_owned()))
                .is_some()
        );
        assert!(store.failure_text().is_some());

        // A refused turn changes nothing, the failures included.
        assert_eq!(
            store.turn_many(&[image("x.png")], true),
            Err(RatingRefused::Unsupported)
        );
        assert!(store.failure_text().is_some());

        assert_eq!(
            turn(&mut store, &unknown, true),
            std::slice::from_ref(&unknown)
        );
        assert_eq!(store.failure_text(), None);
    }

    #[test]
    fn failure_text_counts_the_failures_since_the_last_turn() {
        let a = image("rawstride-turn-failures-a.ARW");
        let b = image("rawstride-turn-failures-b.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();
        let orientations = [(a.clone(), 1), (b.clone(), 1)].into();
        store.read(1, &orientations, &[a.clone(), b.clone()]);
        assert_eq!(store.turn_many(&[a.clone(), b.clone()], true), Ok(vec![]));
        store.pump(&mut writer);
        assert_eq!(store.failure_text(), None);

        let _ = store.written(writer.requests[0].0, &a, Err("fel A".to_owned()));
        let _ = store.written(writer.requests[1].0, &b, Err("fel B".to_owned()));

        assert_eq!(
            store.failure_text().as_deref(),
            Some(
                "Could not save the rotation for 2 images. Last: rawstride-turn-failures-b.ARW: fel B"
            )
        );
    }

    #[test]
    fn folder_hold_defers_only_matching_reads_and_counts_only_the_running_one() {
        let (started, entered) = std::sync::mpsc::channel();
        let (resume, gate) = std::sync::mpsc::channel();
        let timeout = Duration::from_secs(10);
        let reader = EmbeddedOrientationReader::start_with(move |path| {
            if path.ends_with("running.ARW") {
                started.send(()).unwrap();
                gate.recv_timeout(timeout)
                    .expect("running read still waiting for resume");
            }
            Ok(rawstride_raw::ImageInfo {
                orientation: 6,
                ..Default::default()
            })
        });
        assert!(reader.request("summer/running.ARW".into()));
        entered
            .recv_timeout(timeout)
            .expect("running.ARW did not enter the read function");
        reader.hold_folder(Path::new("Summer"));
        assert!(reader.folder_busy());
        for path in [
            "Summer/sub/a.ARW",
            "SUMMER/b.ARW",
            "Summer 2/c.ARW",
            "Winter/d.ARW",
        ] {
            assert!(reader.request(path.into()));
        }
        resume.send(()).unwrap();
        let receive = |expected: &str| {
            let answer = reader
                .results
                .recv_timeout(timeout)
                .unwrap_or_else(|error| {
                    panic!(
                        "waiting for {expected}, busy={}: {error}",
                        reader.folder_busy()
                    )
                });
            assert_eq!(answer, (PathBuf::from(expected), Some(6)));
        };
        receive("summer/running.ARW");
        receive("Summer 2/c.ARW");
        receive("Winter/d.ARW");
        assert!(!reader.folder_busy());
        reader.end_folder_hold();
        receive("Summer/sub/a.ARW");
        receive("SUMMER/b.ARW");
    }

    #[test]
    fn the_reader_reads_a_missing_file_as_none() {
        let reader = EmbeddedOrientationReader::start();
        let missing = std::env::temp_dir().join(format!(
            "rawstride-orientation-missing-{}.arw",
            std::process::id()
        ));
        assert!(reader.request(missing.clone()));
        let started = std::time::Instant::now();
        let answer = loop {
            if let Some(answer) = reader.try_recv().expect("the reader runs") {
                break answer;
            }
            assert!(started.elapsed() < Duration::from_secs(10), "no answer");
            std::thread::sleep(Duration::from_millis(5));
        };
        assert_eq!(answer, (missing, None));
    }

    /// ADR 0024 §2.1, O-Q1 (T237): Ctrl+← anticlockwise, Ctrl+→ clockwise; nothing else.
    #[test]
    fn rotation_keys_match_adr_0024() {
        use egui::Key as K;

        assert_eq!(
            rotation_key_action(K::ArrowLeft, true, false, false),
            Some(false)
        );
        assert_eq!(
            rotation_key_action(K::ArrowRight, true, false, false),
            Some(true)
        );
        for key in [K::ArrowLeft, K::ArrowRight] {
            assert_eq!(rotation_key_action(key, false, false, false), None);
            assert_eq!(rotation_key_action(key, true, true, false), None);
            assert_eq!(rotation_key_action(key, true, false, true), None);
            assert_eq!(rotation_key_action(key, false, true, false), None);
            assert_eq!(rotation_key_action(key, false, false, true), None);
        }
        for key in [K::ArrowUp, K::ArrowDown] {
            assert_eq!(rotation_key_action(key, true, false, false), None);
        }
    }

    /// T250: "Reload Folder" forgets the embedded value of a path without a write, so its next
    /// turn asks for it again; a path with a queued, sent or waiting turn keeps its entry as it
    /// was; no confirmed or shown value changes; a path not given is not touched.
    #[test]
    fn forget_embedded_forgets_only_values_without_a_write() {
        let plain = image("rawstride-forget-plain.ARW");
        let queued = image("rawstride-forget-queued.ARW");
        let sent = image("rawstride-forget-sent.ARW");
        let waiting = image("rawstride-forget-waiting.ARW");
        let read = image("rawstride-forget-read.ARW");
        let other = image("rawstride-forget-other.ARW");
        let mut store = OrientationStore::default();
        let mut writer = FakeWriter::default();

        // `plain`: its embedded value read for turns that cancelled; nothing pending.
        assert_eq!(turn(&mut store, &plain, true), std::slice::from_ref(&plain));
        assert!(turn(&mut store, &plain, false).is_empty());
        store.embedded_read(&plain, Some(6));
        // `sent`: a turn written and not answered.
        read_value(&mut store, &sent, 1, 6);
        let _ = turn(&mut store, &sent, true);
        assert!(store.pump(&mut writer).is_empty());
        // `queued`: a turn not sent yet.
        read_value(&mut store, &queued, 2, 6);
        let _ = turn(&mut store, &queued, true);
        // `waiting`: a turn waiting for its embedded value.
        let _ = turn(&mut store, &waiting, true);
        // `read`: an XMP value read; `other`: not given to `forget_embedded`.
        read_value(&mut store, &read, 3, 8);
        for path in [&sent, &queued, &read, &other] {
            store.entries.entry(path.clone()).or_default().embedded = Some(5);
        }
        let _ = store.take_changes();
        let before: Vec<(Option<u16>, Option<u16>, bool, u8)> = [&queued, &sent, &waiting]
            .iter()
            .map(|path| {
                let entry = &store.entries[*path];
                (entry.embedded, entry.shown, entry.requested, entry.waiting)
            })
            .collect();

        store.forget_embedded(&[
            plain.clone(),
            queued.clone(),
            sent.clone(),
            waiting.clone(),
            read.clone(),
        ]);

        assert_eq!(store.entries[&plain].embedded, None);
        assert_eq!(store.entries[&read].embedded, None);
        assert_eq!(store.entries[&read].confirmed, Some(8));
        assert_eq!(store.orientation(&read), Some(8));
        assert_eq!(store.entries[&other].embedded, Some(5));
        let after: Vec<(Option<u16>, Option<u16>, bool, u8)> = [&queued, &sent, &waiting]
            .iter()
            .map(|path| {
                let entry = &store.entries[*path];
                (entry.embedded, entry.shown, entry.requested, entry.waiting)
            })
            .collect();
        assert_eq!(after, before);
        assert!(store.take_changes().is_empty());

        // The next turn of `plain` asks for its embedded value again.
        assert_eq!(turn(&mut store, &plain, true), std::slice::from_ref(&plain));
    }

    /// What a batch of turns leaves (T268): each image's shown, confirmed and embedded value and
    /// whether RawStride wrote it, the writes pending, the failure count, the failure messages
    /// sorted, the changes since the turn sorted, and the name of the last failure.
    type TurnBatchResult = (
        Vec<(Option<u16>, Option<u16>, Option<u16>, bool)>,
        usize,
        usize,
        Vec<String>,
        Vec<(PathBuf, Option<u16>)>,
        Option<String>,
    );

    /// One clockwise turn of three different images read as 1 (one write succeeds, two fail),
    /// its answers given in `order` (indexes of the images).
    fn turn_batch_answered_in(order: [usize; 3]) -> TurnBatchResult {
        let paths = [
            image("rawstride-turn-order-a.jpg"),
            image("rawstride-turn-order-b.ARW"),
            image("rawstride-turn-order-c.DNG"),
        ];
        let mut store = OrientationStore::default();
        let read: HashMap<PathBuf, u16> = paths.iter().map(|path| (path.clone(), 1)).collect();
        store.read(1, &read, &paths);
        let mut writer = FakeWriter::default();
        assert!(
            store
                .turn_many(&paths, true)
                .expect("the turn is accepted")
                .is_empty()
        );
        store.take_changes();
        assert!(store.pump(&mut writer).is_empty());
        assert_eq!(writer.requests.len(), 3);
        let results = [Ok(()), Err("fel B".to_owned()), Err("fel C".to_owned())];

        let mut messages: Vec<String> = order
            .iter()
            .filter_map(|&index| {
                let (id, path, _) = &writer.requests[index];
                store.written(*id, path, results[index].clone())
            })
            .collect();

        messages.sort();
        let mut changes = store.take_changes();
        changes.sort();
        let values = paths
            .iter()
            .map(|path| {
                let entry = &store.entries[path];
                (
                    entry.shown,
                    entry.confirmed,
                    entry.embedded,
                    entry.confirmed_by_write,
                )
            })
            .collect();
        let last = store.last_failure.as_ref().map(|last| last.name.clone());
        (
            values,
            store.pending(),
            store.failure_count,
            messages,
            changes,
            last,
        )
    }

    /// ADR 0007 §9.6 point 2 (T268): with several write processes the metadata worker may answer
    /// a batch's turns of different images in another order than they were sent; the store ends
    /// the same, the lists filled as answers come and the last failure compared without regard
    /// to order.
    #[test]
    fn a_batchs_turn_answers_in_reverse_order_give_the_same_result() {
        let in_order = turn_batch_answered_in([0, 1, 2]);
        let reverse = turn_batch_answered_in([2, 1, 0]);

        assert_eq!(in_order.0, reverse.0);
        assert_eq!(
            in_order.0,
            [
                (Some(6), Some(6), Some(6), true),
                (Some(1), Some(1), None, false),
                (Some(1), Some(1), None, false),
            ]
        );
        assert_eq!((in_order.1, in_order.2), (0, 2));
        assert_eq!((reverse.1, reverse.2), (0, 2));
        assert_eq!(in_order.3, reverse.3);
        assert_eq!(in_order.4, reverse.4);
        let failed = [
            Some("rawstride-turn-order-b.ARW".to_owned()),
            Some("rawstride-turn-order-c.DNG".to_owned()),
        ];
        assert!(failed.contains(&in_order.5), "{:?}", in_order.5);
        assert!(failed.contains(&reverse.5), "{:?}", reverse.5);
    }

    #[test]
    fn a_new_turn_of_a_queued_write_takes_its_place_in_the_queue() {
        let [a, b, c] = ["a", "b", "c"].map(|name| image(&format!("turn-queue-{name}.ARW")));
        let mut store = OrientationStore::default();
        for path in [&a, &b, &c] {
            read_value(&mut store, path, 1, 1);
            let _ = turn(&mut store, path, true);
        }
        // a is taken, so the places of the others have moved.
        let mut writer = FakeWriter {
            responses: [WriteResponse::Accept, WriteResponse::QueueFull].into(),
            ..FakeWriter::default()
        };
        store.pump(&mut writer);

        let again = [c.clone(), a.clone(), b.clone()];
        assert_eq!(store.turn_many(&again, true), Ok(vec![]));

        store.pump(&mut writer);
        assert_eq!(
            writer.requests,
            [(1, a.clone(), 6), (2, b, 3), (3, c, 3), (4, a, 3)]
        );
    }

    /// The store as it was before T703: every lookup searches the writes.
    #[derive(Default)]
    struct Model {
        entries: HashMap<PathBuf, OrientationEntry>,
        queued: Vec<(PathBuf, u16)>,
        sent: BTreeMap<RequestId, (PathBuf, u16)>,
        changes: Vec<(PathBuf, Option<u16>)>,
        failures: Vec<(String, String)>,
    }

    impl Model {
        fn show(&mut self, path: &Path, value: Option<u16>) {
            if let Some(entry) = self.entries.get_mut(path)
                && entry.shown != value
            {
                entry.shown = value;
                self.changes.push((path.to_path_buf(), value));
            }
        }

        fn show_confirmed(&mut self, path: &Path) {
            self.show(path, self.entries.get(path).and_then(|e| e.confirmed));
        }

        fn put(&mut self, path: &Path, value: u16) {
            self.show(path, Some(value));
            match self.queued.iter_mut().find(|write| write.0 == path) {
                Some(write) => write.1 = value,
                None => self.queued.push((path.to_path_buf(), value)),
            }
        }

        fn turn_many(&mut self, paths: &[PathBuf], clockwise: bool) -> Vec<PathBuf> {
            self.failures.clear();
            let mut ask = Vec::new();
            for (index, path) in paths.iter().enumerate() {
                if paths[..index].contains(path) {
                    continue;
                }
                let entry = self.entries.entry(path.clone()).or_default();
                if let Some(start) = entry.shown.or(entry.confirmed).or(entry.embedded) {
                    self.put(path, turned(start, clockwise));
                    continue;
                }
                entry.waiting = (entry.waiting + if clockwise { 1 } else { 3 }) % 4;
                if !entry.requested {
                    entry.requested = true;
                    ask.push(path.clone());
                }
            }
            ask
        }

        fn embedded_read(&mut self, path: &Path, orientation: Option<u16>) {
            let Some(entry) = self.entries.get_mut(path) else {
                return;
            };
            let embedded = orientation.filter(|value| (1..=8).contains(value));
            entry.embedded = embedded.or(Some(1));
            entry.requested = false;
            let turns = std::mem::take(&mut entry.waiting);
            if let Some(start) = entry.shown.or(entry.confirmed).or(entry.embedded)
                && turns != 0
            {
                self.put(path, (0..turns).fold(start, |value, _| turned(value, true)));
            }
        }

        fn newer(&self, path: &Path, id: RequestId) -> bool {
            self.queued.iter().any(|write| write.0 == path)
                || self
                    .sent
                    .iter()
                    .any(|(sent, write)| *sent > id && write.0 == path)
        }

        fn fail(&mut self, path: &Path, newer: bool, error: &str) -> String {
            if !newer {
                self.show_confirmed(path);
            }
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            self.failures.push((name.clone(), error.to_owned()));
            rotation_failure_message(&name, error)
        }

        fn pump(&mut self, writer: &mut FakeWriter) -> Vec<String> {
            let mut failures = Vec::new();
            while let Some((path, value)) = self.queued.first().cloned() {
                match writer.write_orientation(path.clone(), value) {
                    Ok(id) => {
                        self.queued.remove(0);
                        self.sent.insert(id, (path, value));
                    }
                    Err(SubmitError::QueueFull) => break,
                    Err(SubmitError::Stopped) => {
                        self.queued.remove(0);
                        failures.push(self.fail(&path, false, worker_stopped_text()));
                    }
                }
            }
            failures
        }

        fn written(
            &mut self,
            id: RequestId,
            path: &Path,
            result: Result<(), String>,
        ) -> Option<String> {
            if self.sent.get(&id)?.0 != path {
                return None;
            }
            let (_, value) = self.sent.remove(&id)?;
            let newer = self.newer(path, id);
            if let Err(error) = result {
                return Some(self.fail(path, newer, &error));
            }
            if let Some(entry) = self.entries.get_mut(path) {
                entry.confirmed = Some(value);
                if supports_embedded(path) {
                    entry.confirmed_by_write = true;
                    entry.embedded = Some(value);
                }
                if !newer {
                    self.show_confirmed(path);
                }
            }
            None
        }

        fn read(&mut self, id: RequestId, values: &HashMap<PathBuf, u16>, paths: &[PathBuf]) {
            for path in paths {
                let entry = self.entries.entry(path.clone()).or_default();
                let value = values.get(path).copied();
                if let Some(value) = value.filter(|value| (1..=8).contains(value)) {
                    entry.confirmed = Some(value);
                    entry.confirmed_by_write = false;
                } else if !entry.confirmed_by_write {
                    entry.confirmed = None;
                }
                if !self.newer(path, id) {
                    self.show_confirmed(path);
                }
            }
        }

        fn fail_sent(&mut self) -> Vec<String> {
            let mut failures = Vec::new();
            while let Some((id, (path, _))) = self.sent.pop_first() {
                let newer = self.newer(&path, id);
                failures.push(self.fail(&path, newer, worker_stopped_text()));
            }
            failures
        }

        fn pending_paths(&self) -> Vec<PathBuf> {
            let mut paths: Vec<PathBuf> = Vec::new();
            for (path, _) in self.sent.values().chain(&self.queued) {
                if !paths.contains(path) {
                    paths.push(path.clone());
                }
            }
            paths
        }

        fn prune(&mut self, keep: &Path) {
            let pending = self.pending_paths();
            let mut dropped: Vec<_> = self.entries.keys().cloned().collect();
            dropped.retain(|path| path != keep && !pending.contains(path));
            dropped.sort();
            for path in dropped {
                if let Some(entry) = self.entries.remove(&path)
                    && entry.shown.is_some()
                {
                    self.changes.push((path, None));
                }
            }
        }

        fn failure_text(&self) -> Option<String> {
            let (name, error) = self.failures.last()?;
            Some(match self.failures.len() {
                1 => rotation_failure_message(name, error),
                count => rotation_failures_text(count, name, error),
            })
        }
    }

    #[test]
    fn long_sequences_give_the_same_as_a_store_that_searches_every_write() {
        let mut seed = 703_u64;
        let mut random = move |below: usize| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) as usize % below
        };
        // Each image in two spellings that are the same `Path`: a write keeps the first one.
        let images: Vec<PathBuf> = ["0.ARW", "1.JPG", "2.ARW", "3.JPG", "4.DNG"]
            .into_iter()
            .flat_map(|name| {
                [
                    std::env::temp_dir().join(name),
                    std::env::temp_dir().join(".").join(name),
                ]
            })
            .collect();
        assert_eq!(images[0], images[1]);
        assert_ne!(images[0].as_os_str(), images[1].as_os_str());
        let spelled = |writer: FakeWriter| -> Vec<_> {
            writer
                .requests
                .into_iter()
                .map(|(id, path, value)| (id, path.into_os_string(), value))
                .collect()
        };

        let mut store = OrientationStore::default();
        let mut model = Model::default();
        let mut next_id = 1;
        for step in 0..30_000 {
            let path = images[random(images.len())].clone();
            let some: Vec<PathBuf> = (0..1 + random(6))
                .map(|_| images[random(images.len())].clone())
                .collect();
            // Mostly the number of a sent write, else one that may be unknown.
            let id = match model.sent.keys().nth(random(4)) {
                Some(id) => *id,
                None => 1 + random(40) as RequestId,
            };
            match random(16) {
                0..=4 => {
                    let clockwise = random(3) != 0;
                    let expected = model.turn_many(&some, clockwise);
                    assert_eq!(store.turn_many(&some, clockwise), Ok(expected), "{step}");
                }
                5 | 6 => {
                    let value = Some(random(10) as u16).filter(|value| *value != 0);
                    store.embedded_read(&path, value);
                    model.embedded_read(&path, value);
                }
                7..=9 => {
                    let mut responses: VecDeque<_> = (0..random(5))
                        .map(|_| match random(8) {
                            0 => WriteResponse::Stopped,
                            _ => WriteResponse::Accept,
                        })
                        .collect();
                    responses.push_back(WriteResponse::QueueFull);
                    // Now and then the numbers start again, so a sent write is replaced.
                    if random(100) == 0 {
                        next_id = 1;
                    }
                    let [mut writer, mut expected] = [(); 2].map(|()| FakeWriter {
                        responses: responses.clone(),
                        next_id,
                        requests: Vec::new(),
                    });
                    // What a copy sends does not change the store.
                    store.clone().pump(&mut FakeWriter::default());
                    assert_eq!(store.pump(&mut writer), model.pump(&mut expected), "{step}");
                    next_id = writer.next_id;
                    assert_eq!(spelled(writer), spelled(expected), "{step}");
                }
                10..=12 => {
                    // Sometimes for another path than the one sent.
                    let path = match model.sent.get(&id) {
                        Some((sent, _)) if random(8) != 0 => sent.clone(),
                        _ => path,
                    };
                    let result = match random(3) {
                        0 => Err(format!("failed {step}")),
                        _ => Ok(()),
                    };
                    assert_eq!(
                        store.sent_turn(id, &path),
                        model
                            .sent
                            .get(&id)
                            .filter(|write| write.0 == path)
                            .map(|write| write.1)
                    );
                    assert_eq!(
                        store.written(id, &path, result.clone()),
                        model.written(id, &path, result),
                        "{step}"
                    );
                }
                13 => {
                    let values = some
                        .iter()
                        .skip(1)
                        .map(|path| (path.clone(), random(10) as u16))
                        .collect();
                    store.read(id, &values, &some);
                    model.read(id, &values, &some);
                }
                14 => {
                    store.prune(|kept| kept == path);
                    model.prune(&path);
                }
                _ if random(10) == 0 => {
                    assert_eq!(store.fail_sent(), model.fail_sent(), "{step}")
                }
                _ => {
                    let pending = model.pending_paths();
                    store.forget_embedded(&some);
                    for path in &some {
                        if let Some(entry) = model.entries.get_mut(path)
                            && !pending.contains(path)
                            && !entry.requested
                            && entry.waiting == 0
                        {
                            entry.embedded = None;
                        }
                    }
                }
            }

            assert_eq!(
                store.take_changes(),
                std::mem::take(&mut model.changes),
                "{step}"
            );
            assert_eq!(
                store.pending(),
                model.queued.len() + model.sent.len(),
                "{step}"
            );
            assert_eq!(store.pending_paths(), model.pending_paths(), "{step}");
            assert_eq!(store.failure_text(), model.failure_text(), "{step}");
            for path in &images {
                // All fields of the entry.
                assert_eq!(
                    format!("{:?}", store.entries.get(path)),
                    format!("{:?}", model.entries.get(path)),
                    "{step}"
                );
                // The number of unanswered writes, also when they are several.
                let writes = model.queued.iter().chain(model.sent.values());
                let count = writes.filter(|write| write.0 == *path).count();
                assert_eq!(store.is_pending(path), count != 0, "{step}");
                assert_eq!(
                    store.pending_counts.get(path).copied().unwrap_or(0),
                    count,
                    "{step}"
                );
            }
        }
    }
}
