# T592. ADR 0028 L9-Q13: the map light in both themes — Done

- **Why:** ADR 0028 L9-Q13, §4.12 (owner, 2026-12-17, L9's hand check): the light map was clearer
  than the dark one, both the built-in map and the street map, whose inverted tiles lose contrast
  and some of their colours. The map is now light in both themes, a little darker in the dark
  theme so that it does not glare; street map tiles are never inverted. Changes L3-Q3 and L9-Q4.
- **Crates:** `rawstride-map`, `rawstride`. **Files:** `crates/rawstride-map/src/tile_colours.rs`,
  `crates/rawstride-map/src/tests.rs`, `crates/rawstride/src/map_draw.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — two crates (`reviewing.md` §6 point 3).
- **Looks like:** the light theme's map (`map_colours(Theme::Light)`, `MapBackground::paint`), a
  little darker; the filmstrip and the rest of the window keep the dark theme.
- **What:** (find functions by name; line numbers move)
  1. **The built-in map's colours** (`map_colours` in `map_draw.rs`): `Theme::Dark` returns the
     light theme's colours with each RGB channel multiplied by 0.88 and rounded, for `sea`, `land`,
     `lake`, `coast`, `border` and `halo`; `label` and `ring` are the light theme's unchanged. That
     gives `sea` and `lake` `#b4c2ca`, `land` `#d4d2cc`, `coast` `#79888f`, `border` `#94866b`,
     `halo` `#dadada`, `label` `#303030`, `ring` `#202020`. The function stays `const` (the values
     written out, with a comment naming the 0.88 rule). The light theme is unchanged.
  2. **The marked current pin's outer ring** (`outer_ring`): `MapPinStyle::Marked.colours().0` in
     both themes (the light theme's choice today); its `theme` parameter goes, and its one caller,
     `paint_pins`, follows (it keeps its own `theme` for `map_colours(theme).ring`).
  3. **The street map's tiles** (`tile_colours` in `tile_colours.rs`): `TileTheme::Dark` gives HSL
     lightness `0.88 × lightness` and saturation `0.75 × saturation`, no inversion;
     `TileTheme::Light` is unchanged. The enum's doc comment says that both themes give a light
     map, the dark one a little darker (ADR 0028 L9-Q13). `TileTheme`, `tile_theme` and the
     worker's `set_theme` stay as they are: a theme change still colours the tiles anew.
- **Tests to change** (only these, only as said; README rule 5):
  - `tile_colours_keep_hue_and_alpha_in_both_themes` (`rawstride-map/src/tests.rs`): the `Dark`
    row's expected values become `[0, 0, 0, 17, 224, 224, 224, 32, 28, 28, 196, 128, 14, 99, 14,
    255]` (the new formula, same ±1 tolerance per colour channel); the `Light` row and the rest
    unchanged.
  - `current_overrides_marked_fill_and_only_a_marked_current_pin_has_the_outer_ring`
    (`map_draw.rs`): the ring's colour is `MapPinStyle::Marked.colours().0` in both themes (the
    `match theme` with `image_area::MARKED` goes); the `THEMES` loop and its contrast checks against
    `land` and `sea` stay.
- **Tests to add** (`map_draw.rs`):
  - the map is light in both themes: for `Theme::Dark`, `sea`, `land`, `lake`, `coast`, `border` and
    `halo` equal the light theme's channel × 0.88, rounded (exact), and `label` and `ring` equal the
    light theme's; `land` and `sea` are light in both themes:
    `contrast_ratio(colour, Color32::BLACK) > 9.0` (relative luminance above 0.4; `luminance` in
    `shell.rs` stays private);
  - with `TileTheme::Dark` a white pixel becomes `[224, 224, 224]` and a black one stays black,
    alpha unchanged in both (in `rawstride-map/src/tests.rs`, beside the test above), so the tile
    is light, not inverted.
  The existing contrast test `map_labels_and_pins_have_contrast_in_both_themes` must pass unchanged
  with the new colours.
- **Not in this task:** a setting to choose a dark map (L9-Q13: not now); the filmstrip's colour
  (unchanged); the Map view's zoom and Show All buttons (`map_controls`), which keep the window
  theme's button style over the light map, seen at the hand check; the owner's hand check of L9-Q13 (pins, groups and place names on the light map in
  the dark theme).
- **Rules:** `docs/tasks/README.md`. No new dependencies; no new user-visible texts.
  `docs/test-inventory.md` has very long lines: change its rows by a script (counts +1 in the
  `rawstride-map` row and +1 in the `rawstride` row, and the descriptions of the changed tests).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Open | Added from L9's hand check (owner, 2026-12-17: the light map is clearer in the dark theme too; ADR 0028 L9-Q13). The 0.88 factor keeps the marked ring's contrast against the dimmed sea above 3:1 (about 3.2; 0.85 gives 2.99) |
| 2026-12-17 | Open | Cold read: every hex value and expected tile value checked against the rules and the code; the existing contrast tests and the `main.rs` tests that find the map by `map_colours(Theme::Dark)` follow the new values; every map drawing (Map view, Location section's small map, attribution, fault line, place names) goes through `map_colours` or `tile_theme`. Changed: the lightness test through `contrast_ratio` against black, since `luminance` is private in `shell.rs`; `outer_ring`'s one caller named; alpha checked in the tile test; the test-inventory counts per crate; the Map view's buttons named under Not in this task |
| 2026-12-17 | Ready for review | `map_colours(Theme::Dark)` the light theme's × 0.88 (label and ring the light theme's); `outer_ring` without `theme`, always the marked fill; `TileTheme::Dark` 0.88 × lightness, 0.75 × saturation, no inversion. Tests: two changed as written, `the_map_is_light_in_both_themes_a_little_darker_in_the_dark_one` and `a_dark_theme_tile_is_light_and_not_inverted` added; test-inventory counts (`rawstride` 2785, `rawstride-map` 59, total 4662) and descriptions. `check.ps1` all OK: 4662 passed, 0 failed, 145 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 295802b61c48d4736412bdd4a909760f89760778, files 1451a08e2cc5a034d7cc46111c8d841ab46196a12c20337f7d19023948af514a, unchanged during the run |
| 2026-12-17 | Done | Review: the diff follows every point; the dark hex values recomputed from the light theme × 0.88 and the dark tile test values from the formula by hand; only the named files changed. Extra code review (`reviewing.md` §8 point 3, two crates): `/code-review` medium, no findings. The reviewer's `check.ps1` all OK: 4662 passed, 0 failed, 145 ignored, no clippy warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 295802b, files 1451a08e…af514a (as the agent's run), unchanged during the run. Decision already in ADR 0028 (L9-Q13, §4.12, L3-Q3 and L9-Q4 marked changed). `CHANGELOG.md`: the Map view's Added line says the street map is light in both themes instead of "in the theme's colours". Leftovers: the Map view's buttons over the light map (Not in this task) are looked at in the owner's hand check of L9-Q13, which the step's row in `plans/adr-0018-0025-steps.md` now awaits |
| 2026-12-17 | Done | The owner's hand check of L9-Q13: approved (the light map in the dark theme with its pins, groups, place names and the Map view's buttons). Backlog sort: T592 added nothing to `known-limits.md` or `backlog.md` |
