# T497. Catalog: a query's scope, the newest 10,000, and the library's summary — Done

- **Why:** ADR 0030 K6c (K-Q78–K-Q83, K-Q93–K-Q96, §5.7). The library's Catalog section opens
  catalog tabs of one folder, the latest import, the Missing images and the images that could not
  be read, and shows the catalog's folders, years and months and two counts, read from the
  catalog so they are there when a disk is not connected. The cap of 10,000 keeps the newest hits
  in every catalog tab (K-Q94). T496 added the tables; T499 and T500 use this in the shell.
- **Crates:** `rawstride-catalog` (and one line in `rawstride`). **Files:**
  `crates/rawstride-catalog/src/query.rs`, `crates/rawstride-catalog/src/reader.rs`,
  `crates/rawstride-catalog/src/record.rs`, `crates/rawstride-catalog/src/lib.rs` (exports only),
  `crates/rawstride-catalog/src/query_tests.rs`, `crates/rawstride-catalog/tests/measure.rs`,
  `crates/rawstride/src/catalog_query.rs` and `crates/rawstride/tests/catalog_tab_measure.rs`
  (the new field only, where they build a `Query`), `docs/test-inventory.md`.
- **Model:** Opus — the query's SQL and its counts must agree with the filter's evaluation in Rust
  (K-Q63's common test cases), and the cap changes K5's behaviour (ADR 0030 §5.7: Opus
  throughout).
- **What:**
  1. **A scope (`query.rs`).** Add `pub enum Scope<'a> { Search, Folder { volume_key: &'a str,
     folder: &'a str }, LastImport, Undated, Missing, Unreadable }` (deriving `Debug`, `Clone`,
     `Copy`, `PartialEq`, `Eq`, since existing tests reuse a `Query` with `..query`) and a field
     `scope: Scope<'a>` in `Query`. The filter and the star and label filter apply on top in every scope, so a search in
     such a tab narrows it.
     - `Search`: as today.
     - `Folder`: the images whose folder is exactly `folder` (the stored spelling, as
       `Hit::folder`) on that volume; subfolders are not included, as in a folder tab.
     - `LastImport`: the images in `last_import` (T496).
     - `Undated` (K-Q95): the images that are readable (`unreadable` 0) and have no capture time
       (`capture_time IS NULL`). The filter has no "has no value" for Capture Date (only at
       least, at most and between, `rawstride-core/src/filter.rs:131`), so No Capture Date is a
       scope, not a filter row; ADR 0022's filter is not changed (K-Q95, as changed by the owner
       2026-12-10).
     - `Missing`: the images whose `missing` is 1. Here the hits are the Missing images on a
       connected volume; `Hits::missing` is 0, and `Hits::not_connected` counts the Missing images
       on a volume not connected. The count and hit SQL in `read_hits` hard-code `i.missing = 0`
       and `connected AND missing` (near `query.rs:317–337`); they are reworked for this scope.
     - `Unreadable`: the images whose `unreadable` is 1 and `missing` is 0, so `Hits::missing` is
       always 0 there. Every filter row but File Name already requires `i.unreadable = 0`
       (`query.rs:531–535`, `:571`), as the evaluation in Rust does, so such a row empties this
       scope; a search text in the search box works on the file name.

     In every scope but `Missing`, Missing images stay out of the hits and are counted in
     `Hits::missing`, and images on a volume not connected stay out and are counted in
     `Hits::not_connected`, as today (K-Q57, K-Q93). `total` keeps its meaning: the hits before the
     cap.
  2. **The cap keeps the newest (`query.rs`, K-Q94).** When `Query::limit` cuts the hits, the hits
     kept are the first `limit` in the order `order_by(SortBy::Capture, true)` gives (newest
     first, images without a capture time last, its own ties); the kept hits are then ordered by
     `query.sort` and `query.descending` as today. Without a limit, or when the limit does not cut,
     the answer is as today. The values read by id (`VALUES_BY_ID`) are read only for the kept
     hits, as today. Two existing tests assert the old cap and change to K-Q94's rule, nothing
     else in them: the limit 11 of 12 by name (near `query_tests.rs:444–457`) and
     `limited == all[..limit]` for every `SortBy` (near `query_tests.rs:815–845`, which keeps it
     for `Capture` descending and checks the newest set for the others). These are the only
     existing tests this task may change (`docs/tasks/README.md` rule 5).
  3. **The library's summary (`reader.rs`, `record.rs`).** Add
     `pub fn library(&self) -> Result<LibrarySummary, CatalogError>`, read in one snapshot (one
     read transaction), with
     `pub struct LibrarySummary { pub folders: Vec<(String, String)>, pub months: Vec<(i32, u8)>,
     pub undated: bool, pub missing: u64, pub unreadable: u64 }`:
     - `folders`: `(volume_key, path)` of every folder that holds at least one image row and lies
       under a catalog folder (`path_under_root`), in `volume_key` then path byte order;
     - `months`: each year and month (1–12) with at least one image that is not Missing and not
       unreadable, newest first. The capture time is wall-clock seconds without a time zone
       (`schema.rs`), so a month runs from its first second to the last second before the next
       month's first, with no time zone applied;
     - `undated`: whether at least one image that is not Missing falls in the `Undated` scope, by
       the same SQL condition, so the No Capture Date row (K-Q95) exists exactly when its tab has
       hits on some disk;
     - `missing`: the Missing images; `unreadable`: the images unreadable and not Missing, so each
       count agrees with its scope's hits on connected disks plus `not_connected`.
  4. **Export** `Scope` and `LibrarySummary` through `lib.rs`.
  5. **The shell (`crates/rawstride/src/catalog_query.rs`, `tests/catalog_tab_measure.rs:456`).**
     Each passes `scope: Scope::Search`. Nothing else in the shell changes in this task.
- **Tests to add:**
  - `query_tests.rs`, with K-Q63's common test cases where they fit:
    - each scope on a small catalog with two volumes (one connected), Missing, unreadable and
      imported images: the hits, `total`, `missing` and `not_connected`;
    - a scope with a search text: only the scope's images that match;
    - `Folder` does not include a subfolder's images, and matches the folder's stored spelling;
    - the cap: with `limit` 3 of 5 hits sorted by name, the three newest by capture time come back,
      in name order; an image without a capture time is kept only when fewer dated hits than the
      limit exist; `total` is 5;
    - with no limit, the answer is the same as before this task (an existing test kept as is
      shows it, or one is added);
    - with every volume connected: for each month in `library().months`, a query whose filter is
      Capture Date between the month's first and last second has at least one hit, and none for a
      month not listed; with images at the last second of a month, the first of the next, and
      before 1970;
    - `undated` agrees with the `Undated` scope's hits plus `not_connected`, with an unreadable
      image and a Missing image without a capture time present (neither counts);
    - `missing` and `unreadable` agree with the `Missing` and `Unreadable` scopes' hits plus
      `not_connected`.
  - `tests.rs` or `query_tests.rs`: `library()` on an empty catalog gives empty lists, `false` and
    zeros.
  - `tests/measure.rs`: an ignored time measurement (run by hand with `--release`, as the others)
    of `library()`, of an All Photos query (scope `Search`, no condition, limit 10,000), and of
    a query in each of the `Folder`, `Missing` and `Unreadable` scopes (with some made-up images
    marked Missing and unreadable) on the 250,000 made-up images, printed with K-Q59's limit of 1 s as `limit_status` does.
- **Not in this task:** the tabs that use the scopes (T499); the section (T500); the month tabs'
  filter rows, which the shell builds (T499).
- **Known limits, written in `known-limits.md` by the reviewer at Done:** "Sort by Rating past
  10,000 hits" is brought up to date (the cap now keeps the newest).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q78–K-Q83, K-Q93–K-Q96; waits for T496, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: the filter has no "has no value" for Capture Date, so No Capture Date became `Scope::Undated` (readable, no capture time), approved by the owner the same day and written into K-Q95; `Scope` derives `Copy`; the cap's order named as `order_by(SortBy::Capture, true)`; the two existing tests of the old cap named and allowed to change; `read_hits`' hard-coded Missing SQL and the Unreadable scope's filter rows named; the month test connects every volume; `tests/catalog_tab_measure.rs` added (it builds a `Query`) |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T496 |
| 2026-12-10 | Open | T496 is Done |
| 2026-12-10 | Ready for review | Added catalog scopes, newest-first cap membership, and the library summary. All seven `check.ps1` steps OK. Release measurement on 250,000 synthetic images, Windows 10.0.26300.0, Core i7-9700K, five warm-cache samples, median / longest in seconds: Library 0.178 / 0.181, All Photos 1.066 / 1.090 (over 1 s), Folder 0.002 / 0.002, Missing 0.200 / 0.200, Unreadable 0.177 / 0.179.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 7ec525ad3a5f318676259787dffd2a43d1177610`<br>`Tested state: files 5b75310b6d865e39202bc38265d5423845159c11f02c5dc4ead4a1bec7ff90fe`<br>`Tested state at end:`<br>`Tested state: HEAD 7ec525ad3a5f318676259787dffd2a43d1177610`<br>`Tested state: files 5b75310b6d865e39202bc38265d5423845159c11f02c5dc4ead4a1bec7ff90fe`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Done | Review: the diff matches every point and test of the task; only the named files changed. The two existing cap tests changed only as point 2 allows (in the first, its descending limit-5 case too, which asserted the old cap); the other existing tests only gained `scope: Scope::Search`. Not named but kept: `order_by` for Capture descending is `capture_time DESC` (the same order, NULLs last, so the index serves it); the measurement extends the existing ignored size test instead of a new one. Independent code review (two crates; a fresh agent, the owner's yes): no bugs; (1) `not_connected` counts Missing images, so `Undated`'s can be 1 while `library().undated` is false: the code follows point 3, the test text's wording was loose, `known-limits.md` "For developers"; (2) All Photos measured only Capture descending: added to "Very large searches are slow"; (3) the cap ranks an unreadable image by a stored capture time the index never writes: "For developers"; (4) two lossless `as` casts: accepted. The reviewer's `.\tools\check.ps1`: all OK, 3902 passed, 138 ignored, 0 failed, `PW_TESTDATA: set`, tested state the same as the agent's; no clippy warnings. The agent left `docs/test-inventory.md`'s total at 3897: set to 3902 with T497 named. All Photos 1.066 s falls under the accepted "Very large searches are slow". `known-limits.md`: "Sort by Rating past 10,000 hits" brought up to date as "The next hits past 10,000 come only with F5". `CHANGELOG.md`: the cap line says the newest 10,000. T498 set Open. |
