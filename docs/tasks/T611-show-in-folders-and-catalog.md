# T611. ADR 0030 K9: Show in Folders, Show in Catalog, a folder opened from outside, an import — Blocked: waits for T610

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13): the ways between the two modes that T610's switch
  does not cover. K-Q132: Go to Folder is renamed **Show in Folders** (it switches to Folders and
  opens the folder with the image current), and **Show in Catalog** is the other way, for an image
  in a catalog folder. K-Q128: in Catalog a folder opened from outside (File ▸ Open Folder…, File
  Explorer, a drop) opens as a catalog tab when it lies in a catalog folder; otherwise the program
  switches to Folders and opens it there. K-Q129: in Catalog an import into a catalog folder opens
  Last Import; one outside the catalog folders opens in Folders as today. K-Q127: the search box
  searches what the tab shows. Chain: T602 → … → T610 → T611 (this task) → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/catalog_text.rs` (one text), `docs/glossary.md` (the two command names),
  `docs/test-inventory.md`.
- **Model:** Opus — it changes where folders, imports and commands open across the two modes'
  tabs (T610), with the import running on its own thread.
- **Looks like:** the existing image menu (`image_context_menu`, built by
  `image_context_entries_for_tab`), used by the contact sheet, the preview, the Map view's strip
  and the map's pins: Show in Folders where Go to Folder is now (after Show in File Explorer, in a
  catalog tab), Show in Catalog at the same place in a folder tab. Neither has a key or a
  menu-bar item, as Go to Folder today. Nothing new is drawn.
- **What:** (find functions by name; line numbers move)
  1. **K-Q132, Show in Folders:** `Command::GoToFolder` is renamed `Command::ShowInFolders`, its
     text "Show in Folders" (`shell_text.rs`). It switches to Folders (T610's switch, the Catalog
     tabs kept as they were) **first**, then opens the image's folder there with the image current
     (`open_with_mode`), reusing a folder tab already open on it as today. An image on a disk that
     is not connected keeps today's message (`volume_not_connected_text`).
  2. **K-Q132, Show in Catalog:** a new `Command::ShowInCatalog`, "Show in Catalog", in a folder
     tab's image menu. **Not shown with the catalog off** (K-Q124: as with the catalog off);
     `image_context_entries_for_tab` gets a flag for "catalog on" beside `in_catalog`. Greyed while
     the catalog is held (K-Q133). Whether the image lies under a catalog root is not checked per
     frame (`catalog_places()` reads the database and the drives): when chosen, the command asks
     `CatalogPlace`/`connected_root`, and an image outside the roots gives a new text in
     `catalog_text.rs`, "<file name> is not in a catalog folder.", on the status line. Inside a
     root it switches to Catalog and opens the folder's catalog tab (`open_catalog_kind` with
     `CatalogKind::Folder`, reusing one already open) and keeps the image as the tab's **pending
     current** (a field on `CatalogSearch`): a reused tab that already lists the image makes it
     current at once and keeps no pending current; otherwise, when the tab's next answer comes, the image becomes
     current if listed; the field is cleared then, when another tab is activated, or when the user
     starts a query. An image not (yet) in the catalog leaves the tab on its first image, with the
     same text in the status line as "not in a catalog folder" would not fit; use "<file name> is
     not in the catalog yet." (a second text in `catalog_text.rs`).
  3. **K-Q128:** in Catalog mode, every way a folder or image is opened from outside goes through
     one function before `open_with_mode`: File ▸ Open Folder… (`open_folder_dialog`), a drop on
     the window, the library's row of a catalog root not found (`CatalogRowAction::Open`), and a
     path from the command line at start (`run()` calls `open` while the catalog is still
     `Opening`: the path is held until the catalog's state is settled, then opened by this rule if
     the mode is Catalog; it counts as using the switch, T610 point 6). A folder under a catalog
     root opens its catalog tab as in point 2 (an image: its folder's tab with the image as pending
     current, in the preview when an image was opened); anything else switches to Folders and
     opens there as today. In Folders mode nothing changes (K-Q124). A second program started from
     File Explorer while one runs finds the catalog held and runs in Folders (K-Q133); nothing is
     needed for it. This replaces T610 point 4 for folders.
  4. **K-Q129:** in Catalog mode the choice is made at the import's first `Placed` event, beside
     `import_catalog_place`, from the form's destination: if it lies under a catalog root, the
     Last Import catalog tab is opened (or reused) then, after the first hand-over has written
     `AddToLastImport` (so it does not show the previous import), and T609's following fills it;
     no folder tabs are opened (`open_import_folder` is not called), but folder tabs of the hidden
     Folders set on those folders are still filled (`fill_import_tabs`). Otherwise the program
     switches to Folders and the import goes on as today. In Folders mode the import is as today.
     This replaces T610 point 4 for imports.
  5. **K-Q127:** in Catalog mode the search box of a catalog tab searches that tab's scope (All
     Photos the archive, a folder's tab that folder and every folder below it, a month's tab that
     month). This holds already through `CatalogKind::scope`; the tests below pin it.
  6. The glossary's row "Go to Folder" becomes "Show in Folders" (K-Q132), and "Show in Catalog" is
     added. `CHANGELOG.md`'s older lines stay as history.
- **Tests to add:**
  - in `shell.rs`: `only_catalog_image_menus_offer_go_to_folder` becomes a test that a catalog
    tab's menu has Show in Folders, a folder tab's menu has Show in Catalog at the same place with
    the catalog on, and neither with the catalog off (its old assertion that the two menus differ
    by one item changes, K-Q132);
  - in `main.rs`, in `mod search` where the catalog fixture is:
    - Show in Folders from a catalog tab's image menu switches to Folders with the image current in
      its folder tab; switching back shows the catalog tab as left (K-Q125);
    - Show in Catalog from a folder tab under a catalog root switches to Catalog with the image
      current in the folder's catalog tab once its answer has come (the wait names the query
      answer, `wait_for_answer`); outside the roots, the status text and no switch;
    - in Catalog mode, opening a folder under a root (through the function the dialog and a drop
      use) gives a catalog tab; a folder outside switches to Folders with a folder tab; in Folders
      mode the same two openings give folder tabs;
    - a path given at start with the saved mode Catalog opens by K-Q128 once the catalog has
      opened (the wait names `catalog_opened`);
    - in Catalog mode, an import into a catalog folder opens Last Import after the first
      hand-over and lists the imported images; one outside switches to Folders (with the import
      fixture the existing import tests use; a test on the import's own thread waits for its Done
      event and the catalog writes, `wait_for_writes`);
    - a search typed in a folder's catalog tab finds an image in a subfolder and none outside it;
      in a month's tab none from another month.
  - The other tests of Go to Folder (`go_to_folder_from_grid_and_preview_opens_or_reuses_the_folder_tab`,
    `offline_paths_keep_their_positions_and_do_not_open_or_read_their_folder`,
    `explorer_folder_and_metadata_refuse_an_offline_current_image`,
    `catalog_cells_paint_stored_edit_marks_without_reading_disk_only_edits`) use the new name, their
    assertions changed only where K-Q132 changes the behaviour (the switch to Folders); say which.
  - Every test above that waits on a worker or the import's thread names what it waits for
    (`docs/TESTING.md` §4.8); the load run of 30 is reported.
- **Not in this task:** Delete Rejected in a catalog tab (T613); renaming and moving folders in the
  catalog tree (ADR 0035 FO4a).
- **Rules:** `docs/tasks/README.md` (rule 13 for the texts; the glossary). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the load run is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q127–K-Q129, K-Q132); waits for T610 |
| 2026-12-18 | Blocked | Cold read: Show in Catalog not shown with the catalog off, checked when chosen, a pending current image; Show in Folders switches first; every opening route named, the command line held until the catalog settles; the import decided at the first `Placed`, Last Import after the first hand-over, hidden folder tabs still filled; `keymap.rs` dropped (no key action); the tests' places and the four other Go to Folder tests named; waits and load run |
| 2026-12-18 | Blocked | Chain review: a reused tab that already lists the image makes it current at once |
