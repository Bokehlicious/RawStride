# T502. Missing in the inspector and the metadata window, and after a failed move or delete — Done

- **Why:** two known limits of T494 and T495 that the owner gave K6c at the sort after K6a
  (2026-12-10, `plans/adr-0018-0025-steps.md`, "Taken up when a step is written"): the metadata
  window and the inspector do not show that an image is Missing; and a move or delete of an image
  whose file is gone fails with "not found" but does not mark it Missing, so its cell stays as it
  was. With the Missing tab (T499) these show more often.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_text.rs` (only if a text is needed), `docs/test-inventory.md`.
- **Model:** Opus — the move and delete answers and the delete's prepare, and T494's `mark_missing`
  beside the safe write's pending state, in `main.rs`.
- **What:**
  1. **The inspector (`main.rs`).** The inspector is drawn in `main.rs` by `draw_inspector_heading`
     (near `:19045`), which has two callers: the grid's right column through `draw_inspector`
     (near `:18955`, called near `:13349`) and the preview's column, `draw_preview_column` (near
     `:10168`). Both get their image from `inspector_subject` (near `:413`), a resolved path, so it
     is matched to the active catalog tab's own entry with `Tabs::matching_file`, as
     `preview_missing` does (near `:3945–3953`); `draw_inspector` gets the answer as a new
     parameter. When that entry is in the tab's `missing` set, a line under the file name shows
     `missing_image_text(file)` ("{file} was not found. It is marked Missing."), in
     `ui.visuals().error_fg_color` (the inspector has no error colour of its own). The rest of the
     inspector shows what it shows today for a file it cannot read. In the compare, the column
     names only the current side, as today; the held side's mark shows on the image (T494).
  2. **The metadata window (`main.rs`).** `MetadataWindow::new` sets `EditorStatus::Idle`. Where
     the window is made, in `open_metadata_window_on` (near `:7699`, reached by M and a
     thumbnail's Metadata… button) and in `leave_metadata_window`'s `WindowLeave::Move` arm (near
     `:7771`, Save and Next and the arrow keys), and in `follow_catalog_metadata_window` (near
     `:4610`, reached from `apply_catalog_answer` when a query answer for the active catalog tab
     moves the open window to another image, for example a search typed with the window open;
     it uses the same `metadata_window_for` as the other two), when the window's image is marked
     Missing in the active catalog tab, its status is set to
     `EditorStatus::Failed(missing_image_text(file))`.
     The check only reads the `missing` set; it does not use `refused_missing`, which clears marks
     of files that came back. A write is refused as T495 made it. Moving to an image that is not
     marked gives `Idle` as today.
  3. **A failed move or delete marks the image (`main.rs`).** As T495 marks a failed write (near
     `:13438–13456`): one `VolumeCache` per poll, `symlink_metadata` of the path, only `NotFound`
     goes on, then `mark_missing(path, &mut volumes)`. `mark_missing` (near `:3806`) already
     passes over a path whose write is pending, tabs that do not list the path and an image
     already marked, so nothing more is needed for those. The places:
     - `follow_moves` (near `:10739–10759`): each `MoveAnswer::Moved` with `result: Err(_)`, its
       `image`, whether or not its id belongs to the running batch;
     - `follow_deletes` (near `:11275–11296`): each `DeleteAnswer::Deleted` with `result: Err(_)`,
       its `image` (a file gone between the prepare and the delete);
     - `delete_prepared` (near `:11392`): each image the prepare refused with
       `DeleteRefusal::Missing` (`plan.refused`, near `:11417–11427`), a file already gone when
       Delete was pressed.

     The answers' paths are resolved (`resolve_paths`), which `mark_missing` matches. The move's
     or delete's own texts in the status line and the Tasks list stay as they are. `MovedBack`
     (an undo) is not marked, also when it fails because the file at the new place is gone: the
     tab lists the old place, and the catalog's change check finds it.
  4. **Texts.** No new text is expected (`missing_image_text` exists). If one is needed, it goes in
     `catalog_text.rs` by `docs/tasks/README.md` rule 13, and the report names it.
- **Edge cases (approved with this text):**
  - a folder tab: nothing changes (its watcher takes a deleted file out of the tab);
  - a batch move of several images, one of them gone: that one is marked, the others move as
    today;
  - a move or delete that fails for another reason (access denied, a full disk): no mark;
  - the catalog off: the tab is marked and nothing is written, as T494 does.
- **Tests to add (`main.rs`, through the shell's tests as T494's and T495's are):**
  - the inspector on a marked image shows "{file} was not found. It is marked Missing.", in the
    grid's column and in the preview's;
  - the metadata window opened with M on a marked image shows the sentence in its status, and
    Save and Next to an image that is not marked clears it;
  - the metadata window open on an image that is not marked, then a catalog query answer (a
    changed search text) that makes a marked image current: the window follows it and shows the
    sentence in its status;
  - Move to Picked (P) of an image deleted after the query: the move fails as today, the image is
    marked, and the catalog stores Missing;
  - Delete of an image deleted after the query (refused at the prepare): the image is marked, and
    the catalog stores Missing;
  - a delete answer that fails with the file gone after the prepare (a made-up answer if the
    shell's tests cannot time it): marked;
  - a batch Move to Picked with one deleted image: that one marked, the other moved;
  - a move that fails while the file exists (a made-up failed answer): no mark.
- **Not in this task:** the Missing tab (T499); Remove from Catalog… (T501); the Offline mark
  (K6d).
- **Known limits, removed from `known-limits.md` by the reviewer at Done:** "the metadata window
  and the inspector do not show the mark" (T494), and the step plan's K6c item under "Taken up
  when a step is written" is removed when K6c is done.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from the step plan's K6c leftovers (owner, at the sort after K6a, 2026-12-10); waits for T501, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: the inspector's two callers and its subject matched with `matching_file`; the error colour named (`error_fg_color`); the metadata window's two places named, with a check that only reads; the move and delete answers' places named (`follow_moves`, `follow_deletes`); a file already gone at Delete is refused at the prepare (`DeleteRefusal::Missing`), so `delete_prepared` marks it too; `mark_missing` already skips pending, unlisted and marked paths; moves are to Picked and Rejected, so the tests use P; the compare's held side named |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T501 |
| 2026-12-10 | Open | T501 is Done |
| 2026-12-10 | Ready for review | Added Missing to both inspector columns and the metadata window, and marked missing files after failed moves and deletes. Seven new shell tests passed. `tools/check.ps1`: all checks OK (3962 passed, 138 ignored, 0 failed). `Mode: ordinary`; `PW_TESTDATA: set`; `At start: Tested state: HEAD 5a57d961201846d2b6909109ce0f4dea304dbd90`; `Tested state: files 49c1e5e62cae8308e595a818e9c85b352aeaf8d9091ac341bec886867e94adf5`; `At end: Tested state: HEAD 5a57d961201846d2b6909109ce0f4dea304dbd90`; `Tested state: files 49c1e5e62cae8308e595a818e9c85b352aeaf8d9091ac341bec886867e94adf5`; `Tested state: unchanged during the run` |
| 2026-12-10 | Open | Review: points 1–4 and the seven tests as written; the reviewer's `check.ps1` all OK (3962 passed, 138 ignored, 0 failed; no clippy warnings; same `files` state). Sent back (owner, 2026-12-10): the text missed a third place where the metadata window is made, `follow_catalog_metadata_window` (a catalog query answer moves the open window), which still gives `Idle` on a marked image; point 2 and a test added for it. The rest of the uncommitted change stays and is kept. Noted for Done, to `known-limits.md`: `delete_prepared` returns before the mark when the tab changed during the prepare, so a file already gone is not marked then (the catalog's change check finds it) |
| 2026-12-10 | Ready for review | The open metadata window now uses the shared Missing status when a catalog query moves it to another image. The new shell test changes the search, applies the catalog reply, and verifies the Missing status. `tools/check.ps1`: all checks OK (3963 passed, 138 ignored, 0 failed). `Mode: ordinary`; `PW_TESTDATA: set`; `At start: Tested state: HEAD 5a57d961201846d2b6909109ce0f4dea304dbd90`; `Tested state: files 6906d41f7dd1e52bda74f1d6f71b07f9307587b832970bd1105c75e0d8809925`; `At end: Tested state: HEAD 5a57d961201846d2b6909109ce0f4dea304dbd90`; `Tested state: files 6906d41f7dd1e52bda74f1d6f71b07f9307587b832970bd1105c75e0d8809925`; `Tested state: unchanged during the run` |
| 2026-12-10 | Done | Second review: `follow_catalog_metadata_window` uses `metadata_window_for`; the new test changes the search with the window open and sees the Missing sentence. The reviewer's `check.ps1` all OK (3963 passed, 138 ignored, 0 failed; no clippy warnings; `files 6906d41f…`, unchanged during the run). Leftovers: the tab change during the delete's prepare to `known-limits.md` (catalog, "Rating, moving and deleting"); the plan's K6c item under "Taken up when a step is written" removed (the inspector/metadata-window limit was not in `known-limits.md`). Change-log line under Added. K6c done, awaiting the owner's hand check |
