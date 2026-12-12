# T535. The test that rates a deleted RAW waits until the file can be removed — Done

- **Why:** `rating_a_deleted_raw_from_a_folder_leaves_its_sidecar_bytes_unchanged` (`main.rs`, in
  `tests::reload_folder::catalog_window::connected::search`) fails now and then: 1 of 100 runs
  under load in T530, and one of three `check.ps1` runs of T527's review (2026-12-12), there at
  `std::fs::remove_file(&raw).unwrap()` with `Os { code: 32 }` (the file is used by another
  process). The test removes the file right after `loupe.open(&raw, false)`, which starts reads
  of it on other threads and in ExifTool. A file opened by Rust's standard library can be removed
  while it is open, so the holder is something that does not allow it (ExifTool, the RAW decoder's
  own file access or an antivirus program); which one has not been shown, and the test does not
  depend on it. Made a task by the owner (2026-12-12, the backlog sort after K6d chain 1).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (this one test; the wait
  stands in the test itself, no new helper).
- **Model:** Sonnet — one test in one file, the change is named.
- **What:**
  1. **The fix, in the test.** Replace `std::fs::remove_file(&raw).unwrap()` by a wait with the
     module's `until`: the removal is tried again while it fails with `raw_os_error() ==
     Some(32)`; success ends the wait; any other error panics with the path and the error. No
     frame is drawn and nothing is polled in the wait, so what the test does next is unchanged:
     the rating is given to a file that is gone. The limit is `until`'s own (10 s),
     whose message names no file: the first code 32 is therefore printed with `eprintln!`, with
     the path and the error, so a run that times out says why.
  2. **Show that it helps,** with a temporary hold that is taken out again: before the removal, a
     thread opens `raw` with `std::os::windows::fs::OpenOptionsExt::share_mode` without
     `FILE_SHARE_DELETE` (read and write sharing only, `0x1 | 0x2`), tells the test through a
     channel that it holds the file, and lets go after 300 ms. With the hold the old line fails
     with code 32 and the new one passes. Put both results in the log row.
  3. Run the test alone 10 times and the whole `search` module 10 times, one `cargo test` at a
     time: `cargo test --workspace -- --exact tests::reload_folder::catalog_window::connected::search::rating_a_deleted_raw_from_a_folder_leaves_its_sidecar_bytes_unchanged --nocapture`,
     and `cargo test --workspace -- tests::reload_folder::catalog_window::connected::search:: --nocapture`.
     The loop is a script written with the Write tool to the scratchpad (`CLAUDE.md` §3). Note the
     counts, any run that printed "Skipped", and the **full message** of any test of the module
     that fails (`known-limits.md`, "Tests that fail now and then", asks for it); such a test is
     reported, not changed.
- **Tests to add:** none.
- **Not in this task:** non-test code; the module's other tests; finding out which program holds
  the file.
- **Rules:** `AGENTS.md`; `README.md` rule 5. This task is the owner's approval to change this one
  test's removal of the file; its assertions stay as they are.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only `main.rs` and this
  task file. No test is added, so `docs/test-inventory.md` is unchanged.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added from `known-limits.md`, "Tests that fail now and then" (owner, 2026-12-12). Waits for its cold read |
| 2026-12-12 | Open | Cold read (fresh agent): doable as written; nothing found that holds the file until the window polls, and the wait does not change what the test shows. Made clear: no new helper; the first code 32 is printed, since `until`'s message names no file. Sonnet fits. Set Open |
| 2026-12-12 | Ready for review | Replaced the test's one removal with the module `until` wait: code 32 prints the path and error once, then retries; other errors panic with the path and error. Temporary hold: with `share_mode(0x1 \| 0x2)` for 300 ms, the old line failed with os error 32 and the new wait passed. Exact test: 10/10 passed, 0 Skipped. Search module: 10/10 passed, 0 Skipped, 0 failed-module tests. `.\tools\check.ps1`: all OK in ordinary mode; PW_TESTDATA set; HEAD 661209da6258ac6630ce27ef4e8f4efdb4c500cf, files aa446e0293849c1b87a5062bea87b7593cf1810cf6be5c07b0e42a45a6e994b8; tested state unchanged during the run. |
| 2026-12-12 | Done | Review (reviewer): only this test's removal changed, as point 1 says: the module's `until`, code 32 tried again and printed once, any other error panics with the path; no frame is drawn in the wait and the assertions are as before. The temporary hold is taken out. The hold's results and the 10 + 10 runs are the agent's, not run again. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4119 passed, 0 failed, 140 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD 661209d, files aa446e02…, the same as the agent's run). The `\|` in the row above was escaped so the table shows it whole. No leftovers; the pointer to this task in `known-limits.md` is removed. No user-visible change, so no `CHANGELOG.md` line; no test added, so `docs/test-inventory.md` unchanged |
