# T403. A pan view of the whole image when it fits in twice the visible region — Done

- **Why:** T394's analysis (`docs/analyses/2026-12-02-pw-viewcore-tiff-drag.md`, C1 and F1) found
  that between 50 % and 100 % an image larger than the visible region but no larger than twice it
  never gets a pan view: `State::pan_view` counts a pan view as useless when its region is the
  whole image. Nothing then serves a drag, so every drag of such an image stands still until it
  pauses and then jumps. It hits the test data's small TIFFs (3201×2134, 3388×2259) at every level
  between 50 % and 100 % in a 1900×1130 image area. ADR 0027 §4.3 leaves out the pan view only
  "when it is no larger than the shown view"; the code is stricter than the ADR.
- **Crates:** `pw-viewcore`. **Files:** `crates/pw-viewcore/src/state.rs`,
  `docs/tasks/known-limits.md` (the item "A drag between 50 % and 100 %" only, see point 3),
  `docs/test-inventory.md`, and this task's own file (status and log).
- **Model:** Sonnet — one layer, one function and its doc comment, the tests specified, no design
  choice left.
- **What:**
  1. In `State::pan_view` (`state.rs`, about line 1832), count the pan view as useful whenever its
     region differs from the shown view's region (`shown.job.region`), also when its region is the
     whole image: the condition `region != geometry::whole(size)` is removed from `useful`. The
     pan view is still useless when its region equals the shown view's region (for example when
     the shown view is itself the whole image).
  2. Change the doc comment of `pan_view` to match: it is of no use only when its region is the
     shown view's own region (the shown view then serves every pan). Change the comment in
     `State::wanted` (about lines 1782–1787) only if it says otherwise.
  3. In `docs/tasks/known-limits.md`, item *A drag between 50 % and 100 %*: add one sentence that
     an image no larger than twice the visible region gets a pan view of the whole image (T403),
     so it drags like a larger one after its first drag or after standing still. Change nothing
     else in that file.
- **Tests to add** (in `state.rs`'s tests, beside
  `no_pan_view_is_wanted_when_the_shown_view_is_the_whole_image`, about line 8431, using the same
  helpers `state`, `with_session`, `k`, `out`, `scaled_renders`). Both tests use the image `SIZE`
  (4000×3000) with `s.view_px = [1600, 1200]` and `Zoom::Scale(0.75)`: the visible region is
  2133×1600, twice it covers the whole image, and the fit scale is 0.4, so the fit view is a
  `Reduced` view and not counted by `scaled_renders`. Do not use `VIEW` (1000×800) here: with it
  the pan view is the whole image only at 50 % or below.
  - `a_pan_view_of_the_whole_image_is_wanted_when_the_image_fits_in_twice_the_visible_region`:
    with `dragged` set, `wanted(true)` contains `(k(10), Want::Ring)`, and the pan view's job
    region is the whole image.
  - `a_drag_inside_a_whole_image_pan_view_plans_no_scaled_render`: the same set-up, the pan view
    accepted (`accept(&out(&s, 10, Want::Ring), …)`), the centre moved within the image by a fixed
    amount in image pixels (not `centre_step`, which is based on `VIEW`); `scaled_renders(&s)` is
    empty and `s.frame(s.view_px)` draws the pan view. Call `frame` with `s.view_px`, not `VIEW`:
    a different size counts as a zoom gesture.
  - The existing test `no_pan_view_is_wanted_when_the_shown_view_is_the_whole_image` is kept as it
    is and must still pass (its two cases are a shown view of the whole image).
- **Not in this task:** the neighbours' views during a drag (T394's F2), the TIFF statistics'
  second decode, anything in `native.rs` or `pw-loupe`; the 51.2 % render that a step does not
  cancel (`known-limits.md`, "A drag and a step at once"). Near 50 % a large image's pan view may
  now be the whole image too (for example 6438×4292 at 51 % in 1900×1130: 3283×2189, about 29 MB
  as a texture); that is expected and is not limited here.
- **Rules:** `docs/tasks/README.md` rules 1–13, with one exception to rule 11: this task may
  change the one item of `docs/tasks/known-limits.md` that point 3 names, and nothing else in that
  file or elsewhere in `docs/tasks/` besides its own status and log row.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's hand check afterwards: `TN002683.tif` at 75 % in RAW and in JPEG mode, dragged
  twice, and dragged after standing still 1 s.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Open | Added by the reviewer from T394's analysis (F1, owner's yes 2026-12-02). Cold read (a fresh agent): doable with the named files, symbols and lines right, no existing test breaks (every test that asserts no `Want::Ring` has a shown view of the whole image), stepping unchanged. Fixed: the tests' `view_px` and scale named (with `VIEW` the pan view is the whole image only at 50 % or below, and a larger view makes the fit view a `Scaled` render); `frame(s.view_px)` instead of `frame(VIEW)` (another size counts as a gesture); the exception to rule 11 for the one `known-limits.md` item. Model stays Sonnet once these were fixed |
| 2026-12-02 | Ready for review | `pan_view` no longer counts a whole-image region as useless; doc comment changed; the comment in `wanted` left as it is (it does not say otherwise). Two tests added; the one-sentence addition in `known-limits.md`; `test-inventory.md` updated (3282 → 3284, `pw-viewcore` row 363 → 365). Before the fix `a_pan_view_of_the_whole_image_is_wanted_…` failed and `a_drag_inside_a_whole_image_pan_view_…` already passed. `.\tools\check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d9bab455b930e694c257cfb11959a3fcb9591fa8, files 52f695ce4bec3db81a0d256f49db9efb9afd45279efda57fd9de8c8f4055e1b0, unchanged during the run; fmt OK, personal data OK, cargo audit OK (3 allowed warnings), test OK (3284 passed, 0 failed, 122 ignored), clippy OK. Ignored tests not run (the task needs none). Left: the owner's hand check |
| 2026-12-02 | Done | Reviewed: `useful` now only compares with the shown view's region, so a shown view of the whole image still gets no pan view (the existing test unchanged and passing); a resident whole-image pan view serves every cover, so a drag on it plans nothing. The second new test passed before the fix too: it shows the drag on an accepted whole-image pan view, the first test shows that it is now asked for. Doc comment, `known-limits.md` and `test-inventory.md` checked. The reviewer's `.\tools\check.ps1`: fmt OK, personal data OK, cargo audit OK, test OK (3284 passed, 0 failed, 122 ignored), clippy OK, no clippy warning; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d9bab45, files 52f695ce…, unchanged during the run. `CHANGELOG.md`: one Fixed line. Leftovers: none besides the owner's hand check (`TN002683.tif` at 75 % in RAW and JPEG mode; also a step at 51 % after standing still 1 s, since a medium image near 50 % may now get a whole-image pan view); the large TIFFs stay in `backlog.md` |
| 2026-12-02 | Hand-checked | The owner's hand check approved (2026-12-02): `TN002683.tif` at 75 % in RAW and JPEG mode, and a step at 51 % after standing still 1 s |
