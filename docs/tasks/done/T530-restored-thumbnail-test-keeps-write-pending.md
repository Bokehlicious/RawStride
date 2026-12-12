# T530. The test of a restored catalog thumbnail keeps the safe write pending until it has looked — Done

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
| 2026-12-12 | Ready for review | **Before the fix** (messages added): alone 100 counted, 100 passed; under load (the `search` module) 100 counted, 100 passed; no `until` timeout, none skipped. Stopped and reported as point 1 says; the owner then asked for the fix (2026-12-12). **Cause shown** with a temporary `wait_for_write` before the thumbnail is asked for again (removed): 3 of 3 runs failed at the `missing.contains(&path)` assert after the `until`, as in CI, with `write pending: false, cell: Ready`. The write's answer came first, so `poll_thumbnails` cleared the mark, which is right; the fault was the test's order. **Fix:** a `SearchWindow` helper `draw_grid_only` draws the grid without `Loupe::draw`, and the test uses it in its wait for `Ready`; the asserts' conditions are unchanged. **After the fix:** alone 10 of 10 passed, under load 10 of 10 passed, no timeout, none skipped; the owner approved 10 + 10 runs instead of 100 + 100 (2026-12-12). `cargo fmt` changed only line breaks after these runs. **Final `check.ps1`:** `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD d385ba0f8b8034cc8f7c78184fb83093cc86f535`; `Tested state: files f9260a121b61bd899c741976e7bd00e99336338e05569f7c0d59dd33567c0e8a`; `Tested state: unchanged during the run`. Summary: `cargo fmt --all --check: OK`; `personal data: OK`; `commit message hooks: OK`; `cargo audit: OK`; `cargo test --workspace: OK`; `cargo clippy --workspace --all-targets: OK`; `cargo doc --workspace --no-deps: OK`. The `check.ps1` run before it failed on formatting (corrected) and on `interrupt_ends_a_low_priority_process_waiting_for_a_ready_marker` (`rawstride-metadata`, a 5 s wait ran out). **Other tests of the `search` module that failed under load**, not changed, messages not kept, cause unknown: `last_import_tab_lists_the_imported_images` (2 of 100 runs before the fix, 3 of 10 after), `undo_drops_a_catalog_hit_in_the_picked_folder` (1 of 10 after), `rating_a_deleted_raw_from_a_folder_leaves_its_sidecar_bytes_unchanged` (1 of 100 before). Another project was compiling on the machine during part of the runs. |
| 2026-12-12 | Done | Review (reviewer): only the test and a `SearchWindow` helper changed; the asserts' conditions are as before, with the state in the message. The cause agrees with the code: `poll_thumbnails` clears the mark when the file is back and no write is pending. The hold is sound: in non-test code only `Loupe::draw` calls `metadata.poll`, which sends and answers the writes, and `draw_grid` does not, so the order no longer depends on timing; the 10 + 10 runs are enough for that. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4067 passed, 0 failed, 139 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD d385ba0, files f9260a12…, the same as the agent's run). Leftover: the four other tests that failed now and then are in `known-limits.md` ("For developers", "Tests that fail now and then"). No user-visible change, so no `CHANGELOG.md` line; no test added, so `docs/test-inventory.md` unchanged |
