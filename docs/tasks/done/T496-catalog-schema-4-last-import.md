# T496. Catalog: schema 4 with Last Import, and removing Missing images — Done

- **Why:** ADR 0030 K6c (K-Q82, K-Q71, K-Q83, K-Q96, §5.6–§5.7). Last Import must last over a
  restart, so the catalog keeps the latest import's files (a schema change), and the Missing tab's
  Remove from Catalog… needs a change that removes an image only while it is still Missing. This
  task is the catalog crate's part; T497 reads it, T498 fills Last Import, T501 removes.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/schema.rs`,
  `crates/rawstride-catalog/src/record.rs`, `crates/rawstride-catalog/src/writer.rs`,
  `crates/rawstride-catalog/src/lib.rs` (only if an export is needed), `crates/rawstride-catalog/src/tests.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — a schema migration of the user's catalog and new writer changes (ADR 0030
  §5.7: Opus throughout).
- **What:**
  1. **Schema 4 (`schema.rs`).** `SCHEMA_VERSION` becomes 4, with a fourth entry in `MIGRATIONS`:
     - a table `last_import (image_id INTEGER PRIMARY KEY REFERENCES images(id) ON DELETE
       CASCADE)`, so a removed image (or a rename or move, which is a remove and a new row) leaves
       it by itself;
     - a one-row table `last_import_number (id INTEGER PRIMARY KEY CHECK (id = 1), number INTEGER
       NOT NULL)` holding the number of the latest import (T498), empty until the first one.

     No existing row changes, so the migration is fast on a large catalog; nothing is filled in
     `migrate_with`'s `after` step for version 4. An older RawStride refuses the new catalog as it
     refuses schema 3 today (`known-limits.md`, "An older RawStride refuses the catalog").
  2. **Three changes (`record.rs`, `writer.rs`).** Add to `Change`:
     - `BeginImport { number: i64 }`: empties `last_import` and stores `number` as the latest
       import's, always replacing the stored one (also a lower or equal number);
     - `AddToLastImport { number: i64, volume_key: String, folder: String, file_name: String }`:
       when `number` is the stored latest number and the image row exists, inserts its id
       (`INSERT OR IGNORE`); otherwise changes nothing, also before any `BeginImport`. So a file
       of an earlier import, read after a later import began, does not join the later one;
     - `RemoveMissing { volume_key: String, folder: String, file_name: String }`: removes the image
       row only while its `missing` is 1; an image whose mark was cleared in the meantime (its file
       came back) stays. Removing goes through the same code as `Change::Remove`, so the image's
       values, languages, search row and `last_import` row go with it.

     Each is applied inside the batch's one transaction, in the batch's order, like the existing
     changes. `WriteReport::removed` counts the rows `RemoveMissing` removed;
     `WriteReport` gets no new field. `AddToLastImport` and `RemoveMissing` check `volume_key` with
     `validate_volume_key`, as `SetMissing` does (`writer.rs:196`). The numbers are `i64`, since
     the workspace's `rusqlite` binds no `u64` (its `fallible_uint` feature is off and
     `[dependencies]` do not change).
  3. **Exports (`lib.rs`).** No change expected: `Change` is already exported.
  4. **Existing tests that name schema 3 (`tests.rs`).** The assertions of `user_version == 3`
     (near `tests.rs:615`, `:820`, `:1013`, `:1363`, `:1369`) are changed to `SCHEMA_VERSION`, and
     the two test names that say "three" may say "the latest"; nothing else in those tests
     changes. This is the only change to existing tests this task allows (`docs/tasks/README.md`
     rule 5). A helper that makes a schema 3 catalog (`MIGRATIONS[0..3]` with the version-3 fill,
     as `create_schema_two` does for 2) may be added.
- **Tests to add (`tests.rs`, with the module's fixtures):**
  - a schema 3 catalog with images opens as schema 4, keeps every image, and has an empty
    `last_import`;
  - `BeginImport { 1 }`, then `AddToLastImport { 1, .. }` for two stored images: both ids in
    `last_import`; `BeginImport { 2 }` empties it;
  - `AddToLastImport` with an older number, one for an image not in the catalog, and one before
    any `BeginImport`: no row; `BeginImport { 1 }` after `BeginImport { 5 }` stores 1;
  - `AddToLastImport` or `RemoveMissing` with an empty volume key: `InvalidRecord`, as
    `SetMissing`;
  - `AddToLastImport` in the same batch after the image's `Upsert`: the row is there;
  - removing an image (`Change::Remove`) removes its `last_import` row;
  - `RemoveMissing` on a Missing image removes it and its values and search row, and counts in
    `WriteReport::removed`; on an image whose `missing` is 0 it changes nothing and counts 0;
  - a batch with `RemoveMissing` that fails on a later change leaves every image in place (one
    transaction).
- **Not in this task:** reading Last Import or the library's counts (T497); which files an import
  adds (T498); the Missing tab's command (T501); the thumbnails' table (K6b).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q82, K-Q71, K-Q83, K-Q96; waits for the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: the existing tests' five `user_version == 3` assertions may change to `SCHEMA_VERSION` (point 4) and a schema 3 helper may be added; the numbers are `i64` (the workspace's `rusqlite` binds no `u64`); "recovery and error paths" replaced by `validate_volume_key` as `SetMissing`; `BeginImport` always replaces the stored number; `AddToLastImport` before any `BeginImport` adds nothing; `last_import_number` held to one row by a `CHECK`; `lib.rs` needs no change; tests added for these |
| 2026-12-10 | Blocked | Chain review (T496–T502): no task uses what only a later task makes; names and counts agree (`not_connected` already counts Missing images on a disk not connected). Changed: T499 — a click on an open tab's row runs its query again (no stale Last Import or Missing), a `Folder` tab on a disk not connected says so even with no images of its own, the month's name made once (`month_name_text`, used by T500), Last Import partial while the index reads, a move in Last Import noted with Undo Move; T500 — the action for each `RootState` named (`NotFound` opens the folder, giving today's error), `poll` reports each finished batch with its number and result, also those drained by `turn_off`, `SeeVolume` batches ask for no summary, the summary waits behind value counts, a slow disk noted for `latency.ps1`; T497 — the `Folder`, `Missing` and `Unreadable` scopes measured too; T498 — a later write error or the catalog turned off during an import drops the kept number; T501 — the images taken when the question opens, the reload by the Missing tab's id, the command greyed while its batch waits, the batch's own failure, a result for 0, "This cannot be undone." in the question, "marked" defined as the grid's selection, "Missing (n)" not reaching 0 while a disk is away, Ctrl+Z noted; T502 — a failed undo of a move not marked |
| 2026-12-10 | Open | The owner approved the text and the edge cases of T496–T502 |
| 2026-12-10 | Ready for review | Added schema 4, the three catalog changes, and eight tests. The owner approved changing the existing rollback test's expected migration target from `3` to `SCHEMA_VERSION`. All checks passed with 3897 passed, 138 ignored and 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state at start:` and `Tested state at end:` both reported `Tested state: HEAD 936c01b6adb7c09d9e1404ec0a42e927bdef3f88` and `Tested state: files 1b4006d6ccc5ee15299ce77d5f0143f23e2744f920286c51b23a1e81fc144ed0`. `Tested state: unchanged during the run`. |
| 2026-12-10 | Done | Review: the diff matches every point and test of the task; only the named files changed (`lib.rs` not needed). One change outside point 4: `failed_schema_three_fill_rolls_back` expects `to: SCHEMA_VERSION` instead of `3`, needed because it runs every migration (the cold read missed it); its purpose is unchanged, and the owner confirmed the approval in the review. No extra code review (one crate, five files, not the safe write). The reviewer's `.\tools\check.ps1`: all OK, 3897 passed, 138 ignored, 0 failed, `PW_TESTDATA: set`, tested state the same as the agent's; no clippy warnings. Leftovers: none. `CHANGELOG.md`: the schema line says 4. T497 set Open. |
