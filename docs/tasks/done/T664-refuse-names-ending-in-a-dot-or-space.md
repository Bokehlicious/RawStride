# T664. Rename Folder… and Move Folder To… refuse a folder whose name ends in a dot or a space — Done

- **Why:** Windows drops a dot or a space at the end of a name when a path is made absolute. With
  `Sommar` and `Sommar.` side by side, Rename Folder… or Move Folder To… on `Sommar.` therefore
  renames or moves `Sommar` (`known-limits.md`, "Renaming and moving folders"; T649's review). Such
  names come from a NAS or a Mac. Delete Folder… already refuses them. Owner, 2026-12-22.
- **What the user notices:** Rename Folder… and Move Folder To… on such a folder, or on a folder
  inside one, open no window. The status line and the Tasks list say that it cannot be renamed, or
  moved, because Windows could read its path as another folder's. A drag of it in the library says
  so beside the pointer and in the status line, as other refused drags do, and moves nothing. As a
  place to move to, such a folder is greyed or refused with a reason. Without the neighbour beside
  it, RawStride may say as today that the folder is missing.
- **What must never happen:** the folder beside it is renamed or moved, or gets a folder moved into
  it.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `folder_change_text.rs`,
  `folder_choice_text.rs`, `lib.rs` (only to export the new texts); `docs/test-inventory.md`.
- **What:**
  1. **The same rule as Delete Folder…** (`names_one_folder` in `main.rs`), asked about the path as
     the user chose it, before `folder_spelling` or anything else makes it absolute: afterwards the
     dot is gone and nothing can be seen. The rule itself is not changed; it also refuses a path
     written with `\\?\`, as Delete Folder… does.
  2. **The folder to change:** Rename Folder… (`open_rename`), and Move Folder To… and the library's
     drag, which share `move_folder_source`.
  3. **The folder to move into:** the favorites and recent folders in the Move Folder window, one
     chosen with Choose Folder…, the row under a drag (`move_target_reason`), and once more when the
     move starts (`start_folder_move`).
  4. **The texts** are functions in the two text modules, in the words of Delete Folder…'s text for
     the same case (`Reason::InvalidPath` in `folder_delete_text.rs`), with "renamed" and "moved"; the
     reason for a place to move to is a short sentence like its neighbours in `folder_target_reason`.
     `Refusal` in `rawstride-metadata` is not changed.
- **Tests to add,** through the menu item, the window and the drag, with real folders side by side
  (`Summer` and `Summer.`, `Winter` and `Winter `) made with `\\?\`, as
  `delete_folder_refuses_a_name_windows_reads_as_its_neighbour` does, which also removes them so:
  - Rename Folder… and Move Folder To… on each such folder and on a folder inside it: no window, the
    text, and every folder still where it was;
  - the drag of one: the same text beside the pointer, and nothing is moved at the release;
  - one as the place to move to, as a favorite, as a chosen folder and under a drag: refused with
    the reason, and nothing lands in the neighbour;
  - in these tests the two neighbours are not in the same list: Favorites and Recent hold them as
    one;
  - the neighbour itself, and a path with `.` or `..` in it, still open the windows.
- **Not in this task:** renaming or moving such a folder correctly; opening one, which opens the
  neighbour and puts the neighbour, under its own name, in Recent;
  Ctrl+Z (a step can no longer hold such a name); the menu items stay as they are, not greyed.
- **Rules:** `AGENTS.md` §3 and §5; `README.md` rule 13 for the texts; no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's decision 2026-12-22, from `backlog.md`). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent; the reviewer checked its main findings in the code). Written in: `lib.rs` for the exports; what a refused drag shows; what is said without a neighbour; a path with `\\?\` is refused as by Delete Folder…; opening `Sommar.` opens and remembers `Sommar`, whose row then names the folder it acts on, so nothing is changed there. Every menu, the drag and the window were found to pass the named places. No question to the owner: the decision was to refuse as Delete Folder… does |
| 2026-12-22 | Ready for review | Done as written. `names_one_folder`, unchanged, is asked before the path is made absolute in `open_rename`, `move_folder_source`, `move_target_reason` and `start_folder_move`. Four new text functions, exported from `lib.rs`; `Refusal` unchanged. 4 new tests (3 with real folders side by side, 1 for the texts). With each of the four checks switched off in turn in a temporary build, at least one of the new tests failed. `check.ps1`: all OK, 5178 passed, 0 failed, 169 ignored, no clippy warnings. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 1c273bce01220e2ec0ccd3dfbcd6b8288a7a2650`; `Tested state: files fe86354e5098b3a9c64590b1a21de055ea57b07c3f5fe6bf17e255631353c945`; `Tested state: unchanged during the run`. Not checked by hand in the running program. The system's folder dialog is not in the tests: they give its answer to `picked`. Seen, not changed: with `Summer.` in Favorites or Recent, choosing `Summer` with Choose Folder… replaces that row and keeps its name, so the row says `Summer.` while the move goes to `Summer`, as chosen |
| 2026-12-22 | Done | Review: approved. The reviewer's `check.ps1` all OK (5178 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. The diff read against every point, and the ways in (the menus, the window, the drag, a catalog row, the folder dialog) followed to the four checks: none makes the path absolute before them. No file outside the list; no independent code review (one crate, no safe write). The decision is FO-Q55 in ADR 0035 (§2.5). The item in `known-limits.md` is removed. Stays here: the row that keeps the name `Summer.` after `Summer` is chosen (seen above); the folder moved into is the one the user chose. No hand check: such folders can only be made with `\\?\`, and the tests use real ones |
