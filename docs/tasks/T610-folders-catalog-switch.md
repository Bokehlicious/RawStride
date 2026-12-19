# T610. ADR 0030 K9: two sets of tabs, catalog answers found by id — Blocked: waits for its cold read

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13) and K-Q125: each mode, Folders and Catalog, keeps
  its own tabs. This task builds that under the hood; nothing new is drawn, and with the catalog
  off or in Folders the program is as today. The switch that shows it is T619. Chain: T602 → … →
  T609 → T610 (this task) → T619 → T620 → T611 → T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a state machine over every tab, with the catalog's workers answering tabs that
  may be hidden.
- **What:** (find functions by name; line numbers move)
  1. **K-Q125, two sets of tabs in `Tabs`:** `Tabs` keeps the shown mode's tabs and active index as
     today, and the other mode's tabs and active index beside them, with a `LibraryMode`
     (`Folders`, `Catalog`) and a `switch_mode` that exchanges them; one `last_catalog_id` serves
     both. The shell gets one function that switches the mode (T619's switch and T620's menu items
     call it). **Every walk of all tabs for something other than drawing covers both sets:** in
     `tabs.rs` (`catalog_tabs_mut`, `tabs_of_folder_mut`, `folders_to_watch`,
     `note_changed_on_disk`, `note_unwatched`, `clear_inside`, `matching_file`, `forget_sort`,
     `record_xmp_captures`, `note_capture_written`, `for_filter_path` with `record_iptc`,
     `forget_iptc` and `set_written_position`, `end_filter_read`, and any added by T602–T609) and
     in `main.rs` (`drop_from_catalog_tabs`, `follow_sort`, `record_capture`,
     `poll_catalog_queries`, `send_catalog_queries`, `is_catalog_offline`, `relist_tabs`,
     `retain_added_files`, `open_tab_files`/`prune_metadata_to_open_tabs`,
     `capture_reread_paths`, `check_placing`, the scans of marked and missing images, and the
     write paths over `tabs()`/`tabs_mut()`). A `tabs_all()`/`tabs_all_mut()` pair serves them.
     The report lists every walk changed and every one left on the shown set, with why.
  2. **Catalog answers by id:** `catalog_request_tab`, `apply_ready_catalog_answer`,
     `update_catalog_search` and `set_catalog_files`, T607's Details answers and T609's follow
     answers and merge find their tab by its catalog id in both sets (a
     `catalog_tab_by_id(_mut)`), and "is it the active tab" is decided by that id, never by an
     index that may belong to the other set. A tab of the hidden set is never active, so it sends
     no Details request and no follow until it is shown, and `switch_mode` makes the shown active
     catalog tab due a follow. `update_catalog_search` does not `activate` a hidden tab. An answer
     for a catalog tab that arrives after the catalog was turned off or the tab closed is dropped.
     `titles`, `active`, `activate`, `next`, `previous`, `close_active` and the tab row see only
     the shown mode's tabs.
- **Tests to add:**
  - in `tabs.rs`: `switch_mode` keeps each mode's tabs and active tab; a folder change reaches a
    folder tab of the hidden mode (`tabs_of_folder_mut`); `titles` lists only the shown mode's
    tabs; `catalog_tab_by_id_mut` finds a hidden tab whose index equals the shown active index;
  - in `main.rs` (the shell's test fixture, through the shell's switch function, as no switch is
    drawn yet): switching to Catalog and back brings back the folder tabs as they were (two tabs
    and the active one); a catalog answer for a hidden catalog tab whose index equals the shown
    active index lands in that hidden tab and not in the shown view; switching back to Catalog
    sends the shown tab a follow; an answer arriving after its tab was closed is dropped. The tests
    that wait for a query answer name what they wait for (`docs/TESTING.md` §4.8).
- **Not in this task:** the switch drawn and when it is held (T619); the mode at start, Search the
  Catalog and the View menu (T620); Show in Folders and Catalog, opening from outside, an import
  (T611, T621, T622); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q124, K-Q125, K-Q130, K-Q131, K-Q133); waits for T609 |
| 2026-12-18 | Blocked | Cold read: every all-tab walk named (in `tabs.rs` and `main.rs`); catalog answers found by id, "active" by id; closing the last catalog tab; folder openings and imports switch to Folders until T611; a tooltip while Opening; turning the catalog off keeps the mode; the start's hook named, a command-line folder counts as using the switch; the look settled with the tab row; the preview and a hidden library column (the View menu decided by the owner, K-Q157); waits and load run |
| 2026-12-18 | Blocked | Chain review: T607's Details and T609's follow answers found by id too; a hidden tab never active, the switch makes the shown tab due a follow; the switch held while a delete or move is busy; late answers after the catalog closed dropped |
| 2026-12-19 | Open | T609 done; the cold read and chain review notes above stand |
| 2026-12-19 | Blocked | Split (owner, 2026-12-19, after T609 took over an hour with five review points): this task keeps points 1–2 (the two sets and answers by id); the switch, its holds and the redirect until T611 to T619; the start mode, Search the Catalog, the View menu and the glossary to T620. Checked against the code by the reviewer: `drop_from_catalog_tabs`, `follow_sort` and `record_capture` are in `main.rs`, moved there in point 1. The notes above stand for its points; waits for its own cold read |
