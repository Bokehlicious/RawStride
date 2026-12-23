# T667. The folder delete's tests remove a folder nothing has open — Done

- **Why:** two tests of T649 (`crates/rawstride/src/main.rs`) have each failed once and passed in an
  unchanged run, both with "The process cannot access the file because it is being used by another
  process" (os error 32) from the test's own `remove_dir_all(..).unwrap()`:
  `after_gone_the_preview_and_the_compare_close_and_the_next_tab_is_loaded` (T666's review,
  2026-12-22) and `a_closed_catalog_follows_when_it_opens_unless_the_folder_is_back` (CI on
  `feature/gui-workspace`, 71265ca, 2026-12-22; the same commit passed on `main`). `known-limits.md`
  ("Tests that fail now and then") asks for a task when it happens again (owner, 2026-12-22).
- **What must never happen:** the program's own code changes; a test checks less than it did; a
  removal that never succeeds passes as if it had.
- **Crate:** `rawstride`, test code only. **Files:** `crates/rawstride/src/main.rs`;
  `docs/test-inventory.md` only if a test is added.
- **The cause, from reading the code, not proven by a run** (confirm it first): before the delete is
  sent, the program holds its readers (`hold_readers`) and waits for them. The metadata worker's read
  of the folder's ratings is not one of them. In the program that is safe: the worker does one request
  at a time, so the delete comes after the reads sent before it (`run_serial` and `run_pooled` in
  `crates/rawstride-metadata/src/worker.rs`). The tests never let the request reach the worker: they
  remove the folder themselves, in one try, while that read can still have an image open.
  - The catalog's tests (`mod delete_folder` under `connected`): `window` loads the tab, which starts
    the read, and does not wait for its answer, as `Sheet::new` does.
  - `after_gone_the_preview_…` starts a read on purpose just before the removal, to show that an
    answer that comes after the folder is gone changes nothing.
  - The same fault, not seen to fail: `closing_after_the_request_waits_and_closes_only_after_gone`
    removes the folder itself after a round answered "still there", which loads the tab again and so
    starts a read that nothing waits for.
- **What:**
  1. Confirm the cause in the code. Two other cases are known and are not a reason to stop: readers of
     a tab opened through a junction, and a stopped catalog index whose thread has not ended yet. In
     the program both end in a refusal, since the delete first opens every item without sharing
     (`check_free` in `folder_delete.rs`). If you find another, stop and report it.
  2. In the catalog's tests, no read of the folder is on its way when a test removes it: wait for
     what the code guarantees, not for a time. A tab opened later can make the program forget a read
     that is still running, so the wait is in `window` itself, after the tab is loaded. It takes in
     the metadata worker's answers only and draws no frame: a frame can start an index check, and
     some of these tests turn the catalog off next.
  3. In `after_gone_the_preview_…` the read stays on its way: its answer must still be taken in only
     after "gone", as now. The removal is tried again while the read has a file open, without taking
     in any answers between the tries. The time limit only stops a test that would hang.
     `closing_after_the_request_…` waits for the ratings before it removes the folder.
  4. All these removals use one helper that tries again (another program, such as an antivirus
     program, can also hold a file for a moment). A removal that does not succeed fails the test and
     says which folder and the last error; an error counts as success only if the folder is gone.
     The helper does not replace the waits of points 2 and 3. `remove_when_closed` does not fail, on
     purpose, and stays as it is.
  5. Look through the other tests that remove the folder with the same two helpers (`Sheet::gone`
     and the catalog tests' `gone`) or directly after a delete was sent, for the same fault. Say in
     the report, for each, why no read is on its way.
- **Tests to add:** none needed. The tests' own checks are not changed.
- **Not in this task:** the watcher's test in the same part of `known-limits.md`; other tests that
  remove folders; the program's waits.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.8; no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above and this
  task's file, and the changed tests pass repeatedly in unchanged runs. One green run does not show
  that a rare failure is gone: the report says how many runs were made.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's yes 2026-12-22, after the failed CI run). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent; the reviewer checked its main findings in the code). The program is safe: one worker thread does the delete after the earlier reads, and a file still open gives a refusal. Written in: a third test with the same fault; where the wait goes and that it draws no frame; the two known cases that are not a reason to stop; one helper that tries again and fails with the last error. Nothing needed the owner |
| 2026-12-22 | Ready for review | The cause is confirmed in the code; no other way for the program to have a file open was found. `wait_for_ratings` (the worker's answers only, no frame) in the catalog tests' `window` and before the removal in `closing_after_the_request_…`; `remove_or_fail` (tries again; fails with the folder and the last error) in both `gone` helpers and the four removals made directly after a delete was sent. In `after_gone_the_preview_…` the read stays on its way. No test added, no check changed. Run on Linux: `cargo fmt --all --check`, `git diff --check`, and a clippy type-check of the Windows code with its tests, all without errors. **Not run:** `check.ps1` and the tests, which need Windows, so 0 test runs; the repeated runs are left to the review |
| 2026-12-23 | Done | Review: approved. Test code only; no file outside the list; no check changed. The task agent used the helper in three more removals made while a delete runs, within point 5. `check.ps1` in CI on Windows, four runs in a row, all seven steps OK, 5182 passed, 0 failed, 169 ignored in each: 70c84a4, 45d52b4 (documents only in between) and twice e99f3ac (with T668). `Mode: ordinary`; `PW_TESTDATA: not set`. The fault was rare, so the runs do not prove that it is gone; what does is that no read is on its way when a folder is removed, and that the one left on purpose is waited out. The two rare refusals in the program are in `known-limits.md`, "Delete to the Recycle Bin" |
