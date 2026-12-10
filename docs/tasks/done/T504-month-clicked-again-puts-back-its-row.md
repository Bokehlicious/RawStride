# T504. Catalog: a month clicked again puts back its Capture Date row — Done

- **Why:** at K6c's hand check (2026-12-10) the owner decided that a month's tab must list that
  month again when the month is clicked again (ADR 0030 K-Q81, owner, 2026-12-10). Today a click on
  a month whose tab is open only makes the tab active (T499), so a Capture Date row the user has
  changed or removed stays, and the tab can list other months while the month's row in the library
  is shown selected.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the cold read found gaps (no Stars filter row; `reviewing.md` §6); one file,
  the function named, the tests specified.
- **What:**
  1. **The month's row in its own function (`main.rs`).** The Capture Date row that
     `open_catalog_kind` (near `:4169`) builds for a `CatalogKind::Month` (near `:4190–4208`:
     `day_number`, `Condition::Between`, `Row::new(FilterField::CaptureDate, …)`) is made by one
     function, for example `month_capture_row(year, month) -> Option<Row>`, used by the new tab as
     today and by point 2. The new tab's filter is unchanged.
  2. **A month clicked again (`open_catalog_kind`).** When the existing tab found for the kind is
     a `CatalogKind::Month`, before it is refreshed, its `meta_filter` gets the month's row back:
     - every row whose field is `FilterField::CaptureDate` is removed, and the month's row is
       added in the place of the first one removed, or last when there was none;
     - every other row is kept as it is, in its order;
     - the rows are set with the tab's own `meta_filter.set_rows` (`rawstride-core`'s
       `Filter::set_rows`, `filter.rs:482`, not `Loupe::set_rows`), and the tab is then refreshed as today
       (`refresh_catalog_tab`), so its query is sent again.
     Other kinds (All Photos, a folder, Last Import, Missing, Could Not Be Read, No Capture Date)
     are unchanged: a click makes their tab active and refreshes it, as today.
- **Tests to add (`main.rs`):**
  - **Changed by this task (owner's decision, ADR 0030 K-Q81):** the existing test
    `distinct_months_get_distinct_tabs_and_reopening_keeps_an_edited_filter` (near `:27193`)
    asserts the old behaviour (`meta_filter.rows().is_empty()` after March is opened again). Rename
    it `distinct_months_get_distinct_tabs_and_reopening_puts_back_the_month_row`, and assert
    instead that March's tab has exactly one row, March's Capture Date row (equal to
    `month_capture_row(2024, 3)`), and that its files are March's again. The rest of the test is
    unchanged.
  - Through the library's drawing: with the library's catalog rows of the T503 tests
    (`library_with_catalog_rows`, months `[(2026, 12)]`) with All Photos and the year expanded
    (`library_catalog.toggle` of `CatalogRowId::AllPhotos` and `CatalogRowId::Year(2026)`, as
    the test near `main.rs:26057` does), a click on "December" (`click_library_row`) opens its
    tab; the tab's rows are set to a Camera row (`FilterField::Camera`, `Condition::Contains`)
    followed by another month's Capture Date row; a second click on "December" leaves the same
    tab active, no new tab, and its filter is the Camera row and then December's row (in the
    place the other Capture Date row had).
  - A Capture Date row removed (only the Camera row left): the same click again adds December's
    row last, after the Camera row.
  - With the same fixture, All Photos clicked again keeps a Camera row added to its filter.
  (The star and label filter is not a filter row and is not touched.)
- **Not in this task:** the Filter… window while it is open on the tab (it shows the filter as it
  is when it is opened); No Capture Date (its tab is a scope of its own, K-Q95, not a filter row).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency. No text the user
  sees changes.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from K6c's hand check (owner, 2026-12-10: a month clicked again puts back its Capture Date row; ADR 0030 K-Q81) |
| 2026-12-10 | Open | Cold read: there is no Stars filter row (stars are the toolbar's filter), so the tests use a Camera row; All Photos and the year are both expanded to show December; `set_rows` is the tab's `Filter::set_rows`; the All Photos test uses the same fixture. ADR 0030 K-Q81's example corrected the same way. No other file |
| 2026-12-10 | Ready for review | `month_capture_row` and `with_month_row` in `main.rs`; `open_catalog_kind` puts the month's row back before refreshing a Month tab. Renamed test asserts March's row and March's files (recorded at the first open; the fixture's captures are in 1970, so the list is empty) and waits for March's own query, since `wait_for_reply` can return on an earlier tab's query. Three new library tests. `check.ps1`: all OK, 3978 passed, 0 failed, 139 ignored; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 9643e24319ced930c8b5edee0b3641f7ed62233a`, start `files 54cca45e641e77f7428114b6e12079be0652060f82d1d73bcb02f3547ac41738`, end `files f480c3fdc05c88e84430d3ae136b2fb34a0efd62ddb659997fa36744476ac5de`, `CHANGED during the run` (other sessions working on T505/T506 in the same worktree) |
| 2026-12-10 | Done | Review: `month_capture_row` builds the row for both the new tab and a month clicked again; `with_month_row` puts it in the place of the first Capture Date row or last, other rows kept; only a `Month` tab is touched, then `refresh_catalog_tab` as before. The three library tests click through `click_library_row` as the task says. The renamed test's March files are empty (the fixture's captures are in 1970), so it shows the row is back by not listing all three files, not by March's own files; accepted, the row itself is asserted. Reviewer's `check.ps1` on the three tasks' joint tree: all OK, 3976 passed, 0 failed, 138 ignored, no clippy warnings, `files f480c3fd…, unchanged during the run`. Nothing left |
