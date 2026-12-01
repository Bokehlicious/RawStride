# T378. ADR 0017 U18: the Style Lab, a window in the debug build only — Done

- **Why:** ADR 0017 §6.8 (U18, the owner, 2026-11-29). The owner finds the interface dull and
  wants to try colours, borders, corners and spacing by looking, not by reading proposals. The
  Style Lab is a window that exists only in a debug build (`cargo run`, `debug_assertions`). Its
  controls change the program's look while it runs, nothing is saved, and a button copies the
  chosen values as text. Those values become the questions of step U19 (the new look), which is
  written after this task's hand check. A release build (the installed program, the MSI) looks and
  behaves as today: it has no window, no key, no override and no static of the lab; only the plain
  value types and the two `…_from` functions below are compiled into it, with `None` for the lab.
- **What the reviewer checked (2026-11-29, a code read and a cold read; the line numbers
    checked 2026-12-01 after ADR 0020 C5):**
  - `crates/pw-loupe/src/shell.rs`: `pub struct Palette` (about line 373, 14 `Color32` fields:
    `panel`, `card`, `extreme`, `inactive`, `hovered`, `active`, `text`, `weak_text`, `border`,
    `accent`, `selection`, `selection_text`, `warning`, `error`); `const fn grey` (line 398);
    `pub fn palette(theme: Theme) -> Palette` (about line 403); `pub fn settings_card(palette:
    &Palette)` (about line 441, corner radius 4, a 1.0 stroke); `pub mod image_area` (about line
    450) with the consts `BACKGROUND` (0x20), `CELL` (0x40), `TEXT`, `WEAK_TEXT`, `MARKED` and the
    thumbnail buttons' colours; `pub fn visuals(theme: Theme) -> egui::Visuals` (about line 546)
    builds egui's visuals from `palette(theme)`. Tests: `visuals_use_the_palette` (about line
    1557), the contrast tests and `non_text_pairs` (about line 658) read `palette` and the
    consts. `lib.rs` re-exports shell's names up to about line 204.
  - `crates/pw-loupe/src/main.rs`: `const BACKGROUND = image_area::BACKGROUND` (line 199),
    `const MARKED_BLUE = image_area::MARKED` (line 206), `const MARKED_FILL` (line 207). Their
    uses: `BACKGROUND` at about lines 4945, 8059, 11158, 11222; `MARKED_FILL` at about line 14694;
    `image_area::CELL` at about line 14696, both in `paint_cell` (about line 14678, already
    `#[allow(clippy::too_many_arguments)]`, called at about lines 5109 and 8079). `MARKED_BLUE`
    as `Stroke::new(2.0, MARKED_BLUE)` at about lines 14761 (a marked cell's frame) and 14769
    (the current cell's frame), both in `paint_cell`, and at about lines 8103 (the compare's dashed
    held frame) and 11359 (the compare's current frame).
    `palette(…)` is called per frame at about lines 2712 and 10376 (`self.settings.shell.theme`)
    and 7752, 12789, 15164, 15271, 15677 (`shell.theme`); the library's bands use
    `colours.extreme` and `colours.accent` (about line 15092). The visuals are set once, in
    `eframe::run_native`'s closure (about line 16553): `set_visuals_of` for both themes, then
    `all_styles_mut(apply_text_sizes)`. `App::ui` (about line 16029) draws the one viewport, so a
    window drawn there shows over the contact sheet and the preview alike. The `use pw_loupe::{…}`
    list is at about lines 72–82.
  - egui 0.37: `Context::set_visuals_of` (replaces the whole `style.visuals`), `all_styles_mut`,
    `copy_text(String)`, `Ui::color_edit_button_srgba(&mut Color32)`, `WidgetVisuals`'s
    `corner_radius` and `bg_stroke`; egui's dark widgets have `corner_radius` 6 for `inactive`,
    `hovered`, `active` and `open` and 4 for `noninteractive`; `Spacing::default()` has
    `item_spacing` `vec2(8.0, 3.0)` and `button_padding` `vec2(8.0, 2.0)`. No new dependency.
  - `Ctrl+Shift+F12` is not in `keymap.rs` and not used anywhere in `pw-loupe`.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/style_lab.rs` (new),
  `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/shell.rs`, `crates/pw-loupe/src/main.rs`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — a design across the whole shell's look (a process-wide override read by the
  palette and the image area), code gated so a release build has neither it nor a warning, and
  `main.rs` is about 21,100 lines.
- **What:**
  1. **The image area's colours** (`shell.rs`, `image_area`): `pub struct ImageAreaColours {
     background, cell, marked, marked_fill }` (`Color32`, `Clone`, `Copy`, `PartialEq`, `Debug`)
     with `pub const fn today() -> Self` giving `BACKGROUND`, `CELL`, `MARKED` and today's
     `MARKED_FILL`, which moves from `main.rs` into `image_area` with its value. The consts stay
     for the tests that name them.
  2. **The values** (`style_lab.rs`, new, plain Rust): `pub struct LabValues` with `dark: Palette`,
     `light: Palette`, `image: ImageAreaColours`, `corner_radius: u8`, `border_width: f32`,
     `marked_width: f32`, `item_spacing: egui::Vec2`, `button_padding: egui::Vec2`.
     `impl Default for LabValues` gives exactly today's values: the palettes from
     `shell::palette_today` (point 4), `ImageAreaColours::today()`, `corner_radius: 6`,
     `border_width: 1.0`, `marked_width: 2.0`, `item_spacing: vec2(8.0, 3.0)`, `button_padding:
     vec2(8.0, 2.0)`. So the program looks the same until a control is moved.
  3. **The pure functions** (`style_lab.rs`):
     - `pub fn palette_from(theme: Theme, lab: Option<&LabValues>) -> Palette`: the lab's palette
       of that theme, or `palette_today(theme)`;
     - `pub fn image_area_from(lab: Option<&LabValues>) -> ImageAreaColours`;
     - `pub fn apply_shapes(style: &mut egui::Style, lab: &LabValues)`: on the widget states
       `inactive`, `hovered`, `active` and `open`, `corner_radius` and the `bg_stroke` width; on
       `noninteractive`, the `bg_stroke` width only (the separators); `spacing.item_spacing` and
       `spacing.button_padding`. Nothing else: not `fg_stroke`, `window_stroke`, the selection,
       `noninteractive`'s radius or `settings_card`. This is the only place the lab's shapes and
       spacing are applied; `visuals()` reads the lab only through `palette`;
     - `pub fn values_text(lab: &LabValues) -> String`: every value on its own line as Rust, in
       the order of the struct, with the struct's path as the name: `dark.panel: grey(0x26)`,
       `dark.accent: Color32::from_rgb(0x4c, 0x8d, 0xff)`, `image.marked_fill:
       Color32::from_rgba_premultiplied(…)`, `corner_radius: 6`, `item_spacing: vec2(8.0, 3.0)`.
       A grey colour (r = g = b, opaque) is written `grey(0x..)`.
  4. **Today's palette** (`shell.rs`): today's body of `palette` becomes `pub(crate) fn
     palette_today(theme: Theme) -> Palette` (and `grey` `pub(crate)` if `style_lab` uses it);
     `pub fn palette(theme)` returns `style_lab::palette_from(theme, style_lab::current().as_ref())`.
     Nothing is written twice.
  5. **The override** (`style_lab.rs`): `pub fn current() -> Option<LabValues>`. In a debug build
     it reads `#[cfg(debug_assertions)] static LAB: RwLock<Option<LabValues>>` (a poisoned lock
     is read as `None`, no `unwrap`, rule 4); a `#[cfg(not(debug_assertions))]` body returns `None`.
     `#[cfg(debug_assertions)] pub fn set(values: Option<LabValues>)`. `apply_shapes`,
     `values_text`, `set`, the `RwLock` import and their re-exports in `lib.rs` and imports in
     `main.rs` carry `#[cfg(debug_assertions)]`, so a release build has no unused item or import.
     No test calls `set` (the shell's tests read `palette` and run in parallel).
  6. **Read through the override** (`main.rs`): the four `BACKGROUND` uses read
     `image_area_from(current().as_ref()).background`; `paint_cell` gets one more parameter,
     `image: &ImageAreaColours`, read once per frame by its two callers, for `marked_fill`,
     `cell` and the marked frame. The marked cell's and the current cell's frames (about lines
     14761 and 14769) take `marked` and `marked_width` (pass `marked_width` beside `image`, or put both in one small
     struct, the agent's choice). The compare's frames (about lines 8103 and 11359) stay
     `Stroke::new(2.0, MARKED_BLUE)`.
  7. **The window** (`main.rs`, `#[cfg(debug_assertions)]`, drawn from `App::ui`):
     `Ctrl+Shift+F12` opens and closes a window "Style Lab" (an `egui::Window`, resizable,
     scrolling). Sections: **Dark**, **Light** (a colour button per `Palette` field, labelled with
     the field's name), **Image area** (the four colours), **Shapes** (sliders: corner radius 0–12,
     border width 0.0–2.0, marked frame width 1.0–6.0), **Spacing** (sliders: item spacing x and y
     0–16, button padding x and y 0–16). The first change makes the lab's values current
     (`set(Some(…))`); after each change both themes' visuals are set again
     (`set_visuals_of(theme, visuals(theme))`), then `all_styles_mut` runs `apply_text_sizes` and
     `apply_shapes` (after `set_visuals_of`, which replaces the visuals), and the program
     repaints. Buttons at the bottom: **Copy Values** (`ctx.copy_text(values_text(…))`) and
     **Reset** (`set(None)`, visuals and styles set again as at start). Closing the window keeps
     the values until the program ends; nothing goes to `settings.txt` or any file.
  8. **Texts:** the window is never in a release build, so its labels are not user texts under
     rule 13 (approved by the owner 2026-11-29, ADR 0017 §6.8): the struct's field names and the section and button names above,
     in English, as literals in the window's own function in `main.rs`, and nothing else. No
     entry in `docs/glossary.md`.
- **Tests to add** (`style_lab.rs`, `#[cfg(test)]`, on the pure functions, never on the static):
  1. `LabValues::default()`'s `dark` and `light` equal `palette_today(Theme::Dark)` and
     `palette_today(Theme::Light)`, and its `image` equals `ImageAreaColours::today()`.
  2. `palette_from(theme, None)` is `palette_today(theme)`; `palette_from(Theme::Dark, Some(&lab))`
     with a changed `dark.panel` gives that panel, and `Theme::Light` gives `lab.light`.
  3. `apply_shapes` with `corner_radius: 9`, `border_width: 0.0`, `item_spacing: vec2(12.0,
     6.0)` sets them on `inactive`, `hovered`, `active` and `open` and on `spacing`;
     `noninteractive`'s `bg_stroke` width is 0.0 and its `corner_radius` is unchanged.
  4. `values_text(&LabValues::default())` has 37 lines (14 × 2 + 4 + 5) and contains
     `dark.panel: grey(0x26)`, `light.accent: Color32::from_rgb(0x1f, 0x5f, 0xc8)` and
     `image.cell: grey(0x40)`.
  5. The existing `visuals_use_the_palette` and contrast tests pass unchanged.
- **Not in this task:** any new look (that is U19, after the owner's choices); new drawing such as a
  cell shown only under the pointer, a glow, icons, bold fonts or the inspector's layout
  (ADR 0017 §6.8 says why); saving the lab's values; the lab in a release build; egui's own
  settings window (`Context::style_ui`).
- **Rules:** rules 1–13 of `docs/tasks/README.md`; no `Cargo.toml` change.
- **Done when:** `.\tools\check.ps1` is all OK; `cargo build --workspace --release` builds without
  a warning (`check.ps1` builds only the debug profile, where the lab exists); `git diff --stat`
  shows only the files above; and the report says how the window was tried in `cargo run`
  (opened, a colour changed and seen, Reset, Copy Values pasted).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added by the reviewer at the owner's request (ADR 0017 U18); placed after ADR 0020 C2, since T375–T377 change `pw-loupe` too and one agent works at a time. Cold read (a fresh agent): doable with the named files; fixed the test's name (`visuals_use_the_palette`), `palette_today` `pub(crate)`, `ImageAreaColours` placed in `shell::image_area`, the corner radius and border width limited to the four widget states (and `noninteractive`'s border), applied only in `apply_shapes`, `paint_cell`'s new parameter and callers, the compare's frames left at 2.0, the `cfg` gates on re-exports and imports and a release `current()`, `image.` in the copied names, no test calls `set`, and the release build's check |
| 2026-11-29 | Blocked | Moved by the owner after ADR 0020 C5 (order 6a): ADR 0020 is finished first. Before Open, check the line numbers above against `main.rs` and `shell.rs` as C2–C5 left them |
| 2026-12-01 | Open | ADR 0020 C5 is done. The line numbers brought up to date; the code the task names is otherwise as it was when the cold read was done (`git diff 6095db4 HEAD` of `shell.rs` and `main.rs`: only moved), so no new cold read. Made clear: the second frame in `paint_cell` is the current cell's, and both take the lab's `marked` and `marked_width` |
| 2026-12-01 | Ready for review | Done by the agent (Opus). `shell.rs`: `palette_today` (today's body), `palette` reads `style_lab::palette_from(theme, current())`; `image_area::MARKED_FILL` (moved from `main.rs`) and `ImageAreaColours` with `today()`. `style_lab.rs` (new): `LabValues` and its `Default`, `palette_from`, `image_area_from`, `current` (a release body returns `None`); debug only: `apply_shapes`, `values_text`, `set` and the `RwLock` static; 4 tests (the two that call debug-only functions also carry `#[cfg(debug_assertions)]`). `lib.rs`: the module and its re-exports, the debug-only ones gated. `main.rs`: `BACKGROUND` and `MARKED_FILL` consts removed, the four background fills read `image_area_from(current())`, `paint_cell` takes `&ImageAreaColours` and `marked_width` (read once per frame by its two callers, `marked_width` from `current().unwrap_or_default()`), the compare's frames left at `Stroke::new(2.0, MARKED_BLUE)`; `draw_style_lab` (opened state in egui's temp data, so `Loupe` has no new field), `style_lab_colours`, `restyle_for_lab`, called first in `App::ui` so the key is taken before anything else. The existing check `the_drawing_code_passes_no_string_literal_to_a_text_call` caught `ui.button("Copy Values")`; the two button names are now local variables in the window's function (point 8), the check unchanged. `docs/test-inventory.md`: the `pw-loupe` row (`src/style_lab.rs`, the four tests, 1809 → 1813). Tried in the debug build: Ctrl+Shift+F12 opened the window, `dark.panel` changed to a red and the panels, bars and the window turned red while the image area stayed grey, corner radius 12 rounded the buttons, Copy Values gave 37 lines (`dark.panel: Color32::from_rgb(0xb5, 0x58, 0x58)`, the rest today's), Reset gave today's look back, Ctrl+Shift+F12 closed it. `cargo build --workspace --release`: no warning. check.ps1: fmt, personal data, audit, tests, clippy all OK; `Mode: ordinary`, `PW_TESTDATA: set`; Tested state HEAD a1d7f61, files 45b156c9…a0, unchanged during the run. No ignored run (the task needs none) |
| 2026-12-01 | Done | Reviewed, no change by the reviewer: the lab's defaults equal today's look (egui's radius 6 of the four widget states, `visuals()`'s 1.0 borders, the default spacing), so the first change and Reset change nothing else; `Id::unique` is a fixed hash, so the open state is kept. The reviewer's `.\tools\check.ps1`: all OK, 3257 passed, 0 failed, 122 ignored, the same `HEAD` and `files` as the row above, unchanged during the run; the four new tests ran. `cargo build --workspace --release`: no warning. Left for U18: the owner's hand check |
