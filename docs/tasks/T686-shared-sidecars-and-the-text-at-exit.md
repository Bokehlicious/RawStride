# T686. L7: RAW files that share a sidecar, and the text at exit — Open

- **Why:** ADR 0028 L7 (§4.17: L7-Q38, L7-Q40, L7-Q44, L7-Q45), task 4b-1 of [`plans/l7-chain.md`](plans/l7-chain.md): what must be right
  before the write button of Match GPX Track works (4b-2). The user notices the new line of the counts.
- **Crates:** `rawstride`. **Files:** `src/match_gpx.rs`, `src/match_gpx_text.rs`, `src/lib.rs`, `src/metadata.rs`, `src/main.rs`; a new module
  for point 2's check if it is clearer so; `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** `shared_sidecar` in `capture_shift.rs` for the rule; the reading of a GPX file in `match_gpx_files.rs` for the thread.
- **What:**
  1. **The rule** (L7-Q38): an image for which `supports_sidecar` holds is left out when another file for which it holds has the same sidecar, by
     `same_path_key(&sidecar_path(path))` on absolute paths. The others are those of the whole tab (`tab.files`), also when the other one is hidden by a
     filter, not marked, missing or offline. RAW+JPEG is not concerned. One pass over the tab's files; no look-up by path for each image (T607). A new
     `NotWritten`, after *Skipped*, with the line "1 image skipped: another RAW file has the same name and shares its sidecar." / "{n} images
     skipped: other RAW files have the same names and share their sidecars."
  2. **In a catalog tab** (L7-Q40) `tab.files` is only the hits: the filter is part of the query. There the folders on the disk are looked in too, for the images that can
     be written and have a sidecar; each folder once, only the folder itself. If a folder, or any entry in it, cannot be read, its RAW files are left out: "1 image skipped: its folder could not be read." / "{n} images skipped:
     their folders could not be read." The looking is done away from the interface's thread and wakes it when done. Until its folder is done an image counts as not
     read yet, so the button stays greyed (L7-Q27). Closing the window stops it between two folders. If the thread cannot start or ends without an answer, the folders count as not read.
  3. **One image, two spellings:** `add_list` tells images apart by `same_path_key`, as `start_matched_run` does, which refuses the whole run for a path given twice.
     `add_read` still finds the image by the path that was sent.
  4. **Closing the program** (L7-Q44), in the box of `on_exit`: `UnsavedRatings::is_empty` and `lines` count the images not reached. Their line is the last:
     "1 image was not reached when positions were written, and is unchanged." / "{n} images were not reached when positions were
     written, and are unchanged." At most 20 of the other lines are shown, then "… and {k} more", which does not count it, then this line. An image of the run whose write has no answer after the wait:
     "{file}: the position may or may not have been written." instead of its bare name.
  5. **`catalog_rating_known`** asks for a waiting rating of the image, not for any waiting write (`is_pending`), or an image whose position is being written looks as if its
     rating were known.
- **Tests to add:** each point. Point 1: only one of the two marked; the other hidden by a filter in a folder tab; another folder; other case, also `Å`/`å`; a relative folder; RAW+JPEG; three of one name. Point 2, on temporary
  folders with the program's own window in a catalog tab: the partner filtered away and never in the list; a folder that cannot be read; two images of one folder look in it once; the button's text before and after the answer; the window
  closed before it. Point 4: only images not reached; more than 20 lines; a run stopped with Stop before; an image that keeps an older position. Point 5: a position write waiting with the rating
  unread, and a waiting rating.
- **Tests to change:** the last two assertions of `closing_the_program_counts_a_matched_run_that_is_done_but_not_taken` (`metadata.rs`) are turned round, and tests that hold today's bare name for the run's unanswered images; calls of
  `unsaved_list_text` if its parameters change. No other existing test.
- **Not in this task:** the button, the row in Tasks, the pins, "Apply to {n} Marked" (4b-2). Adjust Capture Time keeps its own rule.
- **Rules:** no new dependency. Tests keep to `docs/TESTING.md` §4.8. The change log comes with the button.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from the chain, 4b, and the code of the window, Tasks, the pins and the exit; waits for its cold read |
| 2026-12-24 | Blocked | Cold read (a fresh agent, read only): not ready; ready after corrections and the owner's answers. The reviewer opened the code for each finding below, and they hold. **To correct:** (1) in a catalog tab `tab.files` is only the hits (`catalog_query.rs`: the filter is part of the query), so point 1 does not find a RAW that is hidden by a filter or outside the search; compare `same_path_key(&sidecar_path(path))`, in one pass; (2) Files lacks `src/lib.rs` (the texts' `pub use`) and `docs/glossary.md`; (3) the assertions at the end of `closing_the_program_counts_a_matched_run_that_is_done_but_not_taken` are to be turned round, and `unsaved_list_text` may change; (4) point 8's text is untrue for an image that keeps an older position and for a run stopped with Stop; (5) the text at exit for a write whose outcome is not known, and the reads that wait for the run, are missing; (6) `Loupe` holds the real worker, so the start is a free function that takes `&mut impl MetadataSubmit`, and the frame's own `follow_metadata` sends to the real one; (7) a repaint after a refusal, since the status line is drawn first, and `add_list` compares with `same_path_key`, as the run does; (8) a pin moves to the numbers of the edit; (9) "Stopping…" replaces the progress; the import's `TaskAction::Stop` stops only the import; the notices' texts in `batch_written` are taken out and shared. **Questions for the owner:** the pair rule in catalog tabs; the run stands still while the window is minimised (`App::logic` calls `follow_metadata` only for a folder's delete); progress in the status line, since Tasks is not seen in the preview or with hidden columns; the known limit of the metadata window; the text at exit; the task in two |
| 2026-12-24 | Open | The owner approved the six proposals the same day (L7-Q40–L7-Q45). The task is now the first of two, with the cold read's corrections 1–5 and half of 7 written in; its other points and corrections stand in the chain, 4b-2. That the looking in the folders runs away from the interface's thread is the reviewer's choice: a tab can hold images from very many folders |
