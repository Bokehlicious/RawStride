# T484. Catalog search: the value lists of "Filter…" within 1 s on 250,000 images (ADR 0030 K-Q60) — Done

- **Why:** ADR 0030 §5.5, decided by the owner 2026-12-08: a value list of "Filter…" over the
  catalog takes at most 1 s on 250,000 images. T479 measured 33 s for Keywords and 1.4 s for
  Camera, nearly all in SQLite's temporary B-trees on disk (`read_value_counts` groups twice and
  looks up a spelling per value), and a catalog search waits behind it on the same thread
  (`catalog_query.rs`). Counting in Rust while reading the rows in index order needs no temporary
  table.
- **Crates:** `rawstride-catalog`, `rawstride` (the measurement's printed limit only). **Files:**
  - `crates/rawstride-catalog/src/query.rs` (`read_value_counts`, and the doc comment of
    `Reader::value_counts`, which gets "and unreadable" beside Missing);
  - `crates/rawstride-catalog/src/query_tests.rs`;
  - `crates/rawstride/tests/catalog_tab_measure.rs` (the two value-count limit lines only);
  - `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, the catalog's SQL, and a measurement read by the owner.
- **What:**
  1. **`read_value_counts`** gives exactly what it gives today (the doc comment of
     `Reader::value_counts`: Missing and unreadable images left out; values that differ only in
     case are one entry, counted once per image; shown in the spelling most images have, ties by
     byte order; in the order of the normalised value, `COLLATE BINARY`), but counts in Rust: one
     statement reads `image_id`, `normalized` and `text` of the field's rows of images neither
     missing nor unreadable, ordered by `normalized` (then `image_id`) so that SQLite can read them
     in the order of the index `image_values_field (field, normalized)`, whose entries also hold
     `image_id` (BINARY collation, the same order as Rust's byte order of `String`), without a
     temporary sort. Check with `EXPLAIN QUERY PLAN` that no `USE TEMP B-TREE` appears and say so
     in the log; if the planner puts `images` first and sorts, make `image_values` the outer loop
     (`image_values AS iv CROSS JOIN images AS i`, or the image check as a correlated
     `NOT EXISTS`). Rust walks each run of one `normalized` value, counting its distinct images
     and, per spelling, its distinct images (rows of one run come in image order, so a last-image
     check or a small set does it), and picks the spelling. No new SQL function, no change of the
     schema.
  2. **The measurement** (`catalog_tab_measure.rs`): the two lines that print the medians of
     `Value counts Keywords` and `Value counts Camera` with "(no limit set; for the owner to
     judge)" compare each with `> 1.000` s and end `over the limit` or `within the limit`, as the
     other limit lines do (`docs/tasks/reviewing.md` §6 point 4: no tolerance). Nothing else in the
     file changes.
  3. **Run the measurement** once by hand (`docs/TESTING.md` §5) and paste the printed lines into
     the log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_tab_with_250000_hits`, with what `docs/TESTING.md` §4.6 asks of a measurement. If a
     median is over 1 s, try `PRAGMA temp_store = MEMORY` on the reader connection in the same
     task only if the query plan of point 1 still uses a temporary B-tree; otherwise report the
     numbers and change nothing more (the owner chooses).
- **Tests to add** (`query_tests.rs`; the existing
  `value_counts_cover_the_whole_catalog_and_merge_spellings_per_image` stays unchanged and must
  pass; the new ones may overlap it): a value written in two spellings on the same image and in a
  third spelling on another image (counted 2, shown in the spelling with more images; a tie of two
  spellings resolved by byte order); values whose list order follows the normalised value, not
  the shown spelling (for example `Zebra` and `älg`, and `b` and `A`: the list is ordered by
  `normalized_text` of each, as SQL's `ORDER BY normalized` gives it); an empty catalog; and a
  field with a value list (for example Keywords) on a catalog whose images have none of it (an
  empty list).
- **Not in this task:** keeping counts in the catalog as images are written; the shell's value
  lists, their cache and the query thread's order (`catalog_query.rs`); the hit limit (T482–T483).
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement of point 3 is in the log, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added; waits for T483 (both change `query.rs` and the measurement) |
| 2026-12-08 | Blocked | Cold read: the index's entries hold `image_id` and use BINARY order, as Rust's; `text` is a key lookup, not a sort. Added: a remedy if the planner puts `images` first (`CROSS JOIN` or `NOT EXISTS`); per-spelling counting by image order; the doc comment of `value_counts` names unreadable images; the order test given example values; the existing test already covers a value twice in one image and Missing and unreadable images, so those cases were dropped from the new tests; the empty-list test uses a value-list field (the others return before the SQL) |
| 2026-12-08 | Blocked | T483 done; now waits for T487 (the owner's choice: a faster query first; both change `query.rs`) |
| 2026-12-08 | Open | T487 done (only `read_hits` changed; `value_counts` as at the cold read); opened in its Done commit |
| 2026-12-08 | Ready for review | Ran `tools/check.ps1` with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. The start and end recorded the same state.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 6501ae4571d0e0bec16774c8b25e351207c9b44e`<br>`Tested state: files 82fa671eb763bd5d5ab238a22c1ae435f8b6953452dd2bcec6307d14711cce7a`<br>`Tested state: unchanged during the run`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`EXPLAIN QUERY PLAN` printed `SEARCH iv USING INDEX image_values_field (field=?)` and `SEARCH i USING INTEGER PRIMARY KEY (rowid=?)`, with no `USE TEMP B-TREE`. Both value-count medians exceeded 1.000 s.<br>Measurement passed with `cargo test --workspace --release -- --ignored --nocapture catalog_tab_with_250000_hits` on an Intel Core i7-9700K at 3.60 GHz with 32 GiB RAM, Windows 11 Home build 26300.9974, Rust 1.99.1, and the workspace release profile (thin LTO, one codegen unit). The test created a new local SQLite catalog of 250,000 deterministic synthetic images on two simulated connected volumes. With one reader, it timed five capture-date query and tab runs after one warm-up, then timed each `Reader::value_counts` call with `Instant` for five runs after one warm-up per field.<br>Vocabulary: 598 of 1000 words contain å, ä or ö<br>Catalog write: 122.014 s, 2048.940 images/s<br>Run 1: query 1.107 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.130 s, 10000 hits listed, 250000 total<br>Run 2: query 1.101 s, catalog_files 0.012 s, open_catalog 0.011 s, sum 1.123 s, 10000 hits listed, 250000 total<br>Run 3: query 1.131 s, catalog_files 0.012 s, open_catalog 0.012 s, sum 1.155 s, 10000 hits listed, 250000 total<br>Run 4: query 1.121 s, catalog_files 0.011 s, open_catalog 0.012 s, sum 1.144 s, 10000 hits listed, 250000 total<br>Run 5: query 1.106 s, catalog_files 0.012 s, open_catalog 0.012 s, sum 1.130 s, 10000 hits listed, 250000 total<br>Median: query 1.107 s, catalog_files 0.012 s, open_catalog 0.012 s, sum 1.130 s<br>Longest: query 1.131 s, catalog_files 0.012 s, open_catalog 0.012 s, sum 1.155 s<br>Working set before the runs: 49283072 bytes<br>Working set with the last tab held: 74334208 bytes<br>Memory of the tab: 25051136 bytes, 23.9 MB<br>Peak working set (for information; it includes the catalog write and the runs): 80510976 bytes, 29.8 MB above the baseline<br>Value counts Keywords, run 1: 14.143 s, 1000 entries<br>Value counts Keywords, run 2: 14.010 s, 1000 entries<br>Value counts Keywords, run 3: 14.069 s, 1000 entries<br>Value counts Keywords, run 4: 13.951 s, 1000 entries<br>Value counts Keywords, run 5: 13.994 s, 1000 entries<br>Value counts Keywords: 1000 entries, median 14.010 s, longest 14.143 s<br>Value counts Camera, run 1: 1.042 s, 6 entries<br>Value counts Camera, run 2: 1.047 s, 6 entries<br>Value counts Camera, run 3: 1.045 s, 6 entries<br>Value counts Camera, run 4: 1.048 s, 6 entries<br>Value counts Camera, run 5: 1.051 s, 6 entries<br>Value counts Camera: 6 entries, median 1.047 s, longest 1.051 s<br>Catalog tab median sum limit (1.000 s): over the limit<br>Catalog tab memory limit (314572800 bytes): within the limit<br>Value counts Keywords median: 14.010 s (limit 1.000 s): over the limit<br>Value counts Camera median: 1.047 s (limit 1.000 s): over the limit |
| 2026-12-08 | Done | Reviewed: the diff follows the task; the order of `image_values_field` (field, normalized, then the key's image_id) checked against `schema.rs`; the result is the same as the old SQL's. The reviewer's `check.ps1`: all OK, the same `files` state as above, no code warnings. **The goal is not met**: "Measurement passed" above means only that the ignored test ran; both medians are over 1 s (Keywords 14.010 s, Camera 1.047 s, down from 33 s and 1.4 s). The owner chose to keep T484 and try reading in image order next (ADR 0030 §5.5, 2026-12-08): T488, before T485. Code review (`/code-review`, the owner's yes): no bugs; the wrong type in the text conversion error and the plan test without statistics go to T488 (points 3 and its tests); the log wording is this row. No `CHANGELOG.md` line: the catalog search is not released, and its Added line covers it. |
