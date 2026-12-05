# T451. Catalog: the dependency, the schema and the migrations (ADR 0030 K1a) — Open

- **Why:** ADR 0030 K1 (`docs/adr/0030-catalog.md` §3.2, §3.3, §5.1 K-Q17, K-Q18). The catalog
  needs a SQLite file with a known schema that can be opened, created and migrated forward, and
  that is left untouched when it is newer than the program or not a catalog at all. First of four
  tasks: T451 → T452 (the writer thread and readers) → T453 (the search table and the shared text
  normalisation) → T454 (the measurement on about 250,000 made-up images). Nothing in the program uses the catalog yet (K2 turns it on).
- **Crates:** `rawstride-catalog`. **Files:**
  - `Cargo.toml` (root, `[workspace.dependencies]`: one line);
  - `crates/rawstride-catalog/Cargo.toml` (one dependency);
  - `Cargo.lock` (changed by Cargo only);
  - `crates/rawstride-catalog/src/lib.rs`;
  - `crates/rawstride-catalog/src/schema.rs` (new);
  - `crates/rawstride-catalog/src/tests.rs` (new);
  - `docs/test-inventory.md`.
- **Model:** Opus — the first use of SQLite in the program; the error cases of K-Q18 must leave the
  owner's file untouched, and the chain's later task (T452) is concurrency.
- **What:**
  1. **The dependency** (approved by the owner 2026-11-19, ADR 0030 §3.2): in the root
     `Cargo.toml`'s `[workspace.dependencies]`, under the comment on external dependencies:
     `rusqlite = { version = "=0.43.0", default-features = false, features = ["bundled"] }`. In
     `crates/rawstride-catalog/Cargo.toml`: `rusqlite.workspace = true`. Nothing else in any
     `Cargo.toml`. Run `cargo build --workspace` once so `Cargo.lock` is updated. In the log row,
     list every package `Cargo.lock` gains, with its version and its licence from its
     `Cargo.toml` (`cargo info <name>@<version>`), and say whether each licence is in the
     `accepted` list of `about.toml` (do not change `about.toml`). If one is not, or if 0.43.0
     cannot be built with the workspace's `rust-version`, stop and report.
  2. **Where the file lies** (K-Q17): `pub fn default_path() -> Option<PathBuf>` in `lib.rs`:
     `%LOCALAPPDATA%\RawStride\catalog.sqlite`, `None` without `LOCALAPPDATA` or when it is
     empty, in the same way as `settings_path` in `crates/rawstride/src/settings.rs` (read it; do
     not change it). Nothing calls it yet.
  3. **The errors:** `pub enum CatalogError` in `lib.rs`, deriving `Debug, Clone, PartialEq, Eq`
     (the tests of T451–T453 compare whole variants), with `Display` and
     `std::error::Error`:
     - `NewerSchema { found: i64, supported: i64 }` — the file was made by a newer RawStride;
     - `NotACatalog` — a SQLite file that is not RawStride's catalog (see point 5);
     - `Damaged(String)` — SQLite's `SQLITE_NOTADB` or `SQLITE_CORRUPT` (the file is not a
       database, or is damaged; rusqlite's `Error::SqliteFailure` with `ErrorCode::NotADatabase`
       or `ErrorCode::DatabaseCorrupt`), with SQLite's message, or the error's `Display` when
       the message is `None`;
     - `OlderSchema { found: i64, supported: i64 }` — `open_read` on a file not migrated yet
       (only the writer migrates; K2 opens the writer first);
     - `MigrationFailed { from: i64, to: i64, message: String }`;
     - `Sqlite(String)` — any other SQLite error, with its message.
     A private `fn from_sqlite(error: rusqlite::Error) -> CatalogError` maps the error codes. The
     `Display` texts are for the log, in English, one sentence each; the user does not see them
     yet (K2 decides what the user sees, K-Q18), so `docs/tasks/README.md` rule 13 does not apply.
  4. **Opening** in `schema.rs`: `pub(crate) fn open_write(path: &Path) -> Result<Connection,
     CatalogError>` opens the file read-write, creating it if it is missing (not its folder: a
     missing folder is an error), and `pub(crate) fn open_read(path: &Path) -> Result<Connection,
     CatalogError>` opens an existing file read-only (`SQLITE_OPEN_READ_ONLY`), refusing a missing
     file. Both, in this order, and nothing written to the file before step (b) has passed:
     (a) open the connection (rusqlite's open reads nothing; a file that is not SQLite fails at
     the first statement, in (b)); (b) check the file (point 5); (c) `open_write` only: migrate
     (point 6), then `PRAGMA journal_mode = WAL` and check that the answer is `wal` (otherwise
     `Sqlite("journal mode is <answer>, not wal")`); (d) on both: `PRAGMA foreign_keys = ON`,
     `PRAGMA cache_size = -32768` (32 MiB, within ADR 0030 §3.2's 16–64 MB), and on the write
     connection `PRAGMA synchronous = NORMAL`. rusqlite already sets a busy timeout of 5,000 ms
     at open; keep it (`Connection::busy_timeout` if it is set at all). A PRAGMA that answers
     with a row (`journal_mode`, `wal_checkpoint`) is run with `query_row` or
     `pragma_update_and_check`, not `execute`, which fails on a returned row; a PRAGMA's value
     cannot be a bound parameter, so `user_version` is written with `format!` from an integer.
     `open_read` on a file of an older schema returns `OlderSchema` and changes nothing (only the
     writer migrates).
  5. **Checking the file:** the catalog is marked with `PRAGMA application_id = 0x52535443`
     (`RSTC`). Read `application_id` and `user_version`; then:
     - both 0 and `sqlite_schema` holds no row: a new, empty file; `open_write` creates schema 1
       (point 6), `open_read` returns `NotACatalog`;
     - `application_id` not `0x52535443` (a SQLite file of another program, or an empty-looking
       file with tables): `NotACatalog`;
     - the right `application_id` with a `user_version` of 0 or below (a catalog always has 1 or
       more): `NotACatalog`;
     - `user_version` above `SCHEMA_VERSION`: `NewerSchema`;
     - `user_version` from 1 up to below `SCHEMA_VERSION`: migrate (point 6);
     - equal: open.
     A file that SQLite refuses at the first read (`SQLITE_NOTADB`, `SQLITE_CORRUPT`):
     `Damaged`. No catalog file is ever deleted, renamed, truncated or rewritten by this crate
     (K-Q18); an error leaves the main file's bytes as they were. (SQLite itself may make or
     leave its `-wal` and `-shm` side files beside a catalog in WAL mode, also on a read-only
     open; they are not the catalog's data.)
  6. **Migrations:** `pub const SCHEMA_VERSION: i64 = 1;` and a list
     `pub(crate) const MIGRATIONS: &[&str]`, where entry `i` takes the schema from version `i` to
     `i + 1` (entry 0 creates schema 1 and sets `application_id`). The missing migrations run in
     **one** transaction (`transaction_with_behavior(TransactionBehavior::Immediate)`), with
     `PRAGMA user_version = <new>` inside it (both header PRAGMAs are transactional); any error
     rolls the whole transaction back and returns `MigrationFailed { from, to, message }`, so the
     file is at its old version. `pub(crate) fn migrate_with(connection: &mut Connection,
     migrations: &[&str]) -> Result<(), CatalogError>`, which `open_write` calls with
     `MIGRATIONS`, lets a test give its own list; its target version (`to`) is
     `migrations.len()`, not `SCHEMA_VERSION`.
  7. **Schema 1** (ADR 0030 §3.3, made concrete; the fields are ADR 0022 §2.1's, as
     `Field` in `crates/rawstride/src/meta_filter.rs` lists them, read it; plus the rating,
     the label, the position, the file's size and mtime). Write it as migration 0:
     ```sql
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
       path TEXT NOT NULL,                   -- from the volume's root, '\' separated, no drive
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
                                             -- as rawstride_metadata::Rating: 1-5, -1 rejected,
                                             -- NULL unrated (0 is not a value)
       label TEXT,
       capture_time INTEGER,                 -- as the folder filter's Value::Date: seconds since
                                             -- 1970-01-01 00:00:00, no time zone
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
     ```
     A value the file does not have is stored as `NULL`, never as 0 or an empty text (ADR 0030
     §5.1, edge cases). The search table comes in T453, which adds it to migration 0 rather than
     as a migration of its own: no catalog file exists anywhere before K2 turns the catalog on,
     so schema 1 is not final until K1 is done.
  8. **`lib.rs`:** replace the module comment's "Responsibilities (planned)" with what the crate
     now holds and what K1's later tasks add (T452, T453); `mod schema;` (private) with
     `pub use schema::SCHEMA_VERSION;`; `#[cfg(test)] mod tests;`. Until T452 calls them,
     `open_write`, `open_read`, `migrate_with`, `MIGRATIONS` and `from_sqlite` are used only by
     tests: mark each `#[cfg_attr(not(test), allow(dead_code))]`, as
     `crates/rawstride/src/metadata.rs` does, so clippy has no warning (T452 removes the
     attribute where it then calls them).
- **Tests to add** (in `src/tests.rs`; each test's catalog file in its own folder under
  `std::env::temp_dir()`, named for the test and the process id as other crates' tests do, for
  example `crates/rawstride/src/external.rs`, and removed at the end):
  1. A new file: `open_write` creates it; `user_version` is 1, `application_id` is
     `0x52535443`, `journal_mode` is `wal`, and every table and index of point 7 is found by
     name in `sqlite_schema` (looked up by name, not compared as an exact set: SQLite adds
     `sqlite_autoindex_*` rows, and T453 adds the search table).
  2. Opening the same file again with `open_write` and with `open_read` succeeds and changes
     nothing (the `sqlite_schema` rows and `user_version` the same; side files may appear).
  3. `open_read` on a missing file returns an error and creates no file; on a new empty file
     (0 bytes) it returns `NotACatalog` and the file stays 0 bytes.
  4. A file with `user_version` 2 and the right `application_id`, made with a plain
     `rusqlite::Connection` in the default rollback-journal mode (one table, the two PRAGMAs):
     `open_write` and `open_read` return `NewerSchema { found: 2, supported: 1 }`, the file's
     bytes (read before and after) are the same, and no `-wal` file exists afterwards. A
     helper makes this file; T452's test 9 uses it too.
  4a. Files made the same way with the right `application_id` and `user_version` 0, and with
     `user_version` -5: `NotACatalog` from both opens, bytes unchanged.
  5. A SQLite file of another program (a table `t`, `application_id` 0): `NotACatalog`, bytes
     unchanged.
  6. A file of 4,096 bytes of text that is not SQLite: `Damaged`, bytes unchanged.
  7. A migration that fails: a version-0 file migrated with `migrate_with` and a list whose
     second entry is invalid SQL: `MigrationFailed { from: 0, to: 2, .. }`, and afterwards
     `user_version` is 0 and no table of the first entry exists (rolled back as a whole).
  8. A migration from an older version: a file at version 1 with a list of two entries (the
     second adds a table): migrated to 2 in one go, the new table exists.
  8a. Point 5's rules for `user_version` sit in one private function (for example
     `fn check_version(found: i64, supported: i64, writer: bool)`), so they are tested with any
     numbers, since `SCHEMA_VERSION` is 1: found 1, supported 2, reader → `OlderSchema { found:
     1, supported: 2 }`; the same as writer → migrate; found 3, supported 2 → `NewerSchema` for
     both; found 0 or -5 → `NotACatalog` for both; found 2, supported 2 → open.
  9. The constraints of point 7: a row with `stars` 6 or 0, a `latitude` of 91 or an
     `image_texts.field` of `'city'` is refused; a row whose values are all `NULL` except the
     required ones is accepted and reads back as `NULL`.
  10. `default_path` as `settings_path_is_in_the_rawstride_folder_of_local_app_data` in
      `crates/rawstride/src/settings.rs` tests `settings_path`: the environment is only read,
      never changed; with `LOCALAPPDATA` set and not empty the path is
      `<LOCALAPPDATA>\RawStride\catalog.sqlite`, otherwise `None`.
- **Not in this task:** the writer thread and readers (T452); the search table and text
  normalisation (T453); the measurement (T454); volumes' recognition, roots, turning the catalog on, and what the user
  sees for each error (K2); reading images (K3); `THIRD-PARTY-NOTICES.txt`, which the reviewer
  makes again at the Done with `tools\third-party-notices.ps1`.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside
  tests. No `unsafe`. The SQL above is the schema: a change to it (a column, a constraint) is
  reported, not made on the agent's own. `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK (including `cargo audit` on the new packages) and
  `git status --short` shows only the files above (the new ones untracked) and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for the cold read and the chain review |
| 2026-12-05 | Blocked | Cold read: doable with the named files; rusqlite 0.43.0 (MIT, Rust 1.89) bundles SQLite 3.54.1 with FTS5 and dbstat; new packages expected: rusqlite, libsqlite3-sys, fallible-iterator, fallible-streaming-iterator, vcpkg. Fixed: `migrate_with` and `MIGRATIONS` `pub(crate)`, `migrate_with` takes `&mut Connection` and migrates to `migrations.len()`; the dead-code attribute until T452; `mod schema` private with `SCHEMA_VERSION` re-exported; PRAGMAs that answer with a row read with `query_row`, `user_version` by `format!`; journal mode not `wal` named; `application_id` right with `user_version` 0 or below is `NotACatalog` (test 4a); `stars` 0 refused (NULL is unrated); `capture_time` has no time zone; `Damaged` without a message; test 1 looks tables up by name; test 4's file made in rollback-journal mode by a helper, since a read-only open of a WAL file leaves `-wal`/`-shm`; K-Q18's 'unchanged' is the main file's bytes; Done when by `git status --short` |
| 2026-12-05 | Open | Chain review (T451–T454): no blocker; between the tasks, every API name T453 and T454 use is T452's with the same signature, FTS5 and dbstat are in the bundled build, and a failed COMMIT rolls back. Fixed: `OlderSchema` of its own for `open_read` on a file not migrated yet (K-Q18: a distinct error per case), with test 8a on one version-check function; `CatalogError` derives `Debug, Clone, PartialEq, Eq`; T452 removes all five dead-code attributes; T453 adds `search` to T451 test 1's names, counts `removed` from `RETURNING`, and tests `å` alone; T454 makes its folder again and says the cache was warm. What K1 does not guarantee for K2–K5 (writer before readers, two writers, no mark-missing, an unbounded queue, old values over new between K3 and K4, ids not stable, NFC/NFD) went to the step plan's note. The write chain's check question does not apply: the chain writes only the catalog's own file. Set Open |
