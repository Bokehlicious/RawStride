# T688. L7: the summary of Match GPX Track, and Mark Written Images — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q10, L7-Q13), task 5, the last one of [`plans/l7-chain.md`](plans/l7-chain.md). The user notices it: what happened to
  the images, and a way to take the positions away again.
- **Crates:** `rawstride`. **Files:** a new `src/match_gpx_summary.rs` (the lines and the images to mark, no egui), `src/main.rs`, `src/metadata.rs`, `src/match_gpx_text.rs`, `src/lib.rs`;
  `CHANGELOG.md`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** `capture_summary.rs`, `finish_capture_batch`, `capture_summary_shown`, `capture_summary_waits` and `draw_capture_summary` (`main.rs`) for the window; `mark_here` in the
  map's short menu for the marking.
- **What:**
  1. **When:** `finish_matched_run` makes the summary of every run that has ended, also one that was stopped. It replaces one still shown. It waits as the capture time's summary does, and the two never wait for each other nor are shown at once.
     Closing the program is as before: the box at exit.
  2. **The lines,** each only when not 0 and with its own form for one image, from the outcomes and not from Tasks' error list, which keeps 200 lines: "{n} images got a position."; "{n} images kept the position they had."
     (`LeftAsItWas`); "{n} images were left out: their position was changed in the metadata window." (`ChangedInWindow`); "{n} images were not reached, and are unchanged."; "{n} images failed:" in the error colour, with
     `matched_failure_text` for each, which says what became of the file. At most 200 failures are listed, then "and {n} more". The numbers add up to the images of the run. The notices are only in Tasks, as now.
  3. **Mark Written Images** marks exactly the images whose outcome is `Written` and that are in the tab's `visible` when it is clicked, found then by path; the marks there were go. One image alone is marked too, not only made current
     (`Tab::click_group` clears the marking for one). The first of them in display order becomes the current one, the list scrolls to it, the preview closes, and the window closes.
  4. **The tab** is the one the window was opened in, by its folder or its catalog search and not by its place. The button is greyed when it is gone, when nothing was written, and when none of the written images is shown.
     If another tab is the active one, the click goes to the right tab first.
  5. **Hidden ones:** a line says how many of the written images that tab does not show now: "{n} of them are hidden by a filter and will not be marked." It follows the filter while the window is open.
  6. **OK**, Escape and a click outside close it. It takes every key and the wheel as the capture time's summary, and counts as an open dialog in each of the lists written by hand (`dialog_beside_position_open`, `open_window_shown`, the drop of a file).
- **Tests to add:** each line, one and several, and that the numbers add up; the marking with a filter, after a reload, a sort, an image moved and another tab active; exactly the written ones when others were left, failed or not reached; one image; the
  tab closed; from the preview; that Remove Position is then enabled and asks for exactly those; the waiting for each other dialog; the keys; more than 200 failures.
- **Tests to change:** those that hold that nothing is shown when a run has ended, if any. No other existing test.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, and none lets the real worker change a file; at most six images in a run that frames are drawn for.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, task 5, and the code of the capture time's summary, the run's outcomes, the marking and Remove Position; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): ready after corrections. The reviewer opened the code for the findings below, and they hold. **To be corrected in What when the owner has answered:** (a) `open_window_shown` must not name this window: it waits for the question of Open in, which can be open when a run ends, and if both waited neither would be drawn while `dialog_open` holds the program. (b) Of two summaries, and of this one and a delete's confirmation, the one drawn first stays, so "has been drawn" is kept; `dialog_beside_position_open` counts it only when it is not waiting. (c) It waits also for `folder_choice` and the rename window (`FolderRun::window`), which the capture time's summary does not. (d) More lists by hand: the key loop, Ctrl+wheel, F5 over the library, the drawing order, and `catalog_answer_held` to be decided. (e) A folder tab with a star or label filter shows nothing until its ratings are read (`star_label_list`), so nothing is said, greyed or marked from `visible` before that. (f) Going to a catalog tab can ask a new query, whose answer clears the marks; `Tabs::activate` reaches only the shown library mode. (g) The images are found in one pass over the tab by resolved path and `same_path_key`: `TabFiles::position` for each is quadratic and `positions_in` compares exact paths; offline ones are left out; worked out again only when `Tab::change_value` changes. The tab is compared without disk access. (h) A written image can be missing from the tab for other reasons than a filter: moved, renamed, deleted. (i) `cancel_pending_current_after_move` as for other clicks. (j) `MapWindow`'s frame in the tests must draw the window; more than 200 failures are tested on made-up outcomes without frames; Remove Position for one image is enabled only when its Location is read. **Questions for the owner:** what happens when another tab is active; the words for images not marked, and those the map's filmstrip hides; failed images that may have got the position (`Replaced`, `NotKnown`); a window also when all went well; the task in two |
