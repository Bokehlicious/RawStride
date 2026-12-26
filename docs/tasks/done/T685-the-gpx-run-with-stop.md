# T685. L7: the run that writes the matched positions, with Stop — Done

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q10–L7-Q12, L7-Q37), task 4a-2 of [`plans/l7-chain.md`](../plans/l7-chain.md): the images
  matched to a track are written one at a time through T684's edit, and the run can be stopped. The user notices nothing yet:
  the button is 4b.
- **Crates:** `rawstride`; `rawstride-metadata` only for point 6's variant. **Files:** `rawstride/src/metadata.rs`, `src/match_gpx.rs`, and for the
  variant `src/editor.rs`, `src/capture_time_text.rs`, `rawstride-metadata/src/lib.rs`, `src/worker.rs`; `docs/test-inventory.md`.
- **Looks like:** the capture time batch: `CaptureBatch`, `start_capture_batch`, `send_capture_batch`, `finish_capture_batch`.
- **What:**
  1. **From the match:** `ImageToWrite` gives its write: the absolute path and `Edit::MatchedPosition` with the `ImageTime` the window
     read and `keep_existing` as the box says. Latitude and longitude with six decimals, the altitude in metres with one, none
     when there is none. A value that rounds to zero has no minus sign.
  2. **A slot of its own** in `MetadataCache`, beside `capture_batch`, never `editor.batch`: there `save_edits` would drop the metadata
     window's save without a word. Refused, with nothing sent, for no images, for a path given twice (compared with `same_path_key`), while a done run
     has not been taken, and while the editor's write or any batch runs. `batch_running` is true while it runs, so no other batch starts. `position_batch_running` and
     `take_position_batch_done` never see it.
  3. **Sending:** in the given order, from `start` and `poll`, while its unanswered writes and the sent capture rereads are fewer than
     `CAPTURE_IN_FLIGHT_LIMIT`. A full queue waits for the next `poll`. One failure stops nothing else.
  4. **Moves, deletes, folder changes and Open in wait** for its images: `is_pending`, `write_pending` and `for_each_pending_write` hold them from
     the start until each is answered, left out (point 5) or not reached.
  5. **The metadata window's save** works beside it. When that save has been sent (`write_edits` gave an id) and holds an `Edit::Position`, the
     same image, if the run has not sent it yet, is not sent. Its answer is one of its own: *its position was changed in the metadata window*, also
     if the save fails later. A refused save, or one without `Edit::Position` (Location Created's other fields keep the position), changes nothing in the
     run. One already sent is before the save in the worker's order. The paths are compared with `same_path_key`, as in point 2.
  6. **One answer for each image,** by the request's id, also when answers come in another order: *written* with its notices; *left as it was*
     (`WriteReport::Unchanged`); point 5's; *failed* with the `WriteError`; *not reached*. A failed one says whether the file is certainly
     unchanged, was replaced (`OriginalState::Replaced`), is under its backup's name (`AtBackup`), or is not known: sent, but the worker stopped, or
     the write was lost. `JobAnswer::Lost` gets a `WriteError` variant of its own, since today's `Other` is also what a plain read error gives;
     every other `WriteError` than `NotSafe` is certainly unchanged. The variant's texts say that the write stopped unexpectedly and that the file may have been
     changed, never "not changed". The done run has every image once, in the given order, and is taken once. Its `WriteAnswer` has
     `WrittenValue::Position` only for *written*; for `Unchanged` `succeeded` stays true, as today, and `value` is `None`.
  7. **Stop:** nothing more is sent; those not sent are *not reached* at once, and no longer pending (point 4). Those sent get their own answers. The run is
     done with the last of them, at once when there are none. Stop again, or without a run, does nothing, and no other batch is touched.
  8. **The worker has stopped:** those sent are *failed*, not known; those not sent are *failed*, unchanged.
  9. **Closing the program:** `finish_pending_writes` stops the run first and waits only for the sent ones. Its failed images are among `failed`, also of
     a run that was done but not yet taken; with the texts there are (`save_failed_text` with `write_error_text`); those unanswered after the wait are in
     `pending`; the number not reached, also of a run stopped earlier and not yet taken, is a field of its own in `UnsavedRatings`, which `is_empty` and `lines` do not use yet (4b's text).
  10. **Progress:** answered and total, and whether Stop was asked for.
- **Tests to add,** with `FakeSubmit`: each point above; the limit with rereads; a rating, a rotation and a save sent between the writes; answers in
  another order; Stop before the first answer, in the middle and after the last was sent; Stop, then a late failure; each kind of failed; an image that waits, is sent and is
  not reached, through `is_pending`, `write_pending` and `for_each_pending_write`; exit with nothing waiting but a done run, and exit during a run, where no
  new write is sent although answers are queued; a start before the done run is taken; a save refused with `QueueFull`, one of Location Created only, one that sets and
  one that removes the position, and one with the path spelled another way; the worker stopped (`drain` with `Disconnected`) with an answer already in the channel.
  `FakeSubmit::write_orientation` keeps to `shared_capacity`, and the rating, the rotation and the save are each tried with a shared capacity of 7; point 1's texts, also for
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
| 2026-12-24 | Open | Cold read (a fresh agent, read only): ready after corrections, no question for the owner. All eight findings for this task are written into What and the tests: the lost write, Location Created's edits, an answer of its own for point 5, a done run not taken, the path's spelling, two gaps at exit, `succeeded`, and tests that could pass with the rule broken. The reviewer opened the code for each: `WriteHeader::answered` in `worker.rs` gives `Other` for a lost job, `keep_location_position` in `editor.rs`, `finish_capture_batch`, `same_path_key`, and `FakeSubmit::write_orientation`, which never looks at the capacity. Two more findings stand in the chain, 4b |
| 2026-12-24 | Ready for review | Built: `ImageToWrite::write` in `match_gpx.rs`, which now carries the `ImageTime` that was read and the box; in `metadata.rs` the slot `matched_run` with `start_matched_run`, `stop_matched_run`, `matched_run_progress` and `take_matched_run_done`, one `MatchedOutcome` for each image, and `FileAfterFailure` in a failed one; `UnsavedRatings::not_reached`; `WriteError::Lost` and `WriteReason::Lost` with their texts. **Choices the task left open:** the progress counts as answered also the images left out and not reached; `is_pending` finds the run's images by `same_path_key` too; a sent image whose worker stopped has the error `Other` with the text of a stopped worker, and the field beside it says not known. **Tests added:** 15 in `metadata.rs`, 2 in `match_gpx.rs`, 1 in `capture_time_text.rs`, 1 in `rawstride-metadata/src/lib.rs`, 1 in its `src/worker.rs`; the new reason also in the table of `editor.rs`. `FakeSubmit::write_orientation` keeps to `shared_capacity`, and rotations count in it. **Run, on Linux with ExifTool 13.64:** `cargo test -p rawstride-metadata`: the unit tests 654 passed, 5 failed, 1 ignored (the same 5 `worker` tests of moves failed before the task; they need Windows), the other test files no failures; clippy for the crate: only the 7 warnings of code unused on Linux; `cargo fmt --all --check` clean; the Windows code with its tests type-checked with clippy, no warning in it. In a patched Linux copy of `rawstride`: the binary's tests 692 passed, 60 failed, the library's 2005 passed, 35 failed, 3 ignored; exactly the tests that failed there before the task. The new tests passed in every one of these runs. 64 rules were broken on purpose in that copy, one at a time, and a test failed each time. **Not run:** `tools/check.ps1`; any test on Windows; `tests/edits.rs` (Windows only); the run with the real worker and real files |
| 2026-12-24 | Ready for review | (Reviewer) The new test in `worker.rs` stood between `mod pooled` and its comment; moved above the comment. No other change to the code |
| 2026-12-24 | Done | Review: approved. The whole diff was read, the program's code and the tests, against each point of What; the choices the task left open are accepted. An independent code review of 8c6c281..c389efb (`reviewing.md` §8) found nothing. `check.ps1` on GitHub (Windows, run 51575998453) all OK: 5544 passed, 0 failed, 172 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD c389efb9da3a951f4355613083cae2b0afdb65f7<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: a run with the real worker and real files; nothing in the program starts it yet. Left for the owner's hand check of L7 |
