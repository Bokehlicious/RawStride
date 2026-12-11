# T523. The test of Start a New Catalog waits for the window's catalog readers — Done

- **Why:** `catalog_search_releases_the_reader_for_starting_a_new_catalog` (`main.rs`) fails now
  and then: `catalog.can_start_new()` is false. It failed once in T518's run, in the reviewer's run
  of T519 and in a repeated run of T521, and passed on the next run each time (`known-limits.md`,
  "For developers", the catalog; owner, 2026-12-11: make it a task). The probable cause is in the
  test, not shown yet:
  - the test turns the catalog off through `CatalogShell::turn_off` only, which joins the shell's
    own readers and writer, not the query worker's;
  - each written batch sends a library request (`poll_catalog` → `request_library_catalog`), and
    the query worker's one thread takes the waiting query before the library
    (`catalog_query.rs`, `Inbox::recv`); `SearchWindow::wait_for_reply` waits only for the query,
    so a library request's `Reader` (`run_request`) can still be open at `turn_off`;
  - a connection open when the writer closes keeps the WAL from being checkpointed, so the test's
    garbage in the main file can be hidden by page 1 in `-wal`: the next `turn_on` then opens the
    catalog (`Open`) or fails with another error than `NotACatalog` or `Damaged`, and
    `can_start_new()` is false.

  The fixture starts no index run (`Window::open` turns the catalog on with `turn_on`, so
  `start_catalog_index` is not called), so the index is not a holder here.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the test and the
  `SearchWindow` test helpers only).
- **Model:** Opus — threads that run at the same time, and the cause still to be shown.
- **What:**
  1. **Show the cause first.** Give the test's `assert!(catalog.can_start_new())` a message with
     `catalog.state()`. Run the test alone repeatedly, up to 100 runs or until it has failed three
     times:
     `cargo test --workspace -- --exact tests::reload_folder::catalog_window::connected::search::catalog_search_releases_the_reader_for_starting_a_new_catalog --nocapture`.
     Count a run only when the test did not print "Skipped" (it returns early without a volume
     key). For each failure, note the state. Put the counts and the states in the log row. If a
     failure's state is not `Open` or a catalog or SQLite error that a reader can explain, or the
     failures point to the shell's own code, stop and report before changing anything else.
  2. **The fix, in the test.** After `search.wait_for_reply()` and before `catalog.turn_off()`,
     the test makes sure no library request is still being read. It sets
     `loupe.library_catalog_rows = None`, calls `loupe.request_library_catalog()`, and waits
     (with `poll_catalog_queries`, as `wait_for_reply` does) until `library_catalog_rows` is
     `Some`. The worker has one thread and keeps only the newest library request, so when that
     answer is in, every earlier request is finished and its `Reader` dropped (`run_request` drops
     it before answering). Write it as a `SearchWindow` helper (for example
     `wait_for_library_answer`). No change to non-test code. The test's assertions stay as they
     are, and the message of point 1 stays.
  3. Run the test again as in point 1 (100 counted runs) and put the result in the log row.
- **Tests to add:** none; the changed test is point 2.
- **Not in this task:** `CatalogIndex::stop` does not wait for the disk threads ("A stopped disk
  thread can still be unwinding"), so the program's own turn-off in Settings ▸ Catalog can still
  meet one. The other tests that call `catalog.turn_off()` directly; they are changed only if
  point 1 shows the same failure in them.
- **Rules:** `AGENTS.md`; `README.md` rule 5. This task is the owner's approval to change this one
  test's setup; its assertions are not weakened.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Open | Added from T521's review (owner, 2026-12-11: the test that fails now and then becomes a task) |
| 2026-12-11 | Open | Cold read: the fixture starts no index run (`Window::open` uses `turn_on`), so the index is struck from the cause and from point 2; the holder is the query worker's library request, which can wait behind the search query; point 2 now names one way to wait (request the library again and wait for `library_catalog_rows`); the run command corrected (full test path after `--`, `--nocapture`, skipped runs not counted). Opus kept: the cause is still to be shown |
| 2026-12-11 | Ready for review | With the catalog state in the assertion message, 100 counted runs before the wait passed (0 failed, 0 skipped, no failure states). The intermittent failure was not reproduced. The test now waits for the newest library answer before turning off the catalog, and all 100 counted runs with the wait passed (0 failed, 0 skipped). `check.ps1` all OK. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 8f6da7e3ee9602d906bf1aef37313d9a20164097`, `Tested state: files 499f7a3b447987af509642c7f3a709289021bfa45e22b540206da6cb5fdc2994` (same at start and end), `Tested state: unchanged during the run`. |
| 2026-12-11 | Done | Review (reviewer): only the test and a `SearchWindow` helper changed; the assertions are as before, with `catalog.state()` in the message. The wait is sound: library answers carry a number and `poll_catalog_queries` keeps only the newest, the worker has one thread, and `run_request` drops its `Reader` before answering, so when the newest answer is in no earlier library read is open. The cause is not shown: the failure came within the whole `check.ps1` run and did not appear in 100 runs of the test alone, before or after the wait; the point 1 stop rule did not apply (no failure). Reviewer's `.\tools\check.ps1`: all seven steps OK, 4067 passed, 0 failed, 139 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD 8f6da7e). Leftover: the item stays in `known-limits.md` ("For developers", the catalog), rewritten: the wait added, the cause not shown, a task if it fails again. No user-visible change, so no `CHANGELOG.md` line; no test added, so `docs/test-inventory.md` unchanged |
