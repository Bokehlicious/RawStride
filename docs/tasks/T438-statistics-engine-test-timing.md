# T438. The statistics engine test no longer depends on timing — Open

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
  (`known-limits.md`); other tests.
- **Rules:** if the test cannot be made deterministic this way, or another assertion in it turns out
  to depend on timing too, stop and say so. `AGENTS.md` §5: never weaken a test.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the file above (and
  this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added. Cold read: the temporary sleep raised from 100 to 250 ms (the dwell is 150 ms), the gate extended to the `step(1)` block, Why corrected |
