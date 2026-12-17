# T591. The index test that hides its folder moves it back reliably — Done

- **Why:** `a_skipped_links_batch_prevents_the_later_profile_signature` (`catalog_index.rs`, T564)
  failed twice in CI on `main` on 2026-12-17 (run 49994227389 and its rerun), each time at line
  5534, where it renames the root's folder back:
  `Os { code: 87, kind: InvalidInput, message: "The parameter is incorrect." }`. The same commit
  passed on `feature/gui-workspace`, and the reviewer could not reproduce it locally (20 runs of
  the test alone, 10 runs of the whole `catalog_index::` module). Nothing in the index holds the
  folder open at that moment; the likely cause is the CI machine itself (for example its virus
  scan reading the 402 files the test has just written), or the folder's path, which ends in a
  `\` (`Fixture::path(&root, "")`). The test checks the index, not the rename, so the rename must
  not make it fail.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs` (its `tests` module
  only).
- **Model:** Sonnet — one file, test code only, the helper and the lines to change are named, no
  design choice left.
- **What:**
  1. In the `tests` module of `catalog_index.rs`, next to `until`, add a helper
     `fn rename_retrying(from: &Path, to: &Path)`. It calls `fs::rename(from, to)`; on an error it
     sleeps `WAIT` and tries again, until the rename succeeds or `LIMIT` has passed since the first
     try. When `LIMIT` has passed, it panics with a message that names both paths, the number of
     tries and the last error (`{error:?}`), so a later failure in CI shows what happened.
  2. In `a_skipped_links_batch_prevents_the_later_profile_signature`, build the folder's path
     without a trailing separator: `let directory = folder_on_letter(root.letter, &root.path);`
     instead of `Fixture::path(&root, "")`.
  3. In the same test, replace both `fs::rename(…).unwrap()` calls (moving the folder away and
     moving it back) with `rename_retrying(&directory, &moved)` and
     `rename_retrying(&moved, &directory)`. Everything else in the test, its assertions included,
     stays as it is.
- **Tests to add:** none; this task changes one test's setup, not behaviour.
- **Not in this task:** the other tests' `fs::rename(…).unwrap()` calls (none has failed);
  `docs/tasks/known-limits.md` (the reviewer updates its entry at Done); `docs/test-inventory.md`
  (the number of tests does not change).
- **Rules:** `docs/tasks/README.md` "How to work on a task". The test's assertions are not changed,
  loosened or removed (rule 5).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only
  `crates/rawstride/src/catalog_index.rs` and this file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Open | Added after the test failed twice in CI on `main`; not reproduced locally (30 runs) |
| 2026-12-17 | Open | Cold read: doable with the named file; no new imports (`Path`, `Instant`, `folder_on_letter` and `WAIT` are in scope through `use super::*`); `directory` and `moved` are not used after the renames. Nothing changed |
| 2026-12-17 | Ready for review | The test uses a path without a trailing separator and retries both renames. The ordinary check passed all steps. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 57a362f122184af006013507655209f6344405d4`<br>`Tested state: files cf17b782fbd59843358eda0c693f8ebffbce115c4f7c282a0eeb9e0249d68988`<br>`Tested state at end:`<br>`Tested state: HEAD 57a362f122184af006013507655209f6344405d4`<br>`Tested state: files cf17b782fbd59843358eda0c693f8ebffbce115c4f7c282a0eeb9e0249d68988`<br>`Tested state: unchanged during the run` |
| 2026-12-17 | Done | Review: the diff holds only the named files; `rename_retrying` next to `until` retries every `WAIT` until `LIMIT` and panics with both paths, the tries and the last error; the test builds its folder with `folder_on_letter` and uses the helper for both renames; its assertions are unchanged. The reviewer's `check.ps1`: all OK, 4,606 passed, 0 failed, 145 ignored, no clippy warnings. Whether it ends the CI failure shows only after a push; the entry in `known-limits.md` ("Tests that fail now and then") stays until then and says so. No change log line (tests only) |
