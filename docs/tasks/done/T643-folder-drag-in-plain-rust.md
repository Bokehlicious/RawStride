# T643. The folder drag, in plain Rust — Done

- **Why:** ADR 0035 FO4a, §2.4 (FO-Q17, FO-Q18, FO-Q20), §2.3 (FO-Q34, FO-Q37); task 8 of
  `plans/fo4a-chain.md`, the first of part FO4a3. Task 9 lets a folder be dragged in the folder
  and catalog trees onto a tree folder, a favourite or a recent folder; this task builds the drag's
  rules without drawing, so they can be tested without a window. The move itself is T638's run
  with `FolderAction::MoveTo`, as Move Folder To… (T642) starts it.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/folder_drag.rs` (new, plain Rust),
  `crates/rawstride/src/folder_drag_text.rs` (new), `crates/rawstride/src/lib.rs` (`mod`,
  `pub use`), `docs/glossary.md`, `docs/test-inventory.md`.
- **What the user will notice:** nothing yet; task 9 draws it.
- **What:**
  1. **The drag's state** (`folder_drag.rs`), driven by the caller frame by frame with the
     pointer's position, the time (given, never read from the clock inside) and what lies under
     the pointer, and whether the button is still held: a press on a folder of the folder tree or
     the catalog tree (ADR 0035 §2.1), then movement. A drag starts only when the pointer has
     moved a few points (egui's unit, a named constant, about 6 points, as egui's own click
     distance) from the press with the button held; before that, a release is a click and the
     state says so. **The module's verdict is the only one** task 9 uses: a folder is opened on
     its click, never also on egui's `clicked()`, so one release never both opens and drops.
  2. **The target under the pointer**, given by the caller as a key of the caller's own type (a
     path in the folder tree and in the favourite and recent lists, a `CatalogRowId` in the
     catalog tree: generic, so the catalog's folder on disk, `connected_folder`, which reads the
     drives, is resolved only by the check), with its row's name and whether it is a collapsed
     tree row, or none. Its reason comes from a check function the caller gives, which resolves
     the key and returns the target's folder or its short reason as a `String` (the caller uses
     T640's `folder_target_reason` and T642's link check, so the module stays plain Rust without
     `cfg(windows)`), called **once each time the key under the pointer changes**, never every
     frame (the check opens the disk, FO-Q36), and the result kept with that key. The state tells
     the caller: the key, whether it is allowed (task 9 marks only an allowed one and shows the
     not-allowed pointer otherwise, FO-Q18) and the line beside the pointer.
  3. **A collapsed tree row held under the pointer** for about one second (a named constant)
     asks the caller once to open it, by its key (the folder tree's `Toggle(path)`, the catalog
     tree's `ToggleCatalogRow(id)`); leaving it and coming back starts the time again.
  4. **Scrolling near the edges:** the caller gives the visible top and bottom of the scroll area
     under the pointer (the library has four: catalog, folders, favourites, recent; each with
     targets scrolls). A pointer within a band inside that area's edge (a named constant) gives a
     scroll amount per second toward that edge, more the nearer the edge; nothing outside the band
     and nothing when the pointer is outside every area, so crossing from the tree to the
     favourites does not scroll the tree.
  5. **The end:** a drop needs a release whose frame has the same key under the pointer as the
     frame before it (the target the user saw marked; a row that moved under the pointer in that
     frame, by a scroll or a folder opened, gives no drop), and that key checked again with the
     same function at that moment and still allowed; otherwise nothing is dropped and the line
     says why. The drop gives the source and the target's folder from that last check. A release
     outside a target, on one not allowed, Esc (a call of its own), or a frame where the button is
     no longer held without a release having been reported (focus lost, Alt+Tab) cancels, without
     a drop. A source that cannot be moved at all (FO-Q35: a card, a drive's root, a link, gone;
     the caller says so when the drag starts, with its sentence) never gives a drop; the line says
     why.
  6. **Texts** (`folder_drag_text.rs`, `README.md` rule 13): the line "Move to {name}" for an
     allowed target, the target's name as its row shows it; for a target not allowed, the short
     reason the check gave (T640's, "Moving to another drive will be available in a later
     version." included, which task 9 shows for another drive); new glossary rows if needed.
- **Protects the files:** no drop for a target not allowed, for one that changed between the hover
  and the release or under the pointer in the release's frame, for a lost button-up, or for a
  source that cannot be moved; a click never becomes a drag, nor a drag a click.
- **Tests to add** (`folder_drag.rs`, plain Rust, positions and times given):
  - a press and a release within the threshold is a click, no drag; past it, a drag;
  - the check called once per change of target (counted), not on frames over the same target;
    an allowed and a not-allowed target with their lines;
  - a collapsed folder opened after the hold time, once; not before (with a tolerance of one
    frame); the time restarted after leaving it;
  - scroll amounts at the top and bottom edges, zero outside the bands, larger nearer the edge,
    zero with the pointer outside every area;
  - a release whose key differs from the frame before (a row moved under the pointer): no drop;
    the button no longer held without a release: cancelled, no drop;
  - a key that is not a path (a stand-in for `CatalogRowId`): the check called with the key, the
    drop gives the folder the check resolved;
  - a release on an allowed target gives the drop; on a target whose check fails at the release
    (the check function changed between hover and release), on a target not allowed, outside a
    target, after Esc and for a source that cannot be moved: no drop;
  - `folder_drag_text.rs`: each text, a placeholder filled.
- **Not in this task:** the drawing, the trees, the cursor and the run (task 9); another drive's
  question (FO4b).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Blocked | Added (ADR 0035 FO4a, chain task 8). Reviewer's choices: the line for a target not allowed gives T640's short reason (as the window, FO-Q34), not only the not-allowed pointer; the check of a target runs once per change of target and once more at the release. Waits for its cold read |
| 2026-12-21 | Open | Cold read (fresh agent; the reviewer checked its cited lines: `library_catalog.rs:47-58`, the library's scroll areas `main.rs:26628`, `26636`, `26946`, `27321`, the rows' `Sense::click()` `main.rs:26759`, `27164`, `27242`, `27336`): written in by the reviewer: the target is a key of the caller's type (a path, or a `CatalogRowId` whose folder on disk only the check resolves, since `connected_folder` reads the drives) and the hover-open asks by that key (points 2–3); the check returns the folder or a `String` reason, so the module stays plain Rust (point 2); the threshold in points, and the module's click verdict the only one (point 1); the edge scroll per scroll area under the pointer, none outside every area (point 4); a drop only when the release frame's key equals the frame before's, and a lost button-up cancels (point 5); tests for these. Sources are the two trees' folders, as ADR 0035 §2.1 already says; the favourite and recent lists scroll at their edges as the trees (reviewer's choice: they hold targets). Nothing found that needs the owner. Carried into the chain's task 9: the rows sense clicks only today and must sense drags too, a folder opened only on the module's click |
| 2026-12-21 | Ready for review | Added the folder drag state and pointer texts with 11 tests. Release requires the same marked key and the same resolved folder. Updated the glossary and test inventory. Ordinary check all OK (5017 passed, 161 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 50944a8615a21bf955a0b278f7a56c5a59909658<br>Tested state: files 0be6d657496dd47e4322efa69167c9386e9c58ec66f1ac4ccc66004d690baa8f<br>Tested state at end:<br>Tested state: HEAD 50944a8615a21bf955a0b278f7a56c5a59909658<br>Tested state: files 0be6d657496dd47e4322efa69167c9386e9c58ec66f1ac4ccc66004d690baa8f<br>Tested state: unchanged during the run |
| 2026-12-21 | Done | Review: the reviewer's `.\tools\check.ps1` all seven steps OK, 5017 passed, 0 failed, 161 ignored, no clippy warnings; same tested state as the agent's (HEAD 50944a86, files 0be6d657…); only the named files changed (two new files and `lib.rs` in one crate: no extra code review). Points 1–6 are there: `FolderDrag<K>` generic over the caller's key, plain Rust without `cfg(windows)`; the threshold 6 points, a release within it `Click`, past it never a click; the source resolved once when the drag starts, a refused source keeping its sentence and never dropping; the target checked once per change of key; the hover-open by key after one second, once, restarted after leaving; the edge scroll only inside the given area, its band halved in a short list; `Drop` only when the release frame's key is the key marked in the frame before, checked again, allowed then and before, and resolving to the same folder (a catalog key whose folder changed is refused with "The destination folder changed."); `DragButton::Lost` and `cancel` give no drop. Ten tests in `folder_drag.rs` with a numeric key standing in for `CatalogRowId`, one in `folder_drag_text.rs`. For task 9: a cancelled drop's sentence (`Cancelled(Some(…))`) needs a place to be shown, the status line as for a refused move. Leftovers: none. Change log: none (the user notices nothing until task 9). Next: FO4a's task 9, dragging in the folder and catalog trees, written from `plans/fo4a-chain.md` and cold read |
