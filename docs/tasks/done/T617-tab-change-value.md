# T617. ADR 0028 L-Q22: a tab tells cheaply that its shown images or positions changed — Done

- **Why:** over 500,000 made-up images the Map view takes 250–340 ms for every frame, an idle one
  too, because it builds every pin anew in each frame (T608, ADR 0028 L-Q22). T618 makes the map
  build them only when something they come from changed; this task gives each tab a value that
  tells it. Step K9b: T617 (this task) → T618 → …
- **What the user notices:** nothing; the program behaves exactly as before.
- **What must never happen to the user's files:** the value staying the same while the shown
  images, their order or their positions changed. T618 lets a click on the map act only when the
  value is unchanged; a missed change there would mark other images than the ones clicked, and the
  map's Remove Position writes to the marked files.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs`, `browse.rs`, `tab_files.rs`,
  `filter_values.rs`, `map_state.rs` (if needed), `main.rs` (tests), `docs/test-inventory.md`.
- **Model:** Opus — a tab's list and positions are changed from many places (the window, the
  catalog's answers, the folder watch, a move, a delete, a write).
- **What:** (the design is the agent's)
  1. A tab gives a value, read at a cost that does not grow with the number of images, that is
     different after any change to: which images are shown (a filter, the search box, View ▸
     Filter ▸ Show All, a reload), their order (a sort), the tab's list of files (an image added,
     removed, moved or renamed, a catalog answer, a relist), or the position the map shows for an
     image (read from the file, or else the catalog's; written by the user, removed, unreadable,
     forgotten for a reread). F5 always counts as a change.
  2. The value never returns to an earlier one, also when the tab's whole list of files is
     replaced at once.
  3. It stays the same when none of these changed: marking, the current image, scrolling, a
     rating that removes no image from view, a catalog tab loading or dropping the details of the
     rows it shows, a position read again with the same value, a relist that lists the same files.
  4. Nothing else changes. The existing tests that compare whole tabs or a tab's values (in
     `browse.rs`, `tabs.rs` and `main.rs`) pass unchanged, among them one that compares a closed
     tab with an empty one, so these comparisons leave the value out.
- **Tests to add:** through the key, the menu or the drawing where one exists; what a test waits
  for as `docs/TESTING.md` §4.8 says.
  - Unchanged after a frame where nothing happened, after Ctrl+A, after moving to another image,
    and after a rating with no filter and the map shown (only then is the file read again), once
    its write and the reread of the file are done (the test waits for both).
  - Changed after each of: a sort to another order, a filter, the search box, Show All, F5 in a
    folder tab once the positions were read, a catalog answer, a delete of a shown image (as the
    existing delete tests do it), a position written (the Location section, or the map's Remove
    Position), and a position read for an image whose position was not known (the test waits
    until it is known).
  - In a catalog tab, scrolling so that rows' details are loaded and dropped leaves it unchanged
    (details are dropped only above 5,000 kept, so the tab holds more hits than that).
- **Not in this task:** the map's use of the value, and telling two tabs apart whose values are
  equal (T618 point 4).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T608's review (owner, 2026-12-19, ADR 0028 L-Q22); waits for T613 |
| 2026-12-19 | Blocked | Cold read 1 (of the first text, the map's whole change): nothing told `draw_map` cheaply that the list or the positions changed (a counter touches `tabs.rs`, `browse.rs`, `tab_files.rs`, `filter_values.rs`); `Loupe::map_menu` also resolves cluster members and its Remove Position writes files; a pin holding only an index goes stale after a sort, `remove`, `insert` or `retain`; "the existing map tests pass unchanged" contradicted points 1–2; "not rebuilt in an idle frame" needs a value a test can read. Owner, 2026-12-19: split and written again; the map's tests that build pins or selections from paths may be adapted to the new form if they assert the same; a click or right-click on clusters built before the list changed acts on exactly the images they were built from, never another (ADR 0028 L-Q22). This task is the first half; the map is T618 |
| 2026-12-19 | Blocked | Cold read 2: nothing stops it; the files completed (`tab_files.rs`'s other writers, `replace_all` and the whole-list replacements in `tabs.rs`, `filter_values.rs`'s `record_iptc`, `mark_unreadable`, `forget_iptc`, `forget_catalog_details`, `map_state.rs`'s `image_position_at`); "main.rs writes `visible`" corrected (only `Tab::refilter` does); the position is the one the map uses, so a catalog tab's details loaded or trimmed while scrolling leave the value; the existing whole-value tests pass unchanged; the rating test waits for the write and the reread; the delete test uses `stand_in_for_recycle_bin`. an identity per image that survives a sort was written as T619 and struck by the owner the same day (ADR 0028 L-Q22: a click on clusters built before the list changed does nothing)
| 2026-12-19 | Blocked | K9's T610, T611 and T613 split into eight (owner, 2026-12-19); waits for T623, the last of K9 |
| 2026-12-19 | Blocked | T623 done; K9b starts after K9 (its row in `plans/`), so this task waits for K9's closing measurements and hand check, then is written again against the code before its cold read |
| 2026-12-20 | Blocked | Written again against the code after K9 (`reviewing.md` §12, "Tasks written against the code"), about one page, without function names. Read in the code: the map's pins come from the shown images, the file list and each image's position (from the file, else the catalog's entry); non-test writers of these are in `tabs.rs` (a tab opened, a catalog answer, a follow merge, files gone, a written position), `browse.rs` (the filter, a sort, a replaced list) and `filter_values.rs`; the whole list is replaced by assignment in three places, and a relist replaces it also when the files are the same (`browse.rs`'s `relist_with_the_same_listing_changes_nothing` compares the whole tab); F5 empties the read values; View ▸ Filter ▸ Show All clears the filter. Added: what must never happen to the user's files (T618's click guard depends on it), "a relist of the same files" and "a rating that removes no image" under unchanged, F5 tested after the positions were read. Waits for its cold read |
| 2026-12-20 | Blocked | Cold read (one, `reviewing.md` §12): nothing stops it. Fixed: F5 always counts as a change (it empties the read values, `main.rs` `reload_active_tab`); the whole-value comparisons leave the value out (`tabs.rs` compares a closed tab with `Tab::default()`); the rating test shows the map, since the reread comes only then (`main.rs` `map_needs_folder`); the catalog scrolling test holds more than `CATALOG_DETAILS_LIMIT` (5,000) hits. Its finding that two tabs can have equal values is covered by T618 point 4 (owner, 2026-12-19), now named under Not in this task. Nothing needs the owner; set Open |
| 2026-12-20 | Ready for review | `Tab::change_value` (`tabs.rs`) gives three numbers from one program-wide counter (`ChangeStamp`, `tab_files.rs`; always equal in comparisons, a copy takes a new number): the file list's (renewed by every change in `tab_files.rs`; a relist of the same paths without catalog entries keeps it), the shown images' (renewed in `browse.rs` `refilter` when `visible` changes) and the map's positions' (`filter_values.rs`: renewed when the position the map takes for an image changes; a catalog position taken or dropped leaves it; `clear` renews). 8 tests in `main.rs`. `.\tools\check.ps1`: all OK, 4873 passed, 0 failed, 153 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 00ba25f7, files a787fb69…, unchanged during the run. No ignored run needed |
| 2026-12-20 | Done | Reviewed against the task, `README.md` and `AGENTS.md`: the files as listed (`map_state.rs` not needed), `main.rs` only tests. Every non-test writer of the file list (`tab_files.rs`), `visible` (only `refilter`) and the map's position (`filter_values.rs`, including `record_known`, `forget_catalog_details`, `mark_unreadable`, `record_iptc`, `forget_iptc`) renews its number; `set_known_position` is given the tab's catalog entry's position (`main.rs`), so treating it as the catalog's holds, and a follow answer that changes the catalog's position clears the mark. The 8 tests cover every case under Tests to add and wait as `docs/TESTING.md` §4.8 says. Theoretical, left here: a number is also renewed when nothing changed (a copy, `catalog_folders_mut` on a move that matches no folder), which in T618 only makes a click wait for a rebuild; Show All is tested through the menu's handler (`apply_filter_menu_choice`), not the drawn menu; the rating test collects the reread paths frame by frame, so a chunk not seen would time out, never pass falsely. The reviewer's `.\tools\check.ps1`: all OK, 4873 passed, 0 failed, 153 ignored; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 00ba25f7, files a787fb69…, unchanged during the run; no clippy warnings. No owner decision, no change log line (nothing a user notices). Next: T618, written again against the code before its cold read (K9b's row) |
