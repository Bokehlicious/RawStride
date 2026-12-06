# T460. Catalog: schema 2 for sidecars, languages, missing and unreadable images (ADR 0030 K3a) — Done

- **Why:** ADR 0030 §5.3: the change check compares a RAW's sidecar too (K-Q31), the catalog keeps
  every language of a text so the search gives a folder tab's hits (K-Q30), a file gone is marked
  Missing and found again (K-Q36), an image ExifTool cannot read is kept with its name only
  (K-Q35), and the page Catalog shows counts per catalog folder (K-Q41). These need new columns,
  schema version 2 (K-Q40), and a few reads and changes the index of T462–T465 uses. First of six
  tasks: T460 → T461 → T462 → T463 → T464 → T465.
- **Crates:** `rawstride-catalog` (and one test line in `rawstride`). **Files:**
  - `crates/rawstride-catalog/src/schema.rs`;
  - `crates/rawstride-catalog/src/record.rs`;
  - `crates/rawstride-catalog/src/writer.rs`;
  - `crates/rawstride-catalog/src/reader.rs`;
  - `crates/rawstride-catalog/src/lib.rs` (the new types' `pub use` at the crate root, as
    `RootRow`'s);
  - `crates/rawstride-catalog/src/tests.rs`;
  - `crates/rawstride-catalog/tests/measure.rs` (its `ImageRecord` literal gets the new fields,
    empty; nothing else);
  - `crates/rawstride/src/catalog_shell.rs` (test point 9 only);
  - `docs/test-inventory.md`.
- **Model:** Opus — a schema migration of the catalog (K-Q18's rules) and more than one crate.
- **What:**
  1. **Migration 2** (`schema.rs`): a second entry in `MIGRATIONS`, applied by the existing
     `migrate_with` in its one transaction (K-Q18), and `SCHEMA_VERSION = 2`:
     - `images` gets `sidecar_size INTEGER` and `sidecar_mtime INTEGER` (nanoseconds since
       1970-01-01 UTC, as `mtime`; both `NULL` when the image has no sidecar or its kind reads none)
       and `unreadable INTEGER NOT NULL DEFAULT 0 CHECK (unreadable IN (0, 1))`;
     - a new table `image_languages (image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE
       CASCADE, field TEXT NOT NULL CHECK (field IN ('title', 'description',
       'copyright_notice')), position INTEGER NOT NULL, text TEXT NOT NULL, PRIMARY KEY
       (image_id, field, position)) WITHOUT ROWID`: the languages of a text other than the one in
       the `images` column.
     Nothing else in the version 1 schema changes. A version 1 catalog's rows keep their values;
     the new columns are `NULL` and `0`.
  2. **The record** (`record.rs`): `ImageRecord` gets
     - `pub sidecar_size: Option<i64>` and `pub sidecar_mtime_ns: Option<i64>`;
     - `pub unreadable: bool` (K-Q35: the image's values could not be read; its other fields
       are then empty, as the caller sets them);
     - `pub other_languages: Vec<(LanguageField, String)>` with a new
       `pub enum LanguageField { Title, Description, CopyrightNotice }` (`Debug, Clone, Copy,
       PartialEq, Eq`), in the order the caller gives.
     The existing callers in `rawstride-catalog`'s `tests.rs` and `tests/measure.rs` get the new
     fields with empty values. The new public types of this task (`LanguageField`,
     `StoredStamp`, `RootCounts`) live in `record.rs` and are re-exported at the crate root.
  3. **Storing them** (`writer.rs`): `store_record` writes the three columns (an `Upsert` still
     sets `missing = 0`), clears and writes `image_languages` as it does `image_texts` (blank texts
     skipped, positions counted per field), and `search_text` adds the other languages of Title
     and Description, after the field's own value, so a word only in another language is found
     (K-Q30). The copyright notice is not a search field and stays out of the search text, as
     today. The comment that ties the fields to `SEARCH_FIELDS` stays true.
  4. **Missing** (`record.rs`, `writer.rs`): a new
     `Change::SetMissing { volume_key: String, folder: String, file_name: String, missing: bool }`
     sets the image's `missing` column and nothing else. An empty `volume_key` is refused with
     `InvalidRecord` as the other changes do (`validate_volume_key`). An image the catalog does
     not have is not an error and changes nothing. `WriteReport` gets `pub missing_changed: usize`, the rows
     whose `missing` was changed. An `Upsert` keeps setting `missing = 0` (an image read again is
     found).
  5. **Values the schema refuses** (`record.rs`, K-Q35): `pub fn clear_invalid(&mut self) ->
     Vec<&'static str>` on `ImageRecord` clears each value the `images` table's `CHECK`s or
     `store_record` would refuse, so one bad value never fails a batch, and returns the cleared
     fields' Rust names (`"stars"`, `"latitude"`, `"longitude"`) in that order: `stars` outside
     `-1..=5`, or `0`; a latitude outside `-90..=90` or a longitude outside `-180..=180`, or
     either not finite, clears **both** (a position is a pair, and one coordinate alone is no
     position). Other floats need nothing: `store_record` already stores a value that is not
     finite as `NULL`. An empty `volume_key` or `file_name` is a caller's error and is not cleared.
  6. **Reads for the change check and the page** (`reader.rs`):
     - `pub fn stamps(&self, volume_key: &str, root: &str) -> Result<Vec<StoredStamp>,
       CatalogError>`: every image whose folder is `root` or lies under it, on that volume, with
       the same exact-case rule as the writer's `UNDER_ROOT` (T459; an empty `root` is the whole
       volume). `root` need not be a stored catalog folder. `UNDER_ROOT` is written for a join of
       `folders f` and `roots r`; make the rule usable by the reader with `root` as a parameter
       (for example a `pub(crate)` SQL fragment or function shared by both), without changing
       the writer's behaviour. The result has
       `pub struct StoredStamp { pub folder: String, pub file_name: String, pub size: i64,
       pub mtime_ns: i64, pub sidecar_size: Option<i64>, pub sidecar_mtime_ns: Option<i64>,
       pub missing: bool, pub unreadable: bool }` (`Debug, Clone, PartialEq, Eq`), sorted by
       folder and file name (`BINARY`). A folder `A2` is not under `A`.
     - `pub fn root_counts(&self) -> Result<Vec<RootCounts>, CatalogError>`: for each catalog
       folder, `pub struct RootCounts { pub volume_key: String, pub path: String, pub images:
       u64, pub missing: u64, pub unreadable: u64 }` (`Debug, Clone, PartialEq, Eq`), in the order
       of `roots()`; `images` counts every image under it, Missing ones included.
     - `image()` returns the new fields too: `other_languages` in `LanguageField`'s order (Title,
       Description, CopyrightNotice), then by position.
  7. **Existing tests that assume version 1** (`tests.rs`; README rule 5 allows this change
     because this task raises the version, and each test keeps its intent): an asserted
     `user_version` or `supported` of 1 becomes `SCHEMA_VERSION`; a "newer" catalog made with
     version 2 is made with `SCHEMA_VERSION + 1` (and the expected `found` with it); in
     `older_catalog_runs_only_missing_migrations` the migration list becomes every entry of
     `MIGRATIONS` followed by the additional step, so the additional step is still the one that
     is missing. Among them `writer_creates_schema_one` (renamed only if its name states the
     version), the newer-catalog and newer-WAL-catalog tests,
     `public_open_reports_a_newer_catalog…` and `writer_retries_an_interrupted_migration`. No
     other existing test is changed beyond this and the new fields: the `WriteReport { … }`
     literals in `tests.rs` get `missing_changed: 0` (or the count the test's batch now gives),
     and the `ImageRecord` literals get the new fields empty. One that fails otherwise: stop and
     ask.
- **Tests to add** (`tests.rs`, a temporary folder per test):
  1. A version 1 catalog with one image (made with `MIGRATIONS[0]` and `PRAGMA user_version =
     1`, as the existing migration tests make an old schema) is opened by `Writer::start`:
     `user_version` is 2, the image is unchanged, its new columns `NULL` and `0` (read with a plain
     `Connection` query), and `image_languages` exists.
  2. A record with a sidecar, `unreadable = true` and two other languages for Title and one for
     the copyright notice, given in the order `image()` returns them, is read back equal.
  3. `search` finds a word that is only in another language of the Title, and one only in another
     language of the Description; a word only in another language of the copyright notice is not
     found.
  4. `SetMissing` true then false on a stored image: `stamps` shows `missing` each time and
     `missing_changed` is 1 each time; on an image the catalog lacks: no error, 0. An `Upsert` of a
     Missing image clears `missing`.
  5. `clear_invalid`: stars 0, 6 and -2 cleared and named; a latitude of 95 clears both
     coordinates and names both; a longitude of `NaN` with a valid latitude clears both; a valid
     record unchanged with an empty list. A batch of a record with stars 6 and a latitude of 95,
     after `clear_invalid`, is written; the same record without `clear_invalid` fails its batch.
  6. `stamps` on root `Photos` lists images in `Photos` and `Photos\2024`, not in `Photos2` or on
     another volume, in folder and name order.
  7. `root_counts` with two catalog folders, three images (one Missing, one unreadable) under the
     first and none under the second.
  8. Re-running the migration on a version 2 catalog changes nothing (open twice).
  9. In `crates/rawstride/src/catalog_shell.rs`, the test that makes a catalog of a newer schema
     by writing the header's `user_version` writes `SCHEMA_VERSION + 1` instead of `2` (converted
     to `u32` with `u32::try_from` for `to_be_bytes`, `rawstride_catalog::SCHEMA_VERSION`
     imported in the test module), and asserts `NewerSchema { found: SCHEMA_VERSION + 1, .. }`,
     so it still makes a newer schema (the test's intent unchanged).
- **Not in this task:** the listing and the change plan (T462); reading images (T461, T463); the
  page Catalog's counts on screen and its greyed list (T464).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Open | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Open | Cold read: doable once two files are added. Changed: `tests/measure.rs` (its `ImageRecord` literal) added to the files; the existing tests that assume version 1 named, with how each keeps its intent (point 7); `catalog_shell.rs`'s newer-schema test also asserts `SCHEMA_VERSION + 1` and converts to `u32`; `clear_invalid` only for what the schema refuses (stars, the position as a pair), returning Rust field names; `stamps` shares `UNDER_ROOT`'s rule with a `root` parameter, an empty `root` the whole volume; `image()`'s order of other languages fixed; the new types in `record.rs`, re-exported; `SetMissing` refuses an empty volume key |
| 2026-12-06 | Open | Chain review (T460–T465, one fresh agent, owner's yes 2026-12-06): fixed in the tasks: T464 takes the folders added at Save from the draft, since the reader does not see the queued `AddRoot` yet (else hand check point 1 fails); T463 reads a chunk again one image at a time after a failure of the whole read, so one bad file is marked unreadable instead of stopping its disk at every run; T463 reads a folder removed and added again in one run (item ids); T462 makes a folder unreadable on an error in the middle of it, so a disk pulled during the listing marks nothing Missing; T464 names `lib.rs` and the two menu-order tests, T460 the `WriteReport` literals; T465 looks the destination up at the first `Placed` (it may not exist at `Planned`); a failed batch stops the run; the pause wait checks the stop flag. Accepted: a third ExifTool process for at most one chunk after a stop (T463, for `known-limits.md`); ExifTool's disk reads at normal disk priority (ADR 0030 §5.3, note of 2026-12-06). The write chain's check question (`reviewing.md` §7) does not apply: the chain writes only the catalog, never the user's files |
| 2026-12-06 | Ready for review | Implemented schema 2, sidecar stamps, alternate languages, Missing updates, invalid value clearing, and catalog folder counts. All 58 catalog tests passed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>Start: `Tested state: HEAD 5921205e5ff38db1dec4a719a65fb12b5abd4d01`<br>`Tested state: files 2c7390c6bb8c4b42ff46eb1ccbf88cb7406f5da36b56961bb880b5a7a06c2f85`<br>End: `Tested state: HEAD 5921205e5ff38db1dec4a719a65fb12b5abd4d01`<br>`Tested state: files 2c7390c6bb8c4b42ff46eb1ccbf88cb7406f5da36b56961bb880b5a7a06c2f85`<br>`Tested state: unchanged during the run`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-06 | Done | Reviewed the migration, language storage and search, Missing changes, value clearing, stamps, folder counts and required tests. One independent reviewer, approved by the owner, found no defects or test gaps in T460. T464 already covers the Settings list when an older catalog is off. The reviewer's ordinary Windows check ran outside the sandbox with the process locale set to C and `PW_TESTDATA` set. All checks passed with the same tested state as above, including 58 catalog tests and 3,617 passed, 135 ignored and 0 failed across the workspace. Clippy had no code warnings. Updated the test inventory total and changelog. T461 set Open. |
