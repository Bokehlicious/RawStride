# T520. A Missing image whose file is back loses its mark, and the thumbnails' size follows — Done

- **Why:** ADR 0030 K-Q106 (owner, 2026-12-11, after K6b's hand check). Two things a user notices,
  until now in `known-limits.md` (T519's review), made a task at the backlog sort after K6b:
  1. In a catalog tab, an image marked Missing whose file has come back shows the word "Missing"
     without a picture until F5: `cell_picture` draws the stored thumbnail under the mark, but
     `stored_thumbnail_image` drops a stored thumbnail for a cell whose file thumbnail is `Ready`.
     The file was read, so it is not missing: the owner decided the mark goes.
  2. On the page Catalog, the line "Thumbnails: … MB" is computed again only when the fill's
     progress changes, so a change after the fill has ended (an import, a rotation, Remove from
     Catalog…) shows only when Settings is opened again.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, two files, the functions and their signatures named, the tests
  and their helpers named; the cold read's open choices are settled in the text.
- **Looks like:** no new drawing. A cell whose mark goes is drawn as any `CellState::Ready` cell
  by `paint_cell`; the page Catalog's line is the one `catalog_thumbnails_text` makes today.
- **What:**
  1. **The file found again (K-Q106).** Split the part of `refused_missing` that clears a mark
     when the file exists (from `let known = …` to the `SetMissing { missing: false }` write) into
     a method of its own, `clear_missing(&mut self, path: &Path, file: &Path)` (`path` the image
     asked about, `file` the matching entry of the active tab's `missing`), taking the pending
     check that decides `known` with it, and call it from `refused_missing` so that function
     behaves exactly as today (a pending safe write there still clears the mark and only skips the
     catalog write).
  2. In the thumbnail events' handling in `poll_thumbnails` (the `match event.result` with
     `Ok(image)` that inserts into `thumb_textures`, beside the `Err` branch that calls
     `mark_missing`): when the result is `Ok`, the active tab is a catalog tab whose `missing`
     holds the event's path (found with `Tabs::matching_file`, as `refused_missing` does), and
     **no safe write is pending** on the path or the matched file (`tab_pending`; this check is
     the caller's, before `clear_missing`), call `clear_missing` and request a repaint. The mark
     goes from every catalog tab, the catalog writes `missing: false` (one write per image, as
     `refused_missing` does), and the library's Missing count follows through the existing
     refresh after a written batch (K-Q84). Thumbnail events belong to the active tab, so the
     contact sheet and the filmstrip both reach it.
  3. **The size follows.** `poll_with_reports().batches` holds only numbered writes (Remove from
     Catalog…, `SetMissing`); the index's own writes (the fill, an import, a rotation through
     `add_written`) come back through `catalog_index`. So, while the page Catalog is open
     (`self.settings_catalog.is_some()`), call `refresh_catalog_thumbnails_text()` also (a) in
     `poll_catalog` when a numbered batch was written (`refresh` is true), and (b) when
     `self.catalog_index.running()` goes from true to false (a new field holding the last value,
     set where the fill's progress is compared today). Keep the call on a change of the fill's
     progress.
- **Tests to add** (in `main.rs`'s tests, through the thumbnail event and `poll_catalog`, not the
  inner function alone; `docs/tasks/reviewing.md` §6, "The task file", point 4; the helpers
  `SearchWindow::before_first_catalog_grid` and `wait_for_failed_thumbnail` show the pattern):
  - an image marked Missing in an open catalog tab whose file is put back, then its thumbnail
    event arrives `Ok`: the mark is gone from that tab and from a second catalog tab listing the
    same file; after the writes are finished the catalog's `root_counts().missing` has dropped by
    one; and the cell draws the file's thumbnail with no mark (`cell_picture` with the new state);
  - the same with a safe write pending on the path: the mark stays and the count is unchanged;
  - an `Ok` event for an image not marked Missing: the count is unchanged;
  - the page Catalog open, a numbered batch written that grows `thumbnails.sqlite` (for example
    `self.catalog.write(vec![Change::SetThumbnail { .. }])`): `settings_catalog_thumbnails_text`
    shows the new size after `poll_catalog`;
  - the page Catalog open, an index run ending (`catalog_index.running()` true, then false): the
    text is computed again;
  - the existing tests of `refused_missing` and `cell_picture` stay unchanged and pass.
- **Not in this task:** a Missing image on a disk not connected (K6d); the preview with the
  filmstrip hidden, which keeps showing Missing until a write or F5 (`preview_missing`); the page
  Catalog's Missing count, which follows when the page is opened again (`refresh_catalog_page`);
  a timer for the size line.
- **Rules:** `AGENTS.md`; `README.md` rules 13 and 14 (no new text).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Open | Added from the backlog sort after K6b's hand check (owner, 2026-12-11: the two noticeable K6b items in `known-limits.md` become a task; the mark goes when the file is read, K-Q106) |
| 2026-12-11 | Open | Cold read: the pending check moved to the caller (in `refused_missing` a pending write still clears the mark); `clear_missing` given `(path, file)`; point 3 also refreshes when the index stops running, since the fill, imports and rotations are not numbered batches; the write counted through `root_counts().missing`; the preview with the filmstrip hidden and the page's Missing count named under "Not in this task" |
| 2026-12-11 | Ready for review | Verified the returned thumbnail, the pending safe write, the unmarked image, and both Catalog size refreshes. Updated the older test fixtures to control when a thumbnail can be read. All seven checks OK, 4058 tests passed and 139 ignored. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 03e031faf6f59c9e6dbcdc4fa7ba2e4e60db1f47`<br>`Tested state: files e65633aceb321c10c8102ce839bb0def24d3869386f802d4abcfdd325c276f3f`<br>`Tested state at end:`<br>`Tested state: HEAD 03e031faf6f59c9e6dbcdc4fa7ba2e4e60db1f47`<br>`Tested state: files e65633aceb321c10c8102ce839bb0def24d3869386f802d4abcfdd325c276f3f`<br>`Tested state: unchanged during the run` |
| 2026-12-11 | Open | Review: sent back. Points 1 and 3 and the size tests are right. Left: (1) An `Ok` event does not prove the file was read: the worker answers a cache hit as `Ok` without reading the file (`ThumbnailWorker::request`), and the cache is kept across tab changes (`set_generation_keeping_cache`). A read started before the file went also comes back `Ok` after the mark. Either clears the mark of a gone file and writes `missing: false`. Before `clear_missing` in `poll_thumbnails`, also check that `file` exists (`std::fs::symlink_metadata`, as `refused_missing` does). New test: a cell whose thumbnail is in the worker's cache, its file removed and marked (`delete_and_mark`), the cell asked for again without `forget_path` (a tab change and back, or `thumb_grid.forget` alone): the mark and `root_counts().missing` stay. (2) Remove the wait added to `both_inspector_columns_show_that_the_current_image_is_missing`. It hid (1); with the check, the test passes as it was. (3) Accepted: `two_missing_with_unreadable_file` and the copy added to `metadata_window_shows_missing_when_a_catalog_query_changes_its_image`. Under K-Q106 a file back since its mark loses the mark when drawn, which the cold read missed; the assertions are unchanged. Such a case is reported and asked about first (`README.md` rule 5). `check.ps1` not run by the reviewer: the code changes again |
| 2026-12-11 | Ready for review | Checked that the file exists before clearing Missing after a successful thumbnail event. Added a cache-hit regression for a deleted file and restored the original inspector test. The regression and inspector test passed. All seven checks OK, 4059 tests passed and 139 ignored. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 03e031faf6f59c9e6dbcdc4fa7ba2e4e60db1f47`<br>`Tested state: files 4a3c92849c872abacb89f069b511f633869f46c5fee1b31fee116c7d78dfc5cc`<br>`Tested state at end:`<br>`Tested state: HEAD 03e031faf6f59c9e6dbcdc4fa7ba2e4e60db1f47`<br>`Tested state: files 4a3c92849c872abacb89f069b511f633869f46c5fee1b31fee116c7d78dfc5cc`<br>`Tested state: unchanged during the run` |
| 2026-12-11 | Done | Review, second round: the three points of the first are met. `poll_thumbnails` checks that the file exists before `clear_missing`. `a_cached_thumbnail_keeps_the_missing_mark_of_a_deleted_file` asks for the cell again from the worker's cache (`thumb_grid.forget` alone), and the mark and the count stay. The inspector test is as it was. The reviewer's `.\tools\check.ps1`: all seven checks OK, no clippy warnings, `Tested state: files 4a3c9284…` unchanged during the run. K-Q106 is in ADR 0030. Leftovers: the preview with the filmstrip hidden, and the page Catalog's Missing count while it is open, in `known-limits.md` (the catalog area). A Missing image on a disk not connected stays with K6d in `plans/adr-0018-0025-steps.md`. Change log: one line under Fixed |
