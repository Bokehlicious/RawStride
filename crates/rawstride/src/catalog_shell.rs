//! Owns the optional catalog and collects replies from its writer for the shell.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, TryRecvError};

use rawstride_catalog::{
    CatalogError, CatalogIdentity, Change, Reader, RootRow, WriteReport, Writer, set_aside,
};

use crate::library::Drive;

#[derive(Debug, Clone, PartialEq)]
pub enum CatalogState {
    Off,
    Open,
    InUse,
    NoFolder,
    Failed(CatalogError),
}

#[derive(Debug)]
pub struct CatalogShell {
    path: Option<PathBuf>,
    reader: Option<Reader>,
    writer: Option<Writer>,
    recovery: Option<CatalogIdentity>,
    pending: Vec<Receiver<Result<WriteReport, CatalogError>>>,
    state: CatalogState,
}

impl CatalogShell {
    pub fn new(path: Option<PathBuf>) -> Self {
        Self {
            path,
            reader: None,
            writer: None,
            recovery: None,
            pending: Vec::new(),
            state: CatalogState::Off,
        }
    }

    pub fn turn_on(&mut self) {
        if self.state == CatalogState::Open {
            return;
        }
        self.recovery = None;
        let Some(path) = &self.path else {
            self.state = CatalogState::NoFolder;
            return;
        };
        let writer = match Writer::start_with_recovery(path) {
            Ok(writer) => writer,
            Err((CatalogError::InUse, _)) => {
                self.state = CatalogState::InUse;
                return;
            }
            Err((error, identity)) => {
                self.recovery = identity;
                self.state = CatalogState::Failed(error);
                return;
            }
        };
        match Reader::open(path) {
            Ok(reader) => {
                self.reader = Some(reader);
                self.writer = Some(writer);
                self.state = CatalogState::Open;
            }
            Err(error) => {
                let _ = writer.close();
                self.state = CatalogState::Failed(error);
            }
        }
    }

    pub fn turn_off(&mut self) -> Vec<CatalogError> {
        drop(self.reader.take());
        let mut errors = Vec::new();
        if let Some(writer) = self.writer.take()
            && let Err(error) = writer.close()
        {
            errors.push(error);
        }
        // After the close, each reply is available or its sender has disconnected.
        errors.extend(
            self.pending
                .drain(..)
                .filter_map(|reply| match reply.try_recv() {
                    Ok(result) => result.err(),
                    Err(_) => Some(CatalogError::Closed),
                }),
        );
        self.recovery = None;
        self.state = CatalogState::Off;
        errors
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

    pub fn file_size(&self) -> Option<u64> {
        let path = self.path()?;
        let main = fs::metadata(path).ok()?.len();
        let mut wal = path.as_os_str().to_os_string();
        wal.push("-wal");
        let wal = fs::metadata(wal).map_or(0, |metadata| metadata.len());
        Some(main.saturating_add(wal))
    }

    pub fn roots(&self) -> Result<Vec<RootRow>, CatalogError> {
        match self.state {
            CatalogState::Open => self.reader.as_ref().ok_or(CatalogError::Closed)?.roots(),
            CatalogState::Off | CatalogState::InUse => match self.path() {
                Some(path) if path.try_exists().unwrap_or(true) => Reader::open(path)?.roots(),
                _ => Ok(Vec::new()),
            },
            CatalogState::NoFolder | CatalogState::Failed(_) => Err(CatalogError::Closed),
        }
    }

    pub fn write(&mut self, changes: Vec<Change>) -> Result<(), CatalogError> {
        let writer = self.writer.as_ref().ok_or(CatalogError::Closed)?;
        self.pending.push(writer.write(changes)?);
        Ok(())
    }

    /// Lets the UI request another frame while there are batches to poll.
    pub fn has_pending_writes(&self) -> bool {
        !self.pending.is_empty()
    }

    pub fn poll(&mut self) -> Vec<CatalogError> {
        let mut errors = Vec::new();
        let mut disconnected = false;
        self.pending.retain(|reply| match reply.try_recv() {
            Ok(result) => {
                errors.extend(result.err());
                false
            }
            Err(TryRecvError::Empty) => true,
            Err(TryRecvError::Disconnected) => {
                disconnected = true;
                false
            }
        });
        if disconnected {
            self.pending.clear();
            drop(self.reader.take());
            drop(self.writer.take());
            self.state = CatalogState::Failed(CatalogError::Closed);
            errors.push(CatalogError::Closed);
        }
        errors
    }

    pub fn see_volumes(&mut self, drives: &[Drive]) {
        if self.state != CatalogState::Open {
            return;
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
        let changes = drives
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
        // If the writer stopped during a batch, that batch's reply is disconnected and poll
        // reports the failure.
        let _ = self.write(changes);
    }
}

#[cfg(test)]
mod tests {
    // Testing a disconnected reply here would require panicking the real writer thread.
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::library::DriveKind;
    use crate::{catalog_error_text, catalog_no_folder_text, catalog_write_error_text};

    const RECOVERY_DATE: &str = "2026-12-06";
    const DAMAGED_BYTES: &[u8] = b"\x00\x9b\x0f\xd3\x42";
    const VOLUME: &str = "photos-volume";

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
        for _ in 0..200 {
            assert!(shell.poll().is_empty());
            if !shell.has_pending_writes() {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
        panic!("The catalog writer did not answer");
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
        bytes[60..64].copy_from_slice(&2_u32.to_be_bytes());
        fs::write(&path, &bytes).unwrap();

        shell.turn_on();
        assert!(matches!(
            shell.state(),
            CatalogState::Failed(CatalogError::NewerSchema { found: 2, .. })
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
