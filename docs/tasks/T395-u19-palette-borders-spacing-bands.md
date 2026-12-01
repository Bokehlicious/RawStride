# T395. ADR 0017 U19 (a): the palette, soft borders, corners, spacing and the bands' weight — Open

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
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look (U19-Q9): both themes, the main window, Settings, the metadata window,
  the shift window and a dialog, since rows grow by about 3 points and buttons and text fields
  by about 6 (a `TextEdit`'s inner margin is `button_padding`; U19-Q4).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after U19's questions (ADR 0017 §6.9, the owner, 2026-12-01). Waits for the reviewer to place `Inter-SemiBold.ttf` (from the same `Inter-4.1.zip` as T362, `extras/ttf/`, after the owner's yes to the download, size and SHA-256 written here) and for its cold read |
| 2026-12-01 | Blocked | The owner approved the download (2026-12-01). The reviewer placed `crates/pw-loupe/assets/fonts/Inter-SemiBold.ttf` from `Inter-4.1.zip` (GitHub release v4.1 of rsms/inter, 33,707,794 bytes, SHA-256 `9883fdd4a49d4fb66bd8177ba6625ef9a64aa45899767dde3d36aa425756b11e`, the same zip as T362), `extras/ttf/Inter-SemiBold.ttf`: 419,744 bytes, SHA-256 `78a843fade9d4612a5567302fb595b56976eb5fcebf4fea5a5912d638bafcde3`. The zip's `LICENSE.txt` is byte for byte `Inter-LICENSE.txt`. Waits for its cold read |
| 2026-12-01 | Open | Cold read: a test not listed would fail (`settings_card_uses_the_theme_and_section_frame_dimensions` pins the dark card 0x2e), now listed; the release build would not compile with `main.rs`'s debug-only import of `LabValues` and `apply_shapes`, now split (point 6); `band_title_font` needs `lib.rs`'s re-export (point 9); 8 `ui.text_edit_singleline` places were missed (49, not 41), now named with the places to watch; how the helper finds the theme named (`ui.visuals().dark_mode`); the new family keeps `egui-icons` before `Hack`; the module comment of `style_lab.rs`; text fields grow too (hand check). Contrast computed by the cold read with the new values: every text pair passes (lowest 5.29), the field border 3.08–3.78 on panel, card and field; apply_shapes at startup is safe (`set_visuals_of` runs only at startup and in the lab). Noted, not a pair: `field_border` on a check box's own fill (`inactive`) is 2.8:1 dark and 2.6:1 light, as U19-Q3 names only panel, card and field. Status Open |
