# T687. L7: the write button of Match GPX Track, and its row in Tasks — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q10, L7-Q12, L7-Q41–L7-Q43, L7-Q45), task 4b-2 of [`plans/l7-chain.md`](plans/l7-chain.md). The user notices it: from
  here on the window writes positions to the images.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/main.rs`, `src/metadata.rs`, `src/tasks.rs`, `src/match_gpx_text.rs`, `src/lib.rs`;
  `CHANGELOG.md`, `docs/glossary.md`, `docs/tasks/known-limits.md`, `docs/test-inventory.md`.
- **Looks like:** `start_position_batch_on`, `pin_after_written` and `finish_position_batch` (`main.rs`) for the start, the pins and the end; `capture_batch_status` for the
  status line; `draw_import_row` for the row.
- **What:**
  1. **The button** can be pressed when the images are all read, nothing is being calculated and at least one gets a position: when `match_gpx_write_text` gives a number. Never by
     input from the file dialog's time, nor in the frame of Escape or Cancel. The writes are `ImageToWrite::write` of `MatchResult::to_write`, from the same result as the counts, the map
     and the button's number in that frame.
  2. **The start:** `refuse_writes`, then `start_matched_run`, in a free function that takes `&mut impl MetadataSubmit`. Started: the window closes. Refused: it stays as it is with its files, and the
     status line says why (`refuse_writes`' own text, otherwise `write_running_text`), with a repaint, since that line is drawn first.
  3. **Tasks:** a row "Writing positions: {answered} of {total}" with the thin bar and Stop; after Stop "Stopping…" and no button. An action of its own (`TaskAction::Stop` is the import's), which calls
     `stop_matched_run`. The row counts for "No tasks".
  4. **The status line** in the contact sheet, the map and the preview: the same text (L7-Q42).
  5. **While it runs** a repaint is asked for as in `finish_position_batch`, and `App::logic` calls `follow_metadata` while the program's window is hidden (L7-Q41), today only for a folder's delete.
  6. **The pins:** a map of its own, not `pins_after_write`. A pin moves when its image's own write has succeeded, to the numbers of its edit; an image left as it was, failed or not reached keeps its pin.
  7. **The end:** `take_matched_run_done` in every frame, after the frame's answers have moved their pins; then the map is cleared. Failures (`save_failed_text`) and notices go into Tasks'
     error list. The notices' texts in `batch_written` are taken out into one function that both use. Nothing else is said yet; the summary is task 5.
  8. **"Apply to {n} Marked"** is greyed while the run goes on, with the tooltip `WaitForWrites`.
  9. `allow(dead_code)` of the run and its progress is removed. A line in the change log. L7-Q43 as a known limit of the map.
- **Tests to add:** each point. The button in each state in which it is greyed, and the written edits against the counts and the map; the start with a folder being changed, with a template's batch that began while the
  window was open, and with a worker that has stopped; Stop while an import runs, which goes on, and the import's Stop while the run goes on; the row and the status line before and after Stop, in the preview too; the pins one by one, one
  left as it was and one failed; the last answer and the end in one frame; a hidden window; ratings given meanwhile.
- **Tests to change:** those that hold that the button is always greyed, and calls whose parameters change. No other existing test.
- **Not in this task:** the summary and Mark Written Images (5).
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8, and none sends a write to the real worker.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4b-2, and the code of the window, the run, Tasks, the pins and the status line; waits for its cold read |
