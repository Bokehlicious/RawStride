# T679. L7: the Match GPX Track window — Blocked

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17), task 3a of
  [`plans/l7-chain.md`](plans/l7-chain.md). The first part of L7 the user sees: choose track files and see how many
  images would get a position, before anything can be written.
- **Crates:** `rawstride`. **Files:** new modules in `src/` for the window's drawing and its texts;
  `src/main.rs`, `src/lib.rs`, `src/metadata.rs`, `src/shell.rs`, `src/shell_text.rs`, and `src/match_gpx.rs` and
  `src/computer_zone.rs` where the window needs more from them; `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the window of Adjust Capture Time… (`draw_capture_window`, `draw_capture_inputs` in `main.rs`): an
  `egui::Modal` with the same heading, field borders, button row, focus on Cancel, Escape and click outside.
- **What:**
  1. **Edit ▸ Match GPX Track…**, after Metadata…, without a key, in the contact sheet, the map and the preview, in
     folder and catalog tabs. Greyed when the tab shows no image, and while a batch or a save of metadata or the
     rereading of capture times after one runs. When every image is on a disk not connected, no window
     opens and the status line says so, as other commands do.
  2. **The images** are fixed when the window opens: the marked ones of the list shown, and the whole list shown;
     never only the current one. Which can be written is decided as in Set Position for Marked (disks not
     connected, missing files, unsupported types, exports the tab knows).
  3. **The metadata** is read when the window opens, with T677's read, in folder and catalog tabs alike (L7-Q15). A
     read that cannot start, is stopped or ends reaches the state, so no image waits for ever.
  4. **What the window shows,** from the top:
     - *GPX files:* "Add…" opens Windows' file dialog for one or several `.gpx` files. A row for each file with its
       name and a button that takes it away, and: "Reading…"; or its error; or its number of tracks, the times it
       covers, and its skipped points when there are any. The times are local: in the zone the user has chosen,
       otherwise the computer's as on that date, with the offset written out; in UTC, said so, when the computer's
       cannot be had.
     - *Images:* "The {n} marked" or "All {n} shown"; no choice when none is marked.
     - *Time zone:* only when some image read has no zone of its own, with their number. Empty is the computer's
       zone; the field, its hint and its errors are those of Adjust Capture Time.
     - *Longest gap in the track:* whole minutes, 1 to 1,440, five from the start.
     - Two boxes, ticked: "Leave images that have a position as they are", "Include altitude".
     - *The counts,* each on a line of its own and only when it is not 0: the images that get a position; how many of
       them replace one; the images left because they have one; no position, by each reason; not connected,
       missing, not supported, could not be read; and L7-Q19's line, which says that these images were taken in the
       hour of a clock change and should be checked. While images are read: how many of how many. Before a
       usable file is chosen the window says that no track is chosen, not that images are outside it.
     - "Write {n} Images", **always greyed in this task**, and Cancel.
  5. The window stays usable while files and images are read, and draws a new answer without a mouse move. The
     owner's GPX files are at most a day long, with a few thousand images: nothing special for more.
  6. **Closing** (Cancel, Escape, a click outside, another tab, or its tab replaced) stops the read of metadata and
     forgets the files and choices (L-Q16). Escape in an open list closes the list first.
  7. It counts as an open dialog everywhere the program asks for one. Those lists are written by hand: every place
     in `main.rs` that names the window of Adjust Capture Time is gone through, `catalog_answer_held` among them.
     Keys, the wheel and dropped files do not reach the tab behind it.
- **Tests to add:** through the menu and the drawing (`reviewing.md` §6): the command in the three views and both
  kinds of tab, and each reason it is greyed; the images with and without marks and with a filter; each line of
  the counts and that a 0 is not shown; the zone field shown and hidden, a zone chosen and one with an error; the
  gap's limits; a file added, refused and taken away; the write button greyed with images to write; the read's
  parts, its failed start and its end; closing in each way stops the read, and an answer that comes after is thrown
  away; the window opened again starts empty; keys and the wheel stay in the window; a query answer waits while it is
  open. No test opens Windows' file dialog.
- **Not in this task:** the map (3b); writing (4a, 4b); dropping GPX files on the window; the change log (with the
  writing); a setting for the choices.
- **Rules:** nothing is written to any image, sidecar, setting or log, and no name of a GPX file is kept. No new
  dependency. `check.ps1` runs on GitHub (the reviewer); on Linux what can be checked, as T678 did.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a of [`plans/l7-chain.md`](plans/l7-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked the main points in the code): not ready, and too big for one run. **For the owner:** the preview has no menu bar, so the command cannot be reached there; whether one marked image counts as marked; the task in two (first the command, the images and their read, then the GPX rows, choices and counts). **To write in:** the offset at a UTC moment in `computer_zone.rs`, replaceable in tests; a frame asked for while the read runs; a slot of its own for the read in `MetadataCache`, ended by a stopped worker but tried again when the queue is full; greyed also while the editor saves; the answer of Apply Template waits for this window; Escape as in the filter window; each image's status without a message on the status line; progress as read of read and not read yet; a drag value for the gap; every shown image off line; one closing function that stops the read, also before the program waits for writes at closing; the draw lists of the test harnesses |
