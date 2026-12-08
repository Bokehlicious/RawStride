# T481. Catalog search: moves, deletes and writes in a catalog tab (ADR 0030 K5i) — Done

- **Why:** ADR 0030 K-Q55 and K-Q64 (decided by the owner 2026-12-07, §5.5): everything a folder
  tab does works in a catalog tab. Ratings and writes refilter as in a folder tab; Move to Picked,
  the reject move and Delete take the image out of the list; batches may span folders. The
  window's move, delete, capture-time and compare flows were written for one folder per tab and
  find their tab again by its folder, which a catalog tab does not have. Ninth task of the chain:
  T471 → … → T477 → **T481** → T478 → T479.
- **Crates:** `rawstride` (binary). **Files:**
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/src/tabs.rs`: `for_filter_path` takes T475 point 8's match rule in place of
    plain equality (point 5), and a way to reach a catalog tab that is not active, so
    `note_written` reaches every catalog tab listing the path (point 4);
  - `tools/check.ps1`: the new Recycle Bin test added to the `-Ignored` run's skip list
    (`docs/TESTING.md` §5);
  - `docs/test-inventory.md`.
- **Model:** Opus — concurrency and state machines (the move and delete answers, the delete
  steps), and its cold read found contradictions with the code.
- **What:**
  1. **A tab found again** (`main.rs`): where a flow keeps a tab's folder to find its tab again,
     it also keeps the tab's `CatalogSearch::id` (T475) and compares both, so another catalog tab
     (both `folder: None`) is never taken for it: `delete_tab_active` (and the confirmation and
     `delete_prepared`, which use it), with a new field beside `delete_folder` set where it is set
     (`delete_images` and its sibling) and cleared in `delete_idle`; the capture-time window's
     `CaptureDialog` and `tab_matches`; and `CompareOpen`, checked in `follow_compare`.
     `delete_images` no longer returns early for a catalog tab. (`anchor_from_note` compares
     folders too but runs only from a folder's relist; it stays.)
  2. **Moves** (K-Q64): in `batch_done`, every catalog tab drops the moved images' source paths
     (`moved.from`, partners and sidecars included; T475's `drop_from_catalog_tabs`); in
     `undo_done`, the paths the files left (`moved.to`). A file moved back is not added to a
     catalog tab: it shows after F5 (K-Q64, a known limit). `drop_from_catalog_tabs` gets
     `ratings_ready` and `rating_of` as `replace_tab_files` passes them. When the active tab lost a
     file, `active_reordered()` runs and `capture_read_arrived` is set, as `replace_tab_files` does
     for a folder tab, so the thumbnails, the view cores and an open capture-time window follow.
     A query answered after a move or delete (sent before it, or before the writer thread has
     updated the catalog) may list a moved or deleted file again; it is left as a known limit
     (it goes at F5; such a file shows as unreadable meanwhile).
  3. **Deletes** (K-Q64): in `deletes_done`, every catalog tab drops `result.files` (it already
     holds the files of a delete that failed part-way), with `active_reordered()` as above.
     `command_enabled` enables `Command::DeleteToRecycleBin` in a catalog tab with a current
     image. `Command::DeleteRejected` stays greyed in a catalog tab (owner, 2026-12-07): it
     deletes every rejected image of the tab's whole list, which in a catalog tab would be hits
     across many folders and disks; K-Q64 names Delete, not Delete Rejected; the same is reached
     by the star filter Rejected, all marked, and Delete.
  4. **Ratings, labels and turns** (K-Q55): a rating key works as in a folder tab (`rated` drops an
     image that stops matching the star and label filter at once). In the `take_written` loop,
     every succeeded answer (`WriteAnswer` holds only `path` and `succeeded`, so no write kind is
     told apart and `metadata.rs` is not changed) whose path is a file of the **active** tab,
     folder or catalog, updates the `known` value of that path in **every** catalog tab that lists
     it (`CatalogSearch::note_written` with the tab's own path, found by T475 point 8's match
     rule; the values are the metadata cache's shown rating and turn, valid only for the active
     tab's files). An answer that comes after the user left that tab changes nothing; catalog
     tabs listing the file show the catalog's value until F5 (a known limit).
  5. **Checked by tests (changed only for the path case below):** RawStride's written list
     reaches a catalog tab (`forget_iptc` for every tab listing the path, the IPTC read of the
     active tab, a refilter
     that drops an image whose new text no longer matches); Move to Picked, the reject move, Apply
     to All Marked and a template take absolute paths and work over several folders. A batch
     from a catalog tab is held by the same limits as one from a folder tab (the worker's queue
     of 8 requests and the batch's in-flight limit, `metadata.rs`); each written file reaches
     K4's follow as from a folder tab, one per answer, so a batch over many folders adds no more
     to K4's queue per image than a folder tab's. Where a path is matched (the written list,
     `forget_iptc`, `note_written`), a catalog path built from the stored folder may differ in
     case from the form the write gives; T475 point 8's match rule is used, not plain equality,
     where plain equality is used today.
- **Tests to add** (`main.rs`, `#[cfg(windows)]`, the catalog `Loupe` of T480's tests; the images
  real files in two catalog folders, as the K4 tests make them; each through the key, the menu or
  the click, `docs/tasks/reviewing.md` §6, "Limits and interface tests"):
  - a rating key under the star filter "3 or more" on a 3-star image drops it from the list; after
    the write's answer (waited for before the tab is left), the tab, left and made active again,
    shows the new rating (its `known` value); a second catalog tab listing the same image shows
    it too;
  - a title written in the metadata window so it no longer matches the search: after the write's
    answer and the IPTC read, the image leaves the list;
  - Move to Picked on a marked image of each folder: both leave the list, both moves are done and
    the grid draws one cell fewer per image; Undo Move: the files are back on disk and not in the
    list;
  - a catalog tab whose search finds a file in `_picked`: Undo Move of that move drops it from
    the list (`moved.to`);
  - Delete on the current image of a RAW+JPEG pair: it leaves the list and both files are in the
    Recycle Bin; Delete Rejected chosen from the menu in a catalog tab opens no confirmation;
  - two catalog tabs: a delete confirmed in one does not act on the other; the capture-time
    window and Compare, opened in one, close when it is closed and another catalog tab takes its
    index;
  - Apply to All Marked over images of two folders writes both;
  - a catalog folder stored in other case than the folder tab opens it (`D:\Foto` and
    `D:\foto`): a title and a rating written from the folder tab reach the catalog tab's IPTC
    values and its `known` rating.
- **Not in this task:** the value lists (T478); the offline mark and Locate Folder (K6). Limits for
  `known-limits.md` at Done: a file moved back by Undo Move shows in a catalog tab only after F5;
  Delete Rejected is not offered in a catalog tab; a rating or turn answer that comes after the
  user left the tab it was written from shows in catalog tabs only after F5; a search answered
  just after a move or delete may list the moved or deleted file until F5.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No new user-visible text. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Split from T477 at its cold read (2026-12-07): the moves, deletes, writes and batches. From that cold read: `delete_images`, `delete_tab_active` and `delete_prepared` named (enabling the command alone did nothing); the follow-up in `deletes_done` (not `follow_deletes`), whose `result.files` already holds a part-way delete's files; `moved.to` for a move back; `active_reordered()` when the active tab lost files; the capture-time window and Compare find their tab by `CatalogSearch::id` too; `note_written` only for the active tab. Waits for T477 |
| 2026-12-07 | Blocked | Cold read: `WriteAnswer` has no write kind, so every succeeded write; `note_written` for every catalog tab listing the path when the write's path is in the active tab (folder or catalog), not only the active catalog tab; a query answered after a move or delete made a known limit; the delete tab's id field beside `delete_folder`, cleared in `delete_idle`; `follow_compare` named; `capture_read_arrived` set; `ratings_ready` / `rating_of` passed as `replace_tab_files` does; tests added for `moved.to`, a second catalog tab's rating, the capture window and Compare after a close, the grid's cells; Delete Rejected tested through the menu; Model reason names its rule |
| 2026-12-07 | Blocked | Before Open, the reviewer answers the write chain's check question (`reviewing.md` §12 "On Trial", prolonged to K5 by the owner 2026-12-07) here: what reads the file again after a move, delete or write; images of a tab not shown; the batch's cost in the worker's queue and its limit |
| 2026-12-08 | Open | T477 done. The write chain's check question (`reviewing.md` §12), answered against the code after T480 and T477: (1) *What reads the file again.* After a write: the metadata cache for the active tab as in a folder tab; the IPTC filter values of every tab listing the path through `forget_iptc`, which also re-reads a catalog tab's known entry (`TabValues::forget_iptc` ignores `known`; its Exif stays the catalog's); a catalog tab's known rating and turn through `note_written` (point 4); the catalog through K4's follow. After a move or delete: every catalog tab through `drop_from_catalog_tabs`; the active tab's thumbnails, view cores and capture-time window through `active_reordered` and `capture_read_arrived`; Compare through `follow_compare`; folder tabs on the images' source folders through `batch_done`'s `replace_tab_files`, which takes each moved image's own folder (`image_folders`), so a batch over many folders reaches each of them, and the target folders through `relist_tabs`. Not followed, all known limits already named: a catalog tab's Exif values after a capture-time write (T475), a known value when the answer comes after the tab was left (point 4), a query answered before K4 stored the write or the move (point 2, T480), a file moved back by Undo (point 2). (2) *A tab not shown.* A catalog tab drops moved and deleted paths at once; its IPTC values are read again when it is next made active; its known rating and turn change only while the written file is in the active tab, otherwise it shows the catalog's value until F5. A folder tab not shown reads its files at its next load (`begin_load`), so it shows the written values. (3) *The queue.* Unchanged by a catalog tab: the metadata worker's queue of 8 requests and the batch's in-flight limit (`metadata.rs`), one K4 follow per answer, the move worker as from a folder tab; the query thread runs one query at a time (T480). New cost on the window thread: `drop_from_catalog_tabs` per answer over every catalog tab, measured with T479's 250,000 hits if it shows. Result: nothing the task lacks; no change to its text |
| 2026-12-08 | Open | The agent asked before starting (README rule 2); the reviewer added two files to the list: `tabs.rs` (`Tabs::for_filter_path` compares with plain equality, and `Tabs` gives mutable access only to the active tab and to folder tabs, so points 4 and 5 cannot be done in `main.rs` alone) and `tools/check.ps1` (the Delete test of a RAW+JPEG pair uses the Recycle Bin, so it is ignored and goes on the `-Ignored` run's skip list, `docs/TESTING.md` §5, and is run by hand at the review). The list guessed (`reviewing.md` §8 point 4) |
| 2026-12-08 | Ready for review | Points 1–5 and the tests done, in `main.rs`, `tabs.rs` (`matching_file` with T475's match rule for `for_filter_path` and `note_written`; `catalog_tabs_mut`), `check.ps1` and `test-inventory.md`. Eleven tests in `catalog_window::connected::search`; the Recycle Bin test `deleting_a_catalog_hit_recycles_its_raw_and_jpeg` is ignored, on the skip list, and not run (by hand at the review). Tabs are switched in the tests through Next/Previous Tab (the menu's command), and the delete in the two-tab test is chosen from the Image menu: after Search the Catalog's Enter the search box keeps the keyboard, so Ctrl+Tab and Delete do not reach the window in the test. `.\tools\check.ps1`: fmt, personal data, audit, tests, clippy all OK, 3819 passed, 136 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 4275c9813be6fcac277e8e13feba30acaf8489e5, files 2c95cfa0d54df69ce1f2e7f4a5dbf202ac237be37a56ed39f0a79f6a33ded0fd, unchanged during the run |
| 2026-12-08 | Open | Review: points 1–5 and the eleven tests match the task; the delete, capture-time and Compare tabs are found by folder and `CatalogSearch::id`; moves, undo and deletes drop from every catalog tab with `active_reordered`; `note_written` reaches catalog tabs that are not active. Two of the new tests run with `--nocapture` printed no "Skipped", so they ran. Sent back for two points. (1) `Tabs::matching_file` runs for every file of every tab on each filter-read answer (`apply_filter_answer` → `record_iptc` / `forget_iptc`) and on each succeeded write, and allocates two lower-cased strings for every file whose name differs (nearly every file), where the old code compared paths without allocating; with a large catalog tab open, a folder's filter read pays this per image on the window thread. Compare the names without allocating when both are ASCII (`OsStr::is_ascii`, `eq_ignore_ascii_case`) and lower-case only otherwise, so the match rule is unchanged; in `note_catalog_write`, return at once when no tab has a catalog search. No new test: the case test covers the rule. (2) The ignored test `deleting_a_catalog_hit_recycles_its_raw_and_jpeg` presses Delete right after `open_hits`, where the log above says Delete does not reach the window; choose Delete to Recycle Bin from the Image menu as the two-tab test does. Then `.\tools\check.ps1` again. The reviewer runs the Recycle Bin test by hand at the next review |
| 2026-12-08 | Ready for review | Both points done. (1) `tabs.rs`: `matching_file` compares the file names through a new `same_file_name`: equal names at once; on Windows two ASCII names with `OsStr::eq_ignore_ascii_case`, without allocating; lower-cased strings only when a name is not ASCII, so the match rule is unchanged. `main.rs`: `note_catalog_write` returns at once when no tab has a catalog search. No new test. (2) `deleting_a_catalog_hit_recycles_its_raw_and_jpeg` chooses Delete to Recycle Bin from the Image menu; not run (Recycle Bin, by hand at the review). `.\tools\check.ps1`: fmt, personal data, audit, tests, clippy all OK, no clippy warnings, 3819 passed, 136 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 4275c9813be6fcac277e8e13feba30acaf8489e5, files dac94a98647fd535360d0af5fc6191e21c42a5f00e297632360175ebdf693984, unchanged during the run |
| 2026-12-08 | Done | Second review: both points done (`same_file_name` compares ASCII names without allocating; `note_catalog_write` returns when no tab has a catalog search; the Recycle Bin test chooses Delete from the Image menu). The reviewer's `.\tools\check.ps1`: fmt, personal data, audit, tests, clippy all OK, 3819 passed, 136 ignored, 0 failed, no warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 4275c9813be6fcac277e8e13feba30acaf8489e5, files dac94a98647fd535360d0af5fc6191e21c42a5f00e297632360175ebdf693984, unchanged during the run. Run by hand with the owner's yes: `cargo test --workspace -- --ignored --nocapture deleting_a_catalog_hit_recycles_its_raw_and_jpeg`, 1 passed, no "Skipped". Files outside the first list (`tabs.rs`, `check.ps1`) noted in the Open row of 2026-12-08 (`reviewing.md` §8 point 4). The owner's decision on Delete Rejected is in ADR 0030 §5.5. Leftovers in `known-limits.md`, "The catalog's filter values (ADR 0030 K5)": the four limits of "Not in this task", the per-answer path matching over every tab (taken up at T479's measurement) and the search box keeping the keyboard after Enter (checked at K5's hand check). Next: T478 Open |
