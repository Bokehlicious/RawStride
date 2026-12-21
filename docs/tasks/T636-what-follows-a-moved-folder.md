# T636. What follows a renamed or moved folder, in plain Rust — Open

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
