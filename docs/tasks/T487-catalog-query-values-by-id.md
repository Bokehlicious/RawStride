# T487. Catalog search: a limited query reads its hits' values by id, not by sorting again (ADR 0030 K-Q59) — Open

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
