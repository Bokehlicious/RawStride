# T680. L7: the GPX files, the choices and the counts in the Match GPX Track window — Blocked

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17), task 3a-2 of [`plans/l7-chain.md`](plans/l7-chain.md).
  The window of T679 gets what it is for: which images get a position from the chosen files, and why the others do
  not. Nothing can be written yet.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx_text.rs`, `src/match_gpx.rs`,
  `src/match_gpx_files.rs`, `src/computer_zone.rs`, `src/main.rs`, `src/lib.rs`; `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Looks like:** the inputs of Adjust Capture Time… (`draw_capture_inputs` in `main.rs`): labels, field borders,
  `button_row`, the zone field with its hint and error; the rest as T679 made the window.
- **What,** from the top of the window:
  1. **GPX files.** "Add…" opens Windows' file dialog (`rfd`, as the program's others) for one or several `.gpx`
     files. What the dialog gives goes to a function of its own, with absolute paths, so that no test opens it. A row
     for each file, in the order added: its name, a button that takes it away, and one of
     - "Reading…";
     - why it cannot be used, for each `GpxError`, in the texts module and without the path;
     - the number of its tracks, the times it covers, and its skipped points when there are any.
  2. **The times are local,** never those of one country: in the zone the user has chosen, otherwise the computer's
     as on that date. The first and the last each have their own date and offset; the offset is written out. They
     are in UTC, said so, when the computer's zone cannot be had, or while the typed one cannot be understood.
     - `computer_zone.rs` gets the offset at a UTC moment, from the same Windows rules as today; `None` outside
       Windows. The test gives it in tests: no test depends on the computer's own zone.
  3. **Images:** as T679 made it.
  4. **Time zone:** shown only when some image read in the chosen list has a capture time but no zone of its own,
     with their number. Empty is the computer's zone. `parse_zone`, the hint and the error are those of Adjust
     Capture Time; a text with an error is `ZoneChoice::NotUnderstood`, never the computer's zone. A field that is
     hidden keeps its text, and it is used again when the field is shown; while hidden it changes nothing shown.
  5. **Longest gap in the track:** a drag value in whole minutes, 1 to 1,440, five from the start (L6-Q3).
  6. **Two boxes,** ticked from the start: "Leave images that have a position as they are" and "Include altitude".
  7. **The counts,** each a line of its own, only when it is not 0:
     - the images that get a position; how many of them replace one (box unticked); those left because they have one;
     - no position: no capture time; an impossible time zone; too long a gap; outside the tracks;
     - T679's lines for not connected, missing, not supported and could not be read;
     - L7-Q19's line: these images were taken in the hour of a clock change and should be checked.
     - Before a usable file is there the window says that no track is chosen, and gives no number for it; while files
       are read or prepared, that it is calculating. Never that images are outside a track that is not there.
  8. **"Write {n} Images"** beside Cancel, **always greyed in this task**; the focus stays on Cancel.
  9. The window stays usable while files are read and draws the answer without a mouse move. Closing it forgets files
     and choices (L-Q16); a file still being read is not waited for.
- **Tests to add,** through the drawing (`reviewing.md` §6): a row in each state, each error, and a file taken away;
  several files at once, and the same twice; a file's times in the computer's zone in summer and winter, across a
  change, in a chosen zone, and in UTC in both cases; the zone field shown and hidden, for the marked and for all
  shown; empty, a zone and an error, and what each does to the counts; the gap's limits and a changed gap; each box; every
  line of the counts for one and for several images, and none for 0; no track, calculating and then the counts,
  without a mouse move; the write button greyed with images to write; the window opened again starts empty; with
  the real reader, a GPX file and two images from the test, one matched and one outside, and no byte changed. On
  Windows: the offset at a UTC moment on both sides of a change.
- **Not in this task:** the map (3b); writing (4a, 4b); dropping GPX files on the window; a setting; the change log.
- **Rules:** nothing is written to any image, sidecar, setting or log, and no name of a GPX file is kept. No new
  dependency. Tests that follow threads keep to `docs/TESTING.md` §4.8. What can be tested outside `main.rs` is.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a-2 of [`plans/l7-chain.md`](plans/l7-chain.md). Its points come from T679's first draft and cold read. Waits for its own cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): not ready, and too big for one run. **For the owner:** the task in two (a: Add…, the files' rows and times, no track and calculating; b: zone, gap, boxes, counts, the greyed button); Escape while typing closes the window, as in Adjust Capture Time…; the times as "2026-07-15 08:12–16:47 (UTC+02:00)", with both dates and offsets when they differ; the folder's name beside files with the same name. **To write in:** the reader of files and both zone functions given to the window, so that tests control them (`with_reader` is private and `open_match_gpx` names the computer's zone); T679's test helpers `texts` and `answer` may be changed and its lists get the new lines, none removed; fixed ids for the fields, boxes and each file's button, or typing loses the focus when a line comes or goes; the zone in use worked out before the rows are drawn, the field's only while it is shown, and another frame when it changes; the file dialog opened after the modal is drawn, as the program's others, and a click kept from while it was open does not close the window; both zone functions from one snapshot, the new one from seconds since 1970; T679's lines moved to the counts; no track also when every file is refused; "Write Images" with none and "Write 1 Image"; the dialog's title and type, the remove button's text; a file added twice says nothing; the real reader's test with images that have a time and a zone |
