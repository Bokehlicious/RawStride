# T397. ADR 0017 U19 (c): the inspector's label and value on one row — Done

- **Why:** ADR 0017 §6.9, U19-Q7 and U19-Q9 (the owner, 2026-12-01, from the reviewer's sketch).
  Today the Info section and the Metadata section's values put each label above its value, so a
  short value takes two rows. A grid of two columns, label left and value right, makes the
  sections shorter and easier to scan. The third of four tasks (T395 → T396 → T397 → T398).
- **What the reviewer checked (2026-12-01, line numbers at dc1c451):**
  - `crates/pw-loupe/src/main.rs`: `draw_exif_rows(ui, shown: &ExifShown<'_>)` (about line
    16219) writes, per row, `exif_label(row.label)` as a weak wrapping label, then `row.value` as
    a wrapping label with `row.tooltip` as hover text, then `ui.add_space(PANEL_ROW_SPACING)`
    (6.0, line 222). It is called by the inspector's Info section (about line 16024) and the
    preview's right column's Info section (about line 8017). A state text (loading, error, no
    values, `exif_state_text`) is one wrapping label.
  - `draw_inspector_metadata` (about line 16239): the heading `PanelText::Values` (strong), then
    per `panel.values` row `row.label` weak and `row.value` normal, each wrapping, then the
    spacing; then the conflicts (warning colour, each value with its origin, the rule in
    italics) and the notices, each after a separator.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/shell.rs` (the pure width function), `crates/pw-loupe/src/lib.rs` (only
  `label_column_width` added to `pub use shell::{…}`; `shell` is private to the library and
  `main.rs` imports the function from there), `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — the cold read found gaps (a file missing from the list, the row's construction
  open, no test of the drawing; README's rule); the text is corrected.
- **What:**
  1. **The width rule** (`shell.rs`, plain Rust): `pub const LABEL_VALUE_MIN_WIDTH: f32 = 240.0;`
     and `pub fn label_column_width(column_width: f32, widest_label: f32) -> Option<f32>`:
     `None` when `column_width < LABEL_VALUE_MIN_WIDTH` (today's label above value), otherwise
     `Some(widest_label.min(column_width * 0.4))`.
  2. **One drawing function** (`main.rs`): `fn draw_label_value_rows<'a>(ui: &mut egui::Ui,
     rows: &[(&'a str, &'a str, Option<&'a str>)]) -> Vec<[egui::Rect; 2]>`: (label, value,
     tooltip) in; per row the label's and the value's `Response::rect` out (for the tests; the
     callers ignore it). It measures every label it is given in the body font
     (`layout_no_wrap`; so each section has its own label width, over the rows it shows), takes
     `label_column_width(ui.available_width(), widest)`, and:
     - with `Some(width)`: each row is `ui.horizontal_top` (not `egui::Grid`, not
       `horizontal_wrapped`), built as `draw_camera_data`'s rows are (about line 16135): the
       label in `allocate_ui_with_layout(vec2(width, 0.0), top_down(Align::Min))` with
       `set_min_width(width)`, as a weak wrapping `Label`; egui's own item spacing; then the
       value as a wrapping `Label` in the rest of the row (no minimum width), with its tooltip
       when it has one. Every row's value starts at the same x, so the values form a column.
       After every row, the last one too, `ui.add_space(PANEL_ROW_SPACING)` as today (with the
       item spacing, 12 points between rows). `draw_camera_data` is not changed;
     - with `None`: exactly today's drawing (label above value, the same spacing).
     The rows keep their order. No row is dropped or shortened.
  3. **`draw_exif_rows`** draws its rows through `draw_label_value_rows` (`exif_label(row.label)`,
     `row.value`, `row.tooltip`); its state texts stay as they are. Both callers (the inspector
     and the preview's right column) get the new layout through it.
  4. **`draw_inspector_metadata`** draws `panel.values` through `draw_label_value_rows` (no
     tooltip). The heading, the conflicts and the notices keep today's layout (they are
     sentences, not label and value; U19-Q7).
  5. The doc comments of `draw_exif_rows` and `draw_inspector_metadata` say that label and value
     stand on one row, or the label above when the column is narrow (U19-Q7, T397).
- **Tests to add** (`shell.rs`'s tests):
  - `label_column_width_falls_back_below_240_points`: 239.9 gives `None`, 240.0 gives `Some`;
  - `label_column_width_is_the_widest_label_up_to_40_percent`: (300.0, 80.0) gives
    `Some(80.0)`, (300.0, 200.0) gives `Some(120.0)`, (240.0, 200.0) gives `Some(96.0)`.
- **Tests to add** (`main.rs`'s tests, beside T400's, with `measured` and `ui.set_max_width`; all
  compared within 0.5 points; "left" is the `Ui`'s left, and a spacing is read from the `Ui`):
  - `label_value_rows_put_values_in_one_column`: at 300 points, rows ("ISO", "100"), (a label of
    about 40 characters with spaces, "0"), ("Lens", a value of about 80 characters with spaces):
    every value's left is left + 120 + `item_spacing.x`; every label's right is at most left +
    120; every value's right is at most left + 300; in each row the label's and the value's tops
    are equal; the long label is higher than "ISO" and the long value higher than "100"; each row's
    top is the lower bottom of the row before + `item_spacing.y` + `PANEL_ROW_SPACING`;
  - `label_value_rows_use_the_widest_label`: at 300 points, rows ("ISO", "100"), ("Lens", "x"):
    both values' left is left + the wider label's rect width + `item_spacing.x`;
  - `label_value_rows_put_the_label_above_below_240_points`: at 239 points, the first test's rows:
    every value's left equals its label's left, and its top is the label's bottom +
    `item_spacing.y`.
  - The colours, the tooltip and both themes are checked in the owner's short look.
- **Not in this task:** the metadata window's own form and its list of other values; the Histogram, Zoom and Clipping
  sections; the camera data section; any text or label (no text changes); `CHANGELOG.md`.
- **Rules:** `docs/tasks/README.md` rules 1–13 (no layout assumes a fixed text width: the
  values wrap in their column).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look: the inspector and the preview's right column, wide and narrow (below
  240 points of content, about 256 of column), with a long value (a lens name, a web address, a
  list of keywords) and a value with a tooltip (Taken, for an image with an adjusted capture
  time), in both themes; also the space between the rows.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9). Waits for T396, then its cold read |
| 2026-12-01 | Open | Cold read (at dc1c451): the functions, callers and claims are right. Corrected: `lib.rs` added to Files (the re-export); the row's construction named (`draw_camera_data`'s pattern; a `Grid` would fail on `add_space`, and a plain `allocate_ui` would not line the values up); the row spacing made exact (12 points, as today; the owner looks at it in the short look); the function returns its rects, and three tests of the drawing are added; the cap's case in the width test; the line numbers; the short look's examples (no row holds a path) and what narrow means there. Not followed: the cold read's `Exposure Compensation` in the test (its width was an estimate), a longer label is used. Model Sonnet → Opus by README's rule. Status Open |
| 2026-12-01 | Ready for review | `shell.rs`: `LABEL_VALUE_MIN_WIDTH` and `label_column_width`; `lib.rs`: the re-export (rustfmt rewraps the list). `main.rs`: `draw_label_value_rows`; `draw_exif_rows` and `draw_inspector_metadata` draw their rows through it, their doc comments say so; nothing else in them changed. The five tests as written, the three of the drawing with shared rows and two small helpers (`label_value_rects`, `assert_near`). Each of these changes to the drawing made at least one of them fail, and the code was put back: no `set_min_width`, no spacing after a row, `horizontal_wrapped`, `horizontal` (centred), one row also at 239 points, the widest label taken as 0. `test-inventory.md`: counts and description. `check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d1cb725bd2db14ff02aced54e965305736ae479c; Tested state: files 308d2d91545b12a080364b653b99a9e6e886d0b763b736f3357d1296c00e8466; unchanged during the run. Summary: cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK (3275 passed, 0 failed, 122 ignored). No ignored run (none added). Left: the owner's short look |
| 2026-12-01 | Done | Reviewed: the diff is the named files and every point of What; the row is `draw_camera_data`'s pattern, the narrow layout is the old drawing, the conflicts and notices are untouched, and no text changed. Read in egui's code: the widest label does not wrap in its own column (a label's wrap width has a margin of 0.5 points). The five tests are as written. The reviewer's `check.ps1`: all OK (3275 passed, 0 failed, 122 ignored), the same `Tested state` as the agent's, unchanged during the run; the warnings are only the failed hard links. `CHANGELOG.md`: a line under Changed. Leftovers: none. Left: the owner's short look |
| 2026-12-01 | Done | The owner's short look: approved |
