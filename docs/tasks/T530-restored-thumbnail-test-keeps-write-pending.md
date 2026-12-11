# T530. The test of a restored catalog thumbnail keeps the safe write pending until it has looked — Open

- **Why:** `a_restored_catalog_thumbnail_keeps_missing_during_a_safe_write` (`main.rs`, in
  `tests::reload_folder::catalog_window::connected::search`) failed once in CI: run 48882576726 on
  `main`, commit `34ec9d5`, `assertion failed: search.search().missing.contains(&path)` at the
  assert after the `until` that waits for `CellState::Ready`. The same commit passed on
  `feature/gui-workspace` (run 48882576834), and six local runs alone passed (owner, 2026-12-11:
  make it a task, as T523 did for the other intermittent test). The probable cause is in the test,
  not shown yet:
  - the test starts a rating write with `metadata.set_rating(&path, Stars(2))`, which the
    metadata worker runs on its own thread, and then waits only for the thumbnail to be `Ready`;
  - the two asserts after it need the write to be still pending when the restored thumbnail's
    event is handled (`search().missing` still holds the path, `write_pending(&path)` is true).
    On a slow machine the write can be answered, or the thumbnail event can be handled in a later
    frame than the answer, so the order the test depends on is not fixed.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the test and the
  `SearchWindow` test helpers only).
- **Model:** Opus — threads that run at the same time, and the cause still to be shown.
- **What:**
  1. **Show the cause first.** Give the two asserts after the `until` a message: whether
     `write_pending(&path)` is true and the state of `thumb_grid.state(0)`. The messages are
     added here and stay in point 2. Run the test alone, up to 100 counted runs or until it has
     failed three times:
     `cargo test --workspace -- --exact tests::reload_folder::catalog_window::connected::search::a_restored_catalog_thumbnail_keeps_missing_during_a_safe_write --nocapture`.
     Then run it under load: first `cargo test --workspace --no-run`, then the whole `search`
     module (`cargo test --workspace -- tests::reload_folder::catalog_window::connected::search:: --nocapture`;
     its tests run in parallel threads), up to 100 times, with the same count and stop rule. Do
     not start several `cargo test` processes at once in the same `target` (the build lock).
     Count a run only when the test did not print "Skipped". A timeout of `until` ("catalog
     index timed out") is noted separately from the two asserts. A loop of 100 runs is done by a
     script written with the Write tool to the scratchpad (`CLAUDE.md` §3), not inline. For each
     failure, note which assert failed and the messages, and put the counts and the messages in
     the log row. If the failures point to non-test code (the order in which `missing` is cleared
     and the write answer is handled), or if the test has not failed in 100 runs either way,
     stop and report before changing anything.
  2. **The fix, in the test.** Make the order fixed instead of lucky: the write must be pending
     when the thumbnail event is handled. The hold already exists in
     `a_deleted_catalog_thumbnail_is_not_checked_while_a_write_is_pending` (`main.rs`, about line
     28500): it keeps the metadata write in its queue by not calling `Loupe::draw` (which polls
     `self.metadata`) and drawing only the grid, with `ctx.run_ui(… loupe.draw_grid(ui, rect,
     rect, None, &mut Vec::new()))` inside `until`. Do the same here for the wait for
     `CellState::Ready` (a `SearchWindow` helper is allowed). The write then stays queued, so
     `write_pending(&path)` and `missing.contains(&path)` no longer depend on timing, and
     `window.finish()` after the asserts answers the write as now. A queued write stands for "the
     safe write is running"; that is accepted. If `draw_grid` alone does not make the thumbnail
     `Ready` or does not handle the restored event, stop and report; do not add a hook to
     non-test code. `FakeSubmit` in `metadata.rs` cannot be used: `Loupe::metadata_worker` is the
     real `MetadataWorker`. No change to non-test code. The asserts stay as they are.
  3. Run the test again as in point 1 (100 counted runs, alone and under load) and put the result
     in the log row. The Ready-for-review row also carries the `Mode`, `PW_TESTDATA` and `Tested
     state` lines and the summary of `test-output.txt` from the final `.\tools\check.ps1`
     (`README.md` rule 9, `TESTING.md` §5.1).
- **Tests to add:** none; the changed test is point 2.
- **Not in this task:** the other tests of `SearchWindow` unless point 1 shows the same failure in
  them.
- **Rules:** `AGENTS.md`; `README.md` rule 5. This task is the owner's approval to change this one
  test's setup; its assertions are not weakened.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above
  and this task file (its status and log row). The owner's own uncommitted files, such as
  `docs/tasks/README.md`, are not the agent's.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Open | Added from CI run 48882576726 on `main` (owner, 2026-12-11: the test that fails now and then becomes a task). Not yet cold-read. |
| 2026-12-11 | Open | Cold read (fresh agent): the cause is plausible (one `Loupe::draw` frame sends and a later one answers the write, so a slow thumbnail decode can come after the answer). Changed: point 1 now has separate alone and under-load runs (build once, no parallel `cargo test` in one `target`), a stop if it never fails, a separate count for `until` timeouts and a script for the loop; point 2 names the existing hold (the grid-only loop of `a_deleted_catalog_thumbnail_is_not_checked_while_a_write_is_pending`) instead of `metadata.rs` (`FakeSubmit` cannot be plugged into `Loupe`); point 3 and Done when name the log lines and the allowed task-file diff. No other file changes (`test-inventory.md` untouched, no test added). |
