# T638. Rename Folder… in the menus, and the run — Done

- **Why:** ADR 0035 FO4a, §2.1, §2.2, §2.5, §2.6, §2.8 (FO-Q1, FO-Q3, FO-Q9–FO-Q11, FO-Q23–FO-Q26,
  FO-Q28, FO-Q29); task 4 of `plans/fo4a-chain.md`, in part FO4a1. T635 runs the change in
  the metadata worker, T636 decides what follows, T637 holds a folder in the readers; this task
  wires them into the shell. The run takes either change (a rename, or a move to a folder), so
  FO4a's Move Folder To… and dragging only give it a target.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/metadata.rs` (the folder answers passed on, as `take_moves` does),
  `crates/rawstride/src/shell.rs` and `shell_text.rs` (the File menu item, no key),
  `crates/rawstride/src/folder_change_text.rs` (the new texts), `crates/rawstride/src/lib.rs`
  (`pub use`), `crates/rawstride/src/library_catalog.rs` (a catalog folder's path on a connected
  disk), `crates/rawstride/src/catalog_volumes.rs` (only `disk_spelling` made `pub(crate)`),
  `crates/rawstride/src/inspector.rs` (T637's three `allow(dead_code)` removed),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — it renames a folder of the owner's images; a fault in the order lets a write,
  a watch or a reader of RawStride's own stand in Windows' way, or sends the kept paths astray.
- **Looks like:** the delete confirmation (`draw_delete_window`: `egui::Modal`, heading, lines,
  button row), with a field as the import dialog's (`with_field_border`) and its reason in the
  error colour as the import dialog's field errors; the menu items as "Add to Favorites" in the
  same menus.
- **What the user will notice:** "Rename Folder…" in the right-click menu of a tree folder (not a
  drive), a folder tab, a favourite and a recent folder (greyed when not found, as "Add to
  Favorites" is), a catalog tree folder found on a connected disk (FO-Q26), and in the File menu
  for the active tab's folder (greyed with the reason by `on_disabled_hover_text`). A window with the current name,
  checked as typed; "Rename" greyed with the reason (§2.2, `name_error_text`, `refusal_text`).
  While it runs, the status line says the folder is being renamed; after it, the tabs, favourites,
  recent folders, the import's paths, the catalog and the folder tree (read again as Refresh does)
  show the new name, and the status line says what was renamed. A refusal is in the status line
  and the Tasks error list.
- **What:**
  1. **Before the request, in this order:** §2.5's refusal and wait (`before_change`; during the
     wait the window stays open with `catalog_wait_text` and Cancel, nothing is locked, and the run
     starts by itself when the catalog work ends, FO-Q30; where the shell cannot tell the disk, any
     catalog work counts); the ratings waiting in the shell's queue sent; the request
     sent only when no write is waiting for an image under the folder (ratings, rotation, capture
     time, the editor, templates) and no turn waits for its embedded orientation there
     (`Orientations::waiting_paths`, which `for_each_pending_write` leaves out); then T637's holds in every reader (both view cores, the
     thumbnail worker, the histogram and the three inspect readers), waited for frame by frame
     without blocking until no file there is open, with a time limit; then the watches of the
     folder and every tab folder under it ended (left out of the watch set from the first step
     until the paths have followed or the refusal is handled) and confirmed with
     `wait_until_applied`; then `before_change` asked again, and the request (T635) sent only on
     `Go`; otherwise the holds end, the watches start again and the run waits or is refused.
  2. **The paths sent:** the folder in its spelling on disk (letter case and long names, never an
     8.3 name; a link among its parents kept: `catalog_volumes`' `disk_spelling`, which also takes
     paths `catalog_place` refuses), read before the request while it exists, and used as
     the old path everywhere after, `FollowFolderMove`'s `from` included (`schema.rs:315` compares
     it byte for byte).
  3. **While it runs** (from the end of the catalog wait until the paths have followed or the
     refusal is handled, FO-Q30): no new write for a path under the folder is queued, and X, P, Delete and
     Ctrl+Z are refused, each with the status line saying so; an import whose destination or
     backup folder is, holds or lies in the folder is refused from the holds' start until the paths
     have followed (FO-Q23 the other way round); the folder commands are greyed with the reason
     while an image move, its undo, a delete or another folder change runs or waits.
     **The catalog tree's item:** a catalog tree folder's path on disk is resolved when its menu
     opens, from the drives as they are then (`root_state` with `read_drives`), and the item is
     offered only when that folder exists and `catalog_place` of it gives the row's volume key:
     the rows were built with the drives of their query, and another disk may hold the letter now.
  4. **After a success,** each part done even if another fails, a failure in the Tasks error list:
     tabs (`Tabs::follow_folder_move`, from a listing of each new folder) and a tab on a move's
     target folder listed again; the catalog tabs (`catalog_tabs_after_folder_move`) with their
     held answers dropped; favourites and recent folders, saved; the import's form and dialog
     (`follow_import_form`, `ImportDialog::folder_moved`); the undo list (`UndoMoves::folder_moved`);
     the import's kept form (`Loupe::last_form`, by `follow_import_form`) and
     `settings.shell.import_template`, saved as the favourites are;
     the catalog (`catalog_follow_change` from `catalog_place` of the new path,
     `catalog_not_followed_text` for its refusals, and the existing check of a changed folder for
     the new place where it lies in a catalog folder); reads asked for old paths dropped and the
     sort asking again for the new; the folder tree read again. The holds end when the tabs are
     opened again; the watches start on the new paths.
  5. **A refusal:** the holds end at once, the watches start again, nothing has moved;
     `refusal_text` in the status line and the Tasks error list. After a hold that timed out, the
     sentence names RawStride's own reading as the likely cause. **The answer lost** (the worker
     stopped): the holds end and the disk is looked at; if the folder is at its new path and not at
     the old, point 4 runs; otherwise as a refusal, and the sentence says the folder's state could
     not be confirmed when neither or both paths exist.
  6. **RawStride started inside the folder** (its working directory at or under it) makes Windows
     refuse: found before the request and refused in its own sentence. The working directory is not
     changed (`main.rs` resolves relative tab paths against it).
  7. **Texts** (`README.md` rule 13): the menu item, the window's title, field and buttons, the
     status lines (being renamed or moved, renamed, moved), the greyed reasons of point 3, the
     status lines for a write, X, P, Delete, Ctrl+Z and an import refused by point 3, the
     sentences of points 5 and 6; new glossary rows.
- **Tests to add** (through the menus and the window, Windows only where the disk changes,
  threads followed as `docs/TESTING.md` §4.8 says: "watched" waits for the shell to have handled
  the watcher's `Started` for that path, not for `wait_until_applied`; a test that renames waits
  until every reader is idle before the command, or sets the time limits, so it never depends on a
  limit running out):
  - each of the six places opens the window with the current name; File ▸ Rename Folder… greyed
    without a folder tab;
  - a forbidden name, a reserved name and a taken name grey "Rename" with their sentence; a change
    of case only is allowed;
  - a rename: the folder renamed on disk; a tab on it and one on a subfolder (one in the hidden
    set) on the new paths with their marking; a favourite and a recent folder followed and saved;
    the status line; the holds ended and the folder watched on its new path;
  - a rating sent for an image in the folder just before: written before the rename;
  - a file in the folder held open by the test without delete sharing (as `folder.rs`' tests
    hold one): refused, nothing moved, the sentence in the status
    line and the Tasks error list, the old folder watched again;
  - during a running import with the folder as its destination: refused with `import_running_text`;
  - catalog work on the disk (the shell put in that state directly): the window shows the wait,
    a rating of an image in the folder is still written, Cancel ends it with nothing moved;
  - X, Delete and Ctrl+Z while the change runs (the shell put in that state directly, as
    `the_switch_is_held_while_a_move_delete_or_import_runs` does): nothing queued, the status line
    says so;
  - the working directory inside the folder: refused with its sentence, nothing moved.
- **Not in this task:** Move Folder To… and its window (FO4a tasks 6–7); Ctrl+Z for a folder
  (task 5: the change is not put in the undo list here); dragging; another drive (FO4b); the
  `embedded_orientation` UI-thread fallback beyond not queuing rotation (point 3).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 4, with the chain's requirements from its review, the re-read of task 3 and the reviews of T635–T637). Reviewer's choices: the folder tree read again as Refresh does (not in the ADR; otherwise the tree shows the old name); where the shell cannot tell which disk has catalog work, any catalog work makes the command wait. Waits for its cold read |
| 2026-12-21 | Blocked | Cold read (fresh agent; the reviewer checked its cited lines): `catalog_volumes.rs` added (`disk_spelling` for the spelling on disk); point 1: turns waiting for their embedded orientation waited for, `before_change` asked again just before the request; point 3: refused with a status line, not "wait", and an import into the folder refused while the change runs; the catalog tree's path resolved from the drives when the menu opens and checked against the row's volume key; point 4: `last_form` and `settings.shell.import_template` follow and are saved; point 5: a lost answer looks at the disk before saying nothing moved; point 6: only refused, the working directory never changed; point 7: the texts of points 3, 5, 6; tests: `Started` instead of `wait_until_applied`, readers idle before the command, a file held without delete sharing, the running state set directly; no item on a drive row, a favourite not found greyed (reviewer's technical choices). Waits for the owner: whether a rename waiting for catalog work can be cancelled, and from when the folder's images are locked |
| 2026-12-21 | Open | The owner decided FO-Q30 (ADR 0035 §2.5, §4): during the wait for catalog work the window stays open with Cancel and nothing is locked; the images are refused only while the change itself runs. Written into points 1 and 3 and a test |
| 2026-12-21 | Ready for review | Wired all six menus and the rename window to the worker, with cancellable catalog waiting, write and reader coordination, watch confirmation, path updates and refusal handling. Added ten Windows tests and extended the menu text and key lists. Ordinary check.ps1 all OK, 4970 passed, 161 ignored, 0 failed. Owner hand checks not run.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD e730e0833057eba11f8a320ed5ee66aa5ad3b02a<br>Tested state: files 6e6d569b3c4efeb6976293b55535c0062fe8736c7fceab454c488dacff938474<br>Tested state at end:<br>Tested state: HEAD e730e0833057eba11f8a320ed5ee66aa5ad3b02a<br>Tested state: files 6e6d569b3c4efeb6976293b55535c0062fe8736c7fceab454c488dacff938474<br>Tested state: unchanged during the run |
| 2026-12-21 | Open | Review: the reviewer's `.\tools\check.ps1` all seven steps OK, 4970 passed, 0 failed, 161 ignored, no clippy warnings, same tested state as the agent's (HEAD e730e083, files 6e6d569b…); only the named files changed; points 1–7 are there. Accepted as it is: a hold that does not end within the time limit refuses the change with `FolderText::Reading` instead of sending it (safer: nothing is tried). Extra code review (`/code-review` medium, the owner's yes, README §8.3: eleven files): five findings, all checked against the code and taken up. Sent back for: (a) `follow_folder_in_catalog` reports a `catalog_place` refusal (a network drive, no key, no letter) as a Tasks error after a rename that worked: skip the catalog quietly then, as the other callers of `catalog_place` do; report only `catalog_follow_change`'s and the write's refusals; (b) `CatalogRowId::connected_folder` runs inside the catalog row's `context_menu` closure, so `read_drives`, `is_dir` and `catalog_place` run on every frame while the menu is open, and every catalog folder row now has a menu that opens and closes at once: resolve the folder once when the menu opens and keep it until it closes, and attach the menu only to rows that offer an item; (c) a rename that finishes while the catalog is not `Open` (`Opening`, `InUse`) writes no `FollowFolderMove` and says nothing: keep the follow and send it when the catalog opens, with a test; (d) `working_directory_is_refused_without_changing_it` aims a real rename at the test process's working directory, the crate's own source folder: test the check on a temporary folder through a working directory the test gives (a function taking it), so a broken check cannot reach the source tree; (e) a rating or turn waiting in a catalog tab's `catalog_detail_states` commands for its values is refused by `refuse_writes` when the values come during the change, and the user's key is lost: the `Writes` phase also waits while such a command holds a path under the folder, with a test |
| 2026-12-21 | Ready for review | Addressed review (a)–(e). Skip unsupported catalog places quietly, resolve the catalog folder once per menu opening, keep resolved changes in order until the catalog opens and wait for them before the startup check. The working directory test uses a temporary tree. Already accepted ratings and turns waiting for catalog details finish before the reader holds. Added three tests and extended the menu test. Ordinary check.ps1 all OK, 4973 passed, 0 failed, 161 ignored. Owner hand checks not run.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD e730e0833057eba11f8a320ed5ee66aa5ad3b02a<br>Tested state: files 275f5899111128f413695e803f5e516224ef8fdfaa3d438721db8a02a66b8ee8<br>Tested state at end:<br>Tested state: HEAD e730e0833057eba11f8a320ed5ee66aa5ad3b02a<br>Tested state: files 275f5899111128f413695e803f5e516224ef8fdfaa3d438721db8a02a66b8ee8<br>Tested state: unchanged during the run |
| 2026-12-21 | Done | Review of the second run: (a) `follow_folder_in_catalog` skips quietly when `catalog_place` refuses, with a test on a UNC path; (b) the catalog row resolves its folder once, on the right-click, kept in egui's temporary data until the menu closes, and only rows with an item get a menu; (c) a follow resolved while the catalog is not `Open` is kept in order and sent by `catalog_opened`, and the start-up check waits for those writes, with a test of a rename during opening; (d) the working-directory check is `check_folder_cwd`, tested on a temporary folder; (e) the refusal moved from `rate_paths` and `rotate_paths` to `catalog_command_targets`, so a command accepted before the change still runs, and the run goes back to `Writes` while such a command waits, with a test. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4973 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's (HEAD e730e083, files 275f5899…). The extra code review of the first run stands; its five findings are all taken up. Leftovers: none (the hold's time limit refusing instead of sending was accepted in the first review). Change log: one Added line. Next: FO4a task 5 (Ctrl+Z for a folder), the last of part FO4a1 before its hand check |
