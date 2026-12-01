# T396. ADR 0017 U19 (b): the contact sheet's cells, their frames and the cell under the pointer — Blocked

- **Why:** ADR 0017 §6.9, U19-Q6 and U19-Q9 (the owner, 2026-12-01). The square behind each
  thumbnail stays but softer on T395's darker background, a marked cell's frame is wider, and the
  cell under the pointer is a step lighter, so the sheet answers the pointer. The second of four
  tasks (T395 → T396 → T397 → T398).
- **What the reviewer checked (2026-12-01, a code read before T395; line numbers will move a
  little with T395):**
  - `crates/pw-loupe/src/shell.rs`, `pub mod image_area` (about line 456): `CELL` (0x40), `TEXT`
    (0xbe), `MARKED`, `MARKED_FILL`, `ImageAreaColours { background, cell, marked, marked_fill }`
    with `today()`; the thumbnail buttons' `THUMB_BUTTON_DISC`, `…_DISC_HOVERED`, `…_SYMBOL`.
    `text_pairs` has `("text on a thumbnail cell", image_area::TEXT, image_area::CELL)`;
    `non_text_pairs` has `"marked cell frame on the contact sheet"` and the six thumbnail-button
    pairs, two of them over the empty cell (`over(disc, cell)`, `over(hovered, cell)`).
  - `crates/pw-loupe/src/style_lab.rs`: `LabValues::default()`'s `marked_width: 2.0`;
    `values_text` writes the image area's four colours (`image.background` … `image.marked_fill`).
  - `crates/pw-loupe/src/main.rs`: `paint_cell` (about line 14854, `#[allow(clippy::
    too_many_arguments)]`) fills `image_rect` with `colours.cell` and strokes a marked cell
    (outside) and the current cell (inside) with `marked_width`. Its callers: the contact sheet
    (about line 5270, in the loop over `positions`; the cell's `response` is made after it, at
    about line 5286, and the thumbnail buttons use `response.contains_pointer() &&
    !egui::Popup::is_any_open(ui.ctx())`, about line 5316; `context_menu` is `false` while a
    dialog holds the program) and the filmstrip (about line 8245). Both read `marked_width` as
    `lab.unwrap_or_default().marked_width`, so a release build takes `LabValues::default()`'s.
    The compare's frames (about lines 8271 and 11359, `MARKED_BLUE`, width 2.0) do not use
    `marked_width`. `draw_style_lab`'s "Image area" grid (about line 667) lists the four colours.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/style_lab.rs`, `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Sonnet — one layer, three code files, the functions and values named, the tests
  given, no design left.
- **What:**
  1. **The cell** (`image_area`): `CELL` becomes `Color32::from_gray(0x26)`. A new
     `pub const CELL_HOVERED: Color32 = Color32::from_gray(0x32);`, the cell under the pointer.
  2. **`ImageAreaColours`** gets `pub cell_hovered: Color32` after `cell`, `today()` giving
     `CELL_HOVERED`.
  3. **The frame width** (`LabValues::default()`): `marked_width: 3.0`. It is the width of a
     marked cell's frame and the current cell's inner frame in the contact sheet and the
     filmstrip, as today. The compare's frames stay 2.0 (T378).
  4. **`paint_cell`** gets a `hovered: bool` argument: when `true`, `image_rect` is filled with
     `colours.cell_hovered` in place of `colours.cell`. Nothing else in the cell changes (the
     marked fill, the texts, the dimming of a rejected image, the label bar, the frames).
  5. **The contact sheet**: the cell's `response` (`ui.interact(cell_rect, …)`) is made just
     before `paint_cell`, not after it (it paints nothing, so the drawing order is unchanged),
     and `hovered` is `context_menu && response.contains_pointer() &&
     !egui::Popup::is_any_open(ui.ctx())`, whatever the setting Buttons on Thumbnails. The
     filmstrip passes `false`: U19-Q6 is the contact sheet's.
  6. **The contrast pairs**: `text_pairs` adds `("text on a thumbnail cell under the pointer",
     image_area::TEXT, image_area::CELL_HOVERED)`; `non_text_pairs` adds the thumbnail button
     symbol on its disc and on its hovered disc over `CELL_HOVERED` (the buttons show only while
     the pointer is over the cell), named as the two "over the empty cell" pairs with "under the
     pointer" added. The limits stay 4.5:1 and 3:1.
  7. **The lab**: `values_text` writes `image.cell_hovered` after `image.cell` (40 lines with
     T395's), and `draw_style_lab`'s "Image area" grid gets `cell_hovered` after `cell`.
- **Tests to add:**
  - `the_cell_and_the_cell_under_the_pointer_have_the_owners_values` (`shell.rs`): `CELL` 0x26,
    `CELL_HOVERED` 0x32, `ImageAreaColours::today().cell_hovered == CELL_HOVERED`, and
    `LabValues::default().marked_width == 3.0`;
  - the new pairs of point 6 are in `text_pairs` and `non_text_pairs` of both themes (the
    existing contrast tests then hold them to their limits);
  - **an existing test this task changes, as written here and no further:**
    `values_text_writes_every_value_as_rust` expects 40 lines, `image.cell: grey(0x26)` and
    `image.cell_hovered: grey(0x32)`.
  - The hovered fill itself is drawing; the owner's short look checks it.
- **Not in this task:** the cell's size, the gaps, the stars, the colour label and the marked
  fill (unchanged, U19-Q6); the filmstrip's hover; the compare's frames; `CHANGELOG.md`.
- **Rules:** `docs/tasks/README.md` rules 1–13. No user-visible text is added.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look: the contact sheet in both themes, with marked, current, rejected,
  no-preview and failed cells, and the pointer moving over them.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9). Waits for T395, then its cold read |
