# T386. ADR 0020 C5: the capture-time batch in the metadata cache — Done

- **Why:** ADR 0020 C5-Q6, C5-Q7, C5-Q8, C5-Q10, C5-Q11 (§3.5, the owner, 2026-12-01). The worker
  can write a corrected capture time (`MetadataWorker::write_capture_time`, answered with
  `WorkerEvent::CaptureTimeWritten`, T382), but the shell sends none and ignores the answer
  (`crates/pw-loupe/src/metadata.rs`, `WorkerEvent::CaptureTimeWritten { .. } => {}`, about line
  1744). This task gives `MetadataCache` a batch of capture-time writes: it sends them as the
  worker's queue takes them, takes their answers, keeps the XMP capture time the shell knows in step,
  reads an image's XMP time again after an answer that did not write, and is waited for at exit. The
  window that starts it (T388), the shell's other kept values (T387) and the summary (T389) come
  later in the chain T386 → T387 → T388 → T389.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/metadata.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — a batch across the worker's answers, a full queue, the worker going away and the
  exit wait (the README's concurrency case); it shares the batch slot with two other batches.
- **What the reviewer checked (2026-12-01, a code read and a cold read):**
  - `metadata.rs` is a module of the **binary** (`main.rs`: `mod metadata;`). The library's
    `CaptureTime` (`sort.rs`) and C4's texts (`capture_time_text.rs`) are reached from it as
    `pw_loupe::CaptureTime`, `pw_loupe::capture_report_text`, `pw_loupe::capture_error_text`
    (re-exported in `lib.rs`).
  - `MetadataSubmit` (about line 28) is the trait the cache sends through; `impl MetadataSubmit for
    MetadataWorker` (about line 86) and the tests' `FakeSubmit` (struct about line 2040, impl about
    line 2434) implement it. It has no capture-time write yet. `FakeSubmit::accept_write` counts
    every write ever accepted (`edits_writes.len() + template_writes.len()`) against
    `edits_capacity`, not those in flight: the existing tests clear the capacity
    (`edits_capacity = None`) to let later writes through. `FakeSubmit::read_ratings` answers
    `QueueFull` when `read_responses` is empty.
  - `EditorSave::batch: Option<EditorBatch>` (about line 368) is the slot of "Apply to All Marked"
    and the template batch: `start_batch` and `start_template_batch` refuse while `editor.writing`
    or `editor.batch` is set; `send_batch` (about line 1388) sends until `SubmitError::QueueFull`
    and fails an image on any other submit error; `poll` (about line 693) calls `send_batch`;
    `finish_batch` ends it when its queue and `in_flight` are empty. When the worker is gone (about
    lines 851–920) the batch's unanswered writes fail and the batch ends.
  - `batch_running()` is used by `main.rs` to hold the filter's IPTC reads (about line 3067) and to
    grey Apply Template (about line 9312); `batch_progress()` locks the metadata window as saving
    (about line 5555) and feeds the Tasks area (about line 10197).
  - `is_pending` (about line 1554: ratings, rotations, waiting turns) is what moves and deletes
    wait for (`main.rs`, about lines 8252 and 8725); `write_pending` (about line 1565) adds the
    editor's write and the editor batch, and is what "Open in" and the filter's reads wait for.
  - `OrientationWritten` (about line 1725) calls `window_written`, `inspector_written`,
    `camera_data.written` and pushes a `WriteAnswer` to `written`.
  - The XMP capture time the shell knows is `capture_times: HashMap<PathBuf, String>` (about line
    408), given out through `capture_reads` (`take_capture_reads`, `push_capture_read`,
    `capture_unread`, `mark_ready`); `main.rs`'s `deliver_capture_reads` gives them to the tabs,
    and Info follows `xmp_capture_time` every frame.
  - `add_files` reads new files with `read_ratings` under its own id (`added_reads`), answered in an
    arm `WorkerEvent::RatingsRead { .. } if self.added_reads.contains_key(&id)` (about line 1680)
    before the catch-all `WorkerEvent::RatingsRead { .. } => {}`; `added_reads` is cleared by
    `begin` and filtered by `forget_deleted` (about line 1538).
- **What:**
  1. **Sending.** Add to `MetadataSubmit`
     `fn write_capture_time(&mut self, image: PathBuf, change: CaptureTimeChange) -> Result<RequestId, SubmitError>;`
     implemented for `MetadataWorker` by `MetadataWorker::write_capture_time`. In `FakeSubmit`,
     record the sent writes in a new list, count them in `accept_write` and in the stop knob
     (`edits_stopped`) as the other writes are.
  2. **The batch.** A new private `CaptureBatch` (a field `capture_batch: Option<CaptureBatch>` of
     `MetadataCache`): the rows not yet sent `(PathBuf, CaptureTimeChange)`, the sent ones
     `(RequestId, PathBuf, CaptureTimeChange)`, the total, and each row's outcome once it has one.
     Add `pub fn start_capture_batch(&mut self, rows: Vec<(PathBuf, CaptureTimeChange)>, worker: &mut impl MetadataSubmit) -> bool`.
     The paths are absolute as the caller gives them (T388 resolves them); the cache does not
     resolve them. It returns false, and sends nothing, for no rows, or while `editor.batch` or
     another capture batch runs. The editor's single write may run at the same time (the worker
     keeps one image's writes in order). `start_batch` and `start_template_batch` also return false
     while a capture batch runs. The rows are sent in their order as `send_batch` does (`poll` sends
     the rest): until `QueueFull`; any other submit error gives that image the outcome
     `Failed(WriteError::Other(<submit_error's text>))`. Each change is sent as given; the cache
     never changes `expected` (C5-Q6). The batch lives on through `begin` (F5, another folder) and
     `prune`, which do not touch it (C5-Q7).
  3. **The outcomes.** A `pub(crate) enum CaptureOutcome`:
     - `Answered(CaptureTimeReport)`, the report as the worker gave it, except:
     - `AlreadyShifted { found: String }` for `CaptureTimeReport::Changed { found }` when
       `pw_loupe::CaptureTime::parse(&found)` is `Some` and equals `CaptureTime::parse` of
       `shift_local(&change.expected, change.shift_seconds)`, which must also be `Some` (C5-Q10:
       the file already has the new time, so it counts as written; two `None`s never match);
     - `Failed(WriteError)` for an `Err` answer, a submit error, and every write not answered when
       the worker is gone.
     A `pub(crate) struct CaptureBatchDone { pub total: usize, pub outcomes: Vec<(PathBuf, CaptureTimeChange, CaptureOutcome)> }`
     is kept when the last row has its outcome, in the order the rows were **given** (not the order
     the answers came), and taken once with
     `pub fn take_capture_batch_done(&mut self) -> Option<CaptureBatchDone>`. A written image is an
     `Answered(Written { .. })` or an `AlreadyShifted`.
  4. **Each answer.** `WorkerEvent::CaptureTimeWritten { id, path, change, result }` whose `id` is
     one of the batch's sent writes: as `OrientationWritten` does, call `window_written`,
     `inspector_written` and `camera_data.written` for `path` and push a `WriteAnswer` (`succeeded`
     true for an `Ok` answer); then:
     - `Written` and `AlreadyShifted`: `capture_times[path]` becomes the report's `new` (for
       `AlreadyShifted`, `found`) as given, and the read is pushed with `push_capture_read`, so the
       tabs and Info get it through `take_capture_reads` at once (C5-Q8);
     - `Unchanged`: nothing is read or changed;
     - every other outcome (`NoCaptureTime`, `Changed`, `OutOfRange`, `Failed`): the image's XMP
       time is read again (point 5);
     - and the answer is kept for `take_capture_answers` (point 6).
     An answer whose `id` is no batch's (the batch ended when the worker went away) is ignored. The
     capture time, its read and a reread are given only for a path the cache still has in `images`
     (another folder opened meanwhile: the answer is still counted in the batch's outcomes, but
     nothing is kept for the path).
  5. **Reading the XMP time again.** A private method sends `read_ratings(vec![path])` for an image
     to read again, under its own id in a new map `capture_rereads` (as `added_reads`); a full queue
     keeps the path and `poll` sends it. Its answer (an arm before the catch-all `RatingsRead`) sets
     only the capture time: `capture_times` gets the answer's value or loses the path, and the read
     is pushed to `capture_reads`. It does **not** touch the image's `LoadState`, ratings or
     orientation (a rating write may be pending for it). A failed read, one that cannot be sent
     (any submit error but `QueueFull`), and every reread sent or waiting when the worker is gone,
     complete as `capture_unread` does (`None`). `forget_deleted` filters the map as it filters
     `added_reads`; `begin` does not clear it. Add
     `pub fn capture_rereads_pending(&self) -> bool`: true while a reread waits or is sent (T387
     sorts again only after them).
  6. **What the shell takes.** `pub(crate) struct CaptureAnswer { pub path: PathBuf, pub new: Option<String> }`
     for every answer that changes what the shell must keep: `Some(new)` for `Written` and
     `AlreadyShifted` (the same value as point 4), `None` for the outcomes read again (T387 reads
     the embedded time again). `Unchanged` gives none. Taken in the order they came with
     `pub fn take_capture_answers(&mut self) -> Vec<CaptureAnswer>`.
  7. **Running, pending and the exit.**
     - `batch_running()` is true also while a capture batch runs (so the filter's IPTC reads wait
       and Apply Template is greyed, as for the other batches). `batch_progress()` and
       `template_batch_progress()` stay as they are (the editor batch's only, so the metadata
       window is not locked by a capture batch). Add
       `pub fn capture_batch_progress(&self) -> Option<(usize, usize)>` (rows with an outcome + 1, at
       most the total) for T389's status line.
     - C5-Q7: `is_pending(path)` is true also for a capture batch's image without an outcome, sent
       or not, so a move or a delete of it waits as for a rating write; `write_pending` follows
       through `is_pending`.
     - `finish_pending_writes` waits for the capture batch as for the others (its doc comment names
       it). When the wait ends, it takes `take_capture_batch_done` if the batch ended, and lists
       with the failures each image whose outcome is not a written one or `Answered(Unchanged)`,
       each line made by `capture_report_text` (`Answered`) or `capture_error_text` (`Failed`) with
       the file's name; the rows of a batch still running without an outcome are listed with the
       pending file names (C5-Q11, C3-Q15). As for the other batches, the rows not yet sent keep
       being sent while the exit waits (`poll`); its doc comment says so.
  8. **Items first used by later tasks.** `start_capture_batch` (T388), `take_capture_answers`,
     `capture_rereads_pending` and `CaptureAnswer`'s fields (T387), `capture_batch_progress` and
     `CaptureBatchDone::total` (T389), and any other item the binary build does not use yet, get
     `#[cfg_attr(not(test), allow(dead_code))]` with a comment naming the task that uses it (the
     pattern of `BatchSummary::lines`), so `cargo clippy` gives no warning; that task removes it.
- **Tests to add** (in `metadata.rs`'s tests, with `FakeSubmit`):
  1. Three rows are sent in order with their own `CaptureTimeChange`s; with a capacity of one, only
     the first is sent, and after the capacity is cleared the next polls send the others.
  2. `start_capture_batch` returns false with no rows, while a template batch runs and while
     another capture batch runs, and true while the editor's single write runs; `start_batch` and
     `start_template_batch` return false while a capture batch runs.
  3. Each report gives its outcome: `Written`, `Unchanged`, `NoCaptureTime`, `OutOfRange`, a
     `Changed` whose `found` is `expected` + the shift (`AlreadyShifted`), one whose `found` is
     another time and one whose `found` does not parse (both stay `Answered(Changed)`), an `Err`
     (`Failed`), and a submit error other than `QueueFull` (`Failed`). `take_capture_batch_done`
     gives them in the rows' order once, `None` before the last outcome and after it is taken.
  4. A `Written` answer sets `xmp_capture_time(path)` to its `new` and gives it through
     `take_capture_reads` and `take_capture_answers`, and pushes a succeeded `WriteAnswer`;
     `Unchanged` gives no capture read and no `CaptureAnswer`.
  5. A `Failed` answer sends one `read_ratings` for that image (push `Ok(id)` to `read_responses`);
     its answer changes the image's capture time and nothing else: a rating set meanwhile is still
     the shown rating and the image's state is unchanged; `capture_rereads_pending` is true until
     the answer. A reread refused with a stop (push `Err(Stopped)`) completes with `None`.
  6. The worker gone: the batch's sent and waiting rows get `Failed`, the batch ends, and the
     rereads complete with `None`.
  7. `is_pending` and `write_pending` are true for a waiting and a sent row and false after its
     outcome; `batch_running` and `capture_batch_progress` follow the batch; `batch_progress`
     stays `None`.
  8. `finish_pending_writes` waits for a capture batch's answers and sends its waiting rows; after
     the limit, a failed image is in `failed` with its text and a row without an answer in `pending`
     by its name.
  9. An answer for a path no longer in the cache (after `begin` with another folder) is counted in
     the outcomes but gives no capture read, no `CaptureAnswer` and no reread.
- **Not in this task:** the window and the menu item (T388); the tabs' embedded times, the sort and
  dropping an embedded read begun before an answer (T387); the summary, Try Again, the status line
  (T389). A line in the Tasks area for a capture batch is not made (the status line shows it). A
  move or delete of a row near the end of a long batch waits until that row answers, with what the
  shell shows for a waiting move today (a known limit, recorded at C5's end). No new text: the outcomes' texts are C4's. `pw-metadata` is not changed.
- **Rules:** `docs/tasks/README.md` rules 1–13; from the write layer `pw-loupe` uses only
  `CaptureTimeChange`, `CaptureTimeReport`, `DateCreatedChange`, `WriteNotice`, `WriteError`,
  `WorkerEvent::CaptureTimeWritten`, `MetadataWorker::write_capture_time` and
  `pw_metadata::date::shift_local`, and tests no engine-specific condition (ADR 0020 §4 point 3);
  no `.unwrap()`, `.expect()` or unchecked indexing outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Open | Added (ADR 0020 C5-Q1–C5-Q13, §3.5) |
| 2026-12-01 | Open | Cold read: `metadata.rs` is in the binary, so the library's items are named by `pw_loupe::`; `shift_local` allowed by the rules; C5-Q7's move and delete wait goes through `is_pending` (`write_pending` does not hold moves and deletes); `NotSent` dropped (a submit error is `Failed(WriteError::Other)`), `CaptureOutcome` keeps the report (`Answered`); `AlreadyShifted` needs both times to parse; rereads complete with `None` when the worker is gone, survive `begin`, are filtered by `forget_deleted`; `capture_rereads_pending` added for T387; `batch_progress` not given the capture batch (it would lock the metadata window); the editor's single write may run beside it; `FakeSubmit`'s capacity and `read_responses` described for the tests |
| 2026-12-01 | Open | Chain review (T386–T389): items first used by a later task get a dead-code attribute naming it (point 8; each later task removes its own); answers for paths no longer loaded keep nothing (test 9); the exit wait goes on sending (test 8); T387 gives a "rereads in flight" check that T388's menu item and Apply wait for, so a second shift does not take old times; T389 greys "Apply to All Marked" while a capture batch runs (its `start_batch` refuses silently); T388 gets an independent review before approval; long waits of a move, an unreadable current directory in T387 and the "press F5" wording after a reread are left for C5's known limits |
| 2026-12-01 | Ready for review | Added the ordered capture-time batch, per-answer XMP updates and rereads, pending-path checks, and exit handling. Added ten cache tests and updated the test inventory. The ordinary run outside the sandbox passed 3208 tests with 122 ignored. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 45781e815bebca4cc7806fd50b39d2a10744582c<br>Tested state: files 698eca11c01daa092291da61c04b8ce556f5be64e83837a621d4164e5ff01c68<br>Tested state at end:<br>Tested state: HEAD 45781e815bebca4cc7806fd50b39d2a10744582c<br>Tested state: files 698eca11c01daa092291da61c04b8ce556f5be64e83837a621d4164e5ff01c68<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-01 | Done | Reviewed: every point and all nine tests done as written (ten tests; the rereads after a full queue, `begin` and `forget_deleted` have one of their own); only the three files above changed; `HEAD` and `files` equalled the row above. No change by the reviewer. Nits, not changed: the new public items (`MetadataSubmit::write_capture_time`, `CaptureOutcome`, `CaptureBatchDone`, `CaptureAnswer`, `take_capture_batch_done`, `capture_batch_progress`, `take_capture_answers`, `capture_rereads_pending`) have no doc comments, unlike the rest of the file (T387–T389 may add them when they remove the dead-code attributes); `is_pending` looks through the batch's rows for each path, which is fine at a few thousand rows. No extra review (one crate, one code file). The reviewer's `.\tools\check.ps1`: all OK, 3208 passed, 0 failed, 122 ignored; `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 45781e815bebca4cc7806fd50b39d2a10744582c`; `Tested state: files 698eca11c01daa092291da61c04b8ce556f5be64e83837a621d4164e5ff01c68`; `Tested state: unchanged during the run`. No code warnings (only "hard linking files in the incremental compilation cache failed", the machine). No ignored run (none added, the safe write untouched). Leftovers: the long wait of a move or delete is already in C5's plan row for `known-limits.md`. No change-log line (nothing a user sees before T388). T387 Open. |
