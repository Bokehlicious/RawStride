# T440. The fine details engine test no longer depends on timing — Open

- **Why:** (the owner asked for the task, 2026-12-05, after T439's review)
  `with_fine_details_on_a_raw_image_at_fit_gets_a_fine_view_from_the_whole_image` failed under
  T438's temporary 250 ms sleep in `Screen::frame` and has the cause T439 fixed in `fit_view`. The
  state starts with a view of 1920 × 1080 until the first `frame` call gives the real size
  (`VIEW`, 1000 × 800). The test opens the folder before it has asked for any frame, so a worker
  may render the reduced view, and then the fine view, for 1920 × 1080 first, and the frame the
  test waits for may draw them: `Screen::frame` accepts finished views before it calls
  `core.frame(VIEW)`, so the first frame still accepts them against 1920 × 1080, and a fine view
  of the wrong density still serves and counts as `FineState::Shown`. The test asserts the size of the 25 % fit view of 1000 × 800
  (`scale::scaled_size(4000, 3000, 0.25)`). The program is right; the test is not.
- **Crates:** `rawstride-viewcore`. **Files:** `crates/rawstride-viewcore/tests/engine.rs` only.
- **Model:** Opus — concurrency.
- **What:**
  1. In `with_fine_details_on_a_raw_image_at_fit_gets_a_fine_view_from_the_whole_image`, make
     `Screen` and call `screen.frame()` once before `core.open_folder`, so the core knows the
     view's size before it has anything to render. A short comment says why, in the words of the
     one in `fit_view`.
  2. Keep every existing assertion, with the same expected values. No `sleep` is added.
- **Tests to add:** none; the task makes an existing test deterministic. Show the fix: with a
  temporary `std::thread::sleep` of 2 s just after `core.open_folder` in this test (long enough for
  the fine view's full render at `opt-level = 1`), it fails without point 1 and passes with it
  (`cargo test --workspace`). Without point 1 it is expected to fail at one of the two size
  assertions (fine view against the reduced view, or against `scaled_size(…, 0.25)`), with
  1440 × 1080 against 1000 × 750; which one depends on the order `textures.values()` gives.
  Remove the sleep and say both results in the log, with the assertion that failed and its values.
- **Not in this task:** production code; `fit_view` and the other tests, also
  `the_texture_budget_holds_while_stepping_through_a_folder` (its entry in `known-limits.md`
  stays).
- **Rules:** if the test does not fail with the sleep before point 1, or still fails after it,
  stop and say so instead of changing anything else. `AGENTS.md` §5: never weaken a test.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the file above (and
  this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added. Its part of the entry in `known-limits.md` removed. Cold read: cause confirmed and the accept order in `Screen::frame` added to Why; the temporary sleep raised from 500 ms to 2 s (the fine view needs a full render); either size assertion may be the one that fails without point 1 |
