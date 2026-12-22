# T665. The tests remove their folders from the temporary folder — Done

- **Why:** every run of the tests leaves folders in `%TEMP%`: about 28,700 from the middle of
  November to 2026-12-22, 3.8 GB (seen at T645; owner, 2026-12-22). T663's review measured one
  ordinary `check.ps1`: 55 folders with `rawstride-` in the name, 537 files, 13.7 MB.
- **What must never happen:** a test removes anything but the folder or file it made itself; the
  program's own code changes to suit the tests.
- **Crates:** `rawstride`, `rawstride-metadata`, `rawstride-thumbcache`, `rawstride-tiff`,
  `rawstride-viewcore`; test code only. **Files:** in `crates/rawstride/src/` `main.rs`,
  `catalog_index.rs`, `import_worker.rs`, `metadata.rs`; `crates/rawstride-metadata/src/worker.rs`;
  `crates/rawstride-thumbcache/src/extract.rs`; `crates/rawstride-tiff/src/tests.rs`;
  `crates/rawstride-viewcore/src/native.rs`; `docs/test-inventory.md` if a test is added.
- **What was left in that run, and why** (the reviewer's measurement and reading; confirm it first):
  1. **The removal fails once and nobody tries again:** 19 folders `rawstride-index-…` (`Fixture` in
     `catalog_index.rs`) and 31 `rawstride-t242-…` (`folder` and `remove_folder` in `main.rs`, most of
     them the catalog's windows). Those looked into hold the catalog's database with its `-wal` and
     `-shm` files, so something still had it open when the folder was removed: the program does not
     wait for its index and query threads when they are dropped, on purpose. Which folders are left
     varies from run to run. In `Sheet` and `MapWindow` (`main.rs`) the test itself still holds the
     folder: their `Drop` removes it before their own `loupe` is dropped.
  2. **Never removed:** one folder per test process, shared by its tests:
     `rawstride-thumbcache-tiff-…` (`extract.rs`), `rawstride-tiff-…` (`tests.rs`),
     `rawstride-viewcore-native-…` (`native.rs`), and the journals of
     `test_journal` (`import_worker.rs`) and `test_setup` (`metadata.rs`). Also the folder
     `exports-on-thumbnails` of one test in `main.rs`.
  3. **Now and then:** the program file `rawstride-metadata-late-exiftool-….exe`, about 5 MB, of
     `retries_a_failed_start_with_the_next_request` (`worker.rs`), which can still be running when it
     is removed. Not left in that run.
- **What:**
  1. A removal that fails because something still has a file open is tried again until it succeeds or
     a time limit runs out, clearly above the 2 s that ExifTool gets to end (`SHUTDOWN_TIMEOUT`).
     Everything in the test that holds the folder is dropped before the first try. At the limit the
     test writes which folder is left to `std::io::stderr()` itself, since `eprintln!` from a
     passing test is not shown; it does not fail or panic for that, since the removal also runs
     while a failed test unwinds.
  2. Each test of cause 2 has a folder of its own, removed when the test ends, also when it fails. A
     folder shared by tests that run at once cannot be removed by one of them.
     Each removes exactly the path it made. `remove_folder` in `main.rs` removes the **parent** of
     what it is given, so a folder directly in `%TEMP%` would take all of `%TEMP%` with it: it is
     used only for what `folder` made, and refuses a parent not named `rawstride-t242-…`.
  3. Every test still tests what it did. The tests' own checks are not changed.
  4. If the measurement below shows a folder from a file not named here, stop and report it.
- **Not in this task:** the folders already in `%TEMP%` (the owner or the reviewer removes them);
  the ignored tests' folders; the examples and tools; making the program wait for its threads; one
  shared helper crate for temporary folders.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.8 (the time limit only stops a removal that
  would otherwise never end); no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above and this
  task's file, and two ordinary runs in a row leave no new `rawstride-*` in `%TEMP%`: list the names
  before and after each. The report gives both counts and the tests' time before and after.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (the owner's decision 2026-12-22, from `backlog.md`; measured in T663's review). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent; the reviewer checked its main findings in the code). Written in: two fixtures that hold their own folder when they remove it; one more folder never removed; what is dropped before the first try, the least time limit, and a message that is seen; `test_setup` in `metadata.rs`; `remove_folder` takes the parent and must never be given a folder directly in `%TEMP%`. Nothing needed the owner |
| 2026-12-22 | Ready for review | All of **What** 1–4 done; no test added. Before: one ordinary run left 58 new `rawstride-*` (1385 → 1443), all of causes 1 and 2. After: two ordinary runs in a row left 0 new each (1392 → 1374, 1374 → 1374). The 18 fewer in the first are `rawstride-index-11732-…` of an older process with the same id, which `Fixture::new` already cleared before this task. Tests' time, summed from the `test result:` lines: 117.2 s before, 116.1 s and 115.9 s after; 5182 passed, 0 failed, 169 ignored in all three. Last run: `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD f21372cf14274fa6e4ce4dc7d631463d9e1a47a4`; `Tested state: files c73a610076187117908bdede279a77353c53202f1c5b273f6122c920acef8445`; unchanged during the run |
| 2026-12-22 | Done | Review: approved. The reviewer's `check.ps1` all OK (5182 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings, no new `rawstride-*` in `%TEMP%` (1374 before and after); tests' time 125.4 s with other commands running at the same time. Test code only; no file outside the list. Independent code review (more than one crate; a fresh agent, the owner's yes): nothing to fix, two notes that stay here. In theory `dropping_worker_does_not_wait_for_a_copy` can leave an empty folder, if the import's thread makes its destination just after the removal; the test is there to show that nothing waits for that thread. Tests that call `remove_folder` as their last line still leave their folder when they fail; point 2 asks for that only for the folders of cause 2. The T649 test in `known-limits.md` that removes its folder in one try is not changed (point 3) |
