//! The SQLite catalog.
//!
//! Validates SQLite files and migrates older catalogs in a transaction.
//! The writer thread applies batches atomically. Read-only connections
//! query committed snapshots and search indexed image metadata.
//!
//! The catalog is an index: XMP sidecars remain the portable source of truth
//! for user-facing metadata.

use std::{fmt, path::PathBuf};

mod reader;
mod record;
mod schema;
mod writer;

pub use reader::Reader;
pub use record::{Change, ImageRecord, WriteReport};
pub use schema::SCHEMA_VERSION;
pub use writer::Writer;

#[cfg(test)]
mod tests;

/// Returns the catalog path beside the settings file in local app data.
pub fn default_path() -> Option<PathBuf> {
    std::env::var_os("LOCALAPPDATA")
        .filter(|data| !data.is_empty())
        .map(|data| PathBuf::from(data).join("RawStride").join("catalog.sqlite"))
}

/// A failure to open, migrate, read or write the catalog.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CatalogError {
    NewerSchema { found: i64, supported: i64 },
    NotACatalog,
    Damaged(String),
    OlderSchema { found: i64, supported: i64 },
    MigrationFailed { from: i64, to: i64, message: String },
    Sqlite(String),
    Thread(String),
    Closed,
    InvalidRecord(String),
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
        }
    }
}

impl std::error::Error for CatalogError {}

fn from_sqlite(error: rusqlite::Error) -> CatalogError {
    match error {
        rusqlite::Error::SqliteFailure(failure, message) => {
            let message = message.unwrap_or_else(|| failure.to_string());
            match failure.code {
                rusqlite::ErrorCode::NotADatabase | rusqlite::ErrorCode::DatabaseCorrupt => {
                    CatalogError::Damaged(message)
                }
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
