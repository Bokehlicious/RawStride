# T396. ADR 0017 U19 (b): the contact sheet's cells, their frames and the cell under the pointer — Open

- **Why:** ADR 0017 §6.9, U19-Q6 and U19-Q9 (the owner, 2026-12-01). The square behind each
  thumbnail stays but softer on T395's darker background, a marked cell's frame is wider, and the
  cell under the pointer is a step lighter, so the sheet answers the pointer. The second of four
  tasks (T395 → T396 → T397 → T398).
- **What the reviewer checked (2026-12-01, a code read before T395; the line numbers are
  those at 3f46a48, after T395):**
  - `crates/pw-loupe/src/shell.rs`, `pub mod image_area` (about line 460): `CELL` (0x40), `TEXT`
    (0xbe), `MARKED`, `MARKED_FILL`, `ImageAreaColours { background, cell, marked, marked_fill }`
    with `today()`; the thumbnail buttons' `THUMB_BUTTON_DISC`, `…_DISC_HOVERED`, `…_SYMBOL`.
    `text_pairs` has `("text on a thumbnail cell", image_area::TEXT, image_area::CELL)`;
    `non_text_pairs` has `"marked cell frame on the contact sheet"` and the seven thumbnail-button
    pairs (six of the symbol, one of the disc), two of them over the empty cell (`over(disc, cell)`, `over(hovered, cell)`).
  - `crates/pw-loupe/src/style_lab.rs`: `LabValues::default()`'s `marked_width: 2.0`;
    `values_text` writes the image area's four colours (`image.background` … `image.marked_fill`).
  - `crates/pw-loupe/src/main.rs`: `paint_cell` (about line 14928, `#[allow(clippy::
    too_many_arguments)]`) fills `image_rect` with `colours.cell` and strokes a marked cell
    (outside) and the current cell (inside) with `marked_width`. Its callers: the contact sheet
    (about line 5283, in the loop over `positions`; the cell's `response` is made after it, at
    about line 5299, and the thumbnail buttons use `response.contains_pointer() &&
    !egui::Popup::is_any_open(ui.ctx())`, about line 5329; `context_menu` is `false` while a
    dialog holds the program) and the filmstrip (about line 8262). Both read `marked_width` as
    `lab.unwrap_or_default().marked_width`, so a release build takes `LabValues::default()`'s.
    The current side's frame in the compare (about line 11556) and the dashed frame of the
    held image's cell in the filmstrip (about line 8288, `HELD_FRAME_INSET`), both `MARKED_BLUE`,
    width 2.0, do not use `marked_width`. `draw_style_lab` (about line 671) destructures
    `ImageAreaColours` field by field and lists the four colours in its "Image area" grid.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/style_lab.rs`, `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12; the `pw-loupe` row also names 39 lines, `image.cell: grey(0x40)` and the thumbnail
  buttons' backgrounds, which change), and this task's own file (status and log).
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
     filmstrip passes `false`: U19-Q6 is the contact sheet's. The whole cell counts as under
     the pointer (the name's row and the side margins too), but only the square is lighter, so
     a thumbnail that fills its square shows nothing. The thumbnail buttons keep their own
     `draw`, read after `response.context_menu(…)` as its comment says; `hovered` is not reused
     for them.
  6. **The contrast pairs**: `text_pairs` adds `("text on a thumbnail cell under the pointer",
     image_area::TEXT, image_area::CELL_HOVERED)`; `non_text_pairs` adds the thumbnail button
     symbol on its disc and on its hovered disc over `CELL_HOVERED` (the buttons show only while
     the pointer is over the cell), `over(disc, image_area::CELL_HOVERED)` and
     `over(hovered, image_area::CELL_HOVERED)`, named as the two "over the empty cell" pairs with
     " under the pointer" added; and `("current cell frame on a thumbnail cell", image_area::MARKED,
     image_area::CELL)` and `("current cell frame on a thumbnail cell under the pointer",
     image_area::MARKED, image_area::CELL_HOVERED)`, since the inner frame crosses the square. The limits stay 4.5:1 and 3:1.
  7. **The lab**: `values_text` writes `image.cell_hovered` after `image.cell` (40 lines with
     T395's), and `draw_style_lab`'s destructuring of `ImageAreaColours` and its "Image area" grid
     get `cell_hovered` after `cell`.
  8. **Comments that no longer fit**: `ImageAreaColours::today()`'s list of constants, the comment
     over the thumbnail buttons' pairs ("a white image, a black image and the empty cell") and
     `paint_cell`'s doc (the square, lighter under the pointer).
- **Tests to add:**
  - `the_cell_and_the_cell_under_the_pointer_have_the_owners_values` (`shell.rs`): `CELL` 0x26,
    `CELL_HOVERED` 0x32, `ImageAreaColours::today().cell_hovered == CELL_HOVERED`, and
    `LabValues::default().marked_width == 3.0`;
  - the new pairs of point 6 are in `text_pairs` and `non_text_pairs` of both themes (the
    existing contrast tests then hold them to their limits);
  - **existing tests this task changes, as written here and no further:**
    `backgrounds_and_text_are_neutral_greys` adds `image_area::CELL_HOVERED` to its list;
    `values_text_writes_every_value_as_rust` expects 40 lines, `image.cell: grey(0x26)` and
    `image.cell_hovered: grey(0x32)`.
  - The hovered fill itself is drawing; the owner's short look checks it.
- **Not in this task:** the cell's size, the gaps, the stars, the colour label and the marked
  fill (unchanged, U19-Q6); the filmstrip's hover; the compare's frames and the held image's dashed frame
  (`HELD_FRAME_INSET` stays 4.0, so it touches the current cell's frame when one cell has both;
  the owner's look); a rejected cell's text, which stays dimmed with its square and has no pair;
  the pointer's details, which are as for the thumbnail buttons (egui's 5 points of reach into
  the gaps, the light a frame late when the sheet scrolls under a still pointer);
  `CHANGELOG.md` (the reviewer's, at Done).
- **Rules:** `docs/tasks/README.md` rules 1–13. No user-visible text is added.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look: the contact sheet in both themes, with marked, current, rejected,
  no-preview and failed cells, and the pointer moving over them; the filmstrip with the wider
  frames, also in the compare when the held image is the current one.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9). Waits for T395, then its cold read |
| 2026-12-01 | Open | T395 Done and looked at by the owner. Cold read: the lab's destructuring of `ImageAreaColours` would not compile and was not named (point 7); `backgrounds_and_text_are_neutral_greys` needs the new grey; the current cell's frame had no pair on the cell (two added); what counts as under the pointer, and that the buttons keep their own popup check, written out (point 5); the comments (point 8) and the test inventory's places named; the line numbers and the count of button pairs (seven) corrected. All pairs computed with the new values pass: text 8.1 and 6.9, the frame 4.7 and 4.0 on the cell, the button symbol at least 4.9. Corrected in ADR 0017 §6.9: a rejected cell's text is below 4.5:1 once dimmed (3.7:1, and 3.5:1 under the pointer; 3.2:1 before U19). Noted for the owner's look: the held image's dashed frame touches the wider current frame. Sonnet kept. Status Open |
