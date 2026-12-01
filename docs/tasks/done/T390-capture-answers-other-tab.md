# T390. ADR 0020 C5: the capture-time answers for images of another tab — Done

- **Why:** ADR 0020 C5-Q8 as made clear by the owner on 2026-12-01 (T387's review): the kept times
  become new also for an image whose tab is not the active one when its answer comes. T386 gives the
  XMP time, the reread and the `CaptureAnswer` only for a path in `images`, and `begin` empties
  `images` when another tab is loaded. So after a tab change during the batch, the first tab keeps
  its old times, is sorted by them at the batch's end, and a JPEG, TIFF or DNG without an XMP time
  would give a second shift the old `expected` (answered `AlreadyShifted`: counted as written, but
  nothing is written). Chain T386 → T387 → **T390** → T388 → T389.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/metadata.rs`,
  `crates/pw-loupe/src/main.rs` (its tests only), `docs/test-inventory.md` (rule 12), and this
  task's own file (status and log).
- **Model:** Opus — the batch's answers, the rereads and the tab loads are a state machine, and the
  chain review found a contradiction here.
- **What the reviewer checked (2026-12-01, a code read):**
  - The three checks to remove are `self.images.contains_key(&path)` in `capture_written` (about
    line 1605), `complete_capture_reread` (about line 865) and `send_capture_rereads` (about line
    877). The check in `begin` (about line 607) and `has_image` are others and stay.
  - The shell already matches every tab: `deliver_capture_reads` (`Tabs::record_xmp_captures`) and
    `capture_reread_paths` give a value only to a tab that lists the path, so one that no tab lists
    changes no tab. `finish_capture_sort` already has every tab whose times are read
    sorted again when the order is by capture time.
  - `forget_deleted` takes deleted paths out of `capture_rereads` and `pending_capture_rereads`, and
    a delete waits for the image's write (`is_pending`), so the checks are not needed for deleted
    files. The folder watcher also calls `forget_deleted` for files it finds gone; its listing keeps
    the files `write_pending` names. A file found gone when a tab is activated is not passed to it:
    its reread completes with `None`, which no tab takes. An answer to a reread taken out of the map falls to the catch-all `RatingsRead` arm.
  - The worker starts a read only after every earlier write has answered and its event has been
    sent, so a folder read of a tab loaded again never gives an older time after a write's answer.
- **What:**
  1. `capture_written`: every answer with an update sets the XMP time and pushes its read, or asks
     for the reread, and pushes its `CaptureAnswer`, whether or not `images` holds the path.
  2. `send_capture_rereads` sends, and `complete_capture_reread` completes, a reread whether or not
     `images` holds the path. No check of `supports_rating` is added.
  3. Nothing else changes: `begin`, `prune` and `forget_deleted` stay as they are. A reread for a
     file that no tab lists any more is sent and completes as any other; a time kept for such a path
     is dropped by the next `prune`.
- **Tests to add or change** (in `metadata.rs`'s tests, unless named):
  1. Change `opening_another_folder_keeps_capture_outcomes_without_publishing_old_paths` (T386's
     test 9, which held the old rule; the owner has approved this) to the new rule, with a name to
     match: after `begin_load` of another folder, and without its `prune` call, `a` (`Written`) has
     the new `xmp_capture_time`, its read is in `take_capture_reads` and its answer in
     `take_capture_answers` with `new: Some(..)`; `b` (`Failed`) has an answer with `new: None`, and
     its reread is sent and its answer is delivered by `take_capture_reads`. Push `Ok(9)` to
     `read_responses` after the second load; `read_attempts` is then 3, the last `[b]`, and
     `capture_rereads_pending` is true until 9 is answered. The outcomes are checked as before. No other existing test is changed.
  2. A reread sent before `begin_load` of another folder, and one still waiting for a full queue
     then, both complete and are delivered; `capture_rereads_pending` is false after them.
  3. A path pruned before its answers (its tab closed): the outcomes are kept, and the rereads end
     (`capture_rereads_pending` false); a `prune` after the answers drops the time and the read.
  4. A path of another tab deleted (`forget_deleted`) while its reread is sent, and one while its
     reread waits for a full queue: neither is sent or delivered afterwards, and
     `capture_rereads_pending` is false.
  5. In `main.rs`'s tests (`mod reload_folder`), beside T387's: the first tab has two JPEGs with both
     reads recorded (`record_capture`, `record_xmp_captures`) and is sorted by capture time before
     `open_new` makes the second tab active. Only its first image is in the batch, and the shift
     moves it past the other. The second tab's folder is loaded (`begin_load`), then the JPEG's
     `Written` answer comes: the first
     tab's XMP time is the new one (`deliver_capture_reads`), `capture_reread_paths` gives its path,
     and after the embedded reread is recorded and `finish_capture_sort` is due, the first tab
     (not active) is sorted (`follow_sort` after `finish_capture_sort`) by the new times and its current image is
     unchanged. The batch's end comes from `take_capture_batch_done`. In `metadata.rs`'s tests make
     `queue_capture_answer`, `capture_change` and `capture_written_report` `pub(crate)`, with no
     other change to them, and use them here; `loaded_cache` and `answer_capture_read` stay private
     (use `begin_load` and `worker.events` as `undo_reuses_the_kept_xmp_time_…` does). The paths are
     absolute (`temp_dir().join`).
- **Not in this task:** the shell's code (T387), the window (T388), the summary (T389), and a file
  moved out of a tab and back, and a tab not shown that keeps its old capture order after another
  sort was chosen (known limits). No new text.
- **Rules:** `docs/tasks/README.md` rules 1–13; no `.unwrap()`, `.expect()` or unchecked indexing
  outside tests. If a test shows that a check of `images` is still needed, stop and explain.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (T387's review; the owner's yes the same day); waits for its cold read and the chain review |
| 2026-12-01 | Blocked | Cold read: possible with the named files; no test but T386's test 9 breaks (by reading). Test 5's helpers made `pub(crate)` and its setup written out; test 1's third read response; tests 3 and 4 made precise; what is kept for a path no tab lists; "No check of `supports_rating` is added"; the other caller of `forget_deleted` named |
| 2026-12-01 | Blocked | Chain review: the same frame's order, tab change, closing, F5, deletes, moves and Try Again are fine with this task. Into T388: frames asked for while the batch or its rereads run (nothing did; the batch could stop without a mouse move); into T388 and T389: `metadata.rs` for the dead-code attributes. For C5's known limits (plan row): an embedded read begun before a write whose tab is closed and opened again; one read per failed row also after its tab is closed; a failed reread taking a tab's XMP time away until the folder is read again. Open for the owner: a tab not shown keeps its old capture order when another sort is chosen before the batch ends |
| 2026-12-01 | Open | The owner: the old capture order of a tab not shown is a known limit (`known-limits.md`); cold read and chain review done above |
| 2026-12-01 | Ready for review | Capture-time answers and rereads reach inactive tabs. Four new tests and one updated test passed. The ordinary check passed all five steps with 3217 tests passed and 122 ignored. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD f2209e73b960eecd5cb5659f31e6b4fe6ace9d96`<br>`Tested state: files 9848fd1b5fe4eb2e3b617375ecc63d4f767f2c3da71ec23d79b507d1c063d6c5`<br>`Tested state: unchanged during the run` |
| 2026-12-01 | Done | Reviewed, no code change by the reviewer; the owner's yes the same day. Every point and all five tests done as written. Seven temporary changes (each of the three `images` checks put back; the two `forget_deleted` lines and two `prune` lines of the capture values taken out, one at a time) each made at least one of this task's tests fail; the files were restored (`files` equal to the row above). The reviewer's `.\tools\check.ps1`: all OK, 3217 passed, 0 failed, 122 ignored, `Mode: ordinary`, the same `HEAD` and `files` as the row above. No ignored run (none added, the safe write untouched). No extra review needed (one crate, four files). No change-log line (nothing is seen before T388). Leftovers: the old capture order in a tab not shown is in `known-limits.md`, the chain review's other limits in C5's plan row. The hand check of C5 follows T389 |
