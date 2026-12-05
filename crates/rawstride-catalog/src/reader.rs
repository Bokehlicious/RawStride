use std::path::Path;

use rusqlite::{Connection, OptionalExtension, Row, named_params, params};

use crate::{CatalogError, ImageRecord, from_sqlite, schema::open_read};

/// A read-only catalog connection for use on one thread at a time.
#[derive(Debug)]
pub struct Reader {
    connection: Connection,
}

impl Reader {
    pub fn open(path: &Path) -> Result<Self, CatalogError> {
        Ok(Self {
            connection: open_read(path)?,
        })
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
                "SELECT v.volume_key, f.path, i.id, i.file_name, i.size, i.mtime,
                        i.file_type, i.stars, i.label, i.capture_time, i.camera, i.lens,
                        i.focal_length, i.aperture, i.exposure_time, i.iso, i.title, i.headline,
                        i.description, i.copyright_notice, i.city, i.country, i.location,
                        i.latitude, i.longitude
                 FROM images AS i
                 JOIN folders AS f ON f.id = i.folder_id
                 JOIN volumes AS v ON v.id = f.volume_id
                 WHERE v.volume_key = :volume_key AND f.path = :folder AND i.file_name = :name",
                named_params! { ":volume_key": volume_key, ":folder": folder, ":name": file_name },
                read_image,
            )
            .optional()
            .map_err(from_sqlite)?;
        let Some((id, mut record)) = image else {
            transaction.commit().map_err(from_sqlite)?;
            return Ok(None);
        };

        {
            let mut keywords = transaction
                .prepare(
                    "SELECT k.text FROM image_keywords AS ik
                     JOIN keywords AS k ON k.id = ik.keyword_id
                     WHERE ik.image_id = ?1 ORDER BY k.text COLLATE BINARY",
                )
                .map_err(from_sqlite)?;
            record.keywords = keywords
                .query_map([id], |row| row.get(0))
                .and_then(Iterator::collect)
                .map_err(from_sqlite)?;
            let mut texts = transaction
                .prepare(
                    "SELECT text FROM image_texts
                     WHERE image_id = ?1 AND field = ?2 ORDER BY position",
                )
                .map_err(from_sqlite)?;
            record.person_shown = texts
                .query_map(params![id, "person_shown"], |row| row.get(0))
                .and_then(Iterator::collect)
                .map_err(from_sqlite)?;
            record.creators = texts
                .query_map(params![id, "creator"], |row| row.get(0))
                .and_then(Iterator::collect)
                .map_err(from_sqlite)?;
        }
        transaction.commit().map_err(from_sqlite)?;
        Ok(Some(record))
    }
}

fn read_image(row: &Row<'_>) -> rusqlite::Result<(i64, ImageRecord)> {
    Ok((
        row.get("id")?,
        ImageRecord {
            volume_key: row.get("volume_key")?,
            folder: row.get("path")?,
            file_name: row.get("file_name")?,
            size: row.get("size")?,
            mtime_ns: row.get("mtime")?,
            file_type: row.get("file_type")?,
            stars: row.get("stars")?,
            label: row.get("label")?,
            capture_time: row.get("capture_time")?,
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
        },
    ))
}
