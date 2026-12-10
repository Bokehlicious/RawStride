# T508. Catalog: a click on a catalog folder opens a catalog tab on every disk — Done

- **Why:** at K6c's hand check (2026-12-10) the owner decided that a click on a catalog folder
  opens a catalog tab of the folder and every folder below it, on a connected disk and on one not
  connected alike (ADR 0030 K-Q97, owner, 2026-12-10; it changes K-Q79). Today a folder on a
  connected disk opens an ordinary folder tab (`CatalogRowAction::Open`, `library_catalog.rs`
  near `:263`). T507 widens the folder's catalog scope.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/library_catalog.rs`,
  `crates/rawstride/src/main.rs` (tests only), `docs/test-inventory.md`.
- **Model:** Opus — the cold read found gaps in the tests (`reviewing.md` §6); one layer (the
  library's rows), the function named.
- **Looks like:** the Catalog section's rows as T503 drew them (`draw_catalog_rows`), unchanged.
- **What:**
  1. **A connected folder's row opens its catalog tab (`library_catalog.rs`).** In `folder_row`
     (near `:249`), a folder in `RootState::Connected(_)` gets
     `CatalogRowAction::Catalog(CatalogKind::Folder { volume_key, folder: path, name: text })`,
     as a folder on a disk not connected does today. `RootState::NotConnected` and
     `RootState::Conflict(_)` are unchanged. `RootState::NotFound(letter)` (a catalog folder not
     found on its connected disk) keeps `CatalogRowAction::Open(folder_on_letter(…))`, so its
     click still gives today's folder error.
  2. **Selection (`CatalogRow::selected`, near `:56`):** the code is unchanged; a folder row is
     selected when the active tab is its `CatalogKind::Folder`, which now holds for connected
     folders too. What the user sees changes: an ordinary folder tab of a connected catalog
     folder (from the Folders section or Go to Folder) no longer marks the catalog row as
     selected, since the row's action is no longer `Open` (the `Open` arm near `:68–70` stays for
     `NotFound`). This follows from K-Q97 and is accepted.
  3. Nothing else changes: the rows' texts, order and drawing, the disk rows (a click opens and
     closes their folders), and the folder tab reached from the Folders section or the catalog
     tab's Go to Folder.
- **Tests (`library_catalog.rs`, changed by this task, owner's decision ADR 0030 K-Q97):**
  - the first test's `open` closure (near `:384`, used for the `local` volume's rows) is removed
    and its uses expect `CatalogRowAction::Catalog(CatalogKind::Folder { volume_key: "local",
    folder, name })`, through a closure like `archived` (near `:385`, which is fixed to
    `"remote"`) taking the volume key (no unused closure left: clippy);
  - in the `drives.len() == 1` case (near `:493–494`), which covers both a connected root
    (`exists = true`, near `:470`) and a not-found one (`exists = false`, near `:471–476`), the
    expected action branches on `exists`: `Catalog(CatalogKind::Folder { … })` when it exists,
    `Open(folder_on_letter('D', path))` when not.
- **Tests (`main.rs`, changed by this task, owner's decision ADR 0030 K-Q97):**
  `a_connected_catalog_folder_opens_and_selects_a_regular_folder_tab` (near `:25989`) asserts
  the old behaviour. Rename it
  `a_connected_catalog_folder_opens_and_selects_its_catalog_tab`, and assert, after the same
  click on "Photos": the active tab is a catalog tab of
  `CatalogKind::Folder { volume_key: place.volume_key, folder: place.path, name: "Photos" }`, and
  the "Photos" row is shown selected (`row.selected(Some(&tab.kind), None)` in place of
  `selected(None, Some(folder))`, near `:26017`).
  A new, separate test with the same fixture: before the click, a copy of the test's `a.jpg` in a
  folder below `Photos` (made as `photos()` makes its image, near `:26139`), then
  `run_command(&ctx, Command::UpdateCatalog)` and `finish()` (as near `:26027–26031`; `store`
  alone does not read the images); after the click, an `until` loop over
  `send_catalog_queries`/`poll_catalog_queries` (as near `:26036–26047`) until the tab's files
  hold that image and `Photos`' own image.
- **Not in this task:** a right-click menu on catalog rows; the catalog's scope (T507).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency. No text the user
  sees changes.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked: waits for T507 | Added from K6c's hand check (owner, 2026-12-10: a click on a catalog folder opens a catalog tab of it and the folders below, on every disk; ADR 0030 K-Q97) |
| 2026-12-10 | Blocked: waits for T507 | Cold read: the `NotFound` case is already in the `drives.len() == 1` test, which now branches on `exists`; the `open` closure goes (clippy); the new test reads the catalog with Update Catalog and polls the queries; the selection check uses the tab's kind; a folder tab of a connected catalog folder no longer marks the catalog row (accepted, follows from K-Q97). Only `:25989` expects a folder tab. A not-found folder keeps today's folder error (owner, 2026-12-10, written into K-Q97) |
| 2026-12-10 | Open | T507 Done |
| 2026-12-10 | Ready for review | Review: the agent left the code and tests but no status or log row of its own (rule 9); it ran at the same time as T509 (different functions). `folder_row` gives a connected folder `CatalogRowAction::Catalog`, `NotFound` keeps `Open`; `selected` unchanged. Tests as the task says: the `open` closure gone and `archived` made `folder(volume_key, …)`; the one-drive case branches on `exists`; the `main.rs` test renamed, asserting the catalog tab's kind and the row selected by it (and not by the folder); the new test finds the image in `Photos\Day` and `Photos`' own. `docs/test-inventory.md`: the reviewer corrected the prerequisites (the two T508 shell tests need a drive with a volume key; T509's settings tests do not). `.\tools\check.ps1` by the reviewer, all OK: 3982 passed, 138 ignored, no clippy warnings. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 1f9af0e280777102c2f53798f9049fa6c6474a9e`<br>`Tested state: files 8c81cccd86fff0713968c3929e2439fb917722380f9293aa451006e4ee4d227d`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Done | Committed. `CHANGELOG.md`: one line under Added. Leftovers: none. K6c awaits the owner's hand check (`plans/`) |
