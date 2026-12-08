# T483. Catalog search: at most 10,000 hits in a catalog tab, and the status line's count (ADR 0030 K-Q59) — Done

- **Why:** ADR 0030 K-Q59, decided by the owner 2026-12-08 (§5.5): T479 measured 6.2 s and about
  675 MB for a catalog tab with 250,000 hits, over both limits (1 s, 300 MB). A catalog search now
  lists at most the first 10,000 hits in the chosen sort order, and the status line says how many
  were found in all when there are more. T482 gives the catalog's query its limit and the total;
  this task uses them in the shell and measures again. Second of two: T482 → **T483**.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_query.rs`;
  - `crates/rawstride/src/catalog_tab.rs`;
  - `crates/rawstride/src/tabs.rs`;
  - `crates/rawstride/src/catalog_text.rs`;
  - `crates/rawstride/src/lib.rs` (the exports of the new text function and of
    `CATALOG_HIT_LIMIT` only);
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/tests/catalog_tab_measure.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the catalog's query worker and the window's answers (state across threads),
  and a measurement read by the owner.
- **What:**
  1. **The limit** (`catalog_query.rs`): a constant `CATALOG_HIT_LIMIT: usize = 10_000`, with a
     comment naming ADR 0030 K-Q59, exported from `lib.rs` beside the other `catalog_query`
     exports (the module is private). `QueryRequest` gets a field `limit: usize`; `run_query`
     passes `Some(request.limit)` as T482's `Query::limit`. The test helper that builds a
     `QueryRequest` in `catalog_query.rs` gives `CATALOG_HIT_LIMIT`.
  2. **The counts** (`catalog_tab.rs`, `catalog_query.rs`): `CatalogFiles` gets two fields,
     `listed: u64`, the number of paths the tab gets (`paths.len()`), and `found: u64`, T482's
     `Hits::total` less the hits `catalog_files` leaves out because their disk lost its letter
     after the query (those are counted in the "not shown" part instead). So `found > listed`
     exactly when the limit cut the list, and the two parts never count an image twice.
     `run_query` sets both, reading what it needs from `Hits` before `catalog_files` takes the
     hits. `CatalogSearch` gets the same two fields, set by
     `Tab::load_catalog_files` (`tabs.rs`) from the `CatalogFiles` it is given, where it already
     sets `not_connected` and `missing`. Nothing else in the tab changes: it keeps the listed
     paths as today. Both counts stay as the last answer gave them until the next answer: a
     refilter in the tab, a rating that takes an image out, a move or delete, a failed query, and a
     new search still running (its "Searching the catalog…" stands beside the old count) do not
     change them; under the Rating sort, ratings changed in the tab do not bring in the next hits
     past the limit until F5. Both are known limits the reviewer adds to `known-limits.md` at Done.
  3. **The text** (`catalog_text.rs`, `docs/tasks/README.md` rule 13): a function
     `catalog_search_capped_text(listed: u64, found: u64) -> String` giving
     `Showing {listed} of {found} images`, one template, the numbers written as the other
     catalog status texts write them (no thousands separator); exported from `lib.rs` beside
     `catalog_search_not_connected_text`.
  4. **The status line** (`main.rs`, `add_catalog_search_status`): when the active tab's
     `CatalogSearch` has `found > listed`, the text of point 3 is added right after the
     "Searching the catalog…" part and before the "not shown" parts. Not shown when
     `found <= listed`.
  5. **The window's limit** (`main.rs`): the window (`Loupe`) keeps the limit it sends as a field
     (for example `catalog_hit_limit`), set to `CATALOG_HIT_LIMIT` in its constructor, and every
     `QueryRequest` it builds (`send_catalog_queries`) takes it. Nothing in the interface changes it; the tests set it to a
     small number so they need only a few images.
  6. **The measurement** (`catalog_tab_measure.rs`, test `catalog_tab_with_250000_hits`): the
     query gets `limit: Some(10_000)` (T482 gave it `None`), with a comment naming K-Q59. `Run`
     and `run()` also carry T482's `total`; each run's line prints the hits and the total, the
     hits asserted 10,000 (where the test now asserts `IMAGE_COUNT` hits, and the comment that the
     tab holds every hit) and the total 250,000. The parts, the memory, the limits and the value
     counts are timed, compared and printed as T479 made them. Nothing else in the file changes.
  7. **Run the measurement** once by hand, as `docs/TESTING.md` §5 says, and paste the printed
     lines into the log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_tab_with_250000_hits`, with what `docs/TESTING.md` §4.6 asks of a measurement
     (as T479's log row gives it). If a limit is still over, report it and change nothing.
- **Tests to add:**
  - `catalog_text.rs`: the text of point 3 for (2, 3) and (10000, 48213).
  - `catalog_query.rs`: `run_query` with a limit of 1 over two connected hits and one on a disk
    not connected: one path listed, `listed` 1, `found` 2, the not-connected count as without a
    limit; and with a limit of 2, `listed` and `found` both 2 (no cut).
  - `tabs.rs`: `load_catalog_files` stores `listed` and `found` in the tab's `CatalogSearch`.
  - `main.rs`, in `catalog_window::connected::search`, through the window (`docs/tasks/reviewing.md`
    §6 point 4, the search box and Enter as `open_hits` does), on a `SearchWindow` with the
    window's limit set to 2 before the search: `open_hits("jpg")` (the quick search covers file
    names, so all three of the fixture's images match) lists two images, `cedar.jpg` and
    `sample-alder.jpg` (the default sort, Name ascending), and after a frame
    `window.loupe.next_status.line` (the status line the contact sheet sets, as the existing
    tests read it) contains "Showing 2 of 3 images". Then the limit set to 3 and the search sent
    again as F5 does in a catalog tab, chosen from the menu where F5 lives (after Enter the search
    box keeps the keyboard in the tests, T481): all three listed and the line has no "Showing".
- **Not in this task:** any change of the catalog crate (T482); page-by-page fetching (not chosen,
  K-Q59); a way to see the hits past the limit other than a narrower search; marking or Apply to
  All Marked over hits not listed; the window-thread cost of `Tabs::matching_file` (it falls with
  the limit; `known-limits.md` keeps the item until the hand check); the Keywords value list's time
  and schema 3's migration time (`backlog.md`).
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–13.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement of point 7 is in the log, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added; waits for T482 |
| 2026-12-08 | Blocked | Cold read: every `QueryRequest`, `CatalogFiles` and `CatalogSearch` is built in a listed file (the last two with `..Default`); a catalog tab is never sorted in Rust (`follow_sort` skips it, a sort change sends a new query), so the first 10,000 follow the sort; the status part is reached in the contact sheet, the loupe and Compare. Changed: `CATALOG_HIT_LIMIT` exported from `lib.rs` too (the module is private); the window is `Loupe`, its constructor named; the test reads `next_status.line` (the test frame draws no status bar), searches "jpg" (file names are searched), names the two listed images and uses F5 for the second search; the counts stay until the next answer (a known limit); the measurement's `Run` carries the total and its assertion of every hit changes |
| 2026-12-08 | Blocked | Chain review (in T482's log): `listed` is the paths the tab gets and `found` leaves out hits whose disk lost its letter after the query, so "Showing … of …" and "not shown" do not contradict; `run_query` reads `Hits` before `catalog_files` takes it; a test with no cut added; the known limits widened to a running search and the Rating sort, added by the reviewer at Done. The filter window's value lists count the whole catalog, as before |
| 2026-12-08 | Open | T482 done; opened in its Done commit |
| 2026-12-08 | Ready for review | Capped catalog results in sort order, kept the listed and found counts with each tab, and added four regression tests. The catalog tab exceeded the 1.000 s median limit and stayed within the 300 MB memory limit. Ordinary check (3833 passed, 138 ignored, 0 failed):<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1a5377acd914c1cc9f40511953cdf683747c3641<br>Tested state: files 57687d4532712834ef495aff1842a0e87e5cf2f7da615b603fc2c4ff9f4d1c00<br>Tested state at end:<br>Tested state: HEAD 1a5377acd914c1cc9f40511953cdf683747c3641<br>Tested state: files 57687d4532712834ef495aff1842a0e87e5cf2f7da615b603fc2c4ff9f4d1c00<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>Release measurement (§4.6): `cargo test --workspace --release -- --ignored --nocapture catalog_tab_with_250000_hits` passed. Intel Core i7-9700K (8 cores, 3.60 GHz), 32 GB RAM, Kingston SNV3S1000G NVMe SSD, Windows 11 Home 26H2 build 26300.9974, Rust 1.99.1, release (optimized with debuginfo). The deterministic catalog contained 250,000 synthetic images on two simulated connected volumes. The capture-date query matched all images and sorted by capture time descending. Each timing used five runs after one warm-up, with the median and longest reported. Windows working set was sampled after warm-up and with the last tab held.<br>Vocabulary: 598 of 1000 words contain å, ä or ö<br>Catalog write: 119.073 s, 2099.554 images/s<br>Run 1: query 1.626 s, catalog_files 0.010 s, open_catalog 0.011 s, sum 1.648 s, 10000 hits listed, 250000 total<br>Run 2: query 1.598 s, catalog_files 0.010 s, open_catalog 0.011 s, sum 1.620 s, 10000 hits listed, 250000 total<br>Run 3: query 1.610 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.632 s, 10000 hits listed, 250000 total<br>Run 4: query 1.608 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.629 s, 10000 hits listed, 250000 total<br>Run 5: query 1.633 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.656 s, 10000 hits listed, 250000 total<br>Median: query 1.610 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.632 s<br>Longest: query 1.633 s, catalog_files 0.011 s, open_catalog 0.011 s, sum 1.656 s<br>Working set before the runs: 47534080 bytes<br>Working set with the last tab held: 76001280 bytes<br>Memory of the tab: 28467200 bytes, 27.1 MB<br>Peak working set (for information; it includes the catalog write and the runs): 81534976 bytes, 32.4 MB above the baseline<br>Value counts Keywords, run 1: 33.257 s, 1000 entries<br>Value counts Keywords, run 2: 33.050 s, 1000 entries<br>Value counts Keywords, run 3: 32.166 s, 1000 entries<br>Value counts Keywords, run 4: 33.376 s, 1000 entries<br>Value counts Keywords, run 5: 33.395 s, 1000 entries<br>Value counts Keywords: 1000 entries, median 33.257 s, longest 33.395 s<br>Value counts Camera, run 1: 1.398 s, 6 entries<br>Value counts Camera, run 2: 1.387 s, 6 entries<br>Value counts Camera, run 3: 1.387 s, 6 entries<br>Value counts Camera, run 4: 1.403 s, 6 entries<br>Value counts Camera, run 5: 1.387 s, 6 entries<br>Value counts Camera: 6 entries, median 1.387 s, longest 1.403 s<br>Catalog tab median sum limit (1.000 s): over the limit<br>Catalog tab memory limit (314572800 bytes): within the limit<br>Value counts Keywords median: 33.257 s (no limit set; for the owner to judge)<br>Value counts Camera median: 1.387 s (no limit set; for the owner to judge)<br>test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 336.11s |
| 2026-12-08 | Ready for review | Review: only the listed files (`main.rs`'s `use` block moved by `rustfmt` for the new name); the window's test reaches the cap through the search box and Enter, and F5 through File ▸ Reload Folder, and also checks that the old count stands beside "Searching the catalog…"; `found = total - not_connected` cannot go below zero, since the hits the tab loses are among those `total` counts in the same transaction. `.\tools\check.ps1` run by the reviewer: all five OK, no hidden warnings, the same `files` state as the agent's run and its measurement. The measurement: 1.63 s median sum (the query 1.61 s), over the 1 s limit; 27 MB, within 300 MB. One crate and eight files, so no extra code review |
| 2026-12-08 | Done | Approved. The owner chose a faster query before T484 (ADR 0030 §5.5, 2026-12-08): T487. The two known limits of point 2 in `known-limits.md` (K5); `Tabs::matching_file` stays there until the hand check. Change log: a line under Added. The value-list times are T484's |
