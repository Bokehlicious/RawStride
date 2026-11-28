# T355. ADR 0027 W7: the clipping and deep-shadow levels in the shim and `pw-libraw` — Done

- **Why:** ADR 0027 §3.7 and W7-Q1, W7-Q2 (answered by the owner 2026-11-28, ADR 0027 §4.7). The
  RAW statistics and the clipping map count "clipped" at the white level and "deep shadows" below
  1/256 of the span above black, fixed in `pwlr.cpp`. W7 makes both levels settings: the
  **clipping level** 90–100 % of the white level and the **deep-shadow level** 5–12 EV below it.
  Auto exposure's rule (A-Q11: more than 0.1 % clipped) and the white balance's means (W6) must
  keep today's levels, so the statistics give the real clipped counts **and** the counts at the
  chosen level. The first task of W7's chain **T355** → T356 → T357 → T358 → T359.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-libraw/csrc/pwlr.cpp`: `pwlr_stats` (about line 452: `histogram`, `pixels`,
    `clipped`, `shadow_pixels`, `deep_shadows`); `PwLimits {black, white, shadow}` and
    `pwlr_limits` (about line 499: `white` = `linear_max[c]` else `maximum`, `shadow` =
    `ceil(span / 256.0)`); `PwLevels` and `pwlr_levels` (the histogram's bins); `pwlr_layout_of`
    (about line 527), which calls `pwlr_limits` and is shared by the statistics, the clipping map
    and `pwlr_channel_means` (W6); `pwlr_channel_means_of` (uses `limit.white` and
    `limit.shadow`); `pwlr_statistics_of` and `pwlr_statistics` (about lines 826 and 917: clipped
    is `v >= l.white` on the raw value, deep shadows a cell or pixel with no value
    `above >= l.shadow`); `pwlr_clipping_map_of` and `pwlr_clipping_map` (about lines 955 and
    1023, the same two tests).
  - `crates/pw-libraw/src/lib.rs`: the `Stats` mirror of `pwlr_stats`, the `extern` block
    (`pwlr_statistics`, `pwlr_clipping_map`), `RawStatistics` (about line 270, with
    `clipped_share` and `deep_shadow_share`), `ClippingMap` (its bit constants), and
    `Session::statistics` and `Session::clipping_map` (about lines 756 and 804).
  - Callers of `Session::statistics` and `Session::clipping_map`: `crates/pw-viewcore/src/native.rs`
    and the tests `crates/pw-libraw/tests/{statistics,exposure,stop,white_balance}.rs`. They keep
    compiling unchanged in this task (point 4).
- **Crates:** `pw-libraw`. **Files:** `crates/pw-libraw/csrc/pwlr.cpp`,
  `crates/pw-libraw/src/lib.rs`, `crates/pw-libraw/tests/statistics.rs`,
  `crates/pw-viewcore/src/native.rs` (only the `RawStatistics` literal of its test
  `raw_statistics_keep_the_histogram_and_become_shares`, about line 1323, gains `marked`, so the
  workspace builds), `docs/test-inventory.md` (rule 12), and this task's own file (status and
  log).
- **Model:** Opus — the C++ shim and its FFI (README, "Model").
- **What:**
  1. **The levels in the shim.** `pwlr_statistics` and `pwlr_clipping_map` gain two parameters
     after `session`: `unsigned clip_percent` and `unsigned shadow_ev`. Each function first
     clears its outputs and checks the session as today; right after that, levels outside 90–100
     or 5–12 return −1 with the error "levels out of range" and nothing else is written.
     `PwLimits` gains two fields: `mark`, the clipping level as a raw value,
     `black + (span × clip_percent + 99) / 100` in unsigned integers with `span = white − black`
     (equal to `white` at 100; `white` itself when `white <= black`), and `deep`, the
     deep-shadow limit above black, `ceil(span / 2^shadow_ev)` with `span` and the `double`
     formula as today's `shadow` (so at 8 it equals `shadow` bit for bit). `white` and `shadow`
     stay as they are. `mark` is measured from the colour's common black level, like `white` the
     raw value is compared with it, and a black level pattern's per-position rest is not added
     (as for `white` today). `pwlr_layout_of` (and `pwlr_limits`) take the two levels, and so do
     `pwlr_statistics_of` and `pwlr_clipping_map_of`, which call it; its other
     callers, `pwlr_channel_means` and the presets' `measurable` check (about line 707), pass 100
     and 8, so they are unchanged. `PwLevels` (about line 473, the per-colour copy the
     statistics' loop reads) gains `mark` and `deep` too, copied in `pwlr_levels`, and the
     statistics' loop reads them there.
  2. **The statistics.** `pwlr_stats` gains `unsigned long long marked[3]` after `clipped`: per
     channel, the pixels whose raw value is at or above `mark`. `clipped` keeps counting at
     `white` (auto exposure uses it). The Rust mirror `Stats` (`#[repr(C)]`, `lib.rs` about line
     247) gets `marked` in the same place, right after `clipped`; a C `static_assert` on
     `sizeof(pwlr_stats)` and a Rust unit test of `size_of::<Stats>()` guard the layout.
     `deep_shadows` (the share's numerator; `shadow_pixels`, the denominator, is counted as
     today) judges a
     cell or pixel against `deep` instead of `shadow`. The histogram is unchanged.
  3. **The clipping map.** Its clipped bits are set at `mark` and its deep-shadow bit cleared at
     `deep`. At 100 % and 8 EV the map is byte for byte today's.
  4. **`pw-libraw`.** A public `Levels { pub clip_percent: u8, pub shadow_ev: u8 }` (`Clone, Copy,
     Debug, PartialEq, Eq`) with `Levels::DEFAULT` (100, 8) and the ranges as constants
     `CLIP_PERCENT_RANGE` (90..=100) and `SHADOW_EV_RANGE` (5..=12), and
     `Levels::check(self) -> Result<()>`, an `Err` with "levels out of range: clipping {p} %,
     deep shadows {e} EV" when either is outside its range. New
     `Session::statistics_at(&mut self, levels: Levels)` and
     `Session::clipping_map_at(&mut self, levels: Levels)` (the same return types as today's),
     which call `check` before the shim; the existing `statistics()` and `clipping_map()` call
     them with `Levels::DEFAULT`, so no caller changes. The `extern` declarations get the two
     `c_uint` parameters right after `session`, in the C order. The unit-test literals in
     `lib.rs` (`Stats` about line 757, `RawStatistics` about line 1276) get `marked`. `RawStatistics` gains
     `pub marked: [u64; 3]` and `marked_share(channel)` (as `clipped_share`); its doc comments say
     what each count is now (`clipped` at the white level, `marked` at the clipping level,
     `deep_shadows` at the deep-shadow level). `ClippingMap`'s doc comment says its bits follow
     the levels it was made with.
  5. **Timings.** On the owner's files (PW_TESTDATA), the median of 5 of `statistics()` and of
     `clipping_map()` on one ARW, one RAF and one RW2, **before** any change and after it, in the
     log, so the reviewer can see that the levels cost nothing measurable. Measure with a
     temporary ignored test in `tests/statistics.rs`, run with `--release` before the first edit
     and again at the end, and remove it before the report (only the numbers stay, in the log).
- **Tests to add** (in `crates/pw-libraw/tests/statistics.rs`, ignored without PW_TESTDATA as the
  file's others, unless said):
  - at `Levels::DEFAULT`, `statistics_at` gives the same counts as `statistics()` and
    `marked == clipped`, and `clipping_map_at` the same bytes as `clipping_map()`, on every test
    file;
  - at 90 %: `marked[c] >= clipped[c]` for every channel, `clipped` unchanged, and every cell
    with a clipped bit at 100 % still has it;
  - deep shadows at 5, 8 and 12 EV: the share falls (or stays) as the EV grows; a cell with the
    deep-shadow bit at 12 EV has it at 8 and at 5;
  - not ignored, a unit test in `lib.rs` (no session can be made without a real file):
    `Levels::check` accepts 90/100 % and 5/12 EV and refuses 89 %, 101 %, 4 EV and 13 EV; the
    size test of `Stats` (point 2).
- **Not in this task:** the view core (T356), the settings and the texts (T357). The histogram's
  bins, the channel means and the exposure statistics are not changed. JPEG and TIFF keep 255 and
  0 (W7-Q3; T356 does not pass levels to them).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12 (no user-visible text). No new
  dependency. An extra code review follows (the C++ shim).
- **Done when:** `.\tools\check.ps1` is all OK, the ignored tests pass with PW_TESTDATA, and
  `git diff --stat` shows only the files above; the log holds the timings of point 5.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added; waits for the cold read and the chain review |
| 2026-11-28 | Blocked | Cold read: `native.rs`'s test literal added to the files; the presets' call of `pwlr_layout_of`; `PwLevels` gets `mark` and `deep`; where the range check comes; the black level pattern; `Levels::check`, its text and the signatures; the layout guard of `Stats`; how the timings are taken; the not-ignored test made a unit test of `check` written in |
| 2026-11-28 | Blocked | Chain review (T355–T359): the two levels also passed to `pwlr_statistics_of` and `pwlr_clipping_map_of`; `shadow_pixels` stays the denominator. The deep-shadow level is E EV below the **white level** (W7-Q2), not below the clipping level; the texts of T357 and T359 say so |
| 2026-11-28 | Open | Set to Open by the reviewer after the owner's approval of the chain T355–T359; T356–T359 wait in turn |
| 2026-11-28 | Ready for review | Added the two levels and separate white-level and clipping-level counts. All 14 ignored statistics tests passed with PW_TESTDATA. Release timings on Windows 11 26H2 (build 26300.9974), Intel Core i7-9700K, with one warm-up call to each method per file and five timed calls on the open, unpacked session. Median milliseconds before → after, statistics / clipping map: `TN006067.ARW` 168.69 → 159.97 / 124.90 → 115.15, `_DSF4271.RAF` 84.96 → 78.41 / 63.97 → 58.12, `P1240231.RW2` 58.79 → 53.52 / 39.27 → 35.94. |
| 2026-11-28 | Done | Reviewed: matches the task; small extras kept (one count per photosite at 100 %, a cell counter instead of `col / cell`, the map's layout check moved into `pwlr_clipping_map_of`; same results). Extra code review (fresh agent): no bugs; its overflow risk on `span × clip_percent` is void (`white` is capped at 65535); nits not taken up (the default-levels test compares `statistics()` with the call it wraps; doc wording of `shadow_ev`). `check.ps1` all OK (2948 passed, 115 ignored, no clippy warnings); the 14 statistics tests pass with PW_TESTDATA. No leftovers; no change log line (nothing user-visible until T357). T356 set to Open |
