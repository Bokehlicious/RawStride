# T438. The statistics engine test no longer depends on timing — Done

- **Why:** CI failed on 2026-12-05 (run 47490962604, commit 251e676; the same commit passed on
  `main`), and the owner has seen the failure before. In
  `statistics_are_asked_once_per_opened_image_after_its_first_view` the first ready frame already
  had statistics: `assert_eq!(f.statistics, None)` failed with `Some(Available(..))`. The view core
  asks for the statistics after `Config::dwell` (150 ms), once the shown view and the wanted 100 %
  view are accepted (`State::statistics_job`). When the test thread stalls past the dwell, a worker
  can answer between `Screen::frame`'s `accept` and its `core.frame(VIEW)`. The test assumes it does
  not. The same holds for the assertions after `core.step(1)`. The program is right; the test is
  not.
- **Crates:** `rawstride-viewcore`. **Files:** `crates/rawstride-viewcore/tests/engine.rs` only.
- **Model:** Opus — concurrency.
- **What:**
  1. Give the test's `Recorder` a gate that can hold back `Backend::statistics`: a shared flag,
     off by default (so no other test changes behaviour). While it is on, `statistics` waits before
     it records its call and before it answers. The wait ends by itself after `WAIT`, so a failing
     test cannot hang.
  2. In `statistics_are_asked_once_per_opened_image_after_its_first_view`, turn the gate on before
     the folder is opened and off after the three assertions on the first ready frame (status
     `Ready`, no statistics, no recorded `statistics a Raw` call), before the wait for
     `has_statistics`.
  3. Turn the gate on again before `core.step(1)` and off after the two assertions on that frame
     (`pos` 1, no statistics), before the wait for `has_statistics`.
  4. Keep every existing assertion, with the same expected values. No `sleep` is added to make the
     race less likely.
- **Tests to add:** none; the task makes an existing test deterministic. Show the fix: with a
  temporary `std::thread::sleep` of 250 ms (longer than the dwell) in `Screen::frame` between the
  `take_views` loop and `core.frame(VIEW)`, this test fails before the change and passes after it
  (`cargo test --workspace`). Remove the sleep and say both results in the log, and what other
  tests did under the sleep (they are not to be changed).
- **Not in this task:** production code; `the_fit_view_made_with_sharpening_on_is_sharpened`
  (T439); other tests.
- **Rules:** if the test cannot be made deterministic this way, or another assertion in it turns out
  to depend on timing too, stop and say so. `AGENTS.md` §5: never weaken a test.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the file above (and
  this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added. Cold read: the temporary sleep raised from 100 to 250 ms (the dwell is 150 ms), the gate extended to the `step(1)` block, Why corrected |
| 2026-12-05 | Ready for review | Added a test-only statistics gate with a `WAIT` timeout and kept every assertion. With the temporary 250 ms sleep, `cargo test --workspace --no-fail-fast` reproduced T438 at the first ready frame (`Some(Available(..))` instead of `None`). The same test passed with the gate. Under the sleep, `the_texture_budget_holds_while_stepping_through_a_folder` failed in both runs, `the_fit_view_made_with_sharpening_on_is_sharpened` failed only before the gate, and `with_fine_details_on_a_raw_image_at_fit_gets_a_fine_view_from_the_whole_image` failed only after the gate. The other test targets reported no failures in either run. Removed the temporary sleep and ran `tools/check.ps1` with all steps OK. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state at start:`<br>`Tested state: HEAD 9bfdbfb472487b0a34176c66f9d30c4afc256cbd`<br>`Tested state: files 6a9592b30612821a9ca76b0e1966f2ca4e2f7fe9cd97b07cc01c8110151c8df3`<br>`Tested state at end:`<br>`Tested state: HEAD 9bfdbfb472487b0a34176c66f9d30c4afc256cbd`<br>`Tested state: files 6a9592b30612821a9ca76b0e1966f2ca4e2f7fe9cd97b07cc01c8110151c8df3`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed: all four points done, diff only `tests/engine.rs` and this file. The gate cannot hold back a view: `State::statistics_job` asks only after the shown view is on the screen and the dwell, so `Ready` comes first; the held call waits at most `WAIT`; `Recorder::default()` gives each test its own gate. Reviewer's `.\tools\check.ps1`: all OK, no clippy warnings, the test ok. No test added, so `docs/test-inventory.md` unchanged; no change log line (test only). Leftovers: the two `Fake` tests that failed only under the temporary 250 ms sleep are in `known-limits.md`, "The view core's engine tests". No hand check. T439 set Open |
