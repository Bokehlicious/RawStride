# T599. A thumbnail being made when its file is forgotten is neither cached nor sent — Done

- **Why:** owner, 2026-12-18. Two items in `docs/tasks/known-limits.md` have one cause: "A gone
  file's thumbnail made while it went may be kept" (Tabs following the disk, T257 review) and "A
  removed image can keep its thumbnail" (Searching and filtering in a catalog tab, T597).
  `ThumbWorker::forget_path` removes only the cache's entries; a request of that path being made at
  the time comes back, `run_worker` caches its result and sends it, so the cell shows the old
  picture. The user sees a thumbnail of a file that is gone, or the old picture of another file
  that later comes under the same name. T597's export test works around it by forgetting the file
  again; with the fault fixed, that workaround goes.
- **Crates:** `rawstride-thumbcache`, `rawstride`. **Files:**
  `crates/rawstride-thumbcache/src/worker.rs`, `crates/rawstride/src/main.rs` (one test only, see
  point 5), `docs/test-inventory.md`.
- **Model:** Opus — concurrency: the worker's threads and what a result does when it comes back.
- **What:**
  1. **`forget_path` marks the path's requests in flight.** `State::in_flight` keeps, for each
     request being made, its path and whether it was forgotten (for example
     `HashMap<RequestKey, InFlight>` with `path: PathBuf` and `forgotten: bool`). `forget_path`
     sets `forgotten` on every in-flight request whose path equals `path` (compared as it compares
     the cache's paths), at any generation, cell size and orientation, in the same lock as it
     removes the cache entries. The duplicate check in `request` is unchanged: a forgotten request
     still in flight still refuses the same request (same key), so one key has at most one
     in-flight entry.
  2. **`run_worker` neither caches nor sends a forgotten result.** When a request comes back, its
     in-flight entry is removed as now; if it was forgotten, its result is not put in the cache
     (whatever the epoch) and no event is sent (whatever the generation). A result not forgotten
     is cached and sent as before. Why not sent: the cell's re-request after the forget is refused
     as a duplicate while the old request is in flight, but `ThumbGrid` has already marked it
     `Requested`; a sent `Ok` event would then make the cell `Ready` at its cell size, which is
     never asked for again, so it would keep the old picture. Without the event the cell stays
     `Requested`, which `ThumbGrid` asks for again on each frame (the contact sheet repaints every
     50 ms while a visible cell is requested), and the next request reads the file anew. Because
     `forget_path` and the handling of a result both take the state lock, a forget either comes
     before the result is handled (neither cached nor sent) or after it (removed from the cache);
     there is no third case.
  3. **Every user of `ThumbGrid` asks again.** Check each view that requests thumbnails from a
     `ThumbWorker` (the contact sheet, and any filmstrip or strip that has its own `ThumbGrid`):
     a cell left `Requested` after a forgotten request must be asked for again without an event
     from the worker (a repaint while a visible cell is requested). If one does not, stop and
     report it; do not change shell code.
  4. **Queued requests stay; comments follow.** A request still in the queue reads the file when
     it is taken, after the forget, so its result is true; `forget_path` does not remove queued
     requests. Update the comments that describe what a result does when it comes back:
     `forget_path`'s doc (requests in flight, and why queued ones are left),
     `set_generation_keeping_cache`'s doc, `State::cache_epoch`'s doc and the comment in
     `run_worker` before the cache insert.
  5. **T597's workaround removed** (`main.rs`,
     `catalog_folder_hides_confirmed_exports_and_keeps_current_on_the_original` in
     `catalog_window::connected::search` only). Inside the wait "the removed original's cell to be
     Missing and failed", the block that calls `forget_path` and `ThumbGrid::forget` again when the
     cell is Ready, and its comment, are removed; the wait and every assertion of the test stay.
     If the test then fails, stop and report: that is a fault this task has not fixed.
- **Tests to add** (`worker.rs`, its `tests` module, with `gated_worker`, `wait_until_started`,
  `open_gate`, `wait_until_nothing_in_flight`, `next_event` and `calls`). "No event" is checked
  with `worker.events.try_recv()`, as the existing tests do (`worker.try_recv()` drops other
  generations' events). Each test waits for the second event before it asserts `calls`.
  1. `a_thumbnail_being_made_when_its_path_is_forgotten_is_neither_cached_nor_sent`: a request of
     `"same"` held at the gate, `forget_path("same")`, the same request again while held (refused:
     the source still called once), the gate opened, `wait_until_nothing_in_flight`; no event was
     sent; the same request again calls the source a second time and its event is sent.
  2. `forgetting_a_path_leaves_another_path_being_made_cached`: a request of `"other"` held at the
     gate, `forget_path("same")`, the gate opened, its event received with `next_event`; the same
     request of `"other"` again is answered from the cache (the source called once).
  3. `an_old_generations_thumbnail_forgotten_while_being_made_is_not_cached`: a request of
     generation 0 held at the gate, `set_generation_keeping_cache(1)`, `forget_path`, the gate
     opened, `wait_until_nothing_in_flight`; no event is sent, and the path's request in
     generation 1 calls the source again.

  These tests follow a worker thread: they wait for the gate and the worker's state, never on time
  (`docs/TESTING.md` §4.8).
- **Not in this task:** shell code (the calls of `forget_path`, `ThumbGrid`); other tests in
  `main.rs`; `docs/tasks/known-limits.md` and `CHANGELOG.md` (the reviewer, at Done).
- **Rules:** `AGENTS.md`, `docs/tasks/README.md`, `docs/TESTING.md` §4.8.
- **Done when:** `.\tools\check.ps1` is all OK; point 3's check is reported; the load run of
  `docs/TESTING.md` §4.8 is reported for the three new tests and for
  `catalog_folder_hides_confirmed_exports_and_keeps_current_on_the_original` (30 runs each, all
  passing); and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Open | Added (owner, 2026-12-18). Cold read: points (a) one lock, no third case, and (b) a queued request reads the file after the forget, both match the code; no shell caller of `forget_path` needs an in-flight result cached after it. Found: a forgotten request still in flight refuses the cell's re-request as a duplicate while `ThumbGrid` marks it `Requested`, so a sent `Ok` event would leave the cell `Ready` with the old picture; point 2 now also leaves the event unsent (the cell is asked for again while `Requested`), point 3 added to check each `ThumbGrid` user, test 1 checks the refused duplicate. Also added: the other comments that go stale (point 4), `events.try_recv()` for "no event", and the order of waits in tests 1 and 2 |
| 2026-12-18 | Ready for review | `forget_path` marks matching in-flight requests under the cache lock. The worker discards their results before cache insertion and event delivery. Queued work and duplicate checks retain their behavior. The contact sheet, Preview filmstrip and Map strip retry requested originals and exports on a 50 ms repaint. Removed the repeated forget in the catalog export test. Load run (unfiltered test binaries, no compilation): each of the three worker tests and the catalog export test passed 30/30, with zero failures. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state: HEAD 48f48d5a4f93b42484c48a663444e740916ef5c6` · `Tested state: files fcb05d3f5b9ed38876fdb28053622a1995ade5396706b56c1196fddf8c8a7424` · `Tested state: unchanged during the run`. |
| 2026-12-18 | Done | Review: points 1–5 match the code and the task; only the named files changed. `forget_path` marks in-flight requests by path in the same lock as the cache removal; `run_worker` removes the entry and skips both cache and event for a forgotten one. Point 3 checked by the reviewer: `Entry::wants` is true for `Requested`, and the contact sheet (`thumbnail_requested`) and the strips repaint every 50 ms while a kept cell is requested. The three tests use one gated worker thread and wait on the gate and `in_flight`, not on time (`docs/TESTING.md` §4.8); load run reported 30/30 each. Extra code review (`reviewing.md` §8.3, two crates; owner's yes): `/code-review` medium, no findings. Reviewer's `check.ps1`: all OK, 4726 passed, 0 failed, 145 ignored, no clippy warnings, the same `files` state as the agent's run. Leftovers: the two items it fixes removed from `known-limits.md` (Tabs following the disk; Searching and filtering in a catalog tab); the waits `next_event` and `wait_until_nothing_in_flight` not naming the state they saw to `known-limits.md`, For developers, Thumbnails (three `good first issue` issues already open). `CHANGELOG.md`: a Fixed line. No owner decision to record: ADR 0026 §3.2 still holds as written. |
