# T437. A tolerance for the editor crop's limits — Open

- **Why:** ADR 0027 §4.9, "W10-Q6 clarification, tolerance" (owner, 2026-12-05). T435 compares the
  limits of `CropRect` exactly, digit by digit. A rounding in the editor's file would then give
  "The crop could not be read", and the code is longer than the need.
- **Crate:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/editor_crop.rs`, this
  task's status and log, and `docs/test-inventory.md` where README rule 12 applies.
- **Model:** Sonnet — one layer, one file, functions and tests named, no design choice left.
- **What:**
  1. Add a private constant `TOLERANCE: f64 = 1e-9`.
  2. In `read_rect`, parse each of the four entries as an unnamed atom to `f64`. Remove
     `CropFraction` and its methods; nothing else uses them.
  3. With the parsed `[left, top, width, height]`, before any clamping, all of these must hold:
     - each value is finite, `>= -TOLERANCE` and `<= 1.0 + TOLERANCE`; otherwise the error
       "Expected a CropRect number between 0 and 1" (also for an entry that is not a number);
     - `width > TOLERANCE` and `height > TOLERANCE`, and `left + width <= 1.0 + TOLERANCE` and
       `top + height <= 1.0 + TOLERANCE`; otherwise the error
       "CropRect must have positive area and stay within the image envelope".
  4. In `parse_editor_crop`, the full frame (`Ok(None)`) is exactly `left.abs() <= TOLERANCE`,
     `top.abs() <= TOLERANCE`, `(width - 1.0).abs() <= TOLERANCE` and
     `(height - 1.0).abs() <= TOLERANCE`, on the parsed values. The order of the checks stays.
  5. The returned `rect` stays within 0–1: clamp `left` and `top` to 0–1; then, only if
     `left + width > 1.0`, set `width = 1.0 - left`, and the same for `top` and `height`. Do not
     use `width.min(1.0 - left)`: `1.0 - 0.8` is less than the parsed `0.2`. A value already inside
     is returned as parsed, bit for bit. If a clamped width or height is no longer
     `> TOLERANCE` (for example `{ 1, 0, 1.00000001e-9, 0.5 }`), it is the area error of point 3.
- **Tests to add:** these three tests state the old, exact rule, which the owner changed. Replace
  them, and only them:
  `a_full_axis_cannot_start_at_a_positive_offset`,
  `a_partial_axis_cannot_overrun_by_an_amount_that_rounds_away` and
  `only_an_exact_full_frame_skips_an_active_horizon`. The new tests, each on both axes:
  - a rounding is accepted and the result is inside 0–1: `{ 0.5, 0, 0.5000000000000001, 0.5 }`,
    `{ 1e-20, 0, 1, 0.5 }`, a left of `-1e-12`;
  - an exact boundary is returned unchanged: `{ 0.1, 0.8, 0.9, 0.2 }`, the same written as
    `{ +01e-1, 8E-1, .90, 2e-1 }`, and `{ 0, 0, 1, 0.5 }`;
  - a rectangle left without area by the clamp is an error: `{ 1, 0, 1.00000001e-9, 0.5 }`;
  - past the tolerance is an error: an overrun of `1e-6`, a left of `-1e-6`, a width of `1e-12`;
  - a full frame within the tolerance gives `Ok(None)` also with an active horizon:
    `{ 0, 0, 1, 1 }`, `{ -0, 0.0, 10e-1, 1.00 }`, `{ 0, 0, 0.99999999999999999, 1 }`,
    `{ 1e-12, 0, 1, 1 }`;
  - a width of `0.999999` is a crop and keeps the signed horizon.
  `invalid_rectangles_are_errors` and the other tests stay unchanged.
- **Not in this task:** the horizon angle, the parser of blocks and strings, the shell.
- **Rules:** Follow `AGENTS.md`, `CLAUDE.md`, `docs/TESTING.md` and `docs/tasks/README.md`.
  No new dependencies. For Codex, leave `docs/test-inventory.md` to the reviewer and do not commit,
  add, stash, reset, checkout or create branches. On Windows run `check.ps1` outside the sandbox
  with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` in that PowerShell process, and say so in the log.
- **Done when:** `.\tools\check.ps1` is all OK, clippy has no code warnings, and the changes are
  limited to the named files. No hand check: the tests show the result.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added. Waits for the cold read. |
| 2026-12-05 | Open | Cold read: rule 5's clamp changed `{ 0.1, 0.8, 0.9, 0.2 }` and could leave no area; rewritten. Exact expressions and error messages named, and the replaced tests' cases kept. No other files or failing tests found. |
