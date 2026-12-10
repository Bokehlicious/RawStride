# T503. The library's Catalog section in the library's own row style — Done

- **Why:** at K6c's hand check (2026-12-10) the owner saw that the Catalog section (T500) does not
  follow the rest of the interface. Its rows are egui's `selectable_label`: egui's rounded blue
  selection around the text only, hover and click on the text only, no icons and egui's own row
  height. The Folders, Favourites and Recent sections draw their own rows: RawStride's selection
  and hover colours across the whole row, the whole row clickable, a folder's or drive's icon before
  the name, a fixed row height. The owner approved drawing the catalog's rows as the folder tree's
  (2026-12-10). K6c's hand check goes on when this task is Done.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, two files, the functions to follow named, no design choice left.
- **Looks like:** the folder tree, `draw_tree` (`main.rs` near `:19137`).
- **What:**
  1. **Rows drawn as the folder tree's (`main.rs`).** `draw_catalog_rows` (near `:18876`) draws
     each visible row as `draw_tree` draws a folder row, with the same helpers and no
     `selectable_label`:
     - the rows' width measured first, as `draw_tree`'s inline loop does (near `:19148–19175`)
       with `tree_row_layout`, `tree_row_width` and `icon_and_name_x` (near `:19100–19117`), so
       every row fills the column and the area scrolls sideways for the widest text; every catalog
       row's text x comes from `icon_and_name_x`, also a row without an icon (point 2); each
       row's height is `ui.spacing().interact_size.y`, and rows come from `allocate_space` at the
       full width (the old `push_id`/`horizontal` wrapper goes);
     - one `ui.interact` over the whole row (`Sense::click()`), with the id
       `ui.make_persistent_id(("library-catalog", &row.id))`, made before the triangle's, and the
       triangle (for an expandable row) as its own `ui.interact` at `tree_row_layout`'s place
       with `id.with("triangle")`, as in `draw_tree` (near `:19198` and `:19223`), so Tab goes
       row, then triangle;
     - `paint_folder_row` (near `:19120`) for the selected and hovered fill across the row: hover
       of `row.union(triangle)` for an expandable row, of the row alone otherwise; the text in
       `colours.selection_text` when selected, else `colours.text`; the triangle in
       `selection_text` on the selected row through `draw_tree`'s style swap around
       `paint_default_icon` (near `:19236–19251`);
     - `library_focus_outline` on the row and on the triangle, and the row's `widget_info` as
       `Role::TreeItem` with its text and whether it is selected, as `draw_tree` does.
     What a click does is unchanged: the row's `action` (`OpenCatalog` or `Open`), or
     `ToggleCatalogRow` for a row without one; the triangle toggles. `row.selected(…)` decides
     the selection as today. No right-click menu.
  2. **Icons (`main.rs`).** With `icon_and_name_x` (near `:19111`), `icon_colour` and
     `icon_shapes` (`icons.rs`, unchanged):
     - a `CatalogRowId::Folder` row has `LibraryIcon::Folder`;
     - a `CatalogRowId::Disk` row has `LibraryIcon::FixedDrive` (the catalog does not keep a
       drive's kind, so every disk row has the fixed drive's icon);
     - every other row (All Photos, a year, a month, No Capture Date, Last Import, Missing, Could
       Not Be Read) has no icon, and its text starts at the same x as the text of a row with an
       icon at the same depth (the icon's square and `ICON_GAP` are left empty).
     No icon is dimmed: every catalog row can be clicked.
  3. **Unchanged:** the section's band, its order in the library, the texts (`library_text`,
     `catalog_state_text`, the rows' own texts), the lines shown when the catalog is not open or
     its summary failed, and `TREE_HEIGHT_SHARE`.
- **Tests to add (`main.rs`, through the drawing, as the library's shell tests are):**
  - the selected catalog row (All Photos after a click on it) is filled with the palette's
    `selection` across the whole width of the section's scroll area, and its text is painted in
    `selection_text`;
  - a click in a catalog row right of its text (inside the row, outside the text's rectangle)
    opens its tab;
  - a disk row and a folder row paint their icon's shapes inside `icon_and_name_x`'s square
    before the text (told from the triangle by place); the All Photos row paints none there, and
    its text starts at the same x as the disk row's text (both at depth 0);
  - a catalog row and a row of the Folders section have the same height: the test gives the
    library a folder tree with one drive (`FolderTree::from_drives`, `library.rs`, as test data
    only) and compares the hovered fill's height after the pointer is moved over one row of each
    section (or the distance between two rows' text centres in each).
  Existing tests of the Catalog section keep passing unchanged; if one depends on
  `selectable_label`, stop and explain.
- **Not in this task:** a right-click menu on catalog rows; icons of their own for All Photos,
  Last Import, Missing and the other kinds; a drive kind for catalog disks.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from K6c's hand check (owner, 2026-12-10: the Catalog section does not follow the rest of the interface; draw it as the folder tree, the same icons for disks and folders, no icon for the other rows, aligned) |
| 2026-12-10 | Open | Cold read: the width measurement is `draw_tree`'s inline loop, every row's text x from `icon_and_name_x`, `allocate_space` at full width; the row's response before the triangle's (Tab order), `id.with("triangle")`; hover of the row alone without a triangle; the triangle's colour through `draw_tree`'s style swap; test 3 compares All Photos with the disk row (a folder row is never at depth 0); test 4 gives the library a folder tree with one drive. No other file; no existing test depends on `selectable_label` |
| 2026-12-10 | Ready for review | Catalog rows use the folder tree’s drawing style. Four drawing tests added. `tools/check.ps1` all OK. `Mode: ordinary` `PW_TESTDATA: set` `Tested state at start:` `Tested state: HEAD 1a2d45c99bfa37e1e3136b58656b8c1e45705174` `Tested state: files 38cdfb31f81dd0a4d7ecab4dd4b4722f965ccf2bc4d8d4167e648f57b4759fa0` `Tested state at end:` `Tested state: HEAD 1a2d45c99bfa37e1e3136b58656b8c1e45705174` `Tested state: files 38cdfb31f81dd0a4d7ecab4dd4b4722f965ccf2bc4d8d4167e648f57b4759fa0` `Tested state: unchanged during the run` |
| 2026-12-10 | Done | Review: the rows follow `draw_tree` point for point (width loop, `allocate_space` at full width, the row's `interact` before the triangle's, `paint_folder_row`, text and triangle colours, focus outlines, `Role::TreeItem`); disk and folder icons, other rows aligned without one. The triangle's place and painting moved out of `draw_tree` into `tree_triangle` and `paint_tree_triangle`, shared by both, behaviour unchanged (not asked for, accepted: it keeps the two trees alike). The four tests go through the drawing; the full-width test allows 5 px for the scroll area's clip, with a comment. `.\tools\check.ps1` by the reviewer: all OK, no clippy warnings. Leftovers: no right-click menu on catalog rows and the fixed drive's icon for every disk, in `known-limits.md` under "The library's Catalog section". Change log: the Catalog section's line under Added. K6c's hand check goes on (plan row) |
