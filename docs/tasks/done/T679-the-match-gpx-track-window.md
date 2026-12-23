# T679. L7: the Match GPX Track window and its images — Done

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17), task 3a-1 of
  [`plans/l7-chain.md`](../plans/l7-chain.md): the command, the window, and the images with what they hold. The GPX
  files, the choices and the counts of the matching are the next task.
- **Crates:** `rawstride`. **Files:** new modules in `src/` for the window's drawing and its texts; `src/main.rs`,
  `src/lib.rs`, `src/metadata.rs`, `src/shell.rs`, `src/shell_text.rs`, and `src/match_gpx.rs` where the window needs
  more from it; `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the window of Adjust Capture Time… (`draw_capture_window`, `draw_capture_inputs` in `main.rs`): an
  `egui::Modal` with the same heading, field borders, button row, focus on Cancel, Escape and click outside.
- **What:**
  1. **Edit ▸ Match GPX Track…**, after Metadata…, without a key, in the contact sheet and the map, in folder and
     catalog tabs; not in the preview, which has no menu bar (L7-Q20). Greyed when the tab shows no image, while a
     batch or the editor's save runs, and while capture times are read again after one (`capture_batch_available`
     lacks the editor's save). When every shown image is on a disk not connected, no window opens and the status
     line says so, as other commands do.
  2. **The images** are fixed when the window opens: the marked ones among those shown (`Selection::marked_in`), and
     all shown (`tab.visible`), both in display order; never only the current one. One marked image counts as marked
     (L7-Q21). Images hidden by a filter are in neither.
     - Each image's status as Set Position for Marked decides it: on a disk not connected, missing
       (`refused_missing`), skipped (a type without metadata support, or in `export_images`). Opening the window
       leaves no message on the status line, unlike `filter_missing_targets`.
  3. **The metadata** is read when the window opens, with T677's read, in folder and catalog tabs alike (L7-Q15).
     - It has a place of its own in `MetadataCache`, not that of `request_positions`, which other commands use.
     - A full queue is tried again on later frames and is not an error. Only a worker that has stopped, or a
       read that ended, ends it for the state; then no image waits for ever.
     - While it runs a frame is asked for at `WINDOW_POLL_INTERVAL`: the worker's answers wake nobody.
  4. **What the window shows:** the heading; the choice of images, "The {n} marked" or "All {n} shown", as radio
     buttons, and only the number when none is marked; while images are read, how many of how many (read, of read and
     not read yet, in the chosen list); the numbers that are not 0: not connected, missing, not supported, could not
     be read, and already with a position; and Cancel. The choice "Leave images that have a position as they are"
     comes with the next task, and so does everything about tracks: the window says nothing about them yet.
  5. **Closing** goes through one function, for every way: Cancel, Escape, a click outside, another tab, its tab
     closed or replaced. It stops the read and forgets the state (L-Q16); an answer that comes after is thrown away.
     Escape closes an open list first, as the filter window does (`Popup::is_any_open`).
     - **Closing the program stops the read before it waits for writes:** ratings that wait to be saved can lie
       behind it in the worker's queue, and the wait is limited (`finish_pending_writes`).
  6. It counts as an open dialog everywhere the program asks for one. Those lists are written by hand: every place in
     `main.rs` that names `capture_window` is gone through (query answers, the two dialog lists, the capture time
     summary, F5 in the library, dropped files, keys, the wheel), and the tests' own lists of what is drawn.
     - An answer of Apply Template that comes while the window is open waits until it is closed: today only the
       metadata window holds it back, and it would start a batch behind this one.
- **Tests to add:** through the menu and the drawing (`reviewing.md` §6): the command in the contact sheet and the
  map and both kinds of tab, and each reason it is greyed; no mark, one, several, and marks with a filter; each status
  and its number, and that a 0 is not shown; the read's parts and progress for the chosen list; a full queue tried
  again; a stopped worker; an image that could not be read; each way of closing stops the read, and a late answer is
  thrown away; the window opened again starts anew; closing the program with a rating behind the read; keys, the wheel
  and F5 stay in the window; a query answer and Apply Template's answer wait while it is open.
- **Not in this task:** the GPX files, zone, gap, boxes, matching and the write button (3a-2); the map (3b); writing
  (4a, 4b); a setting; the change log (with the writing).
- **Rules:** nothing is written to any image, sidecar, setting or log. No new dependency. Tests in `main.rs` cannot be
  run on Linux, only type-checked for Windows; the reviewer runs `check.ps1` on GitHub. What can be a module of its
  own is one, so that its tests also run on Linux as T678's did.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a of [`plans/l7-chain.md`](../plans/l7-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked the main points in the code): not ready, and too big for one run. **For the owner:** the preview has no menu bar, so the command cannot be reached there; whether one marked image counts as marked; the task in two (first the command, the images and their read, then the GPX rows, choices and counts). **To write in:** the offset at a UTC moment in `computer_zone.rs`, replaceable in tests; a frame asked for while the read runs; a slot of its own for the read in `MetadataCache`, ended by a stopped worker but tried again when the queue is full; greyed also while the editor saves; the answer of Apply Template waits for this window; Escape as in the filter window; each image's status without a message on the status line; progress as read of read and not read yet; a drag value for the gap; every shown image off line; one closing function that stops the read, also before the program waits for writes at closing; the draw lists of the test harnesses |
| 2026-12-23 | Open | The owner approved the three proposals (L7-Q20, L7-Q21, L7-Q22). The findings are written in; this file is the first of the two parts, and the second part's points are in the chain, 3a-2 |
| 2026-12-23 | Ready for review | **Made:** `match_gpx_window.rs` (the drawing), `match_gpx_text.rs` (the texts); the command in `shell.rs`; the read's own place in `MetadataCache`; opening, the one closing function (`close_match_gpx`) and the dialog lists in `main.rs`. `match_gpx.rs` is unchanged. **Choices:** (1) The command acts in the contact sheet (`Where::Grid`), which holds the map too; in the preview it does nothing. (2) `MetadataCache::poll` sends the read, after the ratings and rotations that wait, so they do not lie behind it; a full queue is tried again at the next poll. (3) `finish_pending_writes` itself stops the read before it waits. (4) Beyond the points: a chosen Adjust Capture Time… that waits for a catalog tab's values would have opened its window over this one; it now waits until this one is closed. (5) The key loop only leaves the keys alone: egui's `Modal` closes on Escape, and not while a list is open. (6) An image whose file is gone but is not marked Missing is read, and counted as one whose metadata could not be read. (7) With one image the choices are "The 1 marked" and "All 1 shown", as the texts are written in the task. (8) The offline message is the existing "Volume not connected.". **`capture_window` in `main.rs`:** the new window is beside it in the held query answers, `dialog_beside_position_open` (and so `dialog_open`), `open_window_shown`, `capture_summary_shown`, the library's F5, dropped files, the key loop, the wheel, the frame's drawing and the start values, and in the draw lists of the three test harnesses. The other places are the capture window's own opening, drawing and texts. **Tests:** 18 in `main.rs` (`match_gpx_track`), 5 in `metadata.rs`, 4 in `match_gpx_text.rs`, 1 in `shell.rs`. **Run:** a copy of the workspace outside the repository, changed to build on Linux (LibRaw left out, message boxes that answer Cancel, a few Windows calls replaced), so these are not Windows results: `cargo test -p rawstride --bin rawstride`: 676 tests, 616 passed, 60 failed, the same 60 as without this change; `--lib`: 1981 passed, 35 failed, 3 ignored, the same 35 as before. All 28 new ones passed, and the 18 in 25 runs in a row. 20 rules broken one at a time (each dialog list, the stop at closing and at the program's end, the tab check, the greyed reasons, the statuses, the frame asked for, the full queue): 19 made a test fail at once; F5 in the library did not, since the focused button kept the key, so the test now takes the focus away first, and then failed too; all restored. In the repository: clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the tests only for Windows; the window has not been looked at on a screen. The count in `test-inventory.md` is from the source, not from a Windows run |
| 2026-12-23 | Done | Review: approved. The diff was read whole, the program's code and the 28 tests, against each point of What and beside the window of Adjust Capture Time. An independent code review of the diff (eleven files, `reviewing.md` §8) found nothing. `check.ps1` on GitHub (Windows, run 51413763278) all OK: 5431 passed, 0 failed, 172 ignored; no code warnings.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 6226d6615e731a10a96cf777af32ad22bd876959<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: nobody has seen the window on a screen; that is in the owner's one hand check of L7 |
