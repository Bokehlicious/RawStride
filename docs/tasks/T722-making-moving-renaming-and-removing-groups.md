# T722. K10e: making, moving, renaming and removing groups — Blocked

- **Why:** ADR 0030 §5.10, K-Q184, K-Q185, K-Q190, K-Q192, K-Q223, K-Q224, K-Q228 and K-Q229. T717 made the file's
  functions, T720 and T721 show the groups. Task 4, the last, of [`plans/k10e-chain.md`](plans/k10e-chain.md).
- **The user notices:** groups can be made, moved, renamed and removed in the library's section Collections.
- **What must never happen:** a collection or its rules lost, by removing a group, by a move or by a save over another change; an
  image touched.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `collection_window.rs`, `smart_collections.rs`,
  `library_view.rs`, `library_text.rs`, `main.rs`, `lib.rs`; `docs/glossary.md`, `CHANGELOG.md`, `docs/test-inventory.md`.
- **Looks like:** the menu of another heading's "…"; the collection's window; the question of Remove… on a collection.
- **What:**
  1. **The heading's plus sign** becomes a menu with **New Smart Collection…** and **New Group…**, greyed as the plus sign is today.
  2. **The window of a new group:** Name and Group, Save and Cancel. Rename… on a group opens it with the name alone. Save is greyed
     with the reason for an empty name and one that another group in the same place has; a collection may have it (K-Q229).
     The new group's row is seen; no tab opens.
  3. **The field Group** in both windows: Top Level, then the groups as the tree has them, indented. A new collection or
     group starts in the group whose tab is shown, otherwise at the top level; so does Save as Smart Collection…. In Edit it shows
     the collection's group; another one moves the collection in the same write as the rules. The name is checked in the group chosen.
  4. **Move to Group…** on a collection and on a group: a window with the same list and the buttons Move and Cancel. Move is greyed, with
     the reason, where the name is taken (K-Q224), and for a group itself and those in it; it is greyed alone for where it is already.
     It works for a collection that cannot be opened, whose rules stay as they are in the file.
  5. **Remove…** on a group asks first. The question names the group and says that its collections and groups are kept and move up one
     level, and that no image is touched. Its tab closes (K-Q227); a click on Remove for an empty group asks too.
  6. **After each save** the rows, tabs and numbers follow as after a collection's save. The groups above a new or moved row are unfolded.
  7. **Every refusal says why** and changes nothing, as for a collection (K-Q208, K-Q210, K-Q217): the file changed by another
     program, the catalog closed, and the group, or the place chosen, gone or changed since the window opened.
  8. **Texts that name a collection** tell two of the same name apart by their group: the questions, and the message about folders
     that could not be saved, where two of one name are two (`save_followed_folders` joins them today).
  9. **The new windows and the question hold the program** wherever `collection_window` and `remove_collection_question` do: keys, dropped
     files, other dialogs, the close of the program. Escape closes the topmost alone.
- **Tests to add:**
  - through the drawing and the clicks, for each of points 1 to 6: the file, the rows, the tab and the unfolded groups afterwards;
  - every refusal of points 2, 4 and 7, with the file byte for byte as before;
  - Remove… on a group that holds collections, groups and one collection that cannot be opened: all are left with their rules;
  - through the key loop (as the collection's window has): shortcuts do nothing under each new window, Escape and Enter as there;
  - two collections of one name in different groups in each text of point 8;
  - a list of 10,000 groups in each other opens in the window without a wait and without a crash.
- **Not in this task:** dragging rows; several rows at once; an undo.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions,
  except those that click the plus sign itself.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 4 of the chain. Waits for its cold read |
