# T516. The catalog's thumbnails file, `thumbnails.sqlite` — Done

- **Why:** ADR 0030 K-Q87, K-Q89, K-Q101 and K-Q102 (owner, 2026-12-09 and 2026-12-11). The
  catalog's thumbnails are kept in a file of their own beside the catalog file, as a cache: a
  thumbnail leaves with its image's row, a thumbnail is never handed out for a file that has
  changed since it was made, and a missing or damaged file is made again empty without touching
  the catalog.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/schema.rs`,
  `crates/rawstride-catalog/src/writer.rs`, `crates/rawstride-catalog/src/reader.rs`,
  `crates/rawstride-catalog/src/record.rs`, `crates/rawstride-catalog/src/lib.rs`,
  `crates/rawstride-catalog/src/tests.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a second SQLite file with the writer thread, and removal across two files.
- **What:**
  1. **The file and its place (`lib.rs`, `schema.rs`).** A new `pub fn thumbnails_path(catalog:
     &Path) -> PathBuf`: `thumbnails.sqlite` in the catalog file's folder. Its schema, with its
     own `user_version` (1), is one table `thumbnails(image_id INTEGER PRIMARY KEY, size INTEGER
     NOT NULL, mtime INTEGER NOT NULL, orientation INTEGER, jpeg BLOB)`, where `size` and `mtime`
     are the image's as the catalog stores them (`images.size`, `images.mtime`), `orientation` the
     one it was made with (`images.orientation`), and a `NULL` `jpeg` means "none possible"
     (K-Q101). The catalog file's schema and `SCHEMA_VERSION` are not changed.
  2. **The stamp decides (against stale rows and reused ids).** `images.id` is reused by SQLite
     after a delete, and rows may be left behind (point 5). So a thumbnail row counts only while
     its `size`, `mtime` and `orientation` equal the row of `main.images` with the same id
     (`orientation` compared with `IS`, so two `NULL`s are equal). Every read in point 6 joins
     `main.images` and applies this; a row that does not match is treated as absent.
  3. **Opened by the writer (`writer.rs`).** In `Writer::start_with_recovery`, after `open_write`
     has returned and before the writer thread is spawned, the file is attached to the writer's
     connection (`ATTACH … AS thumbs`), made when it does not exist, and set to
     `PRAGMA thumbs.journal_mode = WAL` and `thumbs.synchronous = NORMAL`. At open only a cheap
     check is made: the attach succeeds, `thumbs.user_version` is 1 (or 0 for a new file, which is
     then given the schema) and the table has the expected columns. No `quick_check` (it would
     read the whole file, about 2.5 GB, at every start). When the cheap check fails or the version
     is newer, the file is detached, deleted with its `-wal` and `-shm`, and made again empty.
     When a later thumbnails statement answers `SQLITE_CORRUPT` or `SQLITE_NOTADB`, the same is
     done once in the writer thread. When even making it fails, the writer runs without
     thumbnails: every `SetThumbnail` batch answers a new `CatalogError::Thumbnails(String)`.
     The catalog itself opens and writes as before in every one of these cases (K-Q102). The
     two-window lock (`open_lock`) covers both files: no new lock file.
  4. **A new change (`record.rs`, `writer.rs`).** `Change::SetThumbnail { volume_key, folder,
     file_name, size, mtime, orientation: Option<u16>, jpeg: Option<Vec<u8>> }` writes or
     replaces the image's row, looked up by its identity. It is passed over when the image is not
     in the catalog, or when the given `size`, `mtime` and `orientation` differ from the image
     row's (so a late write never replaces a newer thumbnail with one of an older file). A batch
     with a `SetThumbnail` whose write to the thumbnails file fails answers
     `CatalogError::Thumbnails` and leaves the catalog file unchanged; a caller puts thumbnails in
     batches of their own (T517). `CatalogError::Thumbnails` gets its `Display` text in `lib.rs`.
  5. **Removed with the image's row (K-Q89).** Every way an image row leaves the catalog
     (`Remove`, `RemoveMissing`, `RemoveRoot`, a folder's `ON DELETE CASCADE`) also removes its
     thumbnail, in the writer, with no read of the disk. This is done by a separate statement
     after the catalog's own delete in the same batch (for example deleting the ids collected
     before the delete, or `DELETE FROM thumbs.thumbnails WHERE image_id NOT IN (SELECT id FROM
     main.images)` once at the end of a batch that removed rows), and its failure is ignored, so a
     damaged or full thumbnails file never fails a catalog change (K-Q102). No trigger is used.
     Rows it leaves behind are harmless by point 2. An `Upsert` keeps the image's `id`
     (`ON CONFLICT … DO UPDATE`), so its thumbnail row is kept, and point 2 tells whether it is
     still current.
  6. **Read (`reader.rs`).** `Reader::open` attaches the file read-only when it exists, with a
     busy timeout (for example 1 s); a failed attach does not fail `Reader::open`. New functions,
     each applying point 2:
     - `thumbnail(volume_key, folder, file_name) -> Result<Option<Vec<u8>>, CatalogError>`: the
       stored JPEG when it is current, `None` when there is none, it is "none possible" or it is
       not current; without the attachment `Ok(None)`;
     - `thumbnail_stamps(volume_key, root) -> Result<HashMap<(String, String), (i64, i64,
       Option<u16>)>, CatalogError>`: for every image under `root` (`path_under_root`, as
       `stamps` does), keyed by (folder, file name), the stamp of its current thumbnail row, "none
       possible" included; an image without a current row is not in the map (T517);
     - `images_needing_thumbnails(volume_key, root, limit) -> Result<Vec<(String, String, i64,
       i64, Option<u16>)>, CatalogError>`: folder, file name, size, mtime and orientation of up to
       `limit` images under `root` that are not marked Missing, not Could Not Be Read (K-Q73) and
       have no current row (a current "none possible" row counts as done), in a fixed order
       (T518);
     - `count_needing_thumbnails(volume_key, root) -> Result<u64, CatalogError>`, the same
       condition counted (T518's progress);
     - `thumbnail_stamps`, `images_needing_thumbnails` and `count_needing_thumbnails` answer
       `CatalogError::Thumbnails` when the file is not attached, so a caller never takes "not
       attached" for "nothing needed" (an empty map would make T517 make every thumbnail again).
  7. **Turned off and Start a New Catalog.** Turning the catalog off closes the writer's
     connection and with it the attachment, and keeps the file (K-Q25, K-Q102): nothing new is
     needed for this beyond a test. `set_aside` (Start a New Catalog) also deletes the thumbnails
     file with its `-wal` and `-shm`, after the catalog file has been renamed; a delete that fails
     is ignored, since point 2 keeps old rows from being shown for the new catalog's images.
- **Tests to add** (`tests.rs`, with a catalog in a temporary folder):
  - a thumbnail written with `SetThumbnail` is read back by `thumbnail` and its stamp by
    `thumbnail_stamps`; a "none possible" row reads as `None` from `thumbnail` and is in
    `thumbnail_stamps`;
  - after an `Upsert` that changes the image's size, mtime or orientation, `thumbnail` answers
    `None` and the image is listed by `images_needing_thumbnails`; an `Upsert` with the same
    stamp keeps it;
  - a `SetThumbnail` whose stamp differs from the image row's is passed over;
  - `Remove`, `RemoveMissing`, `RemoveRoot` and a folder's cascade each remove the thumbnail
    row;
  - an image removed and a new image given the same id: the old row is not handed out;
  - `images_needing_thumbnails` leaves out Missing and unreadable images, an image with a
    current thumbnail and one with a current "none possible", and lists one whose stamp or
    orientation differs; `count_needing_thumbnails` agrees; `limit` is obeyed;
  - a thumbnails file of garbage bytes, and one with a newer `user_version`, is made again empty,
    and every catalog row is kept;
  - with the thumbnails file not writable (for example a directory in its place), the writer
    starts, image batches succeed, a `Remove` succeeds, and a `SetThumbnail` batch answers
    `CatalogError::Thumbnails`;
  - a catalog without a thumbnails file opened by `Reader::open` opens, `thumbnail` answers
    `None`, the other three answer `CatalogError::Thumbnails`, and the file is not made;
  - the thumbnails file is in WAL mode after the writer has opened it;
  - `set_aside` deletes the thumbnails file.
- **Not in this task:** making thumbnails (T515, T517, T518) and showing them (T519).
- **Rules:** `AGENTS.md`. No new dependency: the bundled SQLite of `rusqlite` is used.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (ADR 0030 K6b, chain T515 → T516 → T517 → T518 → T519) |
| 2026-12-11 | Blocked | Cold read: the attach placed after `open_write` with its own WAL; a cheap check at open instead of `quick_check`; `Reader::open` not failed by the attach; the stamp join (point 2) added. Chain review: no trigger, so a damaged file never fails a catalog delete (point 5); stamp-checked `SetThumbnail`; `thumbnail_stamps` per root; "not attached" an error, not an empty answer; busy timeout; `set_aside` deletes `-wal` and `-shm` |
| 2026-12-11 | Open | T515 done |
| 2026-12-11 | Ready for review | Added the WAL thumbnail cache, stamp-checked reads and writes, removal and recovery. All 113 catalog tests passed on Windows, including 13 added here. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 547c26d62dd4f881b449393e5b2679b2dbde202a`<br>`Tested state: files bfd2170dee226898d6071726ec2edba3ba905afa5b629364f46bf5b70fea20ae`<br>`Tested state at end:`<br>`Tested state: HEAD 547c26d62dd4f881b449393e5b2679b2dbde202a`<br>`Tested state: files bfd2170dee226898d6071726ec2edba3ba905afa5b629364f46bf5b70fea20ae`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`commit message hooks: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`cargo doc --workspace --no-deps: OK` |
| 2026-12-11 | Done | Review: the diff matches the task; check.ps1 all OK (4016 passed, no clippy warnings). `remove_root` now relies on the folders' `ON DELETE CASCADE` for image rows (foreign keys on, `search` deleted first as before). The reviewer added T516 and the new total to `docs/test-inventory.md`'s heading line, which the run left out. Notes to `known-limits.md` (For developers, the catalog's thumbnails): a mixed batch not atomic across the two files, any failed check at open makes the file again, the reader's busy timeout lowered to 1 s for the whole connection, the write lock taken by a no-op `UPDATE` instead of `BEGIN IMMEDIATE`. Next: T517 |
