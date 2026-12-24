# T687. L7: the write button of Match GPX Track, and its row in Tasks — Open

- **Why:** ADR 0028 L7 (§4.17: L7-Q10, L7-Q12, L7-Q41–L7-Q43, L7-Q45–L7-Q48), task 4b-2 of [`plans/l7-chain.md`](plans/l7-chain.md). The user notices it: from
  here on the window writes positions to the images.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/main.rs`, `src/metadata.rs`, `src/tasks.rs`, `src/match_gpx_text.rs`, `src/lib.rs`;
  `CHANGELOG.md`, `docs/glossary.md`, `docs/tasks/known-limits.md`, `docs/test-inventory.md`.
- **Looks like:** `start_position_batch_on`, `pin_after_written` and `finish_position_batch` (`main.rs`) for the start, the pins and the end; `capture_batch_status` for the
  status line; `draw_import_row` for the row.
- **What:**
  1. **The button** can be pressed when the images are all read, nothing is being calculated and at least one gets a position: when `match_gpx_write_text` gives a number. Never by
     input from the file dialog's time, nor in the frame of Escape or Cancel. The writes are `ImageToWrite::write` of `MatchResult::to_write`, from the same result as the counts, the map
     and the button's number in that frame.
  2. **The start:** `refuse_writes` with the absolute paths of all writes; then a free function that takes `&mut impl MetadataSubmit`, as `start_position_batch_on`, starts the run and fills the pins' map only if it
     started. Started: the window closes through `close_match_gpx`, which cancels a read still going on for the other list; the worker holds the writes until that read is done. Refused: it stays as it is with its files, and the
     window says why on a line above its buttons (L7-Q47): `refuse_writes`' own text, otherwise `write_running_text`, not in the status line too. The line goes at the next try and when a choice, a file or the list changes. The buttons are still seen in a low window.
  3. **Tasks:** a row "Writing positions: {answered} of {total}" with the thin bar and Stop; after Stop only "Stopping…", without bar, button and numbers, since those not reached
     count as answered. The row is no `PendingWrite`. An action of its own (`TaskAction::Stop` is the import's), which calls
     `stop_matched_run`. The row counts for "No tasks".
  4. **The status line** in the contact sheet, the map and the preview: the same text (L7-Q42), after Stop "Writing positions: stopping…" (L7-Q46).
  5. **While it runs** a repaint is asked for as in `finish_position_batch`, and while the program's window is hidden `App::logic` makes the same three calls as for a folder's delete (L7-Q41).
  6. **The pins:** a map of its own, not `pins_after_write`; `pin_after_written` returns early for a path that is not in that one. A pin moves when its image's own write has succeeded, to the numbers of its edit; an image left as it was, failed or not reached keeps its pin.
  7. **The end:** `take_matched_run_done` in every frame, after the frame's answers have moved their pins; then the map is cleared. Failures and notices go into Tasks'
     error list: `save_failed_text`, but `match_gpx_not_known_text` for one that is `FileAfterFailure::NotKnown` without being `WriteError::Lost`, whose own text says it. The box at exit (`add_matched`) uses the same function. The notices' texts in `batch_written` are taken out into one function that both use. Nothing else is said yet; the summary is task 5.
  8. **"Apply to {n} Marked"** is greyed while the run goes on, with the tooltip `WaitForWrites`; `capture_summary.rs` is not changed.
  9. `allow(dead_code)` of the run and its progress is removed. A line in the change log. L7-Q43 and L7-Q48 in `known-limits.md`, in a new section "Match GPX Track (ADR 0028 L7)" among the areas, not under "For developers": the user can notice them.
- **Tests to add:** each point. The button in each state in which it is greyed, and the written edits against the counts and the map; the start with a folder being changed, with a template's batch started
  directly in the cache while the window is open (no menu leads there), and with a worker that has stopped; Stop while an import runs, which goes on, and the import's Stop while the run goes on; the row and the status line before and after Stop, in the preview too; the pins one by one, one
  left as it was and one failed; the line of a refused start, and that it goes; the last answer and the end in one frame; a hidden window; ratings given meanwhile.
- **Tests to change:** those that hold that the button is always greyed, those that count the window's Tab stops while an image is matched (`the_map_takes_no_focus_and_its_buttons_keep_theirs`: one more), and calls whose parameters change. No other existing test.
- **Not in this task:** the summary and Mark Written Images (5).
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, and none lets the real worker change a file: the click through the drawing is tested in a window
  without a journal, where it refuses every write (`NoJournal`), and the files are the same byte for byte. All else runs on `FakeSubmit`, with at most six images in a run that frames are drawn for, since each frame polls the real worker.
  The helper `minimized` in the tests of the folder's delete, and `FakeSubmit`'s stopped worker, may be opened for other tests.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4b-2, and the code of the window, the run, Tasks, the pins and the status line; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): ready after corrections. The reviewer opened the code for each finding below, and they hold. **Corrected above:** the rule on the real worker, which left the click itself untested; the test that counts Tab stops; "Could not save" for a write whose outcome is not known (`fail_matched_run`), also in the box at exit; the numbers after Stop; the two other calls while hidden; `refuse_writes` outside the free function, and the closing through `close_match_gpx`; the early return in `pin_after_written`. **Questions for the owner:** the status line after Stop; where it is said that the write could not start, since the window can cover the status line; that no positions or IPTC values are read for any tab during the run (`follow_filter_values`), as for the other batches, but for longer |
| 2026-12-24 | Open | The owner approved the three proposals the same day (L7-Q46–L7-Q48); written in above. When the line of a refused start goes is the reviewer's choice |
