# T621. ADR 0030 K9: in Catalog, a folder opened from outside opens as a catalog tab — Blocked: waits for its cold read

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q128: in Catalog a folder opened from outside
  (File ▸ Open Folder…, File Explorer, a drop) opens as a catalog tab when it lies in a catalog
  folder; otherwise the program switches to Folders and opens it there. K-Q127: the search box
  searches what the tab shows. Chain: T602 → … → T611 → T621 (this task) → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a path from the command line is held until the catalog's opening settles, on
  the catalog's own thread's answer.
- **What:** (find functions by name; line numbers move)
  1. **K-Q128:** in Catalog mode, every way a folder or image is opened from outside goes through
     one function before `open_with_mode`: File ▸ Open Folder… (`open_folder_dialog`), a drop on
     the window, the library's row of a catalog root not found (`CatalogRowAction::Open`), and a
     path from the command line at start (`run()` calls `open` while the catalog is still
     `Opening`: the path is held until the catalog's state is settled, then opened by this rule if
     the mode is Catalog; it counts as using the switch, T620 point 1). A folder under a catalog
     root opens its catalog tab as Show in Catalog does (T611 point 2; an image: its folder's tab
     with the image as pending current, in the preview when an image was opened); anything else
     switches to Folders and opens there as today. In Folders mode nothing changes (K-Q124). A
     second program started from File Explorer while one runs finds the catalog held and runs in
     Folders (K-Q133); nothing is needed for it. This replaces T619 point 2 for folders.
  2. **K-Q127:** in Catalog mode the search box of a catalog tab searches that tab's scope (All
     Photos the archive, a folder's tab that folder and every folder below it, a month's tab that
     month). This holds already through `CatalogKind::scope`; the tests below pin it.
- **Tests to add:** in `main.rs`, in `mod search` where the catalog fixture is:
  - in Catalog mode, opening a folder under a root (through the function the dialog and a drop
    use) gives a catalog tab; a folder outside switches to Folders with a folder tab; in Folders
    mode the same two openings give folder tabs;
  - an image opened from outside under a root becomes current in its folder's catalog tab once
    the answer has come (the wait names the query answer);
  - a path given at start with the saved mode Catalog opens by K-Q128 once the catalog has opened
    (the wait names `catalog_opened`);
  - a search typed in a folder's catalog tab finds an image in a subfolder and none outside it; in
    a month's tab none from another month.
  - Every test that waits on a worker names what it waits for (`docs/TESTING.md` §4.8).
- **Not in this task:** an import (T622); Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T611 (owner, 2026-12-19): T611's points 3 and 5; their cold read notes (2026-12-18, in T611's log) stand. Waits for T611 and its own cold read |
| 2026-12-19 | Blocked | T611 done; waits for its own cold read |
