# T627. Measure why Apply to All Marked is slower in a catalog tab — Open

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
