use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, Sender},
    thread::{self, JoinHandle},
    time::{SystemTime, UNIX_EPOCH},
};

#[cfg(windows)]
use std::{
    fs::{File, OpenOptions},
    os::windows::fs::OpenOptionsExt,
};

use rawstride_core::normalized_text;
use rusqlite::{Connection, ErrorCode, OptionalExtension, Statement, named_params, params};

use crate::{
    CatalogError, CatalogIdentity, Change, EditorLink, ImageRecord, LanguageField, WriteReport,
    from_sqlite, remove_thumbnail_files,
    schema::{
        ThumbsOpenError, attach_thumbnails_classified, check_thumbnails_classified,
        detach_thumbnails, is_thumbnail_name, open_write, path_under_root, thumbnails_error,
    },
    thumbnails_path,
};

#[cfg(windows)]
pub(crate) fn open_lock(path: &Path) -> Result<File, CatalogError> {
    let name = path
        .file_name()
        .ok_or_else(|| CatalogError::Lock("The catalog path has no file name".into()))?;
    let mut name = name.to_os_string();
    name.push(".lock");
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .share_mode(0)
        .open(path.with_file_name(name))
        .map_err(|error| {
            if error.raw_os_error() == Some(32) {
                CatalogError::InUse
            } else {
                CatalogError::Lock(error.to_string())
            }
        })
}

struct Batch {
    changes: Vec<Change>,
    reply: Sender<Result<WriteReport, CatalogError>>,
}

/// Queues atomic catalog batches for a dedicated writer thread.
#[derive(Debug)]
pub struct Writer {
    sender: Option<Sender<Batch>>,
    thread: Option<JoinHandle<()>>,
    // Dropped after shutdown has joined the writer thread.
    #[cfg(windows)]
    _lock: File,
}

impl Writer {
    pub fn start(path: &Path) -> Result<Self, CatalogError> {
        Self::start_with_recovery(path).map_err(|(error, _)| error)
    }

    /// Returns the open error and, for a recoverable diagnosis, the file identity captured
    /// before releasing the writer lock. Without an identity the file cannot be set aside.
    pub fn start_with_recovery(
        path: &Path,
    ) -> Result<Self, (CatalogError, Option<CatalogIdentity>)> {
        // Outside Windows there is no share mode, so no lock file is opened.
        #[cfg(windows)]
        let lock = open_lock(path).map_err(|error| (error, None))?;
        let mut connection = open_write(path).map_err(|error| {
            let identity = match error {
                CatalogError::Damaged(_)
                | CatalogError::NotACatalog
                | CatalogError::MigrationFailed { .. } => CatalogIdentity::read(path).ok(),
                _ => None,
            };
            (error, identity)
        })?;
        let mut thumbnails = ThumbnailCache::open(&connection, path);
        let (sender, receiver) = mpsc::channel::<Batch>();
        let thread = thread::Builder::new()
            .name("catalog-writer".into())
            .spawn(move || {
                for Batch { changes, reply } in receiver {
                    let result = apply_batch(&mut connection, &mut thumbnails, changes);
                    thumbnails.recover(&connection);
                    let _ = reply.send(result);
                }
            })
            .map_err(|error| (CatalogError::Thread(error.to_string()), None))?;
        Ok(Self {
            sender: Some(sender),
            thread: Some(thread),
            #[cfg(windows)]
            _lock: lock,
        })
    }

    /// Queues a batch and returns its reply channel. A disconnected reply means
    /// the writer closed before it could report the outcome.
    pub fn write(
        &self,
        changes: Vec<Change>,
    ) -> Result<Receiver<Result<WriteReport, CatalogError>>, CatalogError> {
        let sender = self.sender.as_ref().ok_or(CatalogError::Closed)?;
        let (reply, receiver) = mpsc::channel();
        sender
            .send(Batch { changes, reply })
            .map_err(|_| CatalogError::Closed)?;
        Ok(receiver)
    }

    /// Waits for queued batches and joins the writer thread.
    pub fn close(mut self) -> Result<(), CatalogError> {
        self.shutdown()
    }

    fn shutdown(&mut self) -> Result<(), CatalogError> {
        // Disconnect the queue so the thread can finish after draining it.
        drop(self.sender.take());
        if let Some(thread) = self.thread.take() {
            thread.join().map_err(|_| CatalogError::Closed)?;
        }
        Ok(())
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

struct ThumbnailCache {
    path: PathBuf,
    available: Result<(), CatalogError>,
    corrupt: bool,
}

impl ThumbnailCache {
    fn open(connection: &Connection, catalog: &Path) -> Self {
        let path = thumbnails_path(catalog);
        let available = if is_thumbnail_name(catalog) {
            Err(thumbnails_error(
                "The catalog uses the thumbnail cache file name",
            ))
        } else {
            match Self::attach_and_configure(connection, &path) {
                Ok(()) => Ok(()),
                Err(ThumbsOpenError::Damaged(_)) => Self::rebuild(connection, &path),
                Err(ThumbsOpenError::Unavailable(error)) => Err(error),
            }
        };
        Self {
            path,
            available,
            corrupt: false,
        }
    }

    fn attach_and_configure(connection: &Connection, path: &Path) -> Result<(), ThumbsOpenError> {
        attach_thumbnails_classified(connection, path, false)?;
        Self::configure(connection).or_else(|error| {
            detach_thumbnails(connection).map_err(ThumbsOpenError::Unavailable)?;
            Err(error)
        })
    }

    fn configure(connection: &Connection) -> Result<(), ThumbsOpenError> {
        check_thumbnails_classified(connection, true)?;
        let mode: String = connection
            .query_row("PRAGMA thumbs.journal_mode = WAL", [], |row| row.get(0))
            .map_err(ThumbsOpenError::unavailable)?;
        if mode != "wal" {
            return Err(ThumbsOpenError::damaged(format!(
                "Unexpected journal mode {mode}"
            )));
        }
        connection
            .execute_batch("PRAGMA thumbs.synchronous = NORMAL")
            .map_err(ThumbsOpenError::unavailable)
    }

    fn rebuild(connection: &Connection, path: &Path) -> Result<(), CatalogError> {
        remove_thumbnail_files(path).map_err(thumbnails_error)?;
        Self::attach_and_configure(connection, path).map_err(ThumbsOpenError::into_catalog_error)
    }

    fn write_error(&mut self, error: rusqlite::Error) -> CatalogError {
        self.corrupt |= matches!(
            error.sqlite_error_code(),
            Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase)
        );
        thumbnails_error(error)
    }

    fn recover(&mut self, connection: &Connection) {
        if std::mem::take(&mut self.corrupt) {
            self.available =
                detach_thumbnails(connection).and_then(|()| Self::rebuild(connection, &self.path));
        }
    }

    fn remove_images(&mut self, connection: &mut Connection, ids: HashSet<i64>) {
        if ids.is_empty() || self.available.is_err() {
            return;
        }
        // A cache write can roll back a SQLite transaction on errors such as SQLITE_FULL.
        // The catalog's deletes have already committed when this transaction starts.
        let result = (|| {
            let transaction = connection.transaction()?;
            {
                let mut delete =
                    transaction.prepare("DELETE FROM thumbs.thumbnails WHERE image_id = ?1")?;
                for id in ids {
                    delete.execute([id])?;
                }
            }
            transaction.commit()
        })();
        if let Err(error) = result {
            self.write_error(error);
        }
    }
}

fn apply_batch(
    connection: &mut Connection,
    thumbnails: &mut ThumbnailCache,
    changes: Vec<Change>,
) -> Result<WriteReport, CatalogError> {
    let mut report = WriteReport {
        upserted: 0,
        removed: 0,
        roots_removed: 0,
        missing_changed: 0,
    };
    if changes.is_empty() {
        return Ok(report);
    }

    let last_seen = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|duration| i64::try_from(duration.as_secs()).ok());
    // BEGIN IMMEDIATE would take write locks on every attached database.
    let transaction = connection.transaction().map_err(from_sqlite)?;
    if changes
        .iter()
        .any(|change| !matches!(change, Change::SetThumbnail { .. }))
    {
        transaction
            .execute("UPDATE main.images SET missing = missing WHERE 0", [])
            .map_err(from_sqlite)?;
    }
    let mut removed_ids = HashSet::new();
    let mut thumbnail_written = false;
    {
        let mut statements = BatchStatements::prepare(&transaction).map_err(from_sqlite)?;
        for change in changes {
            match change {
                Change::Upsert(record) => {
                    store_record(&mut statements, &record)?;
                    report.upserted += 1;
                }
                Change::SetPreservedName {
                    volume_key,
                    folder,
                    file_name,
                    name,
                } => {
                    validate_volume_key(&volume_key)?;
                    statements
                        .set_preserved_name
                        .execute(params![volume_key, folder, file_name, name])
                        .map_err(from_sqlite)?;
                }
                Change::SetLinks {
                    volume_key,
                    folder,
                    file_name,
                    links,
                } => statements.set_links(&volume_key, &folder, &file_name, &links)?,
                Change::SetRootProfiles {
                    volume_key,
                    path,
                    profiles,
                } => {
                    validate_volume_key(&volume_key)?;
                    statements
                        .set_root_profiles
                        .execute(params![volume_key, path, profiles])
                        .map_err(from_sqlite)?;
                }
                Change::SetThumbnail {
                    volume_key,
                    folder,
                    file_name,
                    size,
                    mtime,
                    orientation,
                    jpeg,
                } => {
                    thumbnails.available.clone()?;
                    let id = transaction.query_row(
                        "INSERT OR REPLACE INTO thumbs.thumbnails (image_id, size, mtime, orientation, jpeg)
                         SELECT i.id, i.size, i.mtime, i.orientation, ?7
                         FROM main.images AS i
                         JOIN main.folders AS f ON f.id = i.folder_id
                         JOIN main.volumes AS v ON v.id = f.volume_id
                         WHERE v.volume_key = ?1 AND f.path = ?2 AND i.file_name = ?3
                           AND i.size = ?4 AND i.mtime = ?5 AND i.orientation IS ?6
                         RETURNING image_id",
                        params![volume_key, folder, file_name, size, mtime, orientation, jpeg],
                        |row| row.get(0),
                    ).optional().map_err(|error| thumbnails.write_error(error))?;
                    if let Some(id) = id {
                        removed_ids.remove(&id);
                        thumbnail_written = true;
                    }
                }
                Change::Remove {
                    volume_key,
                    folder,
                    file_name,
                } => {
                    if let Some(id) =
                        statements.remove_image(&volume_key, &folder, &file_name, false)?
                    {
                        removed_ids.insert(id);
                        report.removed += 1;
                    }
                }
                Change::RemoveMissing {
                    volume_key,
                    folder,
                    file_name,
                } => {
                    validate_volume_key(&volume_key)?;
                    if let Some(id) =
                        statements.remove_image(&volume_key, &folder, &file_name, true)?
                    {
                        removed_ids.insert(id);
                        report.removed += 1;
                    }
                }
                Change::AddRoot {
                    volume_key,
                    label,
                    letter,
                    path,
                } => add_root(&transaction, &volume_key, label, letter, last_seen, path)?,
                Change::SetMissing {
                    volume_key,
                    folder,
                    file_name,
                    missing,
                } => {
                    validate_volume_key(&volume_key)?;
                    report.missing_changed += statements
                        .set_missing
                        .execute(params![volume_key, folder, file_name, missing])
                        .map_err(from_sqlite)?;
                }
                Change::BeginImport { number } => {
                    transaction
                        .execute("DELETE FROM last_import", [])
                        .map_err(from_sqlite)?;
                    transaction
                        .execute(
                            "INSERT INTO last_import_number (id, number) VALUES (1, ?1)
                             ON CONFLICT (id) DO UPDATE SET number = excluded.number",
                            [number],
                        )
                        .map_err(from_sqlite)?;
                }
                Change::AddToLastImport {
                    number,
                    volume_key,
                    folder,
                    file_name,
                } => {
                    validate_volume_key(&volume_key)?;
                    statements
                        .add_to_last_import
                        .execute(params![volume_key, folder, file_name, number])
                        .map_err(from_sqlite)?;
                }
                Change::RemoveRoot { volume_key, path } => {
                    remove_root(
                        &transaction,
                        &volume_key,
                        &path,
                        &mut report,
                        &mut removed_ids,
                    )?;
                }
                Change::RemoveFolder { volume_key, path } => {
                    remove_folder(
                        &transaction,
                        &volume_key,
                        &path,
                        &mut report,
                        &mut removed_ids,
                    )?;
                }
                Change::SeeVolume {
                    volume_key,
                    label,
                    letter,
                } => {
                    validate_volume_key(&volume_key)?;
                    transaction
                        .execute(
                            "UPDATE volumes
                             SET label = COALESCE(?2, label), last_letter = ?3, last_seen = ?4
                             WHERE volume_key = ?1",
                            params![volume_key, label, volume_letter(letter), last_seen],
                        )
                        .map_err(from_sqlite)?;
                }
                Change::MoveFolder {
                    volume_key,
                    from,
                    to,
                } => move_folder(&transaction, &volume_key, &from, &to)?,
                Change::FollowFolderMove {
                    volume_key,
                    from,
                    to,
                } => follow_folder_move(
                    &transaction,
                    &volume_key,
                    &from,
                    &to,
                    &mut report,
                    &mut removed_ids,
                )?,
                Change::MoveVolume {
                    from,
                    to,
                    label,
                    letter,
                } => move_volume(&transaction, &from, &to, label, letter, last_seen)?,
            }
        }
    }
    transaction.commit().map_err(|error| {
        if thumbnail_written {
            thumbnails.write_error(error)
        } else {
            from_sqlite(error)
        }
    })?;
    thumbnails.remove_images(connection, removed_ids);
    Ok(report)
}

fn validate_volume_key(volume_key: &str) -> Result<(), CatalogError> {
    if volume_key.trim().is_empty() {
        return Err(CatalogError::InvalidRecord("volume_key".into()));
    }
    Ok(())
}

fn move_volume(
    connection: &Connection,
    from: &str,
    to: &str,
    label: Option<String>,
    letter: Option<char>,
    last_seen: Option<i64>,
) -> Result<(), CatalogError> {
    validate_volume_key(from)?;
    validate_volume_key(to)?;

    let from_id: Option<i64> = connection
        .query_row(
            "SELECT id FROM volumes WHERE volume_key = ?1",
            [from],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sqlite)?;
    let Some(from_id) = from_id else {
        return Err(CatalogError::VolumeNotInCatalog);
    };
    if from == to {
        return Ok(());
    }

    let to_id: Option<i64> = connection
        .query_row(
            "SELECT id FROM volumes WHERE volume_key = ?1",
            [to],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sqlite)?;
    if let Some(to_id) = to_id {
        let held: bool = connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM roots WHERE volume_id = ?1)
                 OR EXISTS (
                     SELECT 1 FROM images AS i
                     JOIN folders AS f ON f.id = i.folder_id
                     WHERE f.volume_id = ?1
                 )",
                [to_id],
                |row| row.get(0),
            )
            .map_err(from_sqlite)?;
        if held {
            return Err(CatalogError::VolumeHeld);
        }
    }

    if let Some(to_id) = to_id {
        connection
            .execute("DELETE FROM volumes WHERE id = ?1", [to_id])
            .map_err(from_sqlite)?;
    }

    connection
        .execute(
            "UPDATE volumes
             SET volume_key = ?1, label = ?2, last_letter = ?3, last_seen = ?4
             WHERE id = ?5",
            params![to, label, volume_letter(letter), last_seen, from_id],
        )
        .map_err(from_sqlite)?;
    Ok(())
}

fn volume_letter(letter: Option<char>) -> Option<String> {
    letter
        .filter(char::is_ascii_alphabetic)
        .map(|letter| letter.to_ascii_uppercase().to_string())
}

fn validate_folder_path(path: &str, field: &str, allow_empty: bool) -> Result<(), CatalogError> {
    if (!allow_empty && path.is_empty())
        || path.starts_with('\\')
        || path.ends_with('\\')
        || path.contains(['/', ':'])
    {
        return Err(CatalogError::InvalidRecord(field.into()));
    }
    Ok(())
}

fn add_root(
    connection: &Connection,
    volume_key: &str,
    label: Option<String>,
    letter: Option<char>,
    last_seen: Option<i64>,
    path: String,
) -> Result<(), CatalogError> {
    validate_volume_key(volume_key)?;
    validate_folder_path(&path, "path", true)?;
    let volume_id: i64 = connection
        .query_row(
            "INSERT INTO volumes (volume_key, label, last_letter, last_seen)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (volume_key) DO UPDATE SET
                 label = COALESCE(excluded.label, label),
                 last_letter = CASE WHEN ?5 THEN excluded.last_letter ELSE last_letter END,
                 last_seen = excluded.last_seen
             RETURNING id",
            params![
                volume_key,
                label,
                volume_letter(letter),
                last_seen,
                letter.is_some()
            ],
            |row| row.get(0),
        )
        .map_err(from_sqlite)?;
    let inserted = connection
        .execute(
            "INSERT INTO roots (volume_id, path) VALUES (?1, ?2)
             ON CONFLICT (volume_id, path) DO NOTHING",
            params![volume_id, path],
        )
        .map_err(from_sqlite)?;
    if inserted != 0 {
        let under_root = path_under_root("r.path");
        let nested = connection
            .query_row(
                &format!(
                    "SELECT EXISTS (SELECT 1 FROM roots AS f JOIN roots AS r
                     ON r.id <> f.id AND r.volume_id = f.volume_id AND {under_root}
                     WHERE f.volume_id = ?1 AND f.path = ?2)"
                ),
                params![volume_id, path],
                |row| row.get(0),
            )
            .map_err(from_sqlite)?;
        if nested {
            return Err(CatalogError::NestedRoot { path });
        }
    }
    Ok(())
}

fn find_volume_id(connection: &Connection, volume_key: &str) -> Result<Option<i64>, CatalogError> {
    connection
        .query_row(
            "SELECT id FROM volumes WHERE volume_key = ?1",
            [volume_key],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sqlite)
}

fn remove_root(
    connection: &Connection,
    volume_key: &str,
    path: &str,
    report: &mut WriteReport,
    removed_ids: &mut HashSet<i64>,
) -> Result<(), CatalogError> {
    validate_volume_key(volume_key)?;
    let Some(volume_id) = find_volume_id(connection, volume_key)? else {
        return Ok(());
    };
    report.roots_removed += connection
        .execute(
            "DELETE FROM roots WHERE volume_id = ?1 AND path = ?2",
            params![volume_id, path],
        )
        .map_err(from_sqlite)?;

    let under_root = path_under_root("r.path");
    let uncovered_folders = format!(
        "SELECT f.id FROM folders AS f WHERE f.volume_id = ?1
         AND NOT EXISTS (SELECT 1 FROM roots AS r
                         WHERE r.volume_id = f.volume_id AND {under_root})"
    );
    remove_folders(
        connection,
        &uncovered_folders,
        params![volume_id],
        report,
        removed_ids,
    )?;
    connection
        .execute(
            "DELETE FROM volumes WHERE id = ?1
             AND NOT EXISTS (SELECT 1 FROM roots WHERE volume_id = ?1)",
            [volume_id],
        )
        .map_err(from_sqlite)?;
    Ok(())
}

fn remove_folder(
    connection: &Connection,
    volume_key: &str,
    path: &str,
    report: &mut WriteReport,
    removed_ids: &mut HashSet<i64>,
) -> Result<(), CatalogError> {
    validate_volume_key(volume_key)?;
    validate_folder_path(path, "path", false)?;
    let Some(volume_id) = find_volume_id(connection, volume_key)? else {
        return Ok(());
    };
    let under_folder = path_under_root("?2");
    let removed = connection
        .execute(
            &format!("DELETE FROM roots AS f WHERE f.volume_id = ?1 AND {under_folder}"),
            params![volume_id, path],
        )
        .map_err(from_sqlite)?;
    report.roots_removed += removed;

    // Include uncovered images in search and thumbnail cleanup only when
    // this deletion took the last root on the volume.
    let drop_volume = removed > 0
        && connection
            .query_row(
                "SELECT NOT EXISTS (SELECT 1 FROM roots WHERE volume_id = ?1)",
                [volume_id],
                |row| row.get::<_, bool>(0),
            )
            .map_err(from_sqlite)?;
    remove_folders(
        connection,
        &format!("SELECT f.id FROM folders AS f WHERE f.volume_id = ?1 AND (?3 OR {under_folder})"),
        params![volume_id, path, drop_volume],
        report,
        removed_ids,
    )?;
    if drop_volume {
        connection
            .execute("DELETE FROM volumes WHERE id = ?1", [volume_id])
            .map_err(from_sqlite)?;
    }
    Ok(())
}

fn remove_folders(
    connection: &Connection,
    folders: &str,
    bindings: &[&dyn rusqlite::ToSql],
    report: &mut WriteReport,
    removed_ids: &mut HashSet<i64>,
) -> Result<(), CatalogError> {
    let image_ids = format!("SELECT id FROM images WHERE folder_id IN ({folders})");
    connection
        .execute(
            &format!("DELETE FROM search WHERE rowid IN ({image_ids})"),
            bindings,
        )
        .map_err(from_sqlite)?;
    let mut images = connection.prepare(&image_ids).map_err(from_sqlite)?;
    let ids = images
        .query_map(bindings, |row| row.get(0))
        .map_err(from_sqlite)?;
    for id in ids {
        removed_ids.insert(id.map_err(from_sqlite)?);
        report.removed += 1;
    }
    connection
        .execute(
            &format!("DELETE FROM folders WHERE id IN ({folders})"),
            bindings,
        )
        .map_err(from_sqlite)?;
    Ok(())
}

fn follow_folder_move(
    connection: &Connection,
    volume_key: &str,
    from: &str,
    to: &str,
    report: &mut WriteReport,
    removed_ids: &mut HashSet<i64>,
) -> Result<(), CatalogError> {
    validate_volume_key(volume_key)?;
    validate_folder_path(from, "from", false)?;
    validate_folder_path(to, "to", false)?;
    if from == to {
        return Ok(());
    }

    let under_from = path_under_root("?2");
    let source = format!("f.volume_id = ?1 AND {under_from}");
    let folders = format!("SELECT f.id FROM folders AS f WHERE {source}");
    let moved_roots = format!("SELECT f.path FROM roots AS f WHERE {source}");
    let Some(volume_id) = connection
        .query_row(
            "SELECT id FROM volumes WHERE volume_key = ?1",
            [volume_key],
            |row| row.get::<_, i64>(0),
        )
        .optional()
        .map_err(from_sqlite)?
    else {
        return Ok(());
    };
    let (has_folders, first_root): (bool, Option<String>) = connection
        .query_row(
            &format!(
                "SELECT EXISTS ({folders}), ({moved_roots} ORDER BY f.path COLLATE BINARY LIMIT 1)"
            ),
            params![volume_id, from],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(from_sqlite)?;
    if !has_folders && first_root.is_none() {
        return Ok(());
    }

    // Decide before move_folder can clear empty target rows or stage paths.
    // Unless the target is held, any unmoved root covering a moved row
    // must cover the entire destination. Moved roots retain their coverage.
    let under_to = path_under_root("?3");
    let target_only = format!("f.volume_id = ?1 AND {under_to} AND NOT {under_from}");
    let under_root = path_under_root("r.path");
    let (held, covered): (bool, bool) = connection
        .query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM folders AS f JOIN images AS i ON i.folder_id = f.id
                                WHERE {target_only})
                     OR EXISTS (SELECT 1 FROM roots AS f WHERE {target_only}),
                        EXISTS (SELECT 1 FROM (SELECT ?3 AS path) AS f JOIN roots AS r
                                ON r.volume_id = ?1 AND {under_root}
                                WHERE r.path NOT IN ({moved_roots}))"
            ),
            params![volume_id, from, to],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .map_err(from_sqlite)?;
    if let Some(root) = first_root {
        if held {
            return Err(CatalogError::FolderHeld { path: to.into() });
        }
        if covered {
            return Err(CatalogError::NestedRoot {
                path: root.replacen(from, to, 1),
            });
        }
        let uncovered: bool = connection
            .query_row(
                &format!(
                    "SELECT EXISTS (SELECT 1 FROM folders AS f WHERE {source}
                                    AND NOT EXISTS (SELECT 1 FROM ({moved_roots}) AS r
                                                    WHERE {under_root}))"
                ),
                params![volume_id, from],
                |row| row.get(0),
            )
            .map_err(from_sqlite)?;
        if uncovered {
            return Err(CatalogError::FolderOutsideRoots { path: to.into() });
        }
    } else if held || !covered {
        return remove_folders(
            connection,
            &folders,
            params![volume_id, from],
            report,
            removed_ids,
        );
    }
    move_folder(connection, volume_key, from, to)
}

fn move_folder(
    connection: &Connection,
    volume_key: &str,
    from: &str,
    to: &str,
) -> Result<(), CatalogError> {
    validate_volume_key(volume_key)?;
    validate_folder_path(from, "from", false)?;
    validate_folder_path(to, "to", true)?;

    let under_from = path_under_root("?2");
    let volume_id: Option<i64> = connection
        .query_row(
            &format!(
                "SELECT v.id FROM volumes AS v WHERE v.volume_key = ?1 AND (
                    EXISTS (SELECT 1 FROM folders AS f WHERE f.volume_id = v.id AND {under_from})
                    OR EXISTS (SELECT 1 FROM roots AS f WHERE f.volume_id = v.id AND {under_from})
                 )"
            ),
            params![volume_key, from],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sqlite)?;
    let Some(volume_id) = volume_id else {
        return Err(CatalogError::FolderNotInCatalog { path: from.into() });
    };
    if from == to {
        return Ok(());
    }

    let under_to = path_under_root("?3");
    let target_only = format!("f.volume_id = ?1 AND {under_to} AND NOT {under_from}");
    let held: bool = connection
        .query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM folders AS f
                                JOIN images AS i ON i.folder_id = f.id WHERE {target_only})
                     OR EXISTS (SELECT 1 FROM roots AS f WHERE {target_only})"
            ),
            params![volume_id, from, to],
            |row| row.get(0),
        )
        .map_err(from_sqlite)?;
    if held {
        return Err(CatalogError::FolderHeld { path: to.into() });
    }
    connection
        .execute(
            &format!("DELETE FROM folders AS f WHERE {target_only}"),
            params![volume_id, from, to],
        )
        .map_err(from_sqlite)?;

    for table in ["folders", "roots"] {
        // Stage every new path before publishing any of them so overlapping moves
        // cannot collide with another moved row's original path.
        let mut stage = connection
            .prepare(&format!(
                "UPDATE {table} AS f
                 SET path = ':' || ?3 || CAST(substr(CAST(f.path AS BLOB),
                     length(CAST(?2 AS BLOB)) + 1 + (?3 = '')) AS TEXT)
                 WHERE f.volume_id = ?1 AND {under_from}
                 RETURNING id"
            ))
            .map_err(from_sqlite)?;
        let moved_ids: Vec<i64> = stage
            .query_map(params![volume_id, from, to], |row| row.get(0))
            .map_err(from_sqlite)?
            .collect::<Result<_, _>>()
            .map_err(from_sqlite)?;
        let mut finish = connection
            .prepare(&format!(
                "UPDATE {table} SET path = CAST(substr(CAST(path AS BLOB), 2) AS TEXT)
                 WHERE id = ?1"
            ))
            .map_err(from_sqlite)?;
        for id in moved_ids {
            finish.execute([id]).map_err(from_sqlite)?;
        }
    }

    // The target subtree now consists entirely of moved rows.
    let under_destination = path_under_root("?2");
    let under_root = path_under_root("r.path");
    let moved_root_inside_unmoved: Option<String> = connection
        .query_row(
            &format!(
                "WITH moved_roots AS (
                     SELECT f.id, f.path FROM roots AS f
                     WHERE f.volume_id = ?1 AND {under_destination}
                 )
                 SELECT f.path FROM moved_roots AS f
                 WHERE EXISTS (SELECT 1 FROM roots AS r
                               WHERE r.volume_id = ?1 AND {under_root}
                                 AND r.id NOT IN (SELECT id FROM moved_roots))
                 ORDER BY f.path COLLATE BINARY LIMIT 1"
            ),
            params![volume_id, to],
            |row| row.get(0),
        )
        .optional()
        .map_err(from_sqlite)?;
    if let Some(path) = moved_root_inside_unmoved {
        return Err(CatalogError::NestedRoot { path });
    }
    let uncovered: bool = connection
        .query_row(
            &format!(
                "SELECT EXISTS (SELECT 1 FROM folders AS f
                                WHERE f.volume_id = ?1 AND {under_destination}
                                AND NOT EXISTS (SELECT 1 FROM roots AS r
                                                WHERE r.volume_id = f.volume_id AND {under_root}))"
            ),
            params![volume_id, to],
            |row| row.get(0),
        )
        .map_err(from_sqlite)?;
    if uncovered {
        return Err(CatalogError::FolderOutsideRoots { path: to.into() });
    }
    Ok(())
}

struct BatchStatements<'connection> {
    insert_volume: Statement<'connection>,
    find_volume: Statement<'connection>,
    insert_folder: Statement<'connection>,
    find_folder: Statement<'connection>,
    upsert_image: Statement<'connection>,
    set_preserved_name: Statement<'connection>,
    set_root_profiles: Statement<'connection>,
    find_image: Statement<'connection>,
    clear_links: Statement<'connection>,
    insert_link: Statement<'connection>,
    clear_keywords: Statement<'connection>,
    insert_keyword: Statement<'connection>,
    link_keyword: Statement<'connection>,
    clear_texts: Statement<'connection>,
    insert_text: Statement<'connection>,
    clear_languages: Statement<'connection>,
    insert_language: Statement<'connection>,
    clear_values: Statement<'connection>,
    insert_value: Statement<'connection>,
    remove_image: Statement<'connection>,
    set_missing: Statement<'connection>,
    add_to_last_import: Statement<'connection>,
    delete_search: Statement<'connection>,
    insert_search: Statement<'connection>,
}

impl<'connection> BatchStatements<'connection> {
    fn prepare(connection: &'connection Connection) -> rusqlite::Result<Self> {
        Ok(Self {
            insert_volume: connection.prepare(
                "INSERT INTO volumes (volume_key) VALUES (?1)
                 ON CONFLICT (volume_key) DO NOTHING",
            )?,
            find_volume: connection.prepare("SELECT id FROM volumes WHERE volume_key = ?1")?,
            insert_folder: connection.prepare(
                "INSERT INTO folders (volume_id, path) VALUES (?1, ?2)
                 ON CONFLICT (volume_id, path) DO NOTHING",
            )?,
            find_folder: connection
                .prepare("SELECT id FROM folders WHERE volume_id = ?1 AND path = ?2")?,
            upsert_image: connection.prepare(
                "INSERT INTO images (
                    folder_id, file_name, size, mtime, sidecar_size, sidecar_mtime, unreadable,
                    missing, file_type, stars, label,
                    capture_time, xmp_capture_time, orientation, camera, lens,
                    focal_length, aperture, exposure_time, iso,
                    title, headline, description, copyright_notice, city, country, location,
                    latitude, longitude, preserved_name
                 ) VALUES (
                    :folder_id, :file_name, :size, :mtime, :sidecar_size, :sidecar_mtime, :unreadable,
                    0, :file_type, :stars, :label,
                    :capture_time, :xmp_capture_time, :orientation, :camera, :lens,
                    :focal_length, :aperture, :exposure_time, :iso,
                    :title, :headline, :description, :copyright_notice, :city, :country, :location,
                    :latitude, :longitude, NULL
                 )
                 ON CONFLICT (folder_id, file_name) DO UPDATE SET
                    size = excluded.size, mtime = excluded.mtime, missing = 0,
                    sidecar_size = excluded.sidecar_size, sidecar_mtime = excluded.sidecar_mtime,
                    unreadable = excluded.unreadable,
                    file_type = excluded.file_type, stars = excluded.stars, label = excluded.label,
                    capture_time = excluded.capture_time, xmp_capture_time = excluded.xmp_capture_time,
                    orientation = excluded.orientation, camera = excluded.camera,
                    lens = excluded.lens, focal_length = excluded.focal_length,
                    aperture = excluded.aperture, exposure_time = excluded.exposure_time,
                    iso = excluded.iso, title = excluded.title, headline = excluded.headline,
                    description = excluded.description, copyright_notice = excluded.copyright_notice,
                    city = excluded.city, country = excluded.country, location = excluded.location,
                    latitude = excluded.latitude, longitude = excluded.longitude,
                    preserved_name = excluded.preserved_name
                 RETURNING id",
            )?,
            set_preserved_name: connection.prepare(
                "UPDATE images SET preserved_name = ?4
                 WHERE file_name = ?3 AND folder_id = (
                     SELECT f.id FROM folders AS f
                     JOIN volumes AS v ON v.id = f.volume_id
                     WHERE v.volume_key = ?1 AND f.path = ?2
                 )",
            )?,
            set_root_profiles: connection.prepare(
                "UPDATE roots SET link_profiles = ?3 WHERE path = ?2
                 AND volume_id = (SELECT id FROM volumes WHERE volume_key = ?1)",
            )?,
            find_image: connection.prepare(
                "SELECT i.id FROM images AS i
                 JOIN folders AS f ON f.id = i.folder_id
                 JOIN volumes AS v ON v.id = f.volume_id
                 WHERE v.volume_key = ?1 AND f.path = ?2 AND i.file_name = ?3",
            )?,
            clear_links: connection.prepare("DELETE FROM editor_links WHERE image_id = ?1")?,
            insert_link: connection.prepare(
                "INSERT INTO editor_links
                     (image_id, position, program, edit_file, edit_mtime, export_file, export_mtime)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            )?,
            clear_keywords: connection.prepare("DELETE FROM image_keywords WHERE image_id = ?1")?,
            insert_keyword: connection.prepare("INSERT OR IGNORE INTO keywords (text) VALUES (?1)")?,
            link_keyword: connection.prepare(
                "INSERT OR IGNORE INTO image_keywords (image_id, keyword_id)
                 SELECT ?1, id FROM keywords WHERE text = ?2",
            )?,
            clear_texts: connection.prepare("DELETE FROM image_texts WHERE image_id = ?1")?,
            insert_text: connection.prepare(
                "INSERT INTO image_texts (image_id, field, position, text) VALUES (?1, ?2, ?3, ?4)",
            )?,
            clear_languages: connection.prepare("DELETE FROM image_languages WHERE image_id = ?1")?,
            insert_language: connection.prepare(
                "INSERT INTO image_languages (image_id, field, position, text)
                 VALUES (?1, ?2, ?3, ?4)",
            )?,
            clear_values: connection.prepare("DELETE FROM image_values WHERE image_id = ?1")?,
            insert_value: connection.prepare(INSERT_VALUE)?,
            remove_image: connection.prepare(
                "DELETE FROM images WHERE (NOT ?4 OR missing = 1)
                 AND file_name = ?3 AND folder_id = (
                     SELECT f.id FROM folders AS f
                     JOIN volumes AS v ON v.id = f.volume_id
                     WHERE v.volume_key = ?1 AND f.path = ?2
                 ) RETURNING id",
            )?,
            set_missing: connection.prepare(
                "UPDATE images SET missing = ?4
                 WHERE missing <> ?4 AND file_name = ?3 AND folder_id = (
                     SELECT f.id FROM folders AS f
                     JOIN volumes AS v ON v.id = f.volume_id
                     WHERE v.volume_key = ?1 AND f.path = ?2
                 )",
            )?,
            add_to_last_import: connection.prepare(
                "INSERT OR IGNORE INTO last_import (image_id)
                 SELECT i.id FROM images AS i
                 JOIN folders AS f ON f.id = i.folder_id
                 JOIN volumes AS v ON v.id = f.volume_id
                 WHERE v.volume_key = ?1 AND f.path = ?2 AND i.file_name = ?3
                   AND (SELECT number FROM last_import_number WHERE id = 1) = ?4",
            )?,
            delete_search: connection.prepare("DELETE FROM search WHERE rowid = ?1")?,
            insert_search: connection.prepare("INSERT INTO search(rowid, text) VALUES (?1, ?2)")?,
        })
    }

    fn set_links(
        &mut self,
        volume_key: &str,
        folder: &str,
        file_name: &str,
        links: &[EditorLink],
    ) -> Result<(), CatalogError> {
        validate_volume_key(volume_key)?;
        let image_id: Option<i64> = self
            .find_image
            .query_row(params![volume_key, folder, file_name], |row| row.get(0))
            .optional()
            .map_err(from_sqlite)?;
        let Some(image_id) = image_id else {
            return Ok(());
        };
        self.clear_links.execute([image_id]).map_err(from_sqlite)?;
        for link in links {
            self.insert_link
                .execute(params![
                    image_id,
                    link.position,
                    link.program,
                    link.edit_file,
                    link.edit_mtime_ns,
                    link.export_file,
                    link.export_mtime_ns,
                ])
                .map_err(from_sqlite)?;
        }
        Ok(())
    }

    fn remove_image(
        &mut self,
        volume_key: &str,
        folder: &str,
        file_name: &str,
        only_missing: bool,
    ) -> Result<Option<i64>, CatalogError> {
        let removed_id: Option<i64> = self
            .remove_image
            .query_row(
                params![volume_key, folder, file_name, only_missing],
                |row| row.get(0),
            )
            .optional()
            .map_err(from_sqlite)?;
        if let Some(id) = removed_id {
            self.delete_search.execute([id]).map_err(from_sqlite)?;
        }
        Ok(removed_id)
    }
}

fn store_record(
    statements: &mut BatchStatements<'_>,
    record: &ImageRecord,
) -> Result<(), CatalogError> {
    for (field, value) in [
        ("volume_key", &record.volume_key),
        ("file_name", &record.file_name),
    ] {
        if value.trim().is_empty() {
            return Err(CatalogError::InvalidRecord(field.into()));
        }
    }

    statements
        .insert_volume
        .execute([&record.volume_key])
        .map_err(from_sqlite)?;
    let volume_id: i64 = statements
        .find_volume
        .query_row([&record.volume_key], |row| row.get(0))
        .map_err(from_sqlite)?;
    statements
        .insert_folder
        .execute(params![volume_id, record.folder])
        .map_err(from_sqlite)?;
    let folder_id: i64 = statements
        .find_folder
        .query_row(params![volume_id, record.folder], |row| row.get(0))
        .map_err(from_sqlite)?;
    let image_id: i64 = statements
        .upsert_image
        .query_row(
            named_params! {
                ":folder_id": folder_id,
                ":file_name": record.file_name,
                ":size": record.size,
                ":mtime": record.mtime_ns,
                ":sidecar_size": record.sidecar_size,
                ":sidecar_mtime": record.sidecar_mtime_ns,
                ":unreadable": record.unreadable,
                ":file_type": optional_text(record.file_type.as_deref()),
                ":stars": record.stars,
                ":label": optional_text(record.label.as_deref()),
                ":capture_time": record.capture_time,
                ":xmp_capture_time": optional_text(record.xmp_capture_time.as_deref()),
                ":orientation": record.orientation,
                ":camera": optional_text(record.camera.as_deref()),
                ":lens": optional_text(record.lens.as_deref()),
                ":focal_length": record.focal_length.filter(|value| value.is_finite()),
                ":aperture": record.aperture.filter(|value| value.is_finite()),
                ":exposure_time": record.exposure_time.filter(|value| value.is_finite()),
                ":iso": record.iso.filter(|value| value.is_finite()),
                ":title": optional_text(record.title.as_deref()),
                ":headline": optional_text(record.headline.as_deref()),
                ":description": optional_text(record.description.as_deref()),
                ":copyright_notice": optional_text(record.copyright_notice.as_deref()),
                ":city": optional_text(record.city.as_deref()),
                ":country": optional_text(record.country.as_deref()),
                ":location": optional_text(record.location.as_deref()),
                ":latitude": record.latitude.filter(|value| value.is_finite()),
                ":longitude": record.longitude.filter(|value| value.is_finite()),
            },
            |row| row.get(0),
        )
        .map_err(from_sqlite)?;

    statements
        .clear_keywords
        .execute([image_id])
        .map_err(from_sqlite)?;
    for keyword in record
        .keywords
        .iter()
        .filter(|text| !text.trim().is_empty())
    {
        statements
            .insert_keyword
            .execute([keyword])
            .map_err(from_sqlite)?;
        statements
            .link_keyword
            .execute(params![image_id, keyword])
            .map_err(from_sqlite)?;
    }
    statements
        .clear_texts
        .execute([image_id])
        .map_err(from_sqlite)?;
    for (field, texts) in [
        ("person_shown", &record.person_shown),
        ("creator", &record.creators),
    ] {
        for (position, text) in texts
            .iter()
            .filter(|text| !text.trim().is_empty())
            .enumerate()
        {
            let position =
                i64::try_from(position).map_err(|error| CatalogError::Sqlite(error.to_string()))?;
            statements
                .insert_text
                .execute(params![image_id, field, position, text])
                .map_err(from_sqlite)?;
        }
    }
    statements
        .clear_languages
        .execute([image_id])
        .map_err(from_sqlite)?;
    for field in LanguageField::ALL {
        for (position, text) in record.language_texts(field).enumerate() {
            let position =
                i64::try_from(position).map_err(|error| CatalogError::Sqlite(error.to_string()))?;
            statements
                .insert_language
                .execute(params![image_id, field.as_str(), position, text])
                .map_err(from_sqlite)?;
        }
    }
    statements
        .clear_values
        .execute([image_id])
        .map_err(from_sqlite)?;
    store_values(&mut statements.insert_value, image_id, record)?;
    statements
        .delete_search
        .execute([image_id])
        .map_err(from_sqlite)?;
    statements
        .insert_search
        .execute(params![image_id, search_text(record)])
        .map_err(from_sqlite)?;
    Ok(())
}

pub(crate) const INSERT_VALUE: &str =
    "INSERT INTO image_values (image_id, field, position, text, normalized)
     VALUES (?1, ?2, ?3, ?4, ?5)";

pub(crate) fn store_values(
    insert: &mut Statement<'_>,
    image_id: i64,
    record: &ImageRecord,
) -> Result<(), CatalogError> {
    let mut store_field =
        |field, texts: &mut dyn Iterator<Item = &str>| -> Result<(), CatalogError> {
            for (position, text) in texts
                .map(str::trim)
                .filter(|text| !text.is_empty())
                .enumerate()
            {
                let position = i64::try_from(position)
                    .map_err(|error| CatalogError::Sqlite(error.to_string()))?;
                insert
                    .execute(params![
                        image_id,
                        field,
                        position,
                        text,
                        normalized_text(text)
                    ])
                    .map_err(from_sqlite)?;
            }
            Ok(())
        };

    for (field, text) in [
        ("file_name", Some(record.file_name.as_str())),
        ("file_type", record.file_type.as_deref()),
        ("camera", record.camera.as_deref()),
        ("lens", record.lens.as_deref()),
        ("headline", record.headline.as_deref()),
        ("city", record.city.as_deref()),
        ("country", record.country.as_deref()),
        ("location", record.location.as_deref()),
    ] {
        store_field(field, &mut text.into_iter())?;
    }

    for (field, shown) in [
        (LanguageField::Title, record.title.as_deref()),
        (LanguageField::Description, record.description.as_deref()),
        (
            LanguageField::CopyrightNotice,
            record.copyright_notice.as_deref(),
        ),
    ] {
        store_field(
            field.as_str(),
            &mut shown.into_iter().chain(record.language_texts(field)),
        )?;
    }

    let mut seen = HashSet::new();
    let mut keywords = record
        .keywords
        .iter()
        .map(String::as_str)
        .filter(|text| seen.insert(*text));
    store_field("keywords", &mut keywords)?;
    store_field(
        "person_shown",
        &mut record.person_shown.iter().map(String::as_str),
    )?;
    store_field("creator", &mut record.creators.iter().map(String::as_str))?;
    Ok(())
}

fn search_text(record: &ImageRecord) -> String {
    // Keep these fields in sync with rawstride_core::filter::SEARCH_FIELDS.
    std::iter::once(record.file_name.as_str())
        .chain(record.title.as_deref())
        .chain(record.language_texts(LanguageField::Title))
        .chain(record.headline.as_deref())
        .chain(record.description.as_deref())
        .chain(record.language_texts(LanguageField::Description))
        .chain(record.keywords.iter().map(String::as_str))
        .chain(record.person_shown.iter().map(String::as_str))
        .chain(
            [
                record.location.as_deref(),
                record.city.as_deref(),
                record.country.as_deref(),
            ]
            .into_iter()
            .flatten(),
        )
        .chain(record.creators.iter().map(String::as_str))
        .map(normalized_text)
        .filter(|text| !text.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn optional_text(text: Option<&str>) -> Option<&str> {
    text.filter(|text| !text.trim().is_empty())
}
