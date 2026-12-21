# T644. Dragging folders in the folder and catalog trees — Done

- **Why:** ADR 0035 FO4a, §2.1, §2.4 (FO-Q4, FO-Q17–FO-Q20), §2.3 (FO-Q34, FO-Q37), §2.5;
  task 9 of `plans/fo4a-chain.md`, the last of FO4a. T643 built the drag's rules
  (`rawstride::FolderDrag`); T642's `start_chosen_move` starts T638's run with
  `FolderAction::MoveTo`. This task wires the drag into the library and draws it.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/glossary.md` (only if
  a text is added), `docs/test-inventory.md`.
- **Model:** Opus — a drop moves a folder of the owner's images at once, without a question.
- **Looks like:** the target marked as a hovered row (`paint_folder_row` with `hovered`, the
  library's own rows, rule 14), never egui's default drag look; the line beside the pointer in
  the tooltip layer at an offset from the pointer, as the map drag's pile (`paint_map_drag`), with
  the colours of the library's text.
- **What the user will notice:** in the Folders view, a folder in the folder tree (not a drive),
  dragged a few points, follows the pointer with the line "Move to …"; an allowed target (a folder
  or drive in the tree, a favourite, a recent folder) is marked as a hovered row. In the Catalog
  view, a catalog tree folder found on a connected disk is dragged in the same way onto another
  such folder (the two trees are never shown together, `draw_library`). Over a target not
  allowed, the pointer shows that the drop is not allowed and the line gives the short reason
  ("Moving to another drive will be available in a later version." for another drive); a
  collapsed folder held about one second opens; the tree or list scrolls near its edges; a
  release on an allowed target moves the folder at once, without a question, as Move Folder To…
  does (the status line, the following, Ctrl+Z); Esc or a release elsewhere cancels and the
  status line says why when there is a reason. A click, Enter or Space still opens the folder;
  the triangle and the right-click menus work as today.
- **What:**
  1. **Sources and clicks:** the folder tree's and the catalog tree's folder rows sense drags as
     well as clicks. For the pointer, a source row opens its folder only on T643's `Click`, never
     also on egui's pointer click, so one release never both opens and drops; Enter and Space on
     a focused row open it as today (`library_has_focus`). The favourite and recent rows are
     targets only: they keep their click sense and open as today.
  2. **Targets and the row under the pointer:** while egui drags the source row, no other row
     reports `hovered()`; the row under the pointer is found by the pointer's position among the
     rows drawn this frame (folder tree rows, drives included; favourites; recents; in the Catalog
     view the catalog tree's folder rows, not its disk rows), with its name and whether it is a
     collapsed tree row. The source row is not painted as hovered while it is dragged.
  3. **The plumbing:** the drag's state (`FolderDrag`, the key a path in the Folders view, a
     `CatalogRowId` in the Catalog view) lives in the shell and is driven once per frame with the
     pointer, **egui's input time** (`ctx.input(|i| i.time)`, never `Instant`, so tests step it), the
     button (held, released, or lost without a release), the row under the pointer, and the
     visible top and bottom of the library scroll area under the pointer. `draw_library` and its
     row functions get what they need (the press, the target to mark, the source being dragged)
     and report the rows' places and each scroll area's visible rectangle; the scroll amount is
     applied to that area by the frame's time. The order within the frame is the task agent's.
  4. **The checks:** a target's check is the Move Folder To… window's (`check_target_path`, then
     `folder::check` with `Change::MoveTo`, the reason by `folder_target_reason`), a catalog row
     resolved through `connected_folder` only inside it; the source's check is
     `open_move_folder`'s (its spelling on disk, FO-Q35), pulled into one function both use; a
     catalog source not connected gives `refusal_text(…, Missing)`.
  5. **The drawing:** the target marked as a hovered row only while it is allowed; the
     not-allowed cursor over a target not allowed; the line beside the pointer; `open` turns the
     row open (`LibraryAction::Toggle` or `ToggleCatalogRow`).
  6. **The drop** starts the run through the same code as T642's `start_chosen_move` (the target
     spelled as on disk, checked again, the run at the catalog wait, FO-Q38's checks included),
     not a copy of it. That code refuses, with the status line, when a folder run already exists
     or `folder_blocked()` is set, and never overwrites `folder_run`. No drag starts while a
     dialog is open or `folder_blocked()` is set (the press is then a click); a drag under way is
     cancelled the frame either becomes true (as `check_map_drag` does for the map drag).
  7. **Esc** during a drag cancels it and does nothing else that frame, beside the map drag's Esc
     in the key loop; a cancel's sentence (`Cancelled(Some(…))`) goes to the status line.
  8. Off Windows (`open_move_folder` and `start_chosen_move` are `#[cfg(windows)]`) no drag starts.
- **Protects the files:** a drop only through T643's `Drop` (the key marked in the frame before,
  checked again); a click never moves; no second run and no drop while another change or an image
  move runs; the move runs as T638's run unchanged.
- **Tests to add** (on Windows, through pointer events and the drawing, the folders on temporary
  disk, as T642's `rename_folder` and `folder_menus` tests; a move waited for until `folder_run`
  is `None`; the hold time stepped by egui's input time, no sleep):
  - a tree folder dragged onto another tree folder, a favourite and a recent folder: moved, the
    tab follows, the status line says what was moved; Ctrl+Z moves it back;
  - in the Catalog view, a catalog tree folder dragged onto another: moved, the catalog follows;
  - a press and release on a tree row without moving: the folder opens, nothing moves; Enter on
    a focused row opens it; a favourite clicked opens; a drag released on its own row or outside
    a target: nothing moves;
  - a target not allowed (the folder itself, one inside it, one holding a folder of that name):
    not marked, the not-allowed cursor, the reason as the line; released there: nothing moves;
  - a collapsed tree folder held over for the hold time opens;
  - Esc during a drag, through a frame that runs the key loop (`draw`, not only `library_frame`):
    cancelled, nothing moves, no other Esc action;
  - an image move started during a drag: the drag cancelled, no drop; no drag while one runs.
- **Not in this task:** another drive's question (FO4b); dragging images (ADR 0021); catalog disk
  rows as targets.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 9). Reviewer's choices: catalog tree folders are targets as well as sources (ADR 0035 §2.1 names "the tree"; FO-Q26 gives the catalog tree the same menus); no drag starts while the folder commands are greyed. Waits for its cold read |
| 2026-12-21 | Open | Cold read (fresh agent; the reviewer checked its cited lines: `main.rs:26598`, `main.rs:16393-16428`, `main.rs:11987-11999`, `main.rs:21409-21426`): written in by the reviewer: the catalog tree and the folder tree are never shown together, so a catalog source has catalog folders as targets and the folder tree's sources the tree, favourites and recents (reviewer's choice; drives in the folder tree are targets, catalog disk rows are not); `start_chosen_move` neither checks `folder_blocked` nor keeps an existing `folder_run`, so the shared code refuses then, and a drag is cancelled when a dialog opens or a folder change or image move starts mid-drag (point 6); Enter and Space keep opening a focused row and the favourite and recent rows keep their click (point 1); the row under the pointer found by position, the source not painted hovered (point 2); the drawing functions' inputs and outputs named, egui's input time for the hold (point 3); the Esc test through `draw`; off Windows no drag. Nothing found that needs the owner; the wrong-folder protection holds (`folder_drag.rs:196-206`) |
| 2026-12-21 | Ready for review | Wired FolderDrag into both trees and the folder lists, sharing source and target checks and the guarded move start with Move Folder To…. Added ten Windows tests and updated the inventory. Ordinary check.ps1 all OK, 5027 passed, 161 ignored, 0 failed. Owner hand check pending. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD e8f38f9713552b333107ed3c433675ddb2fd23c9<br>Tested state: files eba8a2d542402a5155d7b2cced7407360b2d9a49fbd22f0bb073472727a9c17b<br>Tested state at end:<br>Tested state: HEAD e8f38f9713552b333107ed3c433675ddb2fd23c9<br>Tested state: files eba8a2d542402a5155d7b2cced7407360b2d9a49fbd22f0bb073472727a9c17b<br>Tested state: unchanged during the run |
| 2026-12-21 | Open | Review: sent back. The reviewer's ordinary `check.ps1` all OK (5027 passed, 161 ignored, 0 failed; the same `Tested state` as the row above, unchanged during the run), no clippy warnings; only the named files changed. The drop, the checks before it, the shared start of the move, the cancelling and Esc follow the task; no path found that moves a folder by a click, to a target not allowed or while another change runs. Left to do, all in `main.rs`: **(1)** an allowed target that is also the selected row (the folder open in the tab) gets the hovered background over the selection, but its name, icon and triangle keep `selection_text`: in the light theme white on `0xd4` grey, a contrast of about 1.5:1, so the name of the folder to drop on is nearly unreadable. Draw such a row with the colours of an ordinary hovered row, in both trees, with a test in the light theme that the marked row's text is `text`. **(2)** a hovered source row loses its hover colour already when the button is pressed, since `pointer.active` is set by the press, so every ordinary click blinks; point 2 says only while it is dragged. Keep the hover until the drag has started, with a test. **(3)** a row pressed while the folder commands are blocked and released after the block has ended does not open: `clicked` drops egui's pointer click although no press was taken. Such a press is a click (point 6); let egui's click open the row when the drag did not take the press, with a test |
| 2026-12-21 | Ready for review | Addressed all three review findings. Both trees use ordinary hover colours for the text, icon and triangle of a selected drop target. A pending click keeps its hover until dragging starts. A press handled by egui stays a click when the block ends before release. Added three Windows regression tests and updated the inventory. Ordinary check.ps1 all OK, 5030 passed, 161 ignored, 0 failed. Owner hand check pending. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD e8f38f9713552b333107ed3c433675ddb2fd23c9<br>Tested state: files 28e6865b7d63ee2ab91777d828addf9168a1726e7a17f2cee03512b59461d5eb<br>Tested state at end:<br>Tested state: HEAD e8f38f9713552b333107ed3c433675ddb2fd23c9<br>Tested state: files 28e6865b7d63ee2ab91777d828addf9168a1726e7a17f2cee03512b59461d5eb<br>Tested state: unchanged during the run |
| 2026-12-21 | Done | Review of the second run: the three findings are corrected, each with a test that goes through the pointer and the drawing. The reviewer's ordinary `check.ps1` all OK (5030 passed, 161 ignored, 0 failed; the same `Tested state` as the row above, unchanged during the run), no clippy warnings; only the named files changed; no text added, so the glossary is unchanged. Theoretical, stays here: a press taken by the drag is cancelled, not a click, if a folder or image change starts before its release. No other leftovers. CHANGELOG: an Added line for the dragging. FO4a3 awaits the owner's hand check |
