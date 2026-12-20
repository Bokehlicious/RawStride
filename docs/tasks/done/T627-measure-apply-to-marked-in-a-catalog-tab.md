# T627. Measure why Apply to All Marked is slower in a catalog tab — Done

- **Why:** the owner, 2026-12-20: in a folder of 62 images with 35 marked, adding a keyword to
  all marked (the metadata window's Apply to All Marked) takes noticeably longer in a catalog tab
  of that folder than in the folder tab. The write itself is the same in both. Only a catalog tab
  does three more things while the writes answer. (a) The active catalog tab's follow query runs
  again at most every 2 s while the catalog takes in the written images, and its answer is merged
  into the tab. (b) Each write's answer is looked up in the files of every catalog tab, in both
  sets. (c) The catalog index's reads of the written files give way to the user's drive for 5 s
  after a frame with input, but only when the active tab has a folder; a catalog tab has none. The
  cause is not known. **This task measures and reports only.** The fix is a new task after the
  owner has seen the measurement (`reviewing.md` §6 point 4).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the timing test and
  test-only timing, `#[cfg(test)]`), `tools/check.ps1` (the skipped list),
  `docs/test-inventory.md`.
- **Model:** Opus: real safe writes, the catalog index and the follow query running together.
- **What:** (the design is the agent's)
  1. **As in the program.** An ignored timing test in `main.rs`, beside the catalog tests that
     write through ExifTool (`SearchWindow::with_writes`). Unlike that fixture, it:
     - uses the program's real catalog reads (`WorkerReads`), not the tests' `FakeReads`;
     - keeps the follow interval at the program's 2 s;
     - lets the real index take in the folder before timing starts (Update Catalog, then wait
       until the index has finished), instead of writing the records itself.
     Each loop of the test runs the steps of the app's frame (`App::ui`) that bear on this, in
     `ui`'s order: the catalog poll, the disk-use note and the index's give-way (with "working"
     taken from the frame's own input, as `ui` takes it), the catalog queries, the follow and the
     details, and the drawing. The Write click is that input; no other input follows during the
     batch. Steps of `ui` left out are named in the report.
  2. **The runs.** One folder of **62** images in the test's temporary folder; **35** marked;
     one keyword added through the metadata window (Apply to 35 Marked, then Write), as the user
     does. Timed from the Write click until the batch has answered for every image. Three views
     of the same folder:
     - the folder tab, with no catalog tab open in either set;
     - the folder tab, with the folder's catalog tab kept in the other set (Catalog's set);
     - the catalog tab of that folder (Catalog, the folder's own kind).
     Each view is run **five times** on fresh copies, and the test prints the median and the
     slowest.
  3. **Where the time goes.** For each run the test also prints, at least:
     - the time the worker's writes took;
     - how many follow queries were sent and answered during the batch, and the time spent merging
       their answers;
     - the time spent looking up the written answers in the catalog tabs;
     - how many written files the catalog index read during the batch, and whether it gave way;
     - when the catalog had taken in all written images, counted from the Write click.
     Parts may be timed with test-only code (`#[cfg(test)]`), none in the program as built.
  4. **File kinds.** The images are copies of the fixture's JPEG. When `PW_TESTDATA` is set, the
     test also runs the three views with 62 copies of `P7310404.ORF` (as the other tests use it),
     starting without sidecars, and prints those results separately. It only copies from
     `PW_TESTDATA`, never writes there; without it, it prints that the RAW runs were skipped.
  5. Its name goes into `$skippedIgnoredTests` in `tools/check.ps1` (`docs/TESTING.md` §5). Run
     it in a release build and write the results in the log row: one line per view and file kind,
     with the median and the slowest, and the parts. Also give the machine and the build
     (`docs/TESTING.md` §4.6). The test asserts no time limit.
- **Tests to add:** only the timing test of point 1. What it waits for follows
  `docs/TESTING.md` §4.8, never a sleep:
  - the batch's own answer (the metadata window's batch status);
  - the index finished and no catalog write pending;
  - no follow due, sent, running or held.
- **Not in this task:** any change to how writes, the catalog index, the follow query or a
  catalog tab behave. The test's temporary folder is on the system drive, not the owner's drive
  E:. If the measurement shows no difference there, say so. Do not try to imitate a slower drive.
- **What must never happen to the user's files:** the test writes only to its own temporary
  copies and its own temporary catalog, never to `PW_TESTDATA`.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §5.
- **Done when:** `.\tools\check.ps1` is all OK, the timing test has run (with and without
  `PW_TESTDATA` if it is set) and its results are in the log, and `git diff --stat` shows only the
  files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added. Cold read: the fixture's fake catalog reads, its frames without the catalog's steps, and its hand-made records would have hidden the causes; point 1 now asks for the program's reads, frame steps and 2 s follow interval and for real indexing. Added the folder tab with the catalog tab kept in the other set (the lookups of (b) reach both sets). Named the RAW file and the sidecar start. Dropped "the time the app's frames took" (the test's loop, not the program's repaints, would decide it). |
| 2026-12-20 | Ready for review | Measured with `timing_of_apply_to_marked_in_folder_and_catalog_tabs` (`main.rs`, ignored, in `$skippedIgnoredTests`), run by hand with `cargo test --workspace --release -- --ignored --nocapture <name>`, once without `PW_TESTDATA` (JPEG only, "RAW runs were skipped" printed) and once with it (JPEG again, then ORF). **Machine and build:** Intel Core i7-9700K (8 cores, 8 threads), 32 GB, Windows 11 Home build 26300, rustc 1.100.1, `--release`; the temporary folder on the system drive C: (an SSD), not E:. **Method:** each run a new temporary folder, catalog and program state; 62 copies of the fixture JPEG (`empty.jpg`) or of `P7310404.ORF` (no sidecars); Update Catalog with the program's `WorkerReads` (each read logged) until the index is idle; the view opened (the folder tab; Show in Catalog for the catalog tab; for the kept view Show in Catalog, then Folders again); idle again; 35 of 62 marked; M, the keyword `Orchard` typed in Keywords, Apply to 35 Marked, Write. Timed from the Write click to the metadata window's batch status. A frame runs when a repaint is asked for (`set_request_repaint_callback`), at most one each 16 ms and at least one each 1 s. Five runs per view, the three views taking turns. Test-only timing (`#[cfg(test)]`, `part_timing`): follows sent and answered, `merge_follow_answer`, `note_catalog_write`, the write answers taken by `draw`. Steps of `ui` left out: the key for a change, the import, template, update-check, locate and volume-move polls, hidden exports, the ExifTool check, the library-mode and map follows, window options and position, the status bar, the import/settings/about/update/template/position/open/capture-summary windows, the inspector, the thumbnail gate, the preview window, the map frame's end. "No follow due" is checked for the active tab only: a hidden catalog tab's follow stays due until its set is shown (K-Q125). **Batch, median / slowest (ms):** JPEG (run without `PW_TESTDATA`): folder tab 964 / 986; folder tab, catalog tab kept 982 / 1066; catalog tab 984 / 1006. JPEG (run with it): 981 / 983; 985 / 1073; 973 / 1008. ORF: 1012 / 1067; 993 / 1089; 1019 / 1083. **Parts (all runs):** the write answers came from 513–618 ms to the batch's end in every view (the worker's writes are the batch). Follows during the batch: 0 sent, 0 answered in every view; after it, in the catalog tab 1/1 (JPEG) or 2/2 (ORF), the kept view 0. Merging the follow answers: under 1 ms per run. Looking up the 35 answers in the catalog tabs: about 1 ms per run in the catalog tab, under 1 ms in the others. Catalog index: in both folder-tab views it gave way in every batch frame (13–14 of 13–14), read nothing during the batch and began at 5.03–5.06 s; in the catalog tab it never gave way (0 frames), began at 525–595 ms and read during the batch 20–26 of the 35 files (JPEG) or 3–22 (ORF), all 35 afterwards. The catalog had all written images at about 6.0 s (JPEG) / 6.5 s (ORF) in the folder-tab views, and 1.4–1.6 s / 2.0–2.1 s in the catalog tab; the follow done (settled) at 1.7 s / 3.6–3.7 s in the catalog tab. **Result: on C: there is no difference.** The catalog tab's batch lies within the folder tab's spread (medians within 20–25 ms, run to run up to about 120 ms). Of the three things, (a) sends no follow during the batch, (b) costs about 1 ms, and (c) is the only one seen: the index reads the written files while the batch still writes, through a second ExifTool, because the catalog tab has no folder to give way for. On this drive that did not slow the writes; whether it does on E: was not measured. **check.ps1** (ordinary): `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD c5e5ca56ab54ecc8998e015b2e4895efb0000ccc`, `Tested state: files 1858dc79d231fa865c001f509cbf325b56ce454e428f9e602984e2c3069ebf9c`, unchanged during the run; all steps OK. |
| 2026-12-20 | Done | Review: the diff is the three named files plus this file; the test-only timing is `#[cfg(test)]` throughout; the test's frame follows `App::ui`'s order (compared with `main.rs`'s `ui`), with the steps left out named. The menu bar is drawn without `ui`'s `add_enabled_ui(!blocked)`, which does not bear on the timing. The task's "time the worker's writes took" is given as the first and last write answer seen by a frame, which is close enough for a measurement. The reviewer's `check.ps1`: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD c5e5ca56`, `files 1858dc79…`, unchanged during the run; fmt, personal data, hooks, audit, tests (4,884 passed, 0 failed, 155 ignored, as in `docs/test-inventory.md`), clippy (no warnings), doc all OK. The timing test run again by the reviewer (`--release`, `PW_TESTDATA` set, 240 s): batch medians JPEG 975 / 988 / 972 ms, ORF 1001 / 982 / 972 ms (folder tab / catalog tab kept / catalog tab); first index read about 5.04 s in the folder-tab views and 0.55 s in the catalog tab: the agent's result holds. **The owner on E:** (2026-12-20) the same steps on 35 marked images of a folder on E: took 20 s in the folder's catalog tab and 5 s in the folder tab, with "Updating catalog" shown as soon as the writes began, which is (c). Owner's decision in ADR 0030 (the note after K-Q43); the fix is T628. No other leftovers; no change log line (a measurement). |
