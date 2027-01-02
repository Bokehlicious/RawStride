//! Tests of a sidecar that another program saves while RawStride writes it (ADR 0032 Q-E25, Q-E32,
//! Q-E35, Q-E36).
//!
//! The other program's change is made at a named step, without a second thread or a pause: in
//! [`ImageCheck::release`], which runs once in each attempt after the values are read, or in the
//! hook of [`at`], which only tests have. The writes need ExifTool on PATH (or `PW_EXIFTOOL_PL`)
//! and fail with an explanation without it (docs/TESTING.md §4.5); they use Windows file
//! operations, so they run on Windows only.
//!
//! The steps and the folder are also those of the tests of RawStride's own copy
//! (`sidecar_write/tests.rs`).

use std::cell::{Cell, RefCell};

use super::*;
use crate::test_support::start_fake;

/// A step of the transaction at which a test may act.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The journal has its entry; there is no copy yet.
    Begun,
    /// RawStride's copy is written and flushed, not yet read back.
    Written,
    /// RawStride's copy was read back; ExifTool is next.
    ReadBack,
    /// ExifTool has said what it has to say of RawStride's copy; its bytes are compared once more.
    Checked,
    /// The copy is checked and flushed, the sidecar not yet compared.
    Verified,
    /// The sidecar was the same; the replace is next.
    Compared,
    /// The replace is done, the final check is next.
    Replaced,
}

type Hook = Box<dyn FnMut(Step, &Open)>;

thread_local! {
    static NOTHING: RefCell<Option<Box<dyn FnMut()>>> = const { RefCell::new(None) };
    static HOOK: RefCell<Option<Hook>> = const { RefCell::new(None) };
    static NO_ROOM: Cell<bool> = const { Cell::new(false) };
    #[cfg(not(windows))]
    static BY_HAND: Cell<bool> = const { Cell::new(false) };
    static STOPS: Cell<Option<Step>> = const { Cell::new(None) };
}

/// The disk is full from now on when RawStride's copy is written.
pub(crate) fn no_room() {
    NO_ROOM.set(true);
}

/// What the disk says when RawStride's copy was written.
pub(super) fn disk() -> std::io::Result<()> {
    if NO_ROOM.get() {
        return Err(std::io::ErrorKind::StorageFull.into());
    }
    Ok(())
}

/// ExifTool has stopped from `step` on: its next command fails, as when the process is gone.
pub(crate) fn stop_exiftool(step: Step) {
    STOPS.set(Some(step));
}

/// Called by the transaction: runs this thread's hook, which may itself write (it is not run then).
pub(super) fn at(step: Step, open: &Open, tool: &mut ExifTool) {
    if STOPS.get() == Some(step) {
        *tool = start_fake("exit-after-first");
        tool.execute(&["-ver".to_string()]).unwrap();
    }
    let Some(mut hook) = HOOK.take() else { return };
    hook(step, open);
    HOOK.set(Some(hook));
}

/// Runs `act` at every `step` of this thread's writes from now on, instead of an earlier hook.
fn on(step: Step, mut act: impl FnMut(&Open) + 'static) {
    HOOK.set(Some(Box::new(move |now, open| {
        if now == step {
            act(open);
        }
    })));
}

/// [`on`], with the path of the copy.
pub(crate) fn on_copy(step: Step, act: impl Fn(&Path) + 'static) {
    on(step, move |open| act(&open.copy));
}

/// Runs `act` at every step, with the path of the copy, instead of an earlier hook.
pub(crate) fn on_each(act: impl Fn(Step, &Path) + 'static) {
    HOOK.set(Some(Box::new(move |step, open| act(step, &open.copy))));
}

/// Runs `act` each time that one of this thread's writes has found nothing to change, just before
/// the sidecar is compared.
pub(crate) fn on_nothing(act: impl FnMut() + 'static) {
    NOTHING.set(Some(Box::new(act)));
}

/// Called before that comparison. The act is not run by a write that it makes itself.
pub(super) fn at_nothing() {
    let Some(mut act) = NOTHING.take() else {
        return;
    };
    act();
    NOTHING.set(Some(act));
}

/// Nothing is done at any step from now on.
pub(crate) fn no_hooks() {
    HOOK.set(None);
    NOTHING.set(None);
    NO_ROOM.set(false);
    STOPS.set(None);
}

/// Whether this thread's writes do [`run_by_hand`]: as long as it has a [`Folder`].
#[cfg(not(windows))]
pub(super) fn is_by_hand() -> bool {
    BY_HAND.get()
}

/// The transaction where the Windows file operations are missing: the steps from the journal's entry
/// to the comparison before the replace are the real ones, the checks before them are left out and
/// the replace is a plain move.
#[cfg(not(windows))]
pub(super) fn run_by_hand(
    transaction: &mut Transaction<'_>,
    kind: FileKind,
    checks: &dyn ImageCheck,
) -> Result<WriteReport, Stopped> {
    let (before, image, journal) = (transaction.before, transaction.image, transaction.journal);
    let target = transaction.target.clone();
    let mut run = || {
        checks.release(image);
        let original = if *before == Before::NoSidecar {
            None
        } else {
            let snapshot = transaction.et.snapshot(&target);
            Some(snapshot.map_err(|e| transaction.precheck(e.to_string()))?)
        };
        let copy = fileops::temp_name(&target, "pwtmp");
        let backup = fileops::temp_name(&target, "pwbak");
        let id = journal
            .begin(&Entry {
                original: target.clone(),
                copy: copy.clone(),
                backup: backup.clone(),
                original_existed: original.is_some(),
            })
            .unwrap();
        let open = Open { copy, backup, id };
        at(Step::Begun, &open, transaction.et);
        let written = transaction.write_and_verify(&open, original.as_ref(), kind, checks);
        if let Err(unused) = written {
            return Err(transaction.give_up(open, unused));
        }
        at(Step::Verified, &open, transaction.et);
        if let Now::Differs(meanwhile) = before.compare(image, read_when_unlocked) {
            return Err(Stopped::Failed(SafeWriteError {
                meanwhile: Some(meanwhile),
                ..transaction.abandon(open, Stage::Replace, "it differs".to_string())
            }));
        }
        std::fs::rename(&open.copy, &target).unwrap();
        journal.end(open.id).unwrap();
        Ok(WriteReport::Written {
            target: target.clone(),
        })
    };
    run()
}

/// A test's folder with a RAW, and the folder of its write journal; removed when dropped.
pub(crate) struct Folder {
    pub(crate) dir: PathBuf,
    pub(crate) journal: Journal,
    pub(crate) raw: PathBuf,
    pub(crate) sidecar: PathBuf,
}

impl Folder {
    pub(crate) fn new(name: &str) -> Folder {
        no_hooks();
        #[cfg(not(windows))]
        BY_HAND.set(true);
        let dir = std::env::temp_dir().join(format!(
            "rawstride-metadata-meanwhile-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let raw = dir.join("TN0001.ARW");
        std::fs::write(&raw, b"not really a raw file").unwrap();
        Folder {
            journal: Journal::open(&dir.join("journal")).unwrap(),
            sidecar: dir.join("TN0001.xmp"),
            raw,
            dir,
        }
    }

    /// The entries of the write journal's folder.
    pub(crate) fn journal_entries(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.journal.folder())
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .collect()
    }

    /// The copies and backups in the folder.
    pub(crate) fn left_over(&self) -> Vec<PathBuf> {
        std::fs::read_dir(&self.dir)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| {
                let name = path.file_name().unwrap().to_string_lossy();
                name.contains(".pwtmp-") || name.contains(".pwbak-")
            })
            .collect()
    }

    pub(crate) fn assert_clean(&self, what: &str) {
        assert_eq!(self.left_over(), Vec::<PathBuf>::new(), "{what}");
        assert_eq!(self.journal_entries(), Vec::<PathBuf>::new(), "{what}");
    }

    /// An open transaction of the sidecar, as after a copy was made.
    fn open(&self) -> Open {
        let copy = fileops::temp_name(&self.sidecar, "pwtmp");
        let backup = fileops::temp_name(&self.sidecar, "pwbak");
        std::fs::write(&copy, "the copy").unwrap();
        let id = self
            .journal
            .begin(&Entry {
                original: self.sidecar.clone(),
                copy: copy.clone(),
                backup: backup.clone(),
                original_existed: true,
            })
            .unwrap();
        Open { copy, backup, id }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        no_hooks();
        #[cfg(not(windows))]
        BY_HAND.set(false);
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn before(sidecar: &Path, bytes: &str) -> Before {
    Before::Sidecar {
        stored: sidecar.to_path_buf(),
        bytes: bytes.as_bytes().to_vec(),
    }
}

/// [`Transaction::abandon`] of `open`, whose sidecar was `was`.
fn abandon(folder: &Folder, open: Open, was: &str) -> SafeWriteError {
    Transaction {
        et: &mut start_fake("normal"),
        image: &folder.raw,
        before: &before(&folder.sidecar, was),
        target: folder.sidecar.clone(),
        plan: &WritePlan::new(true),
        writer: Writer::ExifTool,
        journal: &folder.journal,
    }
    .abandon(open, Stage::Replace, "the reason".to_string())
}

#[test]
fn the_two_kinds_say_what_happened_in_the_owners_words() {
    let error = |meanwhile| SafeWriteError {
        meanwhile: Some(meanwhile),
        ..SafeWriteError::precheck(PathBuf::from("a.xmp"), "the reason".to_string())
    };
    for (meanwhile, text, kind) in [
        (
            Meanwhile::Changed,
            "another program was saving the file at the same time; nothing was saved",
            crate::WriteError::ChangedMeanwhile,
        ),
        (
            Meanwhile::Removed,
            "another program removed the file while it was being saved; nothing was saved",
            crate::WriteError::RemovedMeanwhile,
        ),
    ] {
        assert_eq!(error(meanwhile).to_string(), text);
        // Whatever else the failure holds.
        let mut failure = error(meanwhile);
        failure.locked = true;
        failure.stage = Stage::Replace;
        let told = crate::WriteError::from(crate::edit::EditError::Write(failure));
        assert_eq!(told, kind);
        assert_eq!(told.to_string(), text);
    }
}

/// How much room the write needs: ExifTool's arguments, or the whole of RawStride's copy.
#[test]
fn the_room_is_counted_from_what_is_written() {
    let folder = Folder::new("counted");
    let mut plan = WritePlan::new(true);
    plan.options = vec!["12".to_string()];
    plan.args = vec!["345".to_string(), "6".to_string()];
    let finished = crate::sidecar_write::tests::finished(vec![b'x'; 1000]);
    for (writer, bytes) in [(Writer::ExifTool, 6), (Writer::RawStride(&finished), 1000)] {
        let transaction = Transaction {
            et: &mut start_fake("normal"),
            image: &folder.raw,
            before: &Before::NoSidecar,
            target: folder.sidecar.clone(),
            plan: &plan,
            writer,
            journal: &folder.journal,
        };
        assert_eq!(transaction.bytes_to_write(), bytes);
    }
}

/// A copy that ExifTool does not read is refused only when ExifTool is there to say so and the disk
/// gave no error; a copy that ExifTool made is never refused.
#[test]
fn an_unread_copy_is_refused_only_by_a_running_exiftool() {
    let folder = Folder::new("unread-copy");
    let plan = WritePlan::new(true);
    let finished = crate::sidecar_write::tests::finished(Vec::new());
    let said = || crate::Error::ExifTool("no".to_string());
    let disk = || crate::Error::Io(std::io::ErrorKind::PermissionDenied.into());
    for (writer, stops, error, is_refused) in [
        (Writer::RawStride(&finished), false, said(), true),
        (Writer::RawStride(&finished), false, disk(), false),
        (Writer::RawStride(&finished), true, said(), false),
        (Writer::ExifTool, false, said(), false),
    ] {
        let mut tool = start_fake("exit-after-first");
        tool.execute(&["-ver".to_string()]).unwrap();
        if stops {
            tool.execute(&["-ver".to_string()]).unwrap_err();
        }
        let transaction = Transaction {
            et: &mut tool,
            image: &folder.raw,
            before: &Before::NoSidecar,
            target: folder.sidecar.clone(),
            plan: &plan,
            writer,
            journal: &folder.journal,
        };
        let unused = transaction.unread(error);
        assert_eq!(matches!(unused.kind, UnusedKind::Refused), is_refused);
    }
}

#[test]
fn a_sidecar_is_the_same_only_with_the_same_bytes() {
    let folder = Folder::new("compare");
    let none = Before::take(&folder.raw).unwrap().unwrap();
    assert_eq!(none, Before::NoSidecar);
    assert_eq!(none.meanwhile(&folder.raw), None);

    std::fs::write(&folder.sidecar, "one").unwrap();
    assert_eq!(none.meanwhile(&folder.raw), Some(Meanwhile::Changed));
    let one = Before::take(&folder.raw).unwrap().unwrap();
    assert_eq!(one, before(&folder.sidecar, "one"));
    assert_eq!(one.meanwhile(&folder.raw), None);

    // As long, and with the same time.
    let time = std::fs::metadata(&folder.sidecar)
        .unwrap()
        .modified()
        .unwrap();
    std::fs::write(&folder.sidecar, "two").unwrap();
    fileops::set_modified(&folder.sidecar, time).unwrap();
    assert_eq!(one.meanwhile(&folder.raw), Some(Meanwhile::Changed));

    // One that cannot be read is never the same.
    let unreadable = |_: &Path| Err(fileops::Refusal::Locked);
    assert!(matches!(
        one.compare(&folder.raw, unreadable),
        Now::Unread(reason) if reason == "the file is open in another program"
    ));
    std::fs::remove_file(&folder.sidecar).unwrap();
    assert_eq!(one.meanwhile(&folder.raw), Some(Meanwhile::Removed));

    // Another case of the name alone is the same file, under its new name.
    let upper = folder.dir.join("TN0001.XMP");
    std::fs::write(&upper, "one").unwrap();
    assert!(matches!(
        one.compare(&folder.raw, read_now),
        Now::Same(Some(stored)) if stored == upper
    ));
}

/// A write with nothing to change compares the sidecar too, and its failure is as one just before a
/// replace.
#[test]
fn nothing_to_change_is_compared_as_before_a_replace() {
    let folder = Folder::new("compare-nothing");
    let check = |before: &Before| before.check_same(&folder.raw);
    let differs = |before: &Before| {
        let error = check(before).unwrap_err();
        assert_eq!(error.stage, Stage::Replace);
        assert_eq!(error.original, OriginalState::Intact);
        assert_eq!(error.file, folder.sidecar);
        assert!(!error.left_over && !error.locked);
        (error.meanwhile, error.may_start_over())
    };
    let none = Before::NoSidecar;
    assert_eq!(check(&none), Ok(()));
    std::fs::write(&folder.sidecar, "one").unwrap();
    assert_eq!(differs(&none), (Some(Meanwhile::Changed), true));
    let one = before(&folder.sidecar, "one");
    assert_eq!(check(&one), Ok(()));
    std::fs::write(&folder.sidecar, "two").unwrap();
    assert_eq!(differs(&one), (Some(Meanwhile::Changed), true));
    std::fs::remove_file(&folder.sidecar).unwrap();
    assert_eq!(differs(&one), (Some(Meanwhile::Removed), false));
}

#[test]
fn an_image_that_holds_its_own_metadata_is_not_compared() {
    let folder = Folder::new("embedded");
    let jpeg = folder.dir.join("TN0001.jpg");
    std::fs::write(&jpeg, "one").unwrap();
    // The sidecar of a RAW with the same name is not the JPEG's either.
    std::fs::write(&folder.sidecar, "one").unwrap();
    let before = Before::take(&jpeg).unwrap().unwrap();
    assert_eq!(before, Before::Embedded);
    std::fs::write(&jpeg, "two").unwrap();
    std::fs::write(&folder.sidecar, "two").unwrap();
    assert_eq!(before.meanwhile(&jpeg), None);
    assert!(!before.is_not(&jpeg));
}

#[test]
fn a_replaced_file_that_differs_or_cannot_be_read_is_another_one() {
    let folder = Folder::new("replaced-file");
    let backup = folder.dir.join("backup");
    let one = before(&folder.sidecar, "one");
    assert!(!one.is_not(&backup), "not there");
    std::fs::write(&backup, "one").unwrap();
    assert!(!one.is_not(&backup));
    std::fs::write(&backup, "two").unwrap();
    assert!(one.is_not(&backup));
    std::fs::remove_file(&backup).unwrap();
    // A folder cannot be read as a file.
    std::fs::create_dir(&backup).unwrap();
    assert!(one.is_not(&backup));
}

#[test]
fn a_failed_replace_deletes_a_backup_only_when_the_sidecar_has_its_bytes() {
    let folder = Folder::new("abandon");
    std::fs::write(&folder.sidecar, "one").unwrap();
    let open = folder.open();
    std::fs::write(&open.backup, "one").unwrap();
    let error = abandon(&folder, open, "one");
    assert_eq!(error.original, OriginalState::Intact);
    assert!(!error.left_over);
    folder.assert_clean("the same bytes");

    // Another program made a sidecar where the replace had taken the old one away.
    std::fs::write(&folder.sidecar, "two").unwrap();
    let open = folder.open();
    let (copy, backup) = (open.copy.clone(), open.backup.clone());
    std::fs::write(&backup, "one").unwrap();
    let error = abandon(&folder, open, "one");
    assert_eq!(error.original, OriginalState::AtBackup(backup.clone()));
    assert_eq!(std::fs::read(&backup).unwrap(), b"one");
    assert_eq!(std::fs::read(&folder.sidecar).unwrap(), b"two");
    assert!(!copy.exists());
    // Its entry stays, so the next start names both files.
    assert_eq!(folder.journal_entries().len(), 1);
    assert!(matches!(
        &folder.journal.recover().unwrap()[..],
        [crate::journal::Recovered::BackupKept { entry, .. }] if entry.backup == backup
    ));
    assert_eq!(std::fs::read(&backup).unwrap(), b"one");
    assert_eq!(std::fs::read(&folder.sidecar).unwrap(), b"two");

    // Neither is a backup deleted when there is no sidecar to compare it with.
    std::fs::remove_file(&backup).unwrap();
    std::fs::remove_file(&folder.sidecar).unwrap();
    let open = folder.open();
    let backup = open.backup.clone();
    std::fs::write(&backup, "one").unwrap();
    let error = abandon(&folder, open, "one");
    assert_eq!(error.original, OriginalState::AtBackup(backup.clone()));
    assert_eq!(std::fs::read(&backup).unwrap(), b"one");
}

/// Replaces the one entry of `folder`'s journal with a folder of its name, which cannot be removed
/// as a file.
pub(crate) fn block_entry(entries: &[PathBuf]) {
    let [entry] = entries else {
        panic!("one entry: {entries:?}")
    };
    std::fs::remove_file(entry).unwrap();
    std::fs::create_dir(entry).unwrap();
}

#[test]
fn an_attempt_whose_entry_is_left_does_not_start_over() {
    let folder = Folder::new("left-over");
    std::fs::write(&folder.sidecar, "one").unwrap();
    let open = folder.open();
    block_entry(&folder.journal_entries());
    let error = abandon(&folder, open, "one");
    assert!(error.left_over);
    let changed = SafeWriteError {
        meanwhile: Some(Meanwhile::Changed),
        ..error
    };
    assert!(!changed.may_start_over());
    assert!(
        SafeWriteError {
            left_over: false,
            ..changed
        }
        .may_start_over()
    );
}

/// Values that could not be read because another program was saving the sidecar are read again; a
/// sidecar that is as it was gives the failure itself.
#[test]
fn values_that_cannot_be_read_are_compared_too() {
    use crate::edit::EditError;
    let mut tool = start_fake("normal");
    let folder = Folder::new("unread");
    let unread = || EditError::Read(crate::Error::ExifTool("half a file".to_string()));

    for (name, was, last) in [("changed", Some("one"), "two"), ("made", None, "two")] {
        let _ = std::fs::remove_file(&folder.sidecar);
        if let Some(was) = was {
            std::fs::write(&folder.sidecar, was).unwrap();
        }
        let mut attempts = 0;
        let result = tool.start_over_once(&folder.raw, |_, now| {
            attempts += 1;
            if attempts == 1 {
                std::fs::write(&folder.sidecar, last).unwrap();
                return Err(unread());
            }
            assert_eq!(*now, before(&folder.sidecar, last), "{name}");
            Ok("read")
        });
        assert_eq!((result.unwrap(), attempts), ("read", 2), "{name}");
    }

    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), EditError> {
        attempts += 1;
        std::fs::write(&folder.sidecar, format!("attempt {attempts}")).unwrap();
        Err(unread())
    });
    assert_eq!(attempts, 2);
    assert_eq!(meanwhile_of(&result), Some(Meanwhile::Changed));

    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), EditError> {
        attempts += 1;
        Err(unread())
    });
    assert_eq!(attempts, 1);
    assert!(matches!(result, Err(EditError::Read(_))), "{result:?}");

    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), EditError> {
        attempts += 1;
        std::fs::remove_file(&folder.sidecar).unwrap();
        Err(unread())
    });
    assert_eq!(attempts, 1);
    assert_eq!(meanwhile_of(&result), Some(Meanwhile::Removed));
}

/// The note of a new start, taken as the worker takes it.
fn taken_note(tool: &mut dyn crate::MetadataBackend) -> bool {
    tool.take_started_over()
}

/// A new start is noted, whatever comes of the second attempt; the note is taken once, and one that
/// nobody took is not the next write's.
#[test]
fn a_new_start_is_noted_until_it_is_taken_or_the_next_write() {
    use crate::edit::EditError;
    let mut tool = start_fake("normal");
    let folder = Folder::new("noted");
    let changed = || {
        EditError::Write(SafeWriteError {
            meanwhile: Some(Meanwhile::Changed),
            ..SafeWriteError::precheck(folder.sidecar.clone(), "changed".to_string())
        })
    };
    let failed = || {
        EditError::Write(SafeWriteError::precheck(
            folder.sidecar.clone(),
            "no".into(),
        ))
    };
    assert!(!taken_note(&mut tool));
    for succeeds in [true, false] {
        for taken in [true, false] {
            std::fs::write(&folder.sidecar, "one").unwrap();
            let mut attempts = 0;
            let result = tool.start_over_once(&folder.raw, |_, _| {
                attempts += 1;
                match (attempts, succeeds) {
                    (1, _) => Err(changed()),
                    (_, true) => Ok(()),
                    (_, false) => Err(failed()),
                }
            });
            assert_eq!((attempts, result.is_ok()), (2, succeeds));
            if taken {
                assert!(taken_note(&mut tool));
                assert!(!taken_note(&mut tool), "taken once");
            }
            let result = tool.start_over_once(&folder.raw, |_, _| Ok(()));
            assert!(result.is_ok());
            assert!(!taken_note(&mut tool), "the next write");
        }
    }
    // The sidecar is gone when the write starts over, and a failure that is not one of these.
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), _> {
        std::fs::remove_file(&folder.sidecar).unwrap();
        Err(changed())
    });
    assert!(result.is_err());
    assert!(taken_note(&mut tool));
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), _> { Err(failed()) });
    assert!(result.is_err());
    assert!(!taken_note(&mut tool));
}

/// Changed at the comparison and gone when the write starts over: no sidecar is made.
#[test]
fn a_sidecar_removed_before_the_second_attempt_is_not_made_again() {
    let mut tool = start_fake("normal");
    let folder = Folder::new("gone");
    std::fs::write(&folder.sidecar, "one").unwrap();
    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), _> {
        attempts += 1;
        std::fs::remove_file(&folder.sidecar).unwrap();
        Err(crate::edit::EditError::Write(SafeWriteError {
            meanwhile: Some(Meanwhile::Changed),
            ..SafeWriteError::precheck(folder.sidecar.clone(), "changed".to_string())
        }))
    });
    assert_eq!(attempts, 1);
    assert_eq!(meanwhile_of(&result), Some(Meanwhile::Removed));
}

/// A removed sidecar is refused at once, also when it is there again (Q-E35).
#[test]
fn a_removed_sidecar_that_is_back_does_not_start_the_write_over() {
    let mut tool = start_fake("normal");
    let folder = Folder::new("back");
    std::fs::write(&folder.sidecar, "one").unwrap();
    let mut attempts = 0;
    let result = tool.start_over_once(&folder.raw, |_, _| -> Result<(), _> {
        attempts += 1;
        Err(crate::edit::EditError::Write(SafeWriteError {
            meanwhile: Some(Meanwhile::Removed),
            ..SafeWriteError::precheck(folder.sidecar.clone(), "removed".to_string())
        }))
    });
    assert_eq!(attempts, 1);
    assert_eq!(meanwhile_of(&result), Some(Meanwhile::Removed));
}

fn meanwhile_of<T>(result: &Result<T, crate::edit::EditError>) -> Option<Meanwhile> {
    match result {
        Err(crate::edit::EditError::Write(error)) => error.meanwhile,
        _ => None,
    }
}

/// The five writes themselves, with ExifTool.
#[cfg(windows)]
mod writes {
    use super::*;
    use crate::capture_time::{CaptureTimeChange, CaptureTimeReport};
    use crate::edit::{Edit, EditError, EditOptions, PositionEdit};
    use crate::sidecar_build::tests::exiftool;
    use crate::template_file::TemplateFile;
    use crate::value::Value;
    use crate::{ImageTime, ImageZone, RatingChange, WriteError};

    /// The RAW's own capture time.
    const TIME: ImageTime = ImageTime {
        year: 2026,
        month: 5,
        day: 1,
        hour: 10,
        minute: 0,
        second: 0,
        nanosecond: 0,
        zone: ImageZone::Missing,
    };

    /// A JPEG as short as ExifTool takes: its start, a comment, one empty scan and its end.
    const SMALL: &[u8] = b"\xff\xd8\xff\xfe\x00\x04ab\xff\xda\x00\x02\x00\xff\xd9";

    /// The other program: acts in `release`, with the number of the attempt.
    struct Other<F> {
        attempts: Cell<usize>,
        act: F,
    }

    impl<F: Fn(usize)> Other<F> {
        fn new(act: F) -> Self {
            Other {
                attempts: Cell::new(0),
                act,
            }
        }
    }

    impl<F: Fn(usize)> ImageCheck for Other<F> {
        fn release(&self, _image: &Path) {
            self.attempts.set(self.attempts.get() + 1);
            (self.act)(self.attempts.get());
        }

        fn release_for_move(&self, _image: &Path) {}

        fn check_copy(&self, _: &Path, _: &Path, _: FileKind) -> Result<(), String> {
            Ok(())
        }
    }

    /// One of the writes; `Ok` holds the kept file.
    type Write =
        fn(&mut ExifTool, &Path, &dyn ImageCheck, &Journal) -> Result<Option<PathBuf>, EditError>;

    /// The writes by name, each with what it leaves in the sidecar.
    const WRITES: [(&str, Write, &str); 6] = [
        ("rating", rating, "<xmp:Rating>4</xmp:Rating>"),
        ("edits", edits, "Our City"),
        ("matched", matched, "exif:GPSLatitude"),
        ("template", template, "Our Credit"),
        (
            "orientation",
            orientation,
            "<tiff:Orientation>6</tiff:Orientation>",
        ),
        ("capture time", capture_time, "2026-05-01T11:00:00"),
    ];

    fn rating(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        let change = RatingChange::of_stars(Some(4));
        tool.write_rating_safely(raw, &change, &EditOptions::default(), checks, journal)
            .map(|report| kept(&report))
    }

    fn edits(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        let edits = [Edit::Set {
            property: "photoshop:City".to_string(),
            field: None,
            value: Value::Text("Our City".to_string()),
        }];
        tool.write_edits_safely(raw, &edits, &EditOptions::default(), checks, journal)
            .map(|report| kept(&report.report))
    }

    fn matched(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        let edits = [Edit::MatchedPosition {
            position: PositionEdit {
                latitude: "59.5".to_string(),
                longitude: "-18.25".to_string(),
                altitude: None,
            },
            capture_time: TIME,
            keep_existing: false,
        }];
        tool.write_edits_safely(raw, &edits, &EditOptions::default(), checks, journal)
            .map(|report| kept(&report.report))
    }

    fn template(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        let template = TemplateFile::new(
            vec![(
                "photoshop:Credit".to_string(),
                Value::Text("Our Credit".to_string()),
            )],
            Vec::new(),
        );
        tool.apply_template_file_safely(raw, &template, &EditOptions::default(), checks, journal)
            .map(|report| kept(&report.report))
    }

    fn orientation(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        tool.write_orientation_safely(raw, 6, &EditOptions::default(), checks, journal)
            .map(|report| kept(&report))
    }

    fn capture_time(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<Option<PathBuf>, EditError> {
        let report = shift(tool, raw, checks, journal)?;
        assert!(
            matches!(
                report,
                CaptureTimeReport::Written { .. } | CaptureTimeReport::WrittenAndKept { .. }
            ),
            "{report:?}"
        );
        Ok(report.kept().map(Path::to_path_buf))
    }

    /// The capture time an hour later.
    fn shift(
        tool: &mut ExifTool,
        raw: &Path,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<CaptureTimeReport, EditError> {
        let change = CaptureTimeChange {
            expected: "2026:05:01 10:00:00".to_string(),
            shift_seconds: 3600,
            zone_minutes: None,
        };
        tool.write_capture_time_safely(raw, &change, &EditOptions::default(), checks, journal)
    }

    fn kept(report: &WriteReport) -> Option<PathBuf> {
        assert!(!matches!(report, WriteReport::Unchanged));
        report.kept().map(Path::to_path_buf)
    }

    /// A folder whose RAW has [`TIME`] as its capture time.
    fn folder(tool: &mut ExifTool, name: &str) -> Folder {
        let folder = Folder::new(name);
        // A JPEG's bytes under the RAW's name.
        let jpeg = folder.dir.join("made.jpg");
        std::fs::write(&jpeg, SMALL).unwrap();
        let answer = tool
            .execute(&[
                "-ExifIFD:DateTimeOriginal=2026:05:01 10:00:00".to_string(),
                "-overwrite_original".to_string(),
                jpeg.to_string_lossy().into_owned(),
            ])
            .unwrap();
        assert!(answer.contains("1 image files updated"), "{answer}");
        std::fs::remove_file(&folder.raw).unwrap();
        std::fs::rename(&jpeg, &folder.raw).unwrap();
        folder
    }

    /// A sidecar with `properties` in its one description.
    fn sidecar(properties: &str) -> String {
        format!(
            "<?xpacket begin='' id='W5M0MpCehiHzreSzNTczkc9d'?>\n\
             <x:xmpmeta xmlns:x='adobe:ns:meta/'>\n\
             <rdf:RDF xmlns:rdf='http://www.w3.org/1999/02/22-rdf-syntax-ns#'>\n\
             <rdf:Description rdf:about='' xmlns:exif='http://ns.adobe.com/exif/1.0/' \
             xmlns:photoshop='http://ns.adobe.com/photoshop/1.0/'>\n\
             {properties}</rdf:Description>\n</rdf:RDF>\n</x:xmpmeta>\n<?xpacket end='w'?>"
        )
    }

    fn headline(text: &str) -> String {
        sidecar(&format!(
            "<photoshop:Headline>{text}</photoshop:Headline>\n"
        ))
    }

    /// What a write starts from: no sidecar, one without metadata and one with other metadata.
    fn starts() -> [Option<String>; 3] {
        [None, Some(sidecar("")), Some(headline("Before"))]
    }

    fn put(folder: &Folder, start: Option<&str>) {
        let _ = std::fs::remove_file(&folder.sidecar);
        if let Some(text) = start {
            std::fs::write(&folder.sidecar, text).unwrap();
        }
    }

    fn text(folder: &Folder) -> String {
        std::fs::read_to_string(&folder.sidecar).unwrap()
    }

    #[test]
    fn a_change_or_a_new_sidecar_starts_every_write_over_once() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "once");
        for (name, write, ours) in WRITES {
            for start in starts() {
                let what = format!("{name} from {start:?}");
                put(&folder, start.as_deref());
                let other = Other::new(|attempt| {
                    if attempt == 1 {
                        std::fs::write(&folder.sidecar, headline("Theirs")).unwrap();
                    } else {
                        // Nothing of the first attempt is left when the second one begins.
                        folder.assert_clean("the second attempt");
                    }
                });
                let kept = write(&mut tool, &folder.raw, &other, &folder.journal);
                assert_eq!(kept.expect(&what), None, "{what}");
                assert_eq!(other.attempts.get(), 2, "{what}");
                let now = text(&folder);
                assert!(now.contains("Theirs"), "{what}: {now}");
                assert!(now.contains(ours), "{what}: {now}");
                folder.assert_clean(&what);
            }
        }
    }

    /// Each write notes that it started over, whatever came of it then, and an ordinary one that it
    /// did not (T710).
    #[test]
    fn every_write_notes_its_new_start() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "note");
        for (name, write, _) in WRITES {
            // The last attempt the other program saves in: none, the first, the second.
            for (last, started_over, succeeds) in
                [(0, false, true), (1, true, true), (2, true, false)]
            {
                let what = format!("{name}, {last}");
                put(&folder, Some(&headline("Before")));
                let other = Other::new(|attempt| {
                    if attempt <= last {
                        let text = headline(&format!("Theirs {attempt}"));
                        std::fs::write(&folder.sidecar, text).unwrap();
                    }
                });
                let result = write(&mut tool, &folder.raw, &other, &folder.journal);
                assert_eq!(result.is_ok(), succeeds, "{what}");
                assert_eq!(taken_note(&mut tool), started_over, "{what}");
            }
        }

        // Started over and then nothing to change: the other program has set the same stars.
        put(&folder, Some(&headline("Before")));
        let other = Other::new(|_| {
            let stars =
                sidecar("<xmp:Rating xmlns:xmp='http://ns.adobe.com/xap/1.0/'>4</xmp:Rating>\n");
            std::fs::write(&folder.sidecar, stars).unwrap();
        });
        let change = RatingChange::of_stars(Some(4));
        let options = EditOptions::default();
        let report = tool
            .write_rating_safely(&folder.raw, &change, &options, &other, &folder.journal)
            .unwrap();
        assert_eq!(report, WriteReport::Unchanged);
        assert!(taken_note(&mut tool));
    }

    #[test]
    fn a_second_change_is_refused_and_the_sidecar_is_the_other_programs() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "twice");
        for (name, write, _) in WRITES {
            for start in starts() {
                let what = format!("{name} from {start:?}");
                put(&folder, start.as_deref());
                let other = Other::new(|attempt| {
                    std::fs::write(&folder.sidecar, headline(&format!("Theirs {attempt}")))
                        .unwrap();
                });
                let result = write(&mut tool, &folder.raw, &other, &folder.journal);
                assert_eq!(meanwhile_of(&result), Some(Meanwhile::Changed), "{what}");
                assert_eq!(
                    WriteError::from(result.unwrap_err()),
                    WriteError::ChangedMeanwhile
                );
                assert_eq!(other.attempts.get(), 2, "{what}");
                assert_eq!(text(&folder), headline("Theirs 2"), "{what}");
                folder.assert_clean(&what);
            }
        }
    }

    #[test]
    fn a_removed_sidecar_is_refused_at_once_and_not_made_again() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "removed");
        for (name, write, _) in WRITES {
            for start in [sidecar(""), headline("Before")] {
                // Removed in the first attempt, in the second one, or where a failure shows it.
                for (removed_in, step) in [
                    (1, None),
                    (2, None),
                    (1, Some(Step::Verified)),
                    (1, Some(Step::Compared)),
                ] {
                    let what = format!("{name} from {start}, {removed_in} {step:?}");
                    put(&folder, Some(&start));
                    HOOK.set(None);
                    if let Some(step) = step {
                        let sidecar = folder.sidecar.clone();
                        on(step, move |_| std::fs::remove_file(&sidecar).unwrap());
                    }
                    let other = Other::new(|attempt| {
                        if step.is_some() {
                        } else if attempt == removed_in {
                            std::fs::remove_file(&folder.sidecar).unwrap();
                        } else {
                            std::fs::write(&folder.sidecar, headline("Theirs")).unwrap();
                        }
                    });
                    let result = write(&mut tool, &folder.raw, &other, &folder.journal);
                    assert_eq!(meanwhile_of(&result), Some(Meanwhile::Removed), "{what}");
                    assert_eq!(other.attempts.get(), removed_in, "{what}");
                    assert!(!folder.sidecar.exists(), "{what}");
                    folder.assert_clean(&what);
                }
            }
        }
    }

    /// The bytes are compared, not the size and the time.
    #[test]
    fn a_change_of_the_same_size_and_time_is_a_change() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "same-size");
        put(&folder, Some(&headline("Before")));
        let time = std::fs::metadata(&folder.sidecar)
            .unwrap()
            .modified()
            .unwrap();
        let other = Other::new(|attempt| {
            if attempt == 1 {
                std::fs::write(&folder.sidecar, headline("Theirs")).unwrap();
                fileops::set_modified(&folder.sidecar, time).unwrap();
            }
        });
        rating(&mut tool, &folder.raw, &other, &folder.journal).unwrap();
        assert_eq!(other.attempts.get(), 2);
        assert!(text(&folder).contains("Theirs"));
    }

    /// `.XMP` is found, and a name whose case alone changes meanwhile is the same file; the write
    /// goes to it under its name as stored.
    #[test]
    fn the_case_of_the_sidecars_name_is_no_difference() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "case");
        let upper = folder.dir.join("TN0001.XMP");
        std::fs::write(&upper, headline("Before")).unwrap();
        for (from, to, stars) in [(&upper, &folder.sidecar, 4), (&folder.sidecar, &upper, 2)] {
            let (old, new) = (from.clone(), to.clone());
            on(Step::Verified, move |_| {
                std::fs::rename(&old, &new).unwrap()
            });
            let other = Other::new(|_| {});
            let change = RatingChange::of_stars(Some(stars));
            let report = tool
                .write_rating_safely(
                    &folder.raw,
                    &change,
                    &EditOptions::default(),
                    &other,
                    &folder.journal,
                )
                .unwrap();
            assert_eq!(report, WriteReport::Written { target: to.clone() });
            assert_eq!(other.attempts.get(), 1);
            assert_eq!(
                crate::read::plain_sidecar(&folder.raw).unwrap().as_ref(),
                Some(to)
            );
            folder.assert_clean("another case");
        }

        // Written under upper case, and changed there.
        HOOK.set(None);
        let other = Other::new(|attempt| {
            if attempt == 1 {
                std::fs::write(&upper, headline("Theirs")).unwrap();
            }
        });
        rating(&mut tool, &folder.raw, &other, &folder.journal).unwrap();
        let now = std::fs::read_to_string(&upper).unwrap();
        assert!(now.contains("Theirs") && now.contains("<xmp:Rating>4</xmp:Rating>"));
        folder.assert_clean("upper case");
    }

    /// Two of RawStride's own processes on one sidecar, also through two RAW files that share it:
    /// both changes are in the file.
    #[test]
    fn two_writes_of_one_sidecar_keep_both_changes() {
        let mut tool = exiftool();
        let second = RefCell::new(exiftool());
        let folder = folder(&mut tool, "shared");
        let journal = Journal::open(&folder.dir.join("second journal")).unwrap();
        let sibling = folder.dir.join("TN0001.CR2");
        std::fs::copy(&folder.raw, &sibling).unwrap();
        for other_raw in [&folder.raw, &sibling] {
            put(&folder, Some(&headline("Before")));
            let other = Other::new(|attempt| {
                if attempt == 1 {
                    let mut second = second.borrow_mut();
                    edits(&mut second, other_raw, &NoImageCheck, &journal).unwrap();
                }
            });
            rating(&mut tool, &folder.raw, &other, &folder.journal).unwrap();
            let now = text(&folder);
            for part in ["Before", "Our City", "<xmp:Rating>4</xmp:Rating>"] {
                assert!(now.contains(part), "{part}: {now}");
            }
            folder.assert_clean("two writes");
        }
    }

    /// The second attempt's own checks refuse as they do today.
    #[test]
    fn a_new_capture_time_refuses_the_second_attempt() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "refused");
        let theirs =
            sidecar("<exif:DateTimeOriginal>2026-05-02T12:00:00</exif:DateTimeOriginal>\n");
        for start in starts() {
            put(&folder, start.as_deref());
            let other = Other::new(|_| std::fs::write(&folder.sidecar, &theirs).unwrap());
            let report = shift(&mut tool, &folder.raw, &other, &folder.journal).unwrap();
            assert!(
                matches!(&report, CaptureTimeReport::Changed { found } if found.contains("2026:05:02")),
                "{report:?}"
            );
            assert_eq!(text(&folder), theirs);
            folder.assert_clean("capture time");

            put(&folder, start.as_deref());
            let result = matched(&mut tool, &folder.raw, &other, &folder.journal);
            assert!(
                matches!(result, Err(EditError::CaptureTimeChanged)),
                "{result:?}"
            );
            assert_eq!(text(&folder), theirs);
            folder.assert_clean("matched");
        }
    }

    /// A sidecar that appears after the comparison stops the move of a new one; that is a change
    /// too, once and twice.
    #[test]
    fn a_sidecar_made_between_the_comparison_and_the_move_starts_the_write_over() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "move");
        for (name, write, ours) in WRITES {
            put(&folder, None);
            let sidecar = folder.sidecar.clone();
            on(Step::Compared, move |_| {
                if !sidecar.exists() {
                    std::fs::write(&sidecar, headline("Theirs")).unwrap();
                }
            });
            let other = Other::new(|_| {});
            let kept = write(&mut tool, &folder.raw, &other, &folder.journal);
            assert_eq!(kept.expect(name), None, "{name}");
            assert_eq!(other.attempts.get(), 2, "{name}");
            let now = text(&folder);
            assert!(
                now.contains("Theirs") && now.contains(ours),
                "{name}: {now}"
            );
            folder.assert_clean(name);

            // The first time in the attempt, the second time at the move.
            put(&folder, Some(&headline("Before")));
            let sidecar = folder.sidecar.clone();
            on(Step::Verified, move |_| {
                let next = headline(&format!("{:?}", std::fs::read(&sidecar).unwrap().len()));
                std::fs::write(&sidecar, next).unwrap();
            });
            let result = write(&mut tool, &folder.raw, &NoImageCheck, &folder.journal);
            assert_eq!(meanwhile_of(&result), Some(Meanwhile::Changed), "{name}");
            folder.assert_clean(name);
        }
    }

    /// A failure of another step is a difference when the sidecar differs, else it is itself.
    #[test]
    fn another_failure_counts_as_a_change_only_with_one() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "failure");
        let mut plan = WritePlan::new(true);
        plan.args.push("-XMP-photoshop:NoSuchTag=1".to_string());
        for start in starts() {
            put(&folder, start.as_deref());
            let error = tool
                .write_safely(&folder.raw, &plan, &NoImageCheck, &folder.journal)
                .unwrap_err();
            assert_eq!((error.stage, error.meanwhile), (Stage::WriteCopy, None));
            folder.assert_clean("no difference");

            let other =
                Other::new(|_| std::fs::write(&folder.sidecar, headline("Theirs")).unwrap());
            let error = tool
                .write_safely(&folder.raw, &plan, &other, &folder.journal)
                .unwrap_err();
            assert_eq!(error.stage, Stage::WriteCopy);
            assert_eq!(error.meanwhile, Some(Meanwhile::Changed));
            // The plan is the caller's, so it cannot be made again here.
            assert_eq!(other.attempts.get(), 1);
            assert_eq!(text(&folder), headline("Theirs"));
            folder.assert_clean("a difference");
        }

        // The replace itself: the copy is gone, and in the second round the sidecar is new too.
        for changed in [false, true] {
            put(&folder, Some(&headline("Before")));
            let sidecar = folder.sidecar.clone();
            let mut first = true;
            on(Step::Compared, move |open| {
                if std::mem::take(&mut first) {
                    std::fs::remove_file(&open.copy).unwrap();
                    if changed {
                        std::fs::write(&sidecar, headline("Theirs")).unwrap();
                    }
                }
            });
            let other = Other::new(|_| {});
            let result = rating(&mut tool, &folder.raw, &other, &folder.journal);
            if changed {
                assert_eq!(result.unwrap(), None);
                assert_eq!(other.attempts.get(), 2);
                assert!(text(&folder).contains("Theirs"));
            } else {
                assert!(matches!(
                    WriteError::from(result.unwrap_err()),
                    WriteError::NotSafe { .. }
                ));
                assert_eq!(other.attempts.get(), 1);
                assert_eq!(text(&folder), headline("Before"));
            }
            folder.assert_clean("the replace");
        }
    }

    /// Holds `file` so that nobody else can open it, until dropped.
    fn hold(file: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(file)
            .unwrap()
    }

    /// A sidecar that cannot be read again is a failed write; so is one that cannot be read at
    /// first.
    #[test]
    fn a_sidecar_that_cannot_be_read_is_not_the_same() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "unreadable");
        put(&folder, Some(&headline("Before")));
        let held = std::rc::Rc::new(RefCell::new(None));
        let (sidecar, hold_it) = (folder.sidecar.clone(), std::rc::Rc::clone(&held));
        on(Step::Verified, move |_| {
            *hold_it.borrow_mut() = Some(hold(&sidecar));
        });
        let result = rating(&mut tool, &folder.raw, &NoImageCheck, &folder.journal);
        drop(held.take());
        let Err(EditError::Write(error)) = result else {
            panic!("{result:?}")
        };
        assert_eq!((error.stage, error.meanwhile), (Stage::Replace, None));
        assert_eq!(error.original, OriginalState::Intact);
        assert!(error.reason.contains("open in another program"), "{error}");
        assert_eq!(text(&folder), headline("Before"));
        folder.assert_clean("unreadable at the comparison");

        HOOK.set(None);
        let first = hold(&folder.sidecar);
        let result = rating(&mut tool, &folder.raw, &NoImageCheck, &folder.journal);
        drop(first);
        assert!(matches!(
            WriteError::from(result.unwrap_err()),
            WriteError::Locked
        ));
        assert_eq!(text(&folder), headline("Before"));
        folder.assert_clean("unreadable at first");
    }

    /// The version another program saved in the last moment is kept, reported and left alone by the
    /// next start.
    #[test]
    fn a_replaced_file_with_other_bytes_is_kept_and_reported() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "kept");
        for (name, write, ours) in WRITES {
            put(&folder, Some(&headline("Before")));
            let sidecar = folder.sidecar.clone();
            on(Step::Compared, move |_| {
                std::fs::write(&sidecar, headline("Theirs")).unwrap();
            });
            let other = Other::new(|_| {});
            let kept = write(&mut tool, &folder.raw, &other, &folder.journal)
                .expect(name)
                .expect(name);
            assert_eq!(other.attempts.get(), 1, "{name}");
            assert_eq!(folder.left_over(), std::slice::from_ref(&kept), "{name}");
            let theirs = std::fs::read_to_string(&kept).unwrap();
            assert_eq!(theirs, headline("Theirs"), "{name}");
            let now = text(&folder);
            assert!(
                now.contains("Before") && now.contains(ours),
                "{name}: {now}"
            );
            assert_eq!(folder.journal_entries(), Vec::<PathBuf>::new(), "{name}");
            assert_eq!(folder.journal.recover().unwrap(), Vec::new(), "{name}");
            assert_eq!(std::fs::read_to_string(&kept).unwrap(), theirs, "{name}");
            std::fs::remove_file(&kept).unwrap();
        }
    }

    /// A file saved again with the bytes the copy was made from is nobody's lost change.
    #[test]
    fn a_replaced_file_with_the_same_bytes_is_deleted() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "resaved");
        put(&folder, Some(&headline("Before")));
        let sidecar = folder.sidecar.clone();
        on(Step::Compared, move |_| {
            std::fs::write(&sidecar, headline("Before")).unwrap();
        });
        let kept = rating(&mut tool, &folder.raw, &NoImageCheck, &folder.journal).unwrap();
        assert_eq!(kept, None);
        folder.assert_clean("the same bytes");
    }

    /// A program that saves right after the replace fails the final check: its version is in place
    /// and the version before the write is the backup.
    #[test]
    fn a_save_right_after_the_replace_leaves_both_files() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "after");
        put(&folder, Some(&headline("Before")));
        let sidecar = folder.sidecar.clone();
        on(Step::Replaced, move |_| {
            std::fs::write(&sidecar, headline("Theirs, and longer")).unwrap();
        });
        let result = rating(&mut tool, &folder.raw, &NoImageCheck, &folder.journal);
        let Err(EditError::Write(error)) = result else {
            panic!("{result:?}")
        };
        assert_eq!(error.stage, Stage::FinalCheck);
        assert_eq!(error.original, OriginalState::Replaced);
        assert_eq!(error.meanwhile, None);
        assert_eq!(text(&folder), headline("Theirs, and longer"));
        let [backup] = &folder.left_over()[..] else {
            panic!("the backup is kept")
        };
        assert_eq!(std::fs::read_to_string(backup).unwrap(), headline("Before"));
        assert_eq!(folder.journal_entries(), Vec::<PathBuf>::new());
        assert_eq!(folder.journal.recover().unwrap(), Vec::new());
        assert!(backup.exists());
    }

    /// The first attempt's entry could not be removed: no second one is made on top of it.
    #[test]
    fn a_write_whose_entry_is_left_is_refused_without_a_second_attempt() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "entry-left");
        put(&folder, Some(&headline("Before")));
        let sidecar = folder.sidecar.clone();
        let journal = folder.journal.folder().to_path_buf();
        on(Step::Verified, move |_| {
            let entries: Vec<PathBuf> = std::fs::read_dir(&journal)
                .unwrap()
                .map(|entry| entry.unwrap().path())
                .collect();
            block_entry(&entries);
            std::fs::write(&sidecar, headline("Theirs")).unwrap();
        });
        let other = Other::new(|_| {});
        let result = rating(&mut tool, &folder.raw, &other, &folder.journal);
        assert_eq!(meanwhile_of(&result), Some(Meanwhile::Changed));
        assert_eq!(other.attempts.get(), 1);
        assert_eq!(text(&folder), headline("Theirs"));
        assert_eq!(folder.left_over(), Vec::<PathBuf>::new());
    }

    /// A write that has nothing to change makes no copy and compares nothing.
    #[test]
    fn a_plan_without_a_change_compares_nothing() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "nothing");
        put(&folder, Some(&headline("Theirs")));
        let report = tool
            .write_from(
                &before(&folder.sidecar, "something else"),
                &folder.raw,
                &WritePlan::new(true),
                &NoImageCheck,
                &folder.journal,
            )
            .unwrap();
        assert_eq!(report, WriteReport::Unchanged);
        assert_eq!(text(&folder), headline("Theirs"));
    }

    /// A JPEG is written as before: it is not compared, and its backup is deleted.
    #[test]
    fn a_jpeg_is_written_as_before() {
        let mut tool = exiftool();
        let folder = folder(&mut tool, "jpeg");
        let jpeg = folder.dir.join("TN0002.jpg");
        std::fs::write(&jpeg, SMALL).unwrap();
        let changed = jpeg.clone();
        on(Step::Compared, move |_| {
            let mut bytes = std::fs::read(&changed).unwrap();
            bytes.extend_from_slice(b"more");
            std::fs::write(&changed, bytes).unwrap();
        });
        let other = Other::new(|_| {});
        let report = tool
            .write_rating_safely(
                &jpeg,
                &RatingChange::of_stars(Some(4)),
                &EditOptions::default(),
                &other,
                &folder.journal,
            )
            .unwrap();
        assert_eq!(report, WriteReport::Written { target: jpeg });
        assert_eq!(other.attempts.get(), 1);
        folder.assert_clean("a JPEG");
    }
}
