# T357. ADR 0027 W7: the levels and the focus threshold as settings, and the histogram's texts — Done

- **Why:** ADR 0027 §3.7 and W7-Q1–W7-Q4, W7-Q8–W7-Q10 (answered by the owner 2026-11-28, ADR
  0027 §4.7). T356 made the view core count with chosen levels and a chosen focus threshold.
  This task makes them settings on the page Preview (a new section **Marks**), applies them at
  Save to both view cores and to the inspector's histograms, and names a level that is not its
  default in the lines under the histogram. The third task of W7's chain T355 → T356 → **T357**
  → T358 → T359. Waits for T356.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-loupe/src/settings.rs`: the keys (about lines 30–96, for example
    `SHADOWS_AMOUNT`, `AUTO_EXPOSURE_AT_START`), `ShellSettings` (about line 190) with its
    `Default` (about line 285), the parse (about line 619: a bad value keeps the default and gives
    one problem, "a whole number from … to …") and the writer (about line 866); the tests that
    write the whole file (about lines 1336 and 2538) list every key in order.
  - `crates/pw-loupe/src/main.rs`: `save_settings_window` (about line 2143), which copies **a
    named list** of the window's fields into `ShellSettings` (theme, companion suffixes,
    sharpening, shadows amount, auto exposure at start) and keeps the rest; the page Preview's
    sections (about line 2476: `draw_sharpening_section`, `draw_shadows_section`,
    `draw_exposure_section`, about line 11366) and its Restore Defaults (the flag
    `restore_preview`, applied about line 2522); the two view cores `self.core` and
    `self.second_core` (the compare), made about line 14959 (`wish_clipping_map`, about line
    7147, sets what they want every frame);
    `histogram_panel(statistics)` for the preview's column (about line 7008); the inspector's
    `histogram_reader` and `histograms` (about lines 1829 and 14962).
  - `crates/pw-loupe/src/histogram.rs`: `histogram_view` (about line 67, the texts from
    `clipped_text` and `deep_shadows_text`); `read_statistics` (T356 passes `Levels::DEFAULT`);
    `HistogramReader` (one thread; requests `(PathBuf, Source)`, answers `HistogramRead`);
    `HistogramInspector` (kept results by path and mode, `KEPT_HISTOGRAMS` = 64; `preview_result`,
    `request`, `folder_reloaded`).
  - `crates/pw-loupe/src/preview_text.rs`: `clipped_text(r, g, b)` ("Clipped: R 0.12 %  G …") and
    `deep_shadows_text(share)` (about line 131).
  - `crates/pw-loupe/src/shell_text.rs`: `SettingsText` with the page Preview's texts (about
    line 331: `SharpeningHeading`, `SharpeningNote`, …) and `settings_text`.
  - `docs/glossary.md`: the rows for the clipping marks and the focus marking (about line 267).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/shell_text.rs`,
  `crates/pw-loupe/src/preview_text.rs`, `crates/pw-loupe/src/histogram.rs`, `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — the inspector's reader thread and its kept results change with the levels
  (results in flight with old levels), in more than four files (README, "Model").
- **What:**
  1. **Settings** (W7-Q1, W7-Q2, W7-Q4): `ShellSettings` gains `levels: Levels` and
     `focus_threshold: u16` (defaults `Levels::DEFAULT` and `FocusMap::FOCUS_THRESHOLD`), saved
     as `clip_level` (90–100), `deep_shadow_ev` (5–12) and `focus_threshold` (40–400), after
     `auto_exposure_at_start`, with the ranges from `Levels` and `FocusMap` (T356). A missing key
     keeps the default; a bad value keeps the default and gives one problem, "a whole number from
     … to …", as `shadows_amount`. All three are whole numbers (`Levels`' fields are `u8`, the
     threshold `u16`). **Existing tests:** the tests that compare the whole written file or its
     end (`settings.rs` about lines 1337, 2538, 2705, 2755, 3036 and 3181) get the new lines in
     their expected text, and `changed_shell()` (about line 1483, every field listed) gets the
     new fields with values other than the defaults; nothing else in them changes (an exception
     to rule 5 named by this task; the same holds for T358's and T359's keys).
  2. **The section Marks** on the page Preview, after Exposure (W7-Q10): a heading "Marks"; the
     note "The clipping and deep-shadow levels apply to RAW data. JPEG and TIFF files are marked at
     their top and bottom values." (W7-Q3); three sliders, each with its label: "Clipping level"
     (90–100 %, step 1, suffix " %"), "Deep shadows" (5–12, step 1, suffix " EV below the white level"; W7-Q2 measures it from the white level, not from
     the clipping level)
     and "Focus threshold" (40–400, step 10; a short note under it: "Lower marks more edges.").
     The texts come from `settings_text`, as new `SettingsText` cases `MarksHeading`,
     `MarksNote`, `ClippingLevel`, `ClippingLevelSuffix`, `DeepShadowsLevel`,
     `DeepShadowsSuffix`, `FocusThreshold` and `FocusThresholdNote` (rule 13; a unit suffix after
     the slider's number with egui's `.suffix()` is accepted for these sliders). The sliders use
     `SliderClamping::Edits`, as `draw_shadows_section`. The page's Restore Defaults (the
     `restore_preview` block in `main.rs`, about line 2522) also restores the three values.
  3. **Applied at Save** (W7-Q8): `save_settings_window` takes `levels` and `focus_threshold`
     from the window into its list of fields. When either changed, both view cores get
     `set_levels` / `set_focus_threshold` (T356), and the inspector (point 4) gets the new
     levels. At start both cores get the saved values before the first folder is shown, and the
     inspector gets them by one `set_levels` call right after `HistogramInspector::new` (whose
     signature stays). The values are sent at start and at Save only, not every frame. Cancel
     changes nothing.
  4. **The inspector's histograms:** `HistogramSubmit::read_histogram` gains a `levels: Levels`
     parameter; the reader's request becomes `(PathBuf, Source, Levels)`, `read_statistics` takes
     the levels, and `HistogramRead` gains `levels` (the levels it was asked with).
     `HistogramInspector` holds the current levels (they survive `empty()`, which today rebuilds
     with `Self::new`) and compares them **by value**:
     - each kept result (`Kept`) gains `levels`, the levels of the read or of the preview's
       statistics that made it; an `Unavailable` result is never stale (no layout has statistics
       at any level), as in T356;
     - `set_levels(levels)`: unchanged levels do nothing; otherwise kept results are **not**
       dropped: one with other levels is **stale**, still shown (no "Reading …" flash, as the
       preview in T356) until a result with the current levels replaces it, and the shown image
       is asked again when due;
     - `has_fresh` treats a stale result as not fresh;
     - a read that comes back with other levels than the current ones does not replace a kept
       result; it is kept (stale) only when the image has none, `needs_read` stays set, and
       `drain`'s "changed" stays false for it;
     - `preview_result` keeps a preview's result as today, with its `Statistics::levels` (stale
       when they differ);
     - while the preview re-reads after a change, the inspector may read the same image too; that
       is accepted (the reviewer records it in `known-limits.md`).
     The test reader `FakeReader` (`histogram.rs` about line 793) records `(PathBuf, Source,
     Levels)`, and the existing asserts on what it recorded and the `main.rs` tests that call
     `read_histogram` (about lines 16711, 16780, 16830) are updated mechanically to the new
     parameter; nothing else in them changes. The metadata writes' list of reads
     (`HistogramReads`) is unchanged.
  5. **The texts under the histogram** (W7-Q9): the "Clipped" line shows `marked` (T356), not
     `clipped`. Each line names its own level when that level is not its default and the
     statistics are from RAW data: "Clipped at 95 %: R 0.12 %  G 3.40 %  B 0.00 %" and "Deep
     shadows (6 EV): 1.25 %". Two new functions in `preview_text.rs`,
     `clipped_at_text(percent, r, g, b)` and `deep_shadows_at_text(ev, share)`, each one template
     (rule 13); `histogram_view` (which knows the origin) chooses between them and today's
     `clipped_text` / `deep_shadows_text`, by the statistics' own `levels`
     (`Statistics::levels`), not the settings, so a stale result's text matches its numbers. A level at its default is not named (the text is
     today's); JPEG and TIFF statistics never name a level.
  6. **Glossary:** "Marks" (the section), "Clipping level", "Deep shadows" (as a setting) and
     "Focus threshold", in a row of their own, and the two named forms of point 5 added to the
     Histogram row (about line 265), named in the report.
- **Tests to add:** `settings.rs`: the three keys are written and read back, a bad and an
  out-of-range value each keep the default with one problem, the whole-file tests list the new
  keys; `preview_text.rs`: the two new functions; `histogram.rs`: `histogram_view` shows
  `marked`, names each non-default level for RAW data on its own line only, and names none for a
  JPEG at non-default levels, and names the levels of the statistics, not of the settings;
  after `set_levels` a kept result of other levels is still shown, is not fresh and the image is
  asked again, and a result with the new levels replaces it; a read result with old levels does
  not replace a kept one and is kept as stale when there is none; an `Unavailable` result stays
  fresh across a change; a preview result with other levels is kept as stale; `shell_text.rs`:
  the section's texts. The drawing of the section is checked by the owner.
- **Not in this task:** the colours (T358) and the histogram's scale (T359); the view core
  (T356).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added; waits for T356, the cold read and the chain review |
| 2026-11-28 | Blocked | Cold read: the whole-file settings tests and `changed_shell()` named (mechanical update allowed); `read_histogram`'s new parameter, `HistogramRead::levels`, `FakeReader`'s three values and `main.rs`'s three tests; the inspector's levels at start (one `set_levels` after `new`), across `empty()`, in `has_fresh` and for a read in flight; `Unavailable` kept; the `SettingsText` cases, the slider suffixes and clamping; the two text functions and where the origin is judged; the glossary's Histogram row; line numbers fixed |
| 2026-11-28 | Blocked | Chain review (T355–T359): the slider's suffix says "below the white level" (W7-Q2); the inspector's kept results get `levels` and stay shown while stale (as the preview in T356) instead of being dropped, `Unavailable` never stale, an old-levels read kept only when the image has none; the texts follow `Statistics::levels`; a duplicate read after a change accepted (known-limits at Done) |
| 2026-11-28 | Open | T356 Done. From T356's code review: the native backend's `statistics` and `clipping_map` do not clamp the levels (out-of-range levels give `None`, so "Unavailable"); the view core clamps, but the inspector's `read_statistics` must be given levels already clamped into `Levels::CLIP_PERCENT_RANGE` and `SHADOW_EV_RANGE` (the settings' values are). Set to Open by the reviewer |
| 2026-11-28 | Ready for review | Implemented the Marks settings, level-aware inspector reads, and RAW histogram text. All five checks in `tools/check.ps1` passed, including 13 new tests. The drawing of the Marks section awaits the owner's hand check. The preview and inspector can both read the same image after a levels change, as accepted in the chain review. |
| 2026-11-28 | Done | Reviewed: matches the task (settings, the section Marks, Save and start send the values to both cores and the inspector, the inspector's stale results by value, the texts by the statistics' own levels, the glossary). No extra code review (one crate, eight files at most). Nit not taken up: the new `SettingsText` cases have no doc comments. `check.ps1` all OK (2973 passed, 116 ignored, no clippy warnings). `docs/test-inventory.md` updated by the reviewer. Leftover: the duplicate read after a levels change in `known-limits.md`, "The levels and the focus threshold (ADR 0027 W7)". Change log line under Added. The drawing of the section waits for W7's hand check. T358 set to Open |
