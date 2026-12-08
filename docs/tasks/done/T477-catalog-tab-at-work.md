# T477. Catalog search: each image's folder in a catalog tab, and Go to Folder (ADR 0030 K5h) — Done

- **Why:** ADR 0030 §3.7, K-Q58 and K-Q64 (decided by the owner 2026-12-07, §5.5): a catalog
  tab's images come from many folders, so each cell names its folder, the inspector shows the
  whole path, and a command in the right-click menu opens the image's folder in a folder tab.
  Eighth task of the chain: T471 → … → T480 → **T477** → T481 → T478 → T479.
- **Crates:** `rawstride` (library and binary). **Files:**
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/src/shell.rs` (the right-click menu's entries);
  - `crates/rawstride/src/shell_text.rs` (`command_text`);
  - `crates/rawstride/src/inspector_text.rs` (the Folder row's label);
  - `docs/glossary.md`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the cell's layout, the inspector in two views and the menu in two views.
- **What:**
  1. **The cell** (`paint_cell` in `main.rs`, where the file name is drawn): in a catalog tab the
     cell's label area is two rows of `GRID_LABEL_HEIGHT`: the existing row (stars, the label's
     pill, the edit marks, the file name) unchanged, and under it the folder's label from
     `CatalogSearch::labels` (T475) in `ui.visuals().weak_text_color()`, clipped to the cell as
     the file name is (`with_clip_rect`), never inside the pill. The grid's row height and
     `visible_range` use the taller label in a catalog tab; a folder tab's cells do not change.
     At the smallest thumbnail size (`MIN_THUMBNAIL_SIZE`) the line is drawn the same way.
  2. **The inspector** (`draw_inspector`, and the preview's own right column,
     `draw_preview_column`'s Info): in a catalog tab, under the file name's heading and above the
     sections, a row with the label `inspector_text(InspectorText::Folder)` (`Folder`, a new
     variant, not a property) and the image's whole folder path, shown also while the Exif values
     load or fail. `draw_inspector` gets the folder as a parameter (`Some` only in a catalog tab).
     A folder tab's inspector does not change.
  3. **Go to Folder** (`shell.rs`, `shell_text.rs`, `main.rs`): `Command::GoToFolder`, named
     **Go to Folder** by `command_text` (K-Q64's "Open Folder", checked against the glossary:
     File ▸ Open Folder… already opens the folder dialog). `image_context_entries` gets whether
     the tab is a catalog tab and lists it only then, in the grid's cell menu and the preview's
     image menu alike. It opens the image's folder with `Tabs::open_new` (which reuses a tab
     already open on that folder, and then, as opening a folder from the library does, resets
     that tab's filter and marking; the owner chose the reuse over K-Q64's "a new folder tab",
     2026-12-07), makes the image current, shows the grid and loads the tab.
     Add the name to `docs/glossary.md`.
  4. **No edit marks and no hidden exports** (owner, 2026-12-07): in a catalog tab `paint_cell`
     draws no edit marks and does not call `image_edits` (which reads each folder's editor files
     on the window thread through `editor_files_index`; over many folders a sleeping disk would
     hold the window and the cache would grow without limit), and `update_hidden_exports` stays
     as it is (it returns early without a folder), so exports show beside their originals.
- **Tests to add** (`main.rs`, `#[cfg(windows)]`, the catalog `Loupe` of T480's tests; each through
  the click or the menu, `docs/tasks/reviewing.md` §6, "Limits and interface tests"):
  - a catalog tab over two folders with the same name in different parents: the cells' folder
    labels differ (from `CatalogSearch::labels`) and a folder tab's cell has one label row;
  - the inspector's `Folder` row is the whole path, in the grid and in the preview, also before
    the Exif values have come;
  - Go to Folder is in the cell's menu of a catalog tab and not of a folder tab; chosen, it opens a
    folder tab on the image's folder with that image current, and the catalog tab stays open;
  - `shell.rs`: `image_context_entries` with and without a catalog tab;
  - a catalog tab with an image whose folder has an editor file for it: the cell draws no edit
    mark and the editor files are not read (no entry in `editor_files_index` for that folder).
- **Not in this task:** the writes, moves and deletes in a catalog tab (T481); the value lists
  (T478). Limits for `known-limits.md` at Done: the filmstrip's names (no folder line there); a
  catalog tab shows no edit marks and does not hide exports.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. Every text from `inspector_text.rs` or `command_text`
  (`docs/tasks/README.md` rule 13). `docs/tasks/README.md` rules 1–13. A test that seems wrong:
  stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T476 |
| 2026-12-07 | Blocked | Cold read: the task was too big and is split: this task is the display and Go to Folder; the moves, deletes, writes and batches are T481. Changed here: the cell is painted in `paint_cell` (not `grid.rs`), clipped not elided; the second row, its colour and its place below the pill fixed; the Folder row above the sections (the Info section holds only Exif rows) with its own `InspectorText` label, also in the preview's column; `command_text` and `image_context_entries` (with a catalog flag) in grid and preview; the reset of a reused folder tab stated. Now waits for T480 |
| 2026-12-08 | Open | T480 done: `SearchWindow` in `main.rs`' catalog window tests (`tests::reload_folder::catalog_window::connected::search`) builds a catalog `Loupe` with three images and has `open_from_folder`, `type_search`, `finish_delay`, `wait_for_reply` and `draw_frame`; answers of the active tab wait in `catalog_query_deferred` (one per tab) while `catalog_answer_held`; Search the Catalog is reached from the contact sheet only (ADR 0030 K-Q52, 2026-12-08) |
| 2026-12-08 | Ready for review | Catalog thumbnails show the folder label and both inspectors show the full folder path. Go to Folder opens or reuses the folder tab at the current image. Catalog thumbnails skip edit marks and their editor-file reads. The reviewer approved changing only the test call in `keymap.rs` to `image_context_entries(true, true)` because the menu now takes a catalog flag and the existing default-key check needs to include catalog entries. The `checked > 40` assertion is unchanged. The ordinary check passed with 3809 passed, 135 ignored and 0 failed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 1dfd00812ada6f8f8f1fde0154f23361d42aa8bf`<br>`Tested state: files de6f97ff943c828ffdbac32e54de9aff9fe9023ec8c0e3d9b1d7f3bfc6187205`<br>`Tested state: unchanged during the run` |
| 2026-12-08 | Done | Review: every point of What and every test of Tests to add found. A folder tab's cell keeps its geometry (the label row starts where the image ends, as before); a catalog tab's row height (`grid_row_height`) is used by the layout, `visible_range`, the scroll anchor, the grid note and the arrow keys' page, while the column count stays on the thumbnail width. Go to Folder goes through `open_with_mode` (the file's folder, `open_new`, the grid) and is greyed without a current image. Beyond the task, kept: the filmstrip of a catalog tab also draws no edit marks and reads no editor files (point 4's reason holds there). File outside the list: `keymap.rs` (one test call, `image_context_entries(true, true)`), approved by the reviewer; noted. The reviewer's `check.ps1` all OK (3809 passed, 135 ignored, 0 failed; no clippy warnings; the five new tests ran; same `files` state as the agent's run). One crate, so no extra code review (`reviewing.md` §8). No new owner decision (the reuse and the edit marks are in ADR 0030 §5.5, 2026-12-07). Leftovers: the two limits of Not in this task are in `known-limits.md` (K5). Change log: one line under Added. T481 stays Blocked until the reviewer has answered the write chain's check question in its log |
