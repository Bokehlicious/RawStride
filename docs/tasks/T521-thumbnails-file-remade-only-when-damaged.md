# T521. The thumbnails file is made again only when it is damaged — Open

- **Why:** ADR 0030 K-Q102 (owner, 2026-12-11): `thumbnails.sqlite` is a cache, and "a missing or
  damaged file is made again empty and filled again". Today `ThumbnailCache::open` in the writer
  deletes and remakes the file on **every** error of its open check, a passing `SQLITE_BUSY`, a
  locked file or an I/O error included. With a catalog of many images that throws away hours of
  background fill for nothing. Until now in `known-limits.md` (T516's review); made a task at the
  backlog sort after K6b's hand check (owner, 2026-12-11).
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/writer.rs`,
  `crates/rawstride-catalog/src/schema.rs`, `crates/rawstride-catalog/src/lib.rs`
  (`remove_thumbnail_files` only), `crates/rawstride-catalog/src/tests.rs`,
  `docs/test-inventory.md`. `reader.rs` and `CatalogError` do not change.
- **Model:** Opus — which errors delete a user's cache file, in the catalog's writer.
- **What:**
  1. **Damaged or not, by step.** The writer's open of the file has these steps, each classified
     on its own:
     - `ATTACH` (`attach_thumbnails`; SQLite reads the file's schema here): damage only on
       `ErrorCode::NotADatabase` or `ErrorCode::DatabaseCorrupt`;
     - the value checks in `check_thumbnails`: a `user_version` other than `THUMBNAILS_VERSION`,
       version 0 on a file that is not empty, or the `thumbnails` table missing: damage;
     - the column check (the `prepare` of the `SELECT … LIMIT 0`): damage on `SQLITE_ERROR`
       (rusqlite's `ErrorCode::Unknown`, "no such column"), `NotADatabase` or `DatabaseCorrupt`;
     - `PRAGMA thumbs.journal_mode = WAL`: damage only when it succeeds and answers a mode other
       than `wal`; an error from it is not damage;
     - everything else is **not** damage: busy or locked (`DatabaseBusy`, `DatabaseLocked`),
       `CannotOpen`, `PermissionDenied`, `SystemIoFailure`, `DiskFull`, `ReadOnly`, `OutOfMemory`,
       a path that is not UTF-8, the create step of a new file, `synchronous`, and any error not
       named as damage above.
  2. In `schema.rs`, new classifying versions of `attach_thumbnails` and `check_thumbnails`
     return a small `pub(crate)` result that keeps damage apart from other errors (for example an
     enum `ThumbsOpenError { Damaged(CatalogError), Unavailable(CatalogError) }`). The existing
     functions stay, with the same signatures, as thin wrappers that turn either kind into
     today's `CatalogError`, so `reader.rs` keeps its behaviour unchanged. No variant is added
     to `CatalogError`.
  3. In `ThumbnailCache::open` (`writer.rs`): remake the file (`rebuild`) only on damage. On any
     other error the file is left as it is, detached if it was attached, and `available` holds the
     error, so the session runs without thumbnails; the fill reports it once per run, as T518
     does today (`ThumbnailsFailed`). The next start tries again.
  4. **Remaking keeps nothing half deleted.** The writer turns off the checkpoint on close, so
     committed thumbnails can still be in `thumbnails.sqlite-wal`. `remove_thumbnail_files`
     (`lib.rs`) removes the main file first and stops if that fails (on Windows a file another
     connection holds open is not removed); only then are `-wal` and `-shm` removed. Its other
     callers (setting the catalog aside, K-Q102) keep their result.
  5. `recover` after a failed statement keeps its rule (only `DatabaseCorrupt` and
     `NotADatabase` mark it corrupt); it is not changed.
- **Tests to add** (`tests.rs`):
  - **a busy file is kept.** Store one thumbnail and close the writer. A holder connection opens
    `thumbnails.sqlite`, sets `PRAGMA locking_mode = EXCLUSIVE` and makes one write, so it holds
    the lock. `Writer::start` then runs (the attach fails with `SQLITE_BUSY` after rusqlite's 5 s
    busy timeout; the test takes about 5 s, which is accepted): catalog writes still work, a
    `SetThumbnail` answers `CatalogError::Thumbnails` whose text names the busy or locked file
    (so the test does not pass on another error). After the holder is closed and the writer
    started again, the thumbnail stored before is still read by `Reader::thumbnail`. (On Windows
    the old code also failed to delete a held file, so this test mainly guards the other
    platforms and the order of point 4.)
  - **the main file first:** `remove_thumbnail_files` on a main file that cannot be removed (held
    open by a connection, on Windows; on other platforms the test may be skipped with
    `#[cfg(windows)]`) leaves `-wal` in place;
  - `writer_rebuilds_invalid_thumbnail_files_and_keeps_catalog_rows` and
    `writer_rebuilds_thumbnails_after_a_statement_hits_a_corrupt_page` stay unchanged and pass
    (garbage, a newer version and wrong columns are still remade);
  - `unavailable_thumbnail_file_does_not_block_catalog_writes` stays unchanged and passes.
- **Not in this task:** a notice in the Tasks list of its own for a busy file; retrying within a
  session; the reader's busy timeout (`known-limits.md`, removed at the same sort).
- **Rules:** `AGENTS.md` (no panic paths; no new dependency).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Open | Added from the backlog sort after K6b's hand check (owner, 2026-12-11: the item "Any failed check at open makes the thumbnails file again" in `known-limits.md` becomes a task) |
| 2026-12-11 | Open | Cold read: damage classified per step (ATTACH, the value checks, the column `prepare` with `SQLITE_ERROR`, the journal mode only when it answers another mode); the old functions kept as wrappers so `reader.rs` and `CatalogError` do not change; `lib.rs` added for point 4 (`remove_thumbnail_files` removes the main file first, so a held file does not lose its `-wal`); the busy test's steps, its 5 s and its BUSY check written out |
