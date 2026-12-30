use std::{
    fs,
    io::{Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Barrier, mpsc},
    thread,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use rusqlite::{Connection, ErrorCode, OpenFlags, Transaction, config::DbConfig, types::Value};

use crate::{
    CatalogError, CatalogIdentity, Change, EditorLink, ImageRecord, LanguageField, ReadStop,
    Reader, RootCounts, RootRow, SCHEMA_VERSION, StoredLinks, StoredStamp, WriteReport, Writer,
    check_version, default_path, from_sqlite,
    reader::ImageLists,
    schema::{
        MIGRATIONS, begin_checked, check_catalog, checked_probe, migrate_with, open_read,
        open_write,
    },
    set_aside, thumbnails_path, with_suffix,
};

struct TestDir(PathBuf);

impl TestDir {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("rawstride-catalog-{name}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn catalog(&self) -> PathBuf {
        self.0.join("catalog.sqlite")
    }
}

impl Drop for TestDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn pragma<T: rusqlite::types::FromSql>(connection: &Connection, name: &str) -> T {
    connection
        .pragma_query_value(None, name, |row| row.get(0))
        .unwrap()
}

fn schema_entry_exists(connection: &Connection, name: &str, kind: &str) -> bool {
    connection
        .query_row(
            "SELECT EXISTS (SELECT 1 FROM sqlite_schema WHERE name = ?1 AND type = ?2)",
            [name, kind],
            |row| row.get(0),
        )
        .unwrap()
}

fn schema_rows(connection: &Connection) -> Vec<Vec<Value>> {
    let mut statement = connection
        .prepare("SELECT * FROM sqlite_schema ORDER BY name")
        .unwrap();
    let columns = statement.column_count();
    statement
        .query_map([], |row| {
            (0..columns).map(|column| row.get(column)).collect()
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn make_catalog_with_version(path: &Path, version: i64) {
    let connection = Connection::open(path).unwrap();
    connection
        .execute_batch(&format!(
            "CREATE TABLE t (id INTEGER PRIMARY KEY);
             PRAGMA application_id = 0x52535443;
             PRAGMA user_version = {version};"
        ))
        .unwrap();
}

#[test]
fn writer_creates_current_schema() {
    let directory = TestDir::new("new");
    let path = directory.catalog();
    let connection = open_write(&path).unwrap();
    assert!(path.is_file());
    assert_eq!(pragma::<i64>(&connection, "user_version"), SCHEMA_VERSION);
    assert_eq!(pragma::<i64>(&connection, "application_id"), 0x52535443);
    assert_eq!(pragma::<String>(&connection, "journal_mode"), "wal");
    assert_eq!(pragma::<i64>(&connection, "foreign_keys"), 1);
    assert_eq!(pragma::<i64>(&connection, "cache_size"), -32768);
    assert_eq!(pragma::<i64>(&connection, "synchronous"), 1); // NORMAL
    assert_eq!(pragma::<i64>(&connection, "busy_timeout"), 5000);
    assert_eq!(pragma::<String>(&connection, "locking_mode"), "normal");
    let reader = open_read(&path).unwrap();
    assert_eq!(pragma::<i64>(&reader, "user_version"), SCHEMA_VERSION);

    for table in [
        "volumes",
        "roots",
        "folders",
        "images",
        "keywords",
        "image_keywords",
        "image_texts",
        "search",
    ] {
        assert!(schema_entry_exists(&connection, table, "table"), "{table}");
    }
    for index in [
        "images_stars",
        "images_capture_time",
        "image_keywords_keyword",
    ] {
        assert!(schema_entry_exists(&connection, index, "index"), "{index}");
    }
}

#[test]
fn reopening_preserves_the_schema() {
    let directory = TestDir::new("reopen");
    let path = directory.catalog();
    let initial = open_write(&path).unwrap();
    let before = schema_rows(&initial);
    let version = pragma::<i64>(&initial, "user_version");
    drop(initial);

    for open in [open_write, open_read] {
        let connection = open(&path).unwrap();
        assert_eq!(schema_rows(&connection), before);
        assert_eq!(pragma::<i64>(&connection, "user_version"), version);
        assert_eq!(pragma::<i64>(&connection, "foreign_keys"), 1);
        assert_eq!(pragma::<i64>(&connection, "cache_size"), -32768);
        assert_eq!(pragma::<i64>(&connection, "busy_timeout"), 5000);
    }
    let reader = open_read(&path).unwrap();
    assert_eq!(
        reader
            .execute("CREATE TABLE t (id INTEGER)", [])
            .unwrap_err()
            .sqlite_error_code(),
        Some(ErrorCode::ReadOnly)
    );
}

#[test]
fn reader_refuses_missing_and_empty_files() {
    let directory = TestDir::new("missing-empty");
    let path = directory.catalog();
    assert!(matches!(open_read(&path), Err(CatalogError::Sqlite(_))));
    assert!(!path.exists());
    fs::write(&path, []).unwrap();
    assert_eq!(open_read(&path).unwrap_err(), CatalogError::NotACatalog);
    assert_eq!(fs::metadata(&path).unwrap().len(), 0);

    let missing_parent = directory.0.join("absent");
    assert!(matches!(
        open_write(&missing_parent.join("catalog.sqlite")),
        Err(CatalogError::Sqlite(_))
    ));
    assert!(!missing_parent.exists());
}

#[test]
fn newer_catalog_is_refused_unchanged() {
    let directory = TestDir::new("newer");
    let path = directory.catalog();
    make_catalog_with_version(&path, SCHEMA_VERSION + 1);
    let before = fs::read(&path).unwrap();
    for open in [open_write, open_read] {
        assert_eq!(
            open(&path).unwrap_err(),
            CatalogError::NewerSchema {
                found: SCHEMA_VERSION + 1,
                supported: SCHEMA_VERSION
            }
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        assert!(!directory.0.join("catalog.sqlite-wal").exists());
    }
}

#[test]
fn newer_wal_catalog_is_refused_without_checkpointing() {
    let directory = TestDir::new("newer-wal");
    let path = directory.catalog();
    make_catalog_with_version(&path, SCHEMA_VERSION);
    let connection = Connection::open(&path).unwrap();
    assert_eq!(
        connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    connection
        .set_db_config(DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true)
        .unwrap();
    connection
        .pragma_update(None, "user_version", SCHEMA_VERSION + 1)
        .unwrap();
    drop(connection);
    let before = fs::read(&path).unwrap();

    for open in [open_write, open_read] {
        assert_eq!(
            open(&path).unwrap_err(),
            CatalogError::NewerSchema {
                found: SCHEMA_VERSION + 1,
                supported: SCHEMA_VERSION
            }
        );
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn writer_refuses_a_hot_rollback_journal_without_replaying_it() {
    let directory = TestDir::new("hot-journal");
    let source = directory.0.join("source.sqlite");
    let path = directory.catalog();
    make_catalog_with_version(&source, SCHEMA_VERSION + 1);
    let mut connection = Connection::open(&source).unwrap();
    connection
        .execute_batch(
            "CREATE TABLE payload (data BLOB);
             WITH RECURSIVE seq(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM seq WHERE n < 16)
             INSERT INTO payload SELECT randomblob(4096) FROM seq;
             PRAGMA cache_size = 2;",
        )
        .unwrap();
    let before = fs::read(&source).unwrap();
    let transaction = connection.transaction().unwrap();
    transaction
        .execute_batch("PRAGMA user_version = 1; UPDATE payload SET data = zeroblob(4096);")
        .unwrap();
    // Copy the spilled database and its journal while the transaction is open.
    // The copy has the interrupted transaction's files without its live locks.
    let journal = directory.0.join("catalog.sqlite-journal");
    fs::copy(&source, &path).unwrap();
    fs::copy(directory.0.join("source.sqlite-journal"), &journal).unwrap();
    transaction.rollback().unwrap();

    let main_bytes = fs::read(&path).unwrap();
    let journal_bytes = fs::read(&journal).unwrap();
    assert_ne!(main_bytes, before);
    let reader = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let recovery_error = reader
        .pragma_query_value(None, "application_id", |row| row.get::<_, i64>(0))
        .unwrap_err();
    assert_eq!(
        recovery_error.sqlite_error().unwrap().extended_code,
        rusqlite::ffi::SQLITE_READONLY_ROLLBACK
    );
    drop(reader);
    assert_eq!(open_write(&path).unwrap_err(), from_sqlite(recovery_error));
    assert_eq!(fs::read(&path).unwrap(), main_bytes);
    assert_eq!(fs::read(&journal).unwrap(), journal_bytes);
}

#[test]
fn migration_revalidates_an_empty_database_after_the_write_lock_is_acquired() {
    let directory = TestDir::new("identity-under-lock");
    let path = directory.catalog();
    let mut writer = Connection::open(&path).unwrap();
    let probe = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    assert_eq!(check_catalog(&probe, SCHEMA_VERSION, true), Ok(0));
    drop(probe);

    let other = Connection::open(&path).unwrap();
    other
        .execute_batch("CREATE TABLE foreign_table (id INTEGER)")
        .unwrap();
    let before = fs::read(&path).unwrap();

    assert_eq!(
        migrate_with(&mut writer, MIGRATIONS, &|_, _| Ok(())),
        Err(CatalogError::NotACatalog)
    );
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(pragma::<i64>(&writer, "application_id"), 0);
    assert_eq!(pragma::<i64>(&writer, "user_version"), 0);
}

#[test]
fn wal_activation_failure_leaves_the_schema_unmigrated() {
    let directory = TestDir::new("wal-locked");
    let path = directory.catalog();
    let connection = Connection::open(&path).unwrap();
    connection.execute_batch("PRAGMA user_version = 0").unwrap();
    let before = fs::read(&path).unwrap();

    // A read transaction prevents the exclusive lock needed to enter WAL mode.
    let mut read_connection =
        Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let reader = read_connection.transaction().unwrap();
    assert_eq!(pragma::<i64>(&reader, "user_version"), 0);
    let error = open_write(&path).unwrap_err();
    assert!(matches!(error, CatalogError::Sqlite(_)), "{error:?}");
    reader.commit().unwrap();
    drop(read_connection);

    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(pragma::<String>(&connection, "journal_mode"), "delete");
    assert!(!schema_entry_exists(&connection, "images", "table"));
    let writer = open_write(&path).unwrap();
    assert_eq!(pragma::<String>(&writer, "journal_mode"), "wal");
    assert_eq!(pragma::<i64>(&writer, "user_version"), SCHEMA_VERSION);
}

#[test]
fn read_probe_blocks_rollback_journal_spill_until_the_writer_takes_over() {
    let directory = TestDir::new("probe-handoff");
    let path = directory.catalog();
    let mut writer = Connection::open(&path).unwrap();
    writer.execute_batch("PRAGMA user_version = 0").unwrap();
    let before = fs::read(&path).unwrap();
    let mut reader = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
    let probe = checked_probe(&mut reader, SCHEMA_VERSION).unwrap();

    let mut other = Connection::open(&path).unwrap();
    other
        .execute_batch("PRAGMA cache_size = 2; PRAGMA busy_timeout = 0;")
        .unwrap();
    let pending = other.transaction().unwrap();
    pending
        .execute_batch(
            "CREATE TABLE foreign_table (data BLOB);
         WITH RECURSIVE seq(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM seq WHERE n < 16)
         INSERT INTO foreign_table SELECT zeroblob(4096) FROM seq;",
        )
        .unwrap();
    assert_eq!(fs::read(&path).unwrap(), before);
    assert_eq!(
        pending.commit().unwrap_err().sqlite_error_code(),
        Some(ErrorCode::DatabaseBusy)
    );

    let (transaction, version) = begin_checked(&mut writer, probe, SCHEMA_VERSION).unwrap();
    assert_eq!(version, 0);
    assert!(!schema_entry_exists(&transaction, "foreign_table", "table"));
    transaction.rollback().unwrap();
}

#[test]
fn writer_retries_an_interrupted_migration_from_the_wal() {
    let directory = TestDir::new("interrupted-migration");
    let path = directory.catalog();
    let source = directory.0.join("source.sqlite");
    let mut connection = Connection::open(&source).unwrap();
    assert_eq!(
        connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    connection.execute_batch("PRAGMA cache_size = 2").unwrap();
    let transaction = connection.transaction().unwrap();
    transaction.execute_batch(MIGRATIONS[0]).unwrap();
    transaction
        .execute_batch(
            "CREATE TABLE unfinished (data BLOB);
         WITH RECURSIVE seq(n) AS (VALUES (1) UNION ALL SELECT n + 1 FROM seq WHERE n < 16)
         INSERT INTO unfinished SELECT zeroblob(4096) FROM seq;
         PRAGMA user_version = 1;",
        )
        .unwrap();
    fs::copy(&source, &path).unwrap();
    let copied = fs::copy(
        directory.0.join("source.sqlite-wal"),
        directory.0.join("catalog.sqlite-wal"),
    )
    .unwrap();
    assert!(copied > 32); // The uncommitted transaction has spilled WAL frames.
    transaction.rollback().unwrap();

    let writer = open_write(&path).unwrap();
    assert_eq!(pragma::<i64>(&writer, "user_version"), SCHEMA_VERSION);
    assert_eq!(pragma::<i64>(&writer, "application_id"), 0x52535443);
    assert!(schema_entry_exists(&writer, "images", "table"));
    assert!(!schema_entry_exists(&writer, "unfinished", "table"));
}

#[test]
fn nonpositive_catalog_versions_are_refused_unchanged() {
    let directory = TestDir::new("nonpositive");
    for version in [0, -5] {
        let path = directory.0.join(format!("catalog-{version}.sqlite"));
        make_catalog_with_version(&path, version);
        let before = fs::read(&path).unwrap();
        for open in [open_write, open_read] {
            assert_eq!(open(&path).unwrap_err(), CatalogError::NotACatalog);
            assert_eq!(fs::read(&path).unwrap(), before);
        }
    }
}

#[test]
fn another_programs_sqlite_file_is_refused_unchanged() {
    let directory = TestDir::new("foreign");
    let path = directory.catalog();
    Connection::open(&path)
        .unwrap()
        .execute_batch("CREATE TABLE t (id INTEGER PRIMARY KEY)")
        .unwrap();
    let before = fs::read(&path).unwrap();
    for open in [open_write, open_read] {
        assert_eq!(open(&path).unwrap_err(), CatalogError::NotACatalog);
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn non_sqlite_file_is_reported_as_damaged_and_left_unchanged() {
    let directory = TestDir::new("damaged");
    let path = directory.catalog();
    let before = [b'x'; 4096];
    fs::write(&path, before).unwrap();
    for open in [open_write, open_read] {
        assert!(matches!(open(&path), Err(CatalogError::Damaged(message)) if !message.is_empty()));
        assert_eq!(fs::read(&path).unwrap(), before);
    }
}

#[test]
fn failed_migration_rolls_back_tables_and_header() {
    let directory = TestDir::new("rollback");
    let path = directory.catalog();
    let mut connection = Connection::open(&path).unwrap();
    assert_eq!(
        connection
            .query_row("PRAGMA journal_mode = WAL", [], |row| row
                .get::<_, String>(0))
            .unwrap(),
        "wal"
    );
    let before = fs::read(&path).unwrap();
    let migrations = [MIGRATIONS[0], "INVALID SQL"];
    assert!(matches!(
        migrate_with(&mut connection, &migrations, &|_, _| Ok(())),
        Err(CatalogError::MigrationFailed { from: 0, to: 2, message }) if !message.is_empty()
    ));
    assert_eq!(pragma::<i64>(&connection, "user_version"), 0);
    assert_eq!(pragma::<i64>(&connection, "application_id"), 0);
    assert!(!schema_entry_exists(&connection, "volumes", "table"));
    drop(connection);
    assert_eq!(fs::read(&path).unwrap(), before);
}

#[test]
fn older_catalog_runs_only_missing_migrations() {
    let directory = TestDir::new("upgrade");
    let path = directory.catalog();
    let mut connection = open_write(&path).unwrap();
    let mut migrations = MIGRATIONS.to_vec();
    migrations.push("CREATE TABLE additional (id INTEGER PRIMARY KEY)");
    migrate_with(&mut connection, &migrations, &|_, _| Ok(())).unwrap();
    assert_eq!(
        pragma::<i64>(&connection, "user_version"),
        SCHEMA_VERSION + 1
    );
    assert!(schema_entry_exists(&connection, "additional", "table"));
}

#[test]
fn version_check_distinguishes_older_current_newer_and_invalid() {
    assert_eq!(
        check_version(1, 2, false),
        Err(CatalogError::OlderSchema {
            found: 1,
            supported: 2
        })
    );
    assert_eq!(check_version(1, 2, true), Ok(()));
    for writer in [false, true] {
        assert_eq!(
            check_version(3, 2, writer),
            Err(CatalogError::NewerSchema {
                found: 3,
                supported: 2
            })
        );
        assert_eq!(check_version(0, 2, writer), Err(CatalogError::NotACatalog));
        assert_eq!(check_version(-5, 2, writer), Err(CatalogError::NotACatalog));
        assert_eq!(check_version(2, 2, writer), Ok(()));
    }
}

#[test]
fn schema_checks_values_and_preserves_null_metadata() {
    let directory = TestDir::new("constraints");
    let connection = open_write(&directory.catalog()).unwrap();
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (1, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (1, 1, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime)
                 VALUES (1, 1, 'image.jpg', 10, 0);",
        )
        .unwrap();

    for statement in [
        "UPDATE images SET stars = 6 WHERE id = 1",
        "UPDATE images SET stars = 0 WHERE id = 1",
        "UPDATE images SET latitude = 91 WHERE id = 1",
        "INSERT INTO image_texts VALUES (1, 'city', 0, 'test city')",
    ] {
        let error = connection.execute(statement, []).unwrap_err();
        assert_eq!(
            error.sqlite_error_code(),
            Some(ErrorCode::ConstraintViolation)
        );
    }

    let values = connection
        .query_row(
            "SELECT file_type, stars, label, capture_time, camera, lens, focal_length,
                    aperture, exposure_time, iso, title, headline, description,
                    copyright_notice, city, country, location, latitude, longitude
             FROM images WHERE id = 1",
            [],
            |row| {
                (0..19)
                    .map(|column| row.get::<_, Value>(column))
                    .collect::<Result<Vec<_>, _>>()
            },
        )
        .unwrap();
    assert_eq!(values, vec![Value::Null; 19]);
}

#[test]
fn default_path_is_in_the_rawstride_folder_of_local_app_data() {
    match std::env::var_os("LOCALAPPDATA").filter(|data| !data.is_empty()) {
        Some(data) => assert_eq!(
            default_path(),
            Some(PathBuf::from(data).join("RawStride").join("catalog.sqlite"))
        ),
        None => assert_eq!(default_path(), None),
    }
}

fn image_record(file_name: impl Into<String>) -> ImageRecord {
    ImageRecord {
        volume_key: "test-volume".into(),
        folder: "photos".into(),
        file_name: file_name.into(),
        size: 12_345,
        mtime_ns: 1_700_000_000_000_000_000,
        sidecar_size: None,
        sidecar_mtime_ns: None,
        unreadable: false,
        file_type: None,
        stars: None,
        label: None,
        capture_time: None,
        xmp_capture_time: None,
        orientation: None,
        camera: None,
        lens: None,
        focal_length: None,
        aperture: None,
        exposure_time: None,
        iso: None,
        title: None,
        headline: None,
        description: None,
        copyright_notice: None,
        city: None,
        country: None,
        location: None,
        latitude: None,
        longitude: None,
        keywords: Vec::new(),
        person_shown: Vec::new(),
        creators: Vec::new(),
        other_languages: Vec::new(),
    }
}

fn write_batch(writer: &Writer, changes: Vec<Change>) -> Result<WriteReport, CatalogError> {
    writer.write(changes).unwrap().recv().unwrap()
}

fn read_record(reader: &Reader, record: &ImageRecord) -> Option<ImageRecord> {
    reader
        .image(&record.volume_key, &record.folder, &record.file_name)
        .unwrap()
}

fn set_thumbnail(image: &ImageRecord, jpeg: Option<&[u8]>) -> Change {
    Change::SetThumbnail {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        size: image.size,
        mtime: image.mtime_ns,
        orientation: image.orientation,
        jpeg: jpeg.map(<[u8]>::to_vec),
    }
}

fn read_thumbnail(reader: &Reader, image: &ImageRecord) -> Option<Vec<u8>> {
    reader
        .thumbnail(&image.volume_key, &image.folder, &image.file_name)
        .unwrap()
}

fn remove_image(image: &ImageRecord) -> Change {
    Change::Remove {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
    }
}

fn mark_missing(image: &ImageRecord) -> Change {
    Change::SetMissing {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        missing: true,
    }
}

#[test]
fn thumbnails_round_trip_with_or_without_a_jpeg_and_survive_writer_close() {
    let temp = TestDir::new("thumbs-%#-å");
    let path = temp.catalog();
    let mut image = image_record("picture.jpg");
    image.orientation = Some(6);
    let none = image_record("no-preview.raw");
    let mut descendant = image_record("child.jpg");
    descendant.folder = "photos\\child".into();
    let mut neighbour = image_record("neighbour.jpg");
    neighbour.folder = "photos-extra".into();
    let writer = Writer::start(&path).unwrap();
    assert_eq!(thumbnails_path(&path), temp.0.join("thumbnails.sqlite"));
    let reader = Reader::open(&path).unwrap();
    assert!(reader.connection.is_readonly("thumbs").unwrap());
    for (record, jpeg) in [
        (&image, Some(&b"jpeg"[..])),
        (&none, None),
        (&descendant, None),
        (&neighbour, None),
    ] {
        write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
        write_batch(&writer, vec![set_thumbnail(record, jpeg)]).unwrap();
    }
    assert_eq!(read_thumbnail(&reader, &image), Some(b"jpeg".to_vec()));
    assert_eq!(read_thumbnail(&reader, &none), None);
    let stamps = reader
        .thumbnail_stamps(&image.volume_key, &image.folder)
        .unwrap();
    assert_eq!(stamps.len(), 3);
    for record in [&image, &none, &descendant] {
        assert_eq!(
            stamps.get(&(record.folder.clone(), record.file_name.clone())),
            Some(&(record.size, record.mtime_ns, record.orientation)),
        );
    }
    drop(reader);
    writer.close().unwrap();
    assert!(thumbnails_path(&path).is_file());
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_thumbnail(&reader, &image), Some(b"jpeg".to_vec()));
}

#[test]
fn upsert_checks_each_thumbnail_stamp_field_and_preserves_a_matching_row() {
    let temp = TestDir::new("thumbs-upsert");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_record("picture.jpg");
    for stale in [
        ImageRecord {
            size: image.size + 1,
            ..image.clone()
        },
        ImageRecord {
            mtime_ns: image.mtime_ns + 1,
            ..image.clone()
        },
        ImageRecord {
            orientation: Some(3),
            ..image.clone()
        },
    ] {
        write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
        write_batch(&writer, vec![set_thumbnail(&image, Some(b"jpeg"))]).unwrap();
        let updated = ImageRecord {
            title: Some("New title".into()),
            ..image.clone()
        };
        write_batch(&writer, vec![Change::Upsert(updated)]).unwrap();
        assert_eq!(read_thumbnail(&reader, &image), Some(b"jpeg".to_vec()));

        write_batch(&writer, vec![Change::Upsert(stale.clone())]).unwrap();
        assert_eq!(read_thumbnail(&reader, &image), None);
        assert!(
            reader
                .thumbnail_stamps(&image.volume_key, &image.folder)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            reader
                .images_needing_thumbnails(&image.volume_key, &image.folder, 10)
                .unwrap(),
            vec![(
                stale.folder,
                stale.file_name,
                stale.size,
                stale.mtime_ns,
                stale.orientation
            )]
        );
    }
}

#[test]
fn thumbnail_writes_skip_missing_images_and_late_stamps() {
    let temp = TestDir::new("thumbs-late-write");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("picture.jpg");
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"early"))]).unwrap();
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_thumbnail(&reader, &image), None);
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"current"))]).unwrap();
    for old in [
        ImageRecord {
            size: image.size - 1,
            ..image.clone()
        },
        ImageRecord {
            mtime_ns: image.mtime_ns - 1,
            ..image.clone()
        },
        ImageRecord {
            orientation: Some(8),
            ..image.clone()
        },
    ] {
        write_batch(&writer, vec![set_thumbnail(&old, Some(b"late"))]).unwrap();
        assert_eq!(read_thumbnail(&reader, &image), Some(b"current".to_vec()));
    }
}

#[test]
fn thumbnail_rows_are_deleted_with_images_including_folder_cascades() {
    let temp = TestDir::new("thumbs-delete");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let removed = image_record("removed.jpg");
    let missing = image_record("missing.jpg");
    let mut child = image_record("child.jpg");
    child.folder = "photos\\child".into();
    let kept = ImageRecord {
        folder: "kept".into(),
        ..image_record("kept.jpg")
    };
    write_batch(
        &writer,
        vec![
            add_root(&removed.volume_key, "photos"),
            add_root(&removed.volume_key, "kept"),
        ],
    )
    .unwrap();
    for image in [&removed, &missing, &child, &kept] {
        write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
        write_batch(&writer, vec![set_thumbnail(image, Some(b"jpeg"))]).unwrap();
    }
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    let count = || {
        cache
            .query_row("SELECT COUNT(*) FROM thumbnails", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    assert_eq!(count(), 4);
    write_batch(&writer, vec![remove_image(&removed)]).unwrap();
    assert_eq!(count(), 3);
    write_batch(&writer, vec![remove_missing(&missing)]).unwrap();
    assert_eq!(count(), 3);
    write_batch(
        &writer,
        vec![mark_missing(&missing), remove_missing(&missing)],
    )
    .unwrap();
    assert_eq!(count(), 2);
    let report = write_batch(&writer, vec![remove_root(&removed.volume_key, "photos")]).unwrap();
    assert_eq!(report.removed, 1);
    assert_eq!(count(), 1);
    let reader = Reader::open(&path).unwrap();
    assert!(read_record(&reader, &child).is_none());
    assert_eq!(read_thumbnail(&reader, &kept), Some(b"jpeg".to_vec()));
}

#[test]
fn a_leftover_thumbnail_does_not_match_an_image_with_a_reused_id() {
    let temp = TestDir::new("thumbs-reused-id");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("old.jpg");
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"old"))]).unwrap();
    let id = search_image_id(&path, &image.file_name);
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    cache
        .execute_batch(
            "CREATE TRIGGER reject_cleanup BEFORE DELETE ON thumbnails
         BEGIN SELECT RAISE(ROLLBACK, 'cache delete failed'); END;",
        )
        .unwrap();
    let replacement = ImageRecord {
        size: image.size + 1,
        ..image_record("new.jpg")
    };
    write_batch(
        &writer,
        vec![remove_image(&image), Change::Upsert(replacement.clone())],
    )
    .unwrap();
    assert_eq!(search_image_id(&path, &replacement.file_name), id);
    assert_eq!(
        cache
            .query_row(
                "SELECT jpeg FROM thumbnails WHERE image_id = ?1",
                [id],
                |row| row.get::<_, Vec<u8>>(0)
            )
            .unwrap(),
        b"old"
    );
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_thumbnail(&reader, &replacement), None);
    assert!(
        reader
            .thumbnail_stamps(&replacement.volume_key, &replacement.folder)
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        reader
            .count_needing_thumbnails(&replacement.volume_key, &replacement.folder)
            .unwrap(),
        1
    );
}

#[test]
fn thumbnail_queue_filters_by_status_stamp_volume_and_root_and_obeys_limit() {
    let temp = TestDir::new("thumbs-queue");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let missing = image_record("missing.jpg");
    let unreadable = ImageRecord {
        unreadable: true,
        ..image_record("unreadable.jpg")
    };
    let ready = image_record("ready.jpg");
    let none = image_record("no-preview.jpg");
    let old = image_record("a.jpg");
    let changed = ImageRecord {
        orientation: Some(2),
        ..old.clone()
    };
    let child = ImageRecord {
        folder: "photos\\child".into(),
        ..image_record("b.jpg")
    };
    let neighbour = ImageRecord {
        folder: "photos-extra".into(),
        ..image_record("c.jpg")
    };
    let other = ImageRecord {
        volume_key: "other-volume".into(),
        ..image_record("d.jpg")
    };
    write_batch(
        &writer,
        [
            &missing,
            &unreadable,
            &ready,
            &none,
            &old,
            &child,
            &neighbour,
            &other,
        ]
        .into_iter()
        .cloned()
        .map(Change::Upsert)
        .collect(),
    )
    .unwrap();
    write_batch(
        &writer,
        vec![
            set_thumbnail(&ready, Some(b"jpeg")),
            set_thumbnail(&none, None),
            set_thumbnail(&old, None),
        ],
    )
    .unwrap();
    write_batch(
        &writer,
        vec![mark_missing(&missing), Change::Upsert(changed.clone())],
    )
    .unwrap();
    let reader = Reader::open(&path).unwrap();
    let found = |limit| {
        reader
            .images_needing_thumbnails(&changed.volume_key, "photos", limit)
            .unwrap()
    };
    let expected = vec![
        (
            changed.folder,
            changed.file_name,
            changed.size,
            changed.mtime_ns,
            changed.orientation,
        ),
        (
            child.folder,
            child.file_name,
            child.size,
            child.mtime_ns,
            child.orientation,
        ),
    ];
    assert_eq!(found(0), []);
    assert_eq!(found(1), expected[..1]);
    assert_eq!(found(usize::MAX), expected);
    assert_eq!(
        reader
            .count_needing_thumbnails(&changed.volume_key, "photos")
            .unwrap(),
        2
    );
}

#[test]
fn writer_rebuilds_invalid_thumbnail_files_and_keeps_catalog_rows() {
    let temp = TestDir::new("thumbs-rebuild");
    let path = temp.catalog();
    let cache = thumbnails_path(&path);
    let image = image_record("picture.jpg");
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    writer.close().unwrap();
    for invalid in ["garbage", "newer", "wrong-columns"] {
        fs::remove_file(&cache).unwrap();
        if invalid == "garbage" {
            fs::write(&cache, b"This is not a database").unwrap();
        } else {
            let connection = Connection::open(&cache).unwrap();
            let sql = if invalid == "newer" {
                "CREATE TABLE thumbnails(image_id INTEGER PRIMARY KEY, size INTEGER NOT NULL,
                    mtime INTEGER NOT NULL, orientation INTEGER, jpeg BLOB);
                 INSERT INTO thumbnails VALUES (1, 12345, 1700000000000000000, NULL, X'01');
                 PRAGMA user_version = 2;"
            } else {
                "CREATE TABLE thumbnails(image_id INTEGER PRIMARY KEY); PRAGMA user_version = 1;"
            };
            connection.execute_batch(sql).unwrap();
        }
        let writer = Writer::start(&path).unwrap();
        let reader = Reader::open(&path).unwrap();
        assert_eq!(read_record(&reader, &image), Some(image.clone()));
        assert_eq!(reader.image_count().unwrap(), 1);
        assert_eq!(
            reader
                .count_needing_thumbnails(&image.volume_key, &image.folder)
                .unwrap(),
            1
        );
        assert_eq!(read_thumbnail(&reader, &image), None);
        let connection = Connection::open(&cache).unwrap();
        assert_eq!(pragma::<i64>(&connection, "user_version"), 1);
        assert_eq!(
            connection
                .query_row("SELECT COUNT(*) FROM thumbnails", [], |row| row
                    .get::<_, i64>(0))
                .unwrap(),
            0
        );
        drop(connection);
        drop(reader);
        writer.close().unwrap();
    }
}

#[test]
fn writer_rebuilds_thumbnails_after_a_statement_hits_a_corrupt_page() {
    let temp = TestDir::new("thumbs-corrupt-page");
    let path = temp.catalog();
    let cache = thumbnails_path(&path);
    let image = image_record("picture.jpg");
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"old"))]).unwrap();
    writer.close().unwrap();

    let connection = Connection::open(&cache).unwrap();
    let root_page: i64 = connection
        .query_row(
            "SELECT rootpage FROM sqlite_schema WHERE name = 'thumbnails'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let page_size: i64 = pragma(&connection, "page_size");
    drop(connection);
    assert!(root_page > 1);
    {
        let mut file = fs::OpenOptions::new().write(true).open(&cache).unwrap();
        let offset = u64::try_from((root_page - 1) * page_size).unwrap();
        file.seek(SeekFrom::Start(offset)).unwrap();
        // The table's page type is invalid. The database header and schema page stay valid.
        file.write_all(&[0]).unwrap();
    }

    let writer = Writer::start(&path).unwrap();
    let other = image_record("other.jpg");
    assert!(matches!(
        write_batch(
            &writer,
            vec![
                Change::Upsert(other.clone()),
                set_thumbnail(&image, Some(b"new")),
            ]
        ),
        Err(CatalogError::Thumbnails(_))
    ));
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &image), Some(image.clone()));
    assert!(read_record(&reader, &other).is_none());
    assert_eq!(
        reader
            .count_needing_thumbnails(&image.volume_key, &image.folder)
            .unwrap(),
        1
    );
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"replacement"))]).unwrap();
    assert_eq!(
        read_thumbnail(&reader, &image),
        Some(b"replacement".to_vec())
    );
}

#[test]
fn writer_keeps_a_busy_thumbnail_file_and_allows_catalog_writes() {
    let temp = TestDir::new("thumbs-busy");
    let path = temp.catalog();
    let image = image_record("picture.jpg");
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    write_batch(&writer, vec![set_thumbnail(&image, Some(b"old"))]).unwrap();
    writer.close().unwrap();

    let holder = Connection::open(thumbnails_path(&path)).unwrap();
    holder
        .execute_batch(
            "PRAGMA locking_mode = EXCLUSIVE;
             CREATE TABLE holder_write (id INTEGER PRIMARY KEY);",
        )
        .unwrap();
    let writer = Writer::start(&path).unwrap();
    let other = image_record("other.jpg");
    write_batch(&writer, vec![Change::Upsert(other.clone())]).unwrap();
    let error = write_batch(&writer, vec![set_thumbnail(&image, Some(b"new"))]).unwrap_err();
    assert!(
        matches!(&error, CatalogError::Thumbnails(message)
            if message.contains("busy") || message.contains("locked")),
        "{error:?}"
    );
    writer.close().unwrap();
    drop(holder);

    let _writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &other), Some(other));
    assert_eq!(read_thumbnail(&reader, &image), Some(b"old".to_vec()));
}

#[cfg(windows)]
#[test]
fn removing_thumbnail_files_keeps_the_wal_when_the_main_file_is_held() {
    let temp = TestDir::new("thumbs-held-main");
    let cache = thumbnails_path(&temp.catalog());
    let holder = Connection::open(&cache).unwrap();
    holder
        .execute_batch("CREATE TABLE thumbnails (id INTEGER PRIMARY KEY);")
        .unwrap();

    // Keep the sidecar independently removable by holding the main file in rollback mode.
    let wal = with_suffix(&cache, "-wal");
    fs::write(&wal, b"cache WAL").unwrap();
    assert!(crate::remove_thumbnail_files(&cache).is_err());
    assert!(cache.is_file());
    assert_eq!(fs::read(&wal).unwrap(), b"cache WAL");
    drop(holder);
}

#[test]
fn unavailable_thumbnail_file_does_not_block_catalog_writes() {
    let temp = TestDir::new("thumbs-unavailable");
    let path = temp.catalog();
    fs::create_dir(thumbnails_path(&path)).unwrap();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("picture.jpg");
    write_batch(&writer, vec![Change::Upsert(image.clone())]).unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &image), Some(image.clone()));
    assert_eq!(read_thumbnail(&reader, &image), None);
    assert!(matches!(
        write_batch(
            &writer,
            vec![remove_image(&image), set_thumbnail(&image, Some(b"jpeg"))]
        ),
        Err(CatalogError::Thumbnails(_))
    ));
    assert!(read_record(&reader, &image).is_some());
    write_batch(&writer, vec![remove_image(&image)]).unwrap();
    assert_eq!(reader.image_count().unwrap(), 0);
}

#[test]
fn failed_thumbnail_statement_rolls_back_a_mixed_batch() {
    let temp = TestDir::new("thumbs-batch-rollback");
    let path = temp.catalog();
    let writer = Writer::start(&path).unwrap();
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    cache
        .execute_batch(
            "CREATE TRIGGER reject_jpeg BEFORE INSERT ON thumbnails WHEN NEW.jpeg IS NOT NULL
         BEGIN SELECT RAISE(ABORT, 'cache write failed'); END;",
        )
        .unwrap();
    let image = image_record("picture.jpg");
    assert!(matches!(
        write_batch(
            &writer,
            vec![
                Change::Upsert(image.clone()),
                set_thumbnail(&image, None),
                set_thumbnail(&image, Some(b"jpeg")),
            ]
        ),
        Err(CatalogError::Thumbnails(_))
    ));
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 0);
    assert_eq!(
        cache
            .query_row("SELECT COUNT(*) FROM thumbnails", [], |row| row
                .get::<_, i64>(0))
            .unwrap(),
        0
    );
    write_batch(&writer, vec![Change::Upsert(image)]).unwrap();
    assert_eq!(reader.image_count().unwrap(), 1);
}

#[test]
fn reader_without_thumbnails_opens_without_creating_the_file() {
    let temp = TestDir::new("thumbs-read-absent");
    let path = temp.catalog();
    drop(open_write(&path).unwrap());
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 0);
    assert_eq!(reader.thumbnail("vol", "", "image.jpg").unwrap(), None);
    assert!(matches!(
        reader.thumbnail_stamps("vol", ""),
        Err(CatalogError::Thumbnails(_))
    ));
    assert!(matches!(
        reader.images_needing_thumbnails("vol", "", 0),
        Err(CatalogError::Thumbnails(_))
    ));
    assert!(matches!(
        reader.count_needing_thumbnails("vol", ""),
        Err(CatalogError::Thumbnails(_))
    ));
    assert!(!thumbnails_path(&path).exists());
}

#[test]
fn writer_sets_the_thumbnail_file_to_wal() {
    let temp = TestDir::new("thumbs-wal");
    let path = temp.catalog();
    let _writer = Writer::start(&path).unwrap();
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    assert_eq!(pragma::<String>(&cache, "journal_mode"), "wal");
}

#[test]
fn setting_the_catalog_aside_removes_the_thumbnail_file_and_its_sidecars() {
    let temp = TestDir::new("thumbs-set-aside");
    let path = temp.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let cache = thumbnails_path(&path);
    let wal = with_suffix(&cache, "-wal");
    let shm = with_suffix(&cache, "-shm");
    fs::write(&wal, b"cache WAL").unwrap();
    fs::write(&shm, b"cache shared memory").unwrap();
    let saved = set_aside(&path, "2026-12-11", &CatalogIdentity::read(&path).unwrap()).unwrap();
    assert!(saved.is_file());
    assert!(!path.exists());
    for file in [cache, wal, shm] {
        assert!(!file.exists());
    }
}

fn image_values(connection: &Connection, file_name: &str) -> Vec<(String, i64, String, String)> {
    connection
        .prepare(
            "SELECT iv.field, iv.position, iv.text, iv.normalized FROM image_values AS iv
             JOIN images AS i ON i.id = iv.image_id WHERE i.file_name = ?1
             ORDER BY iv.field, iv.position",
        )
        .unwrap()
        .query_map([file_name], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn new_catalog_has_filter_values_and_xmp_columns() {
    let directory = TestDir::new("schema-three");
    let connection = open_write(&directory.catalog()).unwrap();

    assert_eq!(pragma::<i64>(&connection, "user_version"), SCHEMA_VERSION);
    assert!(schema_entry_exists(&connection, "image_values", "table"));
    assert!(schema_entry_exists(
        &connection,
        "image_values_field",
        "index"
    ));
    for column in ["orientation", "xmp_capture_time"] {
        assert!(
            connection
                .query_row(
                    "SELECT EXISTS (SELECT 1 FROM pragma_table_info('images') WHERE name = ?1)",
                    [column],
                    |row| row.get::<_, bool>(0),
                )
                .unwrap()
        );
    }
}

#[test]
fn upsert_replaces_filter_values_and_image_and_root_removal_cascade() {
    let directory = TestDir::new("image-values");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let record = ImageRecord {
        file_type: Some("RAW".into()),
        camera: Some("Camera".into()),
        lens: Some(" Lens ".into()),
        title: Some(" Title ".into()),
        headline: Some("Headline".into()),
        description: Some("Description".into()),
        copyright_notice: Some("Copyright".into()),
        city: Some(" ÅSA ".into()),
        country: Some("Sweden".into()),
        location: Some("Beach".into()),
        keywords: vec![" Zulu ".into(), " ".into(), "Alfa".into(), " Zulu ".into()],
        person_shown: vec![" Bo ".into(), "Ada".into()],
        creators: vec!["Cy".into(), "Di".into()],
        other_languages: vec![
            (LanguageField::Title, " Titel ".into()),
            (LanguageField::Description, "Text".into()),
            (LanguageField::CopyrightNotice, "Rättigheter".into()),
        ],
        ..image_record("Photo.RAW")
    };
    write_batch(
        &writer,
        vec![
            add_root(&record.volume_key, &record.folder),
            Change::Upsert(record.clone()),
        ],
    )
    .unwrap();
    let connection = open_read(&path).unwrap();
    let expected = [
        ("camera", 0, "Camera", "camera"),
        ("city", 0, "ÅSA", "åsa"),
        ("copyright_notice", 0, "Copyright", "copyright"),
        ("copyright_notice", 1, "Rättigheter", "rättigheter"),
        ("country", 0, "Sweden", "sweden"),
        ("creator", 0, "Cy", "cy"),
        ("creator", 1, "Di", "di"),
        ("description", 0, "Description", "description"),
        ("description", 1, "Text", "text"),
        ("file_name", 0, "Photo.RAW", "photo.raw"),
        ("file_type", 0, "RAW", "raw"),
        ("headline", 0, "Headline", "headline"),
        ("keywords", 0, "Zulu", "zulu"),
        ("keywords", 1, "Alfa", "alfa"),
        ("lens", 0, "Lens", "lens"),
        ("location", 0, "Beach", "beach"),
        ("person_shown", 0, "Bo", "bo"),
        ("person_shown", 1, "Ada", "ada"),
        ("title", 0, "Title", "title"),
        ("title", 1, "Titel", "titel"),
    ]
    .map(|(field, position, text, normalized)| {
        (field.into(), position, text.into(), normalized.into())
    });
    assert_eq!(image_values(&connection, &record.file_name), expected);

    let updated = ImageRecord {
        title: Some("New".into()),
        ..image_record(&record.file_name)
    };
    write_batch(&writer, vec![Change::Upsert(updated.clone())]).unwrap();
    assert_eq!(
        image_values(&connection, &record.file_name),
        [
            (
                "file_name".into(),
                0,
                "Photo.RAW".into(),
                "photo.raw".into()
            ),
            ("title".into(), 0, "New".into(), "new".into()),
        ]
    );

    let count = || {
        connection
            .query_row("SELECT COUNT(*) FROM image_values", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    write_batch(
        &writer,
        vec![Change::Remove {
            volume_key: record.volume_key.clone(),
            folder: record.folder.clone(),
            file_name: record.file_name,
        }],
    )
    .unwrap();
    assert_eq!(count(), 0);
    write_batch(&writer, vec![Change::Upsert(updated)]).unwrap();
    assert_eq!(count(), 2);
    write_batch(
        &writer,
        vec![remove_root(&record.volume_key, &record.folder)],
    )
    .unwrap();
    assert_eq!(count(), 0);
    writer.close().unwrap();
}

#[test]
fn xmp_orientation_and_capture_time_round_trip_and_handle_invalid_values() {
    let directory = TestDir::new("xmp-orientation-and-time");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let mut record = ImageRecord {
        orientation: Some(6),
        xmp_capture_time: Some("2024:02:03 04:05:06".into()),
        ..image_record("turned.raw")
    };
    assert!(record.clear_invalid().is_empty());
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    assert_eq!(read_record(&reader, &record), Some(record.clone()));

    for orientation in [9, 0] {
        record.orientation = Some(orientation);
        assert_eq!(record.clear_invalid(), ["orientation"]);
        assert_eq!(record.orientation, None);
    }
    record.xmp_capture_time = Some(" \t".into());
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    record.xmp_capture_time = None;
    assert_eq!(read_record(&reader, &record), Some(record.clone()));
    writer.close().unwrap();
}

fn create_schema_two(connection: &Connection) {
    connection.execute_batch(MIGRATIONS[0]).unwrap();
    connection.execute_batch(MIGRATIONS[1]).unwrap();
    connection.pragma_update(None, "user_version", 2).unwrap();
}

fn image_rows(connection: &Connection) -> Vec<Vec<Value>> {
    connection
        .prepare("SELECT * FROM images ORDER BY id")
        .unwrap()
        .query_map([], |row| {
            (0..row.as_ref().column_count())
                .map(|column| row.get::<_, Value>(column))
                .collect()
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

#[test]
fn schema_three_migration_preserves_images_and_starts_without_a_last_import() {
    let directory = TestDir::new("schema-four-migration");
    let path = directory.catalog();
    let mut connection = Connection::open(&path).unwrap();
    create_schema_two(&connection);
    migrate_with(&mut connection, &MIGRATIONS[..3], &|transaction, _| {
        transaction
            .execute_batch("CREATE INDEX image_values_field ON image_values(field, normalized)")
            .map_err(from_sqlite)
    })
    .unwrap();
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime, missing, orientation)
                 VALUES (30, 20, 'first.jpg', 10, 100, 1, 6),
                        (31, 20, 'second.jpg', 11, 101, 0, NULL);
             INSERT INTO image_values (image_id, field, position, text, normalized)
                 VALUES (30, 'file_name', 0, 'first.jpg', 'first.jpg'),
                        (31, 'file_name', 0, 'second.jpg', 'second.jpg');
             INSERT INTO search (rowid, text) VALUES (30, 'first.jpg'), (31, 'second.jpg');",
        )
        .unwrap();
    let mut expected = image_rows(&connection);
    assert_eq!(expected.len(), 2);
    for row in &mut expected {
        row.push(Value::Null);
    }
    drop(connection);

    Writer::start(&path).unwrap().close().unwrap();
    let connection = open_read(&path).unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), 6);
    assert_eq!(image_rows(&connection), expected);
    assert!(last_import_ids(&path).is_empty());
    let number_rows: i64 = connection
        .query_row("SELECT count(*) FROM last_import_number", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(number_rows, 0);
}

fn create_image_values_index(
    transaction: &Transaction<'_>,
    version: i64,
) -> Result<(), CatalogError> {
    if version == 3 {
        transaction
            .execute_batch("CREATE INDEX image_values_field ON image_values(field, normalized)")
            .map_err(from_sqlite)?;
    }
    Ok(())
}

#[test]
fn schema_four_migration_marks_only_images_with_positions_for_rereading() {
    let directory = TestDir::new("schema-five-migration");
    let path = directory.catalog();
    let mut connection = Connection::open(&path).unwrap();
    create_schema_two(&connection);
    migrate_with(
        &mut connection,
        &MIGRATIONS[..4],
        &create_image_values_index,
    )
    .unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), 4);
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime, file_type,
                                 latitude, longitude, sidecar_size, sidecar_mtime)
                 VALUES (30, 20, 'first.raw', 10, 100, 'RAW', 0.0, 18.5, 20, 200),
                        (31, 20, 'second.jpg', 11, 101, 'JPEG', -16.5, 72.5, NULL, NULL),
                        (32, 20, 'third.raw', 12, 102, 'RAW', NULL, NULL, 22, 202);
             UPDATE images SET missing = 1, stars = 3, label = 'Red', capture_time = 123,
                 camera = 'Camera', lens = 'Lens', focal_length = 50, aperture = 2.8,
                 exposure_time = 0.01, iso = 200, title = 'Title', headline = 'Headline',
                 description = 'Description', copyright_notice = 'Copyright', city = 'City',
                 country = 'Country', location = 'Location', unreadable = 1, orientation = 6,
                 xmp_capture_time = '2026-01-02T03:04:05';",
        )
        .unwrap();

    let (sidecar_size, sidecar_mtime) = {
        let statement = connection.prepare("SELECT * FROM images").unwrap();
        (
            statement.column_index("sidecar_size").unwrap(),
            statement.column_index("sidecar_mtime").unwrap(),
        )
    };
    let mut expected = image_rows(&connection);
    assert_eq!(expected.len(), 3);
    for row in &mut expected[..2] {
        row[sidecar_size] = Value::Integer(0);
        row[sidecar_mtime] = Value::Null;
    }
    for row in &mut expected {
        row.push(Value::Null);
    }
    drop(connection);

    Writer::start(&path).unwrap().close().unwrap();
    let connection = open_read(&path).unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), 6);
    assert_eq!(image_rows(&connection), expected);
}

#[test]
fn schema_five_migration_keeps_images_and_starts_without_editor_links() {
    let directory = TestDir::new("schema-six-migration");
    let path = directory.catalog();
    let mut connection = Connection::open(&path).unwrap();
    create_schema_two(&connection);
    migrate_with(
        &mut connection,
        &MIGRATIONS[..5],
        &create_image_values_index,
    )
    .unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), 5);
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO roots (volume_id, path) VALUES (10, 'photos');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime, missing, unreadable,
                                 orientation, title)
                 VALUES (30, 20, 'readable.jpg', 10, 100, 1, 0, 6, 'A title'),
                        (31, 20, 'unreadable.jpg', 11, 101, 0, 1, NULL, NULL);",
        )
        .unwrap();
    let mut expected = image_rows(&connection);
    assert_eq!(expected.len(), 2);
    for row in &mut expected {
        row.push(Value::Null);
    }
    drop(connection);

    Writer::start(&path).unwrap().close().unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(pragma::<i64>(&reader.connection, "user_version"), 6);
    assert_eq!(image_rows(&reader.connection), expected);
    assert_eq!(
        reader.unread_preserved(ROOT_VOLUME, "photos").unwrap(),
        vec![("photos".into(), "readable.jpg".into())]
    );
    assert_eq!(
        reader.root_profiles().unwrap(),
        vec![(ROOT_VOLUME.into(), "photos".into(), None)]
    );
    assert_eq!(editor_link_count(&reader), 0);
    assert!(schema_entry_exists(
        &reader.connection,
        "editor_links_export",
        "index"
    ));
}

#[test]
fn schema_two_migration_fills_the_same_values_as_upsert() {
    let directory = TestDir::new("schema-two-migration");
    let path = directory.catalog();
    let connection = Connection::open(&path).unwrap();
    create_schema_two(&connection);
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime, title, city)
             VALUES (40, 20, 'second.raw', 12345, 1700000000000000000, NULL, ' ÅSA '),
                    (30, 20, 'first.raw', 12345, 1700000000000000000, ' Title ', NULL);
             INSERT INTO keywords (id, text) VALUES (1, 'Öland'), (2, 'Alfa');
             INSERT INTO image_keywords (image_id, keyword_id) VALUES (30, 1), (30, 2), (40, 1);
             INSERT INTO image_texts (image_id, field, position, text)
             VALUES (30, 'person_shown', 1, 'Ada'), (30, 'person_shown', 0, 'Bo'),
                    (40, 'creator', 0, 'Di');
             INSERT INTO image_languages (image_id, field, position, text)
             VALUES (30, 'title', 1, 'Rubrik'), (30, 'title', 0, 'Titel'),
                    (40, 'description', 0, 'Beskrivning');",
        )
        .unwrap();
    drop(connection);

    let first = ImageRecord {
        title: Some(" Title ".into()),
        keywords: vec!["Alfa".into(), "Öland".into()],
        person_shown: vec!["Bo".into(), "Ada".into()],
        other_languages: vec![
            (LanguageField::Title, "Titel".into()),
            (LanguageField::Title, "Rubrik".into()),
        ],
        ..image_record("first.raw")
    };
    let second = ImageRecord {
        city: Some(" ÅSA ".into()),
        keywords: vec!["Öland".into()],
        creators: vec!["Di".into()],
        other_languages: vec![(LanguageField::Description, "Beskrivning".into())],
        ..image_record("second.raw")
    };
    let writer = Writer::start(&path).unwrap();
    let migrated = open_read(&path).unwrap();
    assert_eq!(pragma::<i64>(&migrated, "user_version"), SCHEMA_VERSION);
    assert_eq!(
        migrated.query_row(
            "SELECT COUNT(*) FROM images WHERE orientation IS NULL AND xmp_capture_time IS NULL",
            [],
            |row| row.get::<_, i64>(0),
        ).unwrap(),
        2
    );

    let fresh_path = directory.0.join("fresh.sqlite");
    let fresh_writer = Writer::start(&fresh_path).unwrap();
    let names = [first.file_name.clone(), second.file_name.clone()];
    write_batch(
        &fresh_writer,
        vec![Change::Upsert(first), Change::Upsert(second)],
    )
    .unwrap();
    let fresh = open_read(&fresh_path).unwrap();
    for name in names {
        let expected = image_values(&fresh, &name);
        assert!(!expected.is_empty());
        assert_eq!(image_values(&migrated, &name), expected);
    }
    fresh_writer.close().unwrap();
    writer.close().unwrap();
}

#[test]
fn schema_two_migration_matches_fresh_values_and_index() {
    let directory = TestDir::new("schema-two-values-and-index");
    let path = directory.catalog();
    let connection = Connection::open(&path).unwrap();
    create_schema_two(&connection);
    connection
        .execute_batch(
            "INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');
             INSERT INTO images (id, folder_id, file_name, size, mtime, title)
             VALUES (3, 20, 'third.raw', 12345, 1700000000000000000, NULL),
                    (2, 20, 'empty.raw', 12345, 1700000000000000000, NULL),
                    (1, 20, 'first.raw', 12345, 1700000000000000000, 'Main');
             INSERT INTO keywords (id, text) VALUES (1, 'Älg'), (2, 'zulu'), (3, 'Alfa');
             INSERT INTO image_keywords (image_id, keyword_id)
             VALUES (3, 1), (1, 1), (3, 2), (1, 3), (1, 2);
             INSERT INTO image_texts (image_id, field, position, text)
             VALUES (3, 'creator', 1, 'Ada'), (1, 'person_shown', 1, 'Bo'),
                    (3, 'person_shown', 0, 'Di'), (1, 'creator', 0, 'Eli'),
                    (3, 'creator', 0, 'Fran'), (1, 'person_shown', 0, 'Gail');
             INSERT INTO image_languages (image_id, field, position, text)
             VALUES (3, 'description', 1, 'Beskrivning'), (1, 'title', 1, 'Titel'),
                    (3, 'title', 0, 'Rubrique'), (1, 'copyright_notice', 0, 'Droits'),
                    (3, 'description', 0, 'Légende'), (1, 'title', 0, 'Rubrik'),
                    (1, 'description', 0, 'Description');",
        )
        .unwrap();
    drop(connection);

    let first = ImageRecord {
        title: Some("Main".into()),
        keywords: vec!["Alfa".into(), "zulu".into(), "Älg".into()],
        person_shown: vec!["Gail".into(), "Bo".into()],
        creators: vec!["Eli".into()],
        other_languages: vec![
            (LanguageField::Title, "Rubrik".into()),
            (LanguageField::Title, "Titel".into()),
            (LanguageField::Description, "Description".into()),
            (LanguageField::CopyrightNotice, "Droits".into()),
        ],
        ..image_record("first.raw")
    };
    let third = ImageRecord {
        keywords: vec!["zulu".into(), "Älg".into()],
        person_shown: vec!["Di".into()],
        creators: vec!["Fran".into(), "Ada".into()],
        other_languages: vec![
            (LanguageField::Title, "Rubrique".into()),
            (LanguageField::Description, "Légende".into()),
            (LanguageField::Description, "Beskrivning".into()),
        ],
        ..image_record("third.raw")
    };
    let migrated = open_write(&path).unwrap();
    let fresh_path = directory.0.join("fresh.sqlite");
    let writer = Writer::start(&fresh_path).unwrap();
    write_batch(
        &writer,
        vec![
            Change::Upsert(first),
            Change::Upsert(image_record("empty.raw")),
            Change::Upsert(third),
        ],
    )
    .unwrap();
    writer.close().unwrap();
    let fresh = open_read(&fresh_path).unwrap();

    let all_values = |connection: &Connection| -> Vec<[Value; 5]> {
        connection
            .prepare(
                "SELECT image_id, field, position, text, normalized FROM image_values
                 ORDER BY image_id, field, position",
            )
            .unwrap()
            .query_map([], |row| {
                Ok([
                    row.get(0)?,
                    row.get(1)?,
                    row.get(2)?,
                    row.get(3)?,
                    row.get(4)?,
                ])
            })
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(all_values(&migrated), all_values(&fresh));

    let value_index = |connection: &Connection| -> [String; 4] {
        connection
            .query_row(
                "SELECT type, name, tbl_name, sql FROM sqlite_schema
                 WHERE name = 'image_values_field'",
                [],
                |row| Ok([row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?]),
            )
            .unwrap()
    };
    assert_eq!(value_index(&migrated), value_index(&fresh));
}

#[test]
fn failed_schema_three_fill_rolls_back() {
    let directory = TestDir::new("schema-three-fill-failure");
    let mut connection = Connection::open(directory.catalog()).unwrap();
    create_schema_two(&connection);
    let before = schema_rows(&connection);
    let error = CatalogError::Sqlite("test fill failure".into());
    assert_eq!(
        migrate_with(&mut connection, MIGRATIONS, &|transaction, version| {
            if version == 3 {
                assert_eq!(pragma::<i64>(transaction, "user_version"), 2);
                assert!(schema_entry_exists(transaction, "image_values", "table"));
                return Err(error.clone());
            }
            Ok(())
        }),
        Err(CatalogError::MigrationFailed {
            from: 2,
            to: SCHEMA_VERSION,
            message: error.to_string()
        })
    );
    assert_eq!(pragma::<i64>(&connection, "user_version"), 2);
    assert!(!schema_entry_exists(&connection, "image_values", "table"));
    assert_eq!(schema_rows(&connection), before);
}

#[test]
fn schema_one_migrates_with_its_image_intact() {
    let directory = TestDir::new("schema-one-image");
    let path = directory.catalog();
    let mut record = image_record("old.raw");
    record.title = Some("Existing title".into());
    record.stars = Some(3);

    let connection = Connection::open(&path).unwrap();
    connection.execute_batch(MIGRATIONS[0]).unwrap();
    connection
        .execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO volumes (id, volume_key) VALUES (10, 'test-volume');
             INSERT INTO folders (id, volume_id, path) VALUES (20, 10, 'photos');",
        )
        .unwrap();
    connection
        .execute(
            "INSERT INTO images (id, folder_id, file_name, size, mtime, missing, title, stars)
             VALUES (30, 20, ?1, ?2, ?3, 1, ?4, ?5)",
            rusqlite::params![
                record.file_name,
                record.size,
                record.mtime_ns,
                record.title,
                record.stars
            ],
        )
        .unwrap();
    drop(connection);

    let writer = Writer::start(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), SCHEMA_VERSION);
    assert!(schema_entry_exists(&connection, "image_languages", "table"));
    assert_eq!(
        image_values(&connection, "old.raw"),
        [
            ("file_name".into(), 0, "old.raw".into(), "old.raw".into()),
            (
                "title".into(),
                0,
                "Existing title".into(),
                "existing title".into()
            ),
        ]
    );
    let columns: (i64, Option<i64>, Option<i64>, i64) = connection
        .query_row(
            "SELECT missing, sidecar_size, sidecar_mtime, unreadable FROM images WHERE id = 30",
            [],
            |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?)),
        )
        .unwrap();
    assert_eq!(columns, (1, None, None, 0));
    assert_eq!(
        read_record(&Reader::open(&path).unwrap(), &record),
        Some(record)
    );
    writer.close().unwrap();
}

#[test]
fn sidecar_unreadable_and_languages_round_trip() {
    let directory = TestDir::new("schema-two-fields");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let record = ImageRecord {
        sidecar_size: Some(5_760),
        sidecar_mtime_ns: Some(1_700_000_123_456_789_000),
        unreadable: true,
        other_languages: vec![
            (LanguageField::Title, "Soluppgång".into()),
            (LanguageField::Title, "Aube".into()),
            (LanguageField::CopyrightNotice, "Upphovsrätt".into()),
        ],
        ..image_record("dawn.raw")
    };
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    assert_eq!(read_record(&reader, &record), Some(record.clone()));
    let mut written = record.clone();
    written.other_languages.rotate_right(1);
    written
        .other_languages
        .insert(2, (LanguageField::Title, " \t ".into()));
    write_batch(&writer, vec![Change::Upsert(written)]).unwrap();
    assert_eq!(read_record(&reader, &record), Some(record));

    let replacement = image_record("dawn.raw");
    write_batch(&writer, vec![Change::Upsert(replacement.clone())]).unwrap();
    assert_eq!(read_record(&reader, &replacement), Some(replacement));
    writer.close().unwrap();
}

#[test]
fn reading_lists_twice_into_one_record_replaces_them() {
    let directory = TestDir::new("lists-read-twice");
    let path = directory.catalog();
    let record = ImageRecord {
        keywords: vec!["dawn".into(), "lake".into()],
        person_shown: vec!["Person A".into()],
        creators: vec!["Creator A".into()],
        other_languages: vec![
            (LanguageField::Title, "Soluppgång".into()),
            (LanguageField::Title, "Aube".into()),
            (LanguageField::CopyrightNotice, "Upphovsrätt".into()),
        ],
        ..image_record("twice.raw")
    };
    write_search_images(&path, [record.clone()]);
    let id = search_image_id(&path, "twice.raw");

    let connection = Connection::open(&path).unwrap();
    let mut lists = ImageLists::prepare(&connection).unwrap();
    let mut read = image_record("twice.raw");
    lists.read_into(id, &mut read).unwrap();
    assert_eq!(read, record);
    lists.read_into(id, &mut read).unwrap();
    assert_eq!(read, record);
}

#[test]
fn search_includes_title_and_description_languages() {
    let directory = TestDir::new("language-search");
    let path = directory.catalog();
    let record = ImageRecord {
        title: Some("Morning".into()),
        description: Some("Mist above the water".into()),
        other_languages: vec![
            (LanguageField::Title, "Sonnenaufgang".into()),
            (LanguageField::Description, "Brouillard".into()),
            (LanguageField::CopyrightNotice, "Upphovsrätt".into()),
        ],
        ..image_record("morning.raw")
    };
    let reader = write_search_images(&path, [record]);
    let id = search_image_id(&path, "morning.raw");
    assert_eq!(reader.search("sonnenaufgang").unwrap(), vec![id]);
    assert_eq!(reader.search("brouillard").unwrap(), vec![id]);
    assert!(reader.search("upphovsrätt").unwrap().is_empty());
}

#[test]
fn missing_changes_only_the_flag_and_upsert_clears_it() {
    let directory = TestDir::new("set-missing");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let record = ImageRecord {
        sidecar_size: Some(180),
        sidecar_mtime_ns: Some(1_700_000_000_000_000_010),
        unreadable: true,
        ..image_record("tracked.raw")
    };
    let set_missing = |volume_key: &str, file_name: &str, missing| Change::SetMissing {
        volume_key: volume_key.into(),
        folder: record.folder.clone(),
        file_name: file_name.into(),
        missing,
    };
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    let stamps = || reader.stamps(&record.volume_key, &record.folder).unwrap();
    let original = StoredStamp {
        folder: record.folder.clone(),
        file_name: record.file_name.clone(),
        size: record.size,
        mtime_ns: record.mtime_ns,
        sidecar_size: record.sidecar_size,
        sidecar_mtime_ns: record.sidecar_mtime_ns,
        missing: false,
        unreadable: true,
    };
    assert_eq!(stamps(), vec![original.clone()]);
    for (missing, count) in [(true, 1), (true, 0), (false, 1), (true, 1)] {
        let report = write_batch(
            &writer,
            vec![set_missing(&record.volume_key, &record.file_name, missing)],
        )
        .unwrap();
        assert_eq!(report.missing_changed, count);
        assert_eq!(
            stamps(),
            vec![StoredStamp {
                missing,
                ..original.clone()
            }]
        );
        assert_eq!(read_record(&reader, &record).as_ref(), Some(&record));
    }
    let report = write_batch(
        &writer,
        vec![set_missing(&record.volume_key, "absent.raw", true)],
    )
    .unwrap();
    assert_eq!(report.missing_changed, 0);
    assert_eq!(
        write_batch(&writer, vec![set_missing("", &record.file_name, false)]),
        Err(CatalogError::InvalidRecord("volume_key".into()))
    );
    assert!(stamps()[0].missing);
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    assert_eq!(stamps(), vec![original]);
    writer.close().unwrap();
}

#[test]
fn clear_invalid_removes_out_of_range_ratings_and_invalid_positions() {
    let directory = TestDir::new("clear-invalid");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    for stars in [0, 6, -2] {
        let mut record = ImageRecord {
            stars: Some(stars),
            ..image_record("rating.raw")
        };
        assert_eq!(record.clear_invalid(), vec!["stars"]);
        assert_eq!(record.stars, None);
    }
    for (latitude, longitude) in [(95.0, 14.0), (55.0, f64::NAN), (55.0, 181.0)] {
        let mut record = ImageRecord {
            latitude: Some(latitude),
            longitude: Some(longitude),
            ..image_record("position.raw")
        };
        assert_eq!(record.clear_invalid(), vec!["latitude", "longitude"]);
        assert_eq!((record.latitude, record.longitude), (None, None));
    }
    let mut partial = ImageRecord {
        latitude: Some(55.0),
        ..image_record("partial.raw")
    };
    assert_eq!(partial.clear_invalid(), vec!["latitude"]);
    assert_eq!(partial.latitude, None);
    let mut valid = ImageRecord {
        stars: Some(-1),
        latitude: Some(-90.0),
        longitude: Some(180.0),
        ..image_record("valid.raw")
    };
    let original = valid.clone();
    assert!(valid.clear_invalid().is_empty());
    assert_eq!(valid, original);

    let mut bad = ImageRecord {
        stars: Some(6),
        latitude: Some(95.0),
        longitude: Some(14.0),
        ..image_record("bad.raw")
    };
    assert!(
        write_batch(
            &writer,
            vec![Change::Upsert(valid.clone()), Change::Upsert(bad.clone())]
        )
        .is_err()
    );
    assert_eq!(reader.image_count().unwrap(), 0);
    assert_eq!(bad.clear_invalid(), vec!["stars", "latitude", "longitude"]);
    write_batch(
        &writer,
        vec![Change::Upsert(valid), Change::Upsert(bad.clone())],
    )
    .unwrap();
    assert_eq!(reader.image_count().unwrap(), 2);
    assert_eq!(read_record(&reader, &bad), Some(bad));
    writer.close().unwrap();
}

#[test]
fn stamps_match_volume_exact_path_and_descendants_in_byte_order() {
    let directory = TestDir::new("stamp-paths");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        [
            ("test-volume", "Photos2", "prefix.raw"),
            ("test-volume", "photos\\2024", "case.raw"),
            ("other-volume", "Photos", "other.raw"),
            ("test-volume", "Photos\\2024", "child.raw"),
            ("test-volume", "Photos", "a.raw"),
            ("test-volume", "Photos", "Z.raw"),
        ]
        .map(|(volume_key, folder, file_name)| ImageRecord {
            volume_key: volume_key.into(),
            folder: folder.into(),
            ..image_record(file_name)
        }),
    );
    assert!(reader.roots().unwrap().is_empty());
    let stamps = reader.stamps("test-volume", "Photos").unwrap();
    let paths: Vec<_> = stamps
        .iter()
        .map(|stamp| (stamp.folder.as_str(), stamp.file_name.as_str()))
        .collect();
    assert_eq!(
        paths,
        [
            ("Photos", "Z.raw"),
            ("Photos", "a.raw"),
            ("Photos\\2024", "child.raw")
        ]
    );
    assert_eq!(reader.stamps("test-volume", "").unwrap().len(), 5);
}

#[test]
fn folder_stamps_match_only_the_exact_folder_and_volume_in_byte_order() {
    let directory = TestDir::new("one-folder-stamps");
    let reader = write_search_images(
        &directory.catalog(),
        [
            ("test-volume", "Photos\\Child", "child.raw"),
            ("test-volume", "Photos", "a.raw"),
            ("test-volume", "Photos", "Z.raw"),
            ("test-volume", "photos", "case.raw"),
            ("other-volume", "Photos", "other.raw"),
            ("test-volume", "", "root.raw"),
        ]
        .map(|(volume_key, folder, file_name)| ImageRecord {
            volume_key: volume_key.into(),
            folder: folder.into(),
            ..image_record(file_name)
        }),
    );
    let stamps = reader.folder_stamps("test-volume", "Photos").unwrap();
    assert_eq!(
        stamps
            .iter()
            .map(|stamp| stamp.file_name.as_str())
            .collect::<Vec<_>>(),
        ["Z.raw", "a.raw"]
    );
    assert_eq!(stamps, reader.stamps("test-volume", "Photos").unwrap()[..2]);
    let volume_root = reader.folder_stamps("test-volume", "").unwrap();
    assert_eq!(volume_root.len(), 1);
    assert_eq!(volume_root[0].file_name, "root.raw");
}

#[test]
fn root_counts_include_missing_and_unreadable_images_and_empty_roots() {
    let directory = TestDir::new("root-counts");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root("test-volume", "Photos"),
            add_root("test-volume", "Empty"),
            Change::Upsert(ImageRecord {
                folder: "Photos".into(),
                ..image_record("present.raw")
            }),
            Change::Upsert(ImageRecord {
                folder: "Photos\\2024".into(),
                ..image_record("missing.raw")
            }),
            Change::Upsert(ImageRecord {
                folder: "Photos".into(),
                unreadable: true,
                ..image_record("unreadable.raw")
            }),
            Change::SetMissing {
                volume_key: "test-volume".into(),
                folder: "Photos\\2024".into(),
                file_name: "missing.raw".into(),
                missing: true,
            },
        ],
    )
    .unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(
        reader.root_counts().unwrap(),
        vec![
            RootCounts {
                volume_key: "test-volume".into(),
                path: "Empty".into(),
                images: 0,
                missing: 0,
                unreadable: 0
            },
            RootCounts {
                volume_key: "test-volume".into(),
                path: "Photos".into(),
                images: 3,
                missing: 1,
                unreadable: 1
            },
        ]
    );
    writer.close().unwrap();
}

#[test]
fn reopening_the_latest_schema_preserves_schema_and_data() {
    let directory = TestDir::new("reopen-schema-three");
    let path = directory.catalog();
    let record = ImageRecord {
        sidecar_size: Some(100),
        sidecar_mtime_ns: Some(1_700_000_000_000_000_001),
        other_languages: vec![(LanguageField::Description, "Strand".into())],
        ..image_record("shore.raw")
    };
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    writer.close().unwrap();
    let connection = Connection::open(&path).unwrap();
    let before = schema_rows(&connection);
    assert_eq!(pragma::<i64>(&connection, "user_version"), SCHEMA_VERSION);
    let values = image_values(&connection, &record.file_name);
    drop(connection);

    let writer = Writer::start(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    assert_eq!(pragma::<i64>(&connection, "user_version"), SCHEMA_VERSION);
    assert_eq!(schema_rows(&connection), before);
    assert_eq!(image_values(&connection, &record.file_name), values);
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &record), Some(record));
    writer.close().unwrap();
}

#[test]
fn all_image_fields_round_trip() {
    let directory = TestDir::new("all-fields");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let mut record = ImageRecord {
        file_type: Some("JPEG".into()),
        stars: Some(-1),
        label: Some("Blue".into()),
        capture_time: Some(1_640_000_000),
        camera: Some("Test Camera".into()),
        lens: Some("Test Lens".into()),
        focal_length: Some(85.0),
        aperture: Some(2.8),
        exposure_time: Some(0.002),
        iso: Some(400.0),
        title: Some("Sunrise".into()),
        headline: Some("A cold morning".into()),
        description: Some("Mist above the water".into()),
        copyright_notice: Some("Test copyright".into()),
        city: Some("Malmö".into()),
        country: Some("Sweden".into()),
        location: Some("The harbour".into()),
        latitude: Some(55.6049),
        longitude: Some(13.0038),
        keywords: vec!["öresund".into(), "sunrise".into(), "Water".into()],
        person_shown: vec!["Zoe".into(), "Ada".into()],
        creators: vec!["Lin".into(), "Bo".into()],
        ..image_record("sunrise.jpg")
    };
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    record.keywords.sort();
    assert_eq!(read_record(&reader, &record), Some(record));
    writer.close().unwrap();
}

#[test]
fn absent_blank_and_non_finite_metadata_is_stored_as_null_or_omitted() {
    let directory = TestDir::new("optional-metadata");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let required = image_record("required.jpg");
    let blank = ImageRecord {
        title: Some("   ".into()),
        iso: Some(f64::NAN),
        latitude: Some(f64::INFINITY),
        keywords: vec![" ".into()],
        ..image_record("blank.jpg")
    };
    let lists = ImageRecord {
        label: Some(" Blue ".into()),
        keywords: vec![" ".into(), " Water ".into(), " Water ".into()],
        person_shown: vec![" ".into(), " Zoe ".into(), "Ada".into()],
        creators: vec!["Lin".into(), " ".into(), "Bo".into()],
        ..image_record("lists.jpg")
    };
    write_batch(
        &writer,
        vec![
            Change::Upsert(required.clone()),
            Change::Upsert(blank),
            Change::Upsert(lists),
        ],
    )
    .unwrap();
    assert_eq!(read_record(&reader, &required), Some(required));
    let blank = image_record("blank.jpg");
    assert_eq!(read_record(&reader, &blank), Some(blank));
    let expected = ImageRecord {
        label: Some(" Blue ".into()),
        keywords: vec![" Water ".into()],
        person_shown: vec![" Zoe ".into(), "Ada".into()],
        creators: vec!["Lin".into(), "Bo".into()],
        ..image_record("lists.jpg")
    };
    assert_eq!(read_record(&reader, &expected), Some(expected));
    let connection = open_read(&path).unwrap();
    let mut positions = connection
        .prepare("SELECT position FROM image_texts ORDER BY field, position")
        .unwrap();
    let positions = positions
        .query_map([], |row| row.get::<_, i64>(0))
        .unwrap()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert_eq!(positions, [0, 1, 0, 1]);
    writer.close().unwrap();
}

#[test]
fn upsert_replaces_metadata_in_place_and_clears_missing() {
    let directory = TestDir::new("update-image");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    let first = ImageRecord {
        title: Some("First".into()),
        keywords: vec!["first".into(), "shared".into()],
        person_shown: vec!["Zoe".into(), "Ada".into()],
        creators: vec!["Lin".into()],
        ..image_record("same.jpg")
    };
    write_batch(&writer, vec![Change::Upsert(first.clone())]).unwrap();
    let image_id = || {
        connection
            .query_row("SELECT id FROM images", [], |row| row.get::<_, i64>(0))
            .unwrap()
    };
    let original_id = image_id();
    connection
        .execute("UPDATE images SET missing = 1", [])
        .unwrap();
    assert_eq!(reader.image_count().unwrap(), 1);
    assert_eq!(read_record(&reader, &first), Some(first));
    let updated = ImageRecord {
        stars: Some(3),
        keywords: vec!["shared".into()],
        person_shown: vec!["Ada".into()],
        ..image_record("same.jpg")
    };
    write_batch(&writer, vec![Change::Upsert(updated.clone())]).unwrap();
    assert_eq!(read_record(&reader, &updated), Some(updated));
    assert_eq!(image_id(), original_id);
    assert_eq!(reader.image_count().unwrap(), 1);
    let missing: i64 = connection
        .query_row("SELECT missing FROM images", [], |row| row.get(0))
        .unwrap();
    assert_eq!(missing, 0);
    writer.close().unwrap();
}

#[test]
fn a_failed_batch_rolls_back_and_the_next_batch_commits() {
    let directory = TestDir::new("write-rollback");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let existing = image_record("existing.jpg");
    write_batch(&writer, vec![Change::Upsert(existing.clone())]).unwrap();
    let before = reader.image_count().unwrap();
    let candidate = image_record("new.jpg");
    let changes = vec![
        Change::Upsert(ImageRecord {
            stars: Some(2),
            keywords: vec!["rolled back".into()],
            ..existing.clone()
        }),
        Change::Upsert(candidate.clone()),
        Change::Upsert(ImageRecord {
            stars: Some(9),
            ..image_record("invalid.jpg")
        }),
    ];
    assert!(matches!(
        write_batch(&writer, changes),
        Err(CatalogError::Sqlite(_))
    ));
    assert_eq!(reader.image_count().unwrap(), before);
    assert_eq!(read_record(&reader, &existing), Some(existing));
    assert_eq!(read_record(&reader, &candidate), None);
    write_batch(&writer, vec![Change::Upsert(candidate.clone())]).unwrap();
    assert_eq!(read_record(&reader, &candidate), Some(candidate));
    assert_eq!(reader.image_count().unwrap(), before + 1);
    writer.close().unwrap();
}

#[test]
fn removes_cascade_and_unknown_images_do_not_create_rows() {
    let directory = TestDir::new("remove-images");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let record = ImageRecord {
        keywords: vec!["Water".into()],
        person_shown: vec!["Ada".into()],
        creators: vec!["Bo".into()],
        ..image_record("remove.jpg")
    };
    write_batch(&writer, vec![Change::Upsert(record.clone())]).unwrap();
    let connection = open_read(&path).unwrap();
    let counts = || -> [i64; 6] {
        connection
            .query_row(
                "SELECT (SELECT COUNT(*) FROM images), (SELECT COUNT(*) FROM image_keywords),
                        (SELECT COUNT(*) FROM image_texts), (SELECT COUNT(*) FROM keywords),
                        (SELECT COUNT(*) FROM volumes), (SELECT COUNT(*) FROM folders)",
                [],
                |row| {
                    Ok([
                        row.get(0)?,
                        row.get(1)?,
                        row.get(2)?,
                        row.get(3)?,
                        row.get(4)?,
                        row.get(5)?,
                    ])
                },
            )
            .unwrap()
    };
    assert_eq!(counts(), [1, 1, 2, 1, 1, 1]);
    let remove = Change::Remove {
        volume_key: record.volume_key,
        folder: record.folder,
        file_name: record.file_name,
    };
    assert_eq!(write_batch(&writer, vec![remove]).unwrap().removed, 1);
    let unknown = Change::Remove {
        volume_key: "unknown-volume".into(),
        folder: "unknown-folder".into(),
        file_name: "unknown.jpg".into(),
    };
    assert_eq!(write_batch(&writer, vec![unknown]).unwrap().removed, 0);
    assert_eq!(counts(), [0, 0, 0, 1, 1, 1]);
    writer.close().unwrap();
}

#[test]
fn queued_batches_are_applied_in_order() {
    let directory = TestDir::new("queue-order");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let first = ImageRecord {
        stars: Some(2),
        ..image_record("same.jpg")
    };
    let second = ImageRecord {
        stars: Some(4),
        ..first.clone()
    };
    let first_reply = writer.write(vec![Change::Upsert(first)]).unwrap();
    let second_reply = writer.write(vec![Change::Upsert(second.clone())]).unwrap();
    first_reply.recv().unwrap().unwrap();
    second_reply.recv().unwrap().unwrap();
    assert_eq!(read_record(&reader, &second), Some(second));
    writer.close().unwrap();
}

#[test]
fn a_reader_on_another_thread_only_sees_whole_batches() {
    let directory = TestDir::new("read-snapshots");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let ready = Barrier::new(2);
    thread::scope(|scope| {
        let reader = Reader::open(&path).unwrap();
        let reader_ready = &ready;
        let reading = scope.spawn(move || {
            // Read before releasing the writer to establish the initial snapshot.
            let initial = reader.image_count();
            reader_ready.wait();
            assert_eq!(initial.unwrap(), 0);
            for _ in 0..1_000_000 {
                let count = reader.image_count().unwrap();
                assert!(
                    count <= 1_000 && count.is_multiple_of(50),
                    "observed {count} images"
                );
                if count == 1_000 {
                    return;
                }
            }
            panic!("The reader did not see all 1,000 images within 1,000,000 reads.");
        });
        ready.wait();
        let replies: Vec<_> = (0..20)
            .map(|batch| {
                let changes = (0..50)
                    .map(|image| Change::Upsert(image_record(format!("{batch}-{image}.jpg"))))
                    .collect();
                writer.write(changes).unwrap()
            })
            .collect();
        for reply in replies {
            assert_eq!(reply.recv().unwrap().unwrap().upserted, 50);
        }
        reading.join().unwrap();
    });
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 1_000);
    writer.close().unwrap();
}

#[test]
fn closing_and_dropping_the_writer_drain_queued_batches() {
    let directory = TestDir::new("drain-queue");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let replies: Vec<_> = (0..5)
        .map(|index| {
            writer
                .write(vec![Change::Upsert(image_record(format!("{index}.jpg")))])
                .unwrap()
        })
        .collect();
    writer.close().unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 5);
    for reply in replies {
        assert_eq!(reply.recv().unwrap().unwrap().upserted, 1);
    }
    let writer = Writer::start(&path).unwrap();
    let reply = writer
        .write(vec![Change::Upsert(image_record("last.jpg"))])
        .unwrap();
    drop(writer);
    assert_eq!(reply.recv().unwrap().unwrap().upserted, 1);
    assert_eq!(reader.image_count().unwrap(), 6);
}

#[test]
fn public_open_reports_a_newer_catalog_and_a_missing_file() {
    let directory = TestDir::new("open-errors");
    let path = directory.catalog();
    assert!(Reader::open(&path).is_err());
    assert!(!path.exists());
    make_catalog_with_version(&path, SCHEMA_VERSION + 1);
    assert_eq!(
        Writer::start(&path).unwrap_err(),
        CatalogError::NewerSchema {
            found: SCHEMA_VERSION + 1,
            supported: SCHEMA_VERSION,
        }
    );
}

#[test]
fn dropping_a_reply_does_not_cancel_its_batch_or_stop_the_writer() {
    let directory = TestDir::new("dropped-reply");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let first = image_record("first.jpg");
    drop(writer.write(vec![Change::Upsert(first.clone())]).unwrap());
    let second = image_record("second.jpg");
    write_batch(&writer, vec![Change::Upsert(second.clone())]).unwrap();
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &first), Some(first));
    assert_eq!(read_record(&reader, &second), Some(second));
    writer.close().unwrap();
}

#[test]
fn blank_image_keys_fail_but_the_volume_root_is_a_valid_folder() {
    let directory = TestDir::new("image-keys");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let root = ImageRecord {
        folder: String::new(),
        ..image_record("root.jpg")
    };
    assert_eq!(
        write_batch(
            &writer,
            vec![
                Change::Upsert(root.clone()),
                Change::Upsert(image_record("  "))
            ],
        ),
        Err(CatalogError::InvalidRecord("file_name".into()))
    );
    assert_eq!(
        write_batch(
            &writer,
            vec![Change::Upsert(ImageRecord {
                volume_key: " \t".into(),
                ..root.clone()
            })],
        ),
        Err(CatalogError::InvalidRecord("volume_key".into()))
    );
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 0);
    write_batch(&writer, vec![Change::Upsert(root.clone())]).unwrap();
    assert_eq!(read_record(&reader, &root), Some(root));
    writer.close().unwrap();
}

#[test]
fn write_reports_count_each_upsert_and_only_deleted_images() {
    let directory = TestDir::new("write-report");
    let writer = Writer::start(&directory.catalog()).unwrap();
    let existing = image_record("old.jpg");
    write_batch(&writer, vec![Change::Upsert(existing.clone())]).unwrap();
    let new = image_record("new.jpg");
    assert_eq!(
        write_batch(
            &writer,
            vec![
                Change::Upsert(new.clone()),
                Change::Upsert(new),
                Change::Remove {
                    volume_key: existing.volume_key,
                    folder: existing.folder,
                    file_name: existing.file_name,
                },
            ],
        ),
        Ok(WriteReport {
            upserted: 2,
            removed: 1,
            roots_removed: 0,
            missing_changed: 0,
        })
    );
    assert_eq!(
        write_batch(&writer, Vec::new()),
        Ok(WriteReport {
            upserted: 0,
            removed: 0,
            roots_removed: 0,
            missing_changed: 0,
        })
    );
    writer.close().unwrap();
}

fn write_search_images(path: &Path, records: impl IntoIterator<Item = ImageRecord>) -> Reader {
    let writer = Writer::start(path).unwrap();
    write_batch(&writer, records.into_iter().map(Change::Upsert).collect()).unwrap();
    writer.close().unwrap();
    Reader::open(path).unwrap()
}

fn search_image_id(path: &Path, file_name: &str) -> i64 {
    open_read(path)
        .unwrap()
        .query_row(
            "SELECT id FROM images WHERE file_name = ?1",
            [file_name],
            |row| row.get(0),
        )
        .unwrap()
}

fn search_volume_image_id(path: &Path, volume_key: &str, folder: &str, file_name: &str) -> i64 {
    open_read(path)
        .unwrap()
        .query_row(
            "SELECT i.id FROM images AS i
             JOIN folders AS f ON f.id = i.folder_id
             JOIN volumes AS v ON v.id = f.volume_id
             WHERE v.volume_key = ?1 AND f.path = ?2 AND i.file_name = ?3",
            (volume_key, folder, file_name),
            |row| row.get(0),
        )
        .unwrap()
}

fn last_import_ids(path: &Path) -> Vec<i64> {
    open_read(path)
        .unwrap()
        .prepare("SELECT image_id FROM last_import ORDER BY image_id")
        .unwrap()
        .query_map([], |row| row.get(0))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn add_to_last_import(number: i64, image: &ImageRecord) -> Change {
    Change::AddToLastImport {
        number,
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
    }
}

fn remove_missing(image: &ImageRecord) -> Change {
    Change::RemoveMissing {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
    }
}

#[test]
fn last_import_persists_and_begin_import_clears_its_images() {
    let directory = TestDir::new("last-import");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let first = image_record("first.jpg");
    let second = image_record("second.jpg");
    write_batch(
        &writer,
        vec![
            Change::Upsert(first.clone()),
            Change::Upsert(second.clone()),
        ],
    )
    .unwrap();
    write_batch(
        &writer,
        vec![
            Change::BeginImport { number: 1 },
            add_to_last_import(1, &first),
            add_to_last_import(1, &second),
            add_to_last_import(1, &first),
        ],
    )
    .unwrap();
    let first_id = search_image_id(&path, &first.file_name);
    let second_id = search_image_id(&path, &second.file_name);
    assert_eq!(last_import_ids(&path), [first_id, second_id]);
    writer.close().unwrap();

    let writer = Writer::start(&path).unwrap();
    assert_eq!(last_import_ids(&path), [first_id, second_id]);
    write_batch(&writer, vec![Change::BeginImport { number: 2 }]).unwrap();
    assert!(last_import_ids(&path).is_empty());
    assert_eq!(
        read_record(&Reader::open(&path).unwrap(), &first),
        Some(first)
    );
}

#[test]
fn last_import_accepts_only_existing_images_with_the_latest_number() {
    let directory = TestDir::new("last-import-number");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("present.jpg");
    let unknown = image_record("unknown.jpg");
    write_batch(
        &writer,
        vec![Change::Upsert(image.clone()), add_to_last_import(5, &image)],
    )
    .unwrap();
    assert!(last_import_ids(&path).is_empty());

    write_batch(
        &writer,
        vec![
            Change::BeginImport { number: 5 },
            add_to_last_import(1, &image),
            add_to_last_import(5, &unknown),
        ],
    )
    .unwrap();
    assert!(last_import_ids(&path).is_empty());

    write_batch(&writer, vec![Change::BeginImport { number: 1 }]).unwrap();
    let number: i64 = open_read(&path)
        .unwrap()
        .query_row(
            "SELECT number FROM last_import_number WHERE id = 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(number, 1);
    write_batch(&writer, vec![add_to_last_import(1, &image)]).unwrap();
    assert_eq!(
        last_import_ids(&path),
        [search_image_id(&path, &image.file_name)]
    );
    write_batch(&writer, vec![Change::BeginImport { number: 1 }]).unwrap();
    assert!(last_import_ids(&path).is_empty());
}

#[test]
fn last_import_and_remove_missing_reject_an_empty_volume_key() {
    let directory = TestDir::new("last-import-empty-volume");
    let writer = Writer::start(&directory.catalog()).unwrap();
    let mut image = image_record("photo.jpg");
    image.volume_key.clear();
    for change in [add_to_last_import(1, &image), remove_missing(&image)] {
        assert!(matches!(
            write_batch(&writer, vec![change]),
            Err(CatalogError::InvalidRecord(field)) if field == "volume_key"
        ));
    }
}

#[test]
fn last_import_can_add_an_image_upserted_earlier_in_the_batch() {
    let directory = TestDir::new("last-import-batch");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("photo.jpg");
    write_batch(
        &writer,
        vec![
            Change::BeginImport { number: 1 },
            Change::Upsert(image.clone()),
            add_to_last_import(1, &image),
        ],
    )
    .unwrap();
    assert_eq!(
        last_import_ids(&path),
        [search_image_id(&path, &image.file_name)]
    );
}

#[test]
fn removing_an_image_removes_its_last_import_membership() {
    let directory = TestDir::new("last-import-remove");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_record("photo.jpg");
    write_batch(
        &writer,
        vec![
            Change::Upsert(image.clone()),
            Change::BeginImport { number: 1 },
            add_to_last_import(1, &image),
        ],
    )
    .unwrap();
    assert_eq!(
        last_import_ids(&path),
        [search_image_id(&path, &image.file_name)]
    );

    let report = write_batch(
        &writer,
        vec![Change::Remove {
            volume_key: image.volume_key,
            folder: image.folder,
            file_name: image.file_name,
        }],
    )
    .unwrap();
    assert_eq!(report.removed, 1);
    assert!(last_import_ids(&path).is_empty());
}

#[test]
fn remove_missing_cascades_and_spares_an_image_whose_mark_was_cleared() {
    let directory = TestDir::new("remove-missing");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let mut image = image_record("photo.jpg");
    image.other_languages = vec![(LanguageField::Title, "Alternate title".into())];
    let set_missing = |missing| Change::SetMissing {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        missing,
    };
    write_batch(
        &writer,
        vec![
            Change::Upsert(image.clone()),
            Change::BeginImport { number: 1 },
            add_to_last_import(1, &image),
            set_missing(true),
        ],
    )
    .unwrap();
    let id = search_image_id(&path, &image.file_name);
    let count = |sql| -> i64 {
        open_read(&path)
            .unwrap()
            .query_row(sql, [id], |row| row.get(0))
            .unwrap()
    };
    let values = "SELECT count(*) FROM image_values WHERE image_id = ?1";
    let languages = "SELECT count(*) FROM image_languages WHERE image_id = ?1";
    let search = "SELECT count(*) FROM search WHERE rowid = ?1";
    let value_count = count(values);
    assert!(value_count > 0);
    assert_eq!(count(languages), 1);
    assert_eq!(count(search), 1);

    let report = write_batch(&writer, vec![set_missing(false), remove_missing(&image)]).unwrap();
    assert_eq!(report.removed, 0);
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &image), Some(image.clone()));
    assert_eq!(count(values), value_count);
    assert_eq!(count(languages), 1);
    assert_eq!(count(search), 1);
    assert_eq!(last_import_ids(&path), [id]);

    let report = write_batch(&writer, vec![set_missing(true), remove_missing(&image)]).unwrap();
    assert_eq!(report.removed, 1);
    assert!(read_record(&reader, &image).is_none());
    assert_eq!(count(values), 0);
    assert_eq!(count(languages), 0);
    assert_eq!(count(search), 0);
    assert!(last_import_ids(&path).is_empty());
}

#[test]
fn a_failed_batch_rolls_back_remove_missing() {
    let directory = TestDir::new("remove-missing-rollback");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let missing = image_record("missing.jpg");
    let present = image_record("present.jpg");
    write_batch(
        &writer,
        vec![
            Change::Upsert(missing.clone()),
            Change::Upsert(present.clone()),
            Change::SetMissing {
                volume_key: missing.volume_key.clone(),
                folder: missing.folder.clone(),
                file_name: missing.file_name.clone(),
                missing: true,
            },
            Change::BeginImport { number: 1 },
            add_to_last_import(1, &missing),
        ],
    )
    .unwrap();
    let reader = Reader::open(&path).unwrap();
    let stored = read_record(&reader, &missing).unwrap();
    let missing_id = search_image_id(&path, &missing.file_name);
    let mut invalid = image_record("invalid.jpg");
    invalid.volume_key.clear();
    assert!(matches!(
        write_batch(&writer, vec![remove_missing(&missing), Change::Upsert(invalid)]),
        Err(CatalogError::InvalidRecord(field)) if field == "volume_key"
    ));
    assert_eq!(read_record(&reader, &missing), Some(stored));
    assert_eq!(read_record(&reader, &present), Some(present));
    assert_eq!(last_import_ids(&path), [missing_id]);
    assert_search_ids_match_images(&path);
}

fn assert_search_ids_match_images(path: &Path) {
    let connection = open_read(path).unwrap();
    let ids = |sql| -> Vec<i64> {
        connection
            .prepare(sql)
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap()
    };
    assert_eq!(
        ids("SELECT rowid FROM search ORDER BY rowid"),
        ids("SELECT id FROM images ORDER BY id")
    );
}

#[test]
fn search_finds_case_insensitive_substrings() {
    let directory = TestDir::new("search-substrings");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        [ImageRecord {
            keywords: vec!["fiskgjuse".into(), "bo".into()],
            ..image_record("x1.jpg")
        }],
    );
    let id = search_image_id(&path, "x1.jpg");
    for query in ["gjuse", "FISK", "fiskgjuse", "skg", "iskgjus"] {
        assert!(reader.search(query).unwrap().contains(&id), "{query}");
    }
    for query in ["fiskgjusar", "usebo"] {
        assert!(!reader.search(query).unwrap().contains(&id), "{query}");
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_covers_the_same_ten_fields_as_folder_search() {
    let directory = TestDir::new("search-fields");
    let path = directory.catalog();
    let cases = [
        ("badger", image_record("badger.jpg")),
        (
            "robin",
            ImageRecord {
                title: Some("robin".into()),
                ..image_record("x1.jpg")
            },
        ),
        (
            "heron",
            ImageRecord {
                headline: Some("heron".into()),
                ..image_record("x2.jpg")
            },
        ),
        (
            "panda",
            ImageRecord {
                description: Some("panda".into()),
                ..image_record("x3.jpg")
            },
        ),
        (
            "otter",
            ImageRecord {
                keywords: vec!["fox".into(), "otter".into()],
                ..image_record("x4.jpg")
            },
        ),
        (
            "alice",
            ImageRecord {
                person_shown: vec!["bob".into(), "alice".into()],
                ..image_record("x5.jpg")
            },
        ),
        (
            "harbour",
            ImageRecord {
                location: Some("harbour".into()),
                ..image_record("x6.jpg")
            },
        ),
        (
            "stockholm",
            ImageRecord {
                city: Some("stockholm".into()),
                ..image_record("x7.jpg")
            },
        ),
        (
            "sweden",
            ImageRecord {
                country: Some("sweden".into()),
                ..image_record("x8.jpg")
            },
        ),
        (
            "carol",
            ImageRecord {
                creators: vec!["david".into(), "carol".into()],
                ..image_record("x9.jpg")
            },
        ),
    ];
    let excluded = ImageRecord {
        copyright_notice: Some("copyrightword".into()),
        camera: Some("cameraword".into()),
        ..image_record("x10.jpg")
    };
    let reader = write_search_images(
        &path,
        cases
            .iter()
            .map(|(_, record)| record.clone())
            .chain([excluded]),
    );
    for (query, record) in cases {
        let id = search_image_id(&path, &record.file_name);
        assert!(reader.search(query).unwrap().contains(&id), "{query}");
    }
    let excluded_id = search_image_id(&path, "x10.jpg");
    for query in ["copyrightword", "cameraword"] {
        assert!(
            !reader.search(query).unwrap().contains(&excluded_id),
            "{query}"
        );
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_requires_every_word_and_allows_whitespace_only() {
    let directory = TestDir::new("search-several-words");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        [
            ImageRecord {
                title: Some("Sunset".into()),
                keywords: vec!["Beach".into()],
                ..image_record("x1.jpg")
            },
            ImageRecord {
                title: Some("Sunset".into()),
                ..image_record("x2.jpg")
            },
            ImageRecord {
                keywords: vec!["Beach".into()],
                ..image_record("x3.jpg")
            },
        ],
    );
    let mut ids = ["x1.jpg", "x2.jpg", "x3.jpg"].map(|name| search_image_id(&path, name));
    for query in ["sun beach", "SUN\u{2003}beach"] {
        assert_eq!(reader.search(query).unwrap(), [ids[0]], "{query}");
    }
    ids.sort_unstable();
    for query in ["", "   "] {
        assert_eq!(reader.search(query).unwrap(), ids, "{query:?}");
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_distinguishes_diacritics_in_trigrams_and_short_words() {
    let directory = TestDir::new("search-diacritics");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        ["Åsele", "Asele", "Öland", "Oland"]
            .into_iter()
            .enumerate()
            .map(|(index, city)| ImageRecord {
                city: Some(city.into()),
                ..image_record(format!("x{}.jpg", index + 1))
            }),
    );
    for (query, name) in [
        ("åse", "x1.jpg"),
        ("ase", "x2.jpg"),
        ("å", "x1.jpg"),
        ("öl", "x3.jpg"),
        ("ol", "x4.jpg"),
        ("öland", "x3.jpg"),
        ("oland", "x4.jpg"),
    ] {
        assert_eq!(
            reader.search(query).unwrap(),
            [search_image_id(&path, name)],
            "{query}"
        );
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_combines_short_substrings_and_trigrams() {
    let directory = TestDir::new("search-short");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        [
            ImageRecord {
                title: Some("Beach".into()),
                ..image_record("x1.jpg")
            },
            ImageRecord {
                title: Some("Beach".into()),
                keywords: vec!["fiskgjuse".into()],
                ..image_record("x2.jpg")
            },
            ImageRecord {
                keywords: vec!["fiskgjuse".into()],
                ..image_record("x3.jpg")
            },
        ],
    );
    let [beach, both, bird] =
        ["x1.jpg", "x2.jpg", "x3.jpg"].map(|name| search_image_id(&path, name));
    let mut beach_hits = [beach, both];
    beach_hits.sort_unstable();
    assert_eq!(reader.search("a").unwrap(), beach_hits);
    let mut bird_hits = [both, bird];
    bird_hits.sort_unstable();
    assert_eq!(reader.search("gj").unwrap(), bird_hits);
    assert_eq!(reader.search("gj beach").unwrap(), [both]);
    assert_eq!(reader.search("gj a").unwrap(), [both]);
    assert_search_ids_match_images(&path);
}

#[test]
fn search_treats_quotes_as_literal_text() {
    let directory = TestDir::new("search-quotes");
    let path = directory.catalog();
    let reader = write_search_images(&path, [image_record("x1.jpg")]);
    for query in ["a\"b", "x\"", "it's", "ab'c", "x' OR 1=1 --"] {
        assert!(reader.search(query).unwrap().is_empty(), "{query}");
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_finds_stored_quote_characters() {
    let directory = TestDir::new("search-stored-quotes");
    let path = directory.catalog();
    let reader = write_search_images(
        &path,
        [
            ImageRecord {
                title: Some("Say \"cheese\"".into()),
                ..image_record("x1.jpg")
            },
            ImageRecord {
                keywords: vec!["O'Brien".into()],
                ..image_record("x2.jpg")
            },
            ImageRecord {
                title: Some("Say cheese".into()),
                keywords: vec!["OBrien".into()],
                ..image_record("x3.jpg")
            },
        ],
    );
    // Words of fewer than three characters are matched without the full-text index.
    for (query, name) in [
        ("\"cheese\"", "x1.jpg"),
        ("say \"cheese\"", "x1.jpg"),
        ("\"c", "x1.jpg"),
        ("\"", "x1.jpg"),
        ("o'brien", "x2.jpg"),
        ("o'", "x2.jpg"),
        ("'", "x2.jpg"),
    ] {
        assert_eq!(
            reader.search(query).unwrap(),
            [search_image_id(&path, name)],
            "{query}"
        );
    }
    assert_search_ids_match_images(&path);
}

#[test]
fn search_tracks_updates_removals_and_batch_rollbacks() {
    let directory = TestDir::new("search-upkeep");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let original = ImageRecord {
        keywords: vec!["fiskgjuse".into()],
        ..image_record("x1.jpg")
    };
    write_batch(&writer, vec![Change::Upsert(original.clone())]).unwrap();
    let reader = Reader::open(&path).unwrap();
    let id = search_image_id(&path, &original.file_name);
    assert_eq!(reader.search("gjuse").unwrap(), [id]);

    let updated = ImageRecord {
        keywords: vec!["havsörn".into()],
        ..original.clone()
    };
    write_batch(&writer, vec![Change::Upsert(updated)]).unwrap();
    assert!(reader.search("gjuse").unwrap().is_empty());
    assert_eq!(reader.search("örn").unwrap(), [id]);

    let remove = Change::Remove {
        volume_key: original.volume_key.clone(),
        folder: original.folder.clone(),
        file_name: original.file_name.clone(),
    };
    let changes = vec![
        Change::Upsert(original),
        remove.clone(),
        Change::Upsert(ImageRecord {
            stars: Some(9),
            ..image_record("invalid.jpg")
        }),
    ];
    assert!(matches!(
        write_batch(&writer, changes),
        Err(CatalogError::Sqlite(_))
    ));
    assert!(reader.search("gjuse").unwrap().is_empty());
    assert_eq!(reader.search("örn").unwrap(), [id]);

    write_batch(&writer, vec![remove]).unwrap();
    for query in ["örn", "gjuse", "x1.jpg", ""] {
        assert!(reader.search(query).unwrap().is_empty(), "{query}");
    }
    assert_search_ids_match_images(&path);
}

const ROOT_VOLUME: &str = "test-volume";

fn add_root(volume_key: &str, path: &str) -> Change {
    Change::AddRoot {
        volume_key: volume_key.into(),
        label: None,
        letter: None,
        path: path.into(),
    }
}

fn remove_root(volume_key: &str, path: &str) -> Change {
    Change::RemoveRoot {
        volume_key: volume_key.into(),
        path: path.into(),
    }
}

fn remove_folder(volume_key: &str, path: &str) -> Change {
    Change::RemoveFolder {
        volume_key: volume_key.into(),
        path: path.into(),
    }
}

fn move_folder(volume_key: &str, from: &str, to: &str) -> Change {
    Change::MoveFolder {
        volume_key: volume_key.into(),
        from: from.into(),
        to: to.into(),
    }
}

fn move_volume(from: &str, to: &str, label: Option<&str>, letter: Option<char>) -> Change {
    Change::MoveVolume {
        from: from.into(),
        to: to.into(),
        label: label.map(str::to_owned),
        letter,
    }
}

fn image_in(folder: &str, name: &str) -> ImageRecord {
    ImageRecord {
        folder: folder.into(),
        ..image_record(name)
    }
}

fn editor_link_count(reader: &Reader) -> i64 {
    reader
        .connection
        .query_row("SELECT count(*) FROM editor_links", [], |row| row.get(0))
        .unwrap()
}

fn export_link() -> EditorLink {
    EditorLink {
        position: 4,
        program: "Export editor".into(),
        edit_file: None,
        edit_mtime_ns: None,
        export_file: Some("IMG_1.JPG".into()),
        export_mtime_ns: Some(1_700_000_000_000_000_000),
    }
}

fn set_links(image: &ImageRecord, links: Vec<EditorLink>) -> Change {
    Change::SetLinks {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        links,
    }
}

fn set_preserved_name(image: &ImageRecord, name: &str) -> Change {
    Change::SetPreservedName {
        volume_key: image.volume_key.clone(),
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        name: name.into(),
    }
}

fn set_root_profiles(volume_key: &str, path: &str, profiles: &str) -> Change {
    Change::SetRootProfiles {
        volume_key: volume_key.into(),
        path: path.into(),
        profiles: profiles.into(),
    }
}

#[test]
fn editor_links_are_replaced_in_position_order_and_follow_moved_images() {
    let directory = TestDir::new("editor-links");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let mut image = image_record("IMG_1.ARW");
    let unknown = image_record("unknown.arw");
    let export = export_link();
    let edit = EditorLink {
        position: 0,
        program: "Edit editor".into(),
        edit_file: Some(r"edits\IMG_1.edit".into()),
        edit_mtime_ns: Some(-1),
        export_file: None,
        export_mtime_ns: None,
    };
    let report = write_batch(
        &writer,
        vec![
            set_links(&unknown, vec![edit.clone()]),
            add_root(ROOT_VOLUME, "photos"),
            Change::Upsert(image.clone()),
            set_links(&image, vec![export.clone(), edit.clone()]),
        ],
    )
    .unwrap();
    assert_eq!(
        report,
        WriteReport {
            upserted: 1,
            removed: 0,
            roots_removed: 0,
            missing_changed: 0
        }
    );
    assert_eq!(reader.image_count().unwrap(), 1);
    assert_eq!(editor_link_count(&reader), 2);
    let mut expected = StoredLinks {
        folder: image.folder.clone(),
        file_name: image.file_name.clone(),
        links: vec![edit, export.clone()],
    };
    assert_eq!(
        reader.links(ROOT_VOLUME, "photos").unwrap(),
        vec![expected.clone()]
    );
    assert_eq!(
        reader.folder_links(ROOT_VOLUME, "photos").unwrap(),
        vec![expected.clone()]
    );

    write_batch(&writer, vec![set_links(&image, vec![export.clone()])]).unwrap();
    expected.links = vec![export.clone()];
    assert_eq!(
        reader.links(ROOT_VOLUME, "photos").unwrap(),
        vec![expected.clone()]
    );
    write_batch(&writer, vec![set_links(&image, vec![])]).unwrap();
    assert!(
        reader
            .folder_links(ROOT_VOLUME, "photos")
            .unwrap()
            .is_empty()
    );

    let child = image_in(r"photos\child", "IMG_2.ARW");
    write_batch(
        &writer,
        vec![
            Change::Upsert(child.clone()),
            set_links(&child, vec![export.clone()]),
            set_links(&image, vec![export.clone()]),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    assert_eq!(
        reader.folder_links(ROOT_VOLUME, "photos").unwrap(),
        vec![expected.clone()]
    );
    assert_eq!(
        reader.links(ROOT_VOLUME, "photos").unwrap(),
        vec![
            expected.clone(),
            StoredLinks {
                folder: child.folder,
                file_name: child.file_name,
                links: vec![export]
            },
        ]
    );
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "photos", "moved")]).unwrap();
    image.folder = "moved".into();
    expected.folder = image.folder.clone();
    assert!(reader.links(ROOT_VOLUME, "photos").unwrap().is_empty());
    assert_eq!(
        reader.folder_links(ROOT_VOLUME, "moved").unwrap(),
        vec![expected.clone()]
    );

    write_batch(
        &writer,
        vec![move_volume(ROOT_VOLUME, "new-volume", None, None)],
    )
    .unwrap();
    image.volume_key = "new-volume".into();
    assert!(reader.links(ROOT_VOLUME, "").unwrap().is_empty());
    assert_eq!(
        reader.folder_links("new-volume", "moved").unwrap(),
        vec![expected]
    );
    write_batch(&writer, vec![remove_image(&image)]).unwrap();
    assert!(
        reader
            .folder_links("new-volume", "moved")
            .unwrap()
            .is_empty()
    );
    assert_eq!(editor_link_count(&reader), 1);
    writer.close().unwrap();
}

#[test]
fn editor_links_cascade_when_removing_missing_images_and_catalog_folders() {
    let directory = TestDir::new("editor-links-cascade");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let missing = image_record("missing.arw");
    let present = image_record("present.arw");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            Change::Upsert(missing.clone()),
            Change::Upsert(present.clone()),
            set_links(&missing, vec![export_link()]),
            set_links(&present, vec![export_link()]),
            mark_missing(&missing),
        ],
    )
    .unwrap();
    assert_eq!(editor_link_count(&reader), 2);
    write_batch(&writer, vec![remove_missing(&missing)]).unwrap();
    assert_eq!(editor_link_count(&reader), 1);
    write_batch(&writer, vec![remove_root(ROOT_VOLUME, "photos")]).unwrap();
    assert_eq!(editor_link_count(&reader), 0);
    writer.close().unwrap();
}

#[test]
fn invalid_editor_link_changes_roll_back_the_whole_batch() {
    let directory = TestDir::new("editor-links-rollback");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_record("IMG_1.ARW");
    let export = export_link();
    write_batch(
        &writer,
        vec![
            Change::Upsert(image.clone()),
            set_links(&image, vec![export.clone()]),
        ],
    )
    .unwrap();
    let expected = reader.links(ROOT_VOLUME, "").unwrap();
    let replacement = EditorLink {
        position: 0,
        ..export.clone()
    };
    let no_files = EditorLink {
        export_file: None,
        export_mtime_ns: None,
        ..export
    };
    for links in [vec![replacement.clone(), replacement], vec![no_files]] {
        assert!(matches!(
            write_batch(
                &writer,
                vec![mark_missing(&image), set_links(&image, links)]
            ),
            Err(CatalogError::Sqlite(_))
        ));
        assert_eq!(reader.links(ROOT_VOLUME, "").unwrap(), expected);
        assert!(!reader.stamps(ROOT_VOLUME, "").unwrap()[0].missing);
    }
    let blank_volume = ImageRecord {
        volume_key: " ".into(),
        ..image
    };
    for change in [
        set_links(&blank_volume, vec![]),
        set_preserved_name(&blank_volume, ""),
        set_root_profiles(" ", "photos", ""),
    ] {
        assert_eq!(
            write_batch(&writer, vec![change]),
            Err(CatalogError::InvalidRecord("volume_key".into()))
        );
    }
    writer.close().unwrap();
}

#[test]
fn preserved_names_distinguish_unknown_absent_and_read_values() {
    let directory = TestDir::new("preserved-names");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_record("IMG_1.JPG");
    let child = image_in(r"photos\child", "IMG_2.JPG");
    let unknown = image_record("unknown.jpg");
    let other_volume = ImageRecord {
        volume_key: "other".into(),
        ..image.clone()
    };
    write_batch(
        &writer,
        vec![
            Change::Upsert(child.clone()),
            Change::Upsert(other_volume),
            set_preserved_name(&unknown, "unknown.ARW"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    let image_key = (image.folder.clone(), image.file_name.clone());
    assert_eq!(
        reader.unread_preserved(ROOT_VOLUME, "photos").unwrap(),
        vec![image_key.clone(), (child.folder, child.file_name)]
    );
    assert_eq!(
        reader
            .folder_unread_preserved(ROOT_VOLUME, "photos")
            .unwrap(),
        vec![image_key.clone()]
    );
    assert_eq!(reader.image_count().unwrap(), 3);

    for name in ["IMG_1.ARW", ""] {
        write_batch(
            &writer,
            vec![
                Change::Upsert(image.clone()),
                set_preserved_name(&image, name),
            ],
        )
        .unwrap();
        let stored: String = reader
            .connection
            .query_row(
                "SELECT i.preserved_name FROM images AS i
                 JOIN folders AS f ON f.id = i.folder_id JOIN volumes AS v ON v.id = f.volume_id
                 WHERE v.volume_key = ?1 AND i.file_name = ?2",
                [ROOT_VOLUME, &image.file_name],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(stored, name);
        assert!(
            reader
                .folder_unread_preserved(ROOT_VOLUME, "photos")
                .unwrap()
                .is_empty()
        );
    }
    write_batch(&writer, vec![Change::Upsert(image)]).unwrap();
    assert_eq!(
        reader
            .folder_unread_preserved(ROOT_VOLUME, "photos")
            .unwrap(),
        vec![image_key]
    );
    writer.close().unwrap();
}

#[test]
fn root_profiles_are_stored_only_for_roots_and_follow_folder_moves() {
    let directory = TestDir::new("root-profiles");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            add_root(ROOT_VOLUME, "Other"),
            add_root("another-volume", "photos"),
            Change::Upsert(image_in(r"photos\child", "IMG_1.ARW")),
            set_root_profiles(ROOT_VOLUME, "photos", "profile signature"),
            set_root_profiles(ROOT_VOLUME, r"photos\child", "no root"),
            set_root_profiles("unknown", "photos", "no volume"),
            add_root(ROOT_VOLUME, "photos"),
        ],
    )
    .unwrap();
    let mut expected = vec![
        ("another-volume".into(), "photos".into(), None),
        (ROOT_VOLUME.into(), "Other".into(), None),
        (
            ROOT_VOLUME.into(),
            "photos".into(),
            Some("profile signature".into()),
        ),
    ];
    assert_eq!(reader.root_profiles().unwrap(), expected);
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "photos", "moved")]).unwrap();
    expected[2].1 = "moved".into();
    assert_eq!(reader.root_profiles().unwrap(), expected);
    writer.close().unwrap();
}

fn folder_rows(path: &Path) -> Vec<(i64, String, String)> {
    open_read(path)
        .unwrap()
        .prepare(
            "SELECT f.id, v.volume_key, f.path FROM folders AS f
             JOIN volumes AS v ON v.id = f.volume_id ORDER BY f.id",
        )
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)))
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

type VolumeRow = (String, Option<String>, Option<String>, Option<i64>);

fn volume_rows(path: &Path) -> Vec<VolumeRow> {
    open_read(path)
        .unwrap()
        .prepare(
            "SELECT volume_key, label, last_letter, last_seen
             FROM volumes ORDER BY volume_key COLLATE BINARY",
        )
        .unwrap()
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?))
        })
        .unwrap()
        .collect::<Result<_, _>>()
        .unwrap()
}

fn root_paths(reader: &Reader, volume: &str) -> Vec<String> {
    reader
        .roots()
        .unwrap()
        .into_iter()
        .filter(|root| root.volume_key == volume)
        .map(|root| root.path)
        .collect()
}

fn table_count(db: &Connection, table: &str) -> i64 {
    db.query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
        row.get(0)
    })
    .unwrap()
}

#[test]
fn deleting_a_subfolder_clears_its_data_and_a_restore_starts_fresh() {
    let directory = TestDir::new("delete-subfolder");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let folder = r"Photos\Sommar";
    let empty = image_in(r"Photos\Sommar\Empty", "empty.jpg");
    let removed = [
        ImageRecord {
            keywords: vec!["peregrine".into()],
            creators: vec!["Lee".into()],
            ..image_in(folder, "first.jpg")
        },
        image_in(r"Photos\Sommar\Trip", "missing.jpg"),
        ImageRecord {
            unreadable: true,
            ..image_in(r"Photos\Sommar\Trip\Day", "bad.jpg")
        },
    ];
    let kept = [
        image_in("Photos", "parent.jpg"),
        image_in(r"Photos\Sommar 2", "next.jpg"),
        image_in(r"Photos\sommar", "case.jpg"),
        ImageRecord {
            volume_key: "other".into(),
            ..image_in(folder, "other.jpg")
        },
    ];
    let mut changes = vec![
        add_root(ROOT_VOLUME, "Photos"),
        add_root("other", folder),
        Change::BeginImport { number: 1 },
        Change::Upsert(empty.clone()),
        remove_image(&empty),
    ];
    for image in removed.iter().chain(&kept) {
        changes.extend([
            Change::Upsert(image.clone()),
            add_to_last_import(1, image),
            set_thumbnail(image, Some(b"jpeg")),
        ]);
    }
    changes.extend([
        set_links(&removed[0], vec![export_link()]),
        mark_missing(&removed[1]),
    ]);
    write_batch(&writer, changes).unwrap();
    let roots = reader.roots().unwrap();
    let folders = folder_rows(&path);
    let ids = kept
        .each_ref()
        .map(|image| search_image_id(&path, &image.file_name));
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    let db = &reader.connection;
    let dependent = ["image_keywords", "image_texts", "editor_links"];
    let kept_values = kept
        .each_ref()
        .map(|image| image_values(db, &image.file_name));
    assert_eq!(table_count(db, "image_values"), 9);
    assert_eq!(folders.len(), 8);
    assert_eq!(last_import_ids(&path).len(), 7);
    assert_eq!(table_count(&cache, "thumbnails"), 7);
    assert_eq!(reader.search("peregrine").unwrap().len(), 1);
    for table in dependent {
        assert!(table_count(db, table) > 0, "{table}");
    }

    let report = write_batch(&writer, vec![remove_folder(ROOT_VOLUME, folder)]).unwrap();
    assert_eq!((report.removed, report.roots_removed), (3, 0));
    assert_eq!(reader.roots().unwrap(), roots);
    assert_eq!(folder_rows(&path), folders[4..]);
    assert_eq!(last_import_ids(&path), ids);
    assert_eq!(table_count(&cache, "thumbnails"), 4);
    assert_eq!(table_count(db, "search"), 4);
    assert!(reader.search("peregrine").unwrap().is_empty());
    assert_eq!(table_count(db, "keywords"), 1);
    for table in dependent {
        assert_eq!(table_count(db, table), 0, "{table}");
    }
    assert_eq!(table_count(db, "image_values"), 4);
    for (image, values) in kept.iter().zip(kept_values) {
        assert_eq!(image_values(db, &image.file_name), values);
        assert_eq!(read_record(&reader, image), Some(image.clone()));
        assert_eq!(read_thumbnail(&reader, image), Some(b"jpeg".to_vec()));
        assert_eq!(reader.search(&image.file_name).unwrap().len(), 1);
    }
    for image in &removed {
        assert_eq!(read_record(&reader, image), None);
        let fresh = image_in(&image.folder, &image.file_name);
        write_batch(&writer, vec![Change::Upsert(fresh.clone())]).unwrap();
        assert_eq!(read_record(&reader, &fresh), Some(fresh.clone()));
        assert!(search_image_id(&path, &fresh.file_name) > ids[3]);
        assert_eq!(read_thumbnail(&reader, &fresh), None);
    }
    assert_eq!(last_import_ids(&path), ids);
}

#[test]
fn deleting_a_parent_then_the_last_root_sweeps_uncovered_images_only_with_the_volume() {
    let directory = TestDir::new("delete-roots");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let outside = image_in("Outside", "stray.jpg");
    let mut changes = vec![
        add_root(ROOT_VOLUME, r"Photos\A"),
        add_root(ROOT_VOLUME, r"Photos\B"),
        add_root(ROOT_VOLUME, "Photos 2"),
    ];
    for image in [
        image_in(r"Photos\A", "a.jpg"),
        image_in("Photos 2", "b.jpg"),
        outside.clone(),
    ] {
        changes.extend([
            Change::Upsert(image.clone()),
            set_thumbnail(&image, Some(b"jpeg")),
        ]);
    }
    write_batch(&writer, changes).unwrap();
    let volumes = volume_rows(&path);
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    let stray = search_image_id(&path, "stray.jpg");
    let report = write_batch(&writer, vec![remove_folder(ROOT_VOLUME, "Photos")]).unwrap();
    assert_eq!((report.removed, report.roots_removed), (1, 2));
    assert_eq!(root_paths(&reader, ROOT_VOLUME), ["Photos 2"]);
    assert_eq!(volume_rows(&path), volumes);
    assert_eq!(read_record(&reader, &outside), Some(outside.clone()));
    assert_eq!(reader.search("stray").unwrap(), [stray]);
    assert_eq!(read_thumbnail(&reader, &outside), Some(b"jpeg".to_vec()));
    assert_eq!(table_count(&cache, "thumbnails"), 2);

    let report = write_batch(&writer, vec![remove_folder(ROOT_VOLUME, "Photos 2")]).unwrap();
    assert_eq!((report.removed, report.roots_removed), (2, 1));
    assert!(volume_rows(&path).is_empty());
    assert!(reader.roots().unwrap().is_empty());
    assert!(folder_rows(&path).is_empty());
    assert_eq!(reader.image_count().unwrap(), 0);
    assert_eq!(table_count(&reader.connection, "search"), 0);
    assert_eq!(table_count(&cache, "thumbnails"), 0);
}

#[test]
fn deleting_on_a_volume_without_roots_keeps_the_volume_and_other_folders() {
    let directory = TestDir::new("delete-no-roots");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let kept = image_in("B", "kept.jpg");
    write_batch(
        &writer,
        vec![
            Change::Upsert(image_in("A", "gone.jpg")),
            Change::Upsert(kept.clone()),
            set_thumbnail(&kept, Some(b"jpeg")),
        ],
    )
    .unwrap();
    let volumes = volume_rows(&path);
    let report = write_batch(&writer, vec![remove_folder(ROOT_VOLUME, "A")]).unwrap();
    assert_eq!((report.removed, report.roots_removed), (1, 0));
    assert_eq!(volume_rows(&path), volumes);
    assert_eq!(read_record(&reader, &kept), Some(kept.clone()));
    assert_eq!(read_thumbnail(&reader, &kept), Some(b"jpeg".to_vec()));
}

#[test]
fn unknown_and_invalid_folder_deletions_leave_the_catalog_unchanged() {
    let directory = TestDir::new("delete-invalid");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_in("Photos", "existing.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image.clone()),
            set_thumbnail(&image, Some(b"jpeg")),
            Change::Upsert(image_in("Outside", "stray.jpg")),
        ],
    )
    .unwrap();
    let roots = reader.roots().unwrap();
    let folders = folder_rows(&path);
    let volumes = volume_rows(&path);
    let unchanged = || {
        assert_eq!(reader.roots().unwrap(), roots);
        assert_eq!(folder_rows(&path), folders);
        assert_eq!(volume_rows(&path), volumes);
        assert_eq!(reader.image_count().unwrap(), 2);
        assert_eq!(table_count(&reader.connection, "search"), 2);
        assert_eq!(read_record(&reader, &image), Some(image.clone()));
        assert_eq!(read_thumbnail(&reader, &image), Some(b"jpeg".to_vec()));
    };
    for change in [
        remove_folder("unknown", "Photos"),
        remove_folder(ROOT_VOLUME, "unknown"),
    ] {
        assert_eq!(
            write_batch(&writer, vec![change]),
            write_batch(&writer, vec![])
        );
        unchanged();
    }
    for key in ["", " "] {
        assert_eq!(
            write_batch(&writer, vec![remove_folder(key, "Photos")]),
            Err(CatalogError::InvalidRecord("volume_key".into()))
        );
        unchanged();
    }
    for folder in ["", r"\Photos", "Photos\\", "Photos/Trip", r"C:\Photos"] {
        assert_eq!(
            write_batch(&writer, vec![remove_folder(ROOT_VOLUME, folder)]),
            Err(CatalogError::InvalidRecord("path".into()))
        );
        unchanged();
    }
}

#[test]
fn a_later_error_rolls_back_folder_deletion_including_search_and_thumbnails() {
    let directory = TestDir::new("delete-rollback");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = ImageRecord {
        keywords: vec!["peregrine".into()],
        creators: vec!["Lee".into()],
        ..image_in("Photos", "rollback.jpg")
    };
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image.clone()),
            set_links(&image, vec![export_link()]),
            Change::BeginImport { number: 1 },
            add_to_last_import(1, &image),
            set_thumbnail(&image, Some(b"jpeg")),
            mark_missing(&image),
        ],
    )
    .unwrap();
    let id = search_image_id(&path, &image.file_name);
    let values = table_count(&reader.connection, "image_values");
    assert_move_error(
        &path,
        &writer,
        vec![
            remove_folder(ROOT_VOLUME, "Photos"),
            add_root("", "Invalid"),
        ],
        CatalogError::InvalidRecord("volume_key".into()),
    );
    assert_eq!(reader.search("peregrine").unwrap(), [id]);
    assert_eq!(last_import_ids(&path), [id]);
    assert_eq!(editor_link_count(&reader), 1);
    assert_eq!(table_count(&reader.connection, "image_values"), values);
    assert_eq!(read_thumbnail(&reader, &image), Some(b"jpeg".to_vec()));
}

fn assert_image_moved(reader: &Reader, original: &ImageRecord, to: &str) -> ImageRecord {
    let mut moved = original.clone();
    moved.folder = to.into();
    assert_eq!(read_record(reader, &moved), Some(moved.clone()));
    assert_eq!(read_record(reader, original), None);
    moved
}

fn assert_move_error(path: &Path, writer: &Writer, changes: Vec<Change>, expected: CatalogError) {
    let reader = Reader::open(path).unwrap();
    let roots = reader.roots().unwrap();
    let folders = folder_rows(path);
    let volumes = volume_rows(path);
    let stamps: Vec<_> = volumes
        .iter()
        .map(|(volume_key, _, _, _)| {
            reader
                .stamps(volume_key, "")
                .unwrap()
                .into_iter()
                .map(|stamp| {
                    (
                        stamp.clone(),
                        reader
                            .image(volume_key, &stamp.folder, &stamp.file_name)
                            .unwrap()
                            .unwrap(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let count = reader.image_count().unwrap();
    assert_eq!(write_batch(writer, changes), Err(expected));
    assert_eq!(reader.roots().unwrap(), roots);
    assert_eq!(folder_rows(path), folders);
    assert_eq!(volume_rows(path), volumes);
    let after: Vec<_> = volumes
        .iter()
        .map(|(volume_key, _, _, _)| {
            reader
                .stamps(volume_key, "")
                .unwrap()
                .into_iter()
                .map(|stamp| {
                    (
                        stamp.clone(),
                        reader
                            .image(volume_key, &stamp.folder, &stamp.file_name)
                            .unwrap()
                            .unwrap(),
                    )
                })
                .collect::<Vec<_>>()
        })
        .collect();
    assert_eq!(after, stamps);
    assert_eq!(reader.image_count().unwrap(), count);
    for disk in &stamps {
        for (_, image) in disk {
            assert_eq!(read_record(&reader, image), Some(image.clone()));
        }
    }
}

#[test]
fn moving_a_volume_moves_all_of_its_rows_and_updates_the_new_disk_details() {
    let directory = TestDir::new("move-volume");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let old = ROOT_VOLUME;
    let new = "new-disk";
    let images = [
        ImageRecord {
            volume_key: old.into(),
            folder: "Photos".into(),
            stars: Some(4),
            keywords: vec!["moved".into(), "water".into()],
            title: Some("Moved image".into()),
            ..image_record("move-a.jpg")
        },
        ImageRecord {
            volume_key: old.into(),
            folder: r"Archive\Trip".into(),
            unreadable: true,
            ..image_record("move-b.jpg")
        },
    ];
    let other = ImageRecord {
        volume_key: "other-disk".into(),
        folder: "Photos".into(),
        ..image_record("move-a.jpg")
    };
    let mut changes = vec![
        add_root(old, "Photos"),
        add_root(old, "Archive"),
        add_root("other-disk", "Photos"),
        Change::BeginImport { number: 9 },
    ];
    for image in &images {
        changes.extend([
            Change::Upsert(image.clone()),
            add_to_last_import(9, image),
            set_thumbnail(image, Some(b"moved-thumbnail")),
        ]);
    }
    changes.push(mark_missing(&images[1]));
    changes.extend([
        Change::Upsert(other.clone()),
        set_thumbnail(&other, Some(b"other-thumbnail")),
    ]);
    write_batch(&writer, changes).unwrap();

    let connection = Connection::open(&path).unwrap();
    connection
        .execute("UPDATE volumes SET last_seen = 1", [])
        .unwrap();
    let ids: Vec<_> = images
        .iter()
        .map(|image| search_volume_image_id(&path, old, &image.folder, &image.file_name))
        .collect();
    let old_stamps = reader.stamps(old, "").unwrap();
    let old_library = reader.library().unwrap();
    let old_counts = reader.root_counts().unwrap();
    let old_last_import = last_import_ids(&path);
    let search = reader.search("moved").unwrap();
    let other_volume = volume_rows(&path)
        .into_iter()
        .find(|row| row.0 == "other-disk")
        .unwrap();
    let other_stamps = reader.stamps("other-disk", "").unwrap();
    let other_id = search_volume_image_id(&path, "other-disk", &other.folder, &other.file_name);
    let other_thumbnail = read_thumbnail(&reader, &other);

    write_batch(
        &writer,
        vec![move_volume(old, new, Some("New label"), Some('g'))],
    )
    .unwrap();

    assert!(reader.stamps(old, "").unwrap().is_empty());
    assert_eq!(reader.stamps(new, "").unwrap(), { old_stamps.clone() });
    assert_eq!(root_paths(&reader, old), Vec::<String>::new());
    assert_eq!(root_paths(&reader, new), ["Archive", "Photos"]);
    assert_eq!(root_paths(&reader, "other-disk"), ["Photos"]);

    for (index, image) in images.iter().enumerate() {
        let moved = ImageRecord {
            volume_key: new.into(),
            ..image.clone()
        };
        assert_eq!(read_record(&reader, &moved), Some(moved.clone()));
        assert_eq!(read_record(&reader, image), None);
        assert_eq!(
            search_volume_image_id(&path, new, &moved.folder, &moved.file_name),
            ids[index]
        );
        assert_eq!(
            read_thumbnail(&reader, &moved),
            Some(b"moved-thumbnail".to_vec())
        );
    }
    assert_eq!(read_record(&reader, &other), Some(other.clone()));
    assert_eq!(reader.search("moved").unwrap(), search);
    assert_eq!(last_import_ids(&path), old_last_import);
    assert_eq!(
        volume_rows(&path)
            .into_iter()
            .find(|row| row.0 == "other-disk"),
        Some(other_volume)
    );
    assert_eq!(reader.stamps("other-disk", "").unwrap(), other_stamps);
    assert_eq!(read_record(&reader, &other), Some(other.clone()));
    assert_eq!(
        search_volume_image_id(&path, "other-disk", &other.folder, &other.file_name,),
        other_id
    );
    assert_eq!(read_thumbnail(&reader, &other), other_thumbnail);

    let roots = reader.roots().unwrap();
    let new_root = roots.iter().find(|root| root.volume_key == new).unwrap();
    assert_eq!(new_root.label.as_deref(), Some("New label"));
    assert_eq!(new_root.last_letter, Some('G'));
    assert_recent(new_root.last_seen);
    assert!(roots.iter().all(|root| root.volume_key != old));

    let mut expected_library = old_library;
    expected_library.folders = expected_library
        .folders
        .into_iter()
        .map(|(volume, path)| {
            if volume == old {
                (new.into(), path)
            } else {
                (volume, path)
            }
        })
        .collect();
    expected_library.folders.sort_by(|left, right| {
        left.0
            .as_bytes()
            .cmp(right.0.as_bytes())
            .then_with(|| left.1.as_bytes().cmp(right.1.as_bytes()))
    });
    assert_eq!(reader.library().unwrap(), expected_library);
    let mut expected_counts = old_counts;
    for count in &mut expected_counts {
        if count.volume_key == old {
            count.volume_key = new.into();
        }
    }
    expected_counts.sort_by(|left, right| {
        left.volume_key
            .as_bytes()
            .cmp(right.volume_key.as_bytes())
            .then_with(|| left.path.as_bytes().cmp(right.path.as_bytes()))
    });
    assert_eq!(reader.root_counts().unwrap(), expected_counts);

    write_batch(&writer, vec![move_volume(new, "gone", None, None)]).unwrap();
    let roots = reader.roots().unwrap();
    let gone = volume_rows(&path)
        .into_iter()
        .find(|row| row.0 == "gone")
        .unwrap();
    assert_eq!(gone.1, None);
    assert_eq!(gone.2, None);
    assert_recent(gone.3);
    assert!(roots.iter().all(|root| root.volume_key != old));
}

#[test]
fn moving_a_volume_with_none_clears_name_and_letter_and_same_key_is_a_no_op() {
    let directory = TestDir::new("move-volume-none");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos")]).unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute(
            "UPDATE volumes SET label = 'Old', last_letter = 'D', last_seen = 1",
            [],
        )
        .unwrap();
    let roots = reader.roots().unwrap();
    let volume_before = volume_rows(&path);
    write_batch(
        &writer,
        vec![move_volume(
            ROOT_VOLUME,
            ROOT_VOLUME,
            Some("Wrong"),
            Some('Z'),
        )],
    )
    .unwrap();
    assert_eq!(reader.roots().unwrap(), roots);
    assert_eq!(volume_rows(&path), volume_before);

    write_batch(
        &writer,
        vec![move_volume(ROOT_VOLUME, "new-disk", None, None)],
    )
    .unwrap();
    let new_volume = volume_rows(&path)
        .into_iter()
        .find(|row| row.0 == "new-disk")
        .unwrap();
    assert_eq!(new_volume.1, None);
    assert_eq!(new_volume.2, None);
    assert_recent(new_volume.3);
}

#[test]
fn moving_a_volume_accepts_empty_target_rows_and_rolls_them_back_on_failure() {
    for (case, target_folder) in [
        ("bare-target", None),
        ("folder-target", Some("Empty")),
        ("same-folder-target", Some("Photos")),
    ] {
        let directory = TestDir::new(case);
        let path = directory.catalog();
        let writer = Writer::start(&path).unwrap();
        let reader = Reader::open(&path).unwrap();
        let source = ImageRecord {
            volume_key: ROOT_VOLUME.into(),
            folder: "Photos".into(),
            ..image_record("source.jpg")
        };
        write_batch(
            &writer,
            vec![
                add_root(ROOT_VOLUME, "Photos"),
                Change::Upsert(source.clone()),
            ],
        )
        .unwrap();
        if let Some(folder) = target_folder {
            let removed = image_in(folder, "removed.jpg");
            let removed = ImageRecord {
                volume_key: "new-disk".into(),
                ..removed
            };
            write_batch(
                &writer,
                vec![Change::Upsert(removed.clone()), remove_image(&removed)],
            )
            .unwrap();
        } else {
            let connection = Connection::open(&path).unwrap();
            connection
                .execute(
                    "INSERT INTO volumes (volume_key, label) VALUES ('new-disk', 'Target')",
                    [],
                )
                .unwrap();
        }
        let source_folders = folder_rows(&path)
            .into_iter()
            .filter(|(_, volume, _)| volume == ROOT_VOLUME)
            .collect::<Vec<_>>();
        write_batch(
            &writer,
            vec![move_volume(ROOT_VOLUME, "new-disk", None, None)],
        )
        .unwrap();
        assert_eq!(volume_rows(&path).len(), 1);
        assert_eq!(root_paths(&reader, "new-disk"), ["Photos"]);
        let moved_folders = folder_rows(&path)
            .into_iter()
            .filter(|(_, volume, _)| volume == "new-disk")
            .collect::<Vec<_>>();
        assert_eq!(moved_folders.len(), source_folders.len());
        assert_eq!(
            moved_folders
                .iter()
                .map(|(id, _, path)| (*id, path.clone()))
                .collect::<Vec<_>>(),
            source_folders
                .iter()
                .map(|(id, _, path)| (*id, path.clone()))
                .collect::<Vec<_>>()
        );
        let moved_source = ImageRecord {
            volume_key: "new-disk".into(),
            ..source.clone()
        };
        assert_eq!(read_record(&reader, &moved_source), Some(moved_source));
    }

    let directory = TestDir::new("move-volume-rollback");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let connection = Connection::open(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos")]).unwrap();
    connection
        .execute("INSERT INTO volumes (volume_key) VALUES ('new-disk')", [])
        .unwrap();
    connection
        .execute(
            "INSERT INTO folders (volume_id, path)
             SELECT id, 'Empty' FROM volumes WHERE volume_key = 'new-disk'",
            [],
        )
        .unwrap();
    assert_move_error(
        &path,
        &writer,
        vec![
            move_volume(ROOT_VOLUME, "new-disk", None, None),
            move_folder("new-disk", "Missing", "Target"),
        ],
        CatalogError::FolderNotInCatalog {
            path: "Missing".into(),
        },
    );
}

#[test]
fn moving_a_held_volume_and_invalid_keys_fail_without_changes() {
    for (case, held_change) in [
        ("held-root", add_root("new-disk", "Held")),
        (
            "held-image",
            Change::Upsert(ImageRecord {
                volume_key: "new-disk".into(),
                folder: "Held".into(),
                ..image_record("held.jpg")
            }),
        ),
    ] {
        let directory = TestDir::new(case);
        let path = directory.catalog();
        let writer = Writer::start(&path).unwrap();
        write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos"), held_change]).unwrap();
        assert_move_error(
            &path,
            &writer,
            vec![move_volume(ROOT_VOLUME, "new-disk", None, None)],
            CatalogError::VolumeHeld,
        );
    }

    let directory = TestDir::new("move-volume-errors");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos")]).unwrap();
    for invalid in ["", " "] {
        assert_move_error(
            &path,
            &writer,
            vec![move_volume(invalid, "new-disk", None, None)],
            CatalogError::InvalidRecord("volume_key".into()),
        );
        assert_move_error(
            &path,
            &writer,
            vec![move_volume(ROOT_VOLUME, invalid, None, None)],
            CatalogError::InvalidRecord("volume_key".into()),
        );
    }
    assert_move_error(
        &path,
        &writer,
        vec![move_volume("unknown", "new-disk", None, None)],
        CatalogError::VolumeNotInCatalog,
    );
    assert_eq!(
        CatalogError::VolumeNotInCatalog.to_string(),
        "The disk is not in the catalog."
    );
    assert_eq!(
        CatalogError::VolumeHeld.to_string(),
        "The catalog already holds images or folders of the new disk."
    );
}

#[test]
fn moves_allow_writes_through_the_new_key_and_ignore_the_old_key() {
    let directory = TestDir::new("move-volume-writes");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let original = image_in("Photos", "write.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(original.clone()),
        ],
    )
    .unwrap();

    let moved_id =
        search_volume_image_id(&path, ROOT_VOLUME, &original.folder, &original.file_name);
    let image_count = reader.image_count().unwrap();
    let moved_upsert = ImageRecord {
        title: Some("Updated in move batch".into()),
        volume_key: "new-disk".into(),
        ..original.clone()
    };
    write_batch(
        &writer,
        vec![
            move_volume(ROOT_VOLUME, "new-disk", None, None),
            Change::Upsert(moved_upsert.clone()),
            set_thumbnail(&moved_upsert, Some(b"new-thumbnail")),
            Change::SetMissing {
                volume_key: ROOT_VOLUME.into(),
                folder: original.folder.clone(),
                file_name: original.file_name.clone(),
                missing: true,
            },
            set_thumbnail(&original, Some(b"old-thumbnail")),
        ],
    )
    .unwrap();
    assert_eq!(
        read_record(&reader, &moved_upsert),
        Some(moved_upsert.clone())
    );
    assert_eq!(
        read_thumbnail(&reader, &moved_upsert),
        Some(b"new-thumbnail".to_vec())
    );
    assert_eq!(
        search_volume_image_id(
            &path,
            "new-disk",
            &moved_upsert.folder,
            &moved_upsert.file_name,
        ),
        moved_id
    );
    assert_eq!(reader.image_count().unwrap(), image_count);
    assert!(
        !reader
            .stamps("new-disk", "")
            .unwrap()
            .first()
            .unwrap()
            .missing
    );
    let updated = ImageRecord {
        title: Some("Updated after move".into()),
        ..moved_upsert.clone()
    };
    write_batch(
        &writer,
        vec![
            Change::Upsert(updated.clone()),
            set_thumbnail(&updated, Some(b"later-thumbnail")),
        ],
    )
    .unwrap();
    assert_eq!(read_record(&reader, &updated), Some(updated.clone()));
    assert_eq!(
        search_volume_image_id(&path, "new-disk", &updated.folder, &updated.file_name,),
        moved_id
    );
    assert_eq!(reader.image_count().unwrap(), image_count);
    assert_eq!(
        read_thumbnail(&reader, &updated),
        Some(b"later-thumbnail".to_vec())
    );

    write_batch(
        &writer,
        vec![
            Change::SetMissing {
                volume_key: ROOT_VOLUME.into(),
                folder: original.folder.clone(),
                file_name: original.file_name.clone(),
                missing: true,
            },
            set_thumbnail(&original, Some(b"old-thumbnail")),
        ],
    )
    .unwrap();
    assert!(
        !reader
            .stamps("new-disk", "")
            .unwrap()
            .first()
            .unwrap()
            .missing
    );
    assert_eq!(
        read_thumbnail(&reader, &updated),
        Some(b"later-thumbnail".to_vec())
    );

    write_batch(
        &writer,
        vec![Change::SeeVolume {
            volume_key: ROOT_VOLUME.into(),
            label: Some("Old".into()),
            letter: Some('O'),
        }],
    )
    .unwrap();
    assert_eq!(volume_rows(&path).len(), 1);
    assert_eq!(volume_rows(&path)[0].0, "new-disk");

    write_batch(
        &writer,
        vec![Change::SetMissing {
            volume_key: "new-disk".into(),
            folder: updated.folder.clone(),
            file_name: updated.file_name.clone(),
            missing: true,
        }],
    )
    .unwrap();
    assert!(
        reader
            .stamps("new-disk", "")
            .unwrap()
            .first()
            .unwrap()
            .missing
    );

    assert_move_error(
        &path,
        &writer,
        vec![
            Change::SetMissing {
                volume_key: "new-disk".into(),
                folder: updated.folder.clone(),
                file_name: updated.file_name.clone(),
                missing: false,
            },
            move_volume("new-disk", "held-disk", None, None),
            move_volume("not-a-disk", "held-disk", None, None),
        ],
        CatalogError::VolumeNotInCatalog,
    );
}

fn follow_move(volume: &str, from: &str, to: &str) -> Change {
    Change::FollowFolderMove {
        volume_key: volume.into(),
        from: from.into(),
        to: to.into(),
    }
}

#[test]
fn following_folder_and_root_moves_preserves_records_and_upserts_at_the_new_path() {
    for (from, to, new_root) in [
        (r"photos\summer", r"photos\trips\summer", "photos"),
        (r"photos\summer", r"archive\summer", "photos"),
        (r"photos\summer", r"photos\Summer", "photos"),
        ("photos", "Photos", "Photos"),
        ("photos", "travel", "travel"),
    ] {
        let directory = TestDir::new("follow-move");
        let path = directory.catalog();
        let writer = Writer::start(&path).unwrap();
        let reader = Reader::open(&path).unwrap();
        let image = ImageRecord {
            stars: Some(4),
            title: Some("Swallows".into()),
            keywords: vec!["birds".into()],
            creators: vec!["Lee".into()],
            ..image_in(r"photos\summer", "sun.jpg")
        };
        write_batch(
            &writer,
            vec![
                add_root(ROOT_VOLUME, "photos"),
                add_root(ROOT_VOLUME, "archive"),
                Change::Upsert(image.clone()),
                Change::BeginImport { number: 2 },
                add_to_last_import(2, &image),
                set_thumbnail(&image, Some(b"jpeg")),
            ],
        )
        .unwrap();
        let id = search_image_id(&path, "sun.jpg");
        let mut folders = folder_rows(&path);
        let destination = image.folder.replacen(from, to, 1);
        folders[0].2 = destination.clone();
        assert_eq!(
            write_batch(&writer, vec![follow_move(ROOT_VOLUME, from, to)]),
            write_batch(&writer, vec![])
        );
        let mut moved = assert_image_moved(&reader, &image, &destination);
        let mut roots = ["archive", new_root];
        roots.sort();
        assert_eq!(root_paths(&reader, ROOT_VOLUME), roots);
        assert_eq!(folder_rows(&path), folders);
        assert_eq!(reader.search("swallows").unwrap(), [id]);
        assert_eq!(last_import_ids(&path), [id]);
        assert_eq!(read_thumbnail(&reader, &moved), Some(b"jpeg".to_vec()));

        moved.stars = Some(5);
        write_batch(&writer, vec![Change::Upsert(moved.clone())]).unwrap();
        assert_eq!(reader.image_count().unwrap(), 1);
        assert_eq!(search_image_id(&path, "sun.jpg"), id);
        assert_eq!(read_record(&reader, &moved), Some(moved));
    }
}

#[test]
fn following_unknown_or_unchanged_paths_does_nothing() {
    let directory = TestDir::new("follow-no-op");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_record("kept.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    let roots = reader.roots().unwrap();
    let folders = folder_rows(&path);
    let volumes = volume_rows(&path);
    for change in [
        follow_move(ROOT_VOLUME, "unknown", "photos"),
        follow_move("unknown", "photos", "other"),
        follow_move(ROOT_VOLUME, "photos", "photos"),
    ] {
        assert_eq!(
            write_batch(&writer, vec![change]),
            write_batch(&writer, vec![])
        );
        assert_eq!(volume_rows(&path), volumes);
        assert_eq!(reader.roots().unwrap(), roots);
        assert_eq!(folder_rows(&path), folders);
        assert_eq!(read_record(&reader, &image), Some(image.clone()));
    }
}

#[test]
fn following_a_move_onto_an_empty_root_keeps_the_root_and_drops_the_source() {
    let directory = TestDir::new("follow-empty-root");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_in(r"photos\trip", "source.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            add_root(ROOT_VOLUME, "target"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    let roots = reader.roots().unwrap();
    let report = write_batch(
        &writer,
        vec![follow_move(ROOT_VOLUME, &image.folder, "target")],
    )
    .unwrap();
    assert_eq!(report.removed, 1);
    assert_eq!(reader.roots().unwrap(), roots);
    assert!(folder_rows(&path).is_empty());
    assert_eq!(reader.image_count().unwrap(), 0);
}

#[test]
fn following_a_move_outside_roots_removes_only_the_source_subtree_and_its_cached_data() {
    let directory = TestDir::new("follow-outside");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let from = r"photos\trip";
    let empty = image_in(r"photos\trip\empty", "empty.jpg");
    let images = [
        ImageRecord {
            keywords: vec!["peregrine".into()],
            creators: vec!["Lee".into()],
            ..image_in(from, "first.jpg")
        },
        ImageRecord {
            keywords: vec!["peregrine".into()],
            ..image_in(r"photos\trip\child", "second.jpg")
        },
        image_in(r"photos\trips", "sibling.jpg"),
        ImageRecord {
            volume_key: "other".into(),
            ..image_in(from, "other.jpg")
        },
    ];
    let mut changes = vec![
        add_root(ROOT_VOLUME, "photos"),
        add_root("other", "photos"),
        Change::BeginImport { number: 3 },
        Change::Upsert(empty.clone()),
        remove_image(&empty),
    ];
    for image in &images {
        changes.extend([
            Change::Upsert(image.clone()),
            add_to_last_import(3, image),
            set_thumbnail(image, Some(b"jpeg")),
        ]);
    }
    write_batch(&writer, changes).unwrap();
    let ids = images
        .each_ref()
        .map(|image| search_image_id(&path, &image.file_name));
    let roots = reader.roots().unwrap();
    let folders = folder_rows(&path);
    assert_eq!(folders.len(), 5);
    assert_eq!(last_import_ids(&path), ids);
    assert_eq!(reader.search("peregrine").unwrap().len(), 2);
    let cache = Connection::open(thumbnails_path(&path)).unwrap();
    let thumbnail_count = || {
        cache
            .query_row("SELECT COUNT(*) FROM thumbnails", [], |row| {
                row.get::<_, i64>(0)
            })
            .unwrap()
    };
    assert_eq!(thumbnail_count(), 4);
    let report = write_batch(&writer, vec![follow_move(ROOT_VOLUME, from, "outside")]).unwrap();
    assert_eq!(
        report,
        WriteReport {
            removed: 2,
            ..write_batch(&writer, vec![]).unwrap()
        }
    );
    assert_eq!(reader.roots().unwrap(), roots);
    assert_eq!(folder_rows(&path), folders[3..]);
    assert!(reader.search("peregrine").unwrap().is_empty());
    assert_eq!(last_import_ids(&path), ids[2..]);
    assert_eq!(thumbnail_count(), 2);
    for image in &images[..2] {
        assert_eq!(read_record(&reader, image), None);
    }
    for image in &images[2..] {
        assert_eq!(read_record(&reader, image), Some(image.clone()));
        assert_eq!(read_thumbnail(&reader, image), Some(b"jpeg".to_vec()));
    }
    let db = open_read(&path).unwrap();
    for table in ["image_keywords", "image_texts"] {
        assert_eq!(
            db.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| row
                .get::<_, i64>(0))
                .unwrap(),
            0
        );
    }
    let fresh = image_in("outside", "first.jpg");
    write_batch(&writer, vec![Change::Upsert(fresh.clone())]).unwrap();
    assert_eq!(read_record(&reader, &fresh), Some(fresh.clone()));
    assert!(!ids.contains(&search_image_id(&path, "first.jpg")));
    assert_eq!(read_thumbnail(&reader, &fresh), None);
}

#[test]
fn following_a_move_onto_images_preserves_even_missing_destination_rows() {
    let directory = TestDir::new("follow-held");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let source = image_in(r"photos\trip", "source.jpg");
    let missing = image_in(r"photos\target", "missing.jpg");
    let present = image_in(r"photos\target\child", "present.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            Change::Upsert(missing.clone()),
            mark_missing(&missing),
            Change::Upsert(present.clone()),
            Change::Upsert(source.clone()),
        ],
    )
    .unwrap();
    let folders = folder_rows(&path);
    let stamps = reader.stamps(ROOT_VOLUME, &missing.folder).unwrap();
    assert_eq!(stamps.iter().filter(|s| s.missing).count(), 1);
    let report = write_batch(
        &writer,
        vec![follow_move(ROOT_VOLUME, &source.folder, &missing.folder)],
    )
    .unwrap();
    assert_eq!(report.removed, 1);
    assert_eq!(folder_rows(&path), folders[..2]);
    assert_eq!(reader.stamps(ROOT_VOLUME, &missing.folder).unwrap(), stamps);
    assert_eq!(read_record(&reader, &source), None);
    for image in [missing, present] {
        assert_eq!(read_record(&reader, &image), Some(image));
    }
}

#[test]
fn following_a_move_validates_paths_and_rolls_back_root_conflicts_and_missing_marks() {
    let directory = TestDir::new("follow-errors");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_in(r"parent\photos", "source.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, &image.folder),
            add_root(ROOT_VOLUME, "archive"),
            Change::Upsert(image.clone()),
            Change::Upsert(image_in(r"archive\held", "held.jpg")),
        ],
    )
    .unwrap();
    for (volume, from, to, field) in [
        (" ", "parent", "new", "volume_key"),
        (ROOT_VOLUME, "", "new", "from"),
        (ROOT_VOLUME, "parent", "", "to"),
        (ROOT_VOLUME, "parent", "bad/path", "to"),
    ] {
        assert_move_error(
            &path,
            &writer,
            vec![follow_move(volume, from, to)],
            CatalogError::InvalidRecord(field.into()),
        );
    }
    assert_move_error(
        &path,
        &writer,
        vec![
            mark_missing(&image),
            follow_move(ROOT_VOLUME, &image.folder, r"archive\new"),
        ],
        CatalogError::NestedRoot {
            path: r"archive\new".into(),
        },
    );
    assert_move_error(
        &path,
        &writer,
        vec![follow_move(ROOT_VOLUME, "parent", r"archive\held")],
        CatalogError::FolderHeld {
            path: r"archive\held".into(),
        },
    );
}

#[test]
fn following_a_parent_with_a_root_refuses_to_orphan_a_sibling_folder() {
    let directory = TestDir::new("follow-uncovered");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, r"parent\photos"),
            Change::Upsert(image_in(r"parent\sibling", "other.jpg")),
        ],
    )
    .unwrap();
    assert_move_error(
        &path,
        &writer,
        vec![follow_move(ROOT_VOLUME, "parent", "target")],
        CatalogError::FolderOutsideRoots {
            path: "target".into(),
        },
    );
}

#[test]
fn moving_a_root_preserves_image_data_and_changes_the_paths_readers_see() {
    let directory = TestDir::new("move-root");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let images = [
        ImageRecord {
            sidecar_size: Some(12),
            sidecar_mtime_ns: Some(42),
            file_type: Some("JPEG".into()),
            stars: Some(4),
            label: Some("Blue".into()),
            capture_time: Some(1_640_000_000),
            xmp_capture_time: Some("2021:12:20 10:30:00".into()),
            orientation: Some(6),
            camera: Some("Test Camera".into()),
            lens: Some("Test Lens".into()),
            focal_length: Some(85.0),
            aperture: Some(2.8),
            exposure_time: Some(0.002),
            iso: Some(400.0),
            title: Some("Sunrise".into()),
            headline: Some("A cold morning".into()),
            description: Some("Mist above the water".into()),
            copyright_notice: Some("Test copyright".into()),
            city: Some("Malmö".into()),
            country: Some("Sweden".into()),
            location: Some("The harbour".into()),
            latitude: Some(55.6049),
            longitude: Some(13.0038),
            keywords: vec!["sunrise".into(), "water".into()],
            person_shown: vec!["Zoe".into(), "Ada".into()],
            creators: vec!["Lin".into(), "Bo".into()],
            other_languages: vec![(LanguageField::Title, "Sonnenaufgang".into())],
            ..image_in("Photos", "sunrise.jpg")
        },
        image_in(r"Photos\Trip", "missing.jpg"),
        ImageRecord {
            unreadable: true,
            ..image_in(r"Photos\Trip\Day", "unreadable.jpg")
        },
    ];
    let mut changes = vec![
        Change::AddRoot {
            volume_key: ROOT_VOLUME.into(),
            label: Some("Archive".into()),
            letter: Some('R'),
            path: "Photos".into(),
        },
        Change::BeginImport { number: 7 },
    ];
    for image in &images {
        changes.extend([
            Change::Upsert(image.clone()),
            add_to_last_import(7, image),
            set_thumbnail(image, Some(image.file_name.as_bytes())),
        ]);
    }
    changes.push(mark_missing(&images[1]));
    write_batch(&writer, changes).unwrap();

    let mut roots = reader.roots().unwrap();
    let mut stamps = reader.stamps(ROOT_VOLUME, "Photos").unwrap();
    let mut library = reader.library().unwrap();
    let mut folders = folder_rows(&path);
    let ids = images
        .each_ref()
        .map(|image| search_image_id(&path, &image.file_name));
    let last_import = last_import_ids(&path);
    let search = reader.search("sunrise").unwrap();
    assert_eq!(last_import, ids);
    assert_eq!(search, [ids[0]]);
    assert!(stamps[1].missing);
    assert!(stamps[2].unreadable);

    assert_eq!(
        write_batch(
            &writer,
            vec![move_folder(ROOT_VOLUME, "Photos", r"Archive\2026")]
        ),
        write_batch(&writer, vec![])
    );
    roots[0].path = r"Archive\2026".into();
    assert_eq!(reader.roots().unwrap(), roots);
    for (index, (image, new_path)) in images
        .iter()
        .zip([
            r"Archive\2026",
            r"Archive\2026\Trip",
            r"Archive\2026\Trip\Day",
        ])
        .enumerate()
    {
        let moved = assert_image_moved(&reader, image, new_path);
        assert_eq!(search_image_id(&path, &image.file_name), ids[index]);
        assert_eq!(
            read_thumbnail(&reader, &moved),
            Some(image.file_name.as_bytes().to_vec())
        );
        stamps[index].folder = new_path.into();
        library.folders[index].1 = new_path.into();
        folders[index].2 = new_path.into();
    }
    assert_eq!(reader.stamps(ROOT_VOLUME, r"Archive\2026").unwrap(), stamps);
    assert!(reader.stamps(ROOT_VOLUME, "Photos").unwrap().is_empty());
    assert_eq!(reader.library().unwrap(), library);
    assert_eq!(reader.search("sunrise").unwrap(), search);
    assert_eq!(last_import_ids(&path), last_import);
    assert_eq!(folder_rows(&path), folders);
}

#[test]
fn moving_a_subfolder_leaves_the_rest_of_its_root_in_place() {
    let directory = TestDir::new("move-subfolder");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let moved = image_in(r"Photos\Trip\Day", "trip.jpg");
    let kept = image_in(r"Photos\Home", "home.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(moved.clone()),
            Change::Upsert(kept.clone()),
        ],
    )
    .unwrap();
    write_batch(
        &writer,
        vec![move_folder(ROOT_VOLUME, r"Photos\Trip", r"Photos\Holiday")],
    )
    .unwrap();
    assert_eq!(root_paths(&reader, ROOT_VOLUME), ["Photos"]);
    assert_image_moved(&reader, &moved, r"Photos\Holiday\Day");
    assert_eq!(read_record(&reader, &kept), Some(kept));
}

#[test]
fn moving_a_parent_without_its_own_rows_moves_both_roots_under_it() {
    let directory = TestDir::new("move-parent");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let east = image_in(r"Photos\East", "east.jpg");
    let west = image_in(r"Photos\West\Coast", "west.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, r"Photos\East"),
            add_root(ROOT_VOLUME, r"Photos\West"),
            Change::Upsert(east.clone()),
            Change::Upsert(west.clone()),
        ],
    )
    .unwrap();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "Archive")]).unwrap();
    assert_eq!(
        root_paths(&reader, ROOT_VOLUME),
        [r"Archive\East", r"Archive\West"]
    );
    assert_image_moved(&reader, &east, r"Archive\East");
    assert_image_moved(&reader, &west, r"Archive\West\Coast");
}

#[test]
fn existing_nested_roots_can_stay_in_place_or_move_together() {
    let directory = TestDir::new("move-with-nested");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let images = [
        image_in("Photos", "move.jpg"),
        image_in(r"Other\Child", "keep.jpg"),
    ];
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, r"Other\Child"),
            add_root(ROOT_VOLUME, "Other"),
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(images[0].clone()),
            Change::Upsert(images[1].clone()),
        ],
    )
    .unwrap();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "Archive")]).unwrap();
    assert_eq!(
        root_paths(&reader, ROOT_VOLUME),
        ["Archive", "Other", r"Other\Child"]
    );
    assert_image_moved(&reader, &images[0], "Archive");
    assert_eq!(read_record(&reader, &images[1]), Some(images[1].clone()));

    write_batch(
        &writer,
        vec![move_folder(ROOT_VOLUME, "Other", "Collection")],
    )
    .unwrap();
    assert_eq!(
        root_paths(&reader, ROOT_VOLUME),
        ["Archive", "Collection", r"Collection\Child"]
    );
    assert_image_moved(&reader, &images[1], r"Collection\Child");
}

#[test]
fn folder_moves_match_whole_case_sensitive_components_on_one_volume() {
    let directory = TestDir::new("move-path-matching");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let moved = [
        image_in(r"Photos\Day", "move.jpg"),
        image_in(r"å%_\Day", "literal.jpg"),
    ];
    let kept = [
        image_in("Photos2", "numeric.jpg"),
        image_in("Photos_x", "underscore.jpg"),
        image_in("photos", "lowercase.jpg"),
        image_in(r"åabcdX\Day", "similar.jpg"),
        ImageRecord {
            volume_key: "other-volume".into(),
            ..moved[0].clone()
        },
    ];
    let mut changes = vec![
        add_root(ROOT_VOLUME, "Photos"),
        add_root(ROOT_VOLUME, "å%_"),
        add_root("other-volume", "Photos"),
    ];
    changes.extend(
        kept[..4]
            .iter()
            .map(|image| add_root(ROOT_VOLUME, image.folder.split('\\').next().unwrap())),
    );
    changes.extend(moved.iter().chain(&kept).cloned().map(Change::Upsert));
    write_batch(&writer, changes).unwrap();
    write_batch(
        &writer,
        vec![
            move_folder(ROOT_VOLUME, "Photos", "Archive"),
            move_folder(ROOT_VOLUME, "å%_", "ö_%"),
        ],
    )
    .unwrap();
    assert_eq!(
        root_paths(&reader, ROOT_VOLUME),
        ["Archive", "Photos2", "Photos_x", "photos", "åabcdX", "ö_%"]
    );
    assert_eq!(root_paths(&reader, "other-volume"), ["Photos"]);
    assert_image_moved(&reader, &moved[0], r"Archive\Day");
    assert_image_moved(&reader, &moved[1], r"ö_%\Day");
    for image in kept {
        assert_eq!(read_record(&reader, &image), Some(image));
    }
}

#[test]
fn folder_moves_handle_overlapping_source_and_destination_paths() {
    for (case, from, to, child, moved_child) in [
        (
            "into",
            "Photos",
            r"Photos\2026",
            r"Photos\2026",
            r"Photos\2026\2026",
        ),
        ("out", r"A\B", "A", r"A\B\B", r"A\B"),
    ] {
        let directory = TestDir::new(case);
        let path = directory.catalog();
        let writer = Writer::start(&path).unwrap();
        let reader = Reader::open(&path).unwrap();
        let parent_image = image_in(from, "parent.jpg");
        let child_image = image_in(child, "child.jpg");
        write_batch(
            &writer,
            vec![
                add_root(ROOT_VOLUME, child),
                add_root(ROOT_VOLUME, from),
                Change::Upsert(parent_image.clone()),
                Change::Upsert(child_image.clone()),
            ],
        )
        .unwrap();
        write_batch(&writer, vec![move_folder(ROOT_VOLUME, from, to)]).unwrap();
        assert_eq!(root_paths(&reader, ROOT_VOLUME), [to, moved_child]);
        assert_image_moved(&reader, &parent_image, to);
        assert_image_moved(&reader, &child_image, moved_child);
    }
}

#[test]
fn moving_a_root_to_the_volume_top_strips_the_leading_separator() {
    let directory = TestDir::new("move-to-top");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let parent = image_in("Photos", "parent.jpg");
    let child = image_in(r"Photos\Trip", "child.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(parent.clone()),
            Change::Upsert(child.clone()),
        ],
    )
    .unwrap();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "")]).unwrap();
    assert_eq!(root_paths(&reader, ROOT_VOLUME), [""]);
    assert_image_moved(&reader, &parent, "");
    assert_image_moved(&reader, &child, "Trip");
    assert_eq!(
        reader.library().unwrap().folders,
        [
            (ROOT_VOLUME.into(), "".into()),
            (ROOT_VOLUME.into(), "Trip".into())
        ]
    );
}

#[test]
fn moving_a_folder_can_change_only_its_letter_case() {
    let directory = TestDir::new("move-case");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_record("case.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "photos"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "photos", "Photos")]).unwrap();
    assert_eq!(root_paths(&reader, ROOT_VOLUME), ["Photos"]);
    assert_image_moved(&reader, &image, "Photos");
}

#[test]
fn the_same_source_and_destination_is_a_no_op_even_with_existing_nested_roots() {
    let directory = TestDir::new("move-same");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let image = image_in(r"Photos\Trip", "same.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, &image.folder),
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    let roots = reader.roots().unwrap();
    let folders = folder_rows(&path);
    assert_eq!(
        write_batch(
            &writer,
            vec![move_folder(ROOT_VOLUME, &image.folder, &image.folder)]
        ),
        write_batch(&writer, vec![])
    );
    assert_eq!(reader.roots().unwrap(), roots);
    assert_eq!(folder_rows(&path), folders);
    assert_eq!(read_record(&reader, &image), Some(image));
}

#[test]
fn moving_into_a_held_destination_fails_without_changing_the_catalog() {
    let image_at = image_in("Target", "held.jpg");
    let image_under = image_in(r"Target\Child", "held.jpg");
    let image_elsewhere = image_in("Elsewhere", "held.jpg");
    for (case, to, held) in [
        ("image-at", "Target", vec![Change::Upsert(image_at.clone())]),
        (
            "image-under",
            "Target",
            vec![Change::Upsert(image_under.clone())],
        ),
        (
            "missing",
            "Target",
            vec![
                Change::Upsert(image_under.clone()),
                mark_missing(&image_under),
            ],
        ),
        ("root-at", "Target", vec![add_root(ROOT_VOLUME, "Target")]),
        (
            "root-under",
            "Target",
            vec![add_root(ROOT_VOLUME, r"Target\Child")],
        ),
        ("top-image", "", vec![Change::Upsert(image_elsewhere)]),
        ("top-root", "", vec![add_root(ROOT_VOLUME, "Elsewhere")]),
    ] {
        let directory = TestDir::new(case);
        let path = directory.catalog();
        let writer = Writer::start(&path).unwrap();
        let mut changes = vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image_in("Photos", "source.jpg")),
        ];
        changes.extend(held);
        write_batch(&writer, changes).unwrap();
        assert_move_error(
            &path,
            &writer,
            vec![move_folder(ROOT_VOLUME, "Photos", to)],
            CatalogError::FolderHeld { path: to.into() },
        );
    }
}

#[test]
fn empty_destination_folders_are_removed_before_the_move() {
    let directory = TestDir::new("move-empty-destination");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let source = image_in("Photos", "source.jpg");
    let child = image_in(r"Photos\Child", "source-child.jpg");
    let empty_source = image_in(r"Photos\Empty", "removed-at-source.jpg");
    let mut changes = vec![
        add_root(ROOT_VOLUME, "Photos"),
        Change::Upsert(source.clone()),
        Change::Upsert(child.clone()),
        Change::Upsert(empty_source.clone()),
        remove_image(&empty_source),
    ];
    for folder in ["Target", r"Target\Child", r"Target\Unrelated"] {
        let image = image_in(folder, "removed.jpg");
        changes.extend([Change::Upsert(image.clone()), remove_image(&image)]);
    }
    write_batch(&writer, changes).unwrap();
    let mut folders = folder_rows(&path);
    assert_eq!(folders.len(), 6);
    folders.truncate(3);
    folders[0].2 = "Target".into();
    folders[1].2 = r"Target\Child".into();
    folders[2].2 = r"Target\Empty".into();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "Target")]).unwrap();
    assert_eq!(folder_rows(&path), folders);
    assert_eq!(root_paths(&reader, ROOT_VOLUME), ["Target"]);
    assert_image_moved(&reader, &source, "Target");
    assert_image_moved(&reader, &child, r"Target\Child");
}

#[test]
fn a_catalog_root_can_move_without_any_folder_or_image_rows() {
    let directory = TestDir::new("move-root-only");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos")]).unwrap();
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "Target")]).unwrap();
    assert_eq!(root_paths(&reader, ROOT_VOLUME), ["Target"]);
    assert_eq!(reader.image_count().unwrap(), 0);
    assert!(folder_rows(&path).is_empty());
}

#[test]
fn a_moved_root_inside_an_unmoved_root_reports_the_first_new_path_in_byte_order() {
    let directory = TestDir::new("move-nested-error");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, r"Photos\apple"),
            add_root(ROOT_VOLUME, r"Photos\Zoo"),
            add_root(ROOT_VOLUME, "Archive"),
            Change::Upsert(image_in(r"Photos\Zoo", "source.jpg")),
            Change::Upsert(image_in("Archive", "keep.jpg")),
        ],
    )
    .unwrap();
    assert_move_error(
        &path,
        &writer,
        vec![move_folder(ROOT_VOLUME, "Photos", r"Archive\New")],
        CatalogError::NestedRoot {
            path: r"Archive\New\Zoo".into(),
        },
    );
}

#[test]
fn moving_a_folder_outside_all_roots_rolls_back_even_destination_cleanup() {
    let directory = TestDir::new("move-uncovered");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let empty = image_in("Outside", "removed.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image_in(r"Photos\Trip", "source.jpg")),
            Change::Upsert(empty.clone()),
            remove_image(&empty),
        ],
    )
    .unwrap();
    assert_move_error(
        &path,
        &writer,
        vec![move_folder(ROOT_VOLUME, r"Photos\Trip", "Outside")],
        CatalogError::FolderOutsideRoots {
            path: "Outside".into(),
        },
    );
}

#[test]
fn a_folder_move_requires_a_known_source_on_the_requested_volume() {
    let directory = TestDir::new("move-unknown");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image_in("Photos", "existing.jpg")),
        ],
    )
    .unwrap();
    for (volume, from, to) in [
        (ROOT_VOLUME, "Unknown", "Photos"),
        ("unknown-volume", "Photos", "Archive"),
        (ROOT_VOLUME, "Unknown", "Unknown"),
    ] {
        assert_move_error(
            &path,
            &writer,
            vec![move_folder(volume, from, to)],
            CatalogError::FolderNotInCatalog { path: from.into() },
        );
    }
}

#[test]
fn folder_moves_validate_volume_and_both_paths_before_catalog_checks() {
    let directory = TestDir::new("move-invalid");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image_in("Photos", "existing.jpg")),
        ],
    )
    .unwrap();
    let mut invalid = vec![(" ", "", "/", "volume_key"), (ROOT_VOLUME, "", "/", "from")];
    for path in [r"\Photos", "Photos\\", "Photos/Trip", r"C:\Photos"] {
        invalid.push((ROOT_VOLUME, path, "/", "from"));
        invalid.push((ROOT_VOLUME, "Unknown", path, "to"));
    }
    for (volume, from, to, field) in invalid {
        assert_move_error(
            &path,
            &writer,
            vec![move_folder(volume, from, to)],
            CatalogError::InvalidRecord(field.into()),
        );
    }
}

#[test]
fn a_failed_folder_move_rolls_back_an_earlier_missing_mark() {
    let directory = TestDir::new("move-rolls-back-missing");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = image_in(r"Photos\Trip", "source.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(image.clone()),
        ],
    )
    .unwrap();
    assert_move_error(
        &path,
        &writer,
        vec![
            mark_missing(&image),
            move_folder(ROOT_VOLUME, &image.folder, "Outside"),
        ],
        CatalogError::FolderOutsideRoots {
            path: "Outside".into(),
        },
    );
}

#[test]
fn writes_after_a_folder_move_use_the_new_path_and_the_same_image_row() {
    let directory = TestDir::new("move-follow-up-writes");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let original = image_in("Photos", "source.jpg");
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "Photos"),
            Change::Upsert(original.clone()),
        ],
    )
    .unwrap();
    let id = search_image_id(&path, &original.file_name);
    write_batch(&writer, vec![move_folder(ROOT_VOLUME, "Photos", "Target")]).unwrap();
    let mut moved = assert_image_moved(&reader, &original, "Target");
    moved.stars = Some(3);
    write_batch(
        &writer,
        vec![
            Change::Upsert(moved.clone()),
            set_thumbnail(&moved, Some(b"new")),
        ],
    )
    .unwrap();
    let report = write_batch(
        &writer,
        vec![
            set_thumbnail(&original, Some(b"old")),
            mark_missing(&original),
        ],
    )
    .unwrap();
    assert_eq!(report.missing_changed, 0);
    assert_eq!(search_image_id(&path, &original.file_name), id);
    assert_eq!(read_record(&reader, &moved), Some(moved.clone()));
    assert_eq!(read_record(&reader, &original), None);
    assert_eq!(read_thumbnail(&reader, &moved), Some(b"new".to_vec()));
    assert!(!reader.stamps(ROOT_VOLUME, "Target").unwrap()[0].missing);
}

#[test]
fn folder_move_errors_display_the_path_including_the_volume_top() {
    for (path, displayed) in [("Photos", "Photos"), ("", "\\")] {
        assert_eq!(
            CatalogError::FolderNotInCatalog { path: path.into() }.to_string(),
            format!("{displayed} is not in the catalog.")
        );
        assert_eq!(
            CatalogError::FolderHeld { path: path.into() }.to_string(),
            format!("The catalog already holds {displayed}.")
        );
        assert_eq!(
            CatalogError::FolderOutsideRoots { path: path.into() }.to_string(),
            format!("{displayed} lies outside the catalog folders.")
        );
    }
}

fn assert_recent(last_seen: Option<i64>) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    assert!(
        i64::try_from(now.as_secs())
            .unwrap()
            .abs_diff(last_seen.unwrap())
            <= 60
    );
}

#[test]
fn adding_a_root_creates_and_refreshes_its_volume() {
    let directory = TestDir::new("root-add");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![Change::AddRoot {
            volume_key: ROOT_VOLUME.into(),
            label: Some("Archive".into()),
            letter: Some('e'),
            path: "Foto".into(),
        }],
    )
    .unwrap();
    let reader = Reader::open(&path).unwrap();
    let roots = reader.roots().unwrap();
    assert_recent(roots[0].last_seen);
    assert_eq!(
        roots,
        [RootRow {
            volume_key: ROOT_VOLUME.into(),
            label: Some("Archive".into()),
            last_letter: Some('E'),
            last_seen: roots[0].last_seen,
            path: "Foto".into(),
        }]
    );

    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Foto")]).unwrap();
    let refreshed = reader.roots().unwrap();
    assert_recent(refreshed[0].last_seen);
    assert_eq!(
        refreshed,
        [RootRow {
            last_seen: refreshed[0].last_seen,
            ..roots[0].clone()
        }]
    );
    write_batch(
        &writer,
        vec![Change::AddRoot {
            volume_key: ROOT_VOLUME.into(),
            label: Some("Pictures".into()),
            letter: Some('7'),
            path: "Foto".into(),
        }],
    )
    .unwrap();
    let refreshed = reader.roots().unwrap();
    assert_eq!(refreshed.len(), 1);
    assert_eq!(refreshed[0].label.as_deref(), Some("Pictures"));
    assert_eq!(refreshed[0].last_letter, None);
    drop(reader);
    writer.close().unwrap();
}

#[test]
fn nested_roots_fail_atomically_but_parents_and_other_volumes_are_allowed() {
    let directory = TestDir::new("root-nesting");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Foto")]).unwrap();
    let reader = Reader::open(&path).unwrap();
    let original = reader.roots().unwrap();
    assert_eq!(
        write_batch(
            &writer,
            vec![
                add_root(ROOT_VOLUME, "new"),
                Change::AddRoot {
                    volume_key: ROOT_VOLUME.into(),
                    label: Some("Rolled back".into()),
                    letter: Some('z'),
                    path: r"Foto\2024".into(),
                },
            ],
        ),
        Err(CatalogError::NestedRoot {
            path: r"Foto\2024".into(),
        })
    );
    assert_eq!(reader.roots().unwrap(), original);

    write_batch(
        &writer,
        vec![
            add_root("another", "Foto2"),
            add_root("another", "Foto"),
            add_root(ROOT_VOLUME, "foto"),
            add_root(ROOT_VOLUME, "F_%ö"),
            add_root(ROOT_VOLUME, r"FAxxö\2024"),
            add_root(ROOT_VOLUME, ""),
            add_root(ROOT_VOLUME, "Foto"),
        ],
    )
    .unwrap();
    let roots: Vec<_> = reader
        .roots()
        .unwrap()
        .into_iter()
        .map(|row| (row.volume_key, row.path))
        .collect();
    assert_eq!(
        roots,
        [
            ("another".into(), "Foto".into()),
            ("another".into(), "Foto2".into()),
            (ROOT_VOLUME.into(), "".into()),
            (ROOT_VOLUME.into(), r"FAxxö\2024".into()),
            (ROOT_VOLUME.into(), "F_%ö".into()),
            (ROOT_VOLUME.into(), "Foto".into()),
            (ROOT_VOLUME.into(), "foto".into()),
        ]
    );
    assert!(matches!(
        write_batch(&writer, vec![add_root(ROOT_VOLUME, "new")]),
        Err(CatalogError::NestedRoot { .. })
    ));
    drop(reader);
    writer.close().unwrap();
}

#[test]
fn root_changes_validate_paths_and_volume_keys() {
    let directory = TestDir::new("root-validation");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    for path in [r"\Foto", "Foto\\", "Foto/2024", "C:Foto"] {
        assert_eq!(
            write_batch(&writer, vec![add_root(ROOT_VOLUME, path)]),
            Err(CatalogError::InvalidRecord("path".into()))
        );
    }
    for change in [
        add_root(" ", "Foto"),
        remove_root(" ", "Foto"),
        Change::SeeVolume {
            volume_key: " ".into(),
            label: None,
            letter: None,
        },
    ] {
        assert_eq!(
            write_batch(&writer, vec![change]),
            Err(CatalogError::InvalidRecord("volume_key".into()))
        );
    }
    writer.close().unwrap();
    let connection = open_read(&path).unwrap();
    let count: i64 = connection
        .query_row("SELECT count(*) FROM volumes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 0);
}

#[test]
fn removing_a_root_sweeps_uncovered_folders_images_and_search_rows() {
    let directory = TestDir::new("root-sweep");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let mut changes = vec![add_root(ROOT_VOLUME, "A"), add_root(ROOT_VOLUME, "B")];
    changes.extend(
        [
            ("A", "a.jpg"),
            (r"A\x", "x.jpg"),
            ("AB", "ab.jpg"),
            ("B", "b.jpg"),
        ]
        .into_iter()
        .map(|(folder, name)| {
            Change::Upsert(ImageRecord {
                folder: folder.into(),
                keywords: if folder == "A" {
                    vec!["peregrine".into()]
                } else {
                    Vec::new()
                },
                creators: vec!["Photographer".into()],
                ..image_record(name)
            })
        }),
    );
    write_batch(&writer, changes).unwrap();
    let connection = open_read(&path).unwrap();
    let reader = Reader::open(&path).unwrap();
    let id_for_folder = |folder| {
        connection
            .query_row(
                "SELECT i.id FROM images AS i JOIN folders AS f ON f.id = i.folder_id
                 WHERE f.path = ?1",
                [folder],
                |row| row.get::<_, i64>(0),
            )
            .unwrap()
    };
    let removed_ids = ["A", r"A\x", "AB"].map(id_for_folder);
    let kept_id = id_for_folder("B");
    assert_eq!(reader.search("peregrine").unwrap(), [removed_ids[0]]);
    assert_eq!(
        write_batch(&writer, vec![remove_root(ROOT_VOLUME, "A")]),
        Ok(WriteReport {
            upserted: 0,
            removed: 3,
            roots_removed: 1,
            missing_changed: 0,
        })
    );
    for id in removed_ids {
        let count: i64 = connection
            .query_row(
                "SELECT count(*) FROM search WHERE rowid = ?1",
                [id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 0);
    }
    assert_eq!(reader.search("").unwrap(), [kept_id]);
    assert!(reader.search("peregrine").unwrap().is_empty());
    for (table, expected) in [
        ("folders", 1),
        ("image_keywords", 0),
        ("image_texts", 1),
        ("keywords", 1),
    ] {
        let count: i64 = connection
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, expected, "{table}");
    }
    assert_eq!(reader.roots().unwrap()[0].path, "B");
    drop(reader);
    drop(connection);
    writer.close().unwrap();
}

#[test]
fn removing_the_last_root_drops_its_volume_and_unknown_roots_still_sweep() {
    let directory = TestDir::new("root-last");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![
            add_root(ROOT_VOLUME, "A"),
            add_root(ROOT_VOLUME, "B"),
            add_root("another", ""),
            Change::Upsert(image_record("outside.jpg")),
        ],
    )
    .unwrap();
    let connection = open_read(&path).unwrap();
    let has_volume = |volume_key| {
        connection
            .query_row(
                "SELECT EXISTS (SELECT 1 FROM volumes WHERE volume_key = ?1)",
                [volume_key],
                |row| row.get::<_, bool>(0),
            )
            .unwrap()
    };
    assert_eq!(
        write_batch(&writer, vec![remove_root(ROOT_VOLUME, "unknown")]),
        Ok(WriteReport {
            upserted: 0,
            removed: 1,
            roots_removed: 0,
            missing_changed: 0,
        })
    );
    write_batch(&writer, vec![remove_root(ROOT_VOLUME, "A")]).unwrap();
    assert!(has_volume(ROOT_VOLUME));
    write_batch(&writer, vec![remove_root(ROOT_VOLUME, "B")]).unwrap();
    assert!(!has_volume(ROOT_VOLUME));
    assert!(has_volume("another"));
    drop(connection);
    writer.close().unwrap();
}

#[test]
fn replacing_a_root_with_its_parent_keeps_images() {
    let directory = TestDir::new("root-replace");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let image = ImageRecord {
        folder: r"A\x".into(),
        ..image_record("kept.jpg")
    };
    write_batch(
        &writer,
        vec![add_root(ROOT_VOLUME, r"A\x"), Change::Upsert(image.clone())],
    )
    .unwrap();
    assert_eq!(
        write_batch(
            &writer,
            vec![add_root(ROOT_VOLUME, "A"), remove_root(ROOT_VOLUME, r"A\x")]
        ),
        Ok(WriteReport {
            upserted: 0,
            removed: 0,
            roots_removed: 1,
            missing_changed: 0,
        })
    );
    let reader = Reader::open(&path).unwrap();
    assert_eq!(read_record(&reader, &image), Some(image));
    let roots = reader.roots().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].path, "A");
    drop(reader);
    writer.close().unwrap();
}

#[test]
fn seeing_a_volume_updates_only_known_volumes() {
    let directory = TestDir::new("volume-seen");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    write_batch(
        &writer,
        vec![add_root(ROOT_VOLUME, "A"), add_root("another", "")],
    )
    .unwrap();
    let connection = Connection::open(&path).unwrap();
    connection
        .execute("UPDATE volumes SET last_seen = 1", [])
        .unwrap();
    let see = |volume_key: &str, label: Option<&str>, letter| Change::SeeVolume {
        volume_key: volume_key.into(),
        label: label.map(str::to_owned),
        letter,
    };
    write_batch(
        &writer,
        vec![
            see(ROOT_VOLUME, Some("External"), Some('f')),
            see("another", None, Some('g')),
            see("unknown", None, Some('h')),
        ],
    )
    .unwrap();
    let reader = Reader::open(&path).unwrap();
    let roots = reader.roots().unwrap();
    assert_eq!(roots[1].label.as_deref(), Some("External"));
    assert_eq!(roots[1].last_letter, Some('F'));
    assert_recent(roots[1].last_seen);
    assert_eq!(roots[0].last_seen, roots[1].last_seen);
    write_batch(&writer, vec![see(ROOT_VOLUME, None, None)]).unwrap();
    let roots = reader.roots().unwrap();
    assert_eq!(roots[1].label.as_deref(), Some("External"));
    assert_eq!(roots[1].last_letter, None);
    let count: i64 = connection
        .query_row("SELECT count(*) FROM volumes", [], |row| row.get(0))
        .unwrap();
    assert_eq!(count, 2);
    for invalid_letter in ["", "AB", "7", "Å"] {
        connection
            .execute(
                "UPDATE volumes SET last_letter = ?1 WHERE volume_key = ?2",
                (invalid_letter, ROOT_VOLUME),
            )
            .unwrap();
        assert_eq!(reader.roots().unwrap()[1].last_letter, None);
    }
    drop(reader);
    drop(connection);
    writer.close().unwrap();
}

#[cfg(windows)]
#[test]
fn writer_lock_excludes_writers_but_allows_readers() {
    let directory = TestDir::new("writer-lock");
    let path = directory.catalog();
    let writer = Writer::start(&path).unwrap();
    let original = fs::read(&path).unwrap();
    assert!(matches!(Writer::start(&path), Err(CatalogError::InUse)));
    assert_eq!(fs::read(&path).unwrap(), original);
    let reader = Reader::open(&path).unwrap();
    assert_eq!(reader.image_count().unwrap(), 0);
    drop(reader);
    let identity = CatalogIdentity::read(&path).unwrap();
    assert_eq!(
        set_aside(&path, "2026-12-06", &identity),
        Err(CatalogError::InUse)
    );
    assert_eq!(fs::read(&path).unwrap(), original);
    assert!(
        !directory
            .0
            .join("catalog-damaged-2026-12-06.sqlite")
            .exists()
    );
    writer.close().unwrap();
    let lock = directory.0.join("catalog.sqlite.lock");
    assert!(lock.exists());
    drop(Writer::start(&path).unwrap());
    Writer::start(&path).unwrap().close().unwrap();
    assert!(lock.exists());
}

#[test]
fn set_aside_preserves_the_catalog_and_chooses_an_unused_name() {
    let directory = TestDir::new("set-aside");
    let path = directory.catalog();
    let date = "2026-12-06";
    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![Change::Upsert(image_record("kept.jpg"))]).unwrap();
    writer.close().unwrap();
    let identity = CatalogIdentity::read(&path).unwrap();
    let moved = set_aside(&path, date, &identity).unwrap();
    assert_eq!(moved, directory.0.join("catalog-damaged-2026-12-06.sqlite"));
    assert!(!path.exists());
    assert_eq!(
        set_aside(&path, "2026/12/06", &identity),
        Err(CatalogError::InvalidDate)
    );
    assert_eq!(
        set_aside(&path, "", &identity),
        Err(CatalogError::InvalidDate)
    );
    assert_eq!(set_aside(&path, date, &identity), Err(CatalogError::NoFile));
    let reader = Reader::open(&moved).unwrap();
    assert_eq!(reader.image_count().unwrap(), 1);
    drop(reader);

    Writer::start(&path).unwrap().close().unwrap();
    let identity = CatalogIdentity::read(&path).unwrap();
    assert_eq!(
        set_aside(&path, date, &identity).unwrap(),
        directory.0.join("catalog-damaged-2026-12-06-2.sqlite")
    );
    Writer::start(&path).unwrap().close().unwrap();
    let taken_wal = directory.0.join("catalog-damaged-2026-12-06-3.sqlite-wal");
    fs::write(&taken_wal, b"taken").unwrap();
    let identity = CatalogIdentity::read(&path).unwrap();
    assert_eq!(
        set_aside(&path, date, &identity).unwrap(),
        directory.0.join("catalog-damaged-2026-12-06-4.sqlite")
    );
    assert_eq!(fs::read(&taken_wal).unwrap(), b"taken");
}

#[cfg(windows)]
#[test]
fn stale_recovery_request_leaves_the_replacement_catalog_in_place() {
    let directory = TestDir::new("set-aside-stale");
    let path = directory.catalog();
    let date = "2026-12-06";
    let damaged = b"not a SQLite catalog";
    fs::write(&path, damaged).unwrap();
    let diagnose = || {
        let (error, identity) = Writer::start_with_recovery(&path).unwrap_err();
        assert!(matches!(
            error,
            CatalogError::Damaged(_) | CatalogError::NotACatalog
        ));
        identity.unwrap()
    };
    let first = diagnose();
    let stale = diagnose();
    let backup = set_aside(&path, date, &first).unwrap();
    assert_eq!(
        backup,
        directory.0.join("catalog-damaged-2026-12-06.sqlite")
    );

    let writer = Writer::start(&path).unwrap();
    write_batch(&writer, vec![add_root(ROOT_VOLUME, "Photos")]).unwrap();
    writer.close().unwrap();

    assert!(matches!(
        set_aside(&path, date, &stale),
        Err(CatalogError::SetAside(message)) if message.contains("has changed")
    ));
    let reader = Reader::open(&path).unwrap();
    let roots = reader.roots().unwrap();
    assert_eq!(roots.len(), 1);
    assert_eq!(roots[0].volume_key, ROOT_VOLUME);
    assert_eq!(roots[0].path, "Photos");
    assert_eq!(fs::read(&backup).unwrap(), damaged);
    let backups = fs::read_dir(&directory.0)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|entry| {
            entry
                .file_name()
                .unwrap()
                .to_string_lossy()
                .contains("-damaged-")
        })
        .collect::<Vec<_>>();
    assert_eq!(backups, [backup]);
    drop(reader);
}

#[test]
fn set_aside_moves_sqlite_sidecars_with_the_catalog() {
    let directory = TestDir::new("set-aside-sidecars");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let sidecars = [("wal", b"known WAL bytes"), ("shm", b"known SHM bytes")];
    for (suffix, bytes) in sidecars {
        fs::write(directory.0.join(format!("catalog.sqlite-{suffix}")), bytes).unwrap();
    }
    let identity = CatalogIdentity::read(&path).unwrap();
    set_aside(&path, "2026-12-06", &identity).unwrap();
    for (suffix, bytes) in sidecars {
        assert_eq!(
            fs::read(
                directory
                    .0
                    .join(format!("catalog-damaged-2026-12-06.sqlite-{suffix}"))
            )
            .unwrap(),
            bytes
        );
        assert!(
            !directory
                .0
                .join(format!("catalog.sqlite-{suffix}"))
                .exists()
        );
    }
}

#[cfg(windows)]
#[test]
fn set_aside_fails_with_an_open_reader() {
    let directory = TestDir::new("set-aside-reader");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let reader = Reader::open(&path).unwrap();
    let identity = CatalogIdentity::read(&path).unwrap();
    assert!(matches!(
        set_aside(&path, "2026-12-06", &identity),
        Err(CatalogError::SetAside(_))
    ));
    assert!(path.exists());
    assert!(
        !directory
            .0
            .join("catalog-damaged-2026-12-06.sqlite")
            .exists()
    );
    drop(reader);
}

#[cfg(windows)]
#[test]
fn set_aside_rolls_back_earlier_renames_if_a_sidecar_cannot_move() {
    use std::os::windows::fs::OpenOptionsExt;

    let directory = TestDir::new("set-aside-rollback");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let original = fs::read(&path).unwrap();
    let wal = directory.0.join("catalog.sqlite-wal");
    let shm = directory.0.join("catalog.sqlite-shm");
    fs::write(&wal, b"wal").unwrap();
    fs::write(&shm, b"shm").unwrap();
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&shm)
        .unwrap();
    let identity = CatalogIdentity::read(&path).unwrap();
    assert!(matches!(
        set_aside(&path, "2026-12-06", &identity),
        Err(CatalogError::SetAside(_))
    ));
    drop(held);
    assert_eq!(fs::read(&path).unwrap(), original);
    assert_eq!(fs::read(&wal).unwrap(), b"wal");
    assert_eq!(fs::read(&shm).unwrap(), b"shm");
    for suffix in ["", "-wal", "-shm"] {
        assert!(
            !directory
                .0
                .join(format!("catalog-damaged-2026-12-06.sqlite{suffix}"))
                .exists()
        );
    }
}

/// Stops a test that would otherwise hang.
const STOP_TIMEOUT: Duration = Duration::from_secs(30);

fn ask_from_another_thread(stop: &ReadStop) {
    thread::scope(|scope| {
        scope.spawn(|| stop.ask());
    });
}

#[test]
fn an_endless_read_is_stopped_from_another_thread() {
    const NUMBERS: &str = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n)";

    let directory = TestDir::new("stop-endless");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    // Many rows, and one row that never comes.
    for select in ["i", "COUNT(*)"] {
        let stop = ReadStop::default();
        let (begin, begun) = mpsc::channel();
        let (end, ended) = mpsc::channel();
        let reading = thread::spawn({
            let (path, stop) = (path.clone(), stop.clone());
            move || {
                let reader = Reader::open(&path).unwrap();
                let result = reader.stoppable(&stop, |reader| {
                    let sql = format!("{NUMBERS} SELECT {select} FROM n");
                    let mut statement = reader.connection.prepare(&sql).unwrap();
                    let mut rows = statement.query([]).unwrap();
                    if select == "i" {
                        rows.next().unwrap().unwrap();
                    }
                    begin.send(()).unwrap();
                    while rows.next().map_err(from_sqlite)?.is_some() {}
                    Ok(())
                });
                end.send(result).unwrap();
            }
        });
        begun
            .recv_timeout(STOP_TIMEOUT)
            .unwrap_or_else(|error| panic!("the read of {select} begins: {error}"));
        stop.ask();
        let result = ended
            .recv_timeout(STOP_TIMEOUT)
            .unwrap_or_else(|error| panic!("the stopped read of {select} ends: {error}"));
        assert_eq!(result, Err(CatalogError::Stopped), "{select}");
        reading.join().unwrap();
    }
}

#[test]
fn a_stop_before_the_first_statement_or_between_two_is_not_forgotten() {
    let directory = TestDir::new("stop-between");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let count = |connection: &Connection| {
        connection
            .query_row("SELECT COUNT(*) FROM images", [], |row| {
                row.get::<_, i64>(0)
            })
            .map_err(from_sqlite)
    };

    // Before the read begins.
    let stop = ReadStop::default();
    ask_from_another_thread(&stop);
    assert!(stop.is_asked());
    let reader = Reader::open(&path).unwrap();
    let result = reader.stoppable(&stop, |_| -> Result<(), _> { panic!("nothing is read") });
    assert_eq!(result, Err(CatalogError::Stopped));

    for (statements, in_transaction) in [(0, false), (1, false), (0, true), (1, true)] {
        let stop = ReadStop::default();
        let reader = Reader::open(&path).unwrap();
        let result = reader.stoppable(&stop, |reader| {
            let transaction =
                in_transaction.then(|| reader.connection.unchecked_transaction().unwrap());
            for _ in 0..statements {
                assert_eq!(count(&reader.connection), Ok(0));
            }
            ask_from_another_thread(&stop);
            let result = count(&reader.connection);
            drop(transaction);
            result
        });
        assert_eq!(
            result,
            Err(CatalogError::Stopped),
            "after {statements} statements, in a transaction: {in_transaction}"
        );
    }
}

#[test]
fn a_stop_after_the_read_has_ended_reaches_no_later_read() {
    let directory = TestDir::new("stop-after");
    let path = directory.catalog();
    Writer::start(&path).unwrap().close().unwrap();
    let reader = Reader::open(&path).unwrap();
    let stop = ReadStop::default();
    assert_eq!(reader.stoppable(&stop, Reader::image_count), Ok(0));

    let mut statement = reader
        .connection
        .prepare("SELECT 1 UNION ALL SELECT 2")
        .unwrap();
    let mut rows = statement.query([]).unwrap();
    assert!(rows.next().unwrap().is_some());
    ask_from_another_thread(&stop);
    assert!(rows.next().unwrap().is_some());
    assert_eq!(
        reader.stoppable(&ReadStop::default(), Reader::image_count),
        Ok(0)
    );
}
