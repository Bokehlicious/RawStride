# T470. Catalog window tests: a counted run that cannot end during the test — Done

- **Why:** found at T468's review (2026-12-07). `catalog_task_buttons_pause_and_resume_the_index`
  (`main.rs`, module `tests::reload_folder::catalog_window`) failed in 20 of 20 runs on its own and
  in two of three runs of `.\tools\check.ps1` (`left: []`, `right: [PauseCatalog]`, at the
  assertion on the release frame). The test starts the index on `sample_root()`, which is
  `Z:\Photos` and does not exist, so the run's only item ends at once with `RootNotFound`. The
  progress (`CatalogIndex::progress`), `counting()` and `pause()` follow the run's active counted
  items, which the index's worker clears on its own thread without a poll. The Pause button is
  therefore gone between the frames when the worker wins, and the test passes only when the
  machine is loaded. Two more tests have the same race:
  - `catalog_commands_require_an_open_idle_catalog`, since T468: `command_enabled` now follows
    `counting()` instead of `running()`, so its check that the commands are greyed right after
    `start` holds only while the item is still active;
  - `a_paused_catalog_index_only_needs_polling_for_pending_writes`, at its
    `!catalog_needs_poll()` after `PauseCatalog`: `pause()` sets `paused` only while an item is
    active, and an ended item clears it.

  T468 cannot be set Done until `check.ps1` is reliably all OK.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs` (tests only, module `tests::reload_folder::catalog_window`);
  - `docs/test-inventory.md` (the `rawstride` row's requirements column: the number of T464 window
    tests that need Windows and a drive with a volume key grows from five to eight; the total does
    not change).
- **Model:** Opus — the tests are about a race between the window and the index's worker thread
  and the index's pause state (concurrency), and the cold read found a third test with the race.
- **What:**
  1. The three tests above move into the `connected` module (`#[cfg(windows)]`) and are skipped
     with its message when the test's drive has no volume key, as the other tests there are. Each
     holds a counted run with `block_update()`: a catalog folder that exists (`photos()`, then
     `open()` and `store()`), then `block_update()`, which sets `reads.blocked`, runs Update
     Catalog and waits until the first read has started. While the read is blocked the run's item
     cannot end, and pause and resume do not touch a read already under way. At its end each test
     clears `reads.blocked` and calls `finish()`.
  2. `catalog_task_buttons_pause_and_resume_the_index` keeps every assertion it has now: the
     press frame gives no action, the release frame gives `PauseCatalog`, then `ResumeCatalog`,
     and `progress().paused` follows each.
  3. `catalog_commands_require_an_open_idle_catalog` keeps every assertion it has now: both
     commands disabled before the catalog is open, enabled when it is open and idle, and disabled
     while the counted run is active. After `finish()` it also checks that both commands are
     enabled again.
  4. `a_paused_catalog_index_only_needs_polling_for_pending_writes` keeps every assertion it has
     now; `block_update()` replaces its `start` on `sample_root()`, and its own wait for the
     pending writes stays before the final `finish()`.
  5. `a_failed_catalog_stops_an_active_index_without_an_extra_error` stays as it is: its
     assertions follow `running()`, which only a stop or a poll clears, and the poll stops the
     index for the failed catalog before it reads the index's notices.
- **Tests to add:** none new; the three tests above are made deterministic.
- **Not in this task:** any change outside the tests (`catalog_index.rs`, `draw_tasks`,
  `command_enabled`, `catalog_needs_poll`).
- **Rules:** `docs/tasks/README.md` rules 1–13. No assertion is removed or made weaker; a test
  that cannot keep an assertion: stop and ask. Leave T468's uncommitted changes in the working
  tree as they are (this task is done on top of them; T468 is reviewed and committed after it).
- **Done when:** `.\tools\check.ps1` is all OK; each of the three tests passes 20 times in a row
  run on its own (`cargo test --workspace -- <the test's name> --nocapture`), with no "Skipped"
  line in the output, and the log row gives the counts; and `git diff --stat` shows only the
  files above besides T468's.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Open | Added at T468's review: the Pause button's test failed 20 of 20 runs on its own, and the catalog commands' test has the same race since T468 |
| 2026-12-07 | Open | Cold read: `a_paused_catalog_index_only_needs_polling_for_pending_writes` has the same race (`pause()` holds only while an item is active) and is added; `a_failed_catalog_stops_an_active_index_without_an_extra_error` was checked and stays; `block_update()` named as the way to hold the run; the inventory change made definite (five to eight Windows window tests); the 20 runs must show no "Skipped"; Model changed from Sonnet to Opus (concurrency, and the cold read found a gap) |
| 2026-12-07 | Ready for review | Moved the three tests into the Windows connected fixture and held each counted update at its first read. All original assertions are preserved, and both catalog commands are checked again after the update finishes. All five check steps OK, 3745 passed, 135 ignored, 0 failed. `catalog_commands_require_an_open_idle_catalog` 20/20, `catalog_task_buttons_pause_and_resume_the_index` 20/20, `a_paused_catalog_index_only_needs_polling_for_pending_writes` 20/20 in separate workspace test runs, with no Skipped lines. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state: HEAD 2295c7e3dd27a7492731eb64384cf926a4415b05` · `Tested state: files 517749632b317f04af5429511f76616d09e63dc149b7e826d858c9e624923314` · `Tested state: unchanged during the run`. |
| 2026-12-07 | Done | Review: the three tests moved into `connected`, each holds its run with `block_update()`, releases it and calls `finish()`; every assertion kept, and the commands test also checks the commands enabled after the run. `a_failed_catalog_stops_an_active_index_without_an_extra_error` unchanged as point 5 says. The reviewer's `check.ps1` (same files state as the agent's): all OK, 3745 passed, 135 ignored, 0 failed, no clippy code warnings, no "Skipped:" line. Inventory header lists T470. Committed with T468, since both change the same tests module of `main.rs` |
