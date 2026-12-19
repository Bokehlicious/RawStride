# T620. ADR 0030 K9: the mode at start, Search the Catalog, the View menu's Folders and Catalog — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13): K-Q130 (the mode at start), K-Q131 (Search the
  Catalog switches to Catalog) and K-Q157 (the View menu reaches the switch when the library column
  is hidden). T619 drew the switch and its holds. Chain: T602 → … → T619 → T620 (this task) →
  T611 → T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/settings.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/shell.rs`,
  `crates/rawstride/src/shell_text.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the start mode is decided when the catalog's opening settles, on the catalog's
  own thread's answer.
- **What:** (find functions by name; line numbers move)
  1. **K-Q130, the mode at start:** `ShellSettings` gets `library_mode` (default Folders), saved
     with the other shell settings only when the owner chooses a mode: the switch, View ▸ Folders
     or Catalog, Search the Catalog. A switch to Folders the program makes by itself
     (`follow_library_mode`, `open_with_mode`, `open_import`, `close_catalog_mode_tabs`) saves
     nothing, so turning the catalog off keeps `library_mode`. The tabs are made at start as today
     (`Tabs::default()` in the constructor). Only when the catalog opens at the program's start
     (`poll_opening` in `poll_catalog`, once per session; not `catalog_opened` from
     `save_catalog_page` or `start_new_catalog`) and the saved mode is Catalog, the program switches
     to Catalog with All Photos, unless before that: the switch was used, a folder was opened (also
     on the command line; T621 says where it opens), the switch is held (a move, a delete or an
     import), a dialog is open or the preview is shown. In Folders, and with the catalog off, the
     start is as today (owner, 2026-12-19, ADR 0030 K-Q130).
  2. **K-Q131, Search the Catalog:** kept with its key. In Folders it switches to Catalog and does
     what it does in Catalog; in Catalog it puts the cursor in All Photos' search box, opening or
     activating All Photos (`open_catalog_kind`) and carrying over the shown tab's search text as
     `open_catalog_search` does today, only when that text is not empty (an empty one leaves All
     Photos' search as it is). It no longer opens a `CatalogKind::Search` tab beside folder tabs.
     In Folders it is held as the switch is (T619, `library_mode_held`): greyed in the menu and its
     key does nothing. In the preview it does nothing, as today (`key_map_action`).
  3. **K-Q157:** with the library column hidden or collapsed (`draw_columns`) the switch is not
     drawn, so the View menu gets two items, "Folders" and "Catalog" (new `Command`s in
     `shell.rs`, texts in `shell_text.rs`), the shown one ticked, held as the switch is (T619
     point 3), not shown with the catalog off, with no default key. They call T610's switch
     function. The preview shows no columns, no switch and no menu bar, as it shows no tab row
     today.
  4. The glossary gets the changed meaning of Search the Catalog.
- **Tests to add:**
  - in `settings.rs`: `library_mode` is saved and read back, and a settings file without it reads
    as Folders;
  - in `main.rs` (the shell's test fixture): the mode is saved and the next start opens Catalog
    with All Photos once the catalog has opened (the wait names `catalog_opened`); a switch used
    before the catalog opened is kept, and so is a folder opened before it; turning the catalog
    on in Settings with the saved mode Catalog leaves Folders shown; a forced switch to Folders
    (Ctrl+O from Catalog) does not change the saved mode; Search the Catalog's key in Folders switches to Catalog with
    the cursor in All Photos' search box and the search text carried over; View ▸ Folders with the
    library column hidden shows the folder tabs; the two items are not in the menu with the catalog
    off. Waits name what they wait for (`docs/TESTING.md` §4.8);
  - existing tests of Search the Catalog are changed only where K-Q131 changes the behaviour; each
    is named in the report.
- **Not in this task:** Show in Folders and Catalog (T611); a command-line folder's place (T621);
  an import (T622).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T610 (owner, 2026-12-19): T610's points 6–8 and Search the Catalog's part of point 9; their cold read and chain review notes (2026-12-18, in T610's log) stand. Waits for T619 and its own cold read |
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first). Nothing harms files; the files named are enough (`keymap.rs` needs nothing for commands without a key). Written in (checked against the code by the reviewer): point 2, the search text carried over only when not empty, and Search the Catalog held in Folders as the switch is (`library_mode_held`). Three questions to the owner: (1) `catalog_opened` is also called when the catalog is turned on in Settings (`save_catalog_page`) and by `start_new_catalog`, so does the saved mode apply only at the start's own open (`poll_opening` in `poll_catalog`)? (2) what else counts as having used the switch before the catalog opens: a folder opened, a held switch (move, delete, import), an open dialog, the preview? (3) `library_mode` saved only on the owner's own choice (the switch, View > Folders/Catalog, Search the Catalog), never on a forced switch to Folders (`follow_library_mode`, `open_with_mode`, `open_import`, `close_catalog_mode_tabs`)? |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030 K-Q130: the saved mode applies only at the start's own open, not when the catalog is turned on in Settings; a folder opened, a held switch, an open dialog or the preview before the catalog opens keep Folders; the mode is saved only on the owner's own choice, never on a switch the program makes by itself. Point 1 and its tests written in (checked against the code by the reviewer: `poll_catalog`, `start_new_catalog`, `save_catalog_page`, `follow_library_mode`, `open_with_mode`, `open_import`, `close_catalog_mode_tabs`). Cold read 1 found nothing more that stops it; no second cold read |
| 2026-12-19 | Ready for review | Implemented startup mode restoration and explicit mode persistence, Search the Catalog in All Photos, and the View mode items. Added settings and shell tests and updated the glossary and inventory. All checks OK, 4833 passed, 151 ignored by default, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 127f448db8572ef31459e66044c1c5972b617a9b`<br>`Tested state: files 3ee1f458b7380e806257a262f2fd95f4fb9bdf96fb29a5ab15bb83431bbe222c`<br>`Tested state at end:`<br>`Tested state: HEAD 127f448db8572ef31459e66044c1c5972b617a9b`<br>`Tested state: files 3ee1f458b7380e806257a262f2fd95f4fb9bdf96fb29a5ab15bb83431bbe222c`<br>`Tested state: unchanged during the run` |
| 2026-12-19 | Done | Review: the diff matches points 1–4 and ADR 0030 K-Q130, K-Q131 and K-Q157; only the named files changed. The reviewer's `.\tools\check.ps1`: all OK, 4833 passed, 0 failed, 151 ignored, same `Tested state` as the run above, no clippy warnings. The report did not name the changed tests of Search the Catalog; they are: `search_catalog_shortcut_ignores_preview_and_focuses_all_photos_in_catalog`, `repeating_catalog_shortcut_reuses_all_photos_and_preserves_search_text`, `clearing_search_shows_all_photos_again`, `catalog_show_all_drops_the_pending_answer_and_queries_all_photos`, `clearing_a_word_before_its_answer_restores_all_photos`, the pending-key test and the closed-tab test, and the tests that reached a second catalog tab or the folder tab through Search the Catalog or Next/Previous Tab now use the test helper `add_catalog_search_tab` or View ▸ Folders/Catalog. Noted: a held switch, a dialog or the preview counts only while it lasts when the catalog opens, as the point is written; the test of a switch before the catalog opened calls `choose_library_mode`, as the switch is greyed while the catalog opens. Leftover: the unreached `CatalogKind::Search` code to `known-limits.md`, For developers. The glossary's switch row names View ▸ Folders and Catalog; `CHANGELOG.md` under Changed |
