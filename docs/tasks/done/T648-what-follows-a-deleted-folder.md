# T648. What follows a deleted folder, and its texts, in plain Rust — Done

- **Why:** ADR 0035 step FO5 (§2.10), the fourth task of `docs/tasks/plans/fo5-chain.md`. When a
  folder has gone to the Recycle Bin, nothing RawStride keeps may still point into it. The last task
  of the chain calls this and shows the texts.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `tabs.rs`, `moves.rs`, `library.rs`,
  a new text module `folder_delete_text.rs`, `lib.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **What the user notices:** nothing yet.
- **What:** for a folder that is gone, without reading the disk. "In the folder" means the folder
  itself or anything under it, by the rule a rename already uses (`folder_change::at_or_under`): whole
  parts of the path, without regard to letter case. `Sommar 2` is not in `Sommar`.
  1. **Folder tabs** on a folder in it are closed, in both modes' tabs. Another active tab stays the
     active one. When the active tab is closed, the tab that then has its place is active, as when
     the user closes it. A set that loses its last tab keeps one empty tab.
  2. **Catalog tabs opened on a folder** in it are closed in the same way. They keep a disk's key and
     a path from its root, so the caller gives the deleted folder's place in the catalog too; it may
     have none, and then none is closed. A tab on a folder above it, or on the whole disk, stays.
  3. **The other catalog tabs** (All Photos, a month, a folder above): the images in the folder leave
     as deleted images do today: the marking of the others is kept, and a current image that
     left is followed by the next one, or the last when none comes after. Today's
     `drop_from_catalog_tabs` reads the disk and passes over images shown as not connected, so it is
     not called as it is; such an image is found by the folder's place in the catalog and leaves
     too. Every tab that held an image in the folder asks the catalog again, and an answer read
     before the delete is thrown away (`CatalogSearch::follow_after_drop`). The caller learns which tabs
     closed and which ask again, by their search ids, so it can throw away the answers it holds, and
     whether the active tab changed.
  4. **Favourites and recent folders** in it are removed; the others keep their order.
  5. **The undo list** (FO-Q41): an image whose file is in the folder now, or would go back into it,
     leaves its step with the partners that have no move of their own, as after an image delete; a
     step left empty is dropped. A folder step is dropped when the folder it moved is in the deleted
     one now, or would go back into it or to its name. Other steps keep their order.
  6. **The texts** (`README.md` rule 13). The menu item is "Delete Folder…"; the question names the
     folder by its name, as §2.10 does, with the full path on a line of its own under it (FO-Q52);
     every other sentence names it by its path as the shell has it:
     - the menu item, the window's title and the line while it counts;
     - the question of §2.10 with the numbers of images, other files and subfolders and the total
       size, singular and plural, and an empty folder; a sentence of its own with the number of links
       when there are any (a folder holding only links is not called empty); the line with the
       names of other files and how many more there are; the line that the contents have changed
       and the question is asked again (FO-Q46). The counts are made in the question's own function;
     - one sentence for each reason in `rawstride_metadata::folder_delete` (`Reason`, with every
       refusal it can hold and every `Place`), with the item where there is one. Today's texts say
       "renamed or moved" or "the file" and give sizes in bytes, so they are not used as they are;
     - refused: the folder is, holds or lies in a running import's destination, backup or source;
       and an import that cannot start from a folder being deleted (FO-Q50);
     - the wait for catalog work, the line while the folder is deleted, and why closing waits
       (FO-Q51);
     - the result: deleted; still there whole, with the reason; still there in part, with the reason
       and how much is left, naming at most five; still there but empty; not known, with the reason if
       there is one. The reason is a `DeleteRefusal`: each of its variants gets a wording here too.
     Delete and Cancel use today's button texts. New terms go into the glossary.
- **What must never happen:** something outside the folder closed, removed or forgotten; the import's
  destination, backup folder or template file changed (FO-Q48); a text that says the folder, or
  anything in it, is in the Recycle Bin when that is not known: after a partial delete, items are "no
  longer in the folder".
- **Tests to add,** each with `Sommar 2` beside `Sommar` and another letter case where paths are
  compared:
  - points 1 and 2: the folder, a subfolder, the parent and a folder elsewhere, in the shown and the
    hidden set; the active tab before, among and after the closed ones; the last tab; the same path
    on another disk; no place in the catalog;
  - point 3: the current image in the folder with one after it and with none; marked images on both
    sides; a tab without such an image left as it was; a follow answer on its way is thrown away;
  - points 4 and 5: a step with images inside and outside; a step whose file is outside but goes back
    into the folder; a folder step for each of its cases; steps elsewhere kept in order;
  - point 6: every reason, every place and every `DeleteRefusal` gives a sentence naming the folder;
    the question with 0, 1 and 2 of each number; each result text.
- **Not in this task:** calling any of this, the window, menus and run; ratings, metadata and waiting
  reads of the images (`metadata.rs` belongs to the program itself, so that comes with its caller in
  the chain's last task); the texts for commands refused while a folder is being deleted, a watch that
  does not end, and a catalog change that fails (the last task, beside today's for a rename).
- **Rules:** `AGENTS.md` §3 and §5; `README.md` rule 13; no new dependency. Texts for types that exist
  only on Windows are behind `cfg(windows)`, as in `folder_change_text.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (ADR 0035 FO5, chain task 4). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent): nothing stops the task. Written in: images shown as not connected leave too, without today's disk-reading function; the menu item names no folder; a partial delete never says the rest is in the Recycle Bin; a folder still there but empty; a wording for every `DeleteRefusal`; which texts wait for the last task. The question names the folder by its name, as the owner approved in §2.10 |
| 2026-12-22 | Open | The owner decided: the folder's full path on a line of its own under the question (FO-Q52, ADR 0035 §2.10). Written into point 6 |
| 2026-12-22 | Ready for review | All six points and their tests: `folder_deleted` in `Tabs`, `FolderList` and `UndoMoves`, and `folder_delete_text.rs`. 22 new tests. `check.ps1` all OK: 5086 passed, 0 failed, 169 ignored. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD ad203532f1d99e797bdf87f02d7e0f29f84a979e. Tested state: files 563d37d82dcfcfe2b54fb0634351e449d7821a530a6e20af09f488c0a25e8d0b. Tested state: unchanged during the run |
| 2026-12-22 | Done | Review: approved, nothing sent back. The change was read against every point and test of the task; today's image delete keeps its behaviour, its two parts now shared (`Tab::drop_catalog_files`, `UndoMoves::forget`). The reviewer's `check.ps1` all OK (5086 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. Only the named files changed. The owner's decision FO-Q52 is in ADR 0035. Left: nothing. CHANGELOG: none (the user notices nothing yet) |
