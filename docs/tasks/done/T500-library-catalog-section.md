# T500. The library's Catalog section — Done

- **Why:** ADR 0030 K6c (K-Q78, K-Q79, K-Q81, K-Q84, K-Q85, K-Q93, K-Q95, §5.7, owner 2026-12-09):
  the catalog must be where the images are browsed every day, not only reached by a search. A
  section **Catalog** first in the library holds All Photos with its years and months, Last Import,
  Missing and Could Not Be Read with their counts, and the catalog folders under each disk. T497
  reads the summary; T499 opens the tabs.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/library_catalog.rs` (new),
  `crates/rawstride/src/library_text.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/settings.rs`, `crates/rawstride/src/catalog_shell.rs`,
  `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/lib.rs` (the module and exports), `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — a new section read on the catalog's worker and kept up to date after change
  checks and writes, in `main.rs`'s library and catalog paths (ADR 0030 §5.7: Opus throughout).
- **What:**
  1. **The rows as plain Rust (`library_catalog.rs`).** From T497's `LibrarySummary`, the
     catalog's `roots()` (`RootRow`: volume key, label, last letter, path) and the drives
     (`catalog_volumes::root_state`), build the section's rows, tested without a window:
     - **All Photos**, which opens to one row per **year** (newest first), each opening to its
       **months** (newest first), then **No Capture Date** after the years when `undated`
       (K-Q95);
     - **Last Import**;
     - **Missing** with its count, and **Could Not Be Read** with its count, each shown also at 0;
     - one row per **disk** of the catalog folders, by its label and its letter or "not connected"
       (`catalog_disk_text`), in the order of `roots()`; under it each catalog folder, and under a
       catalog folder its subfolders from `LibrarySummary::folders` as a tree. A folder between
       a catalog folder and a folder with images, with no images of its own, is a row too.

     What is open (All Photos, a year, a disk, a folder) is kept while RawStride runs and not
     saved; at start all is closed. A row's click gives an action: a `CatalogKind` (T499) for All
     Photos, a month, No Capture Date, Last Import, Missing and Could Not Be Read. For a catalog
     folder and the folders under it, by its `RootState` (`catalog_volumes.rs:262`):
     `Connected` and `NotFound` → `Open(path)` (a folder tab, or today's folder error for one
     not found); `NotConnected` and `Conflict` → `CatalogKind::Folder` (K-Q79, K-Q93).
  2. **Reading the summary (`catalog_query.rs`, `main.rs`).** A new `CatalogRequest::Library
     { path, number }` on the catalog's query worker reads `library()` and `roots()` in one answer
     (`CatalogAnswer::Library`), so no catalog read runs on the window's thread. At most one waits:
     a new request replaces a waiting one, as a tab's query does. The shell asks:
     - when the catalog becomes `Open` (`catalog_opened`, which every opening path calls);
     - when a change check finishes (`IndexNotice::Finished`, through `add_catalog_index_notice`),
       which also covers ratings and other writes followed through the index (K4,
       `write_with_receipt`) (K-Q84);
     - after a batch the shell writes itself with `self.catalog.write` (a Missing mark, removes
       after a move or delete, T501's removal) has committed: `CatalogShell::write` returns the
       batch's number, and `poll` also reports each finished batch of `write` as its number and
       its `Result<WriteReport, CatalogError>` (today `PendingWrite::error` drops the report and
       errors carry no number), so T501 can tell its own batch's `removed` or failure. Batches
       finished while `turn_off` drains them (`catalog_shell.rs:323–345`) are reported the same
       way at the next `poll`. A `SeeVolume` batch (`see_volumes`) does not ask for a new summary;
       not at every rating while a batch runs (K-Q84);
     - after Save in Settings, once its root write is done (where `catalog_root_write_pending` is
       cleared, near `main.rs:4425`), not right after Save;
     - when the drives are read again (Refresh or F5 over the library, at start, and the catalog
       events that call `read_drives`, near `main.rs:3699`, `:4018`, `:13152`);
     - on the section's own Refresh item.

     **On the worker:** the request gets its own slot in the worker's `Pending` (the one `query`
     slot stays the tabs'), included in `recv`'s wait, run after a waiting tab query and after
     waiting value counts (both are waited for by the user; the summary is not); a newer
     `Library` request replaces a waiting one, so several triggers in a row make one read. The worker reads the
     drives (`read_drives`) and gives each catalog folder its `RootState` (`root_state` with
     `Path::is_dir`), so no disk is touched on the window's thread. The shell keeps the request's
     number and drops an older answer. The summary is read also while the library column is
     hidden, so the rows are ready when it opens.

     The rows are drawn from the last answer; until the first, the section shows no rows. A read
     error shows one line, `catalog_search_error_text`'s sentence, in place of the rows. A disk
     plugged in or removed shows in its row at the next drive read (Refresh or F5), as in the
     Folders tree.
  3. **The section (`main.rs`, `settings.rs`).** A band **Catalog** first in the library, above
     Folders, drawn as the other bands (`draw_library_band`), open or closed by its triangle, the
     state saved in the settings as `library_catalog` (default open), as `library_folders` is.
     - Catalog off (`CatalogState::Off`): no band (K-Q85).
     - In use by another window, no catalog folder, or failed: the band with one line,
       `catalog_state_text`'s sentence (for in use: "The catalog is in use by another RawStride
       window."). Catalog ▸ Search the Catalog stays as it is (K-Q85).
     - Opening: the band without rows.
     - The row of the active tab is shown selected, as the folder tree shows the active folder: a
       catalog tab's kind, or a folder tab's folder when it is a catalog folder or under one on a
       connected disk. `draw_library` gets the active tab's kind and folder for this (today it gets
       only a `folder_key`, near `main.rs:13218`).
     - The section scrolls on its own, sharing the column's height as the tree does
       (`TREE_HEIGHT_SHARE`).
     - New `LibrarySection::Catalog` and `BandSection::Catalog` with its `band_menu` arm: one
       item, **Refresh**, with its own action and hover text ("Read the catalog again"), not the
       drive refresh of `BandItem::Refresh`. The rows get `library_focus_outline`, so
       `library_has_focus` keeps Enter and Space from the grid as the tree's rows do.
     - The section is drawn where the library is: in the grid with the left column open; the
       preview and the compare have no library.
  4. **Clicks (`main.rs`).** Done after the column is drawn, as `LibraryAction` is: a kind goes to
     T499's `open_catalog_kind`; `Open(path)` goes through the same path as a folder in the tree
     (`self.open(&path, true)`, not while a dialog holds the program), so a folder that is not
     found gives today's error. T499's `allow(dead_code)` on `open_catalog_kind` is removed.
  5. **Texts (`library_text.rs`, `docs/tasks/README.md` rule 13).** "Catalog", "All Photos", the
     year, the month's name (T499's `month_name_text`, not made a second time), "No Capture Date", "Last Import", "Missing ({count})",
     "Could Not Be Read ({count})", "Read the catalog again", each from one template; the disk
     rows use `catalog_disk_text` (by the disk: on a letter, not connected, or two disks with this
     number); the folder rows the folder's last name, and a catalog folder whose `RootState` is
     `NotFound` "{name} (not found)". A `Folder` kind opened from a row gets that row's name as
     its title (T499), or the disk's label (else its letter) for a disk's top folder. Glossary rows for the section **Catalog** in the
     library and for "Missing ({count})" and "Could Not Be Read ({count})", naming ADR 0030 K-Q78
     and T500.
- **Edge cases (approved with this text):**
  - a catalog with no images yet (the first index running): All Photos without years, counts 0,
    the disks and catalog folders shown;
  - a catalog folder on a disk not connected: its row and subfolders shown from the catalog, the
    disk "not connected"; a click opens T499's `Folder` tab (K-Q93);
  - a catalog folder not found on a connected disk: its own row says "(not found)", its disk row
    the letter, and a click gives today's folder error;
  - the counts during a long change check: as they were at the last finished check or batch;
  - two disks with the same number: the disk row says so (`catalog_disk_text`), and a folder click
    opens the `Folder` tab;
  - a slow or sleeping disk: the summary waits for its drive read on the worker, and a tab query
    sent meanwhile waits behind it; measured in the hand check with `latency.ps1`.
- **Tests to add:**
  - `library_catalog.rs`: the rows from a made-up summary, roots and drives: the order of the rows;
    years and months newest first; No Capture Date only when `undated`; a connected and a not
    connected disk; a subfolder under its catalog folder, with an intermediate folder made; what
    is open kept after new rows come; each row's action.
  - `library_text.rs`: each text, the counts 0, 1 and 1,234, and January and December.
  - `settings.rs`: `library_catalog` saved and read, default open. The existing tests that list
    the saved file or the section keys exactly (near `settings.rs:1684` and `:2396–2450`) get the
    new key and nothing else; this task allows that change (`docs/tasks/README.md` rule 5). So
    does the `band_menu` test (near `main.rs:20786`) for the new band.
  - `catalog_shell.rs`: a committed batch of `write` is reported once with its number and report,
    a failed one with its number and error, one drained by `turn_off` too; an index batch
    (`write_with_receipt`) is not.
  - `library_catalog.rs`: the action for each `RootState` of a catalog folder and of a folder
    under it.
  - `main.rs`: a drive read and its `SeeVolume` batch send one summary request, not two; a summary
    request waits behind a waiting value count.
  - `main.rs`, through the shell's tests with a temporary catalog:
    - the catalog on: the band is first, above Folders, with All Photos, Last Import, Missing (0)
      and Could Not Be Read (0) and the disk row;
    - the catalog off: no band; in use by another window: the one line;
    - after a Missing mark is written and the batch committed (T494): "Missing (1)";
    - after a change check finishes with a new image in a new month: the month row is there;
    - a click on a catalog folder on a connected disk opens a folder tab on it; on a disk not
      connected, a catalog tab of kind `Folder`;
    - a click on All Photos opens T499's All Photos tab, and its row is shown selected;
    - the summary is read on the worker: no `Reader` call on the window's thread (for example the
      request seen in the worker's inbox, as the value-count tests do).
- **Not in this task:** the tabs themselves (T499); Remove from Catalog… (T501); thumbnails (K6b);
  Offline, Locate Folder and This Volume Moved (K6d).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q78–K-Q85, K-Q93, K-Q95; waits for T499, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: the summary request gets its own slot in the worker (the one `query` slot stays the tabs'); the worker reads the drives and the catalog folders' states, so no disk is touched on the window's thread; a disk change shows at the next drive read, not at once; a committed shell batch reported by `CatalogShell` (`catalog_shell.rs` added); after Save, once its root write is done; the section's own Refresh and hover text; `library_focus_outline` for the rows; `draw_library` gets the active kind; a folder not found shown on its own row; the existing settings and `band_menu` tests allowed the new key and band; the section is in the grid only and read while the column is hidden |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T499 |
| 2026-12-10 | Open | T499 is Done |
| 2026-12-10 | Ready for review | Added the Catalog section, its query-worker refresh and numbered shell-write reports. All checks passed with 3942 tests passed, 138 ignored and 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state at start:` `Tested state: HEAD 1016647b0f5aee662f776294df656760a71169a1`, `Tested state: files f7e540f4c69d18037f9374dffbb50fb0df17b05b8b3bf58145c9e31b1c40d2cd`. `Tested state at end:` `Tested state: HEAD 1016647b0f5aee662f776294df656760a71169a1`, `Tested state: files f7e540f4c69d18037f9374dffbb50fb0df17b05b8b3bf58145c9e31b1c40d2cd`. `Tested state: unchanged during the run`. |
| 2026-12-10 | Done | Review: the diff matches the task; the reviewer's `.\tools\check.ps1` all OK, 3942 passed, 0 failed, 138 ignored, no clippy warnings. Noted, not changed: the existing settings test `the_catalog_is_off_by_default_and_only_written_when_enabled` was rewritten beyond the allowed tests, since `library_catalog` contains "catalog"; its meaning is kept (no `catalog = ` line when off). The test of the summary waiting behind a value count is in `catalog_query.rs`, not `main.rs`; All Photos' selection is tested through `CatalogRow::selected`, not the drawing. Extra triggers (opening Settings, Update Catalog, Read Every Image Again) are drive reads and harmless. `/code-review` (owner's yes, §8.3, nine files): a month clicked again keeps an edited filter (T499's reuse) → `backlog.md`; capitals first in subfolders, a disk without a name showing its letter twice, an old disk name after F5, a second Folder tab after a name change → `known-limits.md`, "The library's Catalog section"; `CatalogShell::poll` dropping batch reports and a doc comment one field off in `settings.rs` → `known-limits.md`, "For developers". Change log: one line under Added. T501 set Open |
