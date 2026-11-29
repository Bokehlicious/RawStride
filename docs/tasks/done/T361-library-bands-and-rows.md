# T361. ADR 0017 U17: the library's section bands and tree rows — Done

- **Why:** ADR 0017 §6.7, U17-Q1–U17-Q3 (approved by the owner 2026-11-28; U17-Q4–U17-Q7 wait
  for this task's hand check). The left column's sections (Folders, Favourites, Recent, Tasks) are
  egui's plain collapsing headings, and the tree's highlight covers only the folder's name, so the
  column looks open and loose. This task gives each section a band of its own with a "…" menu,
  and the tree and the two folder lists rows of the column's whole width. **No icons** and no new
  tree roots yet (U17-Q3 as amended by the owner; the tree starts at the drives, U4-Q2). Waits for
  T360 (U16 first; both change the look, one hand check at a time).
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-loupe/src/main.rs`: `column_note` (about line 13940), `LibrarySection` and
    `LibraryAction` (about line 13946), `TREE_INDENT`, `TREE_HEIGHT_SHARE`, `LIST_HEIGHT_SHARE`
    (about line 13968); `draw_library` (about line 13979: three `egui::CollapsingHeader`s, the
    small Refresh button inside Folders with `refresh_hover`, Clear Recent Folders only on
    right-click of Recent's header); `draw_tasks` (about line 14064, the Tasks heading,
    `TaskAction::ToggleSection`); `draw_tree` (about line 14173: `paint_default_icon` for the
    triangle, a `selectable_label` for the name, weak text for a folder that cannot be expanded
    and for a failed read, the right-click menu Add to Favourites); `draw_folder_list` (after
    it: entries as `selectable_label`, a missing one weak with the hover text Folder not found,
    the right-click menus); `library_action` (about line 10000) and `task_action`, where the
    toggles and Refresh are done; the call of `draw_library` (about line 10098; `refresh_hover_text` about line 10087); the
    central key loop's `egui_wants_keyboard_input` (about line 10487), and the fixed keys Enter
    and Space for Open Preview (`keymap.rs` about line 714); the accent focus outline (about line
    9822).
  - `crates/pw-loupe/src/shell.rs`: `ColumnState` (about line 137) and `Palette`.
  - `crates/pw-loupe/src/library_text.rs`: `LibraryText` (Folders, Favourites, Recent, Refresh,
    ClearRecent, …) and `refresh_hover_text`.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/library_text.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12),
  and this task's own file (status and log).
- **Model:** Opus — custom rows in `main.rs` with their own click areas, focus and scrolling.
- **What:**
  1. **The band** (U17-Q1): one function in `main.rs` draws a section's band, used by
     `draw_library` (Folders, Favourites, Recent) and `draw_tasks` (Tasks) in place of
     `egui::CollapsingHeader`. The band is the column's full width, one row high
     (`interact_size.y` + 4 points), filled with the palette's `extreme` (darker than the column
     in the dark theme, lighter in the light theme; "text in a field" already holds it to WCAG
     AA). At its left the section's name, drawn in capitals (`to_uppercase()` of the glossary's
     text, which stays "Folders" and so on) in small text, in the text colour. At its right
     **"−"** when the section is open and **"+"** when it is closed. A click anywhere on the band
     but its "…" toggles the section, through the existing `ToggleSection` actions. While the
     pointer is over the band, a 3-point strip in the accent colour at its left edge ("accent in a
     field" already holds it to the non-text contrast). The band is focusable; Enter or Space on
     it toggles. Under an open band the section's content follows with no extra gap; between a
     section's content and the next band, the usual row spacing.
  2. **The "…" menu** (U17-Q2): the bands of Folders and Recent get a **"…"** button left of
     "−"/"+"; Favourites and Tasks get none. Folders' menu holds **Refresh** (with today's hover
     text from `refresh_hover_text`), Recent's **Clear Recent Folders**. A right-click on these two
     bands opens the same menu. The small Refresh button inside Folders goes. Which section has
     which items comes from a pure function, so it is tested without a window (point 7).
  3. **Texts** (rule 13): `LibraryText` gains `Expand` ("+"), `Collapse` ("−", U+2212) and
     `More` ("…", U+2026), in `library_text`, with tests. They are symbols, not words: the
     glossary names them in the library's row.
  4. **The tree's rows** (U17-Q3): `draw_tree` draws each row as one rectangle of the column's
     whole width (or the row's own width when the name is longer, so the tree's horizontal scroll
     stays) and one fixed height (`interact_size.y`), with no gap between rows. In it: the indent
     (`depth × TREE_INDENT`), the triangle (`paint_default_icon` in a square of
     `icon_width`) when the folder can be expanded, then the name. **No icon.** The pointer over a
     row fills it with the palette's `hovered`; the active tab's folder (U4-Q5) fills it with
     `selection` and draws the name in `selection_text`. A click on the triangle's square expands
     or collapses (`LibraryAction::Toggle`), a click on the rest of the row opens the folder
     (`LibraryAction::Open`); the right-click menu (Add to Favourites) is on the whole row. A row
     is focusable, draws the focus outline when focused, and Enter or Space opens it; it reports
     itself to screen readers as a selectable item with its name (`widget_info`). A folder that
     cannot be expanded and a failed read keep their weak text and their indent, without a
     triangle, without hover fill and without a click, as today. The pure part (where the
     triangle's square and the name start for a depth and an indent, and the row's width for a
     column width and a name width) is a function tested without a window.
  5. **Favourites and Recent** (U17-Q3): `draw_folder_list` draws its entries with the same row
     (no triangle, the name at the left edge plus the indent of depth 0), the hover fill, the full
     path as hover text and today's right-click menus. A missing folder stays weak, with the hover
     text Folder not found, without hover fill and not opened. Neither list highlights a row as
     active (as today).
  6. **Glossary:** the row Folders, Favourites, Recent (about line 144) names the band's symbols
     "+", "−" and "…"; the rows of Clear Recent Folders and Refresh (about lines 145–146) say they
     are on the band's "…" menu. Named in the report.
  7. **Details** (from the cold read, decided by the reviewer):
     - **Types:** a new `enum BandSection { Folders, Favourites, Recent, Tasks }` and
       `enum BandItem { Refresh, ClearRecent }` in `main.rs`; `fn band_menu(BandSection) ->
       &'static [BandItem]`. The band function takes the section, its `ColumnState`, its title
       and the Refresh hover text, and returns `{ toggled: bool, item: Option<BandItem> }`;
       `draw_library` maps it to `LibraryAction::ToggleSection`, `Refresh` and `ClearRecent`,
       `draw_tasks` to `TaskAction::ToggleSection`. `LibrarySection` is unchanged.
     - **Colours:** from `palette(shell.theme)` (as about line 9834), not `ui.visuals()`.
     - **The band's parts:** the band is allocated first with `Sense::click()`; "…" and "−"/"+"
       are drawn inside its rect at the right ("…" as its own `ui.interact` with
       `Sense::click()`, registered after the band, so it wins its clicks). The right-click menu
       is `context_menu` on the whole band.
     - **The triangle** stays its own Tab stop, as today (`Sense::click()`, registered after the
       row, an id from the folder's path), so a keyboard user can still expand. Row ids come
       from the folder's path, not from the row's index. The row's hover fill shows while the
       pointer is over the row or its triangle; the active row keeps `selection` when hovered.
     - **Focus outline:** a focused band, row, triangle or "…" gets a 1.5-point accent stroke,
       `StrokeKind::Inside`, as the filter button's (about line 9822).
     - **Enter and Space:** while a band, a row, a triangle or a "…" of the column has keyboard
       focus, the central key loop does not take Enter and Space (so they do not also open the
       preview); one flag set while drawing the column, read where `egui_wants_keyboard_input`
       is.
     - **Screen readers:** a tree row reports `WidgetInfo::selected(egui::Role::TreeItem, …)`, a
       list row `egui::Role::ListItem`, the band `egui::Role::Button` with its section's name.
     - **Row width in the tree:** every row has the width of the widest visible row (the names
       measured before drawing) or the column's, whichever is larger, so hover and selection
       fills line up when scrolled sideways.
     - **Long names in Favourites and Recent** (vertical scroll only): cut with "…"
       (`egui::Label::truncate`) on the one row height; the hover text keeps the full path (rule
       13: the area does not assume a width, the name is never lost).
     - **Spacing:** `item_spacing.y` 0 inside the tree and the lists; 2 points between a closed
       band and the next; the `PANEL_ROW_SPACING * 2.0` before Tasks (about line 10106) stays.
     - **Pure functions** (tested): `band_title(&str) -> String` (capitals), `band_symbol
       (ColumnState) -> LibraryText`, `band_menu`, and `tree_row_layout(depth, indent,
       triangle_width) -> (triangle_x, name_x)`, where a row that cannot be expanded has its name
       at the same `name_x`, and `tree_row_width(column_width, widest_row) -> f32`.
- **Tests to add:** `library_text.rs`: the three symbols in `every_fixed_text_of_the_library`
  (about line 107). `main.rs`: `band_menu` for the four `BandSection`s (Folders: Refresh; Recent:
  Clear Recent Folders; Favourites and Tasks: none); `band_symbol` for Open and Collapsed;
  `band_title` for the four section names; `tree_row_layout` for depth 0, 1 and 3, expandable or
  not; `tree_row_width` when the widest row is narrower and wider than the column. The look is the owner's hand
  check.
- **Not in this task:** icons (U17-Q5), the tree's new top level (U17-Q4) and the Windows features
  (U17-Q6), all waiting for this task's hand check; the Settings window (T360); what any library
  action does; `settings.txt` (the sections' open state is kept as today).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added after U17-Q1–U17-Q3 (owner, 2026-11-28); waits for its cold read and for T360 |
| 2026-11-28 | Blocked | Cold read: `band_menu(LibrarySection)` could not cover Tasks, so a `BandSection` and the band's result type are named; decided by the reviewer (point 7): colours from `palette`, the band's "…" and right-click, the triangle kept as its own Tab stop, ids from paths, a focus outline, Enter and Space kept from the central key loop while the column has focus, screen-reader roles, rows as wide as the widest, long list names cut with the path as hover text, spacing, and the pure functions named; glossary rows 144–146; the glyphs "−" and "…" are in both bundled fonts. Waits for T360 |
| 2026-11-28 | Open | T360 done and hand-checked (2026-11-28), so this task is unblocked. T360 moved `main.rs`'s lines after about line 11360 about 65 lines down: `column_note` is now about line 14005 and the other "about" lines past it move the same way |
| 2026-11-28 | Ready for review | Added the four section bands, their menus and full-width folder rows with keyboard focus. Added five unit tests and checked the three symbols in the fixed text test. Updated the glossary and test inventory. Workspace checks passed with 3009 tests passed and 116 ignored. The owner's hand check remains. |
| 2026-11-28 | Done | Reviewed: points 1–7 as written (bands with "−"/"+" and "…" from `band_menu`, Refresh moved to the Folders band, tree and list rows of the full width with ids from paths, triangle as its own Tab stop, focus outline, Enter and Space kept from the key loop by `library_has_focus`, screen-reader roles, truncated list names with the path as hover text, spacing); the five tests and the three symbols checked. One addition accepted: a focused selected tree row also gets a 2.5-point stroke in `selection_text` under the accent outline, so the outline shows on the selection. `.\tools\check.ps1` by the reviewer: all OK, 3009 passed, 116 ignored, 0 failed; no clippy warnings (only incremental-cache hard-link notices). CHANGELOG line under Changed; `plans/adr-0018-0025-steps.md` U17 row: awaiting the owner's hand check. No leftovers. |
| 2026-11-28 | Done | Hand check fix (owner: RAW under Favourites could not be clicked): every `ScrollArea`'s content in egui 0.37 has the same id scope, so a row id from the path alone was the same for a folder in Favourites and in Recent (and the tree); the later row took the click and both showed the hover text. The rows' ids are now salted with their list (`library-tree`, `library-favourites-list`, `library-recent-list`) and the path. Seen in the running program before the fix; no unit test (an egui id clash shows only in a window), the owner's hand check confirms. |
| 2026-11-29 | Done | Hand-checked by the owner: approved, with the fix of 2026-11-28 above. The owner's three changes beside this task (U17-Q8–U17-Q10, ADR 0017 §6.7) are T363 and T364 |
