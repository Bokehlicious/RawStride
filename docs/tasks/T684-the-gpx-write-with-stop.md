# T684. L7: the write of a GPX run, with Stop — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q7, L7-Q10–L7-Q12, L7-Q17), task 4a of [`plans/l7-chain.md`](plans/l7-chain.md):
  the positions of a GPX run are written one safe write at a time, and the run can be stopped. The user notices nothing
  yet: no button starts it before 4b.
- **Crates:** `rawstride-metadata` and `rawstride`. **Files:** `rawstride-metadata/src/edit.rs`, and `read.rs`,
  `value.rs`, `time_and_position.rs` only for point 1's rule; `rawstride/src/metadata.rs`, `src/match_gpx.rs`, `src/editor.rs`
  only where a new edit must be named; `docs/test-inventory.md`.
- **Looks like:** Set Position for Marked's batch (`start_position_batch`) for the write, and the capture time batch
  (`start_capture_batch`, `CAPTURE_IN_FLIGHT_LIMIT`) for how few writes are sent at a time.
- **What:**
  1. **Keeping a position, checked on the file** in the same read as the write: a new edit beside `Edit::Position` that writes only
     when the image has no position at all. Kept is every position that the window calls one
     (`ImagePosition::Found` and `Unusable`): the camera's, one in Location Created, one in XMP, one closer than 0.0001°,
     and one that is there but cannot be used. The two judge by one shared rule, not two that can drift apart.
     `Edit::Position` and its `keep_other` keep their meaning for Set Position for Marked and the metadata window.
  2. **What is written:** with the box "Leave images that have a position as they are" ticked, point 1's edit; unticked, `Edit::Position`
     with `keep_other: false`. Latitude and longitude with six decimals as `map_position_edit`; the altitude in metres with
     one decimal, and none when `ImageToWrite` has none, so that an altitude of a replaced position is never kept
     (L5-Q7). Never "-0.0". Made in `match_gpx.rs` from `ImageToWrite`.
  3. **The run** is a kind of its own in `MetadataCache`: started with the images in order, by absolute path, each once. Refused, with nothing
     sent, for no images and while the editor's write or any batch runs; no batch starts while it runs
     (`batch_running`). Set Position's and Remove Position's `position_batch_running` and `take_position_batch_done` never see it.
  4. **One answer for each image:** *written*; *left as it was* (`WriteReport::Unchanged`, whatever the reason); *failed*, with
     the text that Set Position's error list would have; *not reached*. Every image has exactly one when the run is done, in the run's
     order, with its path and the notices of its write. The done run is taken once. A `WriteAnswer` has
     `WrittenValue::Position` only for *written*.
  5. **Few at a time:** at most six unanswered writes, together with capture rereads, so that ratings, rotations and reads given meanwhile are
     done between them.
  6. **Stop:** nothing more is sent. Writes already sent are finished and get their own answers; the others are *not reached*. The run is
     done when the last sent has answered. Stop twice, or with nothing left to send, changes nothing. It never touches another kind of batch.
  7. **Closing the program** works as Stop: `finish_pending_writes` stops the run first, so that it waits only for the writes sent. The failed are in
     its list as today, those still unanswered after the wait are pending, and the number *not reached* is given apart from the
     files' names, for 4b's text.
  8. **One failure stops nothing else.** If the worker is gone, the images not answered are *failed*.
  9. **Progress** for Tasks: answered and total, and whether Stop has been asked for.
- **Protects the files:** no new way to write: `write_edits_safely` and its journal only. A manufacturer RAW is never changed;
  its sidecar is. A RAW moved or deleted before its turn fails, and no sidecar is left at the old place.
- **Tests to add:** point 1 on real files with ExifTool, a JPEG and a RAW with a sidecar: each kind of position kept and the file byte for byte
  as before, and an image without one written and read back; the replaced position's altitude gone; negative and rounded
  values as text. A deleted RAW. The run with the fake worker: order, the limit, a full queue, every answer, the refusals both ways, Stop
  before, during and after, a stopped worker, closing the program, a rating between the writes.
- **Not in this task:** the button, Tasks, the pins after the write and every text (4b); the summary and Mark Written Images
  (5); the change log.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, in temporary folders of their own.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4a, and the code of the two batches; waits for its cold read |
