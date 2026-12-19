# T610. ADR 0030 K9: two sets of tabs, every walk over both — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13) and K-Q125: each mode, Folders and Catalog, keeps
  its own tabs. This task builds the two sets under the hood; nothing new is drawn, and with the
  catalog off or in Folders the program is as today. T624 makes the catalog's answers find their
  tab by id; T619 draws the switch. Chain: T602 → … → T609 → T610 (this task) → T624 → T619 →
  T620 → T611 → T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a state machine over every tab, and a missed walk lets a hidden tab miss what
  changed on disk or in the catalog.
- **What:** (find functions by name; line numbers move)
  1. **K-Q125, two sets of tabs in `Tabs`:** `Tabs` keeps the shown mode's tabs and active index as
     today, and the other mode's tabs and active index beside them, with a `LibraryMode`
     (`Folders`, `Catalog`) and a `switch_mode` that exchanges them; one `last_catalog_id` serves
     both. The shell gets one function that switches the mode (T619's switch and T620's menu items
     call it). `titles`, `active`, `activate`, `next`, `previous`, `close_active` and the tab row see
     only the shown mode's tabs. A new tab (`open_catalog`, `open_new`, `open_behind`) goes into
     the shown set, as today; T619–T621 decide which mode is shown when one is opened.
  2. **Every walk of all tabs for something other than drawing covers both sets**, through a
     `tabs_all()`/`tabs_all_mut()` pair:
     - in `tabs.rs`: `catalog_tabs_mut`, `tabs_of_folder_mut`, `folders_to_watch`,
       `note_changed_on_disk`, `note_unwatched`, `drop_from_catalog_tabs`, `clear_inside`,
       `matching_file`, `follow_sort`, `forget_sort`, `record_capture`, `record_xmp_captures`,
       `note_capture_written`, `for_filter_path` with `record_iptc`, `forget_iptc` and
       `set_written_position`, `end_filter_read`, `catalog_folder_moved`, `catalog_volume_moved`,
       and any added by T602–T609;
     - in `main.rs`: the shell's `drop_from_catalog_tabs`, `follow_sort` and `record_capture`,
       `poll_catalog_queries`, `send_catalog_queries`, `is_catalog_offline`, `relist_tabs`,
       `retain_added_files`, `open_tab_files`/`prune_metadata_to_open_tabs`,
       `capture_reread_paths`, `check_placing`, `follow_tab_folders` (the folder watch and
       `keep_open_folders`), `note_catalog_write` (its early return when `tabs()` has no catalog
       tab), `open_catalog_kind` (finding an open tab), `follow_open`, `mark_missing`,
       `clear_missing`, and the write paths over `tabs()`/`tabs_mut()`.
     **Inside these walks, "the active tab" is decided by the shown set, never by an index alone**:
     today `drop_from_catalog_tabs`, `clear_inside`, `follow_sort`, `record_xmp_captures`,
     `note_capture_written` (`tabs.rs`) and `check_placing` (`main.rs`) compare a tab's index with
     `active`, which over both sets would take a hidden tab with the same index for the active one.
     The report lists every walk changed and every one left on the shown set, with why;
     `index_of_folder` (used by `open_new` and the import) stays on the shown set and is listed.
  3. **Two answers already in the code:** `switch_mode`, the shell's switch function and
     `LibraryMode::Catalog` are used only by tests until T619, so they carry
     `#[cfg_attr(not(test), allow(dead_code))]` as `metadata.rs` does. `open_tab_files` and
     `capture_reread_paths` take an iterator of tabs (`IntoIterator<Item = &Tab>`) instead of
     `&[Tab]`, so their existing tests, which pass `tabs.tabs()`, stay as they are.
- **Tests to add:**
  - in `tabs.rs`: `switch_mode` keeps each mode's tabs and active tab; a folder change reaches a
    folder tab of the hidden mode (`tabs_of_folder_mut`); `titles` lists only the shown mode's
    tabs; a hidden tab whose index equals the shown active index is not treated as active by
    `drop_from_catalog_tabs` and `follow_sort`; `catalog_folder_moved` reaches a hidden catalog
    tab;
  - in `main.rs` (the shell's test fixture, through the shell's switch function, as no switch is
    drawn yet): switching to Catalog and back brings back the folder tabs as they were (two tabs
    and the active one); a folder tab of the hidden set is still watched (`follow_tab_folders`).
- **Not in this task:** catalog answers by id, a hidden tab never active, the follow at a switch,
  late answers dropped (T624); the switch drawn and when it is held (T619); the mode at start,
  Search the Catalog and the View menu (T620).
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
| 2026-12-19 | Blocked | Cold read 1 (of the text split above): nothing stops it and nothing harms files (no running code switches yet); six walks missing (`catalog_folder_moved`, `catalog_volume_moved`, `follow_tab_folders`, `note_catalog_write`, `open_catalog_kind`, `follow_open`; the missing-image scans named `mark_missing`, `clear_missing`); `drop_from_catalog_tabs`, `follow_sort` and `record_capture` are in both `tabs.rs` and `main.rs`; walks that compare an index with `active`; where a new tab goes. Expected well over an hour: split again (owner, 2026-12-19): the answers by id, the follow at a switch, late answers and their `main.rs` tests (with `wait_for_answer` over both sets) to T624. Findings checked against the code by the reviewer; waits for its second cold read |
| 2026-12-19 | Open | Cold read 2: nothing stops it, nothing harms files, no decision; point 2's list matches the code. Written in (checked against the code by the reviewer): `index_of_folder` stays on the shown set and is listed; point 3, the dead-code allow for the switch until T619 and `open_tab_files`/`capture_reread_paths` taking an iterator so their tests stay. Estimated 45–75 minutes; kept whole (owner, 2026-12-19) |
| 2026-12-19 | Ready for review | Done by the task agent. Owner, 2026-12-19: `lib.rs` re-exports `LibraryMode` (outside the file list); `open_catalog_kind` finding the place's tab only in the hidden set switches mode and activates it. Index-based catalog answers (`catalog_request_tab`, `update_catalog_search`, `set_catalog_files`, Details and follow answers) left on the shown set for T624. Five tests in `tabs.rs`, two in `main.rs`. `check.ps1` all OK, 4811 passed, 151 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 9b2fc1c9494cc8830fe71be01a83e065893f08e3, files 167d6ca98032205e474c450a0bb5e1d0223dd7d488ffe212598ee521a5d18ba5, unchanged during the run |
| 2026-12-19 | Done | Review: every walk of point 2 covers both sets (`tabs_all`, `tabs_all_mut`, `tabs_all_mut_with_active`; the folder relists through `tabs_of_folder_mut`); "active" comes from the shown set only; the walks left on the shown set are drawing (`titles`, the tab row, `sync_search_edit`), the openings (`index_of_folder`) and the index-based catalog answers that are T624's. Tests match "Tests to add". Not reachable by a user yet: only `open_catalog_kind` calls `switch_mode` outside tests, and the hidden set holds no catalog tab until T619. The owner's two approvals: `lib.rs` (outside the file list, needed for `main.rs`), and `open_catalog_kind`'s switch, recorded in ADR 0030 K-Q125. Left for T624 (written in its log): a hidden tab's mark in `send_catalog_queries` is taken and its request dropped; the comment in `open_catalog_kind` names `show_library_mode`'s load, which uses `load_activated_tab`, not `load_active_tab`. Reviewer's `check.ps1`: all OK, 4811 passed, 151 ignored, 0 failed, no clippy warnings; same files hash as the agent's run |
