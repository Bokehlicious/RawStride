# T616. ADR 0030 K9: the delete measured on 10,000 images — Done

- **Why:** ADR 0030 K-Q161, K-Q169, K-Q170: T612 and T615 make a delete of many images in many
  folders scale; this task measures it, so the owner can set its limits and T613 can run it on
  20,000 once T608 has removed the cap. Split from T615 (owner, 2026-12-19). Chain: … → T612 →
  T615 → T616 (this task) → T608 → … → T613.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/recycle.rs` (the stand-in), `crates/rawstride/src/deletes.rs` (a
  count of the answers), `crates/rawstride/src/main.rs` (the tests), `tools/check.ps1` (the
  skipped list), `docs/test-inventory.md`.
- **Model:** Opus — a stand-in that removes files, and a measurement.
- **What:** (the design is the agent's; these are the requirements)
  1. **The stand-in** (K-Q169, the one exception in ADR 0018 §2.6). A function hidden from the
     docs, Windows only, in `recycle.rs`, that the measurement calls and nothing in the program
     does. While the guard it returns is alive, the delete runs the same checks as today and then
     removes the files directly instead of the Windows call, reporting a failure part of the way
     (`left`, `deleted`) as the Windows call does. A group with any file outside the temporary
     folder is refused, also when the temporary folder's path is spelt otherwise (a short name, a
     junction, another case). The module doc's "never permanently" names the exception.
  2. **The measurement**, `#[cfg(windows)]` `#[ignore]` tests in `main.rs` on one function that
     takes the images found per folder, the folders and whether the stand-in is used (T613 runs
     it on 20,000):
     - `timing_of_a_delete_of_10000_images_in_1000_folders` (the stand-in), and
       `timing_of_a_delete_of_100_images_in_the_recycle_bin` (10 folders, the real Recycle Bin,
       run by hand, ADR 0018 B-Q15; K-Q170);
     - **the data:** a made-up tree on the temporary drive under the catalog's stored root, as the
       catalog tests make it (`SearchWindow::fixture`); 50 RAW stubs per folder, each with a JPEG
       and an XMP; catalog rows for the RAWs only; the images to delete found by a search the other
       rows do not match; the hit count asserted;
     - **the run:** all marked, Delete, the confirmation's Delete clicked; each poll does what the
       app's frame does around a delete, the catalog's update included, paced as the app repaints
       (`MOVE_POLL_INTERVAL`); no thumbnail read may hold a file when the delete starts; every
       found image asserted deleted and none failed, so a broken run is not taken as a fast one;
     - **five runs**, the data made again for each, its making not timed, removed at the end;
     - **printed** (`docs/TESTING.md` §4.6): command to confirmation, Delete to done, and until the
       catalog's writes are done, each as five values with the median, least and most; the polls
       of each step; the work time inside the polls without the pacing; the working set's peak
       during each step; CPU, memory, disk and Windows' version go in the log row;
     - **the waits** (§4.8): each in the test's own loop with a stop limit well over the expected
       time (the pacing alone takes about a minute; `until` stops at 10 s), printing the step and
       the answers counted when it runs out; after the command, the step is asserted to be the
       confirmation, with the status line printed when it is not.
     - Printed, not asserted; both names in `$skippedIgnoredTests`; run with
       `cargo test --workspace --release -- --ignored --nocapture --test-threads=1
       timing_of_a_delete`. The limits are the owner's after the measurement.
- **Tests to add:** `recycle.rs` (Windows): with the guard, a group in the temporary folder is
  removed and one outside it refused; without the guard, the Windows call is used again (checked
  without deleting a user's file); the two timing tests.
- **Not in this task:** making the delete faster (T612, T615); several images per request
  (K-Q159); 20,000 images (T613).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies. No change a user can see.
- **Done when:** `.\tools\check.ps1` is all OK, both measurements are in the log, and
  `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T615 (owner, 2026-12-19, `reviewing.md` §12 "Cold reads that end"): the stand-in (K-Q169) and the measurements (K-Q161, K-Q170), with what T615's two cold reads found about them (the guard, the temporary folder's spellings, the fixture, the catalog's update in the polls, thumbnails settled first, the waits' limit). Waits for T615, then one cold read |
| 2026-12-19 | Ready for review | Ordinary `tools/check.ps1` passed all seven checks with 4,785 tests passed, 148 ignored and 0 failed. Both manual release timing tests passed with all five runs per test.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 4d70d9fe34bf7e147ae21618f27605a0d36f450e`<br>`Tested state: files d8c5ab1b196bae8c260a848075023c2e7ae38bc9ec0db9d6ec0326bbc5bfa791`<br>`Tested state at end:`<br>`Tested state: HEAD 4d70d9fe34bf7e147ae21618f27605a0d36f450e`<br>`Tested state: files d8c5ab1b196bae8c260a848075023c2e7ae38bc9ec0db9d6ec0326bbc5bfa791`<br>`Tested state: unchanged during the run`<br>**Machine and method.** Intel Core i7-9700K (8 cores, 8 threads), 31.94 GiB RAM reported by Windows, Kingston SNV3S1000G 1 TB NVMe SSD for the temporary drive, Windows 11 Home 10.0.26300 (build 26300), rustc 1.100.1, Cargo `release` profile.<br>`cargo test --workspace --release -- --ignored --nocapture --test-threads=1 timing_of_a_delete`. Five fresh synthetic trees per variant, each with 50 RAWs, JPEG partners and XMP sidecars per folder. Fixture creation, search and cleanup were outside the timed steps. Window-thread polls used the 50 ms repaint interval. Poll work excludes pacing and the process working set was sampled at 5 ms intervals.<br>**10,000 images in 1,000 folders, using the temporary-fixture stand-in.**<br>Command to confirmation, elapsed s: [16.475, 16.731, 16.633, 16.978, 16.729] (median 16.729, least 16.475, most 16.978)<br>Command to confirmation, polls: [326.000, 331.000, 329.000, 336.000, 331.000] (median 331.000, least 326.000, most 336.000)<br>Command to confirmation, poll work s: [0.118, 0.117, 0.114, 0.117, 0.116] (median 0.117, least 0.114, most 0.118)<br>Command to confirmation, peak working set MiB: [84.973, 88.590, 88.340, 90.219, 89.059] (median 88.590, least 84.973, most 90.219)<br>Delete to done, elapsed s: [67.513, 67.957, 67.584, 67.769, 67.784] (median 67.769, least 67.513, most 67.957)<br>Delete to done, polls: [1251.000, 1261.000, 1256.000, 1258.000, 1258.000] (median 1258.000, least 1251.000, most 1261.000)<br>Delete to done, poll work s: [4.610, 4.574, 4.452, 4.586, 4.552] (median 4.574, least 4.452, most 4.610)<br>Delete to done, peak working set MiB: [101.609, 102.641, 103.602, 104.480, 105.113] (median 103.602, least 101.609, most 105.113)<br>Delete to catalog writes done, elapsed s: [67.564, 68.008, 67.635, 67.820, 67.836] (median 67.820, least 67.564, most 68.008)<br>Delete to catalog writes done, polls: [1253.000, 1263.000, 1258.000, 1260.000, 1260.000] (median 1260.000, least 1253.000, most 1263.000)<br>Delete to catalog writes done, poll work s: [4.611, 4.574, 4.452, 4.587, 4.553] (median 4.574, least 4.452, most 4.611)<br>Delete to catalog writes done, peak working set MiB: [101.609, 102.641, 103.602, 104.480, 105.113] (median 103.602, least 101.609, most 105.113)<br>**100 images in 10 folders, using the Windows Recycle Bin.**<br>Command to confirmation, elapsed s: [0.202, 0.202, 0.202, 0.202, 0.203] (median 0.202, least 0.202, most 0.203)<br>Command to confirmation, polls: [5.000, 5.000, 5.000, 5.000, 5.000] (median 5.000, least 5.000, most 5.000)<br>Command to confirmation, poll work s: [0.001, 0.001, 0.001, 0.001, 0.001] (median 0.001, least 0.001, most 0.001)<br>Command to confirmation, peak working set MiB: [25.922, 40.469, 42.145, 40.809, 40.938] (median 40.809, least 25.922, most 42.145)<br>Delete to done, elapsed s: [3.753, 3.650, 3.600, 3.652, 3.649] (median 3.650, least 3.600, most 3.753)<br>Delete to done, polls: [75.000, 73.000, 72.000, 73.000, 73.000] (median 73.000, least 72.000, most 75.000)<br>Delete to done, poll work s: [0.029, 0.028, 0.029, 0.029, 0.029] (median 0.029, least 0.028, most 0.029)<br>Delete to done, peak working set MiB: [41.762, 41.668, 42.207, 41.938, 41.898] (median 41.898, least 41.668, most 42.207)<br>Delete to catalog writes done, elapsed s: [3.804, 3.700, 3.650, 3.702, 3.700] (median 3.700, least 3.650, most 3.804)<br>Delete to catalog writes done, polls: [77.000, 75.000, 74.000, 75.000, 75.000] (median 75.000, least 74.000, most 77.000)<br>Delete to catalog writes done, poll work s: [0.029, 0.028, 0.029, 0.029, 0.029] (median 0.029, least 0.028, most 0.029)<br>Delete to catalog writes done, peak working set MiB: [41.828, 41.668, 42.207, 41.938, 41.898] (median 41.898, least 41.668, most 42.207) |
| 2026-12-19 | Ready for review | Cold read after the run (the agent ran the task while it waited for its cold read; the owner chose a cold read afterwards over accepting it without one): read against HEAD, not the run. Its points and the run: the without-guard test may put nothing in the Recycle Bin (the run uses a path that does not exist); the guard is process-wide (all stand-in checks in one test; the other tests that delete use a fake or are refused before the call); the fixture needs a journal without ExifTool (`Window::with_journal(name, true)`); each poll must call `catalog_after_write` (it does); a temporary folder at a drive's root (the guard is tied to the test's own folder, the temporary folder itself refused, compared on the resolved path); both measurements in one process (the Recycle Bin run's files lie outside the stand-in's folder and are refused, so it fails loudly); thumbnail reads (only drawing the grid, the filmstrip or an export starts one, and the measurement draws none). All met by the run; left: the five Recycle Bin runs put 1,500 small stub files in the owner's Recycle Bin |
| 2026-12-19 | Done | Review: the stand-in checks the whole group against the folder `inspect` resolved before removing a file, reports `left` and `deleted` as the Windows call does, and only the ignored measurement calls it; `delete_group`'s empty-group check moved into `recycle`, which returns early. Reviewer's `.\tools\check.ps1`: all seven OK, 4,785 passed, 0 failed, 148 ignored, no clippy warnings, same tested state as the agent's run (files `d8c5ab1…`). The measurement shows the queue of 8 requests per 50 ms (K-Q159) bounds the stand-in's 10,000 at about 63 s, while the real Recycle Bin's about 36 ms per image bounds a real delete; the owner accepted the times with no limit (ADR 0030 K-Q172, 2026-12-19), recorded in `known-limits-accepted.md`. Left in this log (theoretical): the measurement drops `metadata.poll`'s failures (the files-gone and status-line asserts cover the delete); the log has no tested-state lines for the timing run; a short (8.3) name is not tested on its own (`canonicalize` resolves it); a future non-ignored test that deletes real files in parallel with the stand-in's test would be refused, never removed. No change log line: tests and a hidden measuring aid only |
