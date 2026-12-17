# T586. All Camera Data keeps its height while reading — Open

- **Why:** ADR 0023 A2-Q4, changed by the owner 2026-12-16 after ADR 0028 L4's hand check (T584's
  log, T585). On an image whose camera data is not in the cache, All Camera Data shows one line,
  "Reading camera data …", instead of its search row and its groups until the answer comes. The
  column grows shorter and longer again; scrolled to its end, it jumps, in the inspector and in
  the preview. The section now keeps the height it last had in its place while it reads.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/camera_data.rs` (`CameraDataView`),
  `crates/rawstride/src/main.rs` (`draw_camera_data` and its tests, the `MapWindow` fixture),
  `docs/test-inventory.md`.
- **Model:** Opus — the cold read found gaps in how the height is measured and in the window test.
- **Looks like:** the section as T370 draws it; nothing new is drawn.
- **What:** (find functions by name; line numbers move)
  1. `CameraDataView` (one for the inspector, one for the preview) gets `last_height:
     Option<f32>`, the height the section's content took the last time it was drawn with an
     answer (`CameraAnswer::Read` or `CameraAnswer::Failed`). It is not saved and lasts the
     session. `draw_camera_data` draws its content inside one `ui.scope`, and `last_height` is that
     scope's `response.rect.height()` (not the cursor's move, which holds one `item_spacing.y`
     more). The early returns of the three branches are restructured so that the `Read` and
     `Failed` paths both record the height and `None` never overwrites it.
  2. In `draw_camera_data`, while there is no answer (`None`): with a `last_height`, the reading
     text is drawn at the top of one block of that height (`allocate_ui` with `set_min_size` of the
     width and the height, as T585 does for the Location section), so the section takes the same
     room as before; without one (the first image the place shows in the session), one line as
     today. The reading text is the same.
  3. Nothing else changes: the search, Copy, the groups, a failed read's text, the cache and the
     reads. When the answer comes the section takes its new content's height, so the column
     changes height once at most, not twice. The old rows are never shown for another image
     (ADR 0023, A2-Q5's readings).
- **Tests to add:**
  - in `main.rs`, a small harness that draws `draw_camera_data` 240 points wide inside a
    `ui.scope` and returns that scope's `response.rect` (no existing test draws it; the data built
    from `rawstride_metadata::{CameraGroup, CameraTag, CameraValue}` as the `camera_data.rs` tests
    do), into one `CameraDataView`: an answer with two groups, then `None`: the second rectangle
    has the first one's height within 0.5 points, and it shows "Reading camera data …" and no
    group heading; the same after a `Failed` answer; a fresh `CameraDataView` with `None` gives
    one line's height, as today;
  - in the map window tests, with T585's way to open the preview's All Camera Data (Location
    collapsed) and the window's `height` lowered until the column must scroll (`empty.jpg` gives
    some 15–20 rows): show the first image (`a.jpg`) in the preview until its camera data is
    shown, scroll the column to its end (`scroll_at` with a large negative delta), then step with
    → to `b.jpg`, whose camera data has not been read: "Reading camera data …" is shown in at least
    one frame, and in every frame while it is shown, the column's text "ALL CAMERA DATA" stays at
    the same height on the screen within 0.5 points.
- **Not in this task:** the change of height when the new image has more or fewer rows than the
  last one: that is a change of what is shown (a search that hides every group is an answer too,
  so the next image keeps that short height). A section that is collapsed reads nothing, as
  before.
- **Rules:** `docs/tasks/README.md` (rules 5, 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Blocked | Added (ADR 0023 A2-Q4, owner 2026-12-16); waits for T585, whose fixture opens the preview's All Camera Data |
| 2026-12-16 | Blocked | Cold read: the height measured as the content scope's rectangle (the cursor's move holds one spacing more), the branches' early returns restructured so `None` never overwrites it, "first image" is the first in the session (the view is not reset with the cache), a harness for the unit test, a `Failed` case, the window test's images, height and a frame with the reading text required; Model Sonnet → Opus. Theoretical, left here: a group opened or closed by animation when the image changes keeps an in-between height for one read |
| 2026-12-17 | Open | T585 done: `MapWindow::with_location(name, preview_camera_data)` opens the preview's All Camera Data |
