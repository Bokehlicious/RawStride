# T703. Rating, turning and moving thousands of images without a stall — Done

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
| 2026-12-25 | Ready for review | **Stores:** `WriteQueue` in `ratings.rs`, used by both stores, holds the queued writes and the number of each path's write; the number less the writes taken is its place. Only `put` and `pop_front` change it, both parts together. The scan of the sent writes stays. `turn_many` finds duplicates with a set. **Moves:** each entry's index is in its path's `unsent` or `sent` list until it is answered or skipped, in place of the entry's two flags; beside them an ordered set of all unsent entries, a count of the entries left and, per path, of those not skipped. `finish` looks a failure up in one set of every moved file. `next_to_send` is new, and `send_moves` (`main.rs`) takes one image at a time with it; `to_send` keeps its signature. **Deletes:** a count per path of the entries not skipped. **Run instead of `check.ps1`** (Linux): the four files unchanged in a throwaway crate, with copies of the texts, folder rules and `FileRequests` they use: 134 passed, 0 failed, 0 ignored, of them 9 new; before the change 125 passed. Every test of the four files ran; in two rating tests the lines about the loupe's and the contact sheet's key maps met stubs. The same 9 tests pass on the code before T703 (with a searching `next_to_send` added), so the models match it. `cargo clippy` for `x86_64-pc-windows-msvc`, all targets, `-D warnings`: no warnings in the crate, checked and not linked, with empty stand-ins for the vcpkg libraries and the C++ compiler; without them it stops at `turbojpeg.h not found` and `LibRaw headers not found`. `cargo fmt --check` clean. No Windows run and no `Mode` or `Tested state` lines: `check.ps1` is the reviewer's. **Planted faults,** one at a time in a copy, 17 in all, each failed at least one test, among them the model test of its file (the deletes have none: their new test failed): a new value put last in the queue; the places not following a taken write; a taken write left in the index; a sent write counted as newer without its number (both stores); a stopped write's count left (both); a replaced sent write's count left; a duplicate turned twice; a duplicate in a batch lost; a failed unsent move left in the list to send; an answer given to the unsent entry first; a skipped entry still held (moves, deletes) or still counted as left; `next_to_send` starting at the entry given. **Linear:** counted for the polls only, as T615 does, by the calls of `is_waiting`: with 10,000 images, two of them waiting, three tries look at 5 images, and a poll when only the two are left at 2. The stores' and the batch's other lookups cannot be counted without code only for the test; not counted. |
| 2026-12-25 | Ready for review | **Review:** the code before and after, side by side in one program outside the repository, driven by the same random steps and compared after each: 2,000 runs of 400 steps for the ratings (172,557 writes) and for the turns (150,741), and 40,000 batches of moves through the loop of `send_moves` (199,338 images sent, skipped or stopped), with overflow checks on: no difference. **Measured** as before (Linux, release build, the queues alone), 10,000 images: a rating key 2.7 s → 8 ms, a turn 5.7 s → 20 ms, the end of a batch of moves 8 s → 5 ms, all answers 2.5–5.4 s → 6–17 ms; twice the images take about twice the time. No fault found. The known limit is replaced by what is left: `pending_paths` in each frame |
| 2026-12-25 | Done | `check.ps1` on GitHub (Windows, run 51770857952) all OK: 5356 passed, 0 failed, 170 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD a5c58116c86904aa4aacc7e6806dfcf134ea6bdf<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: the program on a screen. For the owner's hand check, on copies: rate, turn, move with X and P, and undo, with many images marked. The branch is merged after the hand checks of K10a1 and L7, on the owner's yes |
| 2026-12-26 | Done | Hand-checked by the owner on 1,590 images, most of them DNG: approved. The rating, turning, moving and undo were given in quick succession; several errors were shown, whose texts were not noted, and everything was right once the writes and moves had ended. The cause of the errors is not known and was not reproduced. The writing felt slow: by the measurement of 2026-11-22 (4.8 DNG files a second with four processes) one change of 1,590 images takes about 5 to 6 minutes; the owner's run was not timed. `safe_write.rs` and `verify.rs` were not changed on the branch |
