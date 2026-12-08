# T485. Catalog: a faster schema 3 migration (ADR 0030 K5) — Done

- **Why:** ADR 0030 §5.5, decided by the owner 2026-12-08: T479 measured 59.4 s for
  `Writer::start` migrating a schema-2 catalog of 250,000 images to schema 3, the size of the
  owner's archive, with the window held (a warm file, so a lower bound). `fill_values`
  (`schema.rs`) reads each image with several statements of `ImageLists` (keywords, Person Shown,
  Creator, the language fields) and writes about 13 rows per image into `image_values`, about
  3.2 million rows, while the index `image_values_field` is kept up to date row by row with
  SQLite's default page cache of about 2 MB (`open_write` runs `migrate_with` before
  `configure_writer` sets the writer's 32 MB). This task makes the migration faster; T486 moves it off the window thread.
  First of two: **T485** → T486.
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/schema.rs`;
  - `crates/rawstride-catalog/src/reader.rs` (`ImageLists` only, if point 3 is done there);
  - `crates/rawstride-catalog/src/tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the catalog's schema and migration, and a measurement read by the owner.
- **What:**
  1. **The index after the rows:** the `CREATE INDEX image_values_field …` statement moves out of
     `MIGRATIONS`' version-3 text into `fill_values`, run after its loop, in the same transaction,
     with byte for byte the same text (SQLite keeps the text as written in `sqlite_schema`). A
     new, empty catalog runs every migration from version 0 and calls `fill_values` for version 3
     too, so it gets the index as well.
  2. **A larger page cache during the migration:** `open_write` sets `PRAGMA cache_size` on the
     writer connection to a larger value (for example -262144, 256 MB) before `migrate_with`;
     `configure_writer` already sets the writer's normal -32768 after it, and a failed migration
     drops the connection, so nothing else resets it. After T486 the migration runs while the
     window works, so the log row gives the measurement's peak working set if the test prints one
     (the cache adds up to its size to the program's memory during the migration only).
  3. **Fewer statements per image:** `fill_values` reads the list values for all images in a few
     statements ordered by image id, walked beside the images' statement, rather than several
     statements per image (`ImageLists::read_into` stays as it is: the single-image read uses it).
     The values come in the same order as `read_into` gives them: keywords by
     `text COLLATE BINARY`, texts by position, and the language fields in `LanguageField::ALL`'s
     order, then position. If the measurement after points 1–2 shows the list reads take little
     of the time, this point is left out and the log says why with the numbers.
  4. **Nothing else changes:** `image_values` holds exactly the rows it holds today after the
     migration (the existing migration tests stay unchanged and pass); the migration stays one
     transaction (`migrate_with`), so a program closed during it leaves schema 2.
  5. **Run the measurement** before the change and after it, once each by hand
     (`docs/TESTING.md` §5): `cargo test --workspace --release -- --ignored --nocapture
     catalog_schema_3_migration_with_250000_images`, and paste both runs' printed lines into the
     log row with what `docs/TESTING.md` §4.6 asks of a measurement. No limit was set; the owner
     judges the time. Neither run's test changes.
- **Tests to add** (`tests.rs`; `schema_two_migration_fills_the_same_values_as_upsert` and the
  `cache_size` checks already there stay unchanged and pass): a schema-2 catalog
  (`create_schema_two`) with images that have keywords, Person Shown, Creator and language fields,
  one image with no list values and images whose list rows interleave by id, migrated to 3, holds
  the same `image_values` table as the same images written into a new schema-3 catalog (the whole
  table compared as sorted rows); and `image_values_field`'s `type`, `name`, `tbl_name` and `sql`
  in `sqlite_schema` are the same in both (not `rootpage`).
- **Not in this task:** running the migration off the window thread (T486); any change of the
  schema's tables or of the measurement test.
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the measurements of point 5 are in the log, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added; waits for T484 |
| 2026-12-08 | Blocked | Cold read: the migration runs with SQLite's default cache (about 2 MB), not 32 MB, since `configure_writer` comes after `migrate_with`; corrected in Why. Changed: the index statement moves into `fill_values` with the same text (left in the version-3 SQL it would run before `after`); the cache set in `open_write` before `migrate_with`, no reset needed; the list order of `read_into` named, which stays for the single-image read; the test uses `create_schema_two`, compares the whole table and the index's `sql` (not `rootpage`), and the existing row and cache tests stay |
| 2026-12-08 | Blocked | Chain review (T485–T486, one fresh agent, the owner's yes): T485 builds alone; the tests with a no-op `after` do not check the index, a failed fill returns before it, a new catalog still gets it, and the cache checks still see -32768. T486 uses nothing T485 adds. Changed: the larger cache's memory named, since after T486 it is used while the window works; the rest in T486's log |
| 2026-12-08 | Blocked | T484 done; now waits for T488 (the owner's choice: the value lists first) |
| 2026-12-08 | Open | T488 done; opened in its Done commit |
| 2026-12-08 | Ready for review | Builds the index after the backfill, uses a 256 MiB migration cache with a read-only probe held while setting it to preserve hot rollback journal rejection, and reads all lists in three ordered queries. The regression test compares the full value table and the index definition. **Measurement (TESTING §4.6).** Intel Core i7-9700K (8 cores), 32 GiB RAM, Kingston SNV3S1000G NVMe SSD, Windows 11 Home 26H2 build 26300.9974. Cargo release build. One run per build with `cargo test --workspace --release -- --ignored --nocapture catalog_schema_3_migration_with_250000_images`. The test generates 250,000 deterministic synthetic images under the workspace target directory, converts the catalog to schema 2, then times `Writer::start` through `close()` with `Instant` on a warm file. Single samples, so no distribution statistics. The test did not report peak working set. Migration time fell by 33.609 s (56.6%).<br>**Before (exit 0)**<br>`Vocabulary: 598 of 1000 words contain å, ä or ö`<br>`Catalog write: 120.019 s, 2083.006 images/s`<br>`Writer::start (migration 2 to 3) and close(): 59.407 s`<br>`Schema version after the migration: 3`<br>`image_values rows: 3186575`<br>`Schema 3 migration: the window is held 59.407 s at the first start after the update (no limit set; for the owner to judge)`<br>**After (exit 0)**<br>`Vocabulary: 598 of 1000 words contain å, ä or ö`<br>`Catalog write: 136.530 s, 1831.098 images/s`<br>`Writer::start (migration 2 to 3) and close(): 25.798 s`<br>`Schema version after the migration: 3`<br>`image_values rows: 3186575`<br>`Schema 3 migration: the window is held 25.798 s at the first start after the update (no limit set; for the owner to judge)`<br>**check.ps1 (exit 0)**<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 8d50bf5a18d31ee105ec92d194fc2e5ccf958b09`<br>`Tested state: files 6631975d3ac0338655ad38fc1128581c675d302241a86346f29b4f1af1f89853`<br>`Tested state at end:`<br>`Tested state: HEAD 8d50bf5a18d31ee105ec92d194fc2e5ccf958b09`<br>`Tested state: files 6631975d3ac0338655ad38fc1128581c675d302241a86346f29b4f1af1f89853`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-08 | Done | Reviewed: the diff follows the task; the three list statements give `read_into`'s order (keywords by `text COLLATE BINARY`, texts by position, the language fields in `LanguageField::ALL`'s order), rows of no image skipped as before. Added beyond the text, accepted: a read-only `checked_probe` held while `cache_size` is set, since that pragma reads the schema and must not roll back a hot journal on the writer. The reviewer's `check.ps1`: all OK, the same `files` state as above, no code warnings. No extra code review (one crate, four files). The owner accepted 25.8 s (from 59.4 s), recorded in ADR 0030 §5.5. The peak working set during the migration is not printed by the measurement; T486 runs it while the window works. No `CHANGELOG.md` line: schema 3 is not released. No leftovers |
