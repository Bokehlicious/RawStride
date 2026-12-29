# T710. H2: the values are read again after a collision — Blocked

- **Why:** ADR 0032 Q-E25; the last of task 4a's three (`plans/h2-chain.md`). After T708 a write keeps what another program saved in the sidecar meanwhile, but RawStride goes on
  showing the stars, the label, the turn and the capture time it had, until the folder is read again. A key pressed then starts from the old value.
- **The user notices:** after such a write the image soon shows what is in the file, in a folder tab and a catalog tab. Nothing is said about it.
- **What must never happen:** a key pressed meanwhile is lost or shown as undone; a failed read clears a value; reads that go on for ever; a read for every ordinary write.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `edit.rs` (`start_over_once`), `exiftool.rs` for the note of a new start, `backend.rs`, `worker.rs`, `test_support.rs`; in the shell `metadata.rs`, `main.rs`, `ratings.rs` and
  `orientations.rs` if their `read` does not do; the crates' tests; `docs/test-inventory.md`. A file with an exhaustive `match` or a literal of a changed type may get its line; say which.
- **Looks like:** no new part and no new text. The new values come as a folder read's do.
- **What:**
  1. **The answers of the four write events** (rating, orientation, edits, capture time) say whether another program's change was met: the write started over, whatever came of it then (written, unchanged, refused, failed); a version was
     kept; or the write was refused as changed or removed. The backend keeps the note of a new start and the worker takes it after each write, so that no report changes and the golden answers stay. An event that never reached a backend says no.
  2. **After such an answer, and after one that leaves the file in doubt** (`NotSafe` with the original `Replaced` or `AtBackup`, `Lost`), the image is read again with one `read_ratings` of that image, sent after the answer. It uses the
     capture time's rereads (`pending_capture_rereads`, `capture_rereads`): their limit, their retry when the queue is full, and what drops them when images leave. An image that waits already is not queued twice. A capture-time write that asks for a reread today asks once.
  3. **The answer goes to all three stores:** `ratings.read`, `orientations.read` and the capture time, for that image only, and only if it is still held. A change of the user's that waits, or was sent after the read, stays shown on top (T709). An image the answer
     does not name has no rating: it is shown so. **A failed read changes nothing** of the stars, the label and the turn; the capture time does as today.
  4. **A reread the capture time alone asked for** (today's) gives its ratings and turn to the stores too; they are as fresh. It must not make `take_stars_found` give an X's own stars (`follow_stars`).
  5. **Catalog tabs** that list the image, under each tab's spelling, get the read stars, label, turn and capture time, for the tab's values as `note_catalog_write` finds them. The changes not answered are not among them.
  6. **What follows new values** follows these as after a folder read: the sort, the star and label filter, the view's and thumbnails' turn.
- **Not changed:** the metadata window's, the inspector's, the filters', the pins' and the histogram's own reads after a write, which come already; the import (its images are listed after their write); the catalog's index, which reads its own writes again.
- **Edge cases:** the image left the tab, was moved or deleted before the answer; a move that waits for the image's writes; a folder read under way with the same image; two collisions after each other on one image; many images of a batch with one collision
  each; a sidecar removed (the image then has no stars, and a RAW's own turn holds); JPEG, TIFF and DNG, which have only the doubt of point 2; closing the program (nothing is waited for).
- **Tests to add:** the note for each of the five writes and each outcome of point 1, and that the next write's answer does not carry it; an ordinary write reads nothing; for each case of point 2 one read, and the other program's stars, label, turn and time shown; a key pressed before
  the reread's answer, before and after it was sent; a failed read; an image that has left; the undo of an X with a collision in the X's own write; a folder tab and a catalog tab, sorted and filtered by stars.
- **Not in this task:** other programs' changes when RawStride writes nothing (`known-limits-accepted.md`); the window's lists; 4b and 4c.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written after T708 was Done, against the code as it is. Waits for its cold read |
