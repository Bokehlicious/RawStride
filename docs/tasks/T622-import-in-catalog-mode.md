# T622. ADR 0030 K9: in Catalog, an import into a catalog folder opens Last Import — Open

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q129: in Catalog an import into a catalog folder
  opens Last Import; one outside the catalog folders opens in Folders as today. Chain: T602 → … →
  T621 → T622 (this task) → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the import runs on its own thread, and the choice is made on its events while
  the catalog's writes and T609's following fill the tab.
- **What:** (find functions by name; line numbers move; the owner's decisions of 2026-12-19 are
  in ADR 0030 K-Q129)
  1. **The dialog in Catalog:** `open_import` neither switches to Folders nor queues
     (`folders_open_held`, `FoldersOpen::Import`) in Catalog mode: the import dialog opens in
     Catalog however it is started (the Import command and key, Tasks ▸ Show Import), as it does
     in Folders. This replaces T619 point 2 for imports.
  2. **The choice, at the first `Placed`** (`import_shot_placed`, before `import_placed`): in
     Catalog mode the import stays in Catalog only when all hold: the destination lies inside a
     connected catalog folder (`import_catalog` is set by `import_catalog_place`; a destination in
     a folder not connected, or above a catalog folder, does not count), `begin_catalog_import`
     has written `BeginImport` without an error, and Last Import is not open only in the hidden
     Folders set (the switch is held during an import, so `open_catalog_kind_on` could not show
     it). Otherwise the program switches to Folders at that `Placed` and the import goes on as
     today. In Folders mode everything is as today.
  3. **Staying in Catalog:** no folder tab is opened for the import (`import_placed` does not
     call `open_import_folder`; `index_of_folder` sees only the shown set), but folder tabs of
     the hidden Folders set on its folders are still filled (`fill_import_tabs`). The Last Import
     catalog tab is opened (or reused) when the catalog's write result for that `BeginImport`'s
     number has come back Ok, beside the other write results matched by number; so it never
     shows the previous import, and T609's following fills it as the images are written. The
     result, Ok or error, may come after the import's `Done`, which clears `import_catalog`
     (`import_ended`): the number waiting for it is kept apart from `import_catalog` until its
     result has come; an Ok result opens Last Import only while Catalog is still shown. If that
     result is an error, the program stays in Catalog and
     Last Import is not opened; the catalog's write error shows in Tasks as today, and the images
     stay in their folders (owner, 2026-12-19). A refusal at once (`begin_catalog_import` returns
     None) is point 2: Folders.
- **Tests to add:** in `main.rs`, with the catalog import fixture (`import_for_real`). It imports
  into `Photos` with the folder template `a/b`, so the images land in `Photos\a\b`, and it calls
  `photos()` and starts the worker itself: the fixture may be changed so a test can choose the
  destination and prepare the window after `photos()` and before the worker starts (the mode
  shown, a folder tab, a Last Import tab), its current callers unchanged. In the fixture the
  `BeginImport` result always comes after `Done`: `import_for_real` polls only the import
  worker until `Done`, and `finish()` polls the catalog's writes.
  - in Catalog mode, an import into a catalog folder stays in Catalog, opens Last Import, which
    lists the imported images once the follow has answered; no folder tab is opened, and a
    folder tab of the hidden Folders set on `Photos\a\b` (created before the import) is filled;
  - one into a folder outside the catalog folders switches to Folders and opens as today;
  - in Catalog mode with Last Import open only in the Folders set, the import switches to
    Folders and opens as today;
  - in Folders mode an import is as today.
  - Changed by the owner's decision: the import half of
    `opening_a_folder_or_import_from_catalog_first_shows_folders` now asserts that in Catalog,
    while a move holds the switch, Import opens the dialog at once and the mode stays Catalog;
    its folder half stays as it is.
  - A test on the import's own thread waits for the import's Done event (`import_for_real`,
    then `finish()`, which opens Last Import while it polls the catalog's writes) and then runs
    frames until the follow answer, named, with `catalog_follow_interval` at zero
    (`docs/TESTING.md` §4.8).
- **Not in this task:** Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T611 (owner, 2026-12-19): T611's point 4; its cold read notes (2026-12-18, in T611's log) stand. Waits for T621 and its own cold read |
| 2026-12-19 | Blocked | T621 done; waits for its own cold read |
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first). Stopped it: (1) `open_import` switches to Folders, or queues `FoldersOpen::Import` while held, before the dialog shows, so no import runs in Catalog mode, and the task does not say to change it nor names `opening_a_folder_or_import_from_catalog_first_shows_folders`, whose import half would change; (2) "after the first hand-over has written `AddToLastImport`" has no signal in `main.rs` (`take_images_committed` is a bool for any records batch), whereas `BeginImport` (`begin_catalog_import`) goes through the same writer queue and its commit can be followed; a failed `BeginImport` leaves the previous import in Last Import; (3) `open_catalog_kind_on` opens nothing while held when Last Import is open only in the hidden set, and the switch is held for the whole import. Needs the owner: these three, and a destination under a root not connected or above a root. Not stopping, left to the review: the tests wait with `import_for_real`/`finish()` and the follow answer, not `wait_for_writes` (another fixture, XMP writes); `import_placed` reaches `open_import_folder` through `index_of_folder` of the shown set only |
| 2026-12-19 | Blocked | Owner, 2026-12-19, recorded in ADR 0030 K-Q129: the four proposals (the dialog opens in Catalog; Last Import once `BeginImport` is confirmed, else Folders; Folders when Last Import is only in the Folders set; Last Import only for a destination inside a connected catalog folder). Written in (checked against the code by the reviewer: `open_import` and its four callers, `import_shot_placed`, `begin_catalog_import`, `catalog.write` numbers in `poll_catalog`, `import_placed`, `import_for_real`/`finish()`): points 1–3, the tests with the changed import half of `opening_a_folder_or_import_from_catalog_first_shows_folders`, the waits. Waits for cold read 2 |
| 2026-12-19 | Blocked | Cold read 2. Points 1–2 and the write result of point 3 hold against the code (`import_shot_placed`, `catalog_shell` write numbers through `poll_catalog`, `show_library_mode` not held, T609 following fills Last Import). Stopped it: (1) the test of a filled hidden Folders tab cannot pass as written: `import_for_real` places the images in `Photos\a\b` (folder template `a/b`), so a tab on the destination `Photos` is never filled; (2) a test cannot put the window in Catalog before the import, since `import_for_real` calls `photos()` (`create_dir(..).unwrap()`) and starts the worker itself, so the fixture must change; (3) needs the owner: the fallback on a failed `BeginImport` result is not "as today": folders placed before it are `Closed` (`placed_tabs`), `import_destination` is the base folder, not the images' folder, and the result can come after `Done` has cleared `import_tabs`. Also: the follow answer needs frames after `finish()` with `catalog_follow_interval` at zero. Second cold read stopped it: written again from the start or split (reviewing.md §12 point 4), after the owner's answer |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030 K-Q129: a confirmation of `BeginImport` that fails later keeps the program in Catalog without Last Import, the write error in Tasks as today; a refusal at once goes to Folders. The owner chose to correct this text, not to write it again, and to set it Open without a third cold read. Written in (checked against the code by the reviewer: `import_for_real` and its three callers, `photos()`, `finish()` polling `poll_catalog`): point 3's failure; the fixture may change for the mode and the destination; the hidden Folders tab on `Photos\a\b`; frames after `finish()` until the follow answer |
| 2026-12-19 | Open | Reviewer, after the owner's objection, read the code behind each claim of the text (not only the names): `poll_import_worker` (Done clears `import_destination`, then `import_ended` clears `import_catalog` and so the waiting number), `import_shot_placed`, `begin_catalog_import` (the write number thrown away today), `tabs_of_folder_mut` (both sets), `import_for_real` (polls only the import worker; `finish()` polls `poll_catalog`). Corrected: the `BeginImport` result may come after `Done` (in the fixture always), so its number is kept apart from `import_catalog`, and Last Import opens only while Catalog is shown; the fixture may prepare the window after `photos()` and before the worker starts |
