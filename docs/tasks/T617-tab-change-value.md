# T617. ADR 0028 L-Q22: a tab tells cheaply that its shown images or positions changed — Blocked: waits for K9's hand check

- **Why:** T608 measured the Map view over 500,000 made-up images (450,000 with a position): every
  drawn frame takes 250–340 ms, an idle one as long as a pan, because `Loupe::draw_map` builds
  every pin anew in each frame (`map_images`) and compares them. The owner chose a new task (ADR
  0028 L-Q22, 2026-12-19); its cold read found that nothing tells the map cheaply that the tab's
  list changed, so it is split: this task gives the tab that, T618 makes the map use it. Chain
  (ADR 0030 K9, after it): T602 → … → T613 → T623 → T617 (this task) → T618.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs` (`Tab`; `self.files` is
  replaced whole when a tab is made and by a catalog answer), `crates/rawstride/src/browse.rs`
  (`Tab::refilter`, the only writer of `visible`; `Tab::relist`),
  `crates/rawstride/src/tab_files.rs` (`TabFiles`: `insert`, `remove`, `retain`, `reorder`,
  `reverse`, `set`, `set_folder`, `push`, `extend`, `append_catalog`, `insert_catalog`,
  `replace_all`, `catalog_entry_mut`), `crates/rawstride/src/filter_values.rs` (`TabValues`:
  `set_known_position`, `set_written_position`, `record_known`, `record_iptc`,
  `mark_unreadable`, `forget_iptc`, `forget_catalog_details`, `clear`, `retain`),
  `crates/rawstride/src/map_state.rs` (`Tab::image_position_at`, the position the map uses),
  `crates/rawstride/src/main.rs` (tests), `docs/test-inventory.md`.
- **Model:** Opus — the tab's state is changed from many places (the window, the catalog's
  answers, the folder watch, a move or a delete), and a missed one makes the map show stale pins.
- **What:** (find functions by name; line numbers move; the design is the agent's)
  1. **What the map's pins come from has a value that changes with it.** A tab gives a value
     (for example a counter) that is different after any change to: which images are shown
     (`visible`: a filter, the search box, Show All, a reload), their order (a sort), the file
     list itself (an image added, removed, moved or renamed, a catalog answer, a relist), or an
     image's position as the map uses it (`Tab::image_position_at`: read from the file, read
     from the catalog's entry, written by the user, removed, unreadable, forgotten for a reread).
     It keeps changing across a replacement of the whole file list (a catalog answer, a relist):
     it never returns to an earlier value. It stays the same when none of these changed. Reading
     it costs nothing in proportion to the number of images.
  2. A change that does not touch these (marking, the current image, scrolling, a rating, a
     catalog tab loading or trimming the details of the rows it shows while the position the map
     uses stays the same, a position read again with the same value) leaves it as it is, so the
     map does not rebuild for them.
  3. Nothing else changes: no change to the map, to what is shown, or to any file. The existing
     tests that compare whole `Tab` or `TabValues` values (in `browse.rs` and `filter_values.rs`)
     pass unchanged, so a change that changes nothing leaves the value as it is.
- **Tests to add:** (through the command or the drawing where one exists, `docs/TESTING.md` §4.8
  for what a test waits for)
  - The value is unchanged after a frame where nothing happened, after marking (Ctrl+A), after
    moving the current image, and after a rating once its write, the reread of the file
    (`record_iptc`'s answer) and any relist it caused are done: the test waits for those first.
  - It changes after each of: a sort, a filter, the search box, Show All, F5 in a folder tab,
    a catalog answer, a delete of a shown image (with `stand_in_for_recycle_bin`, as the other
    delete tests), a position written (the Location section, or the map's Remove Position), and
    a position read for an image whose position was not known (a folder tab; the test waits
    until the image's position is no longer `Unknown`).
  - In a catalog tab, scrolling so that rows' details are loaded and trimmed leaves it unchanged.
- **Not in this task:** the map's use of it and a version of the marking (T618).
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
