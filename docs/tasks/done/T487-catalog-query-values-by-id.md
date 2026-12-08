# T487. Catalog search: a limited query reads its hits' values by id, not by sorting again (ADR 0030 K-Q59) — Done

- **Why:** ADR 0030 §5.5, decided by the owner 2026-12-08 after T483's measurement: with the cap
  of 10,000 hits a catalog tab over 250,000 images took 1.63 s (median sum; the query 1.61 s of
  it), still over the 1 s limit, so the query is made faster. With a limit, T482's `read_hits`
  runs two statements that each compute every hit's `normalized_name` and order all hits
  (`ORDER BY … LIMIT ?`): one for the hits' rows and one, through the common table
  `limited_hits`, for their values. This task reads the values of the listed hits by their ids
  instead, so the hits are ordered once.
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/query.rs` (`read_hits` only);
  - `crates/rawstride-catalog/src/query_tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the catalog's SQL, and a measurement read by the owner.
- **What:**
  1. **`read_hits` with `Some(n)`:** the hits' rows are read by the same statement as today
     (T482's `named_hits … ORDER BY {order} LIMIT ?`, unchanged). Their text values are then read
     by one statement, a constant `VALUES_BY_ID` in `query.rs` (visible to the crate's tests),
     `SELECT field, text FROM image_values WHERE image_id = ? AND field <> 'file_name'
     ORDER BY field, position`, prepared once and run for each listed hit whose `unreadable` is 0.
     The first loop collects each hit's `id` and `unreadable` (already read there); the runs
     follow it (the merging borrows `hits`), in the list's order, and feed the same merging as
     today (`set_texts` per field, the texts in `position` order). T482's `values_cte`,
     `values_source` and `limited_hits` go. Hits whose `unreadable` is 1 get no text values, as
     today.
  2. **With `None`** both statements keep exactly today's SQL text and the values are read as
     today (one statement over `hits`); nothing in that path changes.
  3. **The query plan:** a test (below) runs `EXPLAIN QUERY PLAN` on `VALUES_BY_ID` and asserts
     that `image_values` is searched by its primary key (`image_id`, `field`, `position`;
     the table is `WITHOUT ROWID`) and that no line holds `USE TEMP B-TREE`; give the plan's lines
     in the log. No other tool is used (no `sqlite3` program is installed, `AGENTS.md` §3).
  4. **Run the measurement** once by hand (`docs/TESTING.md` §5) and paste the printed lines into
     the log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_tab_with_250000_hits`, with what `docs/TESTING.md` §4.6 asks: the processor, memory,
     disk, Windows version, Rust version and build profile, the catalog, the runs and what is
     reported (median and longest). `catalog_tab_measure.rs` does not change. If the median sum is
     still over 1 s, change nothing more: set the task Ready for review with the numbers (the
     owner chooses).
- **Tests to add** (`query_tests.rs`; T482's four tests and the other existing tests stay
  unchanged and must pass):
  - over `common_images()` (12 hits on `VOLUME`; an unreadable image without values, one with
    values written directly, `unknown.raw`, and `ÅSA.RAW` with other languages, keywords, a turn
    and an XMP capture time): the query by Name with `Some(12)` (every hit), ascending with
    `Some(11)` (lists `unknown.raw`, leaves out `ÅSA.RAW`) and descending with `Some(5)` (lists
    `åsa.raw`, `ÅSA.RAW` (equal names, ordered by folder), `wave.raw`, `unreadable.raw` and
    `unknown.raw`, in that order) gives each listed hit the
    same `values`, stars, label, turn and XMP capture time as the record read back with
    `Reader::image`, as `query_values_match_the_read_record_and_keep_written_text` checks without
    a limit, and lists the hits the comments name;
  - the plan of point 3.
- **Not in this task:** the count statement and the hits statement themselves; a new index or any
  change of the schema; `Reader::value_counts` (T484); the shell (T483).
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the plan of point 3 and the measurement of
  point 4 are in the log, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added after T483's measurement (the owner's choice: a new task before T484) |
| 2026-12-08 | Open | Cold read: nothing outside `read_hits` uses T482's common tables; the primary key is `WITHOUT ROWID` and serves `image_id = ?` with its order; the merging works per hit, but borrows `hits`, so the ids are collected first (added). Changed: the limits named (ascending 11 lists `unknown.raw`; descending 5 lists `ÅSA.RAW`, the only record with other languages, a turn and XMP time); the plan checked by a test on a constant, as no `sqlite3` program is installed; §4.6's items listed; Ready for review with the numbers if still over 1 s. Set Open in T483's Done commit |
| 2026-12-08 | Ready for review | Limited queries prepare `VALUES_BY_ID` once and read values for each listed readable hit in order. Added tests for Name limits 12, 11 and 5 and for the plan.<br><br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD dad7fb955cec75a83adf0b0e1662427f741112d6`<br>`Tested state: files 91eca979369c0f557ccb10efa90d658f975ce8fac9a41a7645f6915d633c54ba`<br>`Tested state at end:`<br>`Tested state: HEAD dad7fb955cec75a83adf0b0e1662427f741112d6`<br>`Tested state: files 91eca979369c0f557ccb10efa90d658f975ce8fac9a41a7645f6915d633c54ba`<br>`Tested state: unchanged during the run`<br><br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br><br>SQLite plan<br>`SEARCH image_values USING PRIMARY KEY (image_id=?)`<br><br>Measurement with `cargo test --workspace --release -- --ignored --nocapture catalog_tab_with_250000_hits`. Intel Core i7-9700K at 3.60 GHz, 32 GiB RAM, Kingston SNV3S1000G NVMe SSD, Windows 11 Home 10.0.26300 (build 26300), Rust 1.99.1 (58cf8f9c3 2026-10-13), x86_64-pc-windows-msvc, release profile (thin LTO, one codegen unit, line-table debuginfo). The deterministic SQLite catalog contains 250,000 synthetic images on two connected volumes. All match the capture-date filter. The query sorts by capture time descending and lists up to 10,000 hits. One warm-up and five timed runs for the tab and for each value list. The tab sum covers query, file-list construction and opening the tab. Median and longest times are reported. The median tab sum remains above 1 s.<br><br>`Vocabulary: 598 of 1000 words contain å, ä or ö`<br>`Catalog write: 119.203 s, 2097.258 images/s`<br>`Run 1: query 1.088 s, catalog_files 0.011 s, open_catalog 0.012 s, sum 1.110 s, 10000 hits listed, 250000 total`<br>`Run 2: query 1.106 s, catalog_files 0.011 s, open_catalog 0.012 s, sum 1.129 s, 10000 hits listed, 250000 total`<br>`Run 3: query 1.121 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.144 s, 10000 hits listed, 250000 total`<br>`Run 4: query 1.102 s, catalog_files 0.012 s, open_catalog 0.011 s, sum 1.125 s, 10000 hits listed, 250000 total`<br>`Run 5: query 1.103 s, catalog_files 0.012 s, open_catalog 0.011 s, sum 1.126 s, 10000 hits listed, 250000 total`<br>`Median: query 1.103 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.126 s`<br>`Longest: query 1.121 s, catalog_files 0.012 s, open_catalog 0.012 s, sum 1.144 s`<br>`Working set before the runs: 48721920 bytes`<br>`Working set with the last tab held: 75153408 bytes`<br>`Memory of the tab: 26431488 bytes, 25.2 MB`<br>`Peak working set (for information; it includes the catalog write and the runs): 80584704 bytes, 30.4 MB above the baseline`<br>`Value counts Keywords, run 1: 33.347 s, 1000 entries`<br>`Value counts Keywords, run 2: 33.326 s, 1000 entries`<br>`Value counts Keywords, run 3: 33.430 s, 1000 entries`<br>`Value counts Keywords, run 4: 33.720 s, 1000 entries`<br>`Value counts Keywords, run 5: 34.148 s, 1000 entries`<br>`Value counts Keywords: 1000 entries, median 33.430 s, longest 34.148 s`<br>`Value counts Camera, run 1: 1.549 s, 6 entries`<br>`Value counts Camera, run 2: 1.649 s, 6 entries`<br>`Value counts Camera, run 3: 1.546 s, 6 entries`<br>`Value counts Camera, run 4: 1.526 s, 6 entries`<br>`Value counts Camera, run 5: 1.616 s, 6 entries`<br>`Value counts Camera: 6 entries, median 1.549 s, longest 1.649 s`<br>`Catalog tab median sum limit (1.000 s): over the limit`<br>`Catalog tab memory limit (314572800 bytes): within the limit`<br>`Value counts Keywords median: 33.430 s (no limit set; for the owner to judge)`<br>`Value counts Camera median: 1.549 s (no limit set; for the owner to judge)`<br>`test catalog_tab_with_250000_hits ... ok`<br>`test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 337.10s` |
| 2026-12-08 | Ready for review | Review: only the listed files; with `None` both statements' SQL text is the same as before, character for character; with `Some(n)` the hits statement is T482's and `VALUES_BY_ID` is prepared once and run per readable hit in list order. The branch is chosen on `query.limit` rather than the converted `limit`, which differs only for a limit beyond `i64` and still gives the right values. `.\tools\check.ps1` run by the reviewer: all five OK, no hidden warnings, the same `files` state as the agent's run and its measurement (not run again). Median sum 1.126 s, over 1 s: the owner chooses |
| 2026-12-08 | Done | Approved. The owner accepted 1.13 s and chose T484 next (ADR 0030 §5.5, 2026-12-08); the limit in `known-limits.md` (K5). No change-log line: the catalog search is not yet released. T484 opened |
