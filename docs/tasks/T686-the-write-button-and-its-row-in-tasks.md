# T686. L7: the write button, and its row in Tasks — Blocked

- **Why:** ADR 0028 L7 (§4.17: L7-Q10, L7-Q12, L7-Q27, L7-Q38), task 4b of [`plans/l7-chain.md`](plans/l7-chain.md): the button of the
  Match GPX Track window starts T685's run, Tasks shows how far it has come, with Stop.
- **Crates:** `rawstride`. **Files:** `src/match_gpx.rs`, `src/match_gpx_text.rs`, `src/match_gpx_window.rs`, `src/tasks_text.rs`, `src/metadata.rs`,
  `src/main.rs`; `CHANGELOG.md`, `docs/test-inventory.md`.
- **Looks like:** Apply in `draw_capture_window` for the start; the catalog's row in `draw_tasks` for the row; `finish_position_batch` and
  `pin_after_written` for the end and the pins.
- **What:**
  1. **RAW files that share a sidecar** (L7-Q38): an image for which `supports_sidecar` holds, with another such file of the same folder and
     stem in the whole tab (`tab.files`, also hidden by a filter, not marked or offline), is left out: a new `ImageStatus` and `NotWritten`, after *Skipped*.
     Folder and stem are compared as `folder_and_stem` in `capture_shift.rs` does. RAW+JPEG is not concerned. Its line in the counts:
     "1 image skipped: another RAW file has the same name and shares its sidecar." / "{n} images skipped: other RAW files have
     the same names and share their sidecars."
  2. **The button** can be pressed when `match_gpx_write_text` gives a number, thus when every chosen image is read and some image gets a position; never by input
     from the file dialog's time. The images written are those of the same `MatchResult` as the counts and the map in that frame.
  3. **The start:** `refuse_writes` first, then `start_matched_run` with each `ImageToWrite::write()`. Started, the window closes as by Cancel. Refused,
     it stays with its files and choices, and `write_running_text` is shown in the status line when it was the run that refused.
  4. **Tasks:** a row while the run goes on: "Writing positions: {answered} of {total}", the thin bar and Stop. After Stop: "Stopping…" and no button. Tasks
     is not empty then ("No tasks" is not shown). A repaint is asked for while the run goes on, so the row moves without the mouse.
  5. **The pins** move when each image's own write succeeds, as Set Position for Marked's do, from a map of its own: `start_batch_with_pins` clears `pins_after_write` when
     refused. An image left as it was, failed or not reached keeps its pin.
  6. **The end:** `take_matched_run_done` is taken in every frame, also with other windows open. Each failed image and each notice goes into Tasks' error list, with the texts there are
     (`save_failed_text`, and the notices as the position batch's `kept`). Nothing else is said: the summary is task 5.
  7. **"Apply to {n} Marked"** is greyed while the run goes on, with the tooltip of the capture-time batch (`WaitForWrites`).
  8. **Closing the program:** `UnsavedRatings::is_empty` and `lines` count the images not reached, last: "1 image got no position: the program was
     closed." / "{n} images got no position: the program was closed." At most 20 lines are shown, but this one always.
  9. **`catalog_rating_known`** asks for a waiting rating only, not for any waiting write (`is_pending`), or the run makes unread ratings look known.
  10. The `allow(dead_code)` for what this task calls is removed.
- **Tests to add:** each point above, the window ones with the program's own window (`loupe.draw_match_gpx`) and a fake worker. Among them: a pair where only one is
  marked, one hidden by a filter, one in another folder, names in other case, RAW+JPEG; a press while an image is unread; refused by a folder's
  change and by a batch that started meanwhile, with files and choices kept; Stop from the row, and no second Stop; a pin that moves at its
  own answer and not at a rating's, one that stays at *left as it was*, and Set Position refused during the run without the run's pins being lost; an
  unread image whose position is being written has no known rating; exit with only images not reached, and with more than 20 lines.
- **Not in this task:** the summary and Mark Written Images (5). The write itself and the run are T684's and T685's.
- **Known limit, written into `docs/tasks/known-limits.md` by the reviewer:** a metadata window with unsaved edits keeps the read they were made against. If the run
  writes that image meanwhile, a later save of Location Created puts the old position back there; the one in XMP `exif`, used first, stays.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4b, and the code of the window, Tasks, the pins and the exit; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): not ready; ready after corrections and the owner's answers. The reviewer opened the code for each finding below, and they hold. **To correct:** (1) in a catalog tab `tab.files` is only the hits (`catalog_query.rs`: the filter is part of the query), so point 1 does not find a RAW that is hidden by a filter or outside the search; compare `same_path_key(&sidecar_path(path))`, in one pass; (2) Files lacks `src/lib.rs` (the texts' `pub use`) and `docs/glossary.md`; (3) the assertions at the end of `closing_the_program_counts_a_matched_run_that_is_done_but_not_taken` are to be turned round, and `unsaved_list_text` may change; (4) point 8's text is untrue for an image that keeps an older position and for a run stopped with Stop; (5) the text at exit for a write whose outcome is not known, and the reads that wait for the run, are missing; (6) `Loupe` holds the real worker, so the start is a free function that takes `&mut impl MetadataSubmit`, and the frame's own `follow_metadata` sends to the real one; (7) a repaint after a refusal, since the status line is drawn first, and `add_list` compares with `same_path_key`, as the run does; (8) a pin moves to the numbers of the edit; (9) "Stopping…" replaces the progress; the import's `TaskAction::Stop` stops only the import; the notices' texts in `batch_written` are taken out and shared. **Questions for the owner:** the pair rule in catalog tabs; the run stands still while the window is minimised (`App::logic` calls `follow_metadata` only for a folder's delete); progress in the status line, since Tasks is not seen in the preview or with hidden columns; the known limit of the metadata window; the text at exit; the task in two |
