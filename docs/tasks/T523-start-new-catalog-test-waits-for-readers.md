# T523. The test of Start a New Catalog waits for the window's catalog readers — Open

- **Why:** `catalog_search_releases_the_reader_for_starting_a_new_catalog` (`main.rs`) fails now
  and then: `catalog.can_start_new()` is false. It failed once in T518's run, in the reviewer's run
  of T519 and in a repeated run of T521, and passed on the next run each time (`known-limits.md`,
  "For developers", the catalog; owner, 2026-12-11: make it a task). The probable cause is in the
  test, not shown yet. The test turns the catalog off through `CatalogShell::turn_off` only, which
  joins the shell's own readers and writer, not the `Loupe`'s. The catalog index's disk threads
  (the change check and, since T518, the thumbnail fill; `catalog_index.rs`, `Reader::open` near
  lines 964, 1989, 2196 and 2444) and the query worker's library requests (`catalog_query.rs`,
  `run_request`) open their own `Reader` and can still be running. A connection open when the
  writer closes keeps the WAL from being checkpointed, so the test's garbage in the main file can
  be hidden by pages in `-wal`, or the open fails with another error than `NotACatalog`. Either
  way `can_start_new()` is false. In the program, Start a New Catalog is offered only for a
  catalog that failed to open, so no index runs on it; the race is the test's.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the test and the
  `SearchWindow` or `Window` test helpers only).
- **Model:** Opus — threads that run at the same time, and the cause still to be shown.
- **What:**
  1. **Show the cause first.** Give the test's `assert!(catalog.can_start_new())` a message with
     `catalog.state()`. Run the test alone repeatedly (`cargo test --workspace` with the test's
     name and `--exact`, up to 100 runs, or until it has failed three times). For each failure,
     note the state. Note also whether, at `turn_off`, the index was running
     (`catalog_index.running()`) and a library request was unanswered. Put the counts and the
     states in the log row. If the failures point to a holder that is neither the index nor the
     query worker, or to the shell's own code, stop and report before changing anything else.
  2. **The fix, in the test.** Before `catalog.turn_off()`, the test waits until every catalog
     reader the window started has ended: the index run (as `Window::finish` does: the index not
     running and no pending catalog writes) and the query worker's answer to the library request
     last sent (`library_catalog_number`). The second wait is made in the test helpers, without a
     change to non-test code. If it cannot be done without such a change, stop and ask. The
     test's assertions stay as they are; the message of point 1 stays.
  3. Run the test again as in point 1 (100 runs) and put the result in the log row.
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
