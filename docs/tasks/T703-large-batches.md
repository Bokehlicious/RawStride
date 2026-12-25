# T703. Rating, turning and moving thousands of images without a stall — Open

- **Why:** the known limit "Rating or turning many images at once is still quadratic" (T615), now measured, and one
  thing more of the same kind: the moves to `_picked` and `_rejected`. Each image searches the whole queue, so twice
  the images take four times as long, on the window thread. Measured on Linux, 2026-12-25, the queues alone with a
  stand-in for the writer: at 5,000 images a rating key 0.7 s, a turn 1.2 s, the end of a batch of moves 1.5–1.8 s;
  at 10,000 images 2.7, 5.7 and 8 s. The owner asked for the correction on 2026-12-25.
- **Crate:** `rawstride`. **Files:** `crates/rawstride/src/ratings.rs`, `orientations.rs`, `moves.rs`, `deletes.rs`,
  `main.rs` (only `queue_moves` and `send_moves`, and only if a signature needs it), `docs/test-inventory.md` (the
  crate's row and the total).
- **What:** (the design is the agent's; these are the requirements)
  1. **Everything the user sees and everything that is written stays as it is.** The same writes and moves go to the
     worker, with the same values, in the same order; the same failures are rolled back; the same images are moved,
     skipped, failed or undone; the same texts.
  2. **Each lookup finds exactly the entry it finds today.** Paths are compared as `Path` equality, never as text. A
     path can be in a batch twice, and can have one queued write and several sent ones at the same time. Where a lookup
     takes the first match, or the first in a given state, it still does. A new value for a write that is not sent yet
     takes that write's place in the queue, not a place at the end.
  3. **Linear in their inputs, for a whole batch:**
     - `ratings.rs` and `orientations.rs`: a key on n images, also when all of them wait already; the answers of n
       writes, successful or failed; a folder read of n images while n writes wait; `is_queued`; the images given to
       `turn_many`. The scan of the *sent* writes may stay where the worker's queue keeps them few;
     - `moves.rs`: `contains`, `sent`, `skip`, `answered`, `done`, `to_send` and `finish`. Of `to_send` and `done`, a poll
       does not look at the whole batch when little is left to send, as in `DeleteBatch` (T615): entries that wait
       for a write are passed over and looked at again, later entries still go;
     - `deletes.rs`: `DeleteBatch::contains`.
     `send_moves` stops at a full queue after about eight images, so it must not first copy all that are left: it goes
     through them one by one, as `DeleteBatch::to_send` allows. `Batch::to_send` keeps its signature, since existing
     tests call it; a second function beside it is fine.
  4. What is kept beside a queue or a batch can never disagree with it: each place that adds, sends, answers, skips,
     fails or drops an entry keeps both in step, a stopped worker and a full queue included.
  5. Three things that are easy to lose: an X image that is no longer rejected when its turn comes is skipped, never
     moved, and that is looked at only when no write of it waits; only a *later* sent write (by its number) protects a
     shown value, so a count per path is not enough; `Batch` compares paths exactly everywhere, unlike
     `DeleteBatch::finish`.
- **Tests to add:**
  - for each of the two stores and for the batch of moves: long made-up sequences of all operations, from a fixed
    seed, with few paths so that repeats and duplicates are common, compared after each step with a plain model that
    searches as today's code does: the same writes sent, the same shown values, pending counts, failure texts, images
    to send and results. The model is written in the test, short, from today's code;
  - a value changed while its write is queued keeps its place; an image twice in a batch; a RAW and JPEG pair where one
    moves the other along, whose own answer is a failure (as today: moved, its rating restored by the undo);
  - that the work is linear is shown by counting, not by the clock: say in the log how. If it cannot be counted without
    code only for the test, leave it out and say so; the reviewer measures.
  - Every existing test passes with its assertions unchanged.
- **Not in this task:** the number of requests the worker takes; the undo; other views' work per image; how often the
  window is drawn.
- **Rules:** `README.md`'s, with these differences for this session: work on the branch `fix/large-batches`; the machine is
  Linux, where this crate does not build as it stands, so the log says what was run instead. `check.ps1` is run by the
  reviewer on GitHub. No new dependencies.
- **Done when:** `tools/check.ps1` is all OK and `git diff --stat` shows only the files above and this one.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Open | Added. The number: T677–T702 are on other branches |
| 2026-12-25 | Open | Cold read: nothing that stops the task and no question for the owner; how `send_moves` goes through a batch (point 3) and point 5 added. Its list of today's behaviours goes with the task to the agent. The known limit is the reviewer's to update |
