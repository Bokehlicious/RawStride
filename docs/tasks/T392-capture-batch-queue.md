# T392. ADR 0020 C5: the capture-time batch leaves room in the worker's queue — Open

- **Why:** the independent review of C5's diff (2026-12-01, C5-Q13), findings 2, 3, 5 and 9; the
  owner's yes the same day. `send_capture_batch` fills every free slot of the metadata worker's queue
  before `poll` sends the window's reads, the ratings and the rotations, so during a long batch they
  get through late, and a save in the metadata window is refused as the queue is full, though
  C5-Q7 allows them. An answer without a write is also counted as an own write that succeeded, and
  the window's sentence on the digitized time promises something the summary does not give. Chain
  T391 → T392; the owner's hand check of C5 follows this task.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/metadata.rs` (`send_capture_batch`,
  `capture_written`, a comment, tests), `crates/pw-loupe/src/capture_time_text.rs`
  (`date_created_rule_text` and its test), `docs/test-inventory.md` (rule 12), and this task's own
  file (status and log).
- **Model:** Opus — the batch's sending and its sharing of the worker's queue.
- **What the reviewer checked (2026-12-01, a code read):**
  - The worker's queue holds 8 requests (`REQUEST_CAPACITY`, private in `pw-metadata`'s `worker.rs`);
    it gives at most 4 writes to its processes and holds one request back. During a barrier (a read,
    a move, a delete, a capture reread), or with one process while another request runs, the worker
    takes nothing from the queue, so up to all of the batch's unanswered writes can lie there: the
    limit must be below 8 for the queue to have room in every state.
  - `poll` sends, after the waiting folder and added-file reads, in the order: batch, capture rereads,
    capture batch, editor reload, window read, ratings, rotations. The order is not changed by this
    task. Each refused or failed row gives a capture reread, a barrier of its own in the worker.
  - A rating or rotation refused by a full queue stays queued and is sent by a later `poll`; a save
    (`save_edits`) is refused at once.
  - `WriteAnswer::succeeded` is used in `main.rs` (the histogram's and the added files' stamps). One
    existing test asserts it for answers without a write:
    `capture_answers_publish_written_and_already_shifted_times_but_skip_unchanged`.
- **What:**
  1. **A limit:** `send_capture_batch` sends a row only while fewer than 6 (a named constant,
     `CAPTURE_IN_FLIGHT_LIMIT`) of the batch's writes and the sent capture rereads together are
     unanswered (`in_flight.len() + capture_rereads.len()`; rereads not yet sent do not count, so a
     full queue cannot hold the batch on its own account). The constant's comment says why: four at
     work and two ready, below the worker's queue of 8, so that the batch leaves at least two places
     also while a read holds the writes back. The next rows are sent as answers come, from `poll` as
     today. `QueueFull`, a refused send and the stopped worker are as today; a row whose send was
     refused is not counted. `start_capture_batch`'s doc comment says this.
  2. **`capture_written`:** `succeeded` is true only for `Ok(CaptureTimeReport::Written { .. })`;
     for `Unchanged`, `NoCaptureTime`, `Changed` (also one counted as `AlreadyShifted`) and
     `OutOfRange` it is false, since nothing was written; for an error it is false as today.
     `WriteAnswer`'s doc comment names the capture-time write and this.
  3. **The sentence** of `date_created_rule_text` becomes (ADR 0020 C4-Q10, the owner 2026-12-01), one
     template with Date Created from `property_label` as today: "Date Created and the digitized time
     move with the capture time only where they equal it; otherwise they are left as they are, and a
     Date Created that was left is named in the summary." Its test is changed to the new sentence.
  4. The comment "// T389 shows this progress in the status line." above `capture_batch_progress` is
     replaced by a doc comment saying what it gives: the write being waited for (the answered ones
     plus one, at most the total) and the total; `None` while no capture-time batch runs.
- **Existing tests changed by this task** (the owner's yes, 2026-12-01; nothing else in them):
  - `capture_answers_publish_written_and_already_shifted_times_but_skip_unchanged`: the expected
    `take_written` list becomes `[answer(&b, false), answer(&c, false), answer(&a, true)]` (point 2).
  - `a_capture_batch_gives_every_outcome_once_in_the_order_of_its_rows`: only how its answers are
    queued (in rounds, as the rows are sent, still out of order; point 1). Its rows, results, expected
    outcomes and assertions stay.
  - `date_created_rule_text`'s test: the new sentence (point 3).
- **Tests to add** (`metadata.rs`, with `FakeSubmit`):
  1. A batch of 12 rows sends 6 at the start and no more on a `poll` without answers; three answers
     (`Written` or `Unchanged`) and a `poll` send rows 7–9, in order; a `poll` with the remaining
     answers as they come sends the rest, and the batch ends with 12 outcomes in the rows' order.
  2. With 6 of 12 rows unanswered and `edits_capacity = Some(7)`, a `poll` sends no row and
     `save_edits` of another image is accepted. In a second case, a rating set then is sent by the next
     `poll`: `FakeSubmit` gets an optional capacity that also counts ratings (`None`, as today, in
     every other test), so that both cases fail without the limit.
  3. For each kind of answer (`Written`, `Unchanged`, `NoCaptureTime`, `Changed`, `Changed` with the
     shifted time, `OutOfRange`, an error), a batch each: `take_written` gives the path once,
     `succeeded` only for `Written`.
  4. Three refused answers whose rereads are sent and not answered: no row is sent that takes writes
     and rereads above 6 together; when the rereads answer, the next `poll` sends the next rows, and
     the batch ends. With the rereads refused as the queue is full, the batch still goes on.
- **Not in this task:** the template and "Apply to All Marked" batches' sending; `is_pending`; Undo
  Move; the zone of an `AlreadyShifted` (`known-limits.md`).
- **Rules:** `docs/tasks/README.md` rules 1–13; no `.unwrap()`, `.expect()` or unchecked indexing
  outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (the independent review of C5's diff, findings 2, 3, 5 and 9; the owner's yes the same day); waits for T391 and its cold read |
| 2026-12-01 | Blocked | Cold read: the code changes fit the two files. Changed: the limit 6 instead of 8 (8 is the queue's whole capacity, so a read that holds the writes back left no room), counting the sent capture rereads (each a barrier); two existing tests that break named, and only what may be changed in them (a claim that none did was wrong); the doc comments; test 2 made to fail without the limit, test 3 a batch each, test 4 added. Not measured: whether sidecar writes are fast enough for 6 to leave a process idle for a moment. Waits for T391 |
| 2026-12-01 | Blocked | The owner's yes to the changes in the two existing tests, and to the two known limits from T391's cold read |
| 2026-12-01 | Open | T391 is Done |
