//! The safe write transaction (ADR 0007 §9, §4.2; I8c, T86).
//!
//! [`ExifTool::write_safely`] writes a [`WritePlan`] so that the file holding the metadata is
//! either replaced by a verified copy or left exactly as it was:
//!
//! - **Target** (§4.2): the image for a JPEG, TIFF or DNG; for a manufacturer RAW its sidecar
//!   `<basename>.xmp`, an existing one under its name as stored in the folder (any case, for
//!   example Photo Mechanic's `.XMP`; T132). The RAW file itself is never written.
//! - **9.1, before writing:** the caller's [`ImageCheck::release`] closes RAW engine sessions for
//!   the image; the target must be writable (not read-only, not locked, not on a read-only volume,
//!   enough free space; for a new sidecar only the volume and the free space); an existing target
//!   is recorded with [`ExifTool::snapshot`] and identified by content ([`check_file_type`]).
//! - **Journal** (§9.5): the transaction (target, copy, backup) is recorded before the copy is
//!   made and removed when it is complete.
//! - **9.2, the copy:** one ExifTool call writes the plan to `<name>.pwtmp-<hex>.<ext>` with `-o`;
//!   the target is only read. A new sidecar is made without a source file (measured: `-o x.xmp`
//!   from a RAW copies the RAW's Exif into the sidecar). ExifTool must report one file created
//!   and no warning, except the known harmless ones accepted by name (`HARMLESS_WRITE_WARNINGS`,
//!   D17, D18 and D19). The call uses `-a` so an accepted warning cannot hide a later warning.
//!   That one call is the whole write, also for a TIFF or DNG whose plan writes
//!   `-IPTCDigest=new` (ADR 0007 §9.7, Q21 and Q22; measured in T269): with ExifTool 13.64, the
//!   lowest version the app writes with, `-IPTCDigest=new` in the IIM write's own call stores a
//!   current checksum in a TIFF or DNG, and the process that wrote a TIFF with an `AgHg` resource
//!   reads TIFFs correctly afterwards. So there is no second call on the copy for the checksum
//!   and no restart of ExifTool after a TIFF write (both were needed with 13.59, T92). A checksum
//!   that is not current is refused in 9.3, and a misread would show there as new warnings.
//! - **9.3, verification:** the copy's snapshot against the original's ([`verify_copy`], which
//!   also checks that a checksum the plan writes is current, §9.7 Q21); a new
//!   sidecar must be XMP and hold, besides `System`, `ExifTool` and `File` keys, only keys
//!   [`verify_copy`] allows for the plan (owner's decision during T86: ExifTool always adds
//!   `XMP-x:XMPToolkit`); then the caller's [`ImageCheck::check_copy_with`] for a JPEG, TIFF or
//!   DNG, told whether an image data hash was compared ([`DataHash`]; previews and the RAW image,
//!   §9.3 points 3–4, written in I9; LibRaw only without a hash, §9.7 point 4, Q23); then the
//!   copy is flushed; it
//!   keeps the time of the write as its modification time (§9.4, Q14).
//! - **The sidecar is compared** (ADR 0032 Q-E25, Q-E35), just before the replace: its bytes are
//!   read again and must be those it had before the write's values were read (`Before`). One that
//!   changed or appeared, or has disappeared, is a failed write with a kind of its own
//!   ([`Meanwhile`]), the sidecar untouched; so is it when the difference first shows as another
//!   failure. The writes of `edit.rs` and `capture_time.rs` start over once after the first kind.
//!   A JPEG, TIFF or DNG is not compared. RawStride's own write that finds nothing to change
//!   compares the sidecar in the same way (`Before::check_same`).
//! - **9.4, replace:** `ReplaceFileW` with the backup `<name>.pwbak-<hex>.<ext>` (or two renames
//!   on volumes without it), or a move without overwriting for a new sidecar; then a final read
//!   (size and `ImageDataHash` equal the copy's; the size from the file system, the hash from an
//!   ExifTool call that asks for it alone, [`ExifTool::image_data_hash`], ADR 0007 §9.6 point 1,
//!   Q17), the backup is deleted and the journal entry ended. A sidecar's backup, the file really
//!   replaced, is compared first (Q-E32): one with other bytes than the copy was made from is
//!   another program's version, so it is kept and named in [`WriteReport::WrittenAndKept`].
//! - **Failures** ([`SafeWriteError`]) leave no `pwtmp` file. When the original is intact the
//!   journal entry is ended. When the original is under the backup name, the backup is renamed
//!   back once; if that fails the entry is kept for [`Journal::recover`]. A failed final check
//!   keeps the backup and ends the entry, so the next recovery does not delete the backup
//!   (owner's decision during T86). A sidecar's backup that is still there after a failed replace is
//!   deleted only when the sidecar has the same bytes.
//! - **RawStride's own copy** of a sidecar (ADR 0032 Q-E11, Q-E24; `Writer::RawStride`)
//!   differs in 9.2 and 9.3 only. The copy is made from finished bytes, in a file that was
//!   not there, and flushed; one that has its name already is never deleted. It is read back
//!   before ExifTool reads it and once more afterwards, and must be those bytes. A new
//!   sidecar must have no validation error or warning, and the changed values are compared
//!   with what was asked. A copy that is not accepted is a refusal, everything else a failure
//!   (`Stopped`).

use std::fmt;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use crate::fileops::{self, ReplaceError};
use crate::journal::{Entry, EntryId, Journal};
use crate::reconcile::FileKind;
use crate::sidecar_write::Finished;
use crate::verify::{FileSnapshot, Validate, VerifyError, check_file_type, verify_copy};
use crate::write_plan::WritePlan;
use crate::{ExifTool, sidecar_path};

/// Groups whose keys a new sidecar has without the plan writing them: the file system, ExifTool's
/// own data and the file's type.
const NEW_SIDECAR_GROUPS: &[&str] = &["System", "ExifTool", "File"];
/// Bytes reserved for a new sidecar besides the plan's arguments: room for the XMP packet around
/// the values (a sidecar with one City is 380 bytes, measured with ExifTool 13.59).
const NEW_SIDECAR_RESERVE: u64 = 4096;

/// The checks of the image the transaction cannot make itself (§9.1 point 2, §9.3 points 3–4):
/// they need the RAW engine and LibRaw, which `rawstride-metadata` does not depend on. The real one is
/// written in I9.
pub trait ImageCheck {
    /// Closes every RAW engine session for `image` (§9.1 point 2), before the file is checked.
    fn release(&self, image: &Path);

    /// Closes every RAW engine session of `image` before a move (ADR 0017 §2.6, T177). No write
    /// follows, so an implementation that notes something for a write's answer does not note it
    /// here. Every implementation gives it (T184): one whose [`ImageCheck::release`] notes nothing
    /// may call it; one whose `release` does nothing may do nothing; a wrapper forwards it to the
    /// check it wraps.
    fn release_for_move(&self, image: &Path);

    /// Checks the written copy of `original` (§9.3 points 3–4: the same previews, the RAW image
    /// still opens). Called only for a JPEG, TIFF or DNG, never for a sidecar. An error is the
    /// reason shown to the user.
    fn check_copy(&self, original: &Path, copy: &Path, kind: FileKind) -> Result<(), String>;

    /// Checks the written copy of `original` as [`ImageCheck::check_copy`] does, knowing whether
    /// §9.3 point 1 compared an image data hash (`hash`). The safe write calls this method, not
    /// `check_copy`. An implementation may leave out a check the hash already covers (ADR 0007
    /// §9.3 point 4, §9.7 point 4: LibRaw's open and unpack of a DNG). The default calls
    /// `check_copy`. A wrapper forwards it to the check it wraps. An implementation whose
    /// `check_copy` calls `check_copy_with` must override `check_copy_with`, else the two call
    /// each other without end.
    fn check_copy_with(
        &self,
        original: &Path,
        copy: &Path,
        kind: FileKind,
        hash: DataHash,
    ) -> Result<(), String> {
        let _ = hash;
        self.check_copy(original, copy, kind)
    }
}

/// Whether §9.3 point 1 compared an image data hash before [`ImageCheck::check_copy_with`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DataHash {
    /// The original's snapshot has an `ImageDataHash`, so [`verify_copy`] found the copy's equal.
    Compared,
    /// The original's snapshot has no `ImageDataHash`: nothing compared the image data.
    Missing,
}

/// An [`ImageCheck`] that does nothing (for tests and sidecars).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoImageCheck;

impl ImageCheck for NoImageCheck {
    fn release(&self, _image: &Path) {}

    fn release_for_move(&self, _image: &Path) {}

    fn check_copy(&self, _original: &Path, _copy: &Path, _kind: FileKind) -> Result<(), String> {
        Ok(())
    }
}

/// What a successful [`ExifTool::write_safely`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WriteReport {
    /// The target (the image, or the RAW's sidecar) holds the plan's values.
    Written { target: PathBuf },
    /// As `Written`, but another program changed the sidecar in the moment before the replace: its
    /// version is kept as the file `kept` beside it (ADR 0032 Q-E32).
    WrittenAndKept { target: PathBuf, kept: PathBuf },
    /// The plan was empty, or what it asks for is in the sidecar already; nothing was written.
    Unchanged,
}

impl WriteReport {
    /// The file that holds another program's version of the sidecar, when one was kept.
    pub fn kept(&self) -> Option<&Path> {
        match self {
            WriteReport::WrittenAndKept { kept, .. } => Some(kept),
            WriteReport::Written { .. } | WriteReport::Unchanged => None,
        }
    }
}

/// What another program did to a sidecar between the read of its values and the replace. Nothing
/// was written, and the sidecar is as that program left it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Meanwhile {
    /// It was changed, or one was made where there was none (ADR 0032 Q-E25).
    Changed,
    /// It was removed (ADR 0032 Q-E35).
    Removed,
}

impl fmt::Display for Meanwhile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Meanwhile::Changed => {
                "another program was saving the file at the same time; nothing was saved"
            }
            Meanwhile::Removed => {
                "another program removed the file while it was being saved; nothing was saved"
            }
        })
    }
}

/// The step of the transaction that failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// §9.1: the file kind, the write checks, the snapshot of the original or its file type.
    Precheck,
    /// §9.2: the journal entry or ExifTool's write of the temporary copy.
    WriteCopy,
    /// §9.3 points 1–3 and 5: the copy's snapshot and its comparison with the original; the
    /// flush.
    Verify,
    /// §9.3 points 3–4: the caller's [`ImageCheck::check_copy_with`].
    ImageCheck,
    /// §9.4: comparing the sidecar with what it was, and replacing the original with the copy (or
    /// moving a new sidecar into place).
    Replace,
    /// §9.4: the final read of the replaced file.
    FinalCheck,
}

impl fmt::Display for Stage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Stage::Precheck => "the check before writing",
            Stage::WriteCopy => "writing the temporary copy",
            Stage::Verify => "the verification of the copy",
            Stage::ImageCheck => "the image check of the copy",
            Stage::Replace => "replacing the original",
            Stage::FinalCheck => "the final check of the written file",
        })
    }
}

/// Where the original is after a failed transaction.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OriginalState {
    /// The original is unchanged under its own name (for a new sidecar: none was made).
    Intact,
    /// The original is under this backup name and could not be renamed back; the journal entry is
    /// kept, so [`Journal::recover`] tries again at the next start.
    AtBackup(PathBuf),
    /// The original was replaced by the copy; the previous version is kept as the backup named in
    /// the reason.
    Replaced,
}

/// Why [`ExifTool::write_safely`] failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SafeWriteError {
    /// The file that was to be written: the image, or the RAW's sidecar (added by the owner's
    /// decision during T86, so the message can name it).
    pub file: PathBuf,
    pub stage: Stage,
    pub original: OriginalState,
    pub reason: String,
    /// True when the check before writing refused because another program holds the file open
    /// (T108), so a program can say so without reading `reason`.
    pub locked: bool,
    /// Set when the sidecar was no longer what it had been when its values were read.
    pub meanwhile: Option<Meanwhile>,
    /// The copy or its journal entry could not be removed, so the write must not start over.
    pub left_over: bool,
}

impl fmt::Display for SafeWriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(meanwhile) = self.meanwhile {
            return meanwhile.fmt(f);
        }
        write!(
            f,
            "metadata could not be written safely to {}: {} failed: {}; ",
            self.file.display(),
            self.stage,
            self.reason
        )?;
        match &self.original {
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

impl std::error::Error for SafeWriteError {}

impl SafeWriteError {
    /// A failure before anything was written: `file` is as it was.
    fn precheck(file: PathBuf, reason: String) -> Self {
        SafeWriteError {
            file,
            stage: Stage::Precheck,
            original: OriginalState::Intact,
            reason,
            locked: false,
            meanwhile: None,
            left_over: false,
        }
    }

    /// The failure of a write that was to start over when `image`'s sidecar was gone.
    pub(crate) fn removed(image: &Path) -> Self {
        let reason = "the changed sidecar was removed".to_string();
        SafeWriteError {
            meanwhile: Some(Meanwhile::Removed),
            ..SafeWriteError::precheck(sidecar_path(image), reason)
        }
    }

    /// Whether the write may start over from the sidecar as it is now: another program changed it,
    /// and nothing of this attempt is left.
    pub(crate) fn may_start_over(&self) -> bool {
        self.meanwhile == Some(Meanwhile::Changed) && !self.left_over
    }
}

/// The file a write goes to as it was before the write's values were read. Only a manufacturer
/// RAW's sidecar is remembered: another program may save it at any time.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Before {
    /// The metadata is in the image itself, which is not compared.
    Embedded,
    NoSidecar,
    Sidecar {
        /// Its path with its name as stored in the folder.
        stored: PathBuf,
        bytes: Vec<u8>,
    },
}

/// What a sidecar is now, compared with [`Before`].
enum Now {
    /// The same bytes, or still none; with its path as stored now.
    Same(Option<PathBuf>),
    Differs(Meanwhile),
    /// It could not be read, so nobody knows; the reason.
    Unread(String),
}

impl Before {
    /// Takes `image`'s sidecar, or that there is none. The outer error is a folder that cannot be
    /// looked in, the inner one a sidecar that cannot be read.
    pub(crate) fn take(image: &Path) -> crate::Result<Result<Self, SafeWriteError>> {
        if !crate::supports_sidecar(image) {
            return Ok(Ok(Before::Embedded));
        }
        let Some(stored) = crate::read::plain_sidecar(image)? else {
            return Ok(Ok(Before::NoSidecar));
        };
        Ok(match read_when_unlocked(&stored) {
            Ok(Some(bytes)) => Ok(Before::Sidecar { stored, bytes }),
            Ok(None) => Ok(Before::NoSidecar),
            Err(refusal) => Err(SafeWriteError {
                locked: refusal == fileops::Refusal::Locked,
                ..SafeWriteError::precheck(stored, refusal.to_string())
            }),
        })
    }

    /// The sidecar's path as stored, when there was one.
    pub(crate) fn sidecar(&self) -> Option<&Path> {
        match self {
            Before::Sidecar { stored, .. } => Some(stored),
            Before::Embedded | Before::NoSidecar => None,
        }
    }

    /// Reads `image`'s sidecar again with `read` and compares its bytes. Another letter case of
    /// its name alone is no difference.
    fn compare(
        &self,
        image: &Path,
        read: impl Fn(&Path) -> Result<Option<Vec<u8>>, fileops::Refusal>,
    ) -> Now {
        if *self == Before::Embedded {
            return Now::Same(None);
        }
        let stored = match crate::read::plain_sidecar(image) {
            Ok(stored) => stored,
            Err(e) => return Now::Unread(e.to_string()),
        };
        let removed = Now::Differs(Meanwhile::Removed);
        match (self, stored) {
            (Before::Sidecar { bytes, .. }, Some(stored)) => match read(&stored) {
                Ok(Some(now)) if now == *bytes => Now::Same(Some(stored)),
                Ok(Some(_)) => Now::Differs(Meanwhile::Changed),
                Ok(None) => removed,
                Err(refusal) => Now::Unread(refusal.to_string()),
            },
            (Before::Sidecar { .. }, None) => removed,
            (_, Some(_)) => Now::Differs(Meanwhile::Changed),
            (_, None) => Now::Same(None),
        }
    }

    /// What another program did to `image`'s sidecar, asked after a failure that left it alone;
    /// `None` also when it cannot be read, so the failure stands as it is.
    pub(crate) fn meanwhile(&self, image: &Path) -> Option<Meanwhile> {
        match self.compare(image, read_now) {
            Now::Differs(meanwhile) => Some(meanwhile),
            Now::Same(_) | Now::Unread(_) => None,
        }
    }

    /// Whether `image`'s sidecar is still this one, for a write that has nothing to change in it.
    /// Compared as just before a replace.
    pub(crate) fn check_same(&self, image: &Path) -> Result<(), SafeWriteError> {
        #[cfg(test)]
        meanwhile_tests::at_nothing();
        let (meanwhile, reason) = match self.compare(image, read_when_unlocked) {
            Now::Same(_) => return Ok(()),
            Now::Differs(meanwhile) => {
                let reason = "the sidecar is not the one that was read".to_string();
                (Some(meanwhile), reason)
            }
            Now::Unread(reason) => {
                let reason = format!("the sidecar could not be read again: {reason}");
                (None, reason)
            }
        };
        Err(SafeWriteError {
            stage: Stage::Replace,
            meanwhile,
            ..SafeWriteError::precheck(self.file(image), reason)
        })
    }

    /// The sidecar that a failure names.
    fn file(&self, image: &Path) -> PathBuf {
        self.sidecar()
            .map_or_else(|| sidecar_path(image), Path::to_path_buf)
    }

    /// The failure of a write whose values could not be read because of what another program did to
    /// `image`'s sidecar.
    pub(crate) fn unread(&self, image: &Path, reason: String) -> Option<SafeWriteError> {
        let meanwhile = self.meanwhile(image)?;
        Some(SafeWriteError {
            meanwhile: Some(meanwhile),
            ..SafeWriteError::precheck(self.file(image), reason)
        })
    }

    /// Whether `backup`, the file really replaced, is another one than the copy was made from. One
    /// that cannot be read counts as another; one that is not there does not.
    fn is_not(&self, backup: &Path) -> bool {
        match self {
            Before::Sidecar { bytes, .. } => match std::fs::read(backup) {
                Ok(replaced) => replaced != *bytes,
                Err(e) => e.kind() != std::io::ErrorKind::NotFound,
            },
            Before::Embedded | Before::NoSidecar => false,
        }
    }
}

/// The bytes of `file`, or `None` when there is none.
fn read_now(file: &Path) -> Result<Option<Vec<u8>>, fileops::Refusal> {
    match std::fs::read(file) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(fileops::Refusal::Error(e.to_string())),
    }
}

/// As [`read_now`], but a file another program holds is waited for as before a write (T450).
fn read_when_unlocked(file: &Path) -> Result<Option<Vec<u8>>, fileops::Refusal> {
    read_now(file).or_else(|_| {
        fileops::can_write(file, 0)?;
        read_now(file)
    })
}

/// Whether `backup` may be deleted beside `sidecar`: it is not there, or the sidecar has its bytes.
/// One that cannot be compared may not.
pub(crate) fn backup_is_in(sidecar: &Path, backup: &Path) -> bool {
    match (std::fs::read(backup), std::fs::read(sidecar)) {
        (Ok(backup), Ok(sidecar)) => backup == sidecar,
        (Err(e), _) => e.kind() == std::io::ErrorKind::NotFound,
        (Ok(_), Err(_)) => false,
    }
}

impl ExifTool {
    /// Writes `plan` to `image`'s metadata file in one safe transaction (see the module comment).
    /// `checks` are the caller's image checks; `journal` is the app's write journal. A sidecar
    /// that changes from now on is not overwritten; what it was when the plan was made is not known
    /// here.
    pub fn write_safely(
        &mut self,
        image: &Path,
        plan: &WritePlan,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, SafeWriteError> {
        if plan.args.is_empty() {
            return Ok(WriteReport::Unchanged);
        }
        let before = Before::take(image).map_err(|e| {
            let reason = format!("the sidecar could not be looked up: {e}");
            SafeWriteError::precheck(sidecar_path(image), reason)
        })??;
        self.write_from(&before, image, plan, checks, journal)
    }

    /// As [`ExifTool::write_safely`], for a plan made from the values read after `before` was taken.
    pub(crate) fn write_from(
        &mut self,
        before: &Before,
        image: &Path,
        plan: &WritePlan,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, SafeWriteError> {
        if plan.args.is_empty() {
            return Ok(WriteReport::Unchanged);
        }
        self.transact(before, image, plan, Writer::ExifTool, checks, journal)
            .map_err(|(Stopped::Refused(error) | Stopped::Failed(error))| error)
    }

    /// As [`ExifTool::write_from`], with the copy that RawStride has made of a sidecar.
    pub(crate) fn write_finished(
        &mut self,
        before: &Before,
        image: &Path,
        plan: &WritePlan,
        finished: &Finished,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, Stopped> {
        let writer = Writer::RawStride(finished);
        self.transact(before, image, plan, writer, checks, journal)
    }

    fn transact(
        &mut self,
        before: &Before,
        image: &Path,
        plan: &WritePlan,
        writer: Writer<'_>,
        checks: &dyn ImageCheck,
        journal: &Journal,
    ) -> Result<WriteReport, Stopped> {
        let Some(kind) = file_kind(image) else {
            let reason = "the file is not a JPEG, TIFF, DNG or manufacturer RAW".to_string();
            return Err(SafeWriteError::precheck(image.to_path_buf(), reason).into());
        };
        // A manufacturer RAW's `<basename>.xmp` is written under its name as stored (for example
        // Photo Mechanic's `.XMP`, T132); only a new sidecar is named by `sidecar_path`.
        let target = match before {
            Before::Embedded => image.to_path_buf(),
            Before::NoSidecar => sidecar_path(image),
            Before::Sidecar { stored, .. } => stored.clone(),
        };
        let mut transaction = Transaction {
            et: self,
            image,
            before,
            target,
            plan,
            writer,
            journal,
        };
        #[cfg(all(test, not(windows)))]
        if meanwhile_tests::is_by_hand() {
            return meanwhile_tests::run_by_hand(&mut transaction, kind, checks)
                .map_err(|stopped| with_meanwhile(stopped, before, image));
        }
        transaction
            .run(kind, checks)
            .map_err(|stopped| with_meanwhile(stopped, before, image))
    }
}

/// How the transaction ended, with what another program did to the sidecar meanwhile. That can show
/// first as another failure: a lock, a copy that differs, a sidecar where the new one was to be
/// moved. A refusal is one only when the sidecar is still the one that the copy was made from.
fn with_meanwhile(stopped: Stopped, before: &Before, image: &Path) -> Stopped {
    let error = match stopped {
        Stopped::Refused(error) => error,
        Stopped::Failed(error)
            if error.original != OriginalState::Intact || error.meanwhile.is_some() =>
        {
            return error.into();
        }
        Stopped::Failed(error) => {
            return Stopped::Failed(SafeWriteError {
                meanwhile: before.meanwhile(image),
                ..error
            });
        }
    };
    match before.compare(image, read_when_unlocked) {
        Now::Same(_) => Stopped::Refused(error),
        Now::Differs(meanwhile) => Stopped::Failed(SafeWriteError {
            meanwhile: Some(meanwhile),
            ..error
        }),
        Now::Unread(reason) => Stopped::Failed(SafeWriteError {
            reason: format!(
                "{}; the sidecar could not be read again: {reason}",
                error.reason
            ),
            ..error
        }),
    }
}

/// Who makes the copy (§9.2).
#[derive(Clone, Copy)]
enum Writer<'a> {
    /// ExifTool, with the plan's arguments.
    ExifTool,
    /// RawStride, only of a sidecar.
    RawStride(&'a Finished),
}

/// How a transaction ended without a written file.
#[derive(Debug)]
pub(crate) enum Stopped {
    /// RawStride's copy was not accepted. Nothing is left of it, and the sidecar is the one that it
    /// was made from.
    Refused(SafeWriteError),
    /// Anything else; always so when ExifTool made the copy.
    Failed(SafeWriteError),
}

impl From<SafeWriteError> for Stopped {
    fn from(error: SafeWriteError) -> Self {
        Stopped::Failed(error)
    }
}

/// Why the copy is not used.
struct Unused {
    stage: Stage,
    reason: String,
    kind: UnusedKind,
}

enum UnusedKind {
    /// RawStride's copy is as RawStride wrote it, and is not accepted.
    Refused,
    Failed,
    /// No copy was made: the file that may have its name is another program's.
    NotMade,
}

impl From<(Stage, String)> for Unused {
    fn from((stage, reason): (Stage, String)) -> Self {
        Unused {
            stage,
            reason,
            kind: UnusedKind::Failed,
        }
    }
}

/// The kind of file by its extension (the lists in `lib.rs`, as the reader decides it).
fn file_kind(image: &Path) -> Option<FileKind> {
    if crate::supports_sidecar(image) {
        return Some(FileKind::Raw);
    }
    let extension = image
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    match extension.as_deref() {
        Some("dng") => Some(FileKind::Dng),
        Some("jpg" | "jpeg") => Some(FileKind::Jpeg),
        Some("tif" | "tiff") => Some(FileKind::Tiff),
        _ => None,
    }
}

/// One write of one target.
struct Transaction<'a> {
    et: &'a mut ExifTool,
    image: &'a Path,
    before: &'a Before,
    target: PathBuf,
    plan: &'a WritePlan,
    writer: Writer<'a>,
    journal: &'a Journal,
}

/// The names and journal entry of an open transaction.
struct Open {
    copy: PathBuf,
    backup: PathBuf,
    id: EntryId,
}

impl Transaction<'_> {
    fn fail(&self, stage: Stage, original: OriginalState, reason: String) -> SafeWriteError {
        SafeWriteError {
            stage,
            original,
            ..SafeWriteError::precheck(self.target.clone(), reason)
        }
    }

    fn precheck(&self, reason: String) -> SafeWriteError {
        self.fail(Stage::Precheck, OriginalState::Intact, reason)
    }

    fn run(&mut self, kind: FileKind, checks: &dyn ImageCheck) -> Result<WriteReport, Stopped> {
        // 9.1
        checks.release(self.image);
        // A sidecar is there or not as it was when the values were read; whether it still is so
        // is found by the comparison.
        let exists = match self.before {
            Before::Embedded => self
                .target
                .try_exists()
                .map_err(|e| self.precheck(format!("the file could not be checked: {e}")))?,
            Before::NoSidecar => false,
            Before::Sidecar { .. } => true,
        };
        let plan_bytes = self.bytes_to_write();
        let original = if exists {
            if let Err(refusal) = fileops::can_write(&self.target, plan_bytes) {
                return Err(SafeWriteError {
                    locked: refusal == fileops::Refusal::Locked,
                    ..self.precheck(refusal.to_string())
                }
                .into());
            }
            let snapshot = match self.et.snapshot(&self.target) {
                Ok(snapshot) => snapshot,
                Err(e) => return Err(self.precheck(e.to_string()).into()),
            };
            if let Err(e) = check_file_type(kind, &snapshot) {
                return Err(self.precheck(e.to_string()).into());
            }
            Some(snapshot)
        } else if kind == FileKind::Raw {
            if let Err(reason) = self.check_new_sidecar(plan_bytes) {
                return Err(self.precheck(reason).into());
            }
            None
        } else {
            return Err(self.precheck("the file does not exist".to_string()).into());
        };

        // The journal entry, before the copy is made (§9.5).
        let copy = fileops::temp_name(&self.target, "pwtmp");
        let backup = fileops::temp_name(&self.target, "pwbak");
        let begun = self.journal.begin(&Entry {
            original: self.target.clone(),
            copy: copy.clone(),
            backup: backup.clone(),
            original_existed: original.is_some(),
        });
        let id = match begun {
            Ok(id) => id,
            Err(e) => {
                let reason = format!("the write journal could not be written: {e}");
                return Err(self
                    .fail(Stage::WriteCopy, OriginalState::Intact, reason)
                    .into());
            }
        };
        let open = Open { copy, backup, id };
        #[cfg(test)]
        meanwhile_tests::at(meanwhile_tests::Step::Begun, &open, self.et);

        // 9.2 and 9.3
        let written = match self.write_and_verify(&open, original.as_ref(), kind, checks) {
            Ok(written) => written,
            Err(unused) => return Err(self.give_up(open, unused)),
        };

        #[cfg(test)]
        meanwhile_tests::at(meanwhile_tests::Step::Verified, &open, self.et);
        // Only now, as close to the replace as it can be.
        match self.before.compare(self.image, read_when_unlocked) {
            // The name as it is stored now, also when only its letter case has changed.
            Now::Same(stored) => self.target = stored.unwrap_or_else(|| self.target.clone()),
            Now::Differs(meanwhile) => {
                let reason = "the sidecar is not the one that was read".to_string();
                return Err(SafeWriteError {
                    meanwhile: Some(meanwhile),
                    ..self.abandon(open, Stage::Replace, reason)
                }
                .into());
            }
            Now::Unread(reason) => {
                let reason = format!("the sidecar could not be read again: {reason}");
                return Err(self.abandon(open, Stage::Replace, reason).into());
            }
        }
        #[cfg(test)]
        meanwhile_tests::at(meanwhile_tests::Step::Compared, &open, self.et);

        // 9.4
        Ok(self.replace(open, original.is_some(), &written)?)
    }

    /// How much the write may add on the volume, besides the file as it is: the plan's arguments,
    /// or the whole of RawStride's copy.
    fn bytes_to_write(&self) -> u64 {
        match self.writer {
            Writer::ExifTool => self
                .plan
                .options
                .iter()
                .chain(&self.plan.args)
                .map(|arg| arg.len() as u64)
                .sum(),
            Writer::RawStride(finished) => finished.bytes().len() as u64,
        }
    }

    /// For a new sidecar (§9.1 point 2): its volume is writable and has room for it
    /// ([`Transaction::bytes_to_write`] + 10 % + a reserve for the XMP packet).
    fn check_new_sidecar(&self, plan_bytes: u64) -> Result<(), String> {
        let folder = match self.target.parent() {
            Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
            _ => PathBuf::from("."),
        };
        let unchecked = |e: crate::Error| format!("the folder could not be checked: {e}");
        if fileops::is_read_only_volume(&folder).map_err(unchecked)? {
            return Err(fileops::Refusal::ReadOnlyVolume.to_string());
        }
        let needed = plan_bytes
            .saturating_add(plan_bytes.div_ceil(10))
            .saturating_add(NEW_SIDECAR_RESERVE);
        let free = fileops::free_space(&folder).map_err(unchecked)?;
        if free < needed {
            return Err(fileops::Refusal::NoSpace { needed, free }.to_string());
        }
        Ok(())
    }

    /// Writes the copy (§9.2) and verifies it (§9.3); flushes it. Returns the copy's snapshot for
    /// the final check.
    fn write_and_verify(
        &mut self,
        open: &Open,
        original: Option<&FileSnapshot>,
        kind: FileKind,
        checks: &dyn ImageCheck,
    ) -> Result<FileSnapshot, Unused> {
        match self.writer {
            Writer::ExifTool => {
                self.write_copy(open, original.is_some())?;
                let written = self.verify(open, original, kind, checks)?;
                fileops::flush(&open.copy).map_err(|e| {
                    let reason = format!("the copy could not be flushed: {e}");
                    (Stage::Verify, reason)
                })?;
                Ok(written)
            }
            Writer::RawStride(finished) => {
                write_new(&open.copy, finished.bytes())?;
                #[cfg(test)]
                meanwhile_tests::at(meanwhile_tests::Step::Written, open, self.et);
                check_bytes(&open.copy, finished.bytes())?;
                #[cfg(test)]
                meanwhile_tests::at(meanwhile_tests::Step::ReadBack, open, self.et);
                let verified = self
                    .verify(open, original, kind, checks)
                    .and_then(|written| {
                        self.compare_values(open, original.is_some(), finished)?;
                        Ok(written)
                    });
                #[cfg(test)]
                meanwhile_tests::at(meanwhile_tests::Step::Checked, open, self.et);
                // What ExifTool said is about these bytes only if the copy still has them. A copy
                // that is locked, changed or gone is no refusal.
                check_bytes(&open.copy, finished.bytes())?;
                verified
            }
        }
    }

    /// The copy's snapshot, compared with the original's (§9.3 points 1–4).
    fn verify(
        &mut self,
        open: &Open,
        original: Option<&FileSnapshot>,
        kind: FileKind,
        checks: &dyn ImageCheck,
    ) -> Result<FileSnapshot, Unused> {
        let written = match self.et.snapshot(&open.copy) {
            Ok(written) => written,
            Err(e) => return Err(self.unread(e)),
        };
        let not_accepted = |e: VerifyError| self.not_accepted(e.to_string());
        match original {
            Some(original) => {
                verify_copy(original, &written, self.plan).map_err(not_accepted)?;
                // Never for a sidecar: the RAW's sidecar is not an image (reviewer's fix).
                if kind != FileKind::Raw {
                    let hash = if original.image_data_hash.is_some() {
                        DataHash::Compared
                    } else {
                        DataHash::Missing
                    };
                    checks
                        .check_copy_with(&self.target, &open.copy, kind, hash)
                        .map_err(|reason| (Stage::ImageCheck, reason))?;
                }
            }
            None => {
                verify_new_sidecar(&written, self.plan).map_err(not_accepted)?;
                if matches!(self.writer, Writer::RawStride(_))
                    && written.validate != Some(Validate::default())
                {
                    let before = Some(Validate::default());
                    let after = written.validate;
                    return Err(not_accepted(VerifyError::NewWarnings { before, after }));
                }
            }
        }
        Ok(written)
    }

    /// Compares what ExifTool reads from RawStride's copy with what was asked.
    fn compare_values(
        &mut self,
        open: &Open,
        original_exists: bool,
        finished: &Finished,
    ) -> Result<(), Unused> {
        // The old sidecar is not RawStride's work, so one that cannot be read is no refusal.
        let old = if original_exists {
            let old = self.et.read_sidecar(&self.target);
            Some(old.map_err(|e| (Stage::Verify, e.to_string()))?)
        } else {
            None
        };
        if let Some(old) = &old {
            let found = finished.check_found(old);
            found.map_err(|reason| self.not_accepted(reason))?;
        }
        let copy = match self.et.read_sidecar(&open.copy) {
            Ok(copy) => copy,
            Err(e) => return Err(self.unread(e)),
        };
        finished
            .compare(old.as_ref(), &copy)
            .map_err(|reason| self.not_accepted(reason))
    }

    /// The copy was read and is not what it should be.
    fn not_accepted(&self, reason: String) -> Unused {
        Unused {
            stage: Stage::Verify,
            reason,
            kind: match self.writer {
                Writer::ExifTool => UnusedKind::Failed,
                Writer::RawStride(_) => UnusedKind::Refused,
            },
        }
    }

    /// ExifTool did not read the copy. It says something of the copy only if it is still running and
    /// no error came from the disk.
    fn unread(&self, error: crate::Error) -> Unused {
        let reason = error.to_string();
        if self.et.is_broken() || !matches!(error, crate::Error::ExifTool(_)) {
            return (Stage::Verify, reason).into();
        }
        self.not_accepted(reason)
    }

    /// Ends a transaction whose copy is not used.
    fn give_up(&self, open: Open, unused: Unused) -> Stopped {
        let Unused {
            stage,
            reason,
            kind,
        } = unused;
        match kind {
            UnusedKind::Failed => self.abandon(open, stage, reason).into(),
            UnusedKind::Refused => {
                let error = self.abandon(open, stage, reason);
                if error.left_over || error.original != OriginalState::Intact {
                    return error.into();
                }
                Stopped::Refused(error)
            }
            UnusedKind::NotMade => {
                let note = self.journal.end(open.id).err().map(journal_note);
                Stopped::Failed(SafeWriteError {
                    left_over: note.is_some(),
                    ..self.fail(stage, OriginalState::Intact, with_note(reason, note))
                })
            }
        }
    }

    /// Writes the copy with one ExifTool call (§9.2).
    fn write_copy(&mut self, open: &Open, original_exists: bool) -> Result<(), (Stage, String)> {
        // Ask for every warning so the first one cannot hide later warnings.
        let mut args = vec!["-a".to_string()];
        args.extend(self.plan.options.iter().cloned());
        args.extend(self.plan.args.iter().cloned());
        args.push("-o".to_string());
        args.push(open.copy.to_string_lossy().into_owned());
        // A new sidecar is made from the arguments alone, without a source file.
        if original_exists {
            args.push(self.target.to_string_lossy().into_owned());
        }
        let answer = self
            .et
            .execute(&args)
            .map_err(|e| (Stage::WriteCopy, e.to_string()))?;
        if !copy_written(&answer) || !open.copy.is_file() {
            return Err((
                Stage::WriteCopy,
                format!("ExifTool did not write the copy: {}", answer.trim()),
            ));
        }
        Ok(())
    }

    /// Replaces the original with the verified copy, or moves a new sidecar into place (§9.4);
    /// then the final check, the backup deleted and the journal entry ended.
    fn replace(
        &mut self,
        open: Open,
        original_existed: bool,
        written: &FileSnapshot,
    ) -> Result<WriteReport, SafeWriteError> {
        let replaced = if original_existed {
            fileops::replace(&self.target, &open.copy, &open.backup)
        } else {
            fileops::move_new(&open.copy, &self.target)
                .map_err(|e| ReplaceError::OriginalIntact(e.to_string()))
        };
        match replaced {
            Ok(()) => {}
            Err(ReplaceError::OriginalIntact(reason)) => {
                return Err(self.abandon(open, Stage::Replace, reason));
            }
            Err(ReplaceError::OriginalAtBackup(reason)) => {
                return Err(self.put_back(open, reason));
            }
        }

        #[cfg(test)]
        meanwhile_tests::at(meanwhile_tests::Step::Replaced, &open, self.et);
        if let Err(reason) = self.final_check(written) {
            let reason = if original_existed {
                format!(
                    "{reason}; the previous version is kept as {}",
                    open.backup.display()
                )
            } else {
                reason
            };
            let note = self.journal.end(open.id).err().map(journal_note);
            return Err(self.fail(
                Stage::FinalCheck,
                OriginalState::Replaced,
                with_note(reason, note),
            ));
        }

        // Done. Another program's version is kept, and its entry ended so that the next recovery
        // leaves it alone.
        if self.before.is_not(&open.backup) {
            let _ = self.journal.end(open.id);
            return Ok(WriteReport::WrittenAndKept {
                target: self.target.clone(),
                kept: open.backup,
            });
        }
        // If the backup cannot be deleted the entry stays open, so the next recovery sees to it
        // (the original is in place); the write itself has succeeded.
        if remove_if_present(&open.backup).is_ok() {
            let _ = self.journal.end(open.id);
        }
        Ok(WriteReport::Written {
            target: self.target.clone(),
        })
    }

    /// The final read (§9.4): the target's size and image data hash are the verified copy's. The
    /// size comes from the file system and the hash from a read that asks for it alone
    /// ([`ExifTool::image_data_hash`], ADR 0007 §9.6 point 1, Q17), not a full snapshot.
    fn final_check(&mut self, written: &FileSnapshot) -> Result<(), String> {
        let unreadable = |e: String| format!("the written file could not be read: {e}");
        let size = std::fs::metadata(&self.target)
            .map_err(|e| unreadable(e.to_string()))?
            .len();
        let hash = self
            .et
            .image_data_hash(&self.target)
            .map_err(|e| unreadable(e.to_string()))?;
        if size != written.size {
            return Err(format!(
                "the written file has {} bytes, the verified copy had {}",
                size, written.size
            ));
        }
        if hash != written.image_data_hash {
            return Err(
                "the image data hash of the written file differs from the verified copy's"
                    .to_string(),
            );
        }
        Ok(())
    }

    /// A failure with the original intact (§9.5): the copy (and a backup, if one was made) is
    /// deleted and the journal entry ended. If a file cannot be deleted the entry is kept, so the
    /// next recovery deletes it.
    ///
    /// A sidecar's backup that is there although the sidecar is, and has other bytes, is kept: the
    /// sidecar is one that another program made meanwhile. The entry is kept too, as in
    /// [`Transaction::put_back`].
    fn abandon(&self, open: Open, stage: Stage, reason: String) -> SafeWriteError {
        if self.before.sidecar().is_some() && !backup_is_in(&self.target, &open.backup) {
            let note = remove_if_present(&open.copy).err();
            let original = OriginalState::AtBackup(open.backup);
            return self.fail(stage, original, with_note(reason, note));
        }
        let removed = remove_if_present(&open.copy).and_then(|()| remove_if_present(&open.backup));
        let note = match removed {
            Ok(()) => self.journal.end(open.id).err().map(journal_note),
            Err(e) => Some(format!("{e}; it is deleted at the next start")),
        };
        SafeWriteError {
            left_over: note.is_some(),
            ..self.fail(stage, OriginalState::Intact, with_note(reason, note))
        }
    }

    /// A replace that left the original under the backup name (§9.5): the backup is renamed back
    /// once. If that works the original is intact; otherwise the journal entry is kept and the
    /// error names the backup. The copy is deleted in both cases (the original is the backup).
    fn put_back(&self, open: Open, reason: String) -> SafeWriteError {
        match fileops::move_new(&open.backup, &self.target) {
            Ok(()) => self.abandon(open, Stage::Replace, reason),
            Err(e) => {
                let reason = format!("{reason}; renaming it back failed: {e}");
                let note = remove_if_present(&open.copy).err();
                self.fail(
                    Stage::Replace,
                    OriginalState::AtBackup(open.backup),
                    with_note(reason, note),
                )
            }
        }
    }
}

/// Write warnings known to be harmless, accepted by name (owner's decisions D17, D18 and D19,
/// ADR 0007 §9.2). Each entry is the start of a line of ExifTool's answer,
/// compared case-sensitively after leading whitespace; the rest of the line (` - <path>`) may be
/// anything. Every other warning, also every other `[minor]` one, still refuses the write.
///
/// - `Error reading HiddenData`: a JPEG or DNG that DxO PhotoLab exported from a Sony RAW keeps
///   Sony's maker note, whose `HiddenInfo` points at data that exists only in the original ARW.
///   ExifTool keeps the pointer as it was and the image data hash is unchanged (D17, 2026-11-19).
/// - `Fixed incorrect HiddenDataOffset`: a JPEG from a Sony camera (measured on the ILCE-1) whose
///   maker note's `HiddenDataOffset` does not point at the hidden data. On an Exif write ExifTool
///   corrects the pointer; the hidden data and the image data hash are unchanged (D18,
///   2026-11-20).
/// - `Entries in … were out of sequence. Fixed.` for IFD0, ExifIFD, GPS and IFD1: a JPEG from a
///   Xiaomi 17 Ultra has unsorted entries in these directories. ExifTool sorts them on an Exif
///   write, preserving the values, thumbnail and image data hash (D19, 2026-11-30). These
///   warnings are accepted for any file, as `verify_copy` checks the copy.
const HARMLESS_WRITE_WARNINGS: &[&str] = &[
    "Warning: [minor] Error reading HiddenData",
    "Warning: [minor] Fixed incorrect HiddenDataOffset",
    "Warning: [minor] Entries in IFD0 were out of sequence. Fixed.",
    "Warning: [minor] Entries in ExifIFD were out of sequence. Fixed.",
    "Warning: [minor] Entries in GPS were out of sequence. Fixed.",
    "Warning: [minor] Entries in IFD1 were out of sequence. Fixed.",
];

/// True if ExifTool's answer to the write of the copy reports exactly one file created, no failed
/// file and no warning outside [`HARMLESS_WRITE_WARNINGS`].
fn copy_written(answer: &str) -> bool {
    one_file_without_warning(answer, " image files created")
}

/// True if the answer's count of `summary` (`" image files created"`) is exactly one, no file
/// failed and no line is a warning, except a line that starts with an entry of
/// [`HARMLESS_WRITE_WARNINGS`].
fn one_file_without_warning(answer: &str, summary: &str) -> bool {
    let count: u64 = answer
        .lines()
        .filter_map(|line| line.trim().strip_suffix(summary))
        .filter_map(|count| count.trim().parse::<u64>().ok())
        .sum();
    let warned = answer.lines().map(str::trim_start).any(|line| {
        line.starts_with("Warning")
            && !HARMLESS_WRITE_WARNINGS
                .iter()
                .any(|harmless| line.starts_with(harmless))
    });
    crate::write_succeeded(answer) && count == 1 && !warned
}

/// The check of a new sidecar (§9.3, owner's decision during T86): it is XMP, and besides its
/// `System`, `ExifTool` and `File` keys it holds only keys [`verify_copy`] allows for the plan. It
/// is compared with an "original" that has the same type, hash and validation counts and only
/// those keys.
fn verify_new_sidecar(written: &FileSnapshot, plan: &WritePlan) -> Result<(), VerifyError> {
    check_file_type(FileKind::Raw, written)?;
    let empty = FileSnapshot {
        listing: written
            .listing
            .iter()
            .filter(|(key, _)| {
                key.split_once(':')
                    .is_some_and(|(group, _)| NEW_SIDECAR_GROUPS.contains(&group))
            })
            .map(|(key, value)| (key.clone(), value.clone()))
            .collect(),
        ..written.clone()
    };
    verify_copy(&empty, written, plan)
}

/// Makes the file `copy` with these bytes and flushes it. A file that is there already is left alone.
fn write_new(copy: &Path, bytes: &[u8]) -> Result<(), Unused> {
    let stage = Stage::WriteCopy;
    let mut file = match File::options().write(true).create_new(true).open(copy) {
        Ok(file) => file,
        Err(e) => {
            return Err(Unused {
                stage,
                reason: format!("the copy {} could not be made: {e}", copy.display()),
                kind: UnusedKind::NotMade,
            });
        }
    };
    let written = file.write_all(bytes).and_then(|()| file.sync_all());
    #[cfg(test)]
    let written = written.and_then(|()| meanwhile_tests::disk());
    written.map_err(|e| (stage, format!("the copy could not be written: {e}")))?;
    Ok(())
}

/// Whether the copy on the disk has exactly these bytes.
fn check_bytes(copy: &Path, bytes: &[u8]) -> Result<(), (Stage, String)> {
    let reason = match std::fs::read(copy) {
        Ok(read) if read == bytes => return Ok(()),
        Ok(_) => "the copy does not have the bytes that were written".to_string(),
        Err(e) => format!("the copy could not be read back: {e}"),
    };
    Err((Stage::Verify, reason))
}

/// Deletes `path` if it exists.
fn remove_if_present(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("{} could not be deleted: {e}", path.display())),
    }
}

fn journal_note(e: crate::Error) -> String {
    format!("the journal entry could not be removed: {e}")
}

fn with_note(reason: String, note: Option<String>) -> String {
    match note {
        Some(note) => format!("{reason} ({note})"),
        None => reason,
    }
}

#[cfg(test)]
pub(crate) mod meanwhile_tests;

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::time::SystemTime;

    use super::*;

    fn sidecar(listing: &[(&str, &str)]) -> FileSnapshot {
        FileSnapshot {
            file_type: "XMP".to_string(),
            size: 380,
            modified: SystemTime::UNIX_EPOCH,
            image_data_hash: None,
            validate: None,
            listing: listing
                .iter()
                .map(|(key, value)| (key.to_string(), value.to_string()))
                .collect::<BTreeMap<_, _>>(),
        }
    }

    fn city_plan() -> WritePlan {
        WritePlan {
            args: vec!["-XMP-photoshop:City=Lund".to_string()],
            ..WritePlan::default()
        }
    }

    #[test]
    fn the_file_kind_comes_from_the_extension() {
        assert_eq!(file_kind(Path::new("a.JPG")), Some(FileKind::Jpeg));
        assert_eq!(file_kind(Path::new("a.jpeg")), Some(FileKind::Jpeg));
        assert_eq!(file_kind(Path::new("a.tif")), Some(FileKind::Tiff));
        assert_eq!(file_kind(Path::new("a.Dng")), Some(FileKind::Dng));
        assert_eq!(file_kind(Path::new("a.ARW")), Some(FileKind::Raw));
        assert_eq!(file_kind(Path::new("a.rw2")), Some(FileKind::Raw));
        assert_eq!(file_kind(Path::new("a.png")), None);
        assert_eq!(file_kind(Path::new("a")), None);
    }

    #[test]
    fn one_file_created_without_a_warning_is_a_written_copy() {
        assert!(copy_written("    1 image files created\n"));
    }

    #[test]
    fn a_copied_file_a_warning_or_an_error_is_not_a_written_copy() {
        // Measured with ExifTool 13.59: an unknown tag copies the file and warns.
        assert!(!copy_written(
            "    1 image files copied\n--- stderr ---\n\
             Warning: Tag 'XMP-photoshop:NoSuchTag' is not defined\n"
        ));
        assert!(!copy_written(
            "    1 image files created\n--- stderr ---\n\
             Warning: [Minor] IPTC:City exceeds length limit (truncated) - a.jpg\n"
        ));
        assert!(!copy_written(
            "    0 image files updated\n    1 files weren't updated due to errors\n\
             --- stderr ---\nError: 'a.pwtmp-1.jpg' already exists - a.jpg\n"
        ));
        assert!(!copy_written("    1 image files updated\n"));
        assert!(!copy_written("    2 image files created\n"));
        assert!(!copy_written(""));
    }

    /// The HiddenData warning of a DxO export of a Sony RAW (D17), in the form
    /// `ExifTool::execute` gives: stdout lines may end with `\r\n`, stderr lines do not.
    const HIDDEN_DATA: &str = "Warning: [minor] Error reading HiddenData - C:/x/a.jpg\n";

    /// The HiddenDataOffset warning of an Exif write into a Sony ILCE-1 JPEG (D18), in the same
    /// form.
    const HIDDEN_DATA_OFFSET: &str =
        "Warning: [minor] Fixed incorrect HiddenDataOffset - C:/x/a.jpg\n";

    /// The answers of ExifTool 13.68 to the write of a sidecar whose `xmp:rating` is in the wrong
    /// letter case, and of one whose address for `xmp` lacks the last slash; only the path is
    /// another. ExifTool has corrected the form, and the copy is refused for it.
    #[test]
    fn a_corrected_name_or_address_in_a_sidecar_is_not_a_written_copy() {
        for warning in [
            "Warning: [minor] Fixed incorrect tag ID case for XMP-xmp:Rating - C:/x/a.xmp\n",
            "Warning: [minor] Fixed incorrect URI for xmlns:xmp - C:/x/a.xmp\n",
        ] {
            let written = "    1 image files created\n";
            assert!(copy_written(written), "precondition");
            let answer = format!("{written}--- stderr ---\n{warning}");
            assert!(!copy_written(&answer), "{answer:?}");
            // An accepted warning beside it does not hide it.
            let answer = format!("{written}--- stderr ---\n{HIDDEN_DATA}{warning}");
            assert!(!copy_written(&answer), "{answer:?}");
        }
    }

    #[test]
    fn unsorted_exif_directory_warnings_are_accepted_by_name() {
        const UNSORTED_IFD0: &str =
            "Warning: [minor] Entries in IFD0 were out of sequence. Fixed. - C:/x/a.jpg\n";
        for warnings in [
            UNSORTED_IFD0.to_string(),
            format!("{HIDDEN_DATA}{UNSORTED_IFD0}{HIDDEN_DATA_OFFSET}"),
        ] {
            assert!(copy_written(&format!(
                "    1 image files created\r\n--- stderr ---\n{warnings}"
            )));
        }
        let mut all_d19 = UNSORTED_IFD0.to_string();
        for group in ["ExifIFD", "GPS", "IFD1"] {
            let warning = UNSORTED_IFD0.replace("IFD0", group);
            assert!(copy_written(&format!(
                "    1 image files created\r\n--- stderr ---\n{warning}"
            )));
            all_d19.push_str(&warning);
        }
        assert!(copy_written(&format!(
            "    1 image files created\r\n--- stderr ---\n{all_d19}"
        )));
        for group in ["SubIFD", "InteropIFD"] {
            let warning = UNSORTED_IFD0.replace("IFD0", group);
            for accepted in ["", all_d19.as_str()] {
                let answer =
                    format!("    1 image files created\r\n--- stderr ---\n{accepted}{warning}");
                assert!(!copy_written(&answer), "{answer:?}");
            }
        }
        for (summary, warnings) in [
            (
                "    1 image files created\r\n",
                format!("{all_d19}Warning: [minor] IPTC:City exceeds length limit\n"),
            ),
            ("    0 image files created\r\n", UNSORTED_IFD0.to_string()),
            (
                "    1 image files created\r\n    1 files weren't updated due to errors\r\n",
                UNSORTED_IFD0.to_string(),
            ),
            (
                "    1 image files created\r\n",
                UNSORTED_IFD0.replace("minor", "Minor"),
            ),
        ] {
            let answer = format!("{summary}--- stderr ---\n{warnings}");
            assert!(!copy_written(&answer), "{answer:?}");
        }
    }

    #[test]
    fn the_hiddendata_warning_alone_is_accepted_by_name() {
        assert!(copy_written(&format!(
            "    1 image files created\r\n--- stderr ---\n{HIDDEN_DATA}"
        )));
        // Leading whitespace before the warning is ignored.
        assert!(copy_written(&format!(
            "    1 image files created\r\n--- stderr ---\n  {HIDDEN_DATA}"
        )));
    }

    #[test]
    fn every_other_warning_or_failure_still_refuses_the_write_with_hiddendata_accepted() {
        let cases = [
            // HiddenData together with another warning.
            (
                "    1 image files created\r\n",
                format!(
                    "{HIDDEN_DATA}Warning: [minor] IPTC:City exceeds length limit (truncated) - a.jpg\n"
                ),
            ),
            (
                "    1 image files created\r\n",
                format!("Warning: Tag 'XMP-photoshop:NoSuchTag' is not defined\n{HIDDEN_DATA}"),
            ),
            // A different [minor] warning alone.
            (
                "    1 image files created\r\n",
                "Warning: [minor] IPTC:City exceeds length limit (truncated) - a.jpg\n".to_string(),
            ),
            // The match is case-sensitive.
            (
                "    1 image files created\r\n",
                "Warning: [Minor] Error reading HiddenData - C:/x/a.jpg\n".to_string(),
            ),
            // HiddenData with no file written.
            ("    0 image files created\r\n", HIDDEN_DATA.to_string()),
            // HiddenData with a failed file.
            (
                "    1 image files created\r\n    1 files weren't updated due to errors\r\n",
                format!("{HIDDEN_DATA}Error: Error writing a.jpg - a.jpg\n"),
            ),
            (
                "    0 image files created\r\n    1 files weren't updated due to errors\r\n",
                HIDDEN_DATA.to_string(),
            ),
        ];
        for (created, stderr) in &cases {
            let copy = format!("{created}--- stderr ---\n{stderr}");
            assert!(!copy_written(&copy), "{copy:?}");
        }
        // The existing [Minor] City case stays refused.
        assert!(!copy_written(
            "    1 image files created\n--- stderr ---\n\
             Warning: [Minor] IPTC:City exceeds length limit (truncated) - a.jpg\n"
        ));
    }

    #[test]
    fn the_hidden_data_offset_warning_is_accepted_by_name() {
        // Alone, and together with the D17 line.
        for stderr in [
            HIDDEN_DATA_OFFSET.to_string(),
            format!("{HIDDEN_DATA_OFFSET}{HIDDEN_DATA}"),
            format!("{HIDDEN_DATA}{HIDDEN_DATA_OFFSET}"),
        ] {
            let copy = format!("    1 image files created\r\n--- stderr ---\n{stderr}");
            assert!(copy_written(&copy), "{copy:?}");
        }
        let refused = [
            // Together with another warning.
            (
                "    1 image files created\r\n",
                format!(
                    "{HIDDEN_DATA_OFFSET}Warning: [minor] IPTC:City exceeds length limit (truncated) - a.jpg\n"
                ),
            ),
            // The match is case-sensitive.
            (
                "    1 image files created\r\n",
                "Warning: [Minor] Fixed incorrect HiddenDataOffset - C:/x/a.jpg\n".to_string(),
            ),
            // No file written.
            (
                "    0 image files created\r\n",
                HIDDEN_DATA_OFFSET.to_string(),
            ),
            // A failed file.
            (
                "    1 image files created\r\n    1 files weren't updated due to errors\r\n",
                format!("{HIDDEN_DATA_OFFSET}Error: Error writing a.jpg - a.jpg\n"),
            ),
            (
                "    0 image files created\r\n    1 files weren't updated due to errors\r\n",
                HIDDEN_DATA_OFFSET.to_string(),
            ),
        ];
        for (created, stderr) in &refused {
            let copy = format!("{created}--- stderr ---\n{stderr}");
            assert!(!copy_written(&copy), "{copy:?}");
        }
    }

    /// Measured with ExifTool 13.59: a sidecar made from `-XMP-photoshop:City=Lund -o new.xmp`.
    #[test]
    fn a_new_sidecar_with_the_plan_and_exiftools_own_keys_passes() {
        let written = sidecar(&[
            ("ExifTool:ExifToolVersion", "13.59"),
            ("System:FileName", "new.xmp"),
            ("System:FileSize", "380"),
            ("File:FileType", "XMP"),
            ("File:MIMEType", "application/rdf+xml"),
            ("XMP-x:XMPToolkit", "Image::ExifTool 13.59"),
            ("XMP-photoshop:City", "Lund"),
        ]);
        assert_eq!(verify_new_sidecar(&written, &city_plan()), Ok(()));
    }

    #[test]
    fn a_new_sidecar_with_a_key_outside_the_plan_or_of_another_type_fails() {
        let written = sidecar(&[
            ("File:FileType", "XMP"),
            ("XMP-photoshop:City", "Lund"),
            ("XMP-exif:ExposureTime", "0.01"),
        ]);
        assert_eq!(
            verify_new_sidecar(&written, &city_plan()),
            Err(VerifyError::Unexpected {
                key: "XMP-exif:ExposureTime".to_string(),
                before: None,
                after: Some("0.01".to_string()),
            })
        );
        let jpeg = FileSnapshot {
            file_type: "JPEG".to_string(),
            ..sidecar(&[("XMP-photoshop:City", "Lund")])
        };
        assert_eq!(
            verify_new_sidecar(&jpeg, &city_plan()),
            Err(VerifyError::WrongFileType {
                expected: FileKind::Raw,
                found: "JPEG".to_string(),
            })
        );
    }

    #[test]
    fn the_error_names_the_file_the_stage_the_reason_and_the_original() {
        let error = SafeWriteError {
            file: PathBuf::from("C:/bilder/a.jpg"),
            stage: Stage::Verify,
            original: OriginalState::Intact,
            reason: "metadata check failed".to_string(),
            locked: false,
            meanwhile: None,
            left_over: false,
        };
        assert_eq!(
            error.to_string(),
            "metadata could not be written safely to C:/bilder/a.jpg: the verification of the \
             copy failed: metadata check failed; the original is unchanged"
        );
        let at_backup = SafeWriteError {
            original: OriginalState::AtBackup(PathBuf::from("C:/bilder/a.pwbak-1.jpg")),
            stage: Stage::Replace,
            ..error.clone()
        };
        assert!(
            at_backup.to_string().ends_with(
                "replacing the original failed: metadata check failed; the original could not \
                 be put back and is now C:/bilder/a.pwbak-1.jpg"
            ),
            "{at_backup}"
        );
        let replaced = SafeWriteError {
            original: OriginalState::Replaced,
            stage: Stage::FinalCheck,
            ..error
        };
        assert!(
            replaced.to_string().ends_with(
                "the final check of the written file failed: metadata check failed; the \
                 original has been replaced"
            ),
            "{replaced}"
        );
    }

    #[test]
    fn an_unknown_file_kind_is_refused_before_anything_is_done() {
        let mut et = crate::test_support::start_fake("normal");
        let journal_dir = std::env::temp_dir().join(format!(
            "rawstride-metadata-safe-write-unit-{}",
            std::process::id()
        ));
        let journal = Journal::open(&journal_dir).unwrap();
        let error = et
            .write_safely(
                Path::new("does-not-exist.png"),
                &city_plan(),
                &NoImageCheck,
                &journal,
            )
            .unwrap_err();
        assert_eq!(error.stage, Stage::Precheck);
        assert_eq!(error.original, OriginalState::Intact);
        assert_eq!(std::fs::read_dir(&journal_dir).unwrap().count(), 0);
        let _ = std::fs::remove_dir_all(&journal_dir);
    }
}
