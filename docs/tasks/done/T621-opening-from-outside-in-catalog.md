# T621. ADR 0030 K9: in Catalog, a folder opened from outside opens as a catalog tab — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q128: in Catalog a folder opened from outside
  (File ▸ Open Folder…, File Explorer, a drop) opens as a catalog tab when it lies in a catalog
  folder; otherwise the program switches to Folders and opens it there. K-Q127: the search box
  searches what the tab shows. Chain: T602 → … → T611 → T621 (this task) → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the cold read found contradictions with the code (the start path, now left as
  it is).
- **What:** (find functions by name; line numbers move)
  1. **K-Q128:** in Catalog mode, every way a folder or image is opened from outside while the
     program runs goes through one function before `open_with_mode`: File ▸ Open Folder…
     (`open_folder_dialog`), a drop on the window, and the library's row of a catalog root not
     found (`CatalogRowAction::Open`). The function decides before `folders_open_held`: a catalog
     tab needs no switch and opens at once; only what goes to Folders is queued as today.
     `open_with_mode` itself stays as it is: Show in Folders and the drain of
     `pending_folders_opens` (`follow_library_mode`) call it directly and stay in Folders. A
     folder under a catalog root opens its catalog tab as Show in Catalog does (T611 point 2; an
     image: its folder's tab with the image as pending current, in the preview when an image was
     opened); anything else switches to Folders and opens there as today. In Folders mode nothing
     changes (K-Q124). This replaces T619 point 2 for folders.
  2. **Not changed, the start path** (owner, 2026-12-19, ADR 0030 K-Q128): a folder or image
     RawStride is started with (`run()` calls `open` while the catalog is still `Opening`) opens at
     once in Folders as today, and the saved mode is then not restored (T620);
     `a_folder_opened_before_catalog_opened_is_kept` stays as it is. The new function is not
     used for it.
  3. **K-Q127:** in Catalog mode the search box of a catalog tab searches what the tab shows (All
     Photos the archive, a folder's tab that folder and every folder below it, a month's tab that
     month). This holds already: a folder's tab through `CatalogKind::scope` (`Scope::Folder`), a
     month's tab through its Capture Date row in `meta_filter`, set by `open_catalog_kind_on`; the
     tests below pin it.
- **Tests to add:** in `main.rs`, in `mod search` where the catalog fixture is:
  - in Catalog mode, opening a folder under a root (through the function the dialog and a drop
    use) gives a catalog tab; a folder outside switches to Folders with a folder tab; in Folders
    mode the same two openings give folder tabs;
  - an image opened from outside under a root becomes current in its folder's catalog tab once
    the answer has come (the wait names the query answer);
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
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first). Stopped it, all in the start path: holding `run()`'s path contradicts `a_folder_opened_before_catalog_opened_is_kept`; a catalog opening that ends InUse, Failed or NoFolder would open nothing ("nothing needed" for a second program was wrong); which mode applies at start was unsaid; a held path opened in the active tab could replace it under an open dialog. Also: a month's tab is limited by its Capture Date row, not `CatalogKind::scope`. Not stopping, left to the task agent: an image from outside put in the preview by the function itself (`open_catalog_kind_on` switches a preview to Grid and the answer never enters it); the start test's helpers (`wait_for_catalog_opened`) no longer needed |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030 K-Q128: proposal A, the start path opens at once in Folders as today, not held. Written in (checked against the code by the reviewer: `open_with_mode`, `folders_open_held`, `follow_library_mode`, `pending_folders_opens`): point 1 without the start path, the function deciding before the hold; point 2, the start path not changed; point 3, the month's tab through its Capture Date row; the start test removed; the Model reason. Everything that stopped it was in the removed part; no second cold read |
| 2026-12-19 | Ready for review | Task agent. `open_from_outside` (File ▸ Open Folder…, a drop, the new `LibraryAction::OpenFromOutside` for `CatalogRowAction::Open`) decides before `open`/`folders_open_held`: in Catalog with the catalog open, a folder or image under a connected root opens its folder's catalog tab (`catalog_folder_tab`, now shared with `show_in_catalog`); otherwise `open` as before. An image enters the preview at once when a reused tab lists it, else through `catalog_preview_pending` when its answer has made it current (reset by any `open_catalog_kind_on`); a folder leaves a preview for the contact sheet. `open_with_mode` and the start path unchanged. Four tests in `mod search`; test inventory. check.ps1 all OK: 4846 passed, 0 failed, 151 ignored; no clippy warnings. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 19db3b564c85e374c537f357821c7553f9f127b0`, `Tested state: files bbce1bfdd43f3217fe6ff84d560f29ff8f72d19791afef9037d91685e106b15c`, `Tested state: unchanged during the run` |
| 2026-12-19 | Open | Review: sent back (owner, 2026-12-19). check.ps1 all OK on the same files (`bbce1bf…`), no clippy warnings; scope, tests, §4.8 waits and the test inventory are right. Left, one point: in Catalog, when the folder's catalog tab is open only in the hidden set (K-Q125) while the switch is held (`library_mode_held`), `open_catalog_kind_on` returns without opening and `open_from_outside` neither opens nor queues: the open is lost without a message (before T621 it was queued for Folders), and for an image `open_catalog_from_outside` then selects it in the wrong active tab, may go to the preview, and may set `catalog_preview_pending` to that tab. Fix: in that case `open_from_outside` goes to `open` as before (queued while held), and a test pins it (a catalog folder tab only in the Folders set, a held switch, then the open from outside: queued, nothing selected in the active tab). Not for the task agent: a folder opened from outside as a catalog tab is not recorded in Recent (U4-Q4, "opened in any way"), as Show in Catalog; waits for the owner's decision, the code stays as it is |
| 2026-12-19 | Ready for review | Task agent, the review's point. `open_from_outside` goes to `open` (queued by `folders_open_held`) when the folder's catalog tab is open only in the hidden set while the switch is held: `catalog_kind_only_hidden`, the test `open_catalog_kind_on` already made, now a method used by both (its tab match a free function `is_catalog_kind`, unchanged). New test `an_open_from_outside_of_a_catalog_tab_only_in_folders_is_queued_while_held`: the tab only in the Folders set (asserted), a move holding the switch, an image opened from outside: queued, All Photos still active with its current, no pending current, no waiting preview, no tab added; after the hold the queued open is a folder tab in Folders. Test inventory 2949. Recent not touched (the owner's decision). check.ps1 all OK: 4847 passed, 0 failed, 151 ignored; no clippy warnings. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 19db3b564c85e374c537f357821c7553f9f127b0`, `Tested state: files 78c0e6fcf52869199952b37927090c3dd40226d082f67e366708a3f9ab57268c`, `Tested state: unchanged during the run` |
| 2026-12-19 | Done | Review 2: the review's point done (`catalog_kind_only_hidden`, the new test of a held switch); the refactor of the tab match keeps its behaviour. check.ps1 all OK on the same files (`78c0e6f…`): 4847 passed, 0 failed, 151 ignored; no clippy warnings. Owner, 2026-12-19: a folder opened as a catalog tab is not recorded in Recent, written into ADR 0017 U4-Q4. Change log: the Added line of the Folders \| Catalog switch. No leftovers. T622 waits for its own cold read |
