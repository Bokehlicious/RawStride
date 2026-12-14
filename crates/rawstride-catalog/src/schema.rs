use std::{fmt::Write as _, path::Path};

use rusqlite::{
    Connection, ErrorCode, OpenFlags, OptionalExtension, Row, Rows, Transaction,
    TransactionBehavior, config::DbConfig, fallible_streaming_iterator::FallibleStreamingIterator,
    ffi::SQLITE_ERROR,
};

use crate::{
    CatalogError, LanguageField, check_version, from_sqlite,
    reader::{IMAGE_SELECT, read_image},
    writer::{INSERT_VALUE, store_values},
};

/// The latest catalog schema this build supports.
pub const SCHEMA_VERSION: i64 = 6;

const THUMBNAILS_VERSION: i64 = 1;
pub(crate) const THUMBNAILS_NAME: &str = "thumbnails.sqlite";

pub(crate) const THUMBNAIL_MATCH: &str =
    "t.image_id = i.id AND t.size = i.size AND t.mtime = i.mtime
     AND t.orientation IS i.orientation";

pub(crate) fn is_thumbnail_name(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name.eq_ignore_ascii_case(THUMBNAILS_NAME))
}

pub(crate) enum ThumbsOpenError {
    Damaged(CatalogError),
    Unavailable(CatalogError),
}

impl ThumbsOpenError {
    pub(crate) fn damaged(error: impl ToString) -> Self {
        Self::Damaged(thumbnails_error(error))
    }

    pub(crate) fn unavailable(error: impl ToString) -> Self {
        Self::Unavailable(thumbnails_error(error))
    }

    pub(crate) fn into_catalog_error(self) -> CatalogError {
        match self {
            Self::Damaged(error) | Self::Unavailable(error) => error,
        }
    }
}

pub(crate) fn attach_thumbnails(
    connection: &Connection,
    path: &Path,
    read_only: bool,
) -> Result<(), CatalogError> {
    attach_thumbnails_classified(connection, path, read_only)
        .map_err(ThumbsOpenError::into_catalog_error)
}

pub(crate) fn attach_thumbnails_classified(
    connection: &Connection,
    path: &Path,
    read_only: bool,
) -> Result<(), ThumbsOpenError> {
    let path = std::path::absolute(path).map_err(ThumbsOpenError::unavailable)?;
    let path = path
        .to_str()
        .ok_or_else(|| ThumbsOpenError::unavailable("Path is not UTF-8"))?;
    let mut uri = String::from("file:");
    // Encode separators too, so Windows network and verbatim paths have no URI authority.
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            uri.push(char::from(byte));
        } else {
            write!(uri, "%{byte:02X}").map_err(ThumbsOpenError::unavailable)?;
        }
    }
    uri.push_str(if read_only { "?mode=ro" } else { "?mode=rwc" });
    connection
        .execute("ATTACH DATABASE ?1 AS thumbs", [uri])
        .map_err(|error| match error.sqlite_error_code() {
            Some(ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt) => {
                ThumbsOpenError::damaged(error)
            }
            _ => ThumbsOpenError::unavailable(error),
        })?;
    Ok(())
}

pub(crate) fn detach_thumbnails(connection: &Connection) -> Result<(), CatalogError> {
    connection
        .execute_batch("DETACH DATABASE thumbs")
        .map_err(thumbnails_error)
}

pub(crate) fn check_thumbnails(connection: &Connection, create: bool) -> Result<(), CatalogError> {
    check_thumbnails_classified(connection, create).map_err(ThumbsOpenError::into_catalog_error)
}

pub(crate) fn check_thumbnails_classified(
    connection: &Connection,
    create: bool,
) -> Result<(), ThumbsOpenError> {
    let version: i64 = connection
        .query_row("PRAGMA thumbs.user_version", [], |row| row.get(0))
        .map_err(ThumbsOpenError::unavailable)?;
    if create && version == 0 {
        let empty: bool = connection
            .query_row(
                "SELECT NOT EXISTS (SELECT 1 FROM thumbs.sqlite_schema)",
                [],
                |row| row.get(0),
            )
            .map_err(ThumbsOpenError::unavailable)?;
        if empty {
            connection
                .execute_batch(&format!(
                    "BEGIN;
                 CREATE TABLE thumbs.thumbnails (
                    image_id INTEGER PRIMARY KEY,
                    size INTEGER NOT NULL,
                    mtime INTEGER NOT NULL,
                    orientation INTEGER,
                    jpeg BLOB
                 );
                 PRAGMA thumbs.user_version = {THUMBNAILS_VERSION};
                 COMMIT;"
                ))
                .map_err(|error| {
                    let _ = connection.execute_batch("ROLLBACK");
                    ThumbsOpenError::unavailable(error)
                })?;
            return Ok(());
        }
    }
    if version != THUMBNAILS_VERSION {
        return Err(ThumbsOpenError::damaged(format!(
            "Unexpected schema version {version}"
        )));
    }
    let table = connection
        .query_row(
            "SELECT 1 FROM thumbs.sqlite_schema WHERE name = 'thumbnails' AND type = 'table'",
            [],
            |_| Ok(()),
        )
        .optional()
        .map_err(ThumbsOpenError::unavailable)?;
    if table.is_none() {
        return Err(ThumbsOpenError::damaged("The thumbnails table is missing"));
    }
    connection
        .prepare("SELECT image_id, size, mtime, orientation, jpeg FROM thumbs.thumbnails LIMIT 0")
        .map_err(|error| match &error {
            rusqlite::Error::SqliteFailure(code, _)
            | rusqlite::Error::SqlInputError { error: code, .. }
                if code.extended_code == SQLITE_ERROR
                    || matches!(
                        code.code,
                        ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt
                    ) =>
            {
                ThumbsOpenError::damaged(error)
            }
            _ => ThumbsOpenError::unavailable(error),
        })?;
    Ok(())
}

pub(crate) fn thumbnails_error(error: impl ToString) -> CatalogError {
    CatalogError::Thumbnails(error.to_string())
}

const APPLICATION_ID: i64 = 0x52535443; // RSTC
const NO_CHECKPOINT_ON_CLOSE: DbConfig = DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE;

pub(crate) const MIGRATIONS: &[&str] = &[
    r"
PRAGMA application_id = 0x52535443;
CREATE TABLE volumes (
  id INTEGER PRIMARY KEY,
  volume_key TEXT NOT NULL UNIQUE,      -- the volume's serial or GUID (K2)
  label TEXT,
  last_letter TEXT,
  last_seen INTEGER                     -- seconds since 1970-01-01 UTC
);
CREATE TABLE roots (
  id INTEGER PRIMARY KEY,
  volume_id INTEGER NOT NULL REFERENCES volumes(id) ON DELETE CASCADE,
  path TEXT NOT NULL,                   -- from the volume's root, backslash separated, no drive
  UNIQUE (volume_id, path)
);
CREATE TABLE folders (
  id INTEGER PRIMARY KEY,
  volume_id INTEGER NOT NULL REFERENCES volumes(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  UNIQUE (volume_id, path)
);
CREATE TABLE images (
  id INTEGER PRIMARY KEY,
  folder_id INTEGER NOT NULL REFERENCES folders(id) ON DELETE CASCADE,
  file_name TEXT NOT NULL,
  size INTEGER NOT NULL,
  mtime INTEGER NOT NULL,               -- nanoseconds since 1970-01-01 UTC
  missing INTEGER NOT NULL DEFAULT 0 CHECK (missing IN (0, 1)),
  file_type TEXT,
  stars INTEGER CHECK (stars BETWEEN -1 AND 5 AND stars <> 0),
                                        -- 1-5, -1 rejected, NULL unrated
  label TEXT,
  capture_time INTEGER,                 -- seconds since 1970-01-01 00:00:00, no time zone
  camera TEXT,
  lens TEXT,
  focal_length REAL,
  aperture REAL,
  exposure_time REAL,                   -- seconds
  iso REAL,
  title TEXT,
  headline TEXT,
  description TEXT,
  copyright_notice TEXT,
  city TEXT,
  country TEXT,
  location TEXT,                        -- IPTC Sublocation
  latitude REAL CHECK (latitude BETWEEN -90 AND 90),
  longitude REAL CHECK (longitude BETWEEN -180 AND 180),
  UNIQUE (folder_id, file_name)
);
CREATE TABLE keywords (
  id INTEGER PRIMARY KEY,
  text TEXT NOT NULL UNIQUE             -- as written in the file
);
CREATE TABLE image_keywords (
  image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
  keyword_id INTEGER NOT NULL REFERENCES keywords(id),
  PRIMARY KEY (image_id, keyword_id)
) WITHOUT ROWID;
CREATE TABLE image_texts (              -- the list fields other than keywords
  image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
  field TEXT NOT NULL CHECK (field IN ('person_shown', 'creator')),
  position INTEGER NOT NULL,
  text TEXT NOT NULL,
  PRIMARY KEY (image_id, field, position)
) WITHOUT ROWID;
CREATE INDEX images_stars ON images(stars);
CREATE INDEX images_capture_time ON images(capture_time);
CREATE INDEX image_keywords_keyword ON image_keywords(keyword_id);
CREATE VIRTUAL TABLE search USING fts5(text, tokenize = 'trigram case_sensitive 1');
",
    r"
ALTER TABLE images ADD COLUMN sidecar_size INTEGER;
ALTER TABLE images ADD COLUMN sidecar_mtime INTEGER; -- nanoseconds since 1970-01-01 UTC
ALTER TABLE images ADD COLUMN unreadable INTEGER NOT NULL DEFAULT 0 CHECK (unreadable IN (0, 1));
CREATE TABLE image_languages (
  image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
  field TEXT NOT NULL CHECK (field IN ('title', 'description', 'copyright_notice')),
  position INTEGER NOT NULL,
  text TEXT NOT NULL,
  PRIMARY KEY (image_id, field, position)
) WITHOUT ROWID;
",
    r"
ALTER TABLE images ADD COLUMN orientation INTEGER CHECK (orientation BETWEEN 1 AND 8);
                                      -- XMP tiff:Orientation, NULL absent or not read
ALTER TABLE images ADD COLUMN xmp_capture_time TEXT;
                                      -- XMP exif:DateTimeOriginal, NULL absent or not read
CREATE TABLE image_values (
  image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
  field TEXT NOT NULL CHECK (field IN ('file_name', 'file_type', 'camera', 'lens', 'title',
    'headline', 'description', 'keywords', 'person_shown', 'creator', 'copyright_notice',
    'city', 'country', 'location')),
  position INTEGER NOT NULL,
  text TEXT NOT NULL,                 -- as written, trimmed
  normalized TEXT NOT NULL,           -- rawstride_core::normalized_text(text)
  PRIMARY KEY (image_id, field, position)
) WITHOUT ROWID;
",
    r"
CREATE TABLE last_import (
  image_id INTEGER PRIMARY KEY REFERENCES images(id) ON DELETE CASCADE
);
CREATE TABLE last_import_number (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  number INTEGER NOT NULL
);
",
    // Re-read positions in the new source order (ADR 0028 L1-Q3). The `changed` check
    // in catalog_scan.rs treats a stamp with only one of sidecar_size and sidecar_mtime
    // as changed and reads the image at the next check.
    "UPDATE images SET sidecar_size = 0, sidecar_mtime = NULL WHERE latitude IS NOT NULL;",
    // Keep editor links and export names (ADR 0030 §5.9, K-Q134). Existing images keep
    // preserved_name NULL. T563 and T564 arrange to re-read only exports whose value
    // was never read. The export index supports K8b's same-folder lookup by file name.
    r"
ALTER TABLE images ADD COLUMN preserved_name TEXT;
                          -- XMP xmpMM:PreservedFileName, NULL unknown, '' read and absent
ALTER TABLE roots ADD COLUMN link_profiles TEXT;
                          -- profiles used for the last link count, NULL never counted
CREATE TABLE editor_links (
  image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
  position INTEGER NOT NULL CHECK (position >= 0),
  program TEXT NOT NULL,
  edit_file TEXT,          -- relative to the image's folder, '\' separated
  edit_mtime INTEGER,      -- nanoseconds since 1970-01-01 UTC, NULL unknown
  export_file TEXT,        -- relative to the image's folder, '\' separated
  export_mtime INTEGER,    -- nanoseconds since 1970-01-01 UTC, NULL unknown
  CHECK (edit_file IS NOT NULL OR export_file IS NOT NULL),
  PRIMARY KEY (image_id, position)
) WITHOUT ROWID;
CREATE INDEX editor_links_export ON editor_links(export_file);
",
];

// Match the candidate folder f.path against a SQL root path expression on the same volume.
// Use byte lengths for the prefix, including the separator, and match case exactly.
pub(crate) fn path_under_root(root: &str) -> String {
    format!(
        r"({root} = '' OR f.path = {root} OR
            substr(CAST(f.path AS BLOB), 1, length(CAST({root} || '\' AS BLOB))) =
                CAST({root} || '\' AS BLOB))"
    )
}

pub(crate) fn open_write(path: &Path) -> Result<Connection, CatalogError> {
    let mut connection = open_writer_connection(path)?;
    {
        // Setting the cache reads the schema. Hold a read-only probe through that read so
        // SQLite cannot recover a hot rollback journal on the writer connection.
        let mut reader = open_read_only(path)?;
        let _probe = checked_probe(&mut reader, SCHEMA_VERSION)?;
        connection
            .pragma_update(None, "cache_size", -262_144)
            .map_err(from_sqlite)?;
    }
    migrate_with(&mut connection, MIGRATIONS, &fill_values)?;
    configure_writer(&connection)?;
    connection
        .set_db_config(NO_CHECKPOINT_ON_CLOSE, false)
        .map_err(from_sqlite)?;
    Ok(connection)
}

fn fill_values(transaction: &Transaction<'_>, version: i64) -> Result<(), CatalogError> {
    if version != 3 {
        return Ok(());
    }
    backfill_values(transaction)?;
    transaction
        .execute_batch("CREATE INDEX image_values_field ON image_values(field, normalized);")
        .map_err(from_sqlite)
}

fn backfill_values(transaction: &Transaction<'_>) -> Result<(), CatalogError> {
    let mut images = transaction
        .prepare(&format!("{IMAGE_SELECT} ORDER BY i.id"))
        .map_err(from_sqlite)?;
    let rows = images.query_map([], read_image).map_err(from_sqlite)?;
    let mut keywords = transaction
        .prepare(
            "SELECT ik.image_id, k.text FROM image_keywords AS ik
             JOIN keywords AS k ON k.id = ik.keyword_id
             ORDER BY ik.image_id, k.text COLLATE BINARY",
        )
        .map_err(from_sqlite)?;
    let mut texts = transaction
        .prepare(
            "SELECT image_id, field = 'creator', text FROM image_texts
             WHERE field IN ('person_shown', 'creator')
             ORDER BY image_id, field, position",
        )
        .map_err(from_sqlite)?;
    let mut languages = transaction
        .prepare(
            "SELECT image_id, CASE field WHEN ?1 THEN 0 WHEN ?2 THEN 1 ELSE 2 END AS field_order,
                    text FROM image_languages WHERE field IN (?1, ?2, ?3)
             ORDER BY image_id, field_order, position",
        )
        .map_err(from_sqlite)?;
    let mut keywords = keywords.query([]).map_err(from_sqlite)?;
    let mut texts = texts.query([]).map_err(from_sqlite)?;
    let mut languages = languages
        .query(LanguageField::ALL.map(LanguageField::as_str))
        .map_err(from_sqlite)?;
    for list in [&mut keywords, &mut texts, &mut languages] {
        list.advance().map_err(from_sqlite)?;
    }

    let mut insert = transaction.prepare(INSERT_VALUE).map_err(from_sqlite)?;
    for row in rows {
        let (id, mut record) = row.map_err(from_sqlite)?;
        visit_list_rows(&mut keywords, id, |row| {
            record.keywords.push(row.get(1)?);
            Ok(())
        })?;
        visit_list_rows(&mut texts, id, |row| {
            let values = if row.get(1)? {
                &mut record.creators
            } else {
                &mut record.person_shown
            };
            values.push(row.get(2)?);
            Ok(())
        })?;
        visit_list_rows(&mut languages, id, |row| {
            let field_order: u8 = row.get(1)?;
            let field = LanguageField::ALL
                .get(usize::from(field_order))
                .ok_or(rusqlite::Error::InvalidQuery)?;
            record.other_languages.push((*field, row.get(2)?));
            Ok(())
        })?;
        store_values(&mut insert, id, &record)?;
    }
    Ok(())
}

// Each cursor stays on its first row for a later image until the image scan catches up.
fn visit_list_rows(
    rows: &mut Rows<'_>,
    image_id: i64,
    mut visit: impl FnMut(&Row<'_>) -> rusqlite::Result<()>,
) -> Result<(), CatalogError> {
    while let Some(row) = rows.get() {
        let list_image_id: i64 = row.get(0).map_err(from_sqlite)?;
        if list_image_id > image_id {
            break;
        }
        if list_image_id == image_id {
            visit(row).map_err(from_sqlite)?;
        }
        rows.advance().map_err(from_sqlite)?;
    }
    Ok(())
}

fn open_writer_connection(path: &Path) -> Result<Connection, CatalogError> {
    let connection = Connection::open(path).map_err(from_sqlite)?;
    // Closing a rejected WAL database must not checkpoint its data into the main file.
    connection
        .set_db_config(NO_CHECKPOINT_ON_CLOSE, true)
        .map_err(from_sqlite)?;
    Ok(connection)
}

fn configure_writer(connection: &Connection) -> Result<(), CatalogError> {
    configure_connection(connection)?;
    connection
        .execute_batch("PRAGMA synchronous = NORMAL")
        .map_err(from_sqlite)
}

fn enable_wal(connection: &Connection) -> Result<(), CatalogError> {
    let mode: String = connection
        .query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0))
        .map_err(from_sqlite)?;
    if mode != "wal" {
        return Err(CatalogError::Sqlite(format!(
            "journal mode is {mode}, not wal"
        )));
    }

    Ok(())
}

pub(crate) fn open_read(path: &Path) -> Result<Connection, CatalogError> {
    let connection = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_URI,
    )
    .map_err(from_sqlite)?;
    check_catalog(&connection, SCHEMA_VERSION, false)?;
    configure_connection(&connection)?;
    Ok(connection)
}

fn open_read_only(path: &Path) -> Result<Connection, CatalogError> {
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(from_sqlite)
}

fn configure_connection(connection: &Connection) -> Result<(), CatalogError> {
    connection
        .execute_batch("PRAGMA foreign_keys = ON; PRAGMA cache_size = -32768")
        .map_err(from_sqlite)
}

pub(super) fn check_catalog(
    connection: &Connection,
    supported: i64,
    writer: bool,
) -> Result<i64, CatalogError> {
    let application_id: i64 = connection
        .pragma_query_value(None, "application_id", |row| row.get(0))
        .map_err(from_sqlite)?;
    let version = user_version(connection).map_err(from_sqlite)?;
    if application_id == APPLICATION_ID {
        check_version(version, supported, writer)?;
        return Ok(version);
    }
    if writer && application_id == 0 && version == 0 {
        let empty = connection
            .query_row(
                "SELECT NOT EXISTS (SELECT 1 FROM sqlite_schema)",
                [],
                |row| row.get(0),
            )
            .map_err(from_sqlite)?;
        if empty {
            return Ok(version);
        }
    }
    Err(CatalogError::NotACatalog)
}

fn user_version(connection: &Connection) -> rusqlite::Result<i64> {
    connection.pragma_query_value(None, "user_version", |row| row.get(0))
}

pub(super) fn checked_probe(
    reader: &mut Connection,
    supported: i64,
) -> Result<(Transaction<'_>, i64), CatalogError> {
    // Keep the shared lock through the writer's first read and acquisition of
    // its write lock. In rollback mode this prevents another SQLite connection
    // from spilling pages and leaving a hot journal between the two checks.
    let probe = reader
        .transaction_with_behavior(TransactionBehavior::Deferred)
        .map_err(from_sqlite)?;
    let version = check_catalog(&probe, supported, true)?;
    Ok((probe, version))
}

pub(super) fn begin_checked<'a>(
    connection: &'a mut Connection,
    (probe, from): (Transaction<'_>, i64),
    to: i64,
) -> Result<(Transaction<'a>, i64), CatalogError> {
    let transaction = connection
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(|error| migration_failed(from, to, error.to_string()))?;
    drop(probe);
    let version = check_catalog(&transaction, to, true)?;
    Ok((transaction, version))
}

fn migration_failed(from: i64, to: i64, message: String) -> CatalogError {
    CatalogError::MigrationFailed { from, to, message }
}

fn journal_mode(connection: &Connection) -> Result<String, CatalogError> {
    connection
        .pragma_query_value(None, "journal_mode", |row| row.get(0))
        .map_err(from_sqlite)
}

fn prepare_wal(
    path: &Path,
    probe: (Transaction<'_>, i64),
    supported: i64,
) -> Result<(), CatalogError> {
    // Exclusive locking mode retains the reserved lock when the empty
    // transaction commits, so WAL activation cannot race another writer.
    // Use a separate connection to release that lock by closing it afterwards.
    let mut connection = open_writer_connection(path)?;
    connection
        .query_row("PRAGMA locking_mode = EXCLUSIVE", [], |row| {
            row.get::<_, String>(0)
        })
        .map_err(from_sqlite)?;
    let (transaction, _) = begin_checked(&mut connection, probe, supported)?;
    transaction.commit().map_err(from_sqlite)?;
    enable_wal(&connection)
}

pub(crate) fn migrate_with(
    connection: &mut Connection,
    migrations: &[&str],
    after: &dyn Fn(&Transaction<'_>, i64) -> Result<(), CatalogError>,
) -> Result<(), CatalogError> {
    let to = migrations.len() as i64;
    let path = connection
        .path()
        .ok_or_else(|| CatalogError::Sqlite("catalog connection has no file path".into()))?;
    let path = Path::new(path);
    let mut reader = open_read_only(path)?;
    let mut probe = checked_probe(&mut reader, to)?;
    if journal_mode(&probe.0)? != "wal" {
        prepare_wal(path, probe, to)?;
        probe = checked_probe(&mut reader, to)?;
    }

    let (transaction, from) = begin_checked(connection, probe, to)?;
    let mode = journal_mode(&transaction)?;
    if mode != "wal" {
        return Err(CatalogError::Sqlite(format!(
            "journal mode is {mode}, not wal"
        )));
    }
    let start =
        usize::try_from(from).map_err(|error| migration_failed(from, to, error.to_string()))?;
    let migration_error = |error: rusqlite::Error| migration_failed(from, to, error.to_string());
    for (index, sql) in migrations.iter().enumerate().skip(start) {
        transaction.execute_batch(sql).map_err(migration_error)?;
        let version = index as i64 + 1;
        after(&transaction, version)
            .map_err(|error| migration_failed(from, to, error.to_string()))?;
        transaction
            .execute_batch(&format!("PRAGMA user_version = {version}"))
            .map_err(migration_error)?;
    }
    transaction.commit().map_err(migration_error)
}
