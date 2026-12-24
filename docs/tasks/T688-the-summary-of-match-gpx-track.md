# T688. L7: the summary of Match GPX Track — Open

- **Why:** ADR 0028 L7 (§4.17: L7-Q1, L7-Q10, L7-Q49, L7-Q51–L7-Q53), task 5a of [`plans/l7-chain.md`](plans/l7-chain.md). The user notices it: when the positions
  have been written, a window says what happened to the images.
- **Crates:** `rawstride`. **Files:** a new `src/match_gpx_summary.rs` (the lines, no egui), `src/main.rs`, `src/match_gpx_text.rs`, `src/lib.rs`, `src/metadata.rs` (only what must be opened);
  `CHANGELOG.md`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** `capture_summary.rs`, and `finish_capture_batch`, `capture_summary_waits`, `capture_summary_shown` and `draw_capture_summary` (`main.rs`), but not in all: see 3.
- **What:**
  1. **The summary** is made in `finish_matched_run` for every run that has ended, also a stopped one and one without a single failure (L7-Q52). It holds the outcomes with their paths, for task 5b. It replaces one still kept.
     Closing the program is as before: the box at exit.
  2. **The lines,** from the outcomes and not from Tasks' error list, which keeps 200 lines; each only when not 0 and with its own form for one image: "{n} images got a position."; "{n} images kept the position they had."
     (`LeftAsItWas`); "{n} images were left out: their position was changed in the metadata window." (`ChangedInWindow`); "{n} images were not reached, and are unchanged."; in the error colour "{n} images failed:", then
     `matched_failure_text` for each, at most 200, then "and {n} more"; last "{n} of them may have got the position." for those that are `Replaced` or `NotKnown` (L7-Q51). The first five numbers add up to the images of the run.
     Notices are only in Tasks, as now.
  3. **When it is shown** (L7-Q49): only while the active tab is the one the run was started in, known by its folder or its catalog search's id, not by its place, and compared without disk access (`same_folder_lexically`).
     While that tab exists in either library mode (`tabs_all`) and is not the active one, the window waits, and when the run ends the status line says "Positions written. The summary is shown in the tab they were written from." When the tab is
     gone, the window is shown at once.
     It also waits for every other dialog, `folder_choice` and the rename window (`FolderRun::window`) too, which the capture time's summary does not wait for. **It waits for the question of Open in; `open_window_shown` must not name it,** or both would wait and hold the program.
     Of this window and the capture time's summary, and of it and a delete's confirmation, the one drawn first stays and the other waits, so whether it has been drawn is kept. The two summaries are never drawn at once.
     A window that waits holds nothing: it counts as an open dialog only while it is shown.
  4. **As a dialog,** while it is shown: `dialog_beside_position_open`, the drop of a file, the key loop (Escape closes; Enter closes unless a button has the focus; no other key does anything), Ctrl+wheel, F5 over the library, and drawn beside the capture time's summary.
     Not in `catalog_answer_held`: its numbers do not depend on the tab.
  5. **The window:** the heading "Positions Written", the lines in a list that scrolls when long, and OK, which has the focus when it first appears. OK, Escape and a click outside close it.
- **Tests to add:** each line, for one and for several, and that the numbers add up; more than 200 failures (made-up outcomes, no frames); the end of a run with another tab active, in the other library mode too, and going back; the tab closed, before the end and while it waits; a run that ends while
  each other dialog is open, the question of Open in and the rename window among them, and that both can then be used and closed; the two summaries in both orders; a delete's confirmation in both orders; the keys, the drop, the wheel and F5; from the preview; a second run.
- **Tests to change:** `MapWindow`'s frame draws the window too; tests that frames follow after a run's end, if the window now covers what they click. `it_counts_as_an_open_dialog_for_the_questions_and_the_summary` may be extended. No other existing test.
- **Not in this task:** Mark Written Images and the lines on images not shown (5b).
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, and none lets the real worker change a file; at most six images in a run that frames are drawn for.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, task 5, and the code of the capture time's summary, the run's outcomes, the marking and Remove Position; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): ready after corrections. The reviewer opened the code for the findings below, and they hold. **To be corrected in What when the owner has answered:** (a) `open_window_shown` must not name this window: it waits for the question of Open in, which can be open when a run ends, and if both waited neither would be drawn while `dialog_open` holds the program. (b) Of two summaries, and of this one and a delete's confirmation, the one drawn first stays, so "has been drawn" is kept; `dialog_beside_position_open` counts it only when it is not waiting. (c) It waits also for `folder_choice` and the rename window (`FolderRun::window`), which the capture time's summary does not. (d) More lists by hand: the key loop, Ctrl+wheel, F5 over the library, the drawing order, and `catalog_answer_held` to be decided. (e) A folder tab with a star or label filter shows nothing until its ratings are read (`star_label_list`), so nothing is said, greyed or marked from `visible` before that. (f) Going to a catalog tab can ask a new query, whose answer clears the marks; `Tabs::activate` reaches only the shown library mode. (g) The images are found in one pass over the tab by resolved path and `same_path_key`: `TabFiles::position` for each is quadratic and `positions_in` compares exact paths; offline ones are left out; worked out again only when `Tab::change_value` changes. The tab is compared without disk access. (h) A written image can be missing from the tab for other reasons than a filter: moved, renamed, deleted. (i) `cancel_pending_current_after_move` as for other clicks. (j) `MapWindow`'s frame in the tests must draw the window; more than 200 failures are tested on made-up outcomes without frames; Remove Position for one image is enabled only when its Location is read. **Questions for the owner:** what happens when another tab is active; the words for images not marked, and those the map's filmstrip hides; failed images that may have got the position (`Replaced`, `NotKnown`); a window also when all went well; the task in two |
| 2026-12-24 | Open | The owner approved the five proposals the same day (L7-Q49–L7-Q53). The task is split: this is the summary, and Mark Written Images is 5b in the chain, with the findings (e)–(i). What is written again with (a)–(d) and (j) |
