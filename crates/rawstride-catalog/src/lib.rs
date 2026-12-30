//! The SQLite catalog.
//!
//! Validates SQLite files and migrates older catalogs in a transaction.
//! The writer thread applies batches atomically. Read-only connections
//! query committed snapshots, list catalog folders and search indexed image
//! metadata. On Windows, a lock file guards writes and setting a catalog aside.
//!
//! The catalog is an index: XMP sidecars remain the portable source of truth
//! for user-facing metadata.

use std::{
    fmt, fs, io,
    path::{Path, PathBuf},
};

mod query;
mod reader;
mod record;
mod schema;
mod writer;

pub use query::{
    Hit, HitDetails, HitEntry, HitFlags, HitFolder, HitKey, HitLink, HitList, HitVolume, Hits,
    Query, Scope, SmartExport, SortBy, export_location, image_values,
};
pub use reader::{ReadStop, Reader};
pub use record::{
    Change, EditorLink, ImageRecord, LanguageField, LibrarySummary, RootCounts, RootRow,
    StoredLinks, StoredStamp, WriteReport,
};
pub use schema::SCHEMA_VERSION;
pub use writer::Writer;

#[cfg(test)]
mod query_tests;
#[cfg(test)]
mod tests;

/// Returns the catalog path beside the settings file in local app data.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|data| !data.is_empty())
        .map(|data| PathBuf::from(data).join("RawStride").join("catalog.sqlite"))
}

/// Returns the thumbnail cache path beside the catalog.
pub fn thumbnails_path(catalog: &Path) -> PathBuf {
    catalog.with_file_name(schema::THUMBNAILS_NAME)
}

fn remove_thumbnail_files(path: &Path) -> io::Result<()> {
    // The WAL can contain committed thumbnails while the main file is still in use.
    if let Err(error) = fs::remove_file(path)
        && error.kind() != io::ErrorKind::NotFound
    {
        return Err(error);
    }
    let mut result = Ok(());
    for suffix in ["-wal", "-shm"] {
        if let Err(error) = fs::remove_file(with_suffix(path, suffix))
            && error.kind() != io::ErrorKind::NotFound
        {
            result = Err(error);
        }
    }
    result
}

/// Identifies the file diagnosed for recovery. Keeps the file open with rename sharing on Windows.
#[derive(Debug)]
pub struct CatalogIdentity {
    id: FileId,
    // Keep the original file alive so its identifier can't be reused after deletion.
    _file: fs::File,
}

impl CatalogIdentity {
    /// Captures the identity while the caller still owns the catalog's writer lock.
    pub fn read(path: &Path) -> Result<Self, CatalogError> {
        let file = open_for_identity(path).map_err(|error| {
            if error.kind() == io::ErrorKind::NotFound {
                CatalogError::NoFile
            } else {
                CatalogError::SetAside(error.to_string())
            }
        })?;
        let id = file_id(&file).map_err(|error| CatalogError::SetAside(error.to_string()))?;
        Ok(Self { id, _file: file })
    }
}

#[cfg(windows)]
#[derive(Debug, Default, PartialEq, Eq)]
#[repr(C)]
struct FileId {
    volume_serial_number: u64,
    file_id: [u8; 16],
}

#[cfg(windows)]
fn open_for_identity(path: &Path) -> io::Result<fs::File> {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_READ_ATTRIBUTES: u32 = 0x80;
    // The default share mode allows reading, writing and renaming while the handle is held.
    fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES)
        .open(path)
}

#[cfg(windows)]
fn file_id(file: &fs::File) -> io::Result<FileId> {
    use std::{ffi::c_void, os::windows::io::AsRawHandle};

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetFileInformationByHandleEx(
            file: *mut c_void,
            class: i32,
            info: *mut c_void,
            size: u32,
        ) -> i32;
    }

    const FILE_ID_INFO_CLASS: i32 = 18;
    let mut id = FileId::default();
    // SAFETY: file is a live Windows handle and id is a writable FILE_ID_INFO buffer.
    let success = unsafe {
        GetFileInformationByHandleEx(
            file.as_raw_handle(),
            FILE_ID_INFO_CLASS,
            (&raw mut id).cast(),
            size_of::<FileId>() as u32,
        )
    };
    if success == 0 {
        return Err(io::Error::last_os_error());
    }
    if id.file_id == [0; 16] {
        return Err(io::Error::other(
            "The file system did not provide a file identifier",
        ));
    }
    Ok(id)
}

#[cfg(not(windows))]
fn open_for_identity(path: &Path) -> io::Result<fs::File> {
    fs::File::open(path)
}

#[cfg(unix)]
type FileId = (u64, u64);

#[cfg(unix)]
fn file_id(file: &fs::File) -> io::Result<FileId> {
    use std::os::unix::fs::MetadataExt;

    let metadata = file.metadata()?;
    Ok((metadata.dev(), metadata.ino()))
}

#[cfg(not(any(windows, unix)))]
type FileId = ();

#[cfg(not(any(windows, unix)))]
fn file_id(_file: &fs::File) -> io::Result<FileId> {
    Err(io::Error::other(
        "The platform does not provide a file identifier",
    ))
}

/// Renames the diagnosed catalog and any SQLite sidecars without opening the database.
pub fn set_aside(
    path: &Path,
    date: &str,
    expected: &CatalogIdentity,
) -> Result<PathBuf, CatalogError> {
    if date.is_empty()
        || !date
            .bytes()
            .all(|byte| byte.is_ascii_digit() || byte == b'-')
    {
        return Err(CatalogError::InvalidDate);
    }
    if !file_entry_exists(path)? {
        return Err(CatalogError::NoFile);
    }
    #[cfg(windows)]
    let _lock = writer::open_lock(path)?;
    let current = CatalogIdentity::read(path)?;
    if current.id != expected.id {
        return Err(CatalogError::SetAside(
            "The catalog file has changed since it was checked".into(),
        ));
    }

    let stem = path
        .file_stem()
        .ok_or_else(|| CatalogError::SetAside("The catalog path has no file name".into()))?;
    let mut renamed_stem = stem.to_os_string();
    renamed_stem.push(format!("-damaged-{date}"));
    let mut number = 1_u64;
    let target = loop {
        let mut name = renamed_stem.clone();
        if number > 1 {
            name.push(format!("-{number}"));
        }
        if let Some(extension) = path.extension() {
            name.push(".");
            name.push(extension);
        }
        let candidate = path.with_file_name(name);
        if !target_name_taken(&candidate)? {
            break candidate;
        }
        number = number
            .checked_add(1)
            .ok_or_else(|| CatalogError::SetAside("No unused name was found".into()))?;
    };

    let mut moves = vec![(path.to_path_buf(), target.clone())];
    for suffix in ["-wal", "-shm"] {
        let source = with_suffix(path, suffix);
        if file_entry_exists(&source)? {
            moves.push((source, with_suffix(&target, suffix)));
        }
    }

    let mut renamed: Vec<(&Path, &Path)> = Vec::new();
    for (source, destination) in &moves {
        // A file created at the destination after the name check can be replaced by rename.
        if let Err(error) = fs::rename(source, destination) {
            let mut message = error.to_string();
            for (source, destination) in renamed.into_iter().rev() {
                if let Err(error) = fs::rename(destination, source) {
                    message.push_str(&format!(
                        "; the file {} could not be renamed back: {error}",
                        destination.display()
                    ));
                }
            }
            return Err(CatalogError::SetAside(message));
        }
        renamed.push((source, destination));
    }
    if !schema::is_thumbnail_name(path) {
        let _ = remove_thumbnail_files(&thumbnails_path(path));
    }
    Ok(target)
}

fn target_name_taken(path: &Path) -> Result<bool, CatalogError> {
    Ok(file_entry_exists(path)?
        || file_entry_exists(&with_suffix(path, "-wal"))?
        || file_entry_exists(&with_suffix(path, "-shm"))?)
}

fn file_entry_exists(path: &Path) -> Result<bool, CatalogError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(CatalogError::SetAside(error.to_string())),
    }
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_os_string();
    name.push(suffix);
    PathBuf::from(name)
}

/// A failure to open, migrate, read, write or set aside the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    NewerSchema { found: i64, supported: i64 },
    NotACatalog,
    Damaged(String),
    OlderSchema { found: i64, supported: i64 },
    MigrationFailed { from: i64, to: i64, message: String },
    Sqlite(String),
    Thumbnails(String),
    Thread(String),
    Closed,
    InvalidRecord(String),
    NestedRoot { path: String },
    FolderNotInCatalog { path: String },
    FolderHeld { path: String },
    FolderOutsideRoots { path: String },
    VolumeNotInCatalog,
    VolumeHeld,
    InUse,
    Lock(String),
    NoFile,
    SetAside(String),
    InvalidDate,
    Stopped,
}

impl fmt::Display for CatalogError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NewerSchema { found, supported } => write!(
                formatter,
                "The catalog uses schema {found}, but RawStride supports up to {supported}."
            ),
            Self::NotACatalog => write!(formatter, "The file is not a RawStride catalog."),
            Self::Damaged(message) => {
                write!(formatter, "SQLite could not read the file: {message}.")
            }
            Self::OlderSchema { found, supported } => write!(
                formatter,
                "The catalog schema must be migrated from {found} to {supported} before it can be read."
            ),
            Self::MigrationFailed { from, to, message } => write!(
                formatter,
                "Migration of catalog schema {from} to {to} failed: {message}."
            ),
            Self::Sqlite(message) => write!(formatter, "SQLite reported an error: {message}."),
            Self::Thumbnails(message) => {
                write!(
                    formatter,
                    "Could not access the catalog's thumbnails: {message}."
                )
            }
            Self::Thread(message) => {
                write!(
                    formatter,
                    "Could not start the catalog writer thread: {message}."
                )
            }
            Self::Closed => write!(formatter, "The catalog writer is closed."),
            Self::InvalidRecord(field) => {
                write!(formatter, "The catalog record has an empty {field} field.")
            }
            Self::NestedRoot { path } => {
                write!(formatter, "{path} lies inside a catalog folder already.")
            }
            Self::FolderNotInCatalog { path } => {
                write!(formatter, "{} is not in the catalog.", display_folder(path))
            }
            Self::FolderHeld { path } => {
                write!(
                    formatter,
                    "The catalog already holds {}.",
                    display_folder(path)
                )
            }
            Self::FolderOutsideRoots { path } => {
                write!(
                    formatter,
                    "{} lies outside the catalog folders.",
                    display_folder(path)
                )
            }
            Self::VolumeNotInCatalog => {
                write!(formatter, "The disk is not in the catalog.")
            }
            Self::VolumeHeld => write!(
                formatter,
                "The catalog already holds images or folders of the new disk."
            ),
            Self::InUse => write!(
                formatter,
                "The catalog is in use by another RawStride window."
            ),
            Self::Lock(message) => {
                write!(
                    formatter,
                    "Could not open the catalog's lock file: {message}."
                )
            }
            Self::NoFile => write!(formatter, "The catalog file does not exist."),
            Self::SetAside(message) => {
                write!(formatter, "Could not rename the catalog file: {message}.")
            }
            Self::InvalidDate => {
                write!(
                    formatter,
                    "The date for the renamed catalog file is not valid."
                )
            }
            Self::Stopped => write!(formatter, "Reading the catalog was stopped."),
        }
    }
}

impl std::error::Error for CatalogError {}

fn display_folder(path: &str) -> &str {
    if path.is_empty() { "\\" } else { path }
}

fn from_sqlite(error: rusqlite::Error) -> CatalogError {
    match error {
        rusqlite::Error::SqliteFailure(failure, message) => {
            let message = message.unwrap_or_else(|| failure.to_string());
            match failure.code {
                rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt => {
                    CatalogError::Damaged(message)
                }
                rusqlite::ErrorCode::OperationInterrupted => CatalogError::Stopped,
                _ => CatalogError::Sqlite(message),
            }
        }
        error => CatalogError::Sqlite(error.to_string()),
    }
}

fn check_version(found: i64, supported: i64, writer: bool) -> Result<(), CatalogError> {
    if found <= 0 {
        Err(CatalogError::NotACatalog)
    } else if found > supported {
        Err(CatalogError::NewerSchema { found, supported })
    } else if !writer && found < supported {
        Err(CatalogError::OlderSchema { found, supported })
    } else {
        Ok(())
    }
}
