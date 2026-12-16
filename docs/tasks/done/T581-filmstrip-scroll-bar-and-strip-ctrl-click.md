# T581. A scroll bar under the filmstrip; Ctrl+click in the map's strip — Done

- **Why:** two findings of ADR 0028 L3's hand check (owner, 2026-12-16). (1) The filmstrip, in the
  preview and under the map, can only be scrolled with the wheel; the owner wants a scroll bar
  (ADR 0017 U3-Q3, amended 2026-12-16). (2) With "Show only images without a position" ticked and
  nothing marked, a Ctrl+click in the map's filmstrip also marks the current image even when the
  strip hides it, so a rating or Delete then acts on an image the user does not see (from T579's
  review).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (`draw_filmstrip` and its
  tests), `crates/rawstride/src/browse.rs` (`Tab::click_in` and its tests),
  `crates/rawstride/src/preview.rs` (only if a helper there must change), `docs/test-inventory.md`.
- **Model:** Opus — the strip's drawing, scrolling and clicks are reworked in two uses (the preview
  and the map) whose behaviour must stay as it is.
- **Looks like:** the contact sheet's scroll bar: the `egui::ScrollArea::vertical()` with
  `id_salt("contact-sheet")` in `main.rs`, drawn with the app's default `ScrollStyle` (egui's
  floating bar, which shows when the pointer is over the area). The filmstrip's bar is the same
  kind, lying horizontally.
- **What:**
  1. **The cells as now.** In `draw_filmstrip` the strip's rect is allocated, scrolled to the
     current image (`scroll_target`), moved by the wheel, clamped (`clamp_offset`), and its cells
     drawn, hit-tested (`hit_test`) and given their hover texts, context menu, double click and
     position marks as now, at `self.filmstrip_offset`. Only the wheel's condition changes: it
     uses `response.contains_pointer()` in both uses (today the preview uses `hovered()`), so the
     wheel also works with the pointer over the bar.
  2. **The bar on top.** After the cells, a scroll area is put over the same rect, the way the
     contact sheet puts its area in a rect (`ui.scope_builder(egui::UiBuilder::new()
     .max_rect(rect), …)`): `egui::ScrollArea::horizontal()` with `id_salt("filmstrip")`,
     `auto_shrink([false, false])`, `horizontal_scroll_offset(self.filmstrip_offset)`,
     `scroll_source` with `mouse_wheel: false` and the rest default (so the bar can be dragged),
     `enable_scrolling(!blocked)`, and `show` with empty content of the size
     (`filmstrip_width(count)`, `FILMSTRIP_HEIGHT`). egui then draws the contact sheet's floating
     bar along the strip's lower edge, only when the cells do not fit; the strip does not grow.
  3. **One offset.** After the area is shown, `self.filmstrip_offset` is set from its output's
     `state.clamped_offset().x` (not the deprecated `offset()`), then `clamp_offset` as now. A
     drag on the bar therefore moves the cells from the next frame; `ctx.request_repaint()` is
     called when the offset changed, so that frame comes at once.
  4. **What the bar takes.** When the cells do not fit, the bar's band (its width in egui's
     style, along the strip's lower edge, inside the label bar) belongs to the bar: a click or a
     drag there moves the strip and is never a click on a cell (it neither steps nor changes the
     marking), and a hover there shows no cell's hover text. Everywhere else in the strip, a click
     in the preview's strip still only steps to the image (T111 point 7), and a click in the map's
     strip still works as in the contact sheet (ADR 0028 §4.6, approved point 3). When all cells
     fit, there is no bar and nothing changes. While the strip is blocked (a dialog open), the bar
     does not move it, as the wheel does not.
  5. **Ctrl+click in the map's strip.** In `Tab::click_in`, when `strip` is true and
     `!list.contains(&self.current)`, a Ctrl+click marks or unmarks only the clicked image:
     `self.selection.ctrl_click(index, index)` in place of `ctrl_click(self.current, index)`, so the
     hidden current image is not marked first. When the current image is in the strip, and in the
     contact sheet, Ctrl+click works as now.
- **Tests to add:**
  - `browse.rs`: `a_ctrl_click_in_the_map_strip_never_marks_a_hidden_current_image`: with
    `setup` and `without_positions` as the file's other strip tests, the current image one that is
    not in the strip's list, nothing marked; `strip_click` with Ctrl on an image in the strip marks
    only that image; a second Ctrl+click on another strip image adds it; the current image is
    never marked. And with the current image in the strip and nothing marked, a Ctrl+click marks
    both, as now.
  - `main.rs`, `MapWindow` (`photos`, `frame` with `PointerMoved` and `pointer_button`): a strip
    with more images than fit. Before any drag, the cells are where `strip_cell` finds them (it
    assumes offset 0), so the strip has not grown. With the pointer over the strip, the bar's
    handle is a shape with alpha above 0 at the strip's lower edge; with all images fitting there
    is none. Dragging the handle to the right raises `filmstrip_offset`; the current image, the
    marking and the map's view are unchanged. A click in the bar's band does not change the
    marking.
  - `main.rs`, the preview's strip, through `MapWindow` in the preview as
    `a_short_map_uses_all_visible_images_and_the_preview_uses_its_own_strip` uses it: in a strip
    with more images than fit, dragging the bar's handle raises `filmstrip_offset` without a step;
    a click afterwards on a cell's image (above the bar's band) steps to that image and leaves the
    marking.
  - The existing tests of the strip (clicks, the wheel, the position check box, `scroll_target`)
    pass unchanged.
- **Not in this task:** the contact sheet; any change to the filmstrip's cells, height, keys or
  the "only the marked" button; a bar that is always shown (the default style is kept).
- **Rules:** `docs/tasks/README.md`, rules 13 and 14 (no new text is needed). No new
  dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Open | Added (ADR 0028 L3's hand check; ADR 0017 U3-Q3 amended 2026-12-16) |
| 2026-12-16 | Open | Cold read: the cells drawn as now and the scroll area put over their rect afterwards with empty content (points 1–2), not the cells inside it; the offset read with `clamped_offset()` and a repaint after a drag (point 3); what the bar's band takes, and the blocked strip (point 4); the wheel on `contains_pointer()` in the preview too; point 5's check named; the tests' harnesses named (`MapWindow`, also in the preview), the bar found by its alpha after a hover, `strip_cell` used before the drag |
| 2026-12-16 | Ready for review | Points 1–5 done. egui 0.37 has no `ScrollArea::enable_scrolling`; the owner chose (2026-12-16) `ScrollSource { scroll_bar: !blocked, mouse_wheel: false, ..Default::default() }` in its place, to be recorded by the reviewer. Three tests added (`browse.rs` 1, `main.rs` 2). `.\tools\check.ps1` all OK: 4544 passed, 0 failed, 145 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 17418d9880c65409d63faf369ca4ddd313aad441, files 2b34376ba354cf755eceddd9b7f568b09bc84379b610ba86155d0c7ba659ecb9, unchanged during the run |
| 2026-12-16 | Done | Reviewed: points 1–5 and the tests as written; the bar senses click and drag in its band (egui 0.37), so a click there is never a cell's, and with `scroll_bar: false` it only senses hover while blocked. The owner's `ScrollSource` choice in place of `enable_scrolling` changes no requirement (ADR 0017 U3-Q3 is met as written), so no ADR text changes. Noted: egui's default fade (as in the contact sheet) shades the strip's ends where more images lie. Reviewer's `.\tools\check.ps1`: all OK, 4544 passed, 0 failed, 145 ignored, no clippy warnings; same Tested state as the agent's run. CHANGELOG: Changed (the preview's strip) and the Map view's Added line. Plan row L3: T581 awaits the owner's hand check. No leftovers. |
| 2026-12-16 | Done | Hand-checked by the owner: the bar dragged in the preview's and the map's strip, and a Ctrl+click in the map's strip with "Show only images without a position" ticked marks only the clicked image; all passed. |
