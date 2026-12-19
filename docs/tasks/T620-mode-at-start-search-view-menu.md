# T620. ADR 0030 K9: the mode at start, Search the Catalog, the View menu's Folders and Catalog — Blocked: waits for its cold read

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
  1. **K-Q130, the mode at start:** `ShellSettings` gets `library_mode` (default Folders, saved
     with the other shell settings when the mode changes). The tabs are made at start as today
     (`Tabs::default()` in the constructor); when the catalog opens (`poll_opening` →
     `catalog_opened`) with the saved mode Catalog, the program switches to Catalog with All Photos,
     unless the owner has used the switch meanwhile or a folder was given on the command line (that
     counts as using it; T621 says where it opens). In Folders, and with the catalog off, the start
     is as today. Turning the catalog off in Settings keeps `library_mode`, so the next time the
     catalog is on and opens, this point applies.
  2. **K-Q131, Search the Catalog:** kept with its key. In Folders it switches to Catalog and does
     what it does in Catalog; in Catalog it puts the cursor in All Photos' search box, opening or
     activating All Photos (`open_catalog_kind`) and carrying over the shown tab's search text as
     `open_catalog_search` does today. It no longer opens a `CatalogKind::Search` tab beside folder
     tabs. In the preview it does nothing, as today (`key_map_action`).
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
    before the catalog opened is kept; Search the Catalog's key in Folders switches to Catalog with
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
