# T611. ADR 0030 K9: Show in Folders and Show in Catalog — Blocked: waits for its cold read

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q132: Go to Folder is renamed **Show in Folders**
  (it switches to Folders and opens the folder with the image current), and **Show in Catalog** is
  the other way, for an image in a catalog folder. Chain: T602 → … → T620 → T611 (this task) →
  T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/catalog_text.rs` (two texts), `docs/glossary.md` (the two command names),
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
     text "Show in Folders" (`shell_text.rs`). It switches to Folders (T610's switch function, the
     Catalog tabs kept as they were) **first**, then opens the image's folder there with the image
     current (`open_with_mode`), reusing a folder tab already open on it as today. An image on a
     disk that is not connected keeps today's message (`volume_not_connected_text`).
  2. **K-Q132, Show in Catalog:** a new `Command::ShowInCatalog`, "Show in Catalog", in a folder
     tab's image menu. **Not shown with the catalog off** (K-Q124); `image_context_entries_for_tab`
     gets a flag for "catalog on" beside `in_catalog`. Greyed while the catalog is held (K-Q133).
     Whether the image lies under a catalog root is not checked per frame (`catalog_places()` reads
     the database and the drives): when chosen, the command asks `CatalogPlace`/`connected_root`,
     and an image outside the roots gives a new text in `catalog_text.rs`, "<file name> is not in
     a catalog folder.", on the status line. Inside a root it switches to Catalog and opens the
     folder's catalog tab (`open_catalog_kind` with `CatalogKind::Folder`, reusing one already
     open) and keeps the image as the tab's **pending current** (a field on `CatalogSearch`): a
     reused tab that already lists the image makes it current at once and keeps no pending
     current; otherwise, when the tab's next answer comes, the image becomes current if listed;
     the field is cleared then, when another tab is activated, or when the user starts a query. An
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
    image makes it current at once; outside the roots, the status text and no switch;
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
