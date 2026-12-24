# T685. L7: the run that writes the matched positions, with Stop — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q10–L7-Q12, L7-Q37), task 4a-2 of [`plans/l7-chain.md`](plans/l7-chain.md): the images
  matched to a track are written one at a time through T684's edit, and the run can be stopped. The user notices nothing yet:
  the button is 4b.
- **Crates:** `rawstride`. **Files:** `src/metadata.rs`, `src/match_gpx.rs`; `docs/test-inventory.md`.
- **Looks like:** the capture time batch: `CaptureBatch`, `start_capture_batch`, `send_capture_batch`, `finish_capture_batch`.
- **What:**
  1. **From the match:** `ImageToWrite` gives its write: the absolute path and `Edit::MatchedPosition` with the `ImageTime` the window
     read and `keep_existing` as the box says. Latitude and longitude with six decimals, the altitude in metres with one, none
     when there is none. A value that rounds to zero has no minus sign.
  2. **A slot of its own** in `MetadataCache`, beside `capture_batch`, never `editor.batch`: there `save_edits` would drop the metadata
     window's save without a word. Refused, with nothing sent, for no images, for a path given twice and while the editor's write or any batch
     runs. `batch_running` is true while it runs, so no other batch starts. `position_batch_running` and
     `take_position_batch_done` never see it.
  3. **Sending:** in the given order, from `start` and `poll`, while its unanswered writes and the sent capture rereads are fewer than
     `CAPTURE_IN_FLIGHT_LIMIT`. A full queue waits for the next `poll`. One failure stops nothing else.
  4. **Moves, deletes, folder changes and Open in wait** for its images: `is_pending`, `write_pending` and `for_each_pending_write` hold them from
     the start until each is answered, left out (point 5) or not reached.
  5. **The metadata window's save** works beside it. When that save sends an edit of the position or of Location Created for an image
     not yet sent, that image is not sent, and is *left as it was*. One already sent is before the save in the worker's order.
  6. **One answer for each image,** by the request's id, also when answers come in another order: *written* with its notices; *left as it was*
     (`WriteReport::Unchanged`, or point 5); *failed* with the `WriteError`; *not reached*. A failed one says whether the file is
     certainly unchanged, was replaced (`OriginalState::Replaced`), is under its backup's name (`AtBackup`), or is not known (sent, but the
     worker stopped). The done run has every image once, in the given order, and is taken once. Its `WriteAnswer` has
     `WrittenValue::Position` only for *written*.
  7. **Stop:** nothing more is sent; those not sent are *not reached* at once, and no longer pending (point 4). Those sent get their own answers. The run is
     done with the last of them, at once when there are none. Stop again, or without a run, does nothing, and no other batch is touched.
  8. **The worker has stopped:** those sent are *failed*, not known; those not sent are *failed*, unchanged.
  9. **Closing the program:** `finish_pending_writes` stops the run first and waits only for the sent ones. Its failed images are among `failed`, also of
     a run that was done but not yet taken; those unanswered after the wait are in `pending`; the number not reached is a field of its own in
     `UnsavedRatings`, which `is_empty` and `lines` do not use yet (4b's text).
  10. **Progress:** answered and total, and whether Stop was asked for.
- **Tests to add,** with `FakeSubmit`: each point above; the limit with rereads; a rating, a rotation and a save sent between the writes; answers in
  another order; Stop before the first answer, in the middle and after the last was sent; Stop, then a late failure; each kind of failed; a move and a delete
  asked for an image that waits, is sent and is not reached; exit with nothing waiting but a done run; point 1's texts, also for
  -0.0000001 and an altitude of -0.04.
- **Not in this task:** the button, Tasks, pins, repaint, RAW files that share a sidecar (L7-Q38) and every text (4b); the summary (5); the change log.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8. What only 4b calls has `#[cfg_attr(not(test), allow(dead_code))]`,
  as `metadata.rs` has it; 4b removes it.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4a-2, and the code of the batches, their answers and the exit in `metadata.rs`; waits for its cold read |
