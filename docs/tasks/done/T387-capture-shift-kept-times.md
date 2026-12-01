# T387. ADR 0020 C5: the shell's kept times after a capture-time write — Done

- **Why:** ADR 0020 C5-Q8 (§3.5, the owner, 2026-12-01) and C2-Q9. After T386 the metadata cache
  keeps the XMP capture time in step with each answer, and the tabs get it through
  `take_capture_reads` as before. What is left is the shell's own part: the **embedded** time the
  tabs keep (`CaptureTimes`, the filter's Exif values) of an image whose file was written or whose
  answer did not write is read again, an embedded read begun before the answer is dropped (the
  capture reader is not ordered with the metadata worker), and the tabs are sorted again once when
  the batch ends and its rereads are in, if the order is by capture time (U14-Q5 does not reorder by
  late values). The batch's result is kept for T389's summary. Chain T386 → T387 → T388 → T389.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — two readers that are not ordered with each other (the capture reader and the
  metadata worker), reads in flight, and the sort's waiting state.
- **What the reviewer checked (2026-12-01, a code read and a cold read):**
  - `main.rs`: the frame runs `metadata.poll`, then `follow_capture_reads` (about line 10373), then
    later `follow_sort`. `follow_sort` (about line 2962) takes the capture reader's answers
    (`capture_reader.try_recv`, removing the path from `capture_in_flight` on every answer) and
    records them with `record_capture` (`Tabs::record_capture`: `CaptureTimes::insert` and
    `TabValues::record_exif`); `request_captures` (about line 2999) asks the reader and records
    `None` when `request` returns false; `sort_tabs` (about line 3178) and `SortChange` apply the
    order; `deliver_capture_reads` (about line 13599) matches the cache's absolute paths to the
    tabs' paths with the current directory, as `Tabs::record_xmp_captures` does.
  - The sort order is one for all tabs (`settings.shell.sort`); a tab only keeps `sorted:
    Option<SortOrder>`. `set_sort` (about line 2941), for an order chosen again, calls
    `self.tabs.forget_sort()`, which clears `sorted` and `unplaced` of every tab (`tabs.rs`, about
    line 348); each tab is then sorted when its times are read (the active one at once).
  - The capture reader (`sort.rs`, `CaptureReader`) answers in the order asked, by the path asked
    (a tab path, relative or absolute; two forms of one image are two keys), with no request id.
    It cannot report that it stopped except by `request` returning false; a read in flight when it
    stopped never answers.
  - After T386: `MetadataCache::take_capture_answers() -> Vec<CaptureAnswer>` (`path` absolute,
    `new: Some(..)` after a write that holds the new time, `None` after an answer whose times must
    be read again), `capture_rereads_pending()`, `take_capture_batch_done() ->
    Option<CaptureBatchDone>`.
- **What:**
  1. **Each answer, every frame** (right after `follow_capture_reads`, before `follow_sort`): for
     each `CaptureAnswer`, find the image in every tab listing it (its tab path, relative or
     absolute, matched to the absolute path as `deliver_capture_reads` does). For a JPEG, TIFF or
     DNG (`!pw_metadata::supports_sidecar`) with `new: Some(..)`, and for every image with
     `new: None`, the embedded time is read again: a new read is asked for under each tab path. A
     RAW with `new: Some(..)` needs no embedded read (its file is never written; T386's XMP time is
     in use and takes precedence).
  2. **A read begun before the answer is dropped.** Keep, per tab path, a count of earlier answers
     still to drop. When point 1 asks again while a read of that path is in flight, the count goes
     up by one per read in flight; when an answer comes in `follow_sort` and the count is above 0,
     it goes down and the answer is not recorded. The path leaves `capture_in_flight` only when the
     last read asked for has answered. When `request` returns false (the reader has stopped), the
     path leaves `capture_in_flight`, its count is cleared and it is recorded with `None`, as
     `request_captures` does today, so nothing waits for ever.
  3. **The batch's end.** When `take_capture_batch_done` gives a result, keep it in a new field
     `capture_done: Option<CaptureBatchDone>` (a newer result replaces an older one not yet taken;
     T389 shows it; until then mark the field `#[cfg_attr(not(test), allow(dead_code))]` with a
     comment naming T389) and note that a sort is due. The sort is made on the first frame where
     a result is due, `metadata.capture_rereads_pending()` is false and none of the paths point 1
     asked for is still in `capture_in_flight`: if the order's key is capture time, call
     `self.tabs.forget_sort()`, as `set_sort` does for an order chosen again, so every tab is sorted
     again by its new times (the active one at once, the others when their times are read); the
     current image stays the current one and the contact sheet keeps it in view, as after
     `set_sort`. With another key nothing is reordered.
  4. **The paths asked again** are kept in a set across frames (`capture_reasked`): a path leaves
     it when its last read asked for has answered or the reader stopped. Add
     `fn capture_rereads_in_flight(&self) -> bool`: `metadata.capture_rereads_pending()` or the set
     not empty. Point 3's sort waits for it to be false; T388's menu item and Apply use it too, so a
     second shift never takes a time not yet read again (mark it as allowed dead code until T388,
     as point 3).
  5. Remove T386's dead-code attributes of the items this task begins to use
     (`take_capture_answers`, `capture_rereads_pending`, `CaptureAnswer`'s fields,
     `take_capture_batch_done` if it had one).
  6. Write the matching of answers to tab paths, the drop counts (point 2) and the "sort due" test
     (point 3) as functions that take their values as arguments (as `deliver_capture_reads` and
     `capture_requests` are), so they can be tested without a window or a reader thread.
- **Tests to add** (in `main.rs`'s tests, beside `capture_sort_waits_for_unplaced_files_…`):
  1. A JPEG's answer with `new: Some(..)` asks for its embedded time again under the tab's
     relative path; a RAW's does not; an answer with `new: None` does for both.
  2. An embedded read in flight when the answer comes: its old answer is dropped and the new one
     recorded; the path stays in flight until the new one has come; two reads in flight give a count
     of two.
  3. Two tabs listing the same image (one relative, one absolute path) are both asked for.
  4. The sort is due only when the result has come, no reread is pending and no asked path is in
     flight; with the capture-time key `forget_sort` is called and the active tab is sorted with the
     shifted image in its new place and the current image unchanged; with the name key nothing is
     reordered; the result is kept in `capture_done`.
  5. `request` returning false: the path leaves `capture_in_flight`, its count is cleared, it is
     recorded with `None`.
- **Not in this task:** the cache's batch, its XMP times and its rereads (T386); the window and the
  menu item (T388); showing the summary, Try Again and the status line (T389). No new text. When
  the current directory cannot be read, a relative tab path is not matched (as
  `deliver_capture_reads` today) and its embedded time is not read again until its folder is opened
  again: a known limit, recorded at C5's end.
- **Rules:** `docs/tasks/README.md` rules 1–13; ADR 0020 §4 point 3 (from the write layer only
  T386's types; `pw_metadata::supports_sidecar`, which `capture_shift.rs` already uses, is
  allowed); no `.unwrap()`, `.expect()` or unchecked indexing outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (ADR 0020 C5-Q1–C5-Q13, §3.5); waits for T386 |
| 2026-12-01 | Blocked | Cold read: the order is global, so the batch's end calls `forget_sort()` as `set_sort` does (no per-tab helper; `tabs.rs` taken off the list); the sort waits for T386's rereads (`capture_rereads_pending`) and the embedded rereads, so it does not use old times; a stopped reader clears the path and its count; drop counts per tab path, one per read in flight; `capture_done` allowed as dead code until T389; `supports_sidecar` named in the rules |
| 2026-12-01 | Blocked | Chain review (in T386's log): the asked paths kept in `capture_reasked`, and `capture_rereads_in_flight` given to T388 (point 4); T386's dead-code attributes removed for the items used here (point 5); an unreadable current directory named as a known limit |
| 2026-12-01 | Open | T386 Done; cold read and chain review done above |
| 2026-12-01 | Ready for review | The shell rereads embedded times under the tab paths, drops stale reads, keeps the batch result and sorts by capture time once both kinds of rereads finish. Five new tests passed. The owner approved removing three obsolete attributes in `metadata.rs` for point 5. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end, `Tested state: HEAD 69978acc15401ca59f50d6976e2aa8ae194bd6df` and `Tested state: files dce3f62d3200c5fa44b41872a0d22ef8aa037eefdaf2dcd8c938c46aa8b77f8a`. `Tested state: unchanged during the run`. `cargo fmt --all --check: OK`, `personal data: OK`, `cargo audit: OK`, `cargo test --workspace: OK`, `cargo clippy --workspace --all-targets: OK`. |
| 2026-12-01 | Done | Reviewed: every point and all five tests done as written; `HEAD` and `files` equalled the row above. `metadata.rs`, missing from the file list, was changed only by removing the three attributes point 5 names (confirmed by the owner). The calls in `follow_capture_answers` and `follow_sort` were read; they have no test of their own. No extra review (one crate, two code files). The reviewer's `.	ools\check.ps1`: all OK, 3213 passed, 0 failed, 122 ignored; `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 69978acc15401ca59f50d6976e2aa8ae194bd6df`; `Tested state: files dce3f62d3200c5fa44b41872a0d22ef8aa037eefdaf2dcd8c938c46aa8b77f8a`; `Tested state: unchanged during the run`. No code warnings (only "hard linking files in the incremental compilation cache failed", the machine). No ignored run (none added, the safe write untouched). Found in the review: an answer for an image of a tab that is not the active one is dropped by the cache (T386 point 4), so its times and sort stay old (T390, before T388; ADR 0020 C5-Q8 made clear). "Until F5" in "Not in this task" was wrong (F5 does not read the embedded time again) and is corrected with the owner's yes. Known limits written: the reader's thread dying, an undone move. Nits, not changed: the dead-code attribute of `capture_rereads_in_flight` is not needed (T388 removes it); `EmbeddedCaptureReads` and `capture_sort_due` have no doc comment. No change-log line (nothing a user sees before T388) |
