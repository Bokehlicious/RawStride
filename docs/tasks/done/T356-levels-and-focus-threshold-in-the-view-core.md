# T356. ADR 0027 W7: the levels and the focus threshold in the view core — Done

- **Why:** ADR 0027 §3.7 and W7-Q1–W7-Q4, W7-Q8 (answered by the owner 2026-11-28, ADR 0027
  §4.7). T355 gave `pw-libraw` statistics and a clipping map at a chosen clipping and deep-shadow
  level. This task carries the levels and a chosen **focus threshold** through the view core:
  the backend counts with them, the state asks again for the current image's statistics,
  clipping map and focus map when they change, and a result made with old values is never kept
  as a new one. The second task of W7's chain T355 → **T356** → T357 → T358 → T359. Waits for
  T355.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-viewcore/src/backend.rs`: `Statistics` (about line 155: `origin`, `histogram`,
    `clipped`, `deep_shadows`; a hand-written `Debug`) and `Statistics::of_rgb8` (JPEG and TIFF:
    clipped at 255, deep shadows all 0); `ClippingMap` and `ClippingMap::of_rgb8`; `FocusMap`
    with `FOCUS_THRESHOLD` = 160 and `FocusMap::of_rgb8(width, height, data)` (about line 384),
    which applies the constant; the `Backend` trait's `statistics(&self, session)` and
    `clipping_map(&self, session)` (about lines 547 and 555, defaults `None`).
  - `crates/pw-viewcore/src/native.rs`: `raw_statistics`, `raw_clipping_map`, the backend's
    `statistics` and `clipping_map` (about line 597: RAW through `Session::statistics()` and
    `clipping_map()`, JPEG and TIFF through `of_rgb8`).
  - `crates/pw-viewcore/src/core.rs`: the worker's `Task::Statistics`, `Task::Clipping` and
    `Task::Focus` (about lines 101–160; the focus map from `render_half` and
    `FocusMap::of_rgb8`); `ViewCore::set_clipping_wanted` and `set_focus_wanted` (about line
    405), the pattern for new setters.
  - `crates/pw-viewcore/src/state.rs`: the `Task` enum's `Statistics`, `Clipping` and `Focus`
    (about line 742); `statistics: HashMap<Key, ImageStatistics>`, `clipping_maps` and
    `focus_maps` (`KEPT_CLIPPING_MAPS`, `KEPT_FOCUS_MAPS` = 4) with `clipping_none` and
    `focus_none`; `statistics_job`, `clipping_job`, `focus_job`, `keep_clipping_map`,
    `keep_focus_map` (about lines 2190–2330); `finish_statistics`, `finish_clipping`,
    `finish_focus` (about lines 3184–3330); `exposure_of` and `waiting_for_auto`, which read
    the statistics for auto exposure (about line 1251); `set_files` and `open_folder`, which
    clear the maps; `pick`, which builds the tasks.
  - `crates/pw-viewcore/src/exposure.rs`: auto exposure reads `Statistics::clipped` and
    `histogram` only; its test helper builds a `Statistics` literal.
  - `crates/pw-loupe/src/histogram.rs`: `read_statistics` (about line 276) calls
    `Backend::statistics`, and its tests build `Statistics` literals (about line 670).
- **Crates:** `pw-viewcore`, `pw-loupe` (only what point 6 names). **Files:**
  `crates/pw-viewcore/src/backend.rs`, `crates/pw-viewcore/src/native.rs`,
  `crates/pw-viewcore/src/core.rs`, `crates/pw-viewcore/src/state.rs`,
  `crates/pw-viewcore/src/exposure.rs` (its test helper), `crates/pw-viewcore/src/lib.rs`
  (exports), `crates/pw-viewcore/tests/engine.rs`, `crates/pw-viewcore/tests/native_files.rs`,
  `crates/pw-loupe/src/histogram.rs`, `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/clipping.rs`, `crates/pw-loupe/src/focus.rs` (the four `pw-loupe` files
  for point 6 only), `docs/test-inventory.md` (rule 12), and this task's own file (status and
  log).
- **Model:** Opus — the view core's state machine (stale results, jobs in flight) and more than
  one crate (README, "Model").
- **What:**
  1. **The values.** In `backend.rs` a public `Levels { pub clip_percent: u8, pub shadow_ev: u8 }`
     (`Clone, Copy, Debug, PartialEq, Eq, Hash`) with `Levels::DEFAULT` (100, 8) and the ranges
     `CLIP_PERCENT_RANGE` (90..=100) and `SHADOW_EV_RANGE` (5..=12), as T355's `pw-libraw::Levels`
     (the view core's own type, so `backend.rs` does not depend on `pw-libraw`). `FocusMap` gains
     `THRESHOLD_RANGE` (40..=400); `FOCUS_THRESHOLD` stays as the default (160).
  2. **Statistics and maps say what they were made with.** `Statistics` gains
     `pub marked: [f64; 3]` (the share at the clipping level; `clipped` stays the share at the
     white level, which auto exposure uses) and `pub levels: Levels` (the levels it was counted
     with). For RAW, `raw_statistics` fills `marked` from `marked_share` and `deep_shadows` at the
     given level (`raw_clipping_map` and `raw_statistics` take the levels to stamp them). For
     JPEG and TIFF (W7-Q3) the counts are unchanged and `marked` equals `clipped`.
     `Statistics::of_rgb8` and `ClippingMap::of_rgb8` **keep their signatures** and set
     `levels: Levels::DEFAULT`; the native backend then sets `levels` to the levels asked for on
     the copy it returns (a JPEG session's cached `j.statistics` stays as it is), so every
     comparison below is the same for every format. `ClippingMap` gains `pub levels: Levels`
     and `FocusMap` `pub threshold: u16`. `Statistics`' `Debug` shows the new fields.
  3. **The backend.** `Backend::statistics(&self, session, levels: Levels)` and
     `Backend::clipping_map(&self, session, levels: Levels)`; `native.rs` passes them to
     `statistics_at` and `clipping_map_at` (T355) for RAW and only stamps them for JPEG and TIFF.
     `FocusMap::of_rgb8(width, height, data, threshold)` applies the given threshold; a threshold
     outside `THRESHOLD_RANGE` is clamped into it, and the map's `threshold` is the clamped one.
     Every test backend and test helper in the named files that overrides these methods, builds
     these literals or matches `Task::Statistics`, `Task::Clipping` or `Task::Focus` without `..`
     (for example `Mapped` in `core.rs`, `lend_for_statistics` and `lend_for_clipping` in
     `state.rs`, `Recorder` in `tests/engine.rs`), and every call of `FocusMap::of_rgb8` in
     tests (about 30 in `backend.rs`, for example about line 841, and in `core.rs` about lines
     1032 and 1180; they get `FocusMap::FOCUS_THRESHOLD`), is updated mechanically: the new parameter
     passed on or stamped, the new fields set to the defaults. What they check does not change
     (an exception to rule 5 named by this task).
  4. **The core.** `ViewCore::set_levels(levels: Levels)` and
     `ViewCore::set_focus_threshold(threshold: u16)`, like `set_clipping_wanted` (nothing when
     unchanged; wakes the workers and the UI; not a user request), which call new
     `State::set_levels` and `State::set_focus_threshold` (the state's tests use these). Both
     clamp a value outside its range into it (`CLIP_PERCENT_RANGE`, `SHADOW_EV_RANGE`,
     `THRESHOLD_RANGE`), so T355's range check can never turn an image's statistics into
     `Unavailable`. The
     state holds both (defaults at start). `Task::Statistics` and `Task::Clipping` carry the
     levels and `Task::Focus` the threshold they were asked with; the worker passes them on, and
     the `finish_*` functions get them back.
  5. **Stale results** (W7-Q8). A kept statistics entry, clipping map or focus map is
     **current** when its `levels` (or `threshold`) equal the state's current values, compared
     **by value** wherever a job is chosen or a frame is built (not only at the change; a change
     A → B → A makes an A result current again). Otherwise it is **stale**:
     - **Statistics:** a stale entry is still given in the frame (the histogram does not flash
       "Reading") and still used by auto exposure: its `clipped` and `histogram` do not depend on
       the levels, and `waiting_for_auto` / `exposure_of` already only ask whether an entry is
       there, so they are **not** changed. `statistics_job` asks again for the current image's
       statistics when its entry is stale, by the same rules as a missing one (dwell, no zoom
       gesture, a wanted 100 % view first). The new result replaces it. Stale entries of other
       images stay (the map is not trimmed today) and are asked again only when that image is
       the current one.
     - **Clipping and focus maps:** at a change, every kept map of another image that is now
       stale is dropped. The current image's stale map stays in the frame until the new one
       replaces it; `clipping_job` / `focus_job` ask again for it as for a missing map (they
       compare the kept map's values, not only whether one is kept).
     - **"None":** `ImageStatistics::Unavailable` and the `clipping_none` / `focus_none` entries
       are never stale and never asked again (a layout without statistics or a map has none at
       any level).
     - **A result with other values than the current ones:** the session is handled first
       exactly as today (`return_session`, `usable`, `released`), and the timing is counted in
       `stats` as today; then the result is not kept, a `None` is not added to the `*_none`
       sets, and the job is asked again when due. **One exception:** statistics with other
       levels for an image that has **no entry yet** are kept as a stale entry (so auto
       exposure, which needs only `clipped` and `histogram`, does not wait a whole extra read),
       and the current-levels read is asked as for any stale entry. The job's `running` entry carries no values,
       so the new job starts only after the old one has come back; that is accepted.
     - A focus threshold change touches only the focus maps; a levels change only the
       statistics and the clipping maps. An unchanged value asks for nothing.
  6. **`pw-loupe`, only to keep it compiling:** `read_statistics` (`histogram.rs`) passes
     `Levels::DEFAULT`; the test backends that override `statistics` (`Fake` in `histogram.rs`
     about line 1474, `Recording` in `main.rs` about line 16665) take the new parameter; the
     test literals get the new fields with defaults: `Statistics` in `histogram.rs` (`marked`
     equal to `clipped`, `levels` `Levels::DEFAULT`), `ClippingMap` in `clipping.rs` (about line
     220), `FocusMap` in `focus.rs` (about line 133, `threshold` 160). Nothing else in
     `pw-loupe`; T357 passes the chosen levels.
- **Tests to add:**
  - `backend.rs`: `of_rgb8` gives `marked == clipped` and carries the levels asked for;
    `FocusMap::of_rgb8` marks a step at a threshold of 40 that it does not mark at 160, and a
    threshold of 10 or 1000 is clamped (40, 400); the map carries its threshold.
  - `native.rs`: `raw_statistics` on a built `RawStatistics` (with T355's `marked`) gives
    `marked` from `marked_share` and the levels it is given; the module's JPEG at 90 % gives its
    statistics at `Levels::DEFAULT` except `levels`, and the session's cached statistics keep
    `Levels::DEFAULT`. `tests/native_files.rs` (ignored without PW_TESTDATA, as its others): a
    RAW file's statistics at 90 % have `marked >= clipped` and `levels` 90/8.
  - `state.rs`: after `set_levels` the current image's statistics are asked again and the old
    entry stays in the frame until the new one comes; auto exposure does not wait for them; a
    statistics result with the old levels that comes back after the change is not kept and the
    job is asked again; the current image's clipping map is asked again and the frame keeps the
    old one meanwhile, and another image's kept map is dropped; `set_focus_threshold` does the
    same for the focus map and leaves the statistics and clipping maps alone; an unchanged value
    asks for nothing; an image with `Unavailable` statistics or in `clipping_none` is not asked
    again after a change; a `None` clipping result with old levels is not added to
    `clipping_none`; A → B → A with no result in between asks for nothing new once the A result
    is kept; statistics with old levels for an image with no entry are kept as stale and auto
    exposure goes on with them; `set_levels` with 80 % or 15 EV and `set_focus_threshold(1000)`
    are clamped.
  - `tests/engine.rs`: a full run: a levels change gives a frame whose statistics carry the new
    levels, without a frame where the statistics are missing.
- **Not in this task:** the settings, the page, the texts and the inspector's cache (T357); the
  colours (T358); the EV histogram (T359). The white balance's means and the exposure rule are
  unchanged.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12 (no user-visible text). No new
  dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added; waits for T355, the cold read and the chain review |
| 2026-11-28 | Blocked | Cold read: `of_rgb8` keeps its signatures and the backend stamps the levels (the JPEG cache untouched); `State::set_levels` / `set_focus_threshold` named; "stale" judged by value wherever a job or frame is made; `Unavailable` and the `*_none` sets never stale (the clearing dropped); the order against `return_session`; `waiting_for_auto` unchanged; the RAW test moved to a `raw_statistics` unit test and `tests/native_files.rs`; `pw-loupe`'s `main.rs`, `clipping.rs`, `focus.rs` test backends and literals added; mechanical test updates allowed |
| 2026-11-28 | Blocked | Chain review (T355–T359): statistics with old levels for an image with no entry are kept as stale (auto exposure need not wait an extra read); `set_levels` and `set_focus_threshold` clamp into the ranges; the tests' calls of `FocusMap::of_rgb8` added to the mechanical updates |
| 2026-11-28 | Open | T355 Done; cold read and chain review (in T355's log) done; set to Open by the reviewer |
| 2026-11-28 | Ready for review | Implemented levels, focus threshold and stale-result handling in the view core. `check.ps1` all OK (2960 passed, 116 ignored by default). The new ignored RAW test passed separately with `PW_TESTDATA`. Added 11 unit tests, one engine test and one real-file test for the reviewer to record in the inventory. |
| 2026-11-28 | Done | Reviewed: matches the task; one small extra kept (a `None` map at the current values also drops the image's stale map, so no old map is shown for an image that now has none). Extra code review (fresh agent): no bugs. Its risks: (1) a backend that does not stamp the levels or threshold asked for would make the job ask again without end (the native backend and the test backends stamp; the trait's doc says so), and (2) a refresh that fails on a usable session replaces good statistics with `Unavailable` (as the task says: the new result replaces it) — both in `known-limits.md`, "The levels and the focus threshold (ADR 0027 W7)"; (3) the native backend does not clamp, so T357's inspector must pass clamped levels — a row in T357's log. Nits not taken up: `#[allow(clippy::too_many_arguments)]` on `finish_statistics`; "unchanged asks for nothing" tested through the setters' return value. `check.ps1` all OK (2960 passed, 116 ignored, no clippy warnings); the reviewer did not run the PW_TESTDATA test (not in Done when; the agent ran it). `docs/test-inventory.md` updated by the reviewer. No change log line (nothing user-visible until T357). T357 set to Open |
