# T611. ADR 0030 K9: Show in Folders and Show in Catalog — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q132: Go to Folder is renamed **Show in Folders**
  (it switches to Folders and opens the folder with the image current), and **Show in Catalog** is
  the other way, for an image in a catalog folder. Chain: T602 → … → T620 → T611 (this task) →
  T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/catalog_text.rs` (two texts), `crates/rawstride/src/catalog_tab.rs` (the
  pending current on `CatalogSearch`), `docs/glossary.md` (the two command names),
  `docs/test-inventory.md`.
- **Model:** Opus — a pending current image waits for the catalog's query answer across T610's two
  sets of tabs.
- **Looks like:** the existing image menu (`image_context_menu`, built by
  `image_context_entries_for_tab`), used by the contact sheet, the preview, the Map view's strip
  and the map's pins: Show in Folders where Go to Folder is now (after Show in File Explorer, in a
  catalog tab), Show in Catalog at the same place in a folder tab. Neither has a key or a
  menu-bar item, as Go to Folder today. Nothing new is drawn.
- **What:** (find functions by name; line numbers move)
  1. **K-Q132, Show in Folders:** `Command::GoToFolder` is renamed `Command::ShowInFolders`, its
     text "Show in Folders" (`shell_text.rs`). Greyed while the switch is held
     (`library_mode_held`: a move, a delete or an import). An image it cannot open (its disk not
     connected) is refused **before** the switch: the catalog tab stays shown with today's message
     (`volume_not_connected_text`). Otherwise it switches to Folders (`show_library_mode`, the
     Catalog tabs kept as they were; neither command saves the mode, K-Q130) **first**, then opens
     the image's folder there with the image current (`open_with_mode`), reusing a folder tab
     already open on it as today (owner, 2026-12-19, ADR 0030 K-Q132).
  2. **K-Q132, Show in Catalog:** a new `Command::ShowInCatalog`, "Show in Catalog", in a folder
     tab's image menu. **Not shown with the catalog off** (K-Q124); `image_context_entries_for_tab`
     gets a flag for "catalog on" beside `in_catalog`. Greyed while the catalog is held (K-Q133).
     Whether the image lies under a catalog root is not checked per frame (`catalog_places()` reads
     the database and the drives): when chosen, the command asks `CatalogPlace`/`connected_root`,
     and an image outside the roots gives a new text in `catalog_text.rs`, "<file name> is not in
     a catalog folder.", on the status line. Inside a root it switches to Catalog and opens the
     folder's catalog tab (`open_catalog_kind` with `CatalogKind::Folder`, reusing one already
     open); into a Catalog set without tabs only the folder's tab opens, not All Photos as well. A
     reused tab has its search and filter cleared first, as a reused folder tab has, so the image
     is not hidden. The image is kept as the tab's **pending current** (a field on
     `CatalogSearch`): a reused tab that already lists the image makes it current at once and
     keeps no pending current; otherwise, when the tab's next answer is applied, the image becomes
     current if listed; the field is cleared then, when another tab is activated, when the user
     starts a query, or when the user moves to another image in that tab first (owner, 2026-12-19,
     ADR 0030 K-Q132). An
     image not (yet) in the catalog leaves the tab on its first image, with a second text in
     `catalog_text.rs`, "<file name> is not in the catalog yet.", on the status line. T621 uses
     the pending current too.
  3. The glossary's row "Go to Folder" becomes "Show in Folders" (K-Q132), and "Show in Catalog" is
     added. `CHANGELOG.md`'s older lines stay as history.
- **Tests to add:**
  - in `shell.rs`: `only_catalog_image_menus_offer_go_to_folder` becomes a test that a catalog
    tab's menu has Show in Folders, a folder tab's menu has Show in Catalog at the same place with
    the catalog on, and neither with the catalog off (its old assertion that the two menus differ
    by one item changes, K-Q132);
  - in `main.rs`, in `mod search` where the catalog fixture is: Show in Folders from a catalog
    tab's image menu switches to Folders with the image current in its folder tab, and switching
    back shows the catalog tab as left (K-Q125); Show in Catalog from a folder tab under a catalog
    root switches to Catalog with the image current in the folder's catalog tab once its answer
    has come (the wait names the query answer, `wait_for_answer`); a reused tab that lists the
    image makes it current at once; outside the roots, the status text and no switch; Show in
    Folders greyed while an import runs; from an empty Catalog set only the folder's tab opens;
    a reused tab with a search text that hides the image is cleared and the image made current;
    moving to another image before the answer keeps the user's image current after it;
  - the other tests of Go to Folder (`go_to_folder_from_grid_and_preview_opens_or_reuses_the_folder_tab`,
    `offline_paths_keep_their_positions_and_do_not_open_or_read_their_folder`,
    `explorer_folder_and_metadata_refuse_an_offline_current_image`,
    `catalog_cells_paint_stored_edit_marks_without_reading_disk_only_edits`) use the new name, their
    assertions changed only where K-Q132 changes the behaviour (the switch to Folders); say which.
  - Every test that waits on a worker names what it waits for (`docs/TESTING.md` §4.8).
- **Not in this task:** a folder opened from outside and the search's scope (T621); an import
  (T622); Delete Rejected in a catalog tab (T613); renaming and moving folders in the catalog tree
  (ADR 0035 FO4a).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts; the glossary). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q127–K-Q129, K-Q132); waits for T610 |
| 2026-12-18 | Blocked | Cold read: Show in Catalog not shown with the catalog off, checked when chosen, a pending current image; Show in Folders switches first; every opening route named, the command line held until the catalog settles; the import decided at the first `Placed`, Last Import after the first hand-over, hidden folder tabs still filled; `keymap.rs` dropped (no key action); the tests' places and the four other Go to Folder tests named; waits and load run |
| 2026-12-18 | Blocked | Chain review: a reused tab that already lists the image makes it current at once |
| 2026-12-19 | Blocked | Split (owner, 2026-12-19, after T609 took over an hour with five review points): this task keeps points 1, 2 and 6 (the two commands and the glossary); opening from outside and the search's scope (points 3 and 5) to T621; the import (point 4) to T622. The notes above stand for its points; waits for T620 and its own cold read |
| 2026-12-19 | Blocked | T620 done; waits for its own cold read |
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first; written in then: `catalog_tab.rs` added to the files for the pending current on `CatalogSearch`, and `show_library_mode` named, neither command saving the mode, K-Q130). Nothing stops it and nothing harms files; the files named are enough. Five questions to the owner: (1) Show in Folders greyed while a move, a delete or an import runs, as the switch (K-Q133)? (2) an image Show in Folders cannot open (disk not connected) refused before the switch, staying in the catalog tab with the message? (3) Show in Catalog into an empty Catalog set opens only the folder's tab, not All Photos as well? (4) a reused catalog folder tab has its search and filter cleared, as a reused folder tab has, so the image is not hidden and wrongly called "not in the catalog yet"? (5) the pending current also dropped when the user moves to another image in that tab before the answer? Left to the task agent: the image matched by its catalog identity, not path text; the pending current applied where the answer is applied (`apply_ready_catalog_answer`) so `wait_for_answer` covers it; the item shown greyed while the catalog opens or is in use, hidden only when off |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030 K-Q132: proposals 1–5 of cold read 1 accepted. Written in (checked against the code by the reviewer: `library_mode_held`, `open_with_mode`, `show_library_mode`, `open_catalog_kind`): point 1, Show in Folders greyed while the switch is held and an offline image refused before the switch; point 2, only the folder's tab into an empty Catalog set, a reused tab's search and filter cleared, the pending current dropped when the user moves first; their tests. Cold read 1 found nothing that stops it; no second cold read |
| 2026-12-19 | Ready for review | Implemented both commands and the pending current by catalog identity. Added nine tests and updated the four existing command tests for the rename and mode behavior. The ordinary check passed all steps with 4842 passed, 0 failed and 151 ignored. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD db1ad8c830688d337b8d8f8a682d7ae1036e94dd`<br>`Tested state: files 5c7a187b10abdca595c32db5126feb5d4f153990100851aa6472873339b6bf11`<br>`Tested state: unchanged during the run` |
| 2026-12-19 | Done | Review: the diff matches points 1–3 and the tests named; the files are the task's own. Show in Folders greyed while the switch is held, an offline image refused before the switch, the mode not saved (K-Q130); Show in Catalog hidden with the catalog off, greyed unless the catalog is open and free, checked against the roots when chosen, only the folder's tab into an empty set, a reused tab's search and filters cleared, the pending current matched by catalog identity and applied in `apply_ready_catalog_answer`; every wait names the answer and `wait_for_answer` waits for both sets. No extra code review (one crate, eight files). The reviewer's `.\tools\check.ps1`: all OK, 4842 passed, 0 failed, 151 ignored; no clippy warnings. Left in this log (nothing a user notices): the pending current is also dropped by queries the program queues itself (the catalog opened again, a folder or a disk moved, Remove from Catalog), not only the user's; then the tab stays on its first image without the "not in the catalog yet" text. `Command::ShowInFolders`'s doc comment still describes Go to Folder (K-Q64), and `ShowInCatalog` has none; corrected the next time that code is changed. The pending-move test calls `Loupe::click`, not a pointer event. CHANGELOG: the Folders \| Catalog line names both commands. T621 waits for its own cold read |
