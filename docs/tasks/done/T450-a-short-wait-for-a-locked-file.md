# T450. A short wait before a locked file is refused — Done

- **Why:** T447's hand check, point 4 (the owner, 2026-12-05): stepping fast through DNGs in
  `Desktop\RAW` and setting a rating or a colour label gave "Could not save the rating for
  IMG_….dng: the file is open in another program", with the camera's brightness on and off.
  A DNG's (and a JPEG's or TIFF's) rating is written into the file, and the safe write's precheck
  (`is_locked` in `fileops.rs`) opens it without sharing; RawStride's own read of the same file for
  the view makes that open fail, so the write is refused as if another program held the file.
  Nothing is written. ARW and RW2 write a sidecar and are not hit. The owner chose a short retry in
  the safe write (2026-12-05; ADR 0007 §9.1 point 2).
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/fileops.rs`,
  `crates/rawstride-metadata/tests/edit.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the safe write in `pw-metadata` (`rawstride-metadata`).
- **What:**
  1. In `fileops.rs`, `can_write` no longer refuses at the first locked answer. When `is_locked`
     says `true`, it asks again after a pause, at most `LOCK_TRIES` times in all (the first ask
     included), `LOCK_PAUSE` apart: two named constants, `LOCK_TRIES = 10` and
     `LOCK_PAUSE = 100 ms`, so a file that stays locked is refused after about 0.9 s. The first
     `false` ends the wait and the checks go on as today (free space after the lock, as now). An
     `Err` from `is_locked` is returned at once, without retrying, as today.
  2. The wait is written once, in a function that takes the number of tries and the pause as
     arguments (for example `wait_while_locked(path, tries, pause)`), so the tests can use their
     own values; `can_write` calls it with the two constants. The order of the other checks
     (read-only file, read-only volume, then the lock, then free space) is unchanged.
  3. A file that stays locked gives `Refusal::Locked` as today; nothing else changes in the
     refusal, the error kinds (`WriteError::Locked`) or the texts.
  4. The module's doc comment at the top and `can_write`'s doc comment say that a lock is asked
     again for about a second (ADR 0007 §9.1 point 2, T450). The module doc's out-of-date last
     sentence "Nothing uses this module until the safe write transaction (T86)." is removed.
- **Accepted (owner, 2026-12-05, ADR 0007 §9.1 point 2):** the safe write runs on the
  `MetadataWorker` thread, so a file that stays locked holds up that worker's queued reads and
  writes for about 0.9 s, and in a batch (several ratings, a capture-time change, a template) each
  such file adds that time. The existing tests that hold a file for the whole write
  (`can_write_refuses_a_locked_file` in `fileops.rs`, the Locked test in `tests/edit.rs`) each
  become about 0.9 s slower; they are not changed.
- **Tests to add** (all `#[cfg(windows)]`; in each, the file is opened in the test's own thread
  before the releasing thread starts, and the handle is moved into that thread, which sleeps and
  drops it, so the hold has begun before the write or the wait):
  - `fileops.rs`: a file held (`open_exclusive`) and let go after about 300 ms: `wait_while_locked` with 10 tries, 100 ms apart, says not locked. A file held for
    the whole wait: with 3 tries, 50 ms apart, it says locked, and took at least 100 ms (two
    pauses; no upper bound is asserted). A missing file: an error at once, as `is_locked` gives.
  - `tests/edit.rs`: a JPEG held open as `edits_to_a_jpeg_held_open_by_another_program_are_locked`
    holds it (`share_mode` read and write) and let go after about 300 ms: the rating write
    (`Scratch::rate`) succeeds and the rating is read back (`read_rating`). The existing test, which holds the file for the whole write, still gives
    `WriteError::Locked` and an unchanged file; it is not changed.
- **Not in this task:** the replace step (`fileops::replace`): a read by RawStride between the
  precheck and the replace can still make `ReplaceFileW` fail (the original stays intact), a task
  only if seen (`known-limits.md`, the safe write's area); the shell and its texts; holding the
  write until the view's reads are done (the owner chose the retry).
- **Rules:** `README.md`'s rules; `AGENTS.md` §3 (no panic paths: the thread in the tests may
  `unwrap`, non-test code may not). No new dependency: the pause is `std::thread::sleep`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  An independent review of the diff (the safe write, `reviewing.md` §6). Then the owner's hand
  check on copies (`D:\PhotoWorkflowData\t447-dng-lock`): stepping fast and setting stars and
  colours on the DNGs gives no "open in another program" (a file that stays locked is covered by
  the tests).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added after T447's hand check, point 4 (the owner chose a short retry in the safe write, 2026-12-05; recorded in ADR 0007 §9.1 point 2); waits for its cold read |
| 2026-12-05 | Open | Cold read: the named files are enough (`can_write` has one caller, `safe_write.rs`; no change to `lib.rs`); the tests now say the file is opened before the releasing thread starts, and name the existing helpers; the worker queue's wait and the slower existing tests are written as accepted; the module doc's out-of-date T86 sentence is removed in point 4. Opus kept (the safe write) |
| 2026-12-05 | Ready for review | Added the lock retry and four Windows tests. Independent diff review found no blocking issues. All five checks in `test-output.txt` reported OK. 3522 tests passed, 134 ignored, 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state at start:` and `Tested state at end:` both recorded `Tested state: HEAD 927b109a2fa10a6a43e31ef3aa1d854dfce4ca16` and `Tested state: files 19d16d22155e95419be4900826fe7ef1b37990f3d30cb13dfb0b39513de62011`. `Tested state: unchanged during the run`. The owner's DNG hand check is pending. |
| 2026-12-05 | Done | Reviewed the retry limit, check order, refusal and error handling, and all four Windows tests. The independent diff review reported no blocking issues. The reviewer's ordinary run outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` passed fmt, personal data, audit (four allowed warnings), tests (3522 passed, 134 ignored, 0 failed) and clippy (no code warnings). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>Start and end: `Tested state: HEAD 927b109a2fa10a6a43e31ef3aa1d854dfce4ca16`<br>`Tested state: files 19d16d22155e95419be4900826fe7ef1b37990f3d30cb13dfb0b39513de62011`<br>`Tested state: unchanged during the run`. Verified the test inventory and updated the changelog. A read at replace remains in [Known limits](../known-limits.md#metadata-and-the-safe-write-pw-metadata). The owner's DNG hand check is pending. |
| 2026-12-05 | Done | **Owner hand check: partial pass.** The error disappeared at a moderate pace, but still occurred while stepping very fast and setting stars. The reviewer reproduced it in the Windows release build on separate copies of the nine DNGs from `t447-dng-lock`. In the RAW preview, start on the first image, alternate `2` and Right through the ninth, then alternate Left and `4` back to the first (33 keys in about 1.3 s). The status read “Could not save the rating for IMG_20261026_092349.dng: the file is open in another program.” This text comes from the safe write's lock precheck. A separate fast pass showed “the metadata could not be written safely; the file is unchanged” on the same file. That text does not identify the failed stage. Returning to the fourth image at 500 ms per step and setting three stars saved successfully. ExifTool read back Rating 3 and Label Yellow. The remaining fast-stepping failure is in [Backlog](../backlog.md#waiting-for-a-decision-or-an-adr). |
