# T395. ADR 0017 U19 (a): the palette, soft borders, corners, spacing and the bands' weight — Done

- **Why:** ADR 0017 §6.9, U19-Q1–U19-Q5 and U19-Q9 (the owner, 2026-12-01). The owner chose a
  darker dark theme, soft borders, smaller corners and more air in the Style Lab (T378), and
  approved Inter SemiBold for the band titles from the reviewer's sketch. This task makes those
  values the program's own, in a release build too, and makes the Style Lab start from them. It
  is the first of four tasks (T395 → T396 → T397 → T398); the owner takes a short look after each.
- **What the reviewer checked (2026-12-01, a code read):**
  - `crates/pw-loupe/src/shell.rs`: `pub struct Palette` (about line 373, 14 fields);
    `pub(crate) fn palette_today` (about line 409); `settings_card` (about line 447, radius 4, a
    1.0 stroke in `border`); `pub mod image_area` (about line 456) with `BACKGROUND` (0x20);
    `font_definitions` (about line 557, Inter Regular in Ubuntu-Light's place, Hack last);
    `visuals` (about line 577: `window_stroke`, `noninteractive.bg_stroke` and the four widget
    states' `bg_stroke` all `Stroke::new(1.0, p.border)`; `hovered` and `active` then
    `Stroke::new(1.0, p.accent)`); `text_pairs` (about line 646) and `non_text_pairs` (about line
    689, with `"border on panel"`, `"border on a card"`, `"border around a field"`). Tests:
    `backgrounds_and_text_are_neutral_greys` (about line 1536),
    `settings_card_colours_are_in_the_contrast_pairs_of_both_themes` (about line 1575, asserts
    `("border on a card", p.border, p.card)`), `visuals_use_the_palette` (about line 1588).
  - `crates/pw-loupe/src/style_lab.rs`: `LabValues` and its `Default` (lines 19–48:
    `palette_today` for both palettes, `ImageAreaColours::today()`, `corner_radius: 6`,
    `border_width: 1.0`, `marked_width: 2.0`, `item_spacing: vec2(8.0, 3.0)`,
    `button_padding: vec2(8.0, 2.0)`); `apply_shapes` (line 68) and `values_text` (line 86) are
    `#[cfg(debug_assertions)]`. Tests `apply_shapes_sets_the_widget_states_and_spacing` (line
    199, asserts `button_padding` `vec2(8.0, 2.0)` from the default) and
    `values_text_writes_every_value_as_rust` (line 227, 37 lines, today's values).
  - `crates/pw-loupe/src/lib.rs` (about lines 220–222): `apply_shapes`, `set` and `values_text`
    are re-exported under `#[cfg(debug_assertions)]` only.
  - `crates/pw-loupe/src/main.rs`: the startup in `eframe::run_native`'s closure (about line
    16740: `set_fonts`, `set_visuals_of` for both themes, `all_styles_mut(apply_text_sizes)`).
    **A release build never calls `apply_shapes` today**, so the corner radius and spacing it
    ships are egui's defaults (6, `vec2(8.0, 3.0)`, `vec2(8.0, 2.0)`), the same as the lab's
    defaults. `draw_style_lab` (about line 604) destructures `Palette` field by field (about line
    633); `restyle_for_lab` (about line 747). `draw_library_band` (about line 15235) is the one
    function that draws every band (the library, Tasks, the inspector, the preview's right
    column, the metadata window); its title is painted at about line 15275 with
    `TextStyle::Small.resolve(ui.style())`. Text fields, check boxes and radio buttons are made
    in `main.rs` only: 49 places outside the tests, 41 matching `TextEdit::`, `.checkbox(`,
    `Checkbox::`, `radio_value(`, `RadioButton::` or `.radio(` and 8 `ui.text_edit_singleline(`
    (about lines 2676, 4361, 4386, 4404, 4423, 4430, 4438, 12236); no other file of `pw-loupe`
    has one. Places to watch (cold read): about line 15956 adds the field to a child `search_ui`,
    about line 14015 inside a closure `edit` that takes `ui`, about lines 8017 and 8033 inside a
    menu and about line 14694 inside a `ComboBox` popup: each wraps the `Ui` the field is added
    to. Several chain `.labelled_by(…)` or `.on_hover_text(…)` on the result. Most are in free
    functions without the settings. The `use pw_loupe::{LabValues, apply_shapes, set as
    set_style_lab, values_text};` at about line 149 is `#[cfg(debug_assertions)]`; `shell` is a
    private module whose names reach `main.rs` through `lib.rs`'s `pub use shell::{…}` (about
    line 194).
  - egui 0.37: a `TextEdit`'s frame takes the widget state's `bg_stroke` (`inactive` at rest; a
    read-only one `inactive` always; focused, `selection.stroke`); a check box's and a radio
    button's frame take `ui.style().interact(&response).bg_stroke`. egui's per-widget themes
    (`add_widget_theme`) are public only with egui's `experimental` feature, which this task does
    not turn on (`AGENTS.md` §3).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/style_lab.rs`, `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/assets/fonts/Inter-SemiBold.ttf` (placed by the reviewer before Open; the
  agent only uses it), `docs/test-inventory.md` (rule 12), and this task's own file (status and
  log).
- **Model:** Opus — the whole program's look, a release-build change of the startup, 49 call
  sites in `main.rs` (about 21,300 lines), and a font family added.
- **What:**
  1. **The dark theme's surfaces and buttons** (U19-Q1, U19-Q2; `shell.rs`, `palette_today`,
     `Theme::Dark`): `panel: grey(0x1b)`, `card: grey(0x23)`, `extreme: grey(0x12)`,
     `inactive: grey(0x2c)`, `hovered: grey(0x36)`, `active: grey(0x40)`. Every other dark value
     and the whole light palette, except `border` (point 2), stay as they are.
     `image_area::BACKGROUND` becomes `Color32::from_gray(0x14)` (U19-Q1's `image.background`; it
     is the same in both themes, U1-Q4).
  2. **Soft borders** (U19-Q3): `border` becomes `grey(0x3c)` in the dark theme and `grey(0xd8)`
     in the light theme. It stays the stroke of buttons, drop-downs, lists, separators, windows
     and the Settings cards (`visuals`, `settings_card`), unchanged in code.
  3. **`field_border`** (U19-Q3): a new `Palette` field `pub field_border: Color32`, after
     `border`, documented as the frame of text fields, check boxes and radio buttons:
     `grey(0x70)` in the dark theme, `grey(0x8a)` in the light theme. `visuals` does not use it.
  4. **The fields drawn with `field_border`**: one helper in `main.rs`, for example
     `fn with_field_border<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R`,
     that sets `ui.visuals_mut().widgets.inactive.bg_stroke.color` to the `field_border` of the
     theme the `Ui` draws in (`palette(Theme::Dark)` when `ui.visuals().dark_mode`, otherwise
     `palette(Theme::Light)`), runs `add`, and puts the old stroke back (no child `Ui`, so the
     layout does not move). Every one of the 49 places that adds a text field (`TextEdit`, also
     read-only and multiline, and `ui.text_edit_singleline`), a check box or a radio button goes
     through it, wrapping the `Ui` the field is added to (in a child `Ui`, a closure, a menu or a
     popup, that one). The hover and
     pressed states keep their accent border, a focused text field keeps
     `selection.stroke`, and the keyboard focus outline is unchanged. Buttons, drop-downs
     (`ComboBox`), sliders, `DragValue`s and lists keep the soft `border`. If a place cannot be
     wrapped without changing what it does, stop and ask.
  5. **The contrast pairs** (`non_text_pairs`): the three border pairs become
     `("field border on panel", p.field_border, p.panel)`,
     `("field border on a card", p.field_border, p.card)` and
     `("field border around a field", p.field_border, p.extreme)`; `border` gets no pair (it is
     known by its text and fill, U19-Q3). The limits stay 4.5:1 and 3:1. The text pairs are
     unchanged in code; they must all still pass with the new values.
  6. **Corners and spacing in every build** (U19-Q4): `style_lab::apply_shapes` loses
     `#[cfg(debug_assertions)]` (in `style_lab.rs` and in `lib.rs`'s re-export; `set` and
     `values_text` stay debug-only). `main.rs`'s debug-only import at about line 149 is split:
     `LabValues` and `apply_shapes` in every build, `set as set_style_lab` and `values_text`
     still debug-only. `style_lab.rs`'s module comment (lines 4–5) names `apply_shapes` among
     what a release build has. At startup, right after `all_styles_mut(apply_text_sizes)`,
     `main.rs` applies `apply_shapes(style, &LabValues::default())` to every style, so a release
     build gets the new shapes. `restyle_for_lab` is unchanged.
  7. **The lab's defaults** (U19-Q9; `LabValues::default()`): `corner_radius: 4`,
     `border_width: 1.0`, `marked_width: 2.0` (T396 changes it), `item_spacing: vec2(8.0, 6.0)`,
     `button_padding: vec2(10.0, 5.0)`, written out there as today (not read from egui).
     The palettes still come from `palette_today` and the image area from
     `ImageAreaColours::today()`, so Reset gives the new look.
  8. **`field_border` in the lab**: `values_text` writes `dark.field_border` and
     `light.field_border` after each theme's `border` (39 lines), and `draw_style_lab`'s
     destructuring and field list get `field_border` after `border`.
  9. **Inter SemiBold for the band titles** (U19-Q5): `font_definitions` adds the font data
     `"Inter-SemiBold"` from `../assets/fonts/Inter-SemiBold.ttf` (`include_bytes!`) and a
     family `egui::FontFamily::Name("Inter-SemiBold".into())` holding `Inter-SemiBold`, then the
     proportional family's fallbacks after Inter in the same order (`egui-icons`, then `Hack`).
     `shell.rs` gets `pub fn band_title_font(size: f32) -> egui::FontId` in that family,
     re-exported in `lib.rs`'s `pub use shell::{…}` and added to `main.rs`'s import. `draw_library_band`
     paints the title (only the title, not the "−"/"+" or "…") with
     `band_title_font(font.size)`, the same size as today. Every other text stays Inter Regular.
     The licence text is the existing `Inter-LICENSE.txt` (the same family and licence); the
     third-party notices are not changed.
  10. **Rows as high as their buttons** (added at the review, the owner 2026-12-01, U19-Q4): with
     the new `button_padding` a button and a text field are 27 points high (21 before), but three
     places in `main.rs` use egui's `interact_size.y` (20) for a row that holds one. One helper in
     `main.rs`, for example `fn button_row_height(ui: &egui::Ui) -> f32`: the larger of
     `ui.spacing().interact_size.y` and `ui.text_style_height(&egui::TextStyle::Button)` (rounded to a whole
     pixel, as egui's text layout does; changed during the task, 2026-12-01, see the log)
     `+ 2.0 * ui.spacing().button_padding.y`. It is used for `KeyColumns::row_height` (`key_columns`), for
     the row of `draw_values_field` and for the side of `values_button`, whose button is then as
     high as its field. `interact_size` itself is not changed, so the bands, the library's rows,
     the check boxes and the sliders keep their height; the search row of `draw_camera_data`
     stays as it is (its field and button are both 27 points high and line up). The heading row
     of the key table follows `row_height`. A difference of about a point with a fractional
     padding or border width in the Style Lab is accepted (egui's margins are whole points).
     The comments of `values_button`, `draw_values_field`'s row and `with_field_border` are
     updated where they no longer fit.
  11. **The frame in a menu too** (added at the review, the owner 2026-12-01, U19-Q3; it amends
     point 4): egui's menu style sets `inactive.bg_stroke` to no stroke, so in View ▸ Filter the
     helper's colour shows nothing. `with_field_border` also sets the stroke's width to 1.0 when
     it is 0.0 (another width is kept), so check boxes and radio buttons have their frame there
     at rest. The old stroke, width too, is put back as today. The hover and pressed states are
     not touched: in a menu egui draws no border there, so the frame is not shown under the
     pointer, when pressed or focused (point 4's accent border does not apply in a menu).
- **Tests to add** (in `shell.rs`'s and `style_lab.rs`'s tests):
  - `the_dark_palette_has_the_owners_lab_values`: the six dark values of point 1, both
    `border`s, both `field_border`s, and `image_area::BACKGROUND` is 0x14;
  - `field_border_reaches_3_to_1_on_panel_card_and_field_in_both_themes`: the three pairs of
    point 5 are in `non_text_pairs(theme)` for both themes and no pair names `p.border`;
  - `apply_shapes_with_the_default_gives_the_new_look`: `egui::Style::default()` after
    `apply_shapes(…, &LabValues::default())` has corner radius 4 on `inactive`, `hovered`,
    `active` and `open`, border width 1.0, `item_spacing` `vec2(8.0, 6.0)` and `button_padding`
    `vec2(10.0, 5.0)`; it runs in every build (no `cfg`);
  - `the_band_title_font_is_inter_semibold`: `font_definitions()` has the font data
    `Inter-SemiBold` and the family `Name("Inter-SemiBold")` with `Inter-SemiBold` first and
    `egui-icons` and `Hack` after it in that order; `band_title_font(11.0)` has size 11.0 and that family; every family name in
    every list is a key of `font_data` (as T362's test does for the others).
  - added at the review (points 10 and 11), in `main.rs`'s tests (an `egui::Context` with
    `font_definitions`, `apply_text_sizes` and `apply_shapes` of `LabValues::default()`, drawn with
    `run_ui` as in `texts_missing_glyphs` of `shell.rs`'s tests; the fonts are set one frame
    before the measurement; each frame's output ends with `drop_without_applying_deltas()`;
    `key_columns` is called with `KeyMap::default()` and any widths, for example 220.0 and 800.0):
    - `button_row_height_is_the_height_of_a_button_and_a_field`: `button_row_height`, the height
      of a `ui.button` and of a one-line `TextEdit`, and both sides of `values_button`, are equal
      (within 0.5 points), and greater than `interact_size.y`;
    - `key_columns_rows_hold_their_buttons`: `key_columns(…).row_height` with the default key map
      is at least the height of a `ui.button`;
    - `with_field_border_shows_a_frame_in_a_menu_and_puts_the_stroke_back`: in both themes, in a
      `Ui` given `visuals(theme)` and then `egui::containers::menu::menu_style` (on `ui.style_mut()`), the inactive stroke
      inside the closure is `Stroke::new(1.0, palette(theme).field_border)` and after it
      `Stroke::NONE`; in a `Ui` with an inactive stroke of width 1.5 the width stays 1.5 inside,
      and the old stroke is back after.
  - **Existing tests this task changes, as written here and no further:**
    `settings_card_uses_the_theme_and_section_frame_dimensions` expects the dark card
    `grey(0x23)` (today `grey(0x2e)`);
    `settings_card_colours_are_in_the_contrast_pairs_of_both_themes` asserts
    `("field border on a card", p.field_border, p.card)` in place of the `border` pair;
    `backgrounds_and_text_are_neutral_greys` adds `p.field_border` to its list;
    `apply_shapes_sets_the_widget_states_and_spacing` loses its `#[cfg(debug_assertions)]` and
    expects `button_padding` `vec2(10.0, 5.0)` (the default it does not override);
    `values_text_writes_every_value_as_rust` expects 39 lines, `dark.panel: grey(0x1b)` first,
    `dark.field_border: grey(0x70)`, `light.field_border: grey(0x8a)`,
    `image.background: grey(0x14)`, `corner_radius: 4`, `item_spacing: vec2(8.0, 6.0)` and
    `button_padding: vec2(10.0, 5.0)` last (the `image.cell` and `marked_fill` lines stay as
    they are: T396 changes the cell).
- **Not in this task:** the contact sheet's cell, its frames and the cell under the pointer
  (T396); the inspector's layout (T397); the icons (T398); the light theme's surfaces (U19-Q1:
  unchanged); borderless buttons in the bars (dropped by the owner, U19-Q3); `CHANGELOG.md` (the
  reviewer's, at Done).
- **Rules:** `docs/tasks/README.md` rules 1–13. No new dependency and no change to any
  `Cargo.toml` (egui's `experimental` feature stays off). No user-visible text is added. Do not
  edit `Inter-SemiBold.ttf`, `Inter-LICENSE.txt` or `tools/`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and `docs/adr/0017-interface-shell.md`. That file and this task's points 10 and 11, their tests,
  this line and the review's log row are the reviewer's uncommitted edits: the agent leaves them
  as they are (rule 11 counts from there).
  The owner's short look (U19-Q9): both themes, the main window, Settings, the metadata window,
  the shift window and a dialog, since rows grow by about 3 points and buttons and text fields
  by about 6 (a `TextEdit`'s inner margin is `button_padding`; U19-Q4); also a label before a field on one
  row (3.5 points high), the collapsed columns' strip (`COLLAPSED_WIDTH`, 28 points) and View ▸
  Filter at rest and under the pointer.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9, the owner, 2026-12-01). Waits for the reviewer to place `Inter-SemiBold.ttf` (from the same `Inter-4.1.zip` as T362, `extras/ttf/`, after the owner's yes to the download, size and SHA-256 written here) and for its cold read |
| 2026-12-01 | Blocked | The owner approved the download (2026-12-01). The reviewer placed `crates/pw-loupe/assets/fonts/Inter-SemiBold.ttf` from `Inter-4.1.zip` (GitHub release v4.1 of rsms/inter, 33,707,794 bytes, SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`, the same zip as T362), `extras/ttf/Inter-SemiBold.ttf`: 419,744 bytes, SHA-256 `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`. The zip's `LICENSE.txt` is byte for byte `Inter-LICENSE.txt`. Waits for its cold read |
| 2026-12-01 | Open | Cold read: a test not listed would fail (`settings_card_uses_the_theme_and_section_frame_dimensions` pins the dark card 0x2e), now listed; the release build would not compile with `main.rs`'s debug-only import of `LabValues` and `apply_shapes`, now split (point 6); `band_title_font` needs `lib.rs`'s re-export (point 9); 8 `ui.text_edit_singleline` places were missed (49, not 41), now named with the places to watch; how the helper finds the theme named (`ui.visuals().dark_mode`); the new family keeps `egui-icons` before `Hack`; the module comment of `style_lab.rs`; text fields grow too (hand check). Contrast computed by the cold read with the new values: every text pair passes (lowest 5.29), the field border 3.08–3.78 on panel, card and field; apply_shapes at startup is safe (`set_visuals_of` runs only at startup and in the lab). Noted, not a pair: `field_border` on a check box's own fill (`inactive`) is 2.8:1 dark and 2.6:1 light, as U19-Q3 names only panel, card and field. Status Open |
| 2026-12-01 | Ready for review | All nine points and the four tests done; the existing tests changed only as written. `shell.rs`: the palettes, `field_border`, the image area's background, the contrast pairs, the family `Inter-SemiBold` and `band_title_font`. `style_lab.rs` and `lib.rs`: `apply_shapes` in every build, the new defaults, `field_border` in `values_text`. `main.rs`: `with_field_border`, `apply_shapes` at startup, the split import, the lab's `field_border`, the band title's font. Places: the search named in the task gives 49 lines, but one is the source string of the test `the_check_finds_a_literal_passed_to_a_text_call`; the 48 others are 46 calls (two long or one-line field choices each end in one `ui.add(edit…)`), and all 46 are wrapped. Noted: in View ▸ Filter (4 of the calls) egui's menu style sets `inactive.bg_stroke` to no stroke (width 0), read in egui's source, where the helper's colour then shows nothing, as `border` did before; the task sets only the colour, so it is left so. `cargo build --workspace --release`: no compiler warning. The debug and release program each started and ran 8 s without stopping (not looked at on the screen). `docs/test-inventory.md`: its header lacked T378 (3253 was the count before it); now 3261 with T378 and T395. check.ps1: fmt OK, personal data OK, cargo audit OK, cargo test OK (3261 passed, 0 failed, 122 ignored), clippy OK (no lint; only the build's "hard linking files" warnings and raw-decode-bench's LibRaw line). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD f1ed8abd4149ad4d39776c98f651ffa01229ddf3`; `Tested state: files 40fac39d059ffc6351bf70bf6f91c9c020f910dfe93eebacfdbca80af4f52812`; `Tested state: unchanged during the run`. No ignored run (not needed) |
| 2026-12-01 | Open | Reviewed: points 1-9 and the tests are done as written, all 46 calls go through the helper (the places' count in the task, 49, was wrong, the agent's 46 is right), the font's SHA-256 matches, the reviewer's check.ps1 is all OK with the same `Tested state: files 40fac39d…`, unchanged during the run. Sent back for a gap in the task's text, measured with a temporary test (removed): a button and a text field are 27 points high, so Change and Clear on the page Keyboard Shortcuts overlap the next row's by 1 point (2 points apart before), and the "▼" button is 20 points beside a field of 27. The owner's decisions (2026-12-01, ADR 0017 U19-Q3 and U19-Q4): rows repaired where they are, egui's row height not raised (point 10); the frame shown in View ▸ Filter too (point 11). A label or check box before a field on one row sits 3.5 points above the field's centre (0.5 before): judged at the owner's short look. The agent continues on the same uncommitted changes and does only points 10 and 11 with their tests and `docs/test-inventory.md`. Waits for the cold read of the two points |
| 2026-12-01 | Open | Cold read of points 10 and 11: no other code file and no other row too low; the formula equals a button's and a field's drawn height (27). Fixed in the text: the key table's heading row follows; the Style Lab's fractional values accepted; the tests' set-up (`visuals(theme)`, `drop_without_applying_deltas`, `key_columns`' arguments); the menu's hover, pressed and focused states named (no frame there); Done when and the reviewer's own uncommitted edits; the owner's look gets the label rows, the collapsed strip and View ▸ Filter. Ready for the agent |
| 2026-12-01 | Ready for review | Points 10 and 11 and their three tests done, in `main.rs` only; points 1-9 not changed. `button_row_height` is used for `KeyColumns::row_height`, the row of `draw_values_field` and the side of `values_button`; `with_field_border` sets the width to 1.0 when it is 0.0; the comments updated. **One departure from point 10's formula, the owner's choice when asked (2026-12-01):** `text_style_height` gives 16.9375 points, but egui's text layout rounds a row to a whole pixel (17), so the formula as written gave 26.9375 and `key_columns_rows_hold_their_buttons` failed by 0.06 points. The text's height is now rounded to a whole pixel (`GuiRounding::round_to_pixels`) before the padding is added: 27; the test is as written. The reviewer records it in point 10's text. Noted: `with_field_border` cannot tell a menu's stroke from the Style Lab's `border_width: 0.0`, so fields keep a 1.0 frame in the lab then; only in a debug build. `docs/test-inventory.md`: 1820 and 3264. `cargo build --workspace --release`: no compiler warning. The program was not run for these two points. check.ps1: fmt OK, personal data OK, cargo audit OK, cargo test OK (3264 passed, 0 failed, 122 ignored), clippy OK (no lint). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD f1ed8abd4149ad4d39776c98f651ffa01229ddf3`; `Tested state: files 9f3182ab4cc3c5bec983fd98138212c94e6f2de2bd6032802c7a526d87cbf129`; `Tested state: unchanged during the run`. No ignored run (not needed) |
| 2026-12-01 | Done | Reviewed again: points 10 and 11 and their tests as written, with the rounding of the log row above (written into point 10); no change by the reviewer to the code. The reviewer's check.ps1 all OK: 3264 passed, 0 failed, 122 ignored, unchanged during the run, the same `Tested state: files 9f3182ab…`. Left: the owner's short look (Done when), with View ▸ Filter's frame that is not shown under the pointer (a question to the owner), in the plan's U19 row; the check box's own fill and the Style Lab's width 0.0, in `known-limits.md` (The interface's look) |
