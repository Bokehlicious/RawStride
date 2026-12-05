# T439. The sharpened fit view engine test no longer depends on timing — Done

- **Why:** (the owner asked for the task, 2026-12-05; waits for T438, which edits the same file)
  `the_fit_view_made_with_sharpening_on_is_sharpened` failed once at T366's review (2026-11-29) and
  passed on the next run: the sharpened fit view was 1440 × 1080, the plain one
  1000 × 750. The state starts with a view of 1920 × 1080 until the first `frame` call gives the
  real size. The helper `fit_view` opens the folder before it has asked for any frame, so a worker
  may render a view for 1920 × 1080 first, and the first ready frame may draw it. The program is
  right; the test is not.
- **Crates:** `rawstride-viewcore`. **Files:** `crates/rawstride-viewcore/tests/engine.rs` only.
- **Model:** Opus — concurrency.
- **What:**
  1. In `fit_view`, make `Screen` and call `screen.frame()` once before `core.open_folder`, so the
     core knows the view's size (`VIEW`) before it has anything to render. A short comment says why.
  2. In `the_fit_view_made_with_sharpening_on_is_sharpened`, also assert that the plain view is
     1000 × 750. Keep every existing assertion. No `sleep` is added.
- **Tests to add:** none; the task makes an existing test deterministic. Show the fix: with a
  temporary `std::thread::sleep` of 500 ms in `fit_view` just after `core.open_folder`, the test
  with the new size assertion fails without point 1 and passes with it (`cargo test --workspace`).
  Remove the sleep and say both results in the log.
- **Not in this task:** production code; T438's test; other tests, also if they open a folder
  before the first frame (name any whose assertions depend on the view's size).
- **Rules:** if the test cannot be made deterministic this way, stop and say so. `AGENTS.md` §5:
  never weaken a test.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the file above (and
  this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for T438. Cold read: no gaps; only the wording on other tests made narrower. Its entry in `known-limits.md` removed |
| 2026-12-05 | Open | T438 is Done. No chain review: the two tasks only share a file and do not work together |
| 2026-12-05 | Ready for review | With a temporary 500 ms sleep after `open_folder`, `cargo test --workspace --test engine the_fit_view_made_with_sharpening_on_is_sharpened -- --exact` failed at the new plain-size assertion (1440 × 1080; expected 1000 × 750) before the early frame and passed with the early frame. Removed the sleep. `check.ps1` passed all five checks. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 2dc2cadafe414fce2afa4b1e1d544665d777fd3f`<br>`Tested state: files 192c7417b0efab9dd1db078c9f75614367becfc57691ff2696b0a18072e157a7`<br>`Tested state at end:`<br>`Tested state: HEAD 2dc2cadafe414fce2afa4b1e1d544665d777fd3f`<br>`Tested state: files 192c7417b0efab9dd1db078c9f75614367becfc57691ff2696b0a18072e157a7`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed: both points done, diff only `tests/engine.rs` and this file. `State::frame` stores `view_px` with no folder open and `open_folder` keeps it, so the first render uses the real size. The log named no other test whose assertions depend on the view size, as "Not in this task" asked; the reviewer found one, `with_fine_details_on_a_raw_image_at_fit_gets_a_fine_view_from_the_whole_image` (opens before the first frame, asserts the 25 % size), added to its entry in `known-limits.md`, "The view core's engine tests". Reviewer's `.\tools\check.ps1`: all OK, no clippy warnings, the test ok. No test added, so `docs/test-inventory.md` unchanged; no change log line (test only). No hand check |
