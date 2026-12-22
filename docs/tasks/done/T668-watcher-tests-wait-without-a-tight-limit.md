# T668. The watcher's tests do not fail on a slow machine — Done

- **Why:** `watch_again_right_after_a_set_without_the_folder_opens_nothing`
  (`crates/rawstride/src/watcher.rs`) timed out once in T637's first ordinary run (2026-12-21) and
  passed in the unchanged rerun (`known-limits.md`, "Tests that fail now and then"). The records do not say
  which of its two waits ran out: `wait_until_watching` (10 s) or `wait_until_applied` with
  `STOP_WAIT` + 1 s, 2.5 s in all. A busy machine can use up either, and `docs/TESTING.md` §4.8 does
  not allow a test to rely on a time limit being long enough. Five other waits for
  `wait_until_applied` have 2 s. Taken up with T667 (owner, 2026-12-22).
- **What must never happen:** the program's own code changes; a test checks less than it did; a wait
  that never ends passes or hangs.
- **Crate:** `rawstride`, test code only. **Files:** `crates/rawstride/src/watcher.rs`.
- **What:**
  1. The six waits in the tests that give `wait_until_applied` 2 s or `STOP_WAIT` + 1 s use one
     helper of the test module. Its limit is 60 s, as in T667's tests, and only stops a test that
     would hang: on a local folder and with the thread alive, a set is published at last, since an
     ending watch is dropped after `STOP_WAIT` and an open to be closed is closed when it comes back.
  2. When the limit runs out, the test fails and says what it waited for and the state it saw: the
     number of the set waited for and of the newest one applied.
  3. The limit in `wait_until_watching` for the watch to open, and the 5 s in the test of `Applied`
     that waits for another thread to publish, become 60 s too. The rest of both stays as it is.
  4. The two waits of `Duration::ZERO` and the test that a wait times out test the time itself and
     stay as they are.
- **Tests to add:** none. The tests' own checks are not changed.
- **Not in this task:** the waits for events (`events_until`, `events_for`); the program's
  `STOP_WAIT` and `DROP_WAIT`.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.8; no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the file above and this
  task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's yes, 2026-12-22). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent). Written in: six waits, not five; when a set is published at last; which wait ran out is not known, so `wait_until_watching`'s limit is raised too; the 5 s of the test of `Applied`. Nothing needed the owner |
| 2026-12-22 | Ready for review | The six waits use one helper, `wait_for_last_set`, with a 60 s limit (`HANG_LIMIT`); its failure names the set waited for and the newest one applied. The same limit in `wait_until_watching` and in the test of `Applied` that waits for another thread. No test added, no program code changed. `check.ps1` and the tests were not run by the task agent: it worked on Linux, where the script and the Windows tests cannot run; the reviewer runs them on GitHub. Run on Linux: `cargo fmt --all --check` and `git diff --check` clean; clippy type-check of the Windows code with its tests, no warning except the expected one about rc.exe |
| 2026-12-23 | Done | Review: approved. Test code only; only the named file; the limits are the only change to the tests' checks. `check.ps1` in CI on Windows, two runs in a row on e99f3ac, all seven steps OK, 5182 passed, 0 failed, 169 ignored in both. `Mode: ordinary`; `PW_TESTDATA: not set`. Left: the 5 s waits for events in the watcher's tests also depend on time; none has been seen to fail, so this stays here |
