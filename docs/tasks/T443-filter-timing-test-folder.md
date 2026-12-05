# T443. The filter timing test falls back to `PW_TESTDATA` — Open

- **Why:** (owner, 2026-12-05) `the_filter_read_of_a_real_folder` is ignored and needs
  `PW_FILTER_TIMING_DIR`. The whole ignored run (`.\tools\check.ps1 -Ignored`) sets only what the
  user has set, usually `PW_TESTDATA`, so the test fails there for a reason unrelated to the task
  at hand (T379, T380, T441). The owner has decided that it then measures the `PW_TESTDATA` folder.
  This changes an existing test on the owner's decision; its checks stay as they are.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/tests/read.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, one test function named, no design choice left.
- **What:**
  1. `read.rs`, `the_filter_read_of_a_real_folder`: the folder is `PW_FILTER_TIMING_DIR` when that
     is set, otherwise `PW_TESTDATA`. With neither set the test still fails, with a message that
     names both variables. It never passes or returns early without measuring.
  2. The same test: its `#[ignore = "…"]` text and the message of the "no supported images"
     assertion name both variables, so neither says that `PW_FILTER_TIMING_DIR` is required.
  3. Everything else in the test is unchanged: which files it takes (files directly in the folder
     that `supports_rating` accepts), what it prints and asserts, and that it never writes in the
     folder.
- **Tests to add:** none; the change is to a test. `docs/test-inventory.md`: in the row of
  `crates/rawstride-metadata/tests/read.rs`, reword only the parenthesis after "the filter read of
  a real folder" to say which folder it measures. The row's other columns and counts stay as they
  are.
- **Not in this task:** other tests and their variables; `tools/check.ps1`; production code.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §5.
- **Done when:** `.\tools\check.ps1` is all OK, and `.\tools\check.ps1 -Ignored` with
  `PW_TESTDATA` set and `PW_FILTER_TIMING_DIR` **not** set is all OK and ran
  `the_filter_read_of_a_real_folder`; both runs' `Mode`, `PW_TESTDATA` and `Tested state` lines go
  in the log row. `git diff --stat` shows only the files above (and this file's status and log
  row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added. Cold read: no contradiction with the code, no other file; said which part of the inventory row changes and that its other columns stay |
