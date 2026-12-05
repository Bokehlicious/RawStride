# T439. The sharpened fit view engine test no longer depends on timing — Open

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
