# T610. ADR 0030 K9: the switch Folders | Catalog, each mode's own tabs — Blocked: waits for T609

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), the owner's walkthrough: one window in three
  states. The catalog off: as today. The catalog on, Folders: the same. The catalog on, Catalog:
  the library shows only its Catalog section, and the tabs are catalog tabs. K-Q124 (the switch),
  K-Q125 (each mode's own tabs), K-Q130 (the mode at start), K-Q131 (Search the Catalog) and
  K-Q133 (the switch held on Folders while the catalog cannot be used). Chain: T602 → … → T609 →
  T610 (this task) → T611 → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/settings.rs`, `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/library_text.rs`, `crates/rawstride/src/catalog_text.rs` (one text),
  `crates/rawstride/src/shell.rs` and `shell_text.rs` (only for point 8), `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — a state machine over every tab, with the catalog's workers answering tabs that
  may be hidden.
- **Looks like:** the folder tabs' row at the top of the contact sheet (the `selectable_label`s
  drawn from `self.tabs.titles()` in the frame's tab row), which is RawStride's own tab row though
  egui draws it: the switch is two such labels, "Folders" and "Catalog", the chosen one selected,
  at the top of the library column above its first section band (`draw_library`, before
  `draw_library_band`), with the band's text colours from `palette(shell.theme)` and its focus
  outline (`library_focus_outline`). The word "Folders" above the Folders band in Folders mode is
  intended.
- **What:** (find functions by name; line numbers move)
  1. **K-Q125, two sets of tabs in `Tabs`:** `Tabs` keeps the shown mode's tabs and active index as
     today, and the other mode's tabs and active index beside them, with a `LibraryMode`
     (`Folders`, `Catalog`) and a `switch_mode` that exchanges them; one `last_catalog_id` serves
     both. **Every walk of all tabs for something other than drawing covers both sets**, in
     `tabs.rs` (`catalog_tabs_mut`, `tabs_of_folder_mut`, `folders_to_watch`,
     `note_changed_on_disk`, `note_unwatched`, `drop_from_catalog_tabs`, `clear_inside`,
     `matching_file`, `follow_sort`, `forget_sort`, `record_capture`, `record_xmp_captures`,
     `note_capture_written`, `for_filter_path` with `record_iptc`, `forget_iptc` and
     `set_written_position`, `end_filter_read`, and any added by T602–T609) and in `main.rs`
     (`poll_catalog_queries`, `send_catalog_queries`, `is_catalog_offline`, `relist_tabs`,
     `retain_added_files`, `open_tab_files`/`prune_metadata_to_open_tabs`,
     `capture_reread_paths`, `check_placing`, the scans of marked and missing images, and the
     write paths over `tabs()`/`tabs_mut()`). A `tabs_all()`/`tabs_all_mut()` pair serves them.
  2. **Catalog answers by id:** `catalog_request_tab`, `apply_ready_catalog_answer`,
     `update_catalog_search` and `set_catalog_files`, T607's Details answers and T609's follow
     answers and merge find their tab by its catalog id in both sets (a
     `catalog_tab_by_id(_mut)`), and "is it the active tab" is decided by that id, never by an
     index that may belong to the other set; a tab of the hidden set is never active, so it sends
     no Details request and no follow until it is shown, and `switch_mode` makes the shown active
     catalog tab due a follow. `update_catalog_search` does not `activate` a hidden tab. An answer
     for a Catalog tab that arrives after the catalog was turned off or the tab closed is dropped. `titles`, `active`, `activate`, `next`, `previous`, `close_active` and the tab row see
     only the shown mode's tabs.
  3. **K-Q124, the switch:** with the catalog off nothing is drawn and the program is as today,
     one set of tabs. With it on, the switch is drawn as **Looks like** says, its texts
     `LibraryText::Folders` and `LibraryText::Catalog`. In Folders the library and the program are
     as with the catalog off, except the Catalog section is not shown; in Catalog only the Catalog
     section is shown (Folders, Favourites and Recent are not drawn) and it can be collapsed as
     today. Every tab of Catalog is a catalog tab: closing the last one opens All Photos
     (`open_catalog_kind`). The search box of a catalog tab searches the catalog (it does today).
     `sync_search_edit` loads the box anew after `switch_mode`.
  4. **Until T611:** in Catalog mode, opening a folder (File ▸ Open Folder…, a drop, the library's
     row of a root not found) or an import first switches to Folders and opens there as today, so
     no folder tab enters the Catalog set; T611 replaces this with K-Q128 and K-Q129.
  5. **K-Q133:** while the catalog cannot be used (`CatalogState` other than `Open`) the switch is
     drawn but held on Folders and does not react; its tooltip is `catalog_state_text`'s reason
     (K-Q85, K-Q27), and while `Opening` a new text `catalog_opening_hover()` in `catalog_text.rs`,
     "The catalog is being opened.". If it happens while Catalog is shown, the program switches to
     Folders; the Catalog tabs are kept and shown again when the switch is used once the catalog
     is open. The switch (and point 8's items) is also held, without a new text, while a delete
     or a move is busy, so the tabs they work on stay shown until they end. When the owner turns the catalog off in Settings (`save_catalog_page`), the Catalog
     tabs are closed and Folders is shown; `library_mode` is kept, so the next time the catalog is
     on and opens, K-Q130 applies.
  6. **K-Q130, the mode at start:** `ShellSettings` gets `library_mode` (default Folders, saved
     with the other shell settings when the mode changes). The tabs are made at start as today
     (`Tabs::default()` in the constructor); when the catalog opens (`poll_opening` →
     `catalog_opened`) with the saved mode Catalog, the program switches to Catalog with All Photos,
     unless the owner has used the switch meanwhile or a folder was given on the command line (that
     counts as using it; T611 says where it opens). In Folders, and with the catalog off, the start
     is as today.
  7. **K-Q131, Search the Catalog:** kept with its key. In Folders it switches to Catalog and does
     what it does in Catalog; in Catalog it puts the cursor in All Photos' search box, opening or
     activating All Photos (`open_catalog_kind`) and carrying over the shown tab's search text as
     `open_catalog_search` does today. It no longer opens a `CatalogKind::Search` tab beside folder
     tabs. In the preview it does nothing, as today (`key_map_action`).
  8. **K-Q157:** with the library column hidden or collapsed (`draw_columns`) the switch is not
     drawn, so the View menu gets two items, "Folders" and "Catalog" (new `Command`s in
     `shell.rs`, texts in `shell_text.rs`), the shown one ticked, held as the switch is (point 5),
     not shown with the catalog off, with no default key. They do what the switch does. The
     preview shows no columns, no switch and no menu bar, as it shows no tab row today. A test
     chooses View ▸ Folders with the library column hidden.
  9. The glossary gets the switch ("Folders | Catalog", with the two modes) and the changed meaning
     of Search the Catalog.
- **Tests to add:**
  - in `tabs.rs`: `switch_mode` keeps each mode's tabs and active tab; a folder change reaches a
    folder tab of the hidden mode (`tabs_of_folder_mut`); `titles` lists only the shown mode's
    tabs; `catalog_tab_by_id_mut` finds a hidden tab whose index equals the shown active index;
  - in `main.rs` (the shell's test fixture, through clicks on the drawn switch): with the catalog
    off no switch is drawn; with it on, a click on "Catalog" shows only the Catalog section and
    All Photos; "Folders" brings back the folder tabs as they were (two tabs and the active one);
    a catalog answer for a hidden catalog tab whose index equals the shown active index lands in
    that hidden tab and not in the shown view; switching back to Catalog sends the shown tab a
    follow; the switch does not react while a move is busy; closing the last catalog tab opens All Photos;
    held on Folders with the tooltip while the catalog is held by another window; the mode is
    saved and the next start opens Catalog with All Photos once the catalog has opened; Search
    the Catalog's key in Folders switches to Catalog with the cursor in All Photos' search box and
    the search text carried over; in Catalog, Open Folder switches to Folders (point 4). The tests
    that wait for the catalog's open or a query answer name what they wait for
    (`docs/TESTING.md` §4.8) and their load run of 30 is reported;
  - existing tests that opened a catalog tab beside folder tabs are changed to the switch only
    where K-Q124/K-Q131 change the behaviour; each is named in the report.
- **Not in this task:** Show in Folders and Show in Catalog, a folder opened from outside into a
  catalog tab, an import into Last Import (T611); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts, rule 14 for the switch's look). No new
  dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the load run is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q124, K-Q125, K-Q130, K-Q131, K-Q133); waits for T609 |
| 2026-12-18 | Blocked | Cold read: every all-tab walk named (in `tabs.rs` and `main.rs`); catalog answers found by id, "active" by id; closing the last catalog tab; folder openings and imports switch to Folders until T611; a tooltip while Opening; turning the catalog off keeps the mode; the start's hook named, a command-line folder counts as using the switch; the look settled with the tab row; the preview and a hidden library column (the View menu decided by the owner, K-Q157); waits and load run |
| 2026-12-18 | Blocked | Chain review: T607's Details and T609's follow answers found by id too; a hidden tab never active, the switch makes the shown tab due a follow; the switch held while a delete or move is busy; late answers after the catalog closed dropped |
