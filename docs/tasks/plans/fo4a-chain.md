# ADR 0035 FO4a: the chain

**The split approved by the owner, 2026-12-20** (proposed by the reviewer the same day). The shell for a
folder renamed or moved within one drive (ADR 0035 §2.1–§2.8, §5 FO4a), split into three parts
with a hand check each (`docs/tasks/reviewing.md` §6 point 4): the user notices three things —
Rename Folder…, Move Folder To… with its folder choice, and dragging. Part 1 builds the run that the
other two only give a target to.

Built on: `rawstride-metadata`'s `folder` module (T632: `check`, `apply`, `FolderChange::undo`,
`Refusal`); the catalog's `Change::FollowFolderMove` (T634); the watcher's `set_folders` and
`wait_until_applied` (T247); U9b's undo list (`moves.rs`, `UndoMoves`, images only today); the
favourites and recent folders in `settings.rs`; `pick_folder` (File ▸ Open Folder…). Taken up from
the plan's "Taken up when a step is written": `OpenFileOrPermissionDenied` gets a sentence naming
both causes; the refusals that need the shell's state (§2.5) are built here; after a move the shell
sends `FollowFolderMove`, reads the new place where the catalog removed rows or had none and it lies
in a catalog folder, and shows `FolderHeld`, `NestedRoot` and `FolderOutsideRoots` in the Tasks
error list.

No task number is given until the task before it is Done (§6 point 5).

**Chain review (2026-12-20, a fresh agent; the reviewer checked its cited lines):** the order
holds; tasks 1 and 2 need nothing from the later ones. Its findings are written below as
requirements ("Chain review:") of the task they concern. The owner decided the same day: the
release of a whole folder is a task of its own (task 3, added to FO4a1), and FO-Q23–FO-Q27 in
ADR 0035 §4 (written into tasks 2, 4, 5 and 7 below).

## Part FO4a1: Rename Folder… (the independent code review of FO4a, then the hand check)

The step's one independent code review comes here (owner, 2026-12-20): this part holds everything
that moves the folder and makes the kept paths follow; FO4a2 and FO4a3 only give it a target. A
task of the later parts still gets `reviewing.md` §8 point 3's extra review where that rule applies.

1. **The folder change as a request to the metadata worker** (`rawstride-metadata`, `worker.rs`).
   The user notices nothing yet. A rename or move of one folder, and its undo, run after every write
   already sent to the worker (FO-Q10); the answer carries the old and new path or the `Refusal`.
   Protects the files: no change runs while a write to an image in the folder is still waiting; one
   call, nothing overwritten (T632's `apply`).
   - Chain review: the answer gives the old path as the shell sent it and the new path built from
     it (its parent joined with the new name, or the target joined with the folder's name), never
     `FolderChange`'s canonical `\\?\` paths, which the catalog refuses as a network path
     (`catalog_volumes.rs:54`) and the tabs would not match.
   - Chain review: the undo request carries old, new and the kind (rename or move) as plain paths
     and builds the inverse change itself through `apply`, since `FolderChange` cannot be rewritten
     after a later rename of a parent (`folder.rs:79`, `folder.rs:241`).
2. **What follows a moved folder, in plain Rust** (a new shell module and its text module). The user
   notices nothing yet. From the old and new path: which open tabs are opened again on the new
   path, with their marking, current image and filter carried by file name, their ratings,
   metadata and thumbnails read again (FO-Q28, owner, 2026-12-21: making every per-path cache
   follow would not fit one task); favourites and recent folders; the import's
   destination folder, backup folder and metadata template file (FO-Q25, FO-Q29); the image steps of the undo list that
   point into the folder; the catalog's `FollowFolderMove` and whether the new place is read
   afterwards. The shell-state refusals (§2.5): while an import runs, its destination and backup
   folder, a folder inside one and a folder holding one are refused (FO-Q23, FO-Q29); any catalog work on that disk — the
   check, indexing, reads after a write — makes the command wait (FO-Q9, FO-Q24). One sentence per
   `Refusal` and per catalog refusal (§2.8). Protects the files: a path is only rewritten when it
   lies at or under the old folder, compared as Windows compares paths.
   - Chain review: catalog tabs (files from many folders, no folder of their own) follow too: their
     files under the old path with their marking; their follow answers read before the
     `FollowFolderMove` write are thrown away, as after an image move (T609).
   - Chain review: in each image undo step, the image and every `Moved` `from` and `to` are
     rewritten each on its own (an X move stays inside the folder, a P move may leave it).
3. **The whole folder held** (the crates that open image files; added by the owner, 2026-12-20).
   The user notices nothing yet. Each reader that opens files gets a folder hold: the view core
   (`rawstride-viewcore`), the thumbnail worker (`rawstride-thumbcache`), the histogram reads and
   the three inspect readers (`inspector.rs`, `orientations.rs`, `sort.rs`). A hold refuses new
   opens at or under the folder, tells without blocking whether a file there is still open, and is
   ended only by an explicit call; task 4 wires it. Protects the files: Windows does not refuse the
   change because RawStride itself holds a file. Chain review: today's release covers one image
   and does not hold it (`rawstride-viewcore/src/core.rs:737`, `release_for_move` in
   `safe_write.rs:76`), so the loupe or the prefetch could open a neighbouring file again before
   the move.
   - Re-read of task 3 (2026-12-20, a fresh agent; the reviewer checked its cited lines): the
     thumbnail worker's `pause` does not wait for a read already running and the shell resumes it
     every frame (`rawstride-thumbcache/src/worker.rs:415`, `main.rs:15021`); the histogram reads
     wait per path; three more readers open files. Hence a hold in each, about seven files.
   - Re-read: the holds live in the shell's readers, not in the metadata worker's release, which
     would need a new `ImageCheck` method that every implementation must give
     (`safe_write.rs:70-76`, T184) and go past eight files (reviewer's choice).
   - Re-read: the folder hold is kept apart from the view core's per-image release list, whose
     `end_release` removes one exact path (`rawstride-viewcore/src/state.rs:2739`), so an image
     write's release never lifts a folder hold.
   - Re-read: a hold matches "at or under the folder" by path component without regard to case,
     as `deletes::same_path` (`deletes.rs:17`), with relative paths (a folder given on the command
     line) resolved; the simplest form is a match function given by the shell.
4. **Rename Folder… in the menus, and the run** (`main.rs`, its text modules, glossary). The user
   notices: "Rename Folder…" in the right-click menus of a tree folder, a folder tab, a favourite,
   a recent folder, a catalog tree folder found on disk (FO-Q26), and in the File menu; the window
   with the name field, checked as typed, "Rename" greyed with the reason (§2.2); after it the
   tabs, favourites, recent folders, the import's paths and the catalog follow; the status line
   says what was renamed; a refusal by Windows in the status line and the Tasks error list.
   Protects the files: waiting ratings are sent first, the folder is released (task 3), the watches
   of the folder and every open folder inside it end and are confirmed ended before the request;
   on any refusal the watches start again and nothing has moved; each following part is done even
   if another fails.
   - Chain review: the run takes either change (rename or move to a folder) and lists a tab open on
     the target folder again (ADR 0035 §2.6), so tasks 7 and 9 only call it and FO4a1's reviewed
     code is not changed by the later parts.
   - Chain review: the watch set is rebuilt from the tabs every frame (`main.rs:8804`); the folder
     and every folder under it are left out of it (as for a drive being ejected) from the first
     step until the paths have followed or the refusal is handled; lifting that is the restart.
   - Chain review: the request is sent only when no write is waiting for any image under the folder
     (ratings, rotation, capture time, the editor, templates); until the change and its following
     are done, no new write for a path under the folder is queued — the keys wait or say why.
   - Chain review: a folder change counts as busy beside image moves, their undo and deletes
     (`main.rs:15971`, `main.rs:16496`): X, P, Delete and Ctrl+Z wait or say so; the folder commands
     are greyed with the reason while one of those runs or another folder change waits.
   - Re-read of task 3: once the writes sent before the command are answered (FO-Q10), the shell
     starts task 3's holds and waits frame by frame, without blocking, until no file under the
     folder is open, with a time limit, then sends the request; the status line says the folder is
     being renamed meanwhile. The holds end after a refusal at once; after a success only when the
     tabs under the folder are opened again on the new path (task 2, FO-Q28); and also when the worker's
     answer is lost. A refusal after a hold that timed out names RawStride's own reading as the
     likely cause, not another program.
   - Review of T635: a move's answer is the target joined with the folder's name **as sent**,
     while Windows keeps the name on disk; the request sends the folder's long name in its letter
     case on disk (never an 8.3 short name), or the following compares without regard to case.
   - Review of T636: the catalog matches `FollowFolderMove`'s `from` byte for byte
     (`rawstride-catalog/src/schema.rs:315`), and `catalog_follow_change` keeps the old path's
     spelling below the parents it shares with the new place; a path in another letter case (a
     folder given on the command line) makes the catalog not follow, without a word. The old path
     given to it is spelled as on disk in every part, read before the request while the folder
     still exists.
   - Cold read of T637: reads held back by the holds run on the old paths when the holds end and
     can only answer "no value" (no capture time, no orientation, an Info error); after a success
     they are dropped by path, and the sort asks again for the new paths. The Info section keeps
     one read in flight (`inspector.rs:415`), so it waits while that read is held. T637's
     `allow(dead_code)` on `ExifReader`'s hold method is removed here.
   - Chain review: RawStride started inside the folder (its working directory, `main.rs:16133`)
     makes Windows refuse; this case is found and said, or the working directory is set elsewhere
     at start with relative paths still resolved.
5. **Ctrl+Z for a folder** (`moves.rs`, `main.rs`). The user notices: Ctrl+Z renames the folder
   back, with the same following and messages as 4; the folder step shares U9b's list of 20 with
   image moves. Protects the files: an undo Windows refuses (a file open, the old name taken since)
   leaves the folder where it is, says so, and the step is removed from the list, as for images
   (FO-Q27, `main.rs:16396`).
   - Chain review: task 2's rewrite also covers the folder steps in the list; after a successful
     undo the same following runs again, the remaining undo steps included.
   - Re-read of task 3: the undo holds the folder at its current (new) path, started and ended as
     in task 4.

## Part FO4a2: Move Folder To… (hand check after it)

6. **The folder choice window** (a new shell module, its texts; reused by ADR 0021's shell steps
   and N6). The user notices: a window that offers the favourites and recent folders and a button
   for the folder dialog; a target not allowed is shown with its reason (the folder itself or one
   inside it, its current parent, a card, a folder already holding one of that name, another drive
   with the line that it comes later, until FO4b).
7. **Move Folder To… in the menus** (`main.rs`). The user notices: "Move Folder To…" beside
   "Rename Folder…" in the same six places (the catalog tree's included, FO-Q26); the move runs as
   4 and is undone as 5. Protects the files: the target is checked again by `apply` just before the
   call.

## Part FO4a3: Dragging (hand check after it)

8. **The drag, in plain Rust** (a new shell module, its texts). The user notices nothing yet. A drag
   starts after a few pixels; the target under the pointer, allowed or not, with the line "Move to
   …"; a closed folder held about one second opens; the tree scrolls near its edges; Esc or a
   release outside a target cancels (§2.4, FO-Q17, FO-Q18). Protects the files: no drop is sent for
   a target not allowed, or one that changed between the hover and the release.
9. **Dragging in the folder and catalog trees** (`main.rs`). The user notices: a folder dragged onto
   a tree folder, a favourite or a recent folder moves at once, without a question; the target
   marked as a hovered row (rule 14), the pointer shows a target not allowed; a drop on another
   drive refused with the line that it comes later; Ctrl+Z undoes it. Protects the files: a click
   still opens the folder; the move runs as 4.
   - Cold read of T643 (task 8): the tree, catalog, favourite and recent rows sense clicks only
     (`Sense::click()`, `main.rs:26759`, `27164`, `27242`, `27336`) and must sense drags too; a
     folder is opened only on task 8's click verdict, never also on egui's `clicked()`, so one
     release never both opens and drops. The drop starts the run as T642's `start_chosen_move`
     does (the target spelled as on disk, checked again).
