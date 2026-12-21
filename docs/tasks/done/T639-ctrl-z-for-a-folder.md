# T639. Ctrl+Z for a folder — Done

- **Why:** ADR 0035 FO4a, §2.7 (FO-Q13, FO-Q27, FO-Q31–FO-Q33), with §2.5, §2.6 and §2.8 as for the change
  itself; task 5 of `plans/fo4a-chain.md`, the last of part FO4a1. T635 gave the metadata worker
  its undo request (`undo_folder_change`, answered with `FolderChangeUndone`); T638 runs a rename
  or a move of a folder in the shell. This task puts the change in U9b's undo list and runs its
  undo the same way.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/moves.rs` (the undo list),
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/metadata.rs` (the undo's answer passed on,
  as `take_folder_answer` does for the change), `crates/rawstride/src/folder_change_text.rs`,
  `crates/rawstride/src/lib.rs` (`pub use`), `docs/glossary.md` (only if a new term is needed),
  `docs/test-inventory.md`.
- **Model:** Opus — it renames or moves a folder of the owner's images back; a fault lets the
  undo list point at the wrong folder after a later change.
- **What the user will notice:** after a folder is renamed (or moved, once FO4a2 gives a target),
  Ctrl+Z and Edit ▸ Undo Move put it back under its old name and place. The tabs, favourites,
  recent folders, the import's paths, the catalog and the folder tree follow back, and the status
  lines say what is happening and that it was an undo: "Renamed … back to …", "Moved … back to …"
  (FO-Q33; the menu item stays "Undo Move"). A folder step and image steps share one list of 20
  (`UNDO_STEPS`), newest first.
- **What:**
  1. **The undo list** holds a folder step beside image steps: the old path (as T638 point 2
     sends it), the new path from the worker's answer, and the kind (rename or move). It is pushed
     after a successful change, not after its undo. The oldest step of either kind is dropped past
     `UNDO_STEPS`. `forget_deleted` leaves folder steps as they are (a delete sends files, never a
     folder).
  2. **Following:** `UndoMoves::folder_moved` also rewrites each folder step's paths, each on its
     own: the **new** path where it is at or under the changed folder, the **old** path only where
     it lies strictly under it (a parent's change). The old path names a place left empty, so a
     later change of a folder exactly there (another folder given that name, or the same folder in
     another letter case) is not this step's folder and must not rewrite it; the worker takes the
     name to restore from the old path. After a successful undo, the same following runs as after
     a change, the remaining steps of the list included.
  3. **The run:** Ctrl+Z on a folder step runs as T638's points 1–6, with the folder's current
     (new) path in place of the old one: its spelling on disk read before the request, the holds
     and the watches on it, the request sent with `undo_folder_change` (old, new, kind) and its
     answer taken from `FolderChangeUndone` (today dropped in `metadata.rs`). After a success the
     following of T638 point 4 runs from the current path to the path in the answer; after a move's
     undo, a tab on the folder it came from (the move's target) is listed again.
  4. **Refused before anything is sent** (an import, catalog work on the disk, an image move, its
     undo or a delete, RawStride started inside the folder, the holds or the watches not done in
     time): nothing moves, the step stays on the list, and the status line says why. The undo has
     no window: it never enters or goes back to the window's phases (`FolderRun::window`, which
     draws "Rename Folder" with Cancel and lifts the guards of point 6), neither at the first check
     nor at `before_change`'s second check after the holds; there it is refused as here, and the
     holds end and the watches start again. For catalog work the undo is refused, not kept
     waiting, with its own sentence: it can be undone when the catalog has finished (FO-Q31).
     The folder now at the step's new path is acted on as it is, even if it was renamed outside
     RawStride and another folder took the name (FO-Q32, an accepted limit).
  5. **Refused by Windows** (a file open, the old name taken since, the folder gone): the folder
     stays where it is, `refusal_text` in the status line and the Tasks error list, the holds end,
     the watches start again, and the step is removed from the list (FO-Q27). **The answer lost:**
     as T638 point 5; the disk is looked at for the current path and the path the worker builds
     (a rename: the current path's parent joined with the old path's name; a move: the old path's
     parent joined with the current path's name), not the old path as stored. The folder at that
     path and not at the current one: a success (point 3). Otherwise the step is removed, as for a
     refusal by Windows, with T638's sentence. A change (not an undo) confirmed only by looking at
     the disk pushes its step as one with an answer does.
  6. The guards of T638 point 3 hold during the undo as during the change; Ctrl+Z while an image
     move, its undo, a delete or a folder change runs or waits says so, as today.
  7. **Texts** (`README.md` rule 13, in `folder_change_text.rs`): the status lines while the undo
     runs and after it ("Renamed … back to …", "Moved … back to …", FO-Q33) and the catalog-work
     sentence of point 4.
- **Tests to add** (through Ctrl+Z, Windows where the disk changes, threads followed as T638's
  tests do, `docs/TESTING.md` §4.8; readers idle before each Ctrl+Z, and in the tests with two
  Ctrl+Z the first run ended — no folder run left — before the second):
  - `moves.rs`: a folder step and image steps in one list, popped newest first, the oldest dropped
    past 20; `folder_moved` rewrites a folder step's paths each on its own, a parent's change
    both, a change of a folder exactly at the old path (another folder renamed to that name, a
    change of letter case) not the old path; `forget_deleted` leaves a folder step;
  - a rename, then Ctrl+Z: the folder back on disk under its old name, a tab on it and one on a
    subfolder back on the old paths with their marking, a favourite followed back and saved, the
    status line "Renamed … back to …", the old folder watched, the list empty;
  - X on an image in a folder, a rename of that folder, Ctrl+Z twice: the folder back, then the
    image back from `_rejected` in the folder's old name;
  - a rename of a child, then of its parent, Ctrl+Z twice: both back under their old names;
  - a move set directly as the run's action (no menu item yet), then Ctrl+Z: the folder back in
    its old parent;
  - a file in the renamed folder held open without delete sharing: the undo refused, nothing
    moved, the sentence in the status line and the Tasks error list, the step gone, the folder
    watched again;
  - catalog work on the disk (the shell put in that state directly): Ctrl+Z refused with its
    sentence, the step still on the list, no "Rename Folder" window; the same when the catalog
    work starts after the holds (at the second check).
- **Not in this task:** Move Folder To… and dragging (FO4a tasks 6–9); another drive (FO4b, not
  undone, §2.7); a redo.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 5, with the chain's requirements and the re-read of task 3). Reviewer's choices: a refusal before the request keeps the step on the list, a refusal by Windows removes it (FO-Q27); catalog work refuses the undo instead of waiting, since it has no window with Cancel (FO-Q30's wait is for the window); the change's own status texts reused. Waits for its cold read |
| 2026-12-21 | Blocked | Cold read (fresh agent; the reviewer checked its cited lines: `folder_change.rs:46`, `worker.rs:1365-1393`, `main.rs:2383`, `main.rs:16340-16344`, `main.rs:20792`): point 2: a step's old path follows only a parent's change, never a change exactly at it (else a later rename to that name, or of the letter case, makes Ctrl+Z restore the wrong name), with a test; point 4: the undo never enters the window's phases, and is refused also at `before_change`'s second check after the holds (else it would show "Rename Folder" and rename back by itself later, with the guards off); point 5: the lost answer looks at the path the worker builds, the step removed when it cannot be confirmed, a change confirmed from the disk pushes its step; tests: each Ctrl+Z after the previous run has ended. Waits for the owner: whether catalog work refuses the undo or lets it wait quietly; a folder renamed outside RawStride and another taking its name; the undo's status texts |
| 2026-12-21 | Open | The owner approved the three proposals (ADR 0035 §2.7, §4): FO-Q31 catalog work refuses the undo and keeps the step; FO-Q32 a folder changed outside RawStride is an accepted limit (`known-limits-accepted.md`); FO-Q33 the undo's own status lines. Written into points 4 and 7, the notice and a test |
| 2026-12-21 | Ready for review | The undo list holds `UndoStep::Images` or `UndoStep::Folder` (`FolderStep`: old, new, kind), pushed after a change (also one confirmed from the disk), not after its undo; `folder_moved` follows a folder step's new path at or under the change, its old path only strictly under it. Ctrl+Z on a folder step runs T638's phases from `Writes` with no window (`FolderRun::undo`), sends `undo_folder_change` and takes `FolderChangeUndone` (`take_folder_undo_answer`); refusals before the request (`folder_checks`, at the start and after the watches) push the step back with the status line only; Windows' refusal or an unconfirmed lost answer removes it. New texts `RenamingBack`, `MovingBack`, `RenamedBack`, `MovedBack`, `UndoCatalog`; no new glossary term. Existing `moves.rs` tests changed only in their expected values' type (`UndoStep::Images(…)`), and T638's `FolderRun` literal got `undo: None`. Readers in the Ctrl+Z tests are covered by the sheet's 120 s hold limit, as in T638's tests. Ordinary check.ps1 all OK, 4983 passed, 0 failed, 161 ignored, no clippy warnings. Owner hand checks not run.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7286073a280093c86857afd0bbb533273dfc9fa4<br>Tested state: files 310bd9155c794d3fcd0e093d6436654d4d84299e1d73da4eb67998081b04a10e<br>Tested state at end:<br>Tested state: HEAD 7286073a280093c86857afd0bbb533273dfc9fa4<br>Tested state: files 310bd9155c794d3fcd0e093d6436654d4d84299e1d73da4eb67998081b04a10e<br>Tested state: unchanged during the run |
| 2026-12-21 | Done | Review: the reviewer's `.\tools\check.ps1` all seven steps OK, 4983 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's (HEAD 7286073a, files 310bd915…); only the named files changed (five code files in one crate: no extra code review, `reviewing.md` §8 point 3). Points 1–7 are there: `UndoStep` with `FolderStep`; `folder_moved` follows a step's old path only strictly under the change, tested with another folder taking the name and a change of case; the undo starts at `Writes` and `folder_checks` refuses it (never `Ok(false)`) at both checks, tested at the second; a refusal before `Sent` pushes the step back with the status line only, after `Sent` removes it; the lost answer builds the path as the worker does; the move's undo lists its old target again; texts per FO-Q31 and FO-Q33. Accepted as it is: the Ctrl+Z tests rely on the 120 s hold limit instead of waiting for idle readers, as T638's tests; the lost answer of an undo has no test (none asked). Leftovers: none. Change log: the Rename Folder… line extended. Next: the owner's hand check of part FO4a1 (Rename Folder… and Ctrl+Z for a folder); FO4a2's task 6 is written after it |
