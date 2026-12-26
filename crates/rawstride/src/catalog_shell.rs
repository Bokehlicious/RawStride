//! Owns the optional catalog and collects replies from its writer for the shell.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};

use rawstride_catalog::{
    CatalogError, CatalogIdentity, Change, Reader, RootCounts, RootRow, WriteReport, Writer,
    set_aside, thumbnails_path,
};
use rawstride_colour::Profile;

use crate::catalog_thumbs::CatalogThumbnails;
use crate::catalog_volumes::{CatalogPlace, Nesting, RootState, lies_under, nesting, root_state};
use crate::library::Drive;

type RootProfiles = (String, String, Option<String>);

#[derive(Debug)]
pub struct CatalogDraft {
    pub enabled: bool,
    pub roots: Vec<DraftRoot>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct DraftRoot {
    pub volume_key: String,
    pub label: Option<String>,
    pub letter: Option<char>,
    pub path: String,
}

#[derive(Debug, PartialEq, Eq)]
pub enum AddOutcome {
    Added,
    AlreadyThere,
    Inside(String),
    Above(Vec<String>),
}

impl CatalogDraft {
    pub fn new(enabled: bool, roots: &[RootRow]) -> CatalogDraft {
        CatalogDraft {
            enabled,
            roots: roots
                .iter()
                .map(|root| DraftRoot {
                    volume_key: root.volume_key.clone(),
                    label: root.label.clone(),
                    letter: root.last_letter,
                    path: root.path.clone(),
                })
                .collect(),
        }
    }

    pub fn add(&mut self, place: CatalogPlace) -> AddOutcome {
        let existing: Vec<_> = self
            .roots
            .iter()
            .map(|root| (root.volume_key.clone(), root.path.clone()))
            .collect();
        match nesting(&existing, &(place.volume_key.clone(), place.path.clone())) {
            Nesting::Same => AddOutcome::AlreadyThere,
            Nesting::Inside(root) => AddOutcome::Inside(root),
            Nesting::Above(paths) => AddOutcome::Above(paths),
            Nesting::Separate => {
                self.insert(place);
                AddOutcome::Added
            }
        }
    }

    pub fn replace(&mut self, place: CatalogPlace) {
        self.roots.retain(|root| {
            root.volume_key != place.volume_key || !lies_under(&root.path, &place.path)
        });
        self.insert(place);
    }

    fn insert(&mut self, place: CatalogPlace) {
        // The reader sorts by volume key and path with SQLite's BINARY collation.
        let index = self.roots.partition_point(|root| {
            (&root.volume_key, &root.path) < (&place.volume_key, &place.path)
        });
        self.roots.insert(
            index,
            DraftRoot {
                volume_key: place.volume_key,
                label: place.label,
                letter: Some(place.letter),
                path: place.path,
            },
        );
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.roots.len() {
            self.roots.remove(index);
        }
    }

    pub fn changes(&self, stored: &[RootRow]) -> Vec<Change> {
        let stored_keys: HashSet<_> = stored
            .iter()
            .map(|root| (&root.volume_key, &root.path))
            .collect();
        let draft_keys: HashSet<_> = self
            .roots
            .iter()
            .map(|root| (&root.volume_key, &root.path))
            .collect();
        let added: Vec<_> = self
            .roots
            .iter()
            .filter(|root| !stored_keys.contains(&(&root.volume_key, &root.path)))
            .collect();
        let mut changes = Vec::new();
        let mut covered = Vec::new();
        for root in stored {
            if draft_keys.contains(&(&root.volume_key, &root.path)) {
                continue;
            }
            let removal = Change::RemoveRoot {
                volume_key: root.volume_key.clone(),
                path: root.path.clone(),
            };
            if added
                .iter()
                .any(|new| new.volume_key == root.volume_key && lies_under(&root.path, &new.path))
            {
                covered.push(removal);
            } else {
                changes.push(removal);
            }
        }
        // Remove an old parent before adding a narrower root. Keep an old child until the
        // replacement parent exists so removing the child preserves its catalog images.
        changes.extend(added.into_iter().map(|root| Change::AddRoot {
            volume_key: root.volume_key.clone(),
            label: root.label.clone(),
            letter: root.letter,
            path: root.path.clone(),
        }));
        changes.extend(covered);
        changes
    }
}

pub fn catalog_place_conflict(drives: &[Drive], place: &CatalogPlace) -> Option<Vec<char>> {
    // This check needs only volume identity, without probing the chosen folder again.
    match root_state(&place.volume_key, &place.path, drives, |_| true) {
        RootState::Conflict(letters) => Some(letters),
        _ => None,
    }
}

pub fn local_date_text(unix_seconds: i64, offset_seconds: i64) -> String {
    let seconds = i128::from(unix_seconds) + i128::from(offset_seconds);
    // Count from March in each 400-year Gregorian era so the leap day ends the year.
    let days = seconds.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let march_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * march_month + 2) / 5 + 1;
    let month = (march_month + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i128::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[derive(Debug, Clone, PartialEq)]
pub enum CatalogState {
    Off,
    Opening,
    Open,
    InUse,
    NoFolder,
    Failed(CatalogError),
}

type CatalogOpenResult = Result<(Reader, Writer), (CatalogError, Option<CatalogIdentity>)>;

#[derive(Debug)]
struct PendingOpen {
    reply: Receiver<CatalogOpenResult>,
    thread: JoinHandle<()>,
}

#[derive(Debug)]
struct PendingWrite {
    reply: Receiver<Result<WriteReport, CatalogError>>,
    committed: Option<Sender<()>>,
    number: Option<u64>,
}

impl PendingWrite {
    fn finish(&self, result: Result<WriteReport, CatalogError>, poll: &mut CatalogWritePoll) {
        if let Err(error) = &result {
            match error {
                CatalogError::Thumbnails(_) => poll.thumbnail_errors.push(error.clone()),
                _ => poll.errors.push(error.clone()),
            }
        } else if let Some(committed) = &self.committed {
            let _ = committed.send(());
        }
        if let Some(number) = self.number {
            poll.batches.push((number, result));
        }
    }
}

#[derive(Debug, Default)]
pub struct CatalogWritePoll {
    pub errors: Vec<CatalogError>,
    pub thumbnail_errors: Vec<CatalogError>,
    pub batches: Vec<(u64, Result<WriteReport, CatalogError>)>,
}

#[derive(Debug)]
pub struct CatalogShell {
    path: Option<PathBuf>,
    opening: Option<PendingOpen>,
    thumbnails: Option<CatalogThumbnails>,
    reader: Option<Reader>,
    writer: Option<Writer>,
    recovery: Option<CatalogIdentity>,
    pending: Vec<PendingWrite>,
    next_write: u64,
    drained: Vec<(u64, Result<WriteReport, CatalogError>)>,
    state: CatalogState,
}

impl CatalogShell {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            opening: None,
            thumbnails: None,
            reader: None,
            writer: None,
            recovery: None,
            pending: Vec::new(),
            next_write: 0,
            drained: Vec::new(),
            state: CatalogState::Off,
        }
    }

    pub fn turn_on(&mut self) {
        let Some(path) = self.path_to_open() else {
            return;
        };
        let result = Self::open(path);
        self.apply_open_result(result);
    }

    pub fn begin_turn_on(&mut self) {
        let Some(path) = self.path_to_open().map(Path::to_path_buf) else {
            return;
        };
        let (sender, reply) = mpsc::channel();
        match thread::Builder::new()
            .name("catalog-open".into())
            .spawn(move || {
                let _ = sender.send(Self::open(&path));
            }) {
            Ok(thread) => {
                self.opening = Some(PendingOpen { reply, thread });
                self.state = CatalogState::Opening;
            }
            Err(error) => {
                self.state = CatalogState::Failed(CatalogError::Thread(error.to_string()));
            }
        }
    }

    pub fn poll_opening(&mut self) -> bool {
        let Some(opening) = &self.opening else {
            return false;
        };
        let result = match opening.reply.try_recv() {
            Ok(result) => Some(result),
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => None,
        };
        // Drop the handle without joining on the window thread.
        self.opening = None;
        self.finish_opening(result);
        true
    }

    fn path_to_open(&mut self) -> Option<&Path> {
        if matches!(self.state, CatalogState::Open | CatalogState::Opening) {
            return None;
        }
        self.recovery = None;
        if self.path.is_none() {
            self.state = CatalogState::NoFolder;
        }
        self.path.as_deref()
    }

    fn open(path: &Path) -> CatalogOpenResult {
        let writer = Writer::start_with_recovery(path)?;
        match Reader::open(path) {
            Ok(reader) => Ok((reader, writer)),
            Err(error) => {
                let _ = writer.close();
                Err((error, None))
            }
        }
    }

    fn finish_opening(&mut self, result: Option<CatalogOpenResult>) {
        self.apply_open_result(result.unwrap_or_else(|| {
            Err((
                CatalogError::Thread("catalog-open ended without a result".into()),
                None,
            ))
        }));
    }

    fn apply_open_result(&mut self, result: CatalogOpenResult) {
        match result {
            Ok((reader, writer)) => {
                self.reader = Some(reader);
                self.writer = Some(writer);
                self.state = CatalogState::Open;
            }
            Err((CatalogError::InUse, _)) => self.state = CatalogState::InUse,
            Err((error, identity)) => {
                self.recovery = identity;
                self.state = CatalogState::Failed(error);
            }
        }
    }

    pub fn turn_off(&mut self) -> Vec<CatalogError> {
        // Join the display reader before releasing the writer lock. The next open or recovery
        // must be able to work with the catalog files without a batch from this session.
        drop(self.thumbnails.take());
        if let Some(opening) = self.opening.take() {
            let _ = opening.thread.join();
            self.finish_opening(opening.reply.recv().ok());
        }
        drop(self.reader.take());
        let mut poll = CatalogWritePoll::default();
        if let Some(writer) = self.writer.take()
            && let Err(error) = writer.close()
        {
            poll.errors.push(error);
        }
        // After the close, each reply is available or its sender has disconnected.
        for pending in self.pending.drain(..) {
            let result = pending
                .reply
                .try_recv()
                .unwrap_or(Err(CatalogError::Closed));
            pending.finish(result, &mut poll);
        }
        self.drained.extend(poll.batches);
        self.recovery = None;
        self.state = CatalogState::Off;
        poll.errors
    }

    pub fn can_start_new(&self) -> bool {
        self.recovery.is_some()
            && matches!(
                self.state,
                CatalogState::Failed(
                    CatalogError::Damaged(_)
                        | CatalogError::NotACatalog
                        | CatalogError::MigrationFailed { .. }
                )
            )
    }

    pub fn start_new(&mut self, date: &str) -> Result<PathBuf, CatalogError> {
        if !self.can_start_new() {
            return Err(CatalogError::Closed);
        }
        drop(self.thumbnails.take());
        let path = self.path.as_deref().ok_or(CatalogError::Closed)?;
        let identity = self.recovery.as_ref().ok_or(CatalogError::Closed)?;
        let backup = set_aside(path, date, identity)?;
        self.recovery = None;
        self.turn_on();
        Ok(backup)
    }

    pub fn state(&self) -> &CatalogState {
        &self.state
    }

    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    pub fn start_thumbnail_reader(&mut self, profile: Profile, generation: u64) {
        if self.state == CatalogState::Open
            && self.thumbnails.is_none()
            && let Some(path) = self.path.clone()
        {
            self.thumbnails = CatalogThumbnails::start(path, profile, generation).ok();
        }
    }

    pub fn thumbnail_reader(&self) -> Option<&CatalogThumbnails> {
        self.thumbnails.as_ref()
    }

    pub fn file_size(&self) -> Option<u64> {
        sqlite_file_size(self.path()?)
    }

    pub fn thumbnails_size(&self) -> Option<u64> {
        sqlite_file_size(&thumbnails_path(self.path()?))
    }

    pub fn roots(&self) -> Result<Vec<RootRow>, CatalogError> {
        self.read_roots(Reader::roots)
    }

    pub fn root_counts(&self) -> Result<Vec<RootCounts>, CatalogError> {
        self.read_roots(Reader::root_counts)
    }

    pub fn root_profiles(&self) -> Result<Vec<RootProfiles>, CatalogError> {
        self.read_roots(Reader::root_profiles)
    }

    fn read_roots<T>(
        &self,
        read: impl FnOnce(&Reader) -> Result<Vec<T>, CatalogError>,
    ) -> Result<Vec<T>, CatalogError> {
        match self.state {
            CatalogState::Open => read(self.reader.as_ref().ok_or(CatalogError::Closed)?),
            CatalogState::Off | CatalogState::InUse => match self.path() {
                Some(path) if path.try_exists().unwrap_or(true) => read(&Reader::open(path)?),
                _ => Ok(Vec::new()),
            },
            CatalogState::Opening | CatalogState::NoFolder | CatalogState::Failed(_) => {
                Err(CatalogError::Closed)
            }
        }
    }

    pub fn write(&mut self, changes: Vec<Change>) -> Result<u64, CatalogError> {
        let number = self.next_write.wrapping_add(1);
        self.submit(changes, None, Some(number))?;
        self.next_write = number;
        Ok(number)
    }

    /// Signals that the writer committed the batch. A failed batch drops the sender.
    pub(crate) fn write_with_receipt(
        &mut self,
        changes: Vec<Change>,
    ) -> Result<Receiver<()>, CatalogError> {
        let (committed, receipt) = mpsc::channel();
        self.submit(changes, Some(committed), None)?;
        Ok(receipt)
    }

    fn submit(
        &mut self,
        changes: Vec<Change>,
        committed: Option<Sender<()>>,
        number: Option<u64>,
    ) -> Result<(), CatalogError> {
        let writer = self.writer.as_ref().ok_or(CatalogError::Closed)?;
        self.pending.push(PendingWrite {
            reply: writer.write(changes)?,
            committed,
            number,
        });
        Ok(())
    }

    /// Lets the UI request another frame while there are batches to poll.
    pub fn has_pending_writes(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn pending_writes(&self) -> usize {
        self.pending.len()
    }

    /// Polls only for errors in tests. The shell uses [`Self::poll_with_reports`].
    #[cfg(test)]
    pub fn poll(&mut self) -> Vec<CatalogError> {
        self.poll_with_reports().errors
    }

    /// Polls writes and reports each numbered batch once, including batches drained at shutdown.
    pub fn poll_with_reports(&mut self) -> CatalogWritePoll {
        let mut poll = CatalogWritePoll {
            batches: std::mem::take(&mut self.drained),
            ..CatalogWritePoll::default()
        };
        let mut disconnected = false;
        self.pending
            .retain(|pending| match pending.reply.try_recv() {
                Ok(result) => {
                    pending.finish(result, &mut poll);
                    false
                }
                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => {
                    disconnected = true;
                    if let Some(number) = pending.number {
                        poll.batches.push((number, Err(CatalogError::Closed)));
                    }
                    false
                }
            });
        if disconnected {
            drop(self.thumbnails.take());
            drop(self.reader.take());
            drop(self.writer.take());
            for pending in self.pending.drain(..) {
                if let Ok(result) = pending.reply.try_recv() {
                    pending.finish(result, &mut poll);
                } else if let Some(number) = pending.number {
                    poll.batches.push((number, Err(CatalogError::Closed)));
                }
            }
            self.state = CatalogState::Failed(CatalogError::Closed);
            poll.errors.push(CatalogError::Closed);
        }
        poll
    }

    /// Waits for the answers to those of the batches `numbers` that are in flight, and gives the
    /// numbers of the batches the catalog has made, in the order they were sent. The answers stay
    /// for the next poll. The writer answers in that order too, so this waits no longer than
    /// [`Self::turn_off`] does.
    pub fn wait_for(&mut self, numbers: &[u64]) -> Vec<u64> {
        let mut made = Vec::new();
        for pending in &mut self.pending {
            let Some(number) = pending.number.filter(|number| numbers.contains(number)) else {
                continue;
            };
            // Without an answer the writer has ended, which the next poll finds.
            let Ok(result) = pending.reply.recv() else {
                continue;
            };
            if result.is_ok() {
                made.push(number);
            }
            let (sender, reply) = mpsc::channel();
            let _ = sender.send(result);
            pending.reply = reply;
        }
        made
    }

    pub fn see_volumes(&mut self, drives: &[Drive]) -> Option<u64> {
        if self.state != CatalogState::Open {
            return None;
        }
        let mut seen = HashSet::new();
        let mut shared = HashSet::new();
        for key in drives
            .iter()
            .filter_map(|drive| drive.volume_key.as_deref())
        {
            if !seen.insert(key) {
                shared.insert(key);
            }
        }
        let changes: Vec<_> = drives
            .iter()
            .filter_map(|drive| {
                let key = drive.volume_key.as_deref()?;
                (!shared.contains(key)).then(|| Change::SeeVolume {
                    volume_key: key.to_owned(),
                    label: drive.label.clone(),
                    letter: Some(drive.letter),
                })
            })
            .collect();
        if changes.is_empty() {
            return None;
        }
        // If the writer stopped during a batch, that batch's reply is disconnected and poll
        // reports the failure.
        self.write(changes).ok()
    }
}

fn sqlite_file_size(path: &Path) -> Option<u64> {
    let main = fs::metadata(path).ok()?.len();
    let mut wal = path.as_os_str().to_os_string();
    wal.push("-wal");
    let wal = fs::metadata(wal).map_or(0, |metadata| metadata.len());
    Some(main.saturating_add(wal))
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use rawstride_catalog::SCHEMA_VERSION;

    use super::*;
    use crate::library::DriveKind;
    use crate::{
        CatalogIndex, IndexRoot, catalog_error_text, catalog_no_folder_text,
        catalog_write_error_text,
    };

    const RECOVERY_DATE: &str = "2026-12-06";
    const DAMAGED_BYTES: &[u8] = b"\x00\x9b\x0f\xd3\x42";
    const VOLUME: &str = "photos-volume";

    #[test]
    fn thumbnails_size_counts_the_file_and_its_wal() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let shell = CatalogShell::new(Some(path.clone()));
        assert_eq!(shell.thumbnails_size(), None);
        fs::write(thumbnails_path(&path), [0; 31]).unwrap();
        assert_eq!(shell.thumbnails_size(), Some(31));
        fs::write(dir.0.join("thumbnails.sqlite-wal"), [0; 13]).unwrap();
        assert_eq!(shell.thumbnails_size(), Some(44));
    }

    #[test]
    fn turning_off_the_shell_stops_the_thumbnail_reader() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let mut shell = CatalogShell::new(Some(path.clone()));
        shell.turn_on();
        shell.start_thumbnail_reader(Profile::srgb(), 1);
        let reader = shell.thumbnail_reader().unwrap();
        reader.request(
            1,
            vec![crate::CatalogThumbnailRequest {
                index: 0,
                export: false,
                volume_key: VOLUME.into(),
                folder: "photos".into(),
                file_name: "picture.jpg".into(),
            }],
            &egui::Context::default(),
        );

        assert!(shell.turn_off().is_empty());
        assert!(shell.thumbnail_reader().is_none());
        fs::rename(&path, dir.0.join("renamed.sqlite")).unwrap();
    }

    #[test]
    fn a_disconnected_catalog_write_reports_one_failure_and_invalidates_the_index() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let mut shell = CatalogShell::new(Some(path.clone()));
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Open);
        let mut index = CatalogIndex::new(
            Some(path),
            std::sync::Arc::new(|| panic!("a paused index must not read")),
        );
        index.pause();
        index.start(
            vec![IndexRoot {
                volume_key: VOLUME.into(),
                label: None,
                letter: 'Z',
                path: "Photos".into(),
            }],
            false,
        );
        assert!(index.running());
        // Simulate the writer losing a reply by closing its channel without a result.
        let (sender, reply) = mpsc::channel();
        drop(sender);
        shell.pending.push(PendingWrite {
            reply,
            committed: None,
            number: None,
        });
        assert_eq!(shell.poll(), [CatalogError::Closed]);
        assert_eq!(shell.state(), &CatalogState::Failed(CatalogError::Closed));
        index.stop_if_catalog_failed(&shell);
        assert!(!index.running());
        assert!(index.poll(&mut shell).is_empty());
        assert!(shell.poll().is_empty());
    }

    struct TempDir(PathBuf);

    impl TempDir {
        fn new() -> Self {
            static NEXT: AtomicUsize = AtomicUsize::new(0);
            let id = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir().join(format!(
                "rawstride-catalog-shell-{}-{id}",
                std::process::id()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }

        fn catalog_path(&self) -> PathBuf {
            self.0.join("catalog.sqlite")
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn add_root(key: &str, path: &str, letter: char) -> Change {
        Change::AddRoot {
            volume_key: key.into(),
            label: None,
            letter: Some(letter),
            path: path.into(),
        }
    }

    fn poll_all(shell: &mut CatalogShell) {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            assert!(shell.poll().is_empty());
            if !shell.has_pending_writes() {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "The catalog writer did not answer"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn waited_answers_stay_for_the_poll_or_the_close_with_their_errors_and_receipts() {
        for turned_off in [false, true] {
            let dir = TempDir::new();
            let mut shell = CatalogShell::new(Some(dir.catalog_path()));
            shell.turn_on();
            let first = shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
            let receipt = shell.write_with_receipt(Vec::new()).unwrap();
            let failed = shell.write(vec![add_root("", "Invalid", 'E')]).unwrap();
            let last = shell.write(Vec::new()).unwrap();
            assert_eq!(shell.wait_for(&[last, failed, first]), [first, last]);
            // Again gives the same, and nothing has been taken.
            assert_eq!(shell.wait_for(&[first]), [first]);
            assert_eq!(shell.pending_writes(), 4);
            assert!(
                receipt.try_recv().is_err(),
                "not waited for, so not signalled"
            );

            let error = CatalogError::InvalidRecord("volume_key".into());
            let mut errors = if turned_off {
                shell.turn_off()
            } else {
                Vec::new()
            };
            // The writer answers in order, so the answer to `last` came after the receipt's.
            let poll = shell.poll_with_reports();
            errors.extend(poll.errors);
            assert_eq!(errors, std::slice::from_ref(&error));
            assert_eq!(receipt.try_recv(), Ok(()));
            let results: Vec<_> = poll
                .batches
                .iter()
                .map(|(number, result)| (*number, result.as_ref().err()))
                .collect();
            assert_eq!(
                results,
                [(first, None), (failed, Some(&error)), (last, None)]
            );
            assert!(!shell.has_pending_writes());
            assert!(shell.poll_with_reports().batches.is_empty());
        }
    }

    #[test]
    fn waiting_for_an_answer_that_never_comes_ends_and_leaves_it_to_the_poll() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();
        // The writer has ended without a reply.
        let (sender, reply) = mpsc::channel();
        drop(sender);
        shell.pending.push(PendingWrite {
            reply,
            committed: None,
            number: Some(7),
        });
        assert!(shell.wait_for(&[7]).is_empty());
        let poll = shell.poll_with_reports();
        assert_eq!(poll.errors, [CatalogError::Closed]);
        assert_eq!(poll.batches, [(7, Err(CatalogError::Closed))]);
        assert_eq!(shell.state(), &CatalogState::Failed(CatalogError::Closed));
    }

    #[test]
    fn poll_reports_each_shell_batch_once_and_excludes_index_batches() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();
        let committed = shell
            .write(vec![
                add_root(VOLUME, "Photos", 'E'),
                Change::RemoveRoot {
                    volume_key: VOLUME.into(),
                    path: "Photos".into(),
                },
            ])
            .unwrap();
        let failed = shell.write(vec![add_root("", "Invalid", 'E')]).unwrap();
        let receipt = shell.write_with_receipt(Vec::new()).unwrap();

        let mut batches = Vec::new();
        let mut errors = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while shell.has_pending_writes() {
            let poll = shell.poll_with_reports();
            batches.extend(poll.batches);
            errors.extend(poll.errors);
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(receipt.try_recv(), Ok(()));
        let [first, second] = batches.as_slice() else {
            panic!("expected only the two shell batches: {batches:?}");
        };
        assert_eq!(first.0, committed);
        assert_eq!(first.1.as_ref().unwrap().roots_removed, 1);
        assert!(shell.roots().unwrap().is_empty());
        let error = CatalogError::InvalidRecord("volume_key".into());
        assert_eq!(second, &(failed, Err(error.clone())));
        assert_eq!(errors, [error]);
        assert!(shell.poll_with_reports().batches.is_empty());
    }

    #[test]
    fn poll_reports_a_batch_drained_while_turning_off() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();
        let number = shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        assert!(shell.turn_off().is_empty());
        let poll = shell.poll_with_reports();
        assert!(poll.errors.is_empty());
        let [(reported, Ok(report))] = poll.batches.as_slice() else {
            panic!("expected one drained batch: {poll:?}");
        };
        assert_eq!((*reported, report.upserted, report.removed), (number, 0, 0));
        assert!(shell.poll_with_reports().batches.is_empty());
    }

    fn wait_for_opening(shell: &mut CatalogShell) {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while !shell.poll_opening() {
            assert!(
                std::time::Instant::now() < deadline,
                "catalog opening timed out"
            );
            thread::sleep(Duration::from_millis(5));
        }
        assert!(!shell.poll_opening());
    }

    #[test]
    fn background_opening_makes_a_new_catalog_available_once() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.begin_turn_on();
        assert_eq!(shell.state(), &CatalogState::Opening);
        assert_eq!(shell.roots().unwrap_err(), CatalogError::Closed);
        assert_eq!(shell.root_counts().unwrap_err(), CatalogError::Closed);
        wait_for_opening(&mut shell);
        assert_eq!(shell.state(), &CatalogState::Open);
        assert!(shell.roots().unwrap().is_empty());
        shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        poll_all(&mut shell);
        assert_eq!(shell.roots().unwrap().len(), 1);
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn background_opening_preserves_the_recovery_identity() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        fs::write(&path, DAMAGED_BYTES).unwrap();
        let mut synchronous = CatalogShell::new(Some(path.clone()));
        synchronous.turn_on();
        assert!(synchronous.can_start_new());
        let mut background = CatalogShell::new(Some(path));
        background.begin_turn_on();
        wait_for_opening(&mut background);
        assert_eq!(background.state(), synchronous.state());
        assert!(background.can_start_new());
    }

    #[test]
    fn turning_on_again_while_opening_keeps_the_same_thread() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.begin_turn_on();
        let worker = shell.opening.as_ref().unwrap().thread.thread().id();
        shell.begin_turn_on();
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Opening);
        assert_eq!(shell.opening.as_ref().unwrap().thread.thread().id(), worker);
        wait_for_opening(&mut shell);
        assert_eq!(shell.state(), &CatalogState::Open);
    }

    #[test]
    fn turning_off_while_opening_releases_the_catalog_before_returning() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.begin_turn_on();
        assert_eq!(shell.state(), &CatalogState::Opening);
        assert!(shell.turn_off().is_empty());
        assert_eq!(shell.state(), &CatalogState::Off);
        assert!(!shell.poll_opening());
        assert!(dir.catalog_path().is_file());
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Open);
    }

    #[test]
    fn a_disconnected_opening_reports_a_thread_failure_once() {
        let mut shell = CatalogShell::new(None);
        let (sender, reply) = mpsc::channel();
        let thread = thread::spawn(move || drop(sender));
        shell.opening = Some(PendingOpen { reply, thread });
        shell.state = CatalogState::Opening;
        wait_for_opening(&mut shell);
        assert!(matches!(
            shell.state(),
            CatalogState::Failed(CatalogError::Thread(_))
        ));
    }

    fn place(key: &str, path: &str) -> CatalogPlace {
        CatalogPlace {
            volume_key: key.into(),
            label: None,
            letter: 'E',
            path: path.into(),
        }
    }

    fn stored_root(key: &str, path: &str) -> RootRow {
        RootRow {
            volume_key: key.into(),
            label: Some("Photos disk".into()),
            last_letter: Some('E'),
            last_seen: Some(10),
            path: path.into(),
        }
    }

    fn remove_root(key: &str, path: &str) -> Change {
        Change::RemoveRoot {
            volume_key: key.into(),
            path: path.into(),
        }
    }

    #[test]
    fn adding_compares_folders_only_on_the_same_volume_and_keeps_draft_order() {
        let stored = [stored_root(VOLUME, r"A\One"), stored_root(VOLUME, r"A\Two")];
        let mut draft = CatalogDraft::new(true, &stored);
        assert!(draft.enabled);
        assert_eq!(draft.roots[0].label.as_deref(), Some("Photos disk"));
        assert_eq!(draft.roots[0].letter, Some('E'));
        assert_eq!(draft.add(place(VOLUME, r"A\One")), AddOutcome::AlreadyThere);
        assert_eq!(
            draft.add(place(VOLUME, r"A\One\Sub")),
            AddOutcome::Inside(r"A\One".into())
        );
        assert_eq!(
            draft.add(place(VOLUME, "A")),
            AddOutcome::Above(vec![r"A\One".into(), r"A\Two".into()])
        );
        assert_eq!(draft.roots, CatalogDraft::new(true, &stored).roots);
        assert_eq!(draft.add(place("other", "A")), AddOutcome::Added);
        assert_eq!(draft.add(place("third", r"A\One\Sub")), AddOutcome::Added);
        assert_eq!(draft.add(place(VOLUME, "B")), AddOutcome::Added);
        assert_eq!(
            draft
                .roots
                .iter()
                .map(|root| root.path.as_str())
                .collect::<Vec<_>>(),
            ["A", r"A\One", r"A\Two", "B", r"A\One\Sub"]
        );
    }

    #[test]
    fn replacement_removes_only_children_on_the_same_volume() {
        let mut draft = CatalogDraft::new(
            true,
            &[
                stored_root("other", r"A\One"),
                stored_root(VOLUME, r"A\One"),
                stored_root(VOLUME, r"A\Two\Sub"),
                stored_root(VOLUME, "Ab"),
            ],
        );
        draft.replace(place(VOLUME, "A"));
        assert_eq!(
            draft
                .roots
                .iter()
                .map(|root| (root.volume_key.as_str(), root.path.as_str()))
                .collect::<Vec<_>>(),
            [("other", r"A\One"), (VOLUME, "A"), (VOLUME, "Ab")]
        );
        draft.remove(3);
        assert_eq!(draft.roots.len(), 3);
    }

    #[test]
    fn draft_changes_order_removals_around_additions_and_ignore_unchanged_roots() {
        let stored = [
            stored_root("other", r"A\One"),
            stored_root(VOLUME, r"A\One"),
            stored_root(VOLUME, r"A\Two"),
            stored_root(VOLUME, "Old"),
        ];
        let mut draft = CatalogDraft::new(true, &stored);
        assert!(draft.changes(&stored).is_empty());
        draft.remove(3);
        draft.replace(place(VOLUME, "A"));
        assert_eq!(
            draft.changes(&stored),
            [
                remove_root(VOLUME, "Old"),
                add_root(VOLUME, "A", 'E'),
                remove_root(VOLUME, r"A\One"),
                remove_root(VOLUME, r"A\Two"),
            ]
        );

        let stored = [stored_root(VOLUME, "A")];
        let mut draft = CatalogDraft::new(true, &stored);
        draft.remove(0);
        assert_eq!(draft.add(place(VOLUME, r"A\x")), AddOutcome::Added);
        assert_eq!(
            draft.changes(&stored),
            [remove_root(VOLUME, "A"), add_root(VOLUME, r"A\x", 'E')]
        );
    }

    #[test]
    fn catalog_batches_save_draft_additions_removals_and_a_narrowed_folder() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();
        let stored = shell.roots().unwrap();
        let mut draft = CatalogDraft::new(true, &stored);
        assert_eq!(draft.add(place(VOLUME, "A")), AddOutcome::Added);
        assert_eq!(
            draft.add(CatalogPlace {
                label: Some("Photo disk".into()),
                ..place(VOLUME, "B")
            }),
            AddOutcome::Added
        );
        shell.write(draft.changes(&stored)).unwrap();
        poll_all(&mut shell);

        let stored = shell.roots().unwrap();
        let mut draft = CatalogDraft::new(true, &stored);
        assert_eq!(draft.roots.len(), 2);
        assert_eq!(draft.roots[0].path, "A");
        assert_eq!(draft.roots[1].path, "B");
        assert_eq!(draft.roots[1].label.as_deref(), Some("Photo disk"));
        assert_eq!(draft.roots[1].letter, Some('E'));
        draft.remove(1);
        shell.write(draft.changes(&stored)).unwrap();
        poll_all(&mut shell);

        let stored = shell.roots().unwrap();
        assert_eq!(stored.len(), 1);
        assert_eq!(stored[0].path, "A");
        let mut draft = CatalogDraft::new(true, &stored);
        draft.remove(0);
        assert_eq!(draft.add(place(VOLUME, r"A\x")), AddOutcome::Added);
        shell.write(draft.changes(&stored)).unwrap();
        poll_all(&mut shell);
        let roots = shell.roots().unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].path, r"A\x");
    }

    #[test]
    fn local_date_crosses_midnight_and_handles_leap_days_and_pre_epoch_times() {
        assert_eq!(local_date_text(0, 0), "1970-01-01");
        assert_eq!(local_date_text(951_782_400, 0), "2000-02-29");
        assert_eq!(local_date_text(1_798_761_599, 0), "2026-12-31");
        assert_eq!(local_date_text(1_798_761_599, 3_600), "2027-01-01");
        assert_eq!(local_date_text(-1, 0), "1969-12-31");
    }

    #[test]
    fn a_catalog_place_conflicts_only_when_connected_drives_share_its_key() {
        let drive = |letter, key: &str| Drive {
            volume_key: Some(key.into()),
            ..Drive::new(letter, DriveKind::Fixed, None)
        };
        let drives = [drive('E', VOLUME), drive('F', "other"), drive('G', VOLUME)];
        assert_eq!(
            catalog_place_conflict(&drives, &place(VOLUME, "A")),
            Some(vec!['E', 'G'])
        );
        assert_eq!(catalog_place_conflict(&drives, &place("other", "A")), None);
        assert_eq!(
            catalog_place_conflict(&drives, &place("missing", "A")),
            None
        );
    }

    #[test]
    fn switching_off_drains_the_queue_and_keeps_the_catalog_for_reopening() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let mut shell = CatalogShell::new(Some(path.clone()));
        assert_eq!(shell.state(), &CatalogState::Off);
        assert_eq!(shell.path(), Some(path.as_path()));
        assert!(!path.exists());
        assert_eq!(shell.file_size(), None);
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Open);
        assert!(path.is_file());

        shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        shell
            .write(vec![add_root(VOLUME, "Photos\\Nested", 'E')])
            .unwrap();
        assert_eq!(
            shell.turn_off(),
            vec![CatalogError::NestedRoot {
                path: "Photos\\Nested".into(),
            }]
        );
        assert_eq!(shell.state(), &CatalogState::Off);
        assert_eq!(shell.file_size(), Some(fs::metadata(&path).unwrap().len()));

        let original = fs::read(&path).unwrap();
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Open);
        assert_eq!(shell.roots().unwrap()[0].path, "Photos");
        assert!(shell.turn_off().is_empty());
        assert_eq!(fs::read(path).unwrap(), original);
    }

    #[cfg(windows)]
    #[test]
    fn a_second_shell_reads_without_the_lock_and_can_open_after_the_first_closes() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let mut first = CatalogShell::new(Some(path.clone()));
        let mut second = CatalogShell::new(Some(path));
        first.turn_on();
        first.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        poll_all(&mut first);

        second.turn_on();
        assert_eq!(second.state(), &CatalogState::InUse);
        assert_eq!(second.roots().unwrap(), first.roots().unwrap());
        assert!(first.turn_off().is_empty());
        second.turn_on();
        assert_eq!(second.state(), &CatalogState::Open);
    }

    #[cfg(any(windows, unix))]
    #[test]
    fn a_damaged_catalog_can_be_set_aside_and_replaced() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        fs::write(&path, DAMAGED_BYTES).unwrap();
        let mut shell = CatalogShell::new(Some(path.clone()));
        shell.turn_on();
        assert!(matches!(
            shell.state(),
            CatalogState::Failed(CatalogError::Damaged(_) | CatalogError::NotACatalog)
        ));
        assert!(shell.can_start_new());
        let backup = shell.start_new(RECOVERY_DATE).unwrap();
        assert_eq!(backup, dir.0.join("catalog-damaged-2026-12-06.sqlite"));
        assert_eq!(fs::read(backup).unwrap(), DAMAGED_BYTES);
        assert_eq!(shell.state(), &CatalogState::Open);
        assert!(path.is_file());
        assert!(shell.roots().unwrap().is_empty());
    }

    #[test]
    fn a_newer_catalog_is_neither_opened_nor_replaced() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        let mut shell = CatalogShell::new(Some(path.clone()));
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::Open);
        assert!(shell.turn_off().is_empty());
        assert!(!dir.0.join("catalog.sqlite-wal").exists());
        let mut bytes = fs::read(&path).unwrap();
        let newer = u32::try_from(SCHEMA_VERSION + 1).unwrap();
        bytes[60..64].copy_from_slice(&newer.to_be_bytes());
        fs::write(&path, &bytes).unwrap();

        shell.turn_on();
        assert!(matches!(
            shell.state(),
            CatalogState::Failed(CatalogError::NewerSchema { found, .. })
                if *found == SCHEMA_VERSION + 1
        ));
        assert!(!shell.can_start_new());
        assert_eq!(shell.start_new(RECOVERY_DATE), Err(CatalogError::Closed));
        assert_eq!(fs::read(path).unwrap(), bytes);
    }

    #[test]
    fn enabling_without_a_data_folder_reports_no_folder() {
        let mut shell = CatalogShell::new(None);
        shell.turn_on();
        assert_eq!(shell.state(), &CatalogState::NoFolder);
        assert_eq!(shell.roots(), Err(CatalogError::Closed));
    }

    #[test]
    fn a_queued_root_is_readable_while_open_and_after_switching_off() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        assert!(shell.roots().unwrap().is_empty());
        shell.turn_on();
        shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        poll_all(&mut shell);

        let roots = shell.roots().unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].path, "Photos");
        assert_eq!(roots[0].volume_key, VOLUME);
        assert!(shell.turn_off().is_empty());
        assert_eq!(shell.roots().unwrap(), roots);
        assert_eq!(shell.write(Vec::new()), Err(CatalogError::Closed));
    }

    #[test]
    fn seeing_volumes_reports_the_number_of_a_nonempty_batch() {
        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();

        let drive = Drive::new('F', DriveKind::Fixed, Some("Disk F".into()));
        assert_eq!(shell.see_volumes(std::slice::from_ref(&drive)), None);
        assert!(!shell.has_pending_writes());

        let number = shell
            .see_volumes(&[Drive {
                volume_key: Some(VOLUME.into()),
                ..drive
            }])
            .unwrap();
        assert!(shell.has_pending_writes());
        let mut batches = Vec::new();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while shell.has_pending_writes() {
            let poll = shell.poll_with_reports();
            assert!(poll.errors.is_empty());
            batches.extend(poll.batches);
            assert!(std::time::Instant::now() < deadline);
            thread::sleep(Duration::from_millis(5));
        }
        assert!(matches!(batches.as_slice(), [(reported, Ok(_))] if *reported == number));
    }

    #[test]
    fn seeing_drives_updates_a_known_volume_and_skips_shared_keys() {
        const SHARED: &str = "shared-volume-key";

        let dir = TempDir::new();
        let mut shell = CatalogShell::new(Some(dir.catalog_path()));
        shell.turn_on();
        shell.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        poll_all(&mut shell);

        let drive = |letter, key: &str| Drive {
            volume_key: Some(key.into()),
            ..Drive::new(letter, DriveKind::Fixed, Some(format!("Disk {letter}")))
        };
        let drives = [drive('G', SHARED), drive('H', SHARED), drive('F', VOLUME)];
        shell.see_volumes(&drives);
        poll_all(&mut shell);
        let roots = shell.roots().unwrap();
        assert_eq!(roots.len(), 1);
        assert_eq!(roots[0].last_letter, Some('F'));
        assert_eq!(roots[0].label.as_deref(), Some("Disk F"));
        let main = fs::metadata(dir.catalog_path()).unwrap().len();
        let wal = fs::metadata(dir.0.join("catalog.sqlite-wal"))
            .unwrap()
            .len();
        assert_eq!(shell.file_size(), Some(main + wal));
        assert!(shell.turn_off().is_empty());
        // With the writes checkpointed, an inserted volume key would be in the SQLite file.
        let bytes = fs::read(dir.catalog_path()).unwrap();
        assert!(
            !bytes
                .windows(SHARED.len())
                .any(|window| window == SHARED.as_bytes())
        );

        // An existing volume with a shared key must also be left alone.
        shell.turn_on();
        shell.write(vec![add_root(SHARED, "Other", 'J')]).unwrap();
        poll_all(&mut shell);
        shell.see_volumes(&drives);
        poll_all(&mut shell);
        let shared = shell
            .roots()
            .unwrap()
            .into_iter()
            .find(|root| root.volume_key == SHARED)
            .unwrap();
        assert_eq!(shared.last_letter, Some('J'));
        assert_eq!(shared.label, None);
    }

    #[test]
    fn catalog_errors_have_their_own_sentences_with_one_final_period() {
        for (error, expected) in [
            (
                CatalogError::NewerSchema {
                    found: 2,
                    supported: 1,
                },
                "The catalog was made by a newer version of RawStride. Use that version; this one leaves the catalog untouched.",
            ),
            (
                CatalogError::NotACatalog,
                "The catalog file is not a RawStride catalog and cannot be used.",
            ),
            (
                CatalogError::OlderSchema {
                    found: 1,
                    supported: 2,
                },
                "The catalog was made by an older version of RawStride and is updated when the catalog is turned on.",
            ),
            (
                CatalogError::InUse,
                "The catalog is in use by another RawStride window.",
            ),
        ] {
            let text = catalog_error_text(&error);
            assert_eq!(text, expected);
            assert!(!text.ends_with(".."));
        }
        for (error, prefix, detail) in [
            (
                CatalogError::Damaged("Invalid database.".into()),
                "The catalog file is damaged and cannot be used: ",
                "Invalid database",
            ),
            (
                CatalogError::MigrationFailed {
                    from: 1,
                    to: 2,
                    message: "Disk full.".into(),
                },
                "The catalog could not be updated to this version of RawStride: ",
                "Disk full",
            ),
            (
                CatalogError::Sqlite("Disk I/O error.".into()),
                "The catalog could not be opened: ",
                "SQLite reported an error: Disk I/O error",
            ),
        ] {
            let text = catalog_error_text(&error);
            assert!(text.starts_with(prefix));
            assert!(text.contains(detail));
            assert!(text.ends_with('.') && !text.ends_with(".."));
        }
        assert_eq!(
            catalog_write_error_text(&CatalogError::Sqlite("Disk I/O error.".into())),
            "The catalog could not be updated: SQLite reported an error: Disk I/O error."
        );
        assert_eq!(
            catalog_no_folder_text(),
            "The catalog cannot be used: the program's data folder was not found."
        );
    }

    #[cfg(windows)]
    #[test]
    fn recovery_in_a_second_shell_cannot_set_aside_the_replacement() {
        let dir = TempDir::new();
        let path = dir.catalog_path();
        fs::write(&path, DAMAGED_BYTES).unwrap();
        let mut first = CatalogShell::new(Some(path.clone()));
        let mut second = CatalogShell::new(Some(path));
        first.turn_on();
        second.turn_on();
        assert!(first.can_start_new());
        assert!(second.can_start_new());
        let failed_state = second.state().clone();

        let backup = first.start_new(RECOVERY_DATE).unwrap();
        first.write(vec![add_root(VOLUME, "Photos", 'E')]).unwrap();
        assert!(first.turn_off().is_empty());
        assert!(matches!(
            second.start_new(RECOVERY_DATE),
            Err(CatalogError::SetAside(_))
        ));
        assert_eq!(second.state(), &failed_state);
        assert!(second.can_start_new());
        second.turn_on();
        assert_eq!(second.state(), &CatalogState::Open);
        assert!(!second.can_start_new());
        assert_eq!(second.roots().unwrap()[0].path, "Photos");
        assert_eq!(fs::read(&backup).unwrap(), DAMAGED_BYTES);
        let backups: Vec<_> = fs::read_dir(&dir.0)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                path.file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("catalog-damaged-")
            })
            .collect();
        assert_eq!(backups, vec![backup]);
    }
}
