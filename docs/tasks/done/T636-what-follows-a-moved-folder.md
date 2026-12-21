# T636. What follows a renamed or moved folder, in plain Rust — Done

- **Why:** ADR 0035 FO4a, §2.5, §2.6, §2.8 (FO-Q11, FO-Q23–FO-Q25, FO-Q28, FO-Q29); task 2 of
  `plans/fo4a-chain.md`. After T635 the metadata worker renames or moves a folder and answers
  with the old and new path. This task decides, without I/O, what the shell must do with that
  answer, and what refuses or delays the command before it is sent. FO4a task 4 wires it into
  `main.rs` (and lists the target folder of a move again); nothing in the program uses it yet.
- **Crates:** `rawstride`. **Files:** a new module `crates/rawstride/src/folder_change.rs` and its
  text module `crates/rawstride/src/folder_change_text.rs`, `crates/rawstride/src/lib.rs` (`mod`
  and `pub use`), `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/moves.rs`,
  `crates/rawstride/src/library.rs`, `crates/rawstride/src/import_dialog.rs`, `docs/glossary.md`
  (only if a term is missing), `docs/test-inventory.md`.
- **Model:** Opus — a path rewritten that should not be, or left that should be, sends the
  user's later ratings, moves, imports or undo to the wrong folder.
- **What the user will notice (with FO4a task 4):** after a rename or move, the tabs on the
  folder show it at its new place with the same marking, current image, filters and view;
  favourites, recent folders and the import's paths name the new place; Ctrl+Z still undoes
  earlier X and P moves; the catalog follows.
- **What:**
  1. **At or under:** one public rule, used by every point below and by task 4 for the paths it
     keeps itself: a path follows when it is the old folder or lies under it, compared after
     `std::path::absolute` (no disk access; a tab opened from the command line may hold a relative
     path) by path component without regard to case, as `deletes::same_path` compares; its part
     under the old folder is kept as it is and joined to the new path. `Summer 2` does not follow
     `Summer`.
  2. **Folder tabs** (`tabs.rs`, FO-Q28): every tab, the hidden set of catalog mode included
     (`Tabs::tabs_all_mut`), on the old folder or a folder under it is opened again on its new
     folder from a listing the shell gives (a list of paths; nothing here reads the disk), as
     `Tab::open` does, except that it keeps its marking, current image, `filter`, `meta_filter`
     and view mode: the marked and current images by their part under the folder. An image
     missing from the new listing is not marked; with the current image gone, the tab starts at
     its first image, as when a folder is opened. Ratings, metadata and thumbnails are read again
     as for any opened folder.
  3. **Catalog tabs:** a catalog tab with files at or under the old folder has its follow made due
     again (`CatalogSearch::follow_after_drop`, T609); the function returns those tabs' search ids,
     so task 4 also throws away an answer it holds for them (`catalog_follow_deferred`, as after
     an image move).
  4. **Kept paths:** the favourites and recent folders, on `library.rs`'s lists (`FolderList`, in
     their order, the limit kept); the import's destination folder, backup folder and metadata
     template file (FO-Q25, FO-Q29) in an `ImportForm`, and in the import dialog's own form (`import_dialog.rs`), which
     otherwise copies the old ones back when it closes (`main.rs:8645-8653`).
  5. **The undo list** (`moves.rs`): in every image step, the image and each `Moved`'s `from` and
     `to` are rewritten each on its own, since they can differ when a `_rejected` or `_picked`
     folder itself is renamed or moved (`from` outside it, `to` inside); nothing else changes.
  6. **The catalog:** the `Change::FollowFolderMove` to send, from the new folder's catalog place
     (`catalog_volumes::catalog_place`, read by task 4 after the move). The old place is derived
     from it and the old path (same volume: `DifferentDrive` is refused), never read from the
     disk after the move, where the old folder no longer exists. Whether the new place is then
     checked is task 4's (its existing check of a changed folder in a connected catalog folder).
  7. **Before the command** (§2.5): refused while an import runs, when the folder is its
     destination or its backup folder, lies inside one of them or holds one (FO-Q23, FO-Q29); made to wait while catalog work (the check,
     indexing, reads after a write) runs on a disk where the folder holds a catalog folder or lies
     inside one (FO-Q9, FO-Q24). The shell gives the running import's destination and backup folder (none when
     the backup is off) and the catalog
     folders, as paths with their drive letters, whose disk has catalog work running.
  8. **Texts** (`folder_change_text.rs`, `README.md` rule 13; those for `Refusal` behind
     `cfg(windows)`, as the folder module): one sentence for each `Refusal` and each `NameError` of
     `rawstride_metadata::folder` (for `OpenFileOrPermissionDenied`, one that names both a file
     open in another program and missing permission); one for the catalog refusals after a move
     (`FolderHeld`, `NestedRoot`, `FolderOutsideRoots`: the folder moved, the catalog did not
     follow, and its check will find the images); one each for point 7's refusal and wait. Each
     names the folder by the shell's path, not the catalog error's.
- **Tests to add** (in the modules' own tests):
  - point 1: the folder itself, a file and a subfolder under it, `Summer 2` beside `Summer`, a
    different letter case, a relative path, another drive;
  - folder tabs on the folder and on a subfolder (one in the hidden set) get new folders; tabs
    elsewhere and on the parent are left; marking, current image, both filters and view mode kept,
    an image missing from the new listing unmarked, a missing current image gives the first;
  - a catalog tab with a file under the old folder is made due and its id returned, one without
    is not;
  - favourites, recent folders, an import form and the dialog's form: rewritten where they
    follow, order and limit kept;
  - a `_rejected` folder renamed: an undo step's `to` rewritten, its `from` not; a step elsewhere
    unchanged;
  - the catalog change for a rename and for a move, with the old place derived;
  - the import refusal for the destination and for the backup folder, a folder inside each and
    one holding each, a folder beside them allowed, the backup folder allowed when the backup is
    off; an import form's backup folder rewritten where it follows; the wait for a folder holding or inside a catalog folder with work running,
    none for another disk or a folder beside the catalog folders;
  - every `Refusal` and `NameError` gives a sentence that names the folder.
- **Not in this task:** `main.rs` (menus, the run, holds, watches, listing the folders, reading
  the catalog places: FO4a task 4); folder steps in the undo list (task 5); the request with the
  folder's name as it is on disk (task 4, T635's review); the library tree's expanded and selected
  folders; a move to another drive (FO4b).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11, 12 and 13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 2, with FO-Q28: tabs opened again, not every cache made to follow). Waits for its cold read |
| 2026-12-21 | Blocked | Cold read (fresh agent): X and P both move into the image's own subfolder, so `from` and `to` split only when `_rejected` or `_picked` itself moves (point 5 and its test); the wait for catalog work follows §2.5 (a folder holding or inside a catalog folder), not the whole disk; both filters and the view mode kept, the hidden tabs included; paths made absolute before the comparison; the catalog tabs' ids returned for the held answers; the live lists are `library.rs`'s, and the import dialog's own form is rewritten (`library.rs`, `import_dialog.rs` added); the old catalog place derived from the new, never read after the move; the new place's check left to task 4's existing code; texts by the shell's path, one per `NameError`, behind `cfg(windows)`. Waits for the owner: the import's backup folder (it is written to during an import as the destination is, but is neither refused nor kept) |
| 2026-12-21 | Open | The owner decided FO-Q29 (ADR 0035 §2.5, §2.6): the import's backup folder as its destination, refused while an import runs (itself, inside, holding) and its path following afterwards; written into points 4 and 7 and their tests |
| 2026-12-21 | Ready for review | Task agent: `folder_change.rs` (`at_or_under`, `followed_path`, `follow_import_form`, `catalog_follow_change`, `before_change`) and `folder_change_text.rs`; `Tabs::folders_after_move`, `follow_folder_move`, `catalog_tabs_after_folder_move`; `FolderList::folder_moved`, `UndoMoves::folder_moved`, `ImportDialog::folder_moved`; one glossary row; 23 tests. `.\tools\check.ps1` all OK, 4949 passed, 0 failed, 161 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD cdffab1cf0d256bce906ba9b5abd02bd8a9cd9b7, files ea318857ff4a04e0e22d735d877cbc5e8bd64edb2b92b1036184a1ec95f348ea, unchanged during the run |
| 2026-12-21 | Open | Review: the reviewer's `check.ps1` all OK (same tested state); the code follows points 1–8. Extra code review (`/code-review` medium, README §8.3: ten files): four findings, three taken up. Sent back for: (a) `Tabs::follow_folder_move` asks `listing` with each tab's own spelling of its new folder, while `folders_after_move` gives each folder once without regard to case, so a second tab on the same folder in another letter case gets no listing and stays on the gone path: ask `listing` with the folder `folders_after_move` gives for it (one key, `same_path_key`), with a test of two tabs on one folder in different case; (b) `ImportDialog::folder_moved` goes through `edit`, which in `Done` clears the finished import's result and errors and returns to `Editing`: outside `Editing` and `Previewing` the form's paths change without changing the state or the shown result, with a test in `Done`; (c) `Tab::open` resets `map`, so a tab showing the map goes back to the contact sheet, while FO-Q28 asks for a reload like F5, which keeps it: keep `map.shown` and `map.only_without` (the other map fields hold old paths and are reset), with the test extended. Not taken up: an X or P move running during the change (task 4 greys the folder commands while image moves run, `plans/fo4a-chain.md` task 4); the old catalog place in the shell's spelling, which the catalog compares byte for byte (`schema.rs:315`): written into task 4 in `plans/fo4a-chain.md` (the old path given in its spelling on disk) |
| 2026-12-21 | Ready for review | Task agent, the review's (a)–(c): (a) `folders_after_move` keys each folder by `same_path_key` of its absolute path, and `follow_folder_move` asks `listing` once per folder it gives, with that spelling, and opens every tab with the same key on it; test of two tabs on one folder in different case (one listing, asked once); (b) `ImportDialog::folder_moved` goes through `edit` only in `Editing` and `Previewing`, otherwise changes only the form's paths; test in `Done` (state, result and `changed_at` kept); (c) `reopen_moved` keeps `map.shown` and `map.only_without`, the other map fields reset by `open`; the folder-tab test extended. 25 tests in all. `.\tools\check.ps1` all OK, no clippy warnings, 4951 passed, 0 failed, 161 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD cdffab1cf0d256bce906ba9b5abd02bd8a9cd9b7, files f6f14737dc440b1d3b380c5e207fd44c32bbbd31e743265c8c31b2aea4abf5ab, unchanged during the run |
| 2026-12-21 | Done | Review of the second run: (a) `folders_after_move` keys each folder once by `same_path_key` of its absolute path and `follow_folder_move` asks `listing` once per such folder, opening every tab with the same key on it; (b) `ImportDialog::folder_moved` goes through `edit` only while the form is edited, otherwise changes only the paths, so a finished import keeps its result; (c) `reopen_moved` keeps `map.shown` and `map.only_without`. Each has its test (25 in all, `rawstride` 2998 → 3023, total 4951). The extra code review of the first run stands; the fixes are small and local. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4951 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's. Leftovers: an X or P move running during the change and the old catalog place spelled as on disk are task 4's in `plans/fo4a-chain.md`; nothing else left. No change log line: the user notices nothing until FO4a task 4 |
