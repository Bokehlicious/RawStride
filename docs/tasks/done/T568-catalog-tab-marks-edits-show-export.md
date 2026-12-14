# T568. ADR 0030 K8b: the marks, Edits and Shift+R in a catalog tab from the catalog — Done

- **Why:** ADR 0030 K-Q136, K-Q149 (§5.9; owner, 2026-12-13 and 2026-12-14). A catalog tab
  shows the same three marks as a folder tab (edited, exported, export older than the edit; ADR
  0029 §2.3.1), read from the catalog, not from the disk. The inspector's Edits and Shift+R (Show
  Export, P-Q30) use the same links. Today a catalog tab draws no marks (K5's reason: the edit
  files would be read per folder on the window thread), while Edits and Shift+R read the folder
  on the window thread, and `preview_paths` matches every image of the tab against the first
  image's folder. After this task a catalog tab reads no editor names from the disk. The chain:
  T566 → T567 → T568 (this task) → T569 (exports hidden).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the preview's paths and the compare's held side, in the shell's largest file;
  two existing tests change by an owner decision.
- **Looks like:** the folder tab's marks (`paint_edit_marks` through `paint_cell`, in the
  contact sheet and the filmstrip) and its Edits section (`draw_inspector_edits`); nothing new
  is drawn.
- **What:** (find functions by name; line numbers move)
  1. **`image_edits` in a catalog tab.** When the active tab has `catalog`, `image_edits(path)`
     returns, while a profile is active (`profiles_active`), `catalog_matches(name,
     search.links.get(path).map_or(&[][..], Vec::as_slice), &self.settings.external_programs)`
     (T567, which keeps only the links of programs with an active profile), for a connected and
     an offline path alike (K-Q136, K-Q149); a path in `search.missing` (noticed Missing while
     shown, K6a) gets no matches (K-Q140). Add `catalog_matches` to `main.rs`'s `use
     rawstride::{…}`. It never calls
     `editor_files_index` there, so `editor_files` and `editor_files_read` stay as they are. A
     folder tab is not changed.
  2. **The marks.** The contact sheet's `tab.catalog.is_none() &&` and the filmstrip's
     `show_edit_marks` drop the catalog condition: the marks follow `settings.shell.edit_marks`
     and `image_edits`, with the same tooltip (`edit_marks_hover_text`). An offline cell gets its
     marks too.
  3. **The inspector's Edits.** In a catalog tab the Edits section is given `image_edits` of the
     inspector's subject also when it is offline (K-Q149); in a folder tab it stays connected
     only, as today. An offline image is drawn by `draw_image_column_heading`, which returns
     early after the offline note and `draw_offline_catalog_rows`, so `draw_inspector` draws no
     section for it today. After those rows, when `edits` is `Some`, draw the Edits section as
     for a connected image: its band (`BandSection::InspectorEdits`, its open state
     `shell.inspector_edits` and its toggle returned in the same slot of the `[bool; 5]`) and
     `draw_inspector_edits`. The other sections stay out for an offline image.
  4. **Shift+R.** `shown_export` keeps refusing an offline original (no file to show): today
     it does so only because `image_edits` gives nothing for an offline path, so give it its own
     `is_catalog_offline` check first; `preview_paths` keeps its offline skip. In a
     catalog tab `preview_paths` maps each path with its own links (`image_edits` per path, the
     export's path by `export_path(original, &export.relative)` and its time from the link),
     instead of reading the first path's folder; an offline path stays as it is. The status line
     ("Export: …", "No export of this image; the original is shown.") and the compare's held side
     (`refresh_held_export`) work through `shown_export` as in a folder tab. An export that the
     catalog names but the disk no longer has gives the preview's ordinary error (P-Q30).
  5. **Two existing tests change by the owner's decision (K-Q136, K-Q149):**
     `catalog_cells_neither_read_editor_files_nor_paint_edit_marks` asserted that a catalog tab
     draws no marks; it becomes a test that the marks are drawn from stored links while
     `editor_files` stays empty, and that a `.dop` on disk that the catalog does not know draws no
     mark (rename it to say so). `offline_paths_keep_their_positions_and_do_not_open_or_read_their_folder`
     asserts that `preview_paths` reads the connected image's folder (`editor_files.len() == 1`,
     `editor_files_read`); in a catalog tab nothing is read now, so both stay empty. Change only
     those assertions and name both tests in the report.
- **Tests to add** (beside the tests above, with the `SearchWindow` fixture; links and preserved
  names stored with `Change::SetLinks` and `Change::SetPreservedName` (T562) through the
  fixture's `record(i)` and `write_changes`, as the existing catalog tab tests write changes;
  `SearchWindow::with_folders(name, true)` gives images in two folders; files on disk made with
  `std::fs::copy`; the DxO PhotoLab profile on a program in `settings.external_programs`. A test
  export is not a catalog row unless the test needs its value, and no test export is confirmed
  (the P-Q26 test's value names another file), so T569's hiding changes none of these tests):
  - A catalog tab with an image whose stored link has an edit file and an export, with no such
    files on disk: the contact sheet and the filmstrip draw the marks; Edit Marks on Thumbnails
    off, or no profile active: no mark. A link whose edit file is more than 60 s newer than its
    export draws the warning mark.
  - An export whose preserved name names another file (`IMG_9.ARW`): the original gets no export
    mark and no export line in Edits (P-Q26).
  - Edits for a connected image and for an offline one list the stored program, files and times
    (for the offline one after its catalog rows, its band toggled like a connected image's).
  - A link stored for a program renamed in the settings since: no mark and no Edits line.
  - An image noticed Missing while shown (in `search.missing`): no mark.
  - Shift+R in a catalog tab whose two images lie in different folders, each with its own export
    on disk: each preview shows its own export (the shown path is the export's), stepping keeps
    Show Export on; an image without a link says "No export of this image; the original is
    shown."; `editor_files` stays empty throughout.
- **Not in this task:** hiding the export (T569); the thumbnail (K8c).
- **Rules:** `AGENTS.md`; `README.md` (rule 14: nothing new is drawn). No new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for the cold reads, the chain review and T567) |
| 2026-12-14 | Blocked | Cold read: `main.rs` is enough; every `image_edits` caller passes a path of the active tab (a compare closes when the tab changes); View ▸ Edit Marks on Thumbnails and Show Export are enabled in a catalog tab, Shift+R acts in the preview. Corrected: the offline inspector returns early in `draw_image_column_heading`, so point 3 says where Edits goes for an offline image; `shown_export` gets its own offline check. Added: only links of programs that still have an active profile (by name) count; the fixture's helpers (`record`, `write_changes`, `with_folders`); an export carrying a value is a hit until T569. In the existing tests only the assertions named change (`offline_paths_…`: the `editor_files` asserts; `catalog_cells_…`: the no-mark asserts, the Go to Folder half stays) |
| 2026-12-14 | Open | T567 is Done |
| 2026-12-14 | Ready for review | Catalog thumbnails, the inspector and Shift+R use the stored editor links. Added six tests. Changed `catalog_cells_neither_read_editor_files_nor_paint_edit_marks` (renamed to `catalog_cells_paint_stored_edit_marks_without_reading_disk_only_edits`), `offline_paths_keep_their_positions_and_do_not_open_or_read_their_folder` and `both_columns_show_catalog_rows_instead_of_waiting_for_offline_files`. The latter follows the owner's K-Q149 and P-Q24 decision: with an active profile and no links, the offline inspector shows EDITS and “No edit file or export found.” No active profile gives no band. The preview column has no Edits section. All check steps OK, 4441 passed, 144 ignored, 0 failed. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 95c981bab9311756e3c50e8f157a6c9e7d7e862d`, `Tested state: files 005c30602ac00cb324acce0b483963a7d8d17ac1138e2209c143aef19c10277c`, `Tested state: unchanged during the run`. |
| 2026-12-14 | Done | Review: the diff matches every point and test of the task; only the named files changed; no findings. A third existing test changed, which the task had missed: `both_columns_show_catalog_rows_instead_of_waiting_for_offline_files` asserted no EDITS for an offline image. The agent asked; the reviewer answered from K-Q149 and P-Q24 (while a profile is active, an offline image without links shows EDITS with "No edit file or export found."). Its "No edits" was a text the program never shows, now the real one. The reviewer's `check.ps1` all OK (4,441 passed, 144 ignored, 0 failed; no clippy warnings). No extra code review (one crate, one code file). Where the leftover went: an edit or export made while the tab is open shows only after the next check and query, in T569's known limits for Done |
