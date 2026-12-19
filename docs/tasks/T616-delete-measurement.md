# T616. ADR 0030 K9: the delete measured on 10,000 images — Blocked: waits for its cold read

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
