# T540. Catalog tabs: value lists count the tab's images, and a month tab without its month is All Photos — Done

- **Why:** the owner's review of the search (2026-12-12), ADR 0030 K-Q122 and K-Q123.
  (a) In a catalog tab of a folder, "is one of" in "Filter…" counts the whole catalog: it can say
  "Stockholm (400)" where the choice gives 3 images. The counts were decided (K-Q60) before K6 gave
  catalog tabs a folder, Last Import and so on. (b) After View ▸ Filter ▸ Show All in the tab
  "March 2024", the tab lists the whole catalog but is still named "March 2024".
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:**
  `crates/rawstride-catalog/src/query.rs`, `query_tests.rs`; `crates/rawstride/src/catalog_tab.rs`,
  `catalog_query.rs`, `filter_text.rs`, `tabs.rs`, `lib.rs`, `main.rs`;
  `crates/rawstride/tests/catalog_tab_measure.rs`; `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — two crates, and counts that arrive from a thread while tabs change.
- **What:** (find functions by name; line numbers move)
  1. **The month's range and row (`catalog_tab.rs`).** `month_capture_row` moves from `main.rs` to
     `catalog_tab.rs`, `pub` and exported in `lib.rs`; `main.rs` imports it, so its tests can still
     write `crate::month_capture_row`. The first and last second of the month, as `i64`, come from
     one function that the row and point 3 both use. `with_month_row` stays in `main.rs`.
  2. **What a tab shows (`catalog_tab.rs`).** `pub fn shown(&self, rows: &[Row]) -> CatalogKind` on
     `CatalogKind`: a `Month` whose row (`month_capture_row`, compared with `==`) is not among
     `rows` gives `AllPhotos`; every other kind gives itself. `rows` are the tab's **applied** rows
     (`tab.meta_filter.rows()`), never the open window's draft. `CatalogSearch::kind` itself is not
     changed, so a click on the month still finds the tab and puts its row back (K-Q81, T504). It is
     used in three places:
     - `Tabs::titles` (`tabs.rs`) gives it to `catalog_tab_title_text`, which is not changed. The
       tab is then "All Photos", or "All Photos: {search}";
     - the library's Catalog section: where `main.rs` gives the active tab's kind to
       `CatalogRow::selected`, so the highlighted row is the one the tab's name says;
     - the value lists (points 4 and 5).

     In `main.rs` one function gives the active tab's shown kind (`Option<CatalogKind>`).
     `draw_columns`, `ask_catalog_values` and the test helper `library_frame_actions`, which works
     the active kind out for itself today, all call it; the result is held in a local and lent to
     `CatalogLibraryView::active_kind`.
  3. **The counts in a scope (`query.rs`).** A new
     `pub fn value_counts_in(&self, field: Field, scope: Scope<'_>, captured: Option<(i64, i64)>)
     -> Result<Vec<(String, u64)>, CatalogError>`; `value_counts(field)` stays and calls it with
     `Scope::Search` and `None`. It counts only the images of the scope, and with `captured` only
     those whose `capture_time` lies in the range, both ends included.
     - The scope's meaning is the one `Conditions::push_scope` gives a search; do not write the
       folder rule a second time. `VALUE_COUNT_ROWS` has no `folders` or `volumes`: add what the
       scope needs only for the scopes that need it.
     - Unreadable images are never counted. Missing images are left out, except in
       `Scope::Missing`, where they are the ones counted.
     - Images on disks not connected are counted, as today.
     - With `Scope::Search` and no range the SQL is exactly today's `VALUE_COUNT_ROWS`
       (`value_counts_read_images_in_id_order_without_a_temporary_sort` is unchanged).
     - The rows must come ordered by image id: `ValueCount::record` counts an image once only when
       its rows follow each other.
  4. **The request (`catalog_query.rs`).** `CatalogRequest::ValueCounts` and `WaitingCounts` get
     `kind: CatalogKind`, the **shown** kind (point 2). `run_request` calls `value_counts_in` with
     `kind.scope()` and, for a `Month`, the month's range. `CatalogQueries::send` joins a request
     with a waiting one only when field, path **and kind** are equal; otherwise a folder's request
     could be answered with another folder's counts under the new number.
  5. **The kept counts (`main.rs`).** `catalog_value_lists` is kept per field only, and stays when
     the user changes tab. `Loupe` gets the kind the lists were asked for
     (`catalog_value_kind: Option<CatalogKind>`). `ask_catalog_values` compares it with the active
     tab's shown kind before it looks at the rows: when they differ, the lists are emptied and the
     kind is stored. The places that empty the lists today are not changed. An answer to a request
     from before is dropped by `record_catalog_values` through its number, as today.
  6. **The empty list's text (`filter_text.rs`).** `FilterText::NoCatalogValues` is "No values."
     instead of "No values in the catalog.", since the list no longer always covers the catalog.
  7. **The glossary.** The row "catalog tab, Catalog": a month's tab is named All Photos while the
     month's Capture Date row is not in its filter (K-Q123). The row "Reading the values…": the new
     text, and the list counts the images of the tab's folder, month or other selection, and the
     whole catalog in Catalog and All Photos (K-Q122).
  8. **Comments.** Those that say the lists count the whole catalog, or that count requests join on
     field and path, are corrected (`catalog_query.rs`, `main.rs`; search for "whole catalog").
- **What is counted, per tab:**

  | Tab | Counted |
  |---|---|
  | Catalog (a search), All Photos | the whole catalog, as today |
  | A month with its row | the month's images |
  | A month without its row | the whole catalog |
  | A folder or disk | the folder and every folder below it |
  | No Capture Date, Last Import, Missing | the tab's images |
  | Could Not Be Read | nothing: such images have no values |

  The search text, the stars, the labels and the other filter rows do **not** narrow the counts, in
  any tab, as today.
- **Tests to add:**
  - `query_tests.rs`: a keyword in a folder, in a folder below it, in a sibling whose name begins
    the same (`Photos` and `Photos2`) and in the same folder on another disk: the folder's scope
    counts the first two; an empty folder path counts its whole disk and not the other disk
    (`OTHER_VOLUME`); an image with two spellings in a folder scope counts once; `LastImport`, `Undated` and `Missing`
    count only their images, and a Missing image is not counted in `Folder` or `LastImport`;
    `Unreadable` gives nothing; a range counts images on its first and last second, not one second
    outside, nor an image without a capture time;
  - `catalog_tab.rs`: `shown` for a month with its row, with its row and another Capture Date row,
    with only another month's row, with no row, and for a folder; the month's range for December;
  - `catalog_query.rs`: two waiting requests for the same field and path but different folders are
    both answered, each with its own counts; a month's request counts the month. The existing tests
    that build a `ValueCounts` get `kind: CatalogKind::AllPhotos`, and nothing else in them changes;
  - `tabs.rs`: the title of a month's tab with its row, with the row and a search, without the row
    and without the row with a search;
  - `filter_text.rs`: the existing expectation for `NoCatalogValues` gets the new text;
  - `main.rs`, through the window:
    - beside `catalog_value_lists_count_the_whole_catalog_without_image_reads` (which is
      unchanged): open the tabs of two folders with different keywords first, with their queries
      answered. Go back to the first with `tab_action(TabAction::Previous)`, open "Filter…", add a
      Keywords "is one of" row, poll until its counts are drawn, and close the window. Then go to
      the second with `tab_action(TabAction::Next)`, **not** `open_kind` or a library click: those,
      and every query answer, empty the lists themselves, so the test would pass without point 5.
      Open "Filter…" there and add the same row: before the poll the first folder's label is not
      drawn, after it the second folder's is;
    - a month's tab, View ▸ Filter ▸ Show All through `apply_filter_menu_choice`: the title is "All
      Photos" and the kind is still the month; the same month opened again gives the same tab, the
      month's title and its images;
    - the library's highlighted row follows: the month's before Show All, All Photos' after it.
- **The measurement:** `catalog_tab_measure.rs` also measures `value_counts_in` for Keywords over one
  of the two made-up disks (`Scope::Folder` with an empty folder), printed as the others, with the
  limit 1.000 s. Run `catalog_tab_with_250000_hits` by name with `--release` and report the medians.
  Over the limit: report it and stop; do not change the query or an index to get under it.
- **Not in this task:** counts narrowed by the search text, the stars or the other rows (the value
  columns in `backlog.md`); a Missing tab's counts also hold Missing images on disks not connected,
  which the tab does not list; a month whose row the user has changed is named All Photos, with the
  "Filter: {n} conditions" button showing that a filter is on; clicking All Photos then opens the
  All Photos tab of its own, as today; folder tabs; `CHANGELOG.md` (the reviewer's).
- **Rules:** `AGENTS.md` §3; `README.md` rules 5, 11, 12 and 13.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is reported, and `git diff --stat`
  shows only the files above and this task file.
- **The owner's hand check:** (1) "Filter…" in a catalog folder's tab: City is one of shows the
  folder's numbers, and a picked value gives that many images; (2) the same in another folder's tab;
  (3) Show All in a month's tab: the name becomes All Photos, and a click on the month brings it
  back.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added after the owner's review of the search (K-Q122, K-Q123). Waits for its cold read |
| 2026-12-12 | Open | Cold read (fresh agent): the design fits and the named files are enough; the SQL, the joining of requests, the kept counts and a month's row after "Filter…" and OK checked against the code. Fixed in the text: one function for the active tab's shown kind, also used by the test helper; the two-folder test changes tab without emptying the lists; the comments to correct (point 8); a reader test that could not be written. Set Open |
| 2026-12-12 | Ready for review | `check.ps1` all OK, 4232 passed, 140 ignored, 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 05ed4990baee078accaff3a89304df878b07d9bf`. `Tested state: files 4a759b36388ca7d7b7a7796603e40b109df52335bf4e8b88396e067b84b987a1`. `Tested state: unchanged during the run`. `catalog_tab_with_250000_hits` passed in release on Windows 26H2 (build 26300), Intel Core i7-9700K. Five timed runs after a warm-up on 250,000 synthetic images across two disks. Median and longest in seconds were 1.070 and 1.124 for the query, 0.012 and 0.013 for `catalog_files`, 0.011 and 0.013 for `open_catalog`, and 1.093 and 1.150 for their sum (over 1.000 s). Value-count medians and longest times were 0.852 and 0.874 for catalog Keywords, 0.335 and 0.336 for catalog Camera, and 0.655 and 0.663 for Keywords on one disk (within 1.000 s). Holding the tab added 26,767,360 bytes to the working set, within its limit. |
| 2026-12-12 | Done | Review (reviewer): points 1–8 are done as written and every named test is there. The existing tests changed only by the new `kind` field, the new text and the shared helper. Only the files of the task's list are changed. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4232 passed, 0 failed, 140 ignored, no code warnings, `Tested state: unchanged during the run` (HEAD 05ed499, files 4a759b36…, the same as the agent's run). The measurement was not run again: the new count is within its limit, and the tab's sum over 1.000 s is the one accepted 2026-12-08 (`known-limits-accepted.md`), its SQL unchanged. Extra code review (a fresh agent, owner's yes; two crates, nine code files): no code defects, four notes. Done with them: `CHANGELOG.md`'s lines on the value lists and the months corrected; the accepted limit on value lists that lag behind corrected; no window test shows a month's value lists after Show All, noted in `docs/test-inventory.md`; the sum over 1.000 s as above. The owner's decisions are in ADR 0030 (K-Q122, K-Q123). No new known limits. **Awaiting the owner's hand check**, the three points above. |
| 2026-12-12 | Done | **Hand check** (owner, 2026-12-12): done and OK, points (1)–(3). One thing seen besides them: the filter locked for some seconds when the owner changed folder in the catalog. Not reproduced in the program; what stood still is to be asked. Read in the code: one worker runs the tab's query and the value lists one after the other, a query or count already running is not stopped, and `apply_catalog_answer` empties the lists at every query answer, so a list asked for while the query runs is counted twice. Measured on a copy of the owner's catalog (257,971 images; the same SQL from a script, not the program): for the largest disk (166,835 images) the query took 1.8 s and the Keywords count 1.5 s |
