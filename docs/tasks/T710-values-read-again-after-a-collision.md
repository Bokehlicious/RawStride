# T710. H2: the values are read again after a collision — Ready for review

- **Why:** ADR 0032 Q-E25, Q-E38 and Q-E39; the last of task 4a's three (`plans/h2-chain.md`). After T708 a write keeps what another program saved in the sidecar meanwhile, but RawStride goes on
  showing the stars, the label, the turn and the capture time it had, until the folder is read again. A key pressed then starts from the old value.
- **The user notices:** after such a write the image soon shows what is in the file, in a folder tab and a catalog tab. Nothing is said about it.
- **What must never happen:** a key pressed meanwhile is lost or shown as undone; a failed read clears a value; reads that go on for ever; a read for every ordinary write.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `edit.rs` (`start_over_once`), `exiftool.rs` for the note of a new start, `lib.rs` (`read_folder_values`), `backend.rs`, `worker.rs`, `test_support.rs`; in the shell `metadata.rs`, `main.rs`, `tabs.rs`, `filter_values.rs`, and `ratings.rs` and
  `orientations.rs` if their `read` does not do; the crates' tests; `docs/test-inventory.md`. A file with an exhaustive `match` or a literal of a changed type may get its line; say which.
- **Looks like:** no new part and no new text. The new values come as a folder read's do.
- **What:**
  1. **The answers of the four write events** (rating, orientation, edits, capture time) say whether another program's change was met: the write started over, whatever came of it then (written, unchanged, refused, failed); a version was
     kept; or the write was refused as changed or removed. The backend keeps the note of a new start and the worker takes it after each write, so that no report changes and the golden answers stay. An event that never reached a backend says no.
  2. **After such an answer, and after one that leaves the file in doubt** (`NotSafe` with the original `Replaced` or `AtBackup`, `Lost`), the image is read again with one `read_ratings` of that image, sent after the answer. It uses the
     capture time's rereads (`pending_capture_rereads`, `capture_rereads`): their retry when the queue is full, and what drops them when images leave. They have no limit of their own; the queue is it. `is_pending` is true while an image's reread waits to be **sent**, so that a move or a delete does not overtake it. An image that waits already is not queued twice. A capture-time write that asks for a reread today asks once.
  3. **The answer goes to all three stores:** `ratings.read`, `orientations.read` and the capture time, for that image only; to the ratings and the turn only if the store still holds the image (the capture time of one that has left is stored as today). A change of the user's that waits, or was sent after the read, stays shown on top (T709). An image the answer
     does not name has no rating: it is shown so. **A failed read changes nothing**; the capture time is cleared only if a capture-time write
     asked for the reread, as today. The read has failed also when the image's rating file exists but ExifTool gives no row for it (another program may still hold it): today `read_folder_values` answers that as "no rating". Only the reread is changed so; a folder read answers as today.
  4. **A reread the capture time alone asked for** (today's) gives its ratings and turn to the stores too; they are as fresh. It must not make `take_stars_found` give an X's own stars (`follow_stars`).
  5. **Catalog tabs** that list the image, under each tab's spelling, get the read stars, label, turn and capture time, for the tab's values as `note_catalog_write` finds them. The changes not answered are not among them. The read values and the writes' answers of one `poll` are applied in
     the order they came, so that a later key's answer is not covered by an earlier read. An image read again after a **failed** write is given to the index as written too: `own_metadata_writes` takes only the writes that succeeded, and the index's next answer would bring the old
     values back. `note_capture_written` can only set a time; a removed one waits for the index.
  6. **What follows:** the turn goes to the view and the thumbnails. The sort does not move an image (ADR 0017 U14-Q5). The star and label filter is not applied again by
     the reread: the image stays and shows its new values until the list is next made (Q-E38).
  7. **A turn in a JPEG, TIFF or DNG** is written to IFD0, which this read does not give: the reread leaves their turn as it is.
  8. **At exit** the rereads that wait are dropped and no new one is sent, so that the keys left get the whole time limit.
- **Not changed:** the metadata window's, the inspector's, the filters', the pins' and the histogram's own reads after a write, which come already; the import (its images are listed after their write).
- **Edge cases:** the image left the tab, was moved or deleted before the answer; a move that waits for the image's writes; a folder read under way with the same image; two collisions after each other on one image; many images of a batch with one collision
  each; a sidecar removed (the image then has no stars, and a RAW's own turn holds); JPEG, TIFF and DNG, which have only the doubt of point 2.
- **Tests to add:** the note for each of the five writes and each outcome of point 1, and that the next write's answer does not carry it; an ordinary write reads nothing; for each case of point 2 one read, and the other program's stars, label, turn and time shown; a key pressed before
  the reread's answer, before and after it was sent; a failed read, and one without a row, after a star key and after a capture-time write; an image that has left; a move while the reread waits for a place in the queue; a read and a later key's answer in one `poll`; a refused write and then the index's answer; exit with a reread
  waiting; the undo of an X with a collision in the X's own write (the stars shown when X was pressed, Q-E39); a folder tab and a catalog tab, sorted and filtered by stars.
- **Not in this task:** other programs' changes when RawStride writes nothing (`known-limits-accepted.md`); the window's lists; 4b and 4c.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written after T708 was Done, against the code as it is. Waits for its cold read |
| 2026-12-29 | Blocked | Cold read: the design holds, and no key or file can be lost by it. Corrected in the text: a read without a row, the capture time after a star key's failed read, images that have left, a move before the reread is sent, the order in catalog tabs, the index after a refused write, a JPEG's turn, exit. Two questions wait for the owner: the star and label filter after the reread, and the undo of an X whose own write met another program's stars |
| 2026-12-29 | Open | The owner's answers: Q-E38 and Q-E39 in ADR 0032 |
| 2026-12-29 | Ready for review | Points 1 to 8 built. The four write events carry `met_other`; the reread is a request of its own (`read_rating_again`), answered as a read of the ratings is, so that only it fails when the rating file gives no row, or when neither a sidecar nor the image is there. In the shell a reread waits once for each image and is queued anew when one is already sent; its values take their place among the writes' answers of the poll. Run on Linux: `cargo fmt --all --check`, clippy and `cargo doc` for the Windows target clean; `cargo test -p rawstride-metadata`, and the shell crate's library and binary tests in a copy adapted to Linux, with no other failures than before the task. The Windows-only tests of the metadata crate ran in a Linux copy with the file calls emulated: all pass but the three that need Windows file locking, as before. A fault put in for each point and edge case is found by a test, also for the index's list of written files. `check.ps1` is not run; `a_refused_write_reaches_the_index_when_its_image_is_read_again` is only type-checked |
