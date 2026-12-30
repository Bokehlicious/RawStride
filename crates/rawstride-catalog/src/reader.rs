use std::{
    collections::HashMap,
    fmt,
    path::Path,
    sync::{
        Arc, Mutex, MutexGuard, PoisonError,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use rawstride_core::{
    dates::{SECONDS_PER_DAY, civil_date},
    normalized_text,
};
use rusqlite::{
    Connection, InterruptHandle, OptionalExtension, Row, Statement, named_params, params,
    params_from_iter,
};

use crate::{
    CatalogError, EditorLink, ImageRecord, LanguageField, LibrarySummary, RootCounts, RootRow,
    StoredLinks, StoredStamp, from_sqlite,
    query::{MISSING, UNDATED, UNREADABLE},
    schema::{
        THUMBNAIL_MATCH, attach_thumbnails, check_thumbnails, detach_thumbnails, is_thumbnail_name,
        open_read, path_under_root, thumbnails_error,
    },
    thumbnails_path,
};

pub(crate) const IMAGE_SELECT: &str = "SELECT v.volume_key, f.path, i.* FROM images AS i
     JOIN folders AS f ON f.id = i.folder_id
     JOIN volumes AS v ON v.id = f.volume_id";

const IMAGE_FROM: &str = "FROM main.images AS i
     JOIN main.folders AS f ON f.id = i.folder_id
     JOIN main.volumes AS v ON v.id = f.volume_id";

type ThumbnailStamps = HashMap<(String, String), (i64, i64, Option<u16>)>;
type ImageNeedingThumbnail = (String, String, i64, i64, Option<u16>);
type RootProfiles = (String, String, Option<String>);

/// Lets another thread stop what `Reader::stoppable` reads. Once asked for, the stop stays, so
/// each read gets one of its own.
#[derive(Clone, Default)]
pub struct ReadStop(Arc<StopState>);

#[derive(Default)]
struct StopState {
    asked: AtomicBool,
    /// Only while something is read with this stop.
    handle: Mutex<Option<InterruptHandle>>,
}

impl ReadStop {
    /// Stops the read, also one that has not begun, and does not wait for it to end.
    pub fn ask(&self) {
        // Before the interrupt: a read that begins now sees the one or gets the other.
        self.0.asked.store(true, Ordering::SeqCst);
        if let Some(handle) = &*self.handle() {
            handle.interrupt();
        }
    }

    pub fn is_asked(&self) -> bool {
        self.0.asked.load(Ordering::SeqCst)
    }

    fn handle(&self) -> MutexGuard<'_, Option<InterruptHandle>> {
        self.0.handle.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl fmt::Debug for ReadStop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ReadStop")
            .field("asked", &self.is_asked())
            .finish_non_exhaustive()
    }
}

/// Takes the handle back when the read ends, so that no later read is interrupted.
struct HandleGiven<'stop>(&'stop ReadStop);

impl Drop for HandleGiven<'_> {
    fn drop(&mut self) {
        *self.0.handle() = None;
    }
}

/// A read-only catalog connection for use on one thread at a time.
#[derive(Debug)]
pub struct Reader {
    pub(crate) connection: Connection,
    thumbnails: Result<(), CatalogError>,
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, CatalogError> {
        let connection = open_read(path)?;
        let cache = thumbnails_path(path);
        let thumbnails = if !is_thumbnail_name(path) && cache.exists() {
            connection
                .busy_timeout(Duration::from_secs(1))
                .map_err(thumbnails_error)
                .and_then(|()| attach_thumbnails(&connection, &cache, true))
                .and_then(|()| {
                    check_thumbnails(&connection, false).inspect_err(|_| {
                        let _ = detach_thumbnails(&connection);
                    })
                })
        } else {
            Err(thumbnails_error("The thumbnails file is unavailable"))
        };
        Ok(Self {
            connection,
            thumbnails,
        })
    }

    /// Runs `read`, which gives `CatalogError::Stopped` once `stop` is asked for, also between two
    /// of its statements or before the first. A read of thumbnails gives its own error instead.
    /// A `read` that has nothing more to ask SQLite ends as if it was not stopped. After a stop
    /// the reader can be left in a transaction, so it is to be closed.
    pub fn stoppable<T>(
        &self,
        stop: &ReadStop,
        read: impl FnOnce(&Self) -> Result<T, CatalogError>,
    ) -> Result<T, CatalogError> {
        // SQLite forgets an interrupt when a statement begins while no other is unfinished. This
        // one is unfinished until `read` ends. It reads no table, so it holds no snapshot.
        let mut unfinished = self.connection.prepare("SELECT 1").map_err(from_sqlite)?;
        let mut rows = unfinished.query([]).map_err(from_sqlite)?;
        rows.next().map_err(from_sqlite)?;
        *stop.handle() = Some(self.connection.get_interrupt_handle());
        let _given = HandleGiven(stop);
        if stop.is_asked() {
            return Err(CatalogError::Stopped);
        }
        read(self)
    }

    /// Reads the current JPEG, if one is stored for the image.
    pub fn thumbnail(
        &self,
        volume_key: &str,
        folder: &str,
        file_name: &str,
    ) -> Result<Option<Vec<u8>>, CatalogError> {
        if self.thumbnails.is_err() {
            return Ok(None);
        }
        self.connection
            .query_row(
                &format!(
                    "SELECT t.jpeg {IMAGE_FROM}
                 JOIN thumbs.thumbnails AS t ON {THUMBNAIL_MATCH}
                 WHERE v.volume_key = ?1 AND f.path = ?2 AND i.file_name = ?3"
                ),
                params![volume_key, folder, file_name],
                |row| row.get(0),
            )
            .optional()
            .map(Option::flatten)
            .map_err(thumbnails_error)
    }

    /// Reads stamps for current thumbnail rows, including those without a JPEG.
    pub fn thumbnail_stamps(
        &self,
        volume_key: &str,
        root: &str,
    ) -> Result<ThumbnailStamps, CatalogError> {
        self.thumbnails.clone()?;
        let under_root = path_under_root("?2");
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT f.path, i.file_name, t.size, t.mtime, t.orientation {IMAGE_FROM}
             JOIN thumbs.thumbnails AS t ON {THUMBNAIL_MATCH}
             WHERE v.volume_key = ?1 AND {under_root}"
            ))
            .map_err(thumbnails_error)?;
        statement
            .query_map(params![volume_key, root], |row| {
                Ok((
                    (row.get(0)?, row.get(1)?),
                    (row.get(2)?, row.get(3)?, row.get(4)?),
                ))
            })
            .and_then(Iterator::collect)
            .map_err(thumbnails_error)
    }

    /// Lists readable, present images without a current thumbnail row, by folder and file name.
    pub fn images_needing_thumbnails(
        &self,
        volume_key: &str,
        root: &str,
        limit: usize,
    ) -> Result<Vec<ImageNeedingThumbnail>, CatalogError> {
        self.thumbnails.clone()?;
        let filter = needing_thumbnail_filter();
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT f.path, i.file_name, i.size, i.mtime, i.orientation
             {filter} ORDER BY f.path COLLATE BINARY, i.file_name COLLATE BINARY LIMIT ?3"
            ))
            .map_err(thumbnails_error)?;
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        statement
            .query_map(params![volume_key, root, limit], |row| {
                Ok((
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ))
            })
            .and_then(Iterator::collect)
            .map_err(thumbnails_error)
    }

    /// Counts readable, present images without a current thumbnail row.
    pub fn count_needing_thumbnails(
        &self,
        volume_key: &str,
        root: &str,
    ) -> Result<u64, CatalogError> {
        self.thumbnails.clone()?;
        let filter = needing_thumbnail_filter();
        self.connection
            .query_row(
                &format!("SELECT COUNT(*) {filter}"),
                params![volume_key, root],
                |row| read_count(row, 0),
            )
            .map_err(thumbnails_error)
    }

    /// Reads catalog folders in byte order by volume key, then by path.
    pub fn roots(&self) -> Result<Vec<RootRow>, CatalogError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT v.volume_key, v.label, v.last_letter, v.last_seen, r.path
                 FROM roots AS r JOIN volumes AS v ON v.id = r.volume_id
                 ORDER BY v.volume_key COLLATE BINARY, r.path COLLATE BINARY",
            )
            .map_err(from_sqlite)?;
        statement
            .query_map([], |row| {
                let last_letter = match row.get_ref("last_letter")?.as_str().map(str::as_bytes) {
                    Ok([letter]) if letter.is_ascii_alphabetic() => Some(char::from(*letter)),
                    _ => None,
                };
                Ok(RootRow {
                    volume_key: row.get("volume_key")?,
                    label: row.get("label")?,
                    last_letter,
                    last_seen: row.get("last_seen")?,
                    path: row.get("path")?,
                })
            })
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Reads each catalog folder's last counted profiles in the same order as roots().
    pub fn root_profiles(&self) -> Result<Vec<RootProfiles>, CatalogError> {
        let mut statement = self
            .connection
            .prepare(
                "SELECT v.volume_key, r.path, r.link_profiles
                 FROM roots AS r JOIN volumes AS v ON v.id = r.volume_id
                 ORDER BY v.volume_key COLLATE BINARY, r.path COLLATE BINARY",
            )
            .map_err(from_sqlite)?;
        statement
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Reads the library's folders, capture months and status counts in one snapshot.
    pub fn library(&self) -> Result<LibrarySummary, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let summary = read_library(&transaction).map_err(from_sqlite)?;
        transaction.commit().map_err(from_sqlite)?;
        Ok(summary)
    }

    /// Reads file stamps under a path in byte order by folder and file name.
    /// An empty root covers the whole volume.
    pub fn stamps(&self, volume_key: &str, root: &str) -> Result<Vec<StoredStamp>, CatalogError> {
        self.read_stamps(volume_key, root, &path_under_root(":path"))
    }

    /// Reads file stamps for exactly one folder in byte order by file name.
    pub fn folder_stamps(
        &self,
        volume_key: &str,
        folder: &str,
    ) -> Result<Vec<StoredStamp>, CatalogError> {
        self.read_stamps(volume_key, folder, "f.path = :path")
    }

    fn read_stamps(
        &self,
        volume_key: &str,
        path: &str,
        path_filter: &str,
    ) -> Result<Vec<StoredStamp>, CatalogError> {
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT f.path, i.file_name, i.size, i.mtime, i.sidecar_size, i.sidecar_mtime,
                        i.missing, i.unreadable
                 FROM volumes AS v
                 JOIN folders AS f ON f.volume_id = v.id
                 JOIN images AS i ON i.folder_id = f.id
                 WHERE v.volume_key = :volume_key AND {path_filter}
                 ORDER BY f.path COLLATE BINARY, i.file_name COLLATE BINARY"
            ))
            .map_err(from_sqlite)?;
        statement
            .query_map(
                named_params! { ":volume_key": volume_key, ":path": path },
                |row| {
                    Ok(StoredStamp {
                        folder: row.get("path")?,
                        file_name: row.get("file_name")?,
                        size: row.get("size")?,
                        mtime_ns: row.get("mtime")?,
                        sidecar_size: row.get("sidecar_size")?,
                        sidecar_mtime_ns: row.get("sidecar_mtime")?,
                        missing: row.get("missing")?,
                        unreadable: row.get("unreadable")?,
                    })
                },
            )
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Reads editor links under a path in byte order by folder and file name.
    /// An empty root covers the whole volume.
    pub fn links(&self, volume_key: &str, root: &str) -> Result<Vec<StoredLinks>, CatalogError> {
        self.read_links(volume_key, root, &path_under_root(":path"))
    }

    /// Reads editor links for exactly one folder in byte order by file name.
    pub fn folder_links(
        &self,
        volume_key: &str,
        folder: &str,
    ) -> Result<Vec<StoredLinks>, CatalogError> {
        self.read_links(volume_key, folder, "f.path = :path")
    }

    fn read_links(
        &self,
        volume_key: &str,
        path: &str,
        path_filter: &str,
    ) -> Result<Vec<StoredLinks>, CatalogError> {
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT f.path, i.file_name, e.position, e.program,
                        e.edit_file, e.edit_mtime, e.export_file, e.export_mtime
                 {IMAGE_FROM}
                 JOIN main.editor_links AS e ON e.image_id = i.id
                 WHERE v.volume_key = :volume_key AND {path_filter}
                 ORDER BY f.path COLLATE BINARY, i.file_name COLLATE BINARY, e.position"
            ))
            .map_err(from_sqlite)?;
        let rows = statement
            .query_map(
                named_params! { ":volume_key": volume_key, ":path": path },
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        EditorLink {
                            position: row.get(2)?,
                            program: row.get(3)?,
                            edit_file: row.get(4)?,
                            edit_mtime_ns: row.get(5)?,
                            export_file: row.get(6)?,
                            export_mtime_ns: row.get(7)?,
                        },
                    ))
                },
            )
            .map_err(from_sqlite)?;
        let mut images: Vec<StoredLinks> = Vec::new();
        for row in rows {
            let (folder, file_name, link) = row.map_err(from_sqlite)?;
            if let Some(image) = images.last_mut()
                && image.folder == folder
                && image.file_name == file_name
            {
                image.links.push(link);
            } else {
                images.push(StoredLinks {
                    folder,
                    file_name,
                    links: vec![link],
                });
            }
        }
        Ok(images)
    }

    /// Lists readable images with unknown preserved names under a path, including missing images.
    pub fn unread_preserved(
        &self,
        volume_key: &str,
        root: &str,
    ) -> Result<Vec<(String, String)>, CatalogError> {
        self.read_unread_preserved(volume_key, root, &path_under_root(":path"))
    }

    /// Lists readable images with unknown preserved names in exactly one folder.
    pub fn folder_unread_preserved(
        &self,
        volume_key: &str,
        folder: &str,
    ) -> Result<Vec<(String, String)>, CatalogError> {
        self.read_unread_preserved(volume_key, folder, "f.path = :path")
    }

    fn read_unread_preserved(
        &self,
        volume_key: &str,
        path: &str,
        path_filter: &str,
    ) -> Result<Vec<(String, String)>, CatalogError> {
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT f.path, i.file_name {IMAGE_FROM}
                 WHERE v.volume_key = :volume_key AND {path_filter}
                   AND i.preserved_name IS NULL AND i.unreadable = 0
                 ORDER BY f.path COLLATE BINARY, i.file_name COLLATE BINARY"
            ))
            .map_err(from_sqlite)?;
        statement
            .query_map(
                named_params! { ":volume_key": volume_key, ":path": path },
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Counts images, including missing images, under each catalog folder in roots() order.
    pub fn root_counts(&self) -> Result<Vec<RootCounts>, CatalogError> {
        let under_root = path_under_root("r.path");
        let mut statement = self
            .connection
            .prepare(&format!(
                "SELECT v.volume_key, r.path, COUNT(i.id),
                        COUNT(CASE WHEN i.missing = 1 THEN 1 END),
                        COUNT(CASE WHEN i.unreadable = 1 THEN 1 END)
                 FROM roots AS r JOIN volumes AS v ON v.id = r.volume_id
                 LEFT JOIN folders AS f ON f.volume_id = r.volume_id AND {under_root}
                 LEFT JOIN images AS i ON i.folder_id = f.id
                 GROUP BY r.id
                 ORDER BY v.volume_key COLLATE BINARY, r.path COLLATE BINARY"
            ))
            .map_err(from_sqlite)?;
        statement
            .query_map([], |row| {
                Ok(RootCounts {
                    volume_key: row.get("volume_key")?,
                    path: row.get("path")?,
                    images: read_count(row, 2)?,
                    missing: read_count(row, 3)?,
                    unreadable: read_count(row, 4)?,
                })
            })
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Counts all catalog images, including rows marked missing.
    pub fn image_count(&self) -> Result<u64, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let count: i64 = transaction
            .query_row("SELECT COUNT(*) FROM images", [], |row| row.get(0))
            .map_err(from_sqlite)?;
        transaction.commit().map_err(from_sqlite)?;
        u64::try_from(count).map_err(|error| CatalogError::Sqlite(error.to_string()))
    }

    /// Returns ascending ids for images matching every search word, including
    /// missing images. A search without words returns every image id.
    pub fn search(&self, text: &str) -> Result<Vec<i64>, CatalogError> {
        let (condition, parameters) = search_condition(text);
        let sql = if condition.is_empty() {
            "SELECT id FROM images ORDER BY id".to_owned()
        } else {
            format!("SELECT rowid FROM search WHERE {condition} ORDER BY rowid")
        };
        let mut statement = self.connection.prepare(&sql).map_err(from_sqlite)?;
        statement
            .query_map(params_from_iter(&parameters), |row| row.get(0))
            .and_then(Iterator::collect)
            .map_err(from_sqlite)
    }

    /// Reads an image and its lists from the same committed snapshot.
    pub fn image(
        &self,
        volume_key: &str,
        folder: &str,
        file_name: &str,
    ) -> Result<Option<ImageRecord>, CatalogError> {
        let transaction = self
            .connection
            .unchecked_transaction()
            .map_err(from_sqlite)?;
        let image = transaction
            .query_row(
                &format!(
                    "{IMAGE_SELECT}
                     WHERE v.volume_key = :volume_key AND f.path = :folder AND i.file_name = :name"
                ),
                named_params! { ":volume_key": volume_key, ":folder": folder, ":name": file_name },
                read_image,
            )
            .optional()
            .map_err(from_sqlite)?;
        let Some((id, mut record)) = image else {
            transaction.commit().map_err(from_sqlite)?;
            return Ok(None);
        };

        ImageLists::prepare(&transaction)
            .and_then(|mut lists| lists.read_into(id, &mut record))
            .map_err(from_sqlite)?;
        transaction.commit().map_err(from_sqlite)?;
        Ok(Some(record))
    }
}

fn needing_thumbnail_filter() -> String {
    let under_root = path_under_root("?2");
    format!(
        "{IMAGE_FROM}
         LEFT JOIN thumbs.thumbnails AS t ON {THUMBNAIL_MATCH}
         WHERE v.volume_key = ?1 AND {under_root} AND i.missing = 0 AND i.unreadable = 0
           AND t.image_id IS NULL"
    )
}

fn read_library(connection: &Connection) -> rusqlite::Result<LibrarySummary> {
    let under_root = path_under_root("r.path");
    let mut statement = connection.prepare(&format!(
        "SELECT v.volume_key, f.path FROM folders AS f
         JOIN volumes AS v ON v.id = f.volume_id
         WHERE EXISTS (SELECT 1 FROM roots AS r WHERE r.volume_id = f.volume_id AND {under_root})
           AND EXISTS (SELECT 1 FROM images AS i WHERE i.folder_id = f.id)
         ORDER BY v.volume_key COLLATE BINARY, f.path COLLATE BINARY"
    ))?;
    let folders = statement
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
        .collect::<Result<_, _>>()?;

    let (undated, missing, unreadable) = connection.query_row(
        &format!(
            "SELECT COUNT(CASE WHEN i.missing = 0 AND {UNDATED} THEN 1 END) > 0,
                    COUNT(CASE WHEN {MISSING} THEN 1 END),
                    COUNT(CASE WHEN {UNREADABLE} THEN 1 END)
             FROM images AS i"
        ),
        [],
        |row| Ok((row.get(0)?, read_count(row, 1)?, read_count(row, 2)?)),
    )?;

    // SQLite integer division truncates toward zero. Round down for days before the epoch.
    let mut statement = connection.prepare(
        "SELECT DISTINCT capture_time / ?1 - (capture_time % ?1 < 0) AS day
         FROM images
         WHERE missing = 0 AND unreadable = 0 AND capture_time IS NOT NULL
         ORDER BY day DESC",
    )?;
    let mut rows = statement.query([SECONDS_PER_DAY])?;
    let mut months = Vec::new();
    while let Some(row) = rows.next()? {
        let (year, month, _) = civil_date(row.get(0)?);
        let year =
            i32::try_from(year).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(0, year))?;
        let month = (year, month as u8);
        if months.last() != Some(&month) {
            months.push(month);
        }
    }

    Ok(LibrarySummary {
        folders,
        months,
        undated,
        missing,
        unreadable,
    })
}

pub(crate) fn search_condition(text: &str) -> (String, Vec<String>) {
    let (long_words, short_words): (Vec<_>, Vec<_>) = text
        .split_whitespace()
        .map(normalized_text)
        .partition(|word| word.chars().count() >= 3);

    let mut conditions = Vec::new();
    let mut parameters = Vec::new();
    if !long_words.is_empty() {
        let phrases: Vec<_> = long_words
            .iter()
            .map(|word| format!("\"{}\"", word.replace('"', "\"\"")))
            .collect();
        conditions.push("search MATCH ?");
        parameters.push(phrases.join(" AND "));
    }
    for word in short_words {
        conditions.push("instr(text, ?) > 0");
        parameters.push(word);
    }
    (conditions.join(" AND "), parameters)
}

pub(crate) struct ImageLists<'connection> {
    keywords: Statement<'connection>,
    texts: Statement<'connection>,
    languages: Statement<'connection>,
}

impl<'connection> ImageLists<'connection> {
    pub(crate) fn prepare(connection: &'connection Connection) -> rusqlite::Result<Self> {
        Ok(Self {
            keywords: connection.prepare(
                "SELECT k.text FROM image_keywords AS ik
                     JOIN keywords AS k ON k.id = ik.keyword_id
                     WHERE ik.image_id = ?1 ORDER BY k.text COLLATE BINARY",
            )?,
            texts: connection.prepare(
                "SELECT text FROM image_texts
                     WHERE image_id = ?1 AND field = ?2 ORDER BY position",
            )?,
            languages: connection.prepare(
                "SELECT text FROM image_languages
                     WHERE image_id = ?1 AND field = ?2 ORDER BY position",
            )?,
        })
    }

    pub(crate) fn read_into(&mut self, id: i64, record: &mut ImageRecord) -> rusqlite::Result<()> {
        record.keywords = self
            .keywords
            .query_map([id], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        record.person_shown = self
            .texts
            .query_map(params![id, "person_shown"], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        record.creators = self
            .texts
            .query_map(params![id, "creator"], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        record.other_languages.clear();
        for field in LanguageField::ALL {
            let rows = self
                .languages
                .query_map(params![id, field.as_str()], |row| Ok((field, row.get(0)?)))?;
            for language in rows {
                record.other_languages.push(language?);
            }
        }
        Ok(())
    }
}

pub(crate) fn read_count(row: &Row<'_>, index: usize) -> rusqlite::Result<u64> {
    let count: i64 = row.get(index)?;
    u64::try_from(count).map_err(|_| rusqlite::Error::IntegralValueOutOfRange(index, count))
}

pub(crate) fn read_image(row: &Row<'_>) -> rusqlite::Result<(i64, ImageRecord)> {
    Ok((
        row.get("id")?,
        ImageRecord {
            volume_key: row.get("volume_key")?,
            folder: row.get("path")?,
            file_name: row.get("file_name")?,
            size: row.get("size")?,
            mtime_ns: row.get("mtime")?,
            sidecar_size: row.get("sidecar_size")?,
            sidecar_mtime_ns: row.get("sidecar_mtime")?,
            unreadable: row.get("unreadable")?,
            file_type: row.get("file_type")?,
            stars: row.get("stars")?,
            label: row.get("label")?,
            capture_time: row.get("capture_time")?,
            xmp_capture_time: row.get("xmp_capture_time")?,
            orientation: row.get("orientation")?,
            camera: row.get("camera")?,
            lens: row.get("lens")?,
            focal_length: row.get("focal_length")?,
            aperture: row.get("aperture")?,
            exposure_time: row.get("exposure_time")?,
            iso: row.get("iso")?,
            title: row.get("title")?,
            headline: row.get("headline")?,
            description: row.get("description")?,
            copyright_notice: row.get("copyright_notice")?,
            city: row.get("city")?,
            country: row.get("country")?,
            location: row.get("location")?,
            latitude: row.get("latitude")?,
            longitude: row.get("longitude")?,
            keywords: Vec::new(),
            person_shown: Vec::new(),
            creators: Vec::new(),
            other_languages: Vec::new(),
        },
    ))
}
