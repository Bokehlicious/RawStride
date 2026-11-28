# T359. ADR 0027 W7: the histogram's EV scale — Done

- **Why:** ADR 0027 §3.7 and W7-Q6, W7-Q7, W7-Q10 (answered by the owner 2026-11-28, ADR 0027
  §4.7). The histogram's horizontal axis is the "Standard" one: the RAW values on an sRGB-like
  curve, a JPEG's or TIFF's own 8-bit values. This task adds the choice **EV**, an axis in stops
  from the deep-shadow level to clipping, so the headroom below clipping can be read in stops.
  It is made from the 256 bins the statistics already have; nothing is counted again. The last
  task of W7's chain T355 → T356 → T357 → T358 → **T359**. Waits for T358.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-libraw/csrc/pwlr.cpp`, for the meaning of a RAW bin only (not changed):
    `pwlr_curve(x)` (the sRGB curve: `12.92·x` up to 0.0031308, else `1.055·x^(1/2.4) − 0.055`)
    and `pwlr_levels`: a value's bin is `floor(pwlr_curve(x) · 256)`, at most 255, where `x` is
    the value above black divided by the span to the white level and multiplied by the channel's
    white balance multiplier (so `x` can pass 1; those values land in bin 255).
  - `crates/pw-loupe/src/histogram.rs`: `HISTOGRAM_BINS` = 256; `HistogramView` (about line 45:
    `bars`, `source`, `clipped`, `deep_shadows`); `histogram_panel(statistics)` and
    `histogram_view(statistics)` (about lines 56 and 67); `histogram_bars(histogram)` (about line
    92: each bin as its share of its channel, scaled to the highest bin with the two end bins left
    out of the scale, an end bin above it drawn at full height); `HistogramInspector::shown`
    (about line 637), which gives the inspector's panel.
  - `crates/pw-loupe/src/main.rs`: `draw_histogram(ui, panel)` (about line 14204: 256 bars at the
    column's width over `HISTOGRAM_BACKGROUND`, `HISTOGRAM_HEIGHT` = 96); the call of
    `histogram_panel` for the preview's column (about line 7008) and of the inspector's `shown`;
    the page Preview's sections, Restore Defaults and `save_settings_window`'s named list of
    fields (as T357 and T358 left them).
  - `crates/pw-loupe/src/settings.rs` and `crates/pw-loupe/src/shell_text.rs` as T358 left them;
    `ShellSettings::levels.shadow_ev` (T357) is the deep-shadow level, and every `Statistics`
    carries the levels it was counted with (`Statistics::levels`, T356).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/histogram.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/shell_text.rs`, `crates/pw-loupe/src/lib.rs` (the re-exports of
  `HistogramScale`, about line 103; `main.rs` is a binary that imports
  through `pw_loupe::`), `docs/glossary.md`, `docs/test-inventory.md` (rule 12), and this
  task's own file (status and log).
- **Model:** Opus — five code files, more than the four Sonnet allows (changed after the cold
  read, README "Model").
- **What:**
  1. **The setting** (W7-Q6): a public enum `HistogramScale { Standard, Ev }` in `histogram.rs`,
     default `Standard`; `ShellSettings` gains `histogram_scale`, saved as `histogram_scale`
     (`standard` or `ev`) after `focus_colour`; a missing key keeps the default, another value
     keeps it and gives one problem with `bad("standard or ev")`. **Existing tests:** the tests
     that compare the whole written file or its end (`settings.rs` about lines 1337, 2538, 2705,
     2755, 3036 and 3181) get the new line in their expected text, and `changed_shell()` (about
     line 1483, a full `ShellSettings` literal) gets `histogram_scale: HistogramScale::Ev`;
     nothing else in them changes (an exception to rule 5 named by this task).
  2. **The EV bars** (W7-Q7): a public function
     `histogram_bars_ev(histogram: &[[u64; HISTOGRAM_BINS]; 3], shadow_ev: u8) -> HistogramBars`.
     With `E` = `shadow_ev` (5–12; a value outside is clamped into it):
     - input bin `b` covers the linear values `[lin(b / 256), lin((b + 1) / 256))`, where `lin`
       is the inverse of the sRGB curve above (`y / 12.92` up to 0.04045, else
       `((y + 0.055) / 1.055)^2.4`); its EV interval is `[log2(low), log2(high))`, its upper end
       clamped to 0 (bin 255 also holds values above white after the white balance). **Bin 0**
       (lower end −∞) goes wholly to the leftmost bar. The same rule is used for a JPEG's and a
       TIFF's 8-bit bins, whose bin `b` is really the single value `b / 255`; the shift of less
       than one code is accepted, and their top value counts as 0 EV (W7-Q7);
     - the axis has 256 output bars from −E EV (left edge) to 0 EV (right edge), each `E / 256` EV
       wide. Each input bin's count is shared among the output bars by how much of its EV interval
       falls in each; the part below −E goes to the leftmost bar. Everything is computed in `f64`,
       and a bar index is clamped to 0..=255. Bins 1 to about 10 are each about one EV wide and
       are spread over many bars at E = 12; that is expected;
     - the output bars (fractional counts, `f64`) are then made into heights by the same rule as
       `histogram_bars` (share of the channel, scaled to the highest bar with the two end bars
       left out, an end bar above it at full height): that part of `histogram_bars` is moved into
       a private helper that takes per-bar `f64` values, used by both, so `histogram_bars` gives
       the same heights as before.
  3. **The ticks:** `HistogramView` gains `ticks: Vec<f32>`: empty in Standard; in EV the places
     of −(E − 1), …, −2, −1 EV as fractions of the width from the left, in that order (left to
     right; `(E − k) / E` for −k EV, so for E = 8: 1/8, 2/8, …, 7/8). The `HistogramScale` is
     passed to `histogram_view`, `histogram_panel` and `HistogramInspector::shown`, so the
     preview's column (`histogram_for`, `main.rs` about line 7008) and the inspector (about line
     10138) draw the same scale, from `self.settings`. **E is taken from the statistics' own
     `levels.shadow_ev`** (T356), not from the settings, so the axis matches the texts under it
     (T357) also while a stale result is shown.
     **Existing tests** that call these three functions (about 40 calls in `histogram.rs`, among
     them the helper `ready()` about line 845) get `HistogramScale::Standard` as the new argument;
     nothing else in them changes (an exception to rule 5 named by this task). `draw_histogram`
     draws a 1-point vertical line at each tick over the bars, in
     `egui::Color32::from_white_alpha(40)` (the histogram's background is dark in both themes).
     The texts under the histogram are unchanged.
  4. **The section Histogram** on the page Preview, after Marks (W7-Q10): a heading "Histogram"
     and a choice "Scale" with two radio buttons "Standard" and "EV", and a note under it:
     "EV shows the stops below the white level, down to the deep-shadow level." Texts from
     `settings_text` (rule 13). Restore Defaults restores Standard. `save_settings_window` takes
     `histogram_scale` into its list of fields; it applies at the next frame (nothing is read
     again).
  5. **Glossary:** "Histogram scale", "Standard" and "EV" (as the scale's values), named in the
     report.
- **Tests to add:** `histogram.rs` (the fractional counts before the scaling are tested through
  a private function that returns them, with a tolerance of 1e-9 relative to the input count):
  `lin` is the inverse of the sRGB curve at a few points (the test carries its own copy of the
  curve's formula, since the curve itself lives in the C++ shim); all pixels in bin 255 give the
  rightmost bar only, for E = 5 and E = 12; all in bin 0 the leftmost only, also at E = 12; the
  fractional counts of any histogram add up to its pixel count; **bin 128** (EV interval about
  [−2.2240, −2.1998)) puts about 0.218 of its count in bar 184 and 0.782 in bar 185 at E = 8,
  and about 0.700 in bar 142 and 0.300 in bar 143 at E = 5 (reviewer's figures; the test may
  compute them from the formula, within 1e-3); bin 1 (about [−11.69, −10.69)) goes wholly to
  the leftmost bar at E = 8 and into bars 6–27 at E = 12; the ticks for E = 8 are
  `[0.125, 0.25, …, 0.875]` in that order, for E = 5 four, and none in Standard; a
  `shadow_ev` of 3 or 20 is clamped to 5 or 12; `histogram_bars` gives the same heights as
  before the helper was moved out. `settings.rs`: the key written and read back, a bad value keeps the
  default with one problem, the whole-file tests list it. `shell_text.rs`: the section's texts.
  The drawing is checked by the owner.
- **Not in this task:** numbers on the axis; a vertical log scale; any change to how the
  statistics are counted.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added; waits for T358, the cold read and the chain review |
| 2026-11-28 | Blocked | Cold read: `lib.rs` added; `HistogramAxis` passed to `histogram_view`, `histogram_panel` and `shown`, with a mechanical update of the existing calls allowed; bin 0 wholly to the leftmost bar, bin 255's upper end clamped, `f64` and a shared helper for the heights; the JPEG/TIFF approximation stated; the tick order, colour and a concrete bin-128 example with tolerances; Model moved to Opus (five code files) |
| 2026-11-28 | Blocked | Chain review (T355–T359): `HistogramAxis` dropped; the scale is passed and E comes from `Statistics::levels`, so the axis matches the texts; `bad("standard or ev")`, `changed_shell()` and the six whole-file settings tests named; the note says "below the white level" (W7-Q2). The axis's 0 EV is the white level after the white balance, so for R and B its left edge differs from the counted deep-shadow level by the multiplier: accepted, recorded in `known-limits.md` at Done |
| 2026-11-28 | Open | T358 Done; set to Open by the reviewer |
| 2026-11-28 | Ready for review | Added the Standard and EV scale setting, EV rebinning and whole-stop ticks in the preview and inspector. Added 12 tests. Updated the expected settings suffix in two additional tests for marks and mark colours. All five checks OK (2994 passed, 116 ignored); drawing awaits the owner's hand check. |
| 2026-11-28 | Done | Reviewed: every point of What and every test done as written; the EV shares checked against the task's figures (bin 128 at E = 8 and 5, bin 1 at E = 8 and 12). Besides the named tests, the end of the written file was also updated mechanically in T357's levels test and T358's colour test (both compare the file's end); accepted as within point 1. `histogram_bars_ev` is re-exported from `lib.rs` beside `HistogramScale`; accepted. No extra code review: one crate, five code files. `.\tools\check.ps1` run by the reviewer: all OK, 2994 passed, 116 ignored, no clippy warnings. `docs/test-inventory.md` updated by the reviewer. CHANGELOG line under Added. Leftovers: the axis's white-balance offset for R and B (chain review) in `known-limits.md`, W7. The drawing awaits the owner's hand check of W7 |
