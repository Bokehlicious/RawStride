# T464. Catalog: the index in the window, the Catalog menu, the Tasks row and the counts (ADR 0030 K3e) — Done

- **Why:** ADR 0030 §5.3: the change check runs at each start, after Save has added a catalog
  folder, and on Update Catalog (K-Q32); a Catalog menu holds Update Catalog and Read Every Image
  Again… (K-Q39); the Tasks list shows the progress with Pause and Resume, and the status line a
  short form only while it runs (K-Q34, §3.7); read errors, disks gone and folders not read reach
  the Tasks list (K-Q35, K-Q36); the page Catalog shows the counts per catalog folder (K-Q41) and
  greys its list while a roots error is shown (K-Q40, `known-limits.md` "The catalog's
  folders"). This task wires T463's `CatalogIndex` into the window. Fifth of six tasks: T460 →
  T461 → T462 → T463 → T464 → T465.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/src/shell.rs` (the menu, the two commands, and the menu-count test of
    point 3);
  - `crates/rawstride/src/shell_text.rs` (the menu's and the commands' names, and the two menu
    order tests of point 3);
  - `crates/rawstride/src/catalog_shell.rs` (`root_counts`, point 8);
  - `crates/rawstride/src/catalog_text.rs` (every other text of this task);
  - `crates/rawstride/src/lib.rs` (the new text functions and `CatalogIndex`'s types in its
    `pub use` lines, as T457's catalog texts are);
  - `docs/glossary.md`;
  - `docs/test-inventory.md`.
- **Model:** Opus — more than one area of the shell with state over time (a run, pause, turning
  off, Settings, a failed catalog), and seven files.
- **What:**
  1. **The index's owner** (`main.rs`): the `Loupe` gets `catalog_index: CatalogIndex`, made in
     `prepare_loupe` (a free function: `loupe.catalog` there) with the catalog's
     `path().map(Path::to_path_buf)` (`None`: an index that never starts, T463) and a `reads`
     that calls `WorkerReads::start()` (T463). A helper `fn start_catalog_index(&mut self, roots:
     Option<Vec<RootRow>>, full: bool)` does nothing unless the catalog's state is `Open`; it
     reads the drives (`read_drives()`), takes `roots` when given, else the catalog's stored
     roots (`self.catalog.roots()`), and for each root by `root_state`: `Connected(letter)` becomes an `IndexRoot` for `start` (in the roots' order,
     which is path order); `NotFound(letter)` adds the `RootNotFound` text of point 7 to the Tasks
     list itself (T463 never sees such a root); `NotConnected` and `Conflict` are skipped without
     a message (K-Q36, K-Q21).
  2. **When it runs** (K-Q32):
     - (a) at start, in `prepare_loupe` after the catalog's `turn_on` and `see_volumes` (T457),
       when the state is `Open`;
     - (b) in `save_catalog_page`, after the batch is queued: for the draft's roots whose
       `(volume_key, path)` the stored list lacks (all of the draft's roots when Save turns the
       catalog on), given to the helper as `RootRow`s made **from the draft** (`DraftRoot`'s key,
       label, letter and path; `last_seen` `None`). The helper must not take them from
       `self.catalog.roots()`: the batch that adds them is still in the writer's queue, so the
       reader does not see them yet. The disk thread's `stamps` runs later and sees the queue's
       result or reads every image as new, both right. (`close_key_page` has already cleared the
       page's drives, so the helper reads them itself.)
     - (c) on **Update Catalog**; (d) on **Read Every Image Again…**, after the question in point
       3, with `full`.
     In `save_catalog_page`, each removed folder is `forget_root`ed before its batch is queued,
     and turning the catalog off calls `catalog_index.stop()` **before** `catalog.turn_off()`
     (K-Q34). Each frame, after `catalog.poll()`, `catalog_index.stop_if_catalog_failed(&catalog)`
     and then `catalog_index.poll(&mut catalog)` (T463). An error from `catalog.poll()` while the
     index runs (a batch that failed, for example a full disk) also stops the run, after its
     error is added as today, so a lasting failure gives one error, not one per batch; the images
     are read at the next check. At exit nothing waits (T463's `Drop`).
     A run that an import starts (T465) shows the same row and status part and greys the two
     commands too; that is intended.
  3. **The Catalog menu** (`shell.rs`, `shell_text.rs`, K-Q39): `MenuKind::Catalog`, named
     "Catalog", between View and Help (Help's comment "the fifth menu" becomes "the last menu");
     its entries `Command::UpdateCatalog` "Update Catalog" and `Command::ReadCatalogAgain` "Read
     Every Image Again…", no shortcut and no key action (`KeyAction::of_command` already returns
     `None` for other commands). The exhaustive matches that need them are `menu_text`,
     `command_text` and `run_command`. `command_enabled`: both only while the catalog's state is
     `Open` and `catalog_index.running()` is false. Read Every Image Again… asks first, with the
     existing `catalog_question` (T458): "Read every image of the catalog folders again? For a
     large archive this takes hours. RawStride can be used meanwhile, and the reading can be
     paused in the Tasks list." with the buttons "Read Again" and Cancel (a new `CatalogText`
     variant). Existing tests that list the menus change with them (README rule 5 allows this:
     this task adds the menu; each test's intent is unchanged): the test in `shell.rs` that
     asserts five menus asserts six, with Catalog fifth, and `shell_text.rs`'s
     `every_menu_item_text_in_menu_order` and `every_menu_key_text_in_menu_order` get the Catalog
     menu's two items (no key) before Help's. No other existing test is changed; one that fails
     otherwise: stop and ask.
  4. **The Tasks row** (`main.rs`'s `draw_tasks`, K-Q34): while `catalog_index.progress()` is
     `Some`, a row above the import's: the text (point 7), egui's progress bar (`done / total`,
     none while `total` is 0), and a small button **Pause**, or **Resume** while paused, giving
     new `TaskAction::PauseCatalog` and `TaskAction::ResumeCatalog`. The row goes when the run
     ends. `draw_tasks` gets the progress as an argument, as it gets `pending`; "No tasks" is not
     shown while the row is. Pause and Resume are reached only here, as K-Q34 decided.
  5. **The status line** (K-Q34, §3.7): while running, one part `catalog_status_text(progress)`
     at the end of the parts in both places where the parts are built: the contact sheet
     (`draw_grid`) and the Loupe view. In `draw_grid`, the return taken when no tab is open still
     sets the status line, to that part alone (else empty, as today), so the run at start shows
     with no folder open. The preview has no status line; nothing there.
  6. **The notices** (`fn ui`): each `IndexNotice` except `Finished` becomes Tasks list errors
     (point 7). While the index runs, the window asks for a repaint after `WINDOW_POLL_INTERVAL`
     (as T457's repaint for pending batches), so the progress moves without input.
  7. **The texts** (`catalog_text.rs`, one function each, whole sentences built from whole
     templates, `docs/tasks/README.md` rule 13; numbers written plainly, as the import's
     "Importing {done} of {total}" does; singular and plural in the same function):
     - the Tasks row: "Updating the catalog: {done} of {total} images, reading {disks}."
       (`{disks}` joined with " and "), without disks "Updating the catalog: {done} of {total}
       images.", while `total` is 0 "Updating the catalog: listing the catalog folders.", while
       paused "Updating the catalog: paused at {done} of {total} images." (with `total` 0:
       "Updating the catalog: paused.");
     - the buttons "Pause" and "Resume";
     - the status line: "Catalog: {done} of {total}" / with `total` 0 "Catalog: listing" /
       "Catalog: paused";
     - `RootNotFound`: "The catalog folder {path} was not found and was skipped." (`{path}` the
       folder on its drive, `folder_on_letter`);
     - `UnreadableFolders`: "RawStride could not read 1 folder in {root}; it was skipped:
       {folders}." / "… {n} folders in {root}; they were skipped: {folders}." (joined with ", ",
       at most 20, then "and {m} more");
     - `DiskGone`: "The disk {disk} was removed while the catalog was being updated. Its images
       are updated the next time it is connected and the catalog is updated.";
     - `ListingFailed`: "The catalog folder {path} could not be read: {error}.";
     - `ReadsFailed`: "The images in {path} could not be read for the catalog: {error}. They are
       read the next time the catalog is updated.";
     - `Unreadable`: "1 image could not be read and is found in the catalog by its file name
       only." / "{n} images could not be read and are found in the catalog by their file name
       only.", followed by one entry per image with its full path, at most **100**, then "and
       {m} more images". The Tasks list keeps at most 200 errors, newest first
       (`tasks.rs`), so these are added in reverse (the "more" line first, the sum last) and read
       top down as sum, paths, "more";
     - `WriteFailed`: as `catalog_write_error_text`;
     - the page's counts (point 8).
  8. **The page Catalog** (`draw_catalog_page`, `refresh_catalog_page`, K-Q41, K-Q40):
     `CatalogShell` gets `pub fn root_counts(&self) -> Result<Vec<RootCounts>, CatalogError>`,
     reading as `roots()` does in each state. `refresh_catalog_page` keeps its answer (an error
     shows no counts), and each stored catalog folder's row gets a third label from
     `catalog_counts_text(counts)`: "{images} images" alone when the others are 0, otherwise
     "{images} images, {missing} missing", "{images} images, {n} could not be read" or "{images}
     images, {missing} missing, {n} could not be read", each a whole template, "1 image" in the
     singular. A folder added in this opening of the page has no count yet. The list's
     editability becomes a pure function `fn catalog_list_editable(enabled: bool, state:
     &CatalogState, roots_error: bool) -> bool`: false while a roots error is shown, so a folder
     cannot be added above or under a hidden stored one (the known limit, K-Q40). The check box
     Use the Catalog stays usable: a version 1 catalog (made before T460) gives the roots error
     `OlderSchema` while the catalog is off, and turning the catalog on migrates it, after which
     the list is editable again.
  9. **Glossary** (`docs/glossary.md`): "Catalog (menu)", "Update Catalog", "Read Every Image
     Again…", "Read Again", "Pause" and "Resume" (the Tasks row), "Missing" (an image of the
     catalog whose file was not found), each with ADR 0030 §5.3 and T464; the line that calls
     Help "the fifth menu" says "the last menu". (ADR 0017 U1-Q1's list of menus is the
     reviewer's to update at Done.)
- **Tests to add** (`main.rs`'s test module, built with the existing `contact_sheet` helper and
  then given a test `CatalogShell` on a temporary folder and a `CatalogIndex` with a fake
  `CatalogReads` in place of `loupe.catalog` and `loupe.catalog_index`; Windows only where a drive
  letter is needed; texts found in drawn shapes as the existing window tests do; and
  `catalog_text.rs`'s and `shell.rs`'s test modules):
  1. The Catalog menu is fifth of six, with its two items in that order; `command_enabled` for
     both false with the catalog `Off`, true when `Open` and no run, false while a run goes.
  2. With the catalog `Open`, one connected catalog folder (a folder of the test's temporary
     directory, the drive's real volume key from `read_drives()`; skipped with a message when the
     test's drive has none) and a copy of the golden JPEG in it: Update Catalog starts a run; the
     Tasks row (through `draw_tasks`) and the status part (from `next_status` after drawing, with
     no tab open as well) are shown while the fake blocks; after it ends the row and the part are
     gone and the page Catalog's counts text shows "1 image".
  3. The row's Pause gives `TaskAction::PauseCatalog` and the index is paused; Resume resumes.
  4. `save_catalog_page` turning the catalog off ends the run (`running()` false and nothing
     written after); removing a folder during a run writes no image of it.
  5. Each `IndexNotice` gives its Tasks errors; `Unreadable` with 105 paths gives, read top down,
     the sum, 100 paths and "and 5 more images".
  6. Every text of point 7 for 0, 1 and 1234 where a number is shown; no sentence ends in `..`.
  7. `catalog_list_editable`: false with a roots error, otherwise as today's rule.
  8. `start_catalog_index(None, true)` (what Read Every Image Again… calls after its question,
     which a test cannot answer) reads an unchanged image again.
  9. A catalog moved to `Failed` by `poll` during a run: the run stops, and one write error at
     most is added for it. A failed batch (a catalog folder's `AddRoot` nested in another, as
     T457's test makes one) during a run: one error, and the run stops.
  10. Save adding a catalog folder while the catalog is `Open`: the run reads the new folder's
      image (the root is taken from the draft; the test does not wait for the `AddRoot` batch
      before the run starts).
  11. A version 1 catalog with the catalog `Off`: the page shows the `OlderSchema` text, the list
      is not editable and the check box is.
- **Not in this task:** an import (T465); RawStride's own writes and the folder watcher (K4,
  K-Q38); the library's Catalog section, Locate Folder, Missing as a view (K6); the drift check
  (K7); a notice when a disk is connected (not decided).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. `docs/tasks/README.md` rules 1–13 (drawing code holds no user-visible
  string literal; the texts are in `catalog_text.rs` and `shell_text.rs`). A test that seems
  wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: rewritten. `catalog_shell.rs` named (`root_counts`) and `keymap.rs` dropped (no change needed); the menu-count test in `shell.rs` named; the added folders on Save computed from the draft against the stored list, and a run when Save turns the catalog on; `RootNotFound` made by the shell for a root not found before the run; the index stopped when the catalog fails; the `Unreadable` list capped at 100 paths and added in reverse for the Tasks list's 200-entry, newest-first order; numbers written plainly (no thousands separator exists); the status part also with no tab open; texts for every state; the existing repaint interval; editability as a pure function; test construction said; Read Every Image Again… tested through the helper |
| 2026-12-06 | Blocked | Chain review: the folders added at Save taken from the draft (the reader does not see the queued batch yet), test 10; `lib.rs` named for the texts' `pub use`; `shell_text.rs`'s two menu-order tests named; a failed batch stops the run (one error, not one per batch); `WorkerReads::start` and the free `prepare_loupe` said; a version 1 catalog while off: list greyed, check box usable, test 11 |
| 2026-12-06 | Open | T463 is Done. Changed there in its review: Missing and Found marks are written only after the disk's queue ends without a failure; `RootNotFound` can also come from a write check when the folder was renamed while its disk stays connected; `Unreadable` names only images whose record was written. |
| 2026-12-06 | Ready for review | Wired the index, Catalog menu, Tasks progress and notices, status, and folder counts into the window. Added 16 tests. cargo fmt --all --check: OK, personal data: OK, cargo audit: OK, cargo test --workspace: OK, cargo clippy --workspace --all-targets: OK.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 16a29962ac8aaf1a5ebe8ee83138b0965d9786c7888e18c51a6bcf5cc8238dbd<br>Tested state at end:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 16a29962ac8aaf1a5ebe8ee83138b0965d9786c7888e18c51a6bcf5cc8238dbd<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Review: sent back. `.\tools\check.ps1` all OK (no clippy warnings); the rest of the work stays as it is. To fix, keeping the work that is done: (1) `draw_grid`'s new early return for a tab with no folder and no files (`if tab.folder.is_none() && tab.files.is_empty()`) is not in the task and changes the status line at every start (closing the last tab clears it, so the window always has a tab): "No image selected", `self.message` and the template, capture and sort parts are dropped. Remove it; the general path already ends the parts with `catalog_status_text`. Test 2 then checks the status line with `ends_with("Catalog: 0 of 1")` after the tab is closed, and after the run that no "Catalog:" part is left. The `let Some(tab) … else` return stays as point 5 says. (2) `catalog_unreadable_text` gives "and 1 more images" for 101 paths; point 7 and README rule 13 ask for singular and plural in the same function: "and 1 more image" for one, and a test with 101 paths. (3) `catalog_counts_text` builds `"{images} {unit}, …"` with the word chosen apart; point 8 asks for each a whole template: one template per case and number ("1 image", "1 image, {missing} missing", …), the existing test unchanged in its expected texts. The other text functions were checked for the same faults; none found. Accepted as they are: the extra test in `catalog_shell.rs`, the renamed menu test in `shell.rs`, and test 9's first half making `Failed` through `turn_on` (the `poll` case is covered in `catalog_shell.rs`). |
| 2026-12-06 | Ready for review | Addressed the three review points. Empty tabs keep the standard status parts, the unreadable list uses singular at 101 paths, and folder counts use whole singular and plural templates. cargo fmt --all --check: OK, personal data: OK, cargo audit: OK, cargo test --workspace: OK, cargo clippy --workspace --all-targets: OK.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 986a7f81afa92ef7fe72430f8fc2ede6597646eb6a164bc388eabf67e33bd8af<br>Tested state at end:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 986a7f81afa92ef7fe72430f8fc2ede6597646eb6a164bc388eabf67e33bd8af<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Review 2: the three points of the first review are fixed; `.\tools\check.ps1` all OK (no clippy warnings). Independent review (`/code-review`, one agent): sent back for three points, the rest kept as it is. (1) The review's example, word for word: "The catalog-writer thread dies while the index has up to 2 batches queued. In frame N, `index.poll` calls `catalog.write`; `Writer::write`'s send fails with `Closed`. A WriteFailed(Closed) notice adds the text and the index stops. In frame N+1, `catalog.poll()` sees the queued replies disconnected, sets Failed and returns `Closed`. `catalog_index_write_error` is None and the index is not running, so the same text is added again." Fix: in `poll_catalog`, a notice `IndexNotice::WriteFailed(error)` is remembered in `catalog_index_write_error` as an error from `catalog.poll()` is, so the same error from a queued batch is skipped; test: the index's own write fails with `Closed` and the next `poll_catalog` adds no second text (test 9's "one write error at most"). (2) Sibling place, the review's example word for word: "A batch fails with 'disk full'. The error is shown and remembered, and the run stops; a second index batch is still pending. The user picks Update Catalog at once, which is enabled because `running()` is false. `catalog_index_write_error` is reset to None. When the second batch's identical error arrives, it is added a second time." Fix: `start_catalog_index` clears `catalog_index_write_error` only when `!self.catalog.has_pending_writes()`. (3) The review's example word for word: "The user starts Read Every Image Again… on a large archive and clicks Pause in the Tasks list to free the machine. The window keeps redrawing every poll interval with no input until the run is resumed, stopped or RawStride exits, which is the opposite of what Pause is for." Fix: the periodic repaint in `fn ui` is asked for while `catalog.has_pending_writes()`, or while the index runs and is not paused (`!catalog_index.paused()`). Clicking Resume is an input and repaints on its own. No other place was found with the same faults. Given a home at Done, not to be fixed here (`known-limits.md`, "The catalog's folders"): a version 1 catalog turned on from Settings reads its stored folders only at the next start or Update Catalog (the draft is empty under the roots error; the task's point 2b followed as written); `root_counts` runs on the UI thread at each `refresh_catalog_page`; a failed `AddRoot` batch at Save can leave index records with no catalog folder (the run starts from the draft before the batch's answer). |
| 2026-12-06 | Ready for review | Addressed the three points from review 2. Remembered index write failures across queued replies and restarts, stopped scheduling periodic repaints while paused and idle, and added three regression tests. cargo fmt --all --check: OK, personal data: OK, cargo audit: OK, cargo test --workspace: OK, cargo clippy --workspace --all-targets: OK.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 47ab9d2e371c68d026b7974c89300420343949389b65ebddcfc81b6b40d49651<br>Tested state at end:<br>Tested state: HEAD f94a26fdc8886c8e614bee1ba4d3907421aca390<br>Tested state: files 47ab9d2e371c68d026b7974c89300420343949389b65ebddcfc81b6b40d49651<br>Tested state: unchanged during the run |
| 2026-12-06 | Done | Review 3: the three points of review 2 fixed, each with a test. Reviewer's `.\tools\check.ps1`: all OK, 3703 passed, 135 ignored, 0 failed, no clippy code warnings; `docs/test-inventory.md`'s `rawstride` row (2106) matches `test-output.txt`. Leftovers: the three limits named in review 2 are in `known-limits.md`, "The catalog's index (ADR 0030 K3)". ADR 0017 U1-Q1 lists the Catalog menu; `CHANGELOG.md` has the user line; the plan's K3 row says T464 done; T465 Open. |
