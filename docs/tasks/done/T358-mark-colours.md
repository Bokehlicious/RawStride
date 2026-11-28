# T358. ADR 0027 W7: the colours of the clipping marks and the focus marking — Done

- **Why:** ADR 0027 §3.7 and W7-Q5, W7-Q8, W7-Q10 (answered by the owner 2026-11-28, ADR 0027
  §4.7). The clipped highlights are drawn red, the deep shadows blue and the focus marking green,
  as constants. This task makes the three colours settings, each chosen from **eight named
  colours**, in the section Marks that T357 adds to the page Preview. The fourth task of W7's
  chain T355 → T356 → T357 → **T358** → T359. Waits for T357.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-loupe/src/clipping.rs`: `HIGHLIGHT_RGBA` (red), `SHADOW_RGBA` (blue),
    `CLEAR_RGBA`; `cell_rgba(bits, choice)` (about line 47); `overlay(map, choice, max_side)`
    (about line 85); `OverlayCache::texture(map, choice, max_side, make)` (about line 155), which
    makes the texture again only when the map (`Arc::ptr_eq`), the choice or `max_side` changes;
    the tests (about line 200) use the constants.
  - `crates/pw-loupe/src/focus.rs`: `FOCUS_RGBA` (green), `focus_overlay(map, max_side)` (about
    line 22), `FocusCache::texture(map, max_side, make)` (about line 89, the same rule), the
    tests (about line 148).
  - `crates/pw-loupe/src/main.rs`: the caches `clip_overlay`, `focus_overlay` (about line 1970)
    and the compare's `second_clip_overlay`, `second_focus_overlay` (about line 1722), drawn
    through a function taking `clip_overlay` and `focus_overlay` (about line 10954); the page
    Preview's sections and `save_settings_window` with its named list of fields (as T357 left
    them).
  - `crates/pw-loupe/src/settings.rs`: the keys, `ShellSettings`, the parse and the writer, as
    T357 left them.
  - `crates/pw-loupe/src/shell_text.rs`: `SettingsText` and `settings_text`.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/clipping.rs`,
  `crates/pw-loupe/src/focus.rs`, `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/shell_text.rs`,
  `crates/pw-loupe/src/lib.rs` (only the re-export of `mark_colour_name` in the
  `pub use shell_text::{…}` list, about line 185), `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — five code files and `main.rs`'s drawing path (more than the four files
  Sonnet allows; changed after the cold read, README "Model").
- **What:**
  1. **The colours** (W7-Q5): in `clipping.rs` a public enum `MarkColour` (`Clone, Copy, Debug,
     PartialEq, Eq`) with `Red, Orange, Yellow, Green, Cyan, Blue, Magenta, White` in that order,
     `MarkColour::ALL` (the eight in order) and `fn rgba(self) -> [u8; 4]`, opaque:
     Red (255, 0, 0), Orange (255, 128, 0), Yellow (255, 255, 0), Green (0, 255, 0),
     Cyan (0, 255, 255), Blue (0, 0, 255), Magenta (255, 0, 255), White (255, 255, 255). A public
     `MarkColours { highlights, shadows, focus }` (`Clone, Copy, Debug, PartialEq, Eq`) with
     `MarkColours::DEFAULT` = Red, Blue, Green (today's colours). `HIGHLIGHT_RGBA`, `SHADOW_RGBA`
     and `FOCUS_RGBA` are removed and their uses take the colours; `CLEAR_RGBA` stays. The doc
     comments that say red, blue or green (`clipping.rs` about lines 10–13, 36, 44–46; `focus.rs`
     about lines 12 and 16) say "the chosen colour" instead.
  2. **The overlays:** `cell_rgba` and `overlay` take the `MarkColours` (they use `highlights`
     and `shadows`), `focus_overlay` a `MarkColour`. `OverlayCache::texture` takes the
     `MarkColours` and `FocusCache::texture` a new `MarkColour` parameter; each `Kept` stores
     them, and the texture is made again when they differ from the kept texture's (as for the
     choice), so a new colour shows on the next frame after Save. The same colour may be chosen
     twice (W7-Q5); a joined cell with both bits still draws the highlights.
     **Existing tests:** the tests of `clipping.rs` and `focus.rs` that use the removed constants
     or call these functions are updated mechanically, and only so: the constant becomes the
     default colour's `rgba()` (for example `FOCUS_RGBA` → `MarkColour::Green.rgba()`) and the
     calls get `MarkColours::DEFAULT` or `MarkColour::Green`. What they check does not change
     (an exception to rule 5 named by this task).
  3. **Settings:** `ShellSettings` gains `mark_colours: MarkColours`, saved as
     `highlight_colour`, `shadow_colour` and `focus_colour` after `focus_threshold`, each one of
     the lower-case values `red`, `orange`, `yellow`, `green`, `cyan`, `blue`, `magenta`, `white`
     (file values, not user text: two functions in `settings.rs` as `theme_value` and
     `parse_theme`). A missing key keeps the default; another value keeps the default and gives
     one problem with `bad("red, orange, yellow, green, cyan, blue, magenta or white")`.
     **Existing tests:** the tests that compare the whole written file or its end
     (`settings.rs` about lines 1337, 2538, 2705, 2755, 3036 and 3181) get the three new lines in
     their expected text, and `changed_shell()` (about line 1483, a full `ShellSettings` literal)
     gets `mark_colours` with colours other than the defaults; nothing else in them changes (an
     exception to rule 5 named by this task).
  4. **The section Marks** (T357's) gains, after the focus threshold, three choices (an
     `egui::ComboBox` each) labelled **"Clipped highlights colour"**, **"Deep shadows colour"**
     and **"Focus marking colour"** (so they differ from T357's slider "Deep shadows"). Each
     lists the eight colours by name; each row is a `ui.horizontal` with a swatch, a 12 × 12
     point square filled with the colour and outlined with 1 point in the text colour (so White
     shows), then a `selectable_value` with the name. The closed box shows the name only.
     **Texts** (rule 13): three new `SettingsText` cases `HighlightColour`, `ShadowColour`,
     `FocusColour` in `settings_text`, and one new function in `shell_text.rs`,
     `mark_colour_name(MarkColour) -> &'static str` ("Red", "Orange", "Yellow", "Green", "Cyan",
     "Blue", "Magenta", "White"). Restore Defaults (`restore_preview` in `main.rs`) also sets
     `chosen.shell.mark_colours = MarkColours::DEFAULT`. `save_settings_window` takes
     `mark_colours` into its list of fields.
  5. **Drawing with them:** `ImageAreaShown` (`main.rs` about line 10880) gains
     `mark_colours: MarkColours`, filled by both its callers (the preview, about line 10648, and
     the compare's second side, about line 10698) from the saved settings; `draw_image_area`
     passes it to the two caches' `texture` calls.
  6. **Glossary:** in the Marks row T357 added, the three labels and the eight colour names; the
     rows of the clipping overlays and of the focus marking (about lines 266–267: "marked in
     green") say the colours are chosen in Settings ▸ Preview ▸ Marks (defaults red, blue,
     green). Named in the report.
- **Tests to add:** `clipping.rs`: each colour's `rgba`; `cell_rgba` with chosen colours; the
  same colour for highlights and shadows; `OverlayCache::texture` makes the texture again when a
  colour changes and not when it is the same; `focus.rs`: the same for the focus colour;
  `settings.rs`: the three keys written and read back for every colour, a bad value keeps the
  default with one problem, the whole-file tests list the new keys; `shell_text.rs`: the labels
  and the eight names. The drawing is checked by the owner.
- **Not in this task:** the focus point's colour (W9 adds it to this section, §3.9); the
  histogram's channel colours; the marks' opacity.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added; waits for T357, the cold read and the chain review |
| 2026-11-28 | Blocked | Cold read: the swatch, the text cases (`SettingsText` cases and `mark_colour_name`), the exact problem string, the labels "… colour" (apart from T357's slider "Deep shadows"), the `Kept` fields, `ImageAreaShown::mark_colours` and its two callers, the Restore Defaults line, glossary rows 266–267 and the mechanical update of the existing tests (an exception to rule 5) written in; Model moved to Opus (five code files) |
| 2026-11-28 | Blocked | Chain review (T355–T359): `lib.rs` added (the re-export of `mark_colour_name`); `changed_shell()` and the six whole-file settings tests named, with the mechanical update allowed |
| 2026-11-28 | Open | T357 Done; set to Open by the reviewer |
| 2026-11-28 | Ready for review | Added and persisted the eight colour choices for each mark, applied them in the preview and Compare, and added nine tests. The full check passed with 2982 passed, 116 ignored and 0 failed. The drawing awaits the owner's hand check. |
| 2026-11-28 | Done | Reviewed: every point of What and the tests done as written; the existing tests changed only mechanically (points 2 and 3). Besides the points: `ctx.request_repaint()` after Save in `main.rs`, so the new colours show at once; accepted. The compare's two sides share one `ImageAreaShown`, so one field fills both. No extra code review: one crate, six code files. `.\tools\check.ps1` run by the reviewer: all OK, 2982 passed, 116 ignored, no clippy warnings. CHANGELOG line under Added. Leftovers: none. The drawing awaits the owner's hand check of W7 |
