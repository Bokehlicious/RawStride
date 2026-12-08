# T479. Catalog search: time and memory with 250,000 hits, and schema 3's migration time (ADR 0030 K5k) — Open

- **Why:** ADR 0030 K-Q59 (decided by the owner 2026-12-07, §5.5): K5 keeps every hit's path and
  values in memory (the tab model) instead of §3.2's page-by-page fetch. Measured on about 250,000
  made-up images, all of them hits: if the query and building the tab take over 1 s, or the
  memory over 300 MB, the owner chooses between a cap and fetching page by page. Schema 3 (T472)
  fills its new table in Rust when an existing catalog is opened; the owner's catalog holds about
  180,000 images, so that first start is measured too. Last of eleven tasks: T471 → … → T478 →
  **T479**.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:**
  - `crates/rawstride-catalog/tests/measure.rs` (a second test; T454's generator moved into a
    helper both tests call, its draws unchanged);
  - `crates/rawstride/tests/catalog_tab_measure.rs` (new);
  - `tools/check.ps1` (the two test names only);
  - `docs/test-inventory.md`.
- **Model:** Opus — a measurement, read by the owner to make a choice.
- **What:**
  1. **The made-up images:** T454's points 2–4 (`docs/tasks/done/T454-catalog-measurement.md`),
     the same seed, vocabulary and 250,000 records, with the two fields T472 added:
     `xmp_capture_time` `None`, and `orientation` `Some(6)` when `below(50) == 0` drawn from a
     **second** generator of its own (the same formula, seed `0x5253_5444`), else `None`. T454's
     generator then makes exactly the draws it made before, so its data and numbers stay the same.
     In `measure.rs` the
     generator becomes a helper both tests call; in the shell's test it is copied (an integration
     test of another crate cannot share it), with a comment naming `measure.rs` as the original.
  2. **The migration** (`measure.rs`, test `catalog_schema_3_migration_with_250000_images`,
     `#[ignore]` "a time measurement, run by hand with --release"): the catalog of point 1 in
     `<CARGO_TARGET_TMPDIR>/catalog-migration-measure/` (removed and made again at the start, as
     T454's), written and closed; then, with a plain `rusqlite::Connection`, made into a schema-2
     catalog: `DROP TABLE image_values; ALTER TABLE images DROP COLUMN orientation; ALTER TABLE
     images DROP COLUMN xmp_capture_time; PRAGMA user_version = 2;` (if SQLite refuses a `DROP
     COLUMN`, stop and ask); the connection dropped. Then the time of `Writer::start` (which
     migrates 2 → 3 and fills `image_values`) and `close()`, printed, and the number of
     `image_values` rows afterwards, asserted above 250,000.
  3. **The query and the tab** (`catalog_tab_measure.rs`, test
     `catalog_tab_with_250000_hits`, `#[ignore]` as above; the catalog of point 1 in
     `<CARGO_TARGET_TMPDIR>/catalog-tab-measure/`): every image on one of two volumes, both given
     as connected with letters `X` and `Y` (no disk is touched: the paths are only built). With a
     `Reader`, a filter that every image meets (`Row::new(Field::CaptureDate,
     Condition::AtLeast(0.0))`: seconds since 1970-01-01; every made-up image has a capture time
     from 2005 on), the star and label filter All and All, and `SortBy::Capture` descending: one
     run not counted, then 5 runs, each timed in three parts: `Reader::query`; `catalog_files`
     (T475); `Tabs::open_catalog` (T475) on a new `Tabs` with that filter, the sort, the
     `CatalogFiles` and the counts (it builds the tab's `CatalogSearch`, its `known` values and
     its folder labels itself, so they are timed here). Printed per run
     and as the median (`sorted[2]`) and the longest: each part and their sum, and the hits
     (asserted 250,000, with `not_connected` and `missing` asserted 0). After point 4's second
     memory value, with the same `Reader`: `Reader::value_counts` (T478) for `Field::Keywords`
     and for `Field::Camera`, one run not counted, then 5 runs each, printed per run and as the
     median and the longest, with the number of entries (each asserted above 0). The value lists
     of "Filter…" in a catalog tab wait for this, and a catalog search waits behind it on the
     same thread (T478's review: about 31 s for Keywords on 250,000 synthetic images in a quick
     test outside RawStride, nearly all in SQLite's temporary B-trees on disk, 3–4 s with
     `temp_store = MEMORY`).
  4. **The memory** (same test, Windows only; elsewhere a line `memory: not measured on this
     platform`): the process's working set (`K32GetProcessMemoryInfo` from `kernel32`, its
     `WorkingSetSize`, with `GetCurrentProcess` and a hand-written `PROCESS_MEMORY_COUNTERS`
     whose `cb` is set to its size; declared by hand in the test as
     `rawstride-catalog/src/lib.rs` declares `GetFileInformationByHandleEx`, since `windows-sys`'s
     features lack them; each call with a `SAFETY` comment). The baseline is taken after the
     `Reader` is open and the uncounted run's results are dropped (so the reader's page cache is
     not counted); the second value with the last run's `Hits` dropped and its `Tabs` still held.
     The difference printed in bytes and MB.
  5. **The limits** (`docs/tasks/reviewing.md` §6, "Limits and interface tests"), printed last, each ending `over the
     limit` or `within the limit`: the median sum of point 3 compared with `> 1.000` s; the memory
     difference of point 4 with `> 300 * 1024 * 1024` bytes; and, for the owner's information
     only, the migration time of point 2, printed as how long the window is held at the first
     start after the update (the migration runs in `turn_on` on the window thread; no limit was
     set; the owner judges it), and the median times of point 3's value counts (no limit was
     set; the owner judges them). No tolerance.
     No time or size is asserted.
  6. **`tools/check.ps1`:** add both test names to `$skippedIgnoredTests`, after
     `'catalog_size_and_search_time_with_250000_images'`. Nothing else in the file.
  7. **Run both** once by hand, as `docs/TESTING.md` §5 says, and paste the printed lines into the
     log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_schema_3_migration_with_250000_images` and the same for `catalog_tab_with_250000_hits`.
     The log row also gives what `docs/TESTING.md` §4.6 asks of a measurement (the CPU, the RAM,
     the Windows version, the disk `target` lies on, the build, the data, the method, that
     nothing else heavy ran, and that the file was in the disk cache).
- **Tests to add:** the two of points 2 and 3. Record them in `docs/test-inventory.md` as ignored
  time measurements, the file changed by a script the agent writes in its own scratch folder,
  outside the repository (`CLAUDE.md` §3–§4).
- **Not in this task:** any change of the catalog, the query or the tab; if a number is over its
  limit, report it and change nothing (the owner chooses, K-Q59).
- **Rules:** `AGENTS.md` §3 and §5 (build only in `target`; no `CARGO_TARGET_DIR`). In
  `tools/check.ps1` only the line of point 6. No new dependency and no change of any `Cargo.toml`
  (the shell's test writes the catalog through `rawstride_catalog::Writer`, never through
  `rusqlite`). `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the measurements of point 7 are in the log, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T478 (it measures T474's query and T475's tab; it can run right after T475 if the owner wants the numbers before the window work) |
| 2026-12-07 | Blocked | Cold read: drawing the orientation last would still shift every later image's draws, so it comes from a second generator with its own seed; the all-hits filter, the `CatalogSearch` built and timed, and the memory baseline (after the reader is open and the uncounted run dropped) named; `GetCurrentProcess` and `PROCESS_MEMORY_COUNTERS` declared by hand; the counts asserted 0. `DROP COLUMN` of a column with its own CHECK is allowed by SQLite; no `Cargo.toml` change needed |
| 2026-12-08 | Open | T478 done. Added by the reviewer at T478's Done: point 3 also times `Reader::value_counts` for Keywords and Camera, and point 5 prints their medians for the owner (no limit), after T478's review measured about 31 s for Keywords on 250,000 synthetic images, mostly in SQLite's temporary B-trees on disk |
