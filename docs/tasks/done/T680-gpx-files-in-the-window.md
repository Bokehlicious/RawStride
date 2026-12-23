# T680. L7: the GPX files in the Match GPX Track window — Done

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17), task 3a-2a of [`plans/l7-chain.md`](../plans/l7-chain.md):
  the user chooses GPX files in T679's window and sees what is in them, and why one cannot be used. The zone field,
  the other choices and the counts of the matching are the next task (3a-2b).
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx_text.rs`, `src/match_gpx.rs`,
  `src/match_gpx_files.rs`, `src/computer_zone.rs`, `src/main.rs`, `src/lib.rs`; `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Looks like:** the window as T679 made it, and the inputs of Adjust Capture Time… (`draw_capture_inputs` in
  `main.rs`): labels, field borders, `button_row`.
- **What:**
  1. **Given from outside, so that tests control it.** The program holds the reader of GPX files and the computer's
     zone, in both directions, as values that a test replaces; `open_match_gpx` uses them, and no longer names
     `computer_zone()` itself. `MatchGpx` gets a public start that takes the reader (`with_reader` is private).
     No drawing test may depend on the computer's own zone or on how long a file takes to read.
  2. **"GPX files"** is at the top of the window, above the images, with "Add…". It opens Windows' file dialog for one or several
     `.gpx` files, on the interface's thread and without a parent, as the program's others.
     - The drawing only reports the click. The dialog opens after the modal is drawn, and what it gives goes, as
       absolute paths, to a function of its own that the tests call. No test opens the dialog.
     - Cancelling it changes nothing. A click or Escape that was made while it was open, and reaches the program
       when it closes, does not close the window.
     - A file added twice counts once, without a message.
  3. **A row for each file,** in the order added: its name, a button that takes it away, and one of
     - "Reading…";
     - why it cannot be used, for each `GpxError`, in the texts module, readable to a user, without the path;
     - the number of its tracks, the times it covers, and its skipped points when there are any.
     - When two rows have the same file name, each also shows the name of its folder (L7-Q26); otherwise no folder.
  4. **The times are local,** never those of one country: the computer's zone as on that date.
     "2026-07-15 08:12–16:47 (UTC+02:00)" when date and offset are the same for the first and the last; otherwise
     both dates, times and offsets are written out (L7-Q25). When the zone cannot be had, or Windows cannot convert the time: in
     UTC, and it says "UTC". The text takes the offset at a moment as a function, so that 3a-2b can give the chosen zone.
     - `computer_zone.rs` gets the offset at a moment in UTC, in seconds since 1970 as `GpxTime`; Windows' functions
       there count from 1601. Both directions come from one snapshot of the computer's zone.
  5. **The state of the tracks,** in the place where the counts come: "No track is chosen" with no file, or when every
     file is refused; "Calculating…" while files are read or prepared (`result().calculating`). Otherwise nothing yet.
  6. **The focus stays** where the user has it when a row or a line comes or goes: each file's button has an id from
     its file, and "Add…" a fixed one, as T679's Cancel. The focus at opening is still on Cancel.
  7. The answers of the files are drawn without a mouse move. Closing forgets the files (L-Q16) and waits for none.
- **T679's tests:** its helpers `texts` and `answer` may be changed, and its lists of lines get the new ones; no line
  they check is taken away.
- **Tests to add,** through the drawing (`reviewing.md` §6): a row in each state and each error; several files at once,
  the same twice, one taken away while it is read and after; the same name in two folders, and one of them taken away;
  the times in summer and winter, across midnight, across a clock change, and in UTC; no track, calculating, and then
  neither, without a mouse move; every file refused; one refused beside a good one; cancelling the dialog; a click
  and Escape kept from the dialog; the focus kept when an answer comes; the window opened again without files; with the real
  reader, a GPX file the test writes. On Windows: the offset at a moment on both sides of a change, in a zone given by
  the test.
- **Not in this task:** the zone field, the gap, the boxes, the counts of the matching and the write button (3a-2b);
  the map (3b); writing (4a, 4b); dropping GPX files on the window; the change log.
- **Rules:** nothing is written to any image, sidecar, setting or log, and no name of a GPX file is kept after closing.
  No new dependency. Tests that follow threads keep to `docs/TESTING.md` §4.8. What can be tested in a library module, so
  that it also runs on Linux, is.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a-2 of [`plans/l7-chain.md`](../plans/l7-chain.md). Its points come from T679's first draft and cold read. Waits for its own cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): not ready, and too big for one run. **For the owner:** the task in two (a: Add…, the files' rows and times, no track and calculating; b: zone, gap, boxes, counts, the greyed button); Escape while typing closes the window, as in Adjust Capture Time…; the times as "2026-07-15 08:12–16:47 (UTC+02:00)", with both dates and offsets when they differ; the folder's name beside files with the same name. **To write in:** the reader of files and both zone functions given to the window, so that tests control them (`with_reader` is private and `open_match_gpx` names the computer's zone); T679's test helpers `texts` and `answer` may be changed and its lists get the new lines, none removed; fixed ids for the fields, boxes and each file's button, or typing loses the focus when a line comes or goes; the zone in use worked out before the rows are drawn, the field's only while it is shown, and another frame when it changes; the file dialog opened after the modal is drawn, as the program's others, and a click kept from while it was open does not close the window; both zone functions from one snapshot, the new one from seconds since 1970; T679's lines moved to the counts; no track also when every file is refused; "Write Images" with none and "Write 1 Image"; the dialog's title and type, the remove button's text; a file added twice says nothing; the real reader's test with images that have a time and a zone |
| 2026-12-23 | Open | The owner approved the four proposals (L7-Q23–L7-Q26). The findings are written in; this file is the first of the two parts, and the second part's points are in the chain, 3a-2b |
| 2026-12-23 | Ready for review | **Made:** Add…, the file dialog, the files' rows and the state of the tracks in `match_gpx_window.rs`; their texts in `match_gpx_text.rs`; the offset at a moment in `computer_zone.rs`, whose `computer_zone()` now gives both directions from one snapshot; the reader, the zone and the file dialog as fields of the program that tests replace. `MatchGpx::start` takes the reader, and `with_reader` is gone. **Choices:** (1) Clicks and Escape in the frame after the dialog closes are ignored by Add…, Remove, Cancel and closing, and so is a click whose button was pressed then and released later; read in winit 0.30.13's source, everything queued while the dialog was open comes before the next frame. A choice of images clicked then is kept. (2) The file dialog itself is a value of the program, so tests go through the click on Add…; `add_gpx_files` takes what it gives. (3) If one of a file's two times has no offset, both are in UTC. (4) An offset of 0 is shown as "UTC+00:00", so "UTC" alone always means that the zone could not be had. (5) A file with one point shows the same time twice, "02:00–02:00". (6) Equal names are compared without letter case; with equal folder names too, the rows look alike. (7) Remove stands before the text that changes, so it does not move when the file is read. (8) The files' ids are the numbers of their adding, not their paths. (9) A file that cannot be read shows the system's own reason, as other texts do. **Tests:** 15 in `main.rs`, 5 in `match_gpx_text.rs`, 3 in `computer_zone.rs`, one of them only for Windows. T679's lists of lines got the new lines; none is taken away. **Run:** in a copy of the workspace outside the repository, changed to build on Linux as for T679, so these are not Windows results: `cargo test -p rawstride --bin rawstride`: 691 tests, 631 passed, 60 failed, the same 60 as without T679 and T680; `--lib`: 1988 passed, 35 failed, 3 ignored, the same 35 as before. `match_gpx_track`: 33 passed in 25 runs in a row. The library modules in the harness from T678: 34 passed, 2 ignored. 18 rules broken one at a time: 16 made a test fail at once. Absolute paths did not, and got a test, which then failed. Cancel's fixed id did not: the lines are now inside the scrolled part, so an automatic id would hold too; it is kept. All restored. In the repository: clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the tests only for Windows; the real file dialog; the window has not been looked at on a screen. The count in `test-inventory.md` is from the source, not from a Windows run |
| 2026-12-23 | Open | **Review, sent back** (1e597ec, one point; the rest is read and approved): `draw_images` calls `set_choices` also in a frame whose input is from the file dialog's time, so a click made then on "The {n} marked" or "All {n} shown" changes which images are matched without the user seeing it. Choice (1) of the log above is not kept: that click is to be ignored as the others, and tested with them |
| 2026-12-23 | Ready for review | The choice of images is now ignored in a frame with input from the file dialog's time, also for a button pressed then and released later, and the radio button keeps showing the choice that holds; this replaces choice (1) above. The test of input from the dialog's time does both on each of the two choices, looks at the numbers and at the dot in the ring, and then sees the same click change the choice. **Run** in the Linux copy, not Windows: `match_gpx_track`: 33 passed, and in 10 more runs in a row; the number of tests is unchanged. Broken twice (every click taken, and only the late release taken): the test failed both times; restored. Clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. **Not run:** `check.ps1`; the other tests were not run again |
| 2026-12-23 | Done | Review: approved. The diff was read whole, the program's code and the 23 tests, against each point of What. An independent code review of the diff (`reviewing.md` §8) found the one point sent back; its correction was read too. `check.ps1` on GitHub (Windows, run 51433298704) all OK: 5454 passed, 0 failed, 172 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD ea2a323f49c8fa67aa459c239b228195773fd76b<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: nobody has opened the real file dialog or seen the window on a screen; that is in the owner's one hand check of L7, with a click made while the dialog is open |
