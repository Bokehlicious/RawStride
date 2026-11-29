# T366. ADR 0027 W9a: the whole image's texture coordinates in the view core's frame — Done

- **Why:** ADR 0027 W9-Q3, W9-Q6, W9-Q7 (answered by the owner 2026-11-29, ADR 0027 §4.8). The
  focus point (T365) is given in the image's own pixels, in the sensor's orientation. To draw it
  where it is on the screen, at every zoom and position and with the image turned, the shell needs
  what the clipping marks and the focus marking already get: the drawn image's corners in the
  whole image's coordinates. Today these come only inside `ClippingState::Ready` and
  `FocusState::Ready`, and only while a map is wanted; the focus point needs no map. This task
  gives every frame them. The second task of W9a's chain T365 → **T366** → T367 → T368; it does
  not depend on T365.
- **What the reviewer checked (2026-11-29):**
  - `crates/pw-viewcore/src/state.rs`: `Frame` (about line 424) with `draw: Option<Draw>`,
    `size: Option<ImageSize>` ("Size of the pixel grid (sensor orientation for RAW; the JPEG's own
    grid)") and the doc comment of `FocusState::Ready::uv` (about line 235); `frame_of` (about line
    3557) builds the `Frame` literal and sets `frame.draw`, then calls `clipping_state` and
    `focus_state` (about lines 3682–3687); `focus_state` (about line 3962) gives
    `geometry::corner_uvs(size, Rect::new(0, 0, size.w, size.h), vis)` only when the drawn view is
    of the current image (`of_current`: a resident view with the draw's id, the current
    generation and the current key), with `self.last_vis` and `self.sizes.get(&key)`; otherwise
    `Reading` (an earlier image's view kept on the screen, V2).
  - `crates/pw-viewcore/src/geometry.rs`: `corner_uvs(size, tex, r)` (about line 263) and
    `whole(size)` (about line 257, `Rect::new(0, 0, size.w, size.h)`).
  - The test `the_frame_gives_the_focus_map_over_the_whole_drawn_image_of_the_current_image_only`
    (`state.rs` about line 7320) is the model: flip 6, fit, a zoom being prepared, the zoomed view,
    the next image while the earlier view is kept.
  - `Frame` is built as a literal in two tests of `crates/pw-loupe/src/loupe_text.rs` (about
    lines 331 and 569, the helpers `frame` and `tiff_frame`); no other crate builds one.
- **Crates:** `pw-viewcore`, `pw-loupe` (two test literals). **Files:**
  `crates/pw-viewcore/src/state.rs`, `crates/pw-loupe/src/loupe_text.rs` (only `image_uv: None`
  in the two test helpers' literals), `docs/test-inventory.md` (rule 12), and this task's own file
  (status and log).
- **Model:** Opus — two crates, by the README's rule, although the change in `pw-loupe` is two
  lines in tests (README, "Model").
- **What:**
  1. `Frame` gains, after `size`:
     ```rust
     /// The whole image's texture coordinates at the corners of the drawn image
     /// ([`Draw::dest`]): top left, top right, bottom right, bottom left, as [`Draw::uv`], in the
     /// pixel grid of [`Frame::size`] (sensor orientation for RAW, the JPEG's own grid), 0 to 1
     /// from the grid's top left to its bottom right; orientation, zoom and position are in
     /// these (ADR 0027 W9, T366). `Some` exactly when `draw` is a view of the current image, by
     /// the rule of the clipping and focus maps; `None` while an earlier image's view is kept on
     /// the screen (V2), and when nothing is drawn.
     pub image_uv: Option<[[f32; 2]; 4]>,
     ```
     set to `None` in `frame_of`'s literal and, after `frame.draw` is known (before the
     clipping and focus states), to the value below for every frame whatever is wanted.
  2. A private method `fn image_uv(&self, key: Key, draw: Option<Draw>) -> Option<[[f32; 2]; 4]>`
     with the same `of_current` rule, `last_vis` and size as `focus_state`, giving
     `geometry::corner_uvs(size, geometry::whole(size), vis)` (it takes `&self`). `focus_state`
     uses it for its `uv`: **after** its `focus_none` check (which stays first, so a file without
     a map is still `Unavailable` while an earlier view is kept), `let Some(uv) =
     self.image_uv(key, draw) else { return FocusState::Reading; };`, then the map check as now (no map yet is also `Reading`), so the
     two cannot differ. `clipping_state` keeps its own grid (the map may reach past the image's
     edges). The early returns of `frame_of` (no image; `Status::Error`, about lines 3607–3625)
     keep the literal's `None`. A gesture's stand-in view (`gesture_stand_in`) is a view of the
     current image, so it gets `Some`, placed as it is drawn.
  3. In `crates/pw-loupe/src/loupe_text.rs` the two test helpers' `Frame` literals get
     `image_uv: None`; nothing else there changes.
- **Tests to add** (`state.rs`):
  - one new test, `the_frame_gives_the_whole_image_uv_of_the_current_image_without_a_map`, with
    `focus_wanted` and `clipping_wanted` both false, set up as the model test (flip 6, 4001 ×
    3001, `VIEW`):
    - at fit `image_uv` is `Some([[0.0, 1.0], [0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])` and equals
      `draw.uv` of the fit view;
    - `s.zoom = Zoom::Scale(0.7)`: while the zoomed view is prepared, the kept fit view's
      `image_uv` stays the fit value; when the zoomed view arrives it is `Some(corner_uvs(size,
      whole(size), visible(size, VIEW, 0.7, s.centre)))`;
    - the next image (`s.go(11)` with the test `SIZE`, 4000 × 3000, flip 0): while the earlier
      image's view is kept, `None`; once its own view is drawn, `Some(corner_uvs(SIZE,
      whole(SIZE), visible(SIZE, VIEW, 0.7, s.centre)))` (`go` keeps the zoom);
    - a file that cannot be shown (`Status::Error`, as at the end of the model test): `None`;
  - a second new test, `the_whole_image_uv_of_an_upright_image_at_fit`: the test `SIZE` (flip
    0) at fit gives `Some([[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]])`;
  - in the model test `the_frame_gives_the_focus_map_over_the_whole_drawn_image_of_the_current_image_only`,
    after each check of a `FocusState::Ready`'s `uv`, one more line `assert_eq!(f.image_uv,
    Some(uv))` (with the `uv` that check uses); nothing else in it changes.
- **Not in this task:** anything drawn (T368); the size of the shown image other than
  `Frame::size`, which is already there.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency. No user-visible
  text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added; waits for T365, the cold read, the chain review and the owner's approval |
| 2026-11-29 | Blocked | Cold read: the file list holds (no other `Frame` literal in the workspace) and the corner values hold; "flip 1" became flip 0 (the test `SIZE`), the next image's value given (the zoom is kept by `go`), the Error case tested, the tests named and placed, how `focus_state` gets its `Reading` written in |
| 2026-11-29 | Blocked | Chain review (T365–T368): `focus_state`'s `focus_none` check stays first |
| 2026-11-29 | Open | T365 Done; cold read and chain review already done; set to Open by the reviewer |
| 2026-11-29 | Ready for review | Added whole-image UVs to the frame, shared their calculation with the focus map, and verified both new tests with the workspace check. |
| 2026-11-29 | Done | Review: the code follows the task. The reviewer's first `check.ps1` failed in the T316 engine test `the_fit_view_made_with_sharpening_on_is_sharpened` (fit views 1440 × 1080 against 1000 × 750, a timing race in the test, not this change); the second, with no change, all OK (3026 passed, 0 failed, 117 ignored; no clippy warnings, only the incremental hard-link warnings). Independent review (one fresh agent): no bugs; one wording nit (`image_uv` is also `None` with an unknown size, which cannot happen while a view is drawn), not changed. The reviewer updated `docs/test-inventory.md` (the `pw-viewcore` row 361 → 363, the total). Leftovers: the failed engine test in `known-limits.md`, Sharpening. No CHANGELOG line (nothing a user sees yet). T367 set to Open |
