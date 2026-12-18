# T596. ADR 0028 L5: drag images from the filmstrip onto the map — Done

- **Why:** ADR 0028 L5, §4.13, L5-Q1, L5-Q2, L5-Q8 (owner, 2026-12-17). The user places images by
  dragging them from the filmstrip under the map and dropping them where they were taken. The
  write, its question and its faults are T593's; this task adds the drag. After this task the
  reviewer runs `latency.ps1` with the owner (L5-Q14) and the owner hand-checks L5 against §4.13.
  Chain: T593 → T594 → T595 → T596 (this task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/map_draw.rs`, `docs/test-inventory.md`.
- **Model:** Opus — pointer state followed over frames across two areas of the shell's largest
  file.
- **Looks like:** the pile: the map strip's cell thumbnail (`paint_cell`'s image) made small, with
  the Map view's cluster pin and count (`paint_pins`, `map_cluster_count_text`) on its corner; the
  point: the Map view's current-image pin (`MapPinStyle::Current`) as `paint_location_map` draws it.
- **What:** (find functions by name; line numbers move)
  1. **The drag starts** (L5-Q1): in `draw_filmstrip`, a map strip cell (`StripUse::Map`) senses
     `egui::Sense::click_and_drag()` instead of `click()` while not `blocked`. A click without
     movement and a double click stay as they are. At `drag_started` the main window keeps a new
     `map_drag: Option<MapDrag>` with the images carried as paths in the tab's own form (not
     indexes, which a relisting can move): the marked images in the shown order
     (`tab.selection.marked_in(&tab.visible)`) when the cell's image is marked, otherwise that image
     alone; the grabbed cell's file index, for the pile's picture; and the active tab's index
     (`Tab` has no id), so a drag never acts on another tab. A drag never changes the marking or
     the current image. The strip's scroll bar band along its lower edge (shown when the cells do
     not fit) takes presses there for scrolling, so a drag starts above it.
  2. **While dragging:** the pile is painted on a foreground layer (`egui::LayerId` with
     `egui::Order::Tooltip`) beside the pointer, below and right of it, so it does not hide the
     point: the **grabbed** cell's picture (its texture is in the strip's kept range, as
     `paint_cell` chooses it through `cell_picture` and `paint_fitted_thumbnail`, so the pile is
     painted in `main.rs`, which has them), otherwise the cell's empty look, about 56 points wide,
     and when more than one image is carried a cluster pin with `map_cluster_count_text(n)` on its
     top right corner. Over the map's rectangle a pin in `MapPinStyle::Current` is painted centred
     on the pointer: that is the point (L5-Q2); a new function in `map_draw.rs` paints that pin and
     the count pin. No text is a literal there (rule 13). The pointer is
     `egui::CursorIcon::Grabbing`.
  3. **Zoom while dragging:** the wheel over the map zooms at the pointer while a drag is held, as
     it does without one. `map_pointer`'s zoom needs the map's own `hover_pos`, which a drag of
     another widget takes away: it uses the response's `contains_pointer()` with the context's
     pointer position instead, so the wheel still does nothing over the map's buttons. A drag of the
     map itself still pans it; a pin is never moved by any drag (L5-Q8).
  4. **The drop**, detected in `draw_map`, which has the map's rectangle and the view drawn that
     frame (`draw_map` runs before `draw_map_strip`): while `map_drag` is set, the frame where the
     pointer's primary button is released (`ctx.input(|i| i.pointer.primary_released())`, not the
     cell's `drag_stopped`, which egui also gives on Escape and which a cell scrolled out of range
     never gives) with the map's response `contains_pointer()` (false over the buttons and the
     attribution, which are their own widgets) takes the point under the pointer
     (`MapView::to_world_point` of the pointer less the rectangle's corner, then `to_lat_lon`) and
     gives it to T593's `ask_set_position` with the carried paths. A release over a pin is never a
     click, so no pin is hit-tested: it is the exact point, never the cluster's centre (L5-Q2). A
     point outside the world (x or y outside 0..1) does nothing. Released anywhere else, nothing
     happens; `map_drag` is cleared at every release.
  5. **Placing:** a drag started while T595's placing is on ends placing (`TabMap::placing`
     cleared), so a drag and placing are never held at once.
  6. **Cancelled:** Escape while dragging (taken in the key loop before `FixedKey::ClearMarking`
     and in the same place as T595's Escape for placing, so the marking stays), a dialog opening, the active tab changing, the map leaving the tab
     (**T**, the preview) or the strip not drawn in a frame (a window too low for it) clears
     `map_drag`; the release then does nothing.
  7. **Not blocked by an empty map:** with T593 point 1 the map takes a drop also when no image of
     the tab has a position.
- **Tests to add** (through the pointer on the drawn strip and map, `reviewing.md` §6), with the
  map's `MapWindow` fixture as T593 extends it (a drag is a press on a cell above the scroll bar
  band, moves, and a release):
  - a drag from a marked cell with three marked carries the three: after the drop the question of
    T593 names 3 images; from an unmarked cell with others marked, only that image, and the marking
    is unchanged after the drop;
  - one carried image without a position dropped on the map is written at once: the worker's
    `write_edits` gets an `Edit::Position` whose coordinates are the view's point under the release
    within 1e-6 degrees, without altitude;
  - dropped on a cluster, the coordinates are the pointer's point, not the cluster's, within 1e-6;
  - released over the strip, over the zoom buttons or outside the map, and after Escape while
    dragging: nothing is written and no question is asked; after Escape the marking is unchanged;
  - the wheel over the map while dragging changes the view's zoom;
  - while dragging three images the frame's shapes hold the count "3" and a pin at the pointer;
  - a plain click and a double click on a cell do what they did before (the existing tests pass);
  - a drag over a pin does not move it: the pin's position is the same after the drag;
  - a drag started while placing (T595) ends placing, and its drop writes the carried images.
- **Not in this task:** the write, the question and their faults (T593); `latency.ps1`, which the
  reviewer runs with the owner before the hand check (L5-Q14).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L5); waits for T595 |
| 2026-12-17 | Blocked | Cold read: the release detected in `draw_map` (it runs before the strip and has the frame's view) from the pointer's release and the map's `contains_pointer`, not the cell's `drag_stopped`; paths carried, the tab by its index; the pile shows the grabbed cell's picture, painted in `main.rs`; zoom through `contains_pointer`; the scroll bar band; Escape before `ClearMarking`; the strip not drawn clears the drag; the fixture from T593 |
| 2026-12-17 | Blocked | Chain review: a drag started while placing ends placing (point 5), Escape in the same place as placing's; a test added |
| 2026-12-17 | Open | T595 done |
| 2026-12-18 | Ready for review | Done as written, with one deviation the owner approved (2026-12-18): in egui 0.37 the map's `contains_pointer()` is also true over its zoom buttons and attribution link (same layer), so the map's own surface is `contains_pointer()` less the controls' column and the link's rectangle from the last frame (`pointer_on_map`), for the wheel and the drop; `map_attribution` returns the link's rectangle. 8 window tests and 1 `map_draw.rs` unit test. check.ps1 all OK: 4723 passed, 0 failed, 145 ignored; no clippy warnings. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 836e0505b621a671f7be2e7a5e315ec8b7270ee4`, `files 39c14e07bf9e3457d53a8e41b5cf5759fcc9fa3844b0b4a221c1fdc89c34b6b7`, unchanged during the run |
| 2026-12-18 | Done | Review: points 1–7 and the nine tests as written; the point's pin is `paint_location_map`'s, the pile through `cell_picture` and `paint_fitted_thumbnail`, no literal in drawing code; the written place is read back with ExifTool (within 1e-6, no altitude), stricter than the worker's edit. Only the four listed files and this one; no extra code review (one crate, two code files). The owner's approved deviation (the map's own surface less its controls) written into ADR 0028 after §4.14. Reviewer's `check.ps1` (same `files` state 39c14e07…) all OK: 4723 passed, 0 failed, 145 ignored; no clippy warnings. Left in this log as theoretical: on a touch screen, egui's drag-to-scroll of a strip longer than the window (`DragScroll::OnTouch`) may take a drag before the cell; the controls' rectangles are one frame old. Change log: the drag added to the Map view's line. Next: `latency.ps1` with the owner (L5-Q14), then the owner's hand check of L5 |
| 2026-12-18 | Measured | **`latency.ps1` (L5-Q14),** as L4-Q10's run with Location open, unchanged: release build at HEAD d5a091c, RIGHT 13 times in a folder tab's preview, the preview's column open with Location open, region 384,240,1152,720; first change median 16 ms (9.5–21.2), one change per step (`results\l5-location-open.csv`). **The limit is met** (V1, median ≤ 30 ms; V2, one change). Against L4's 8.2 ms (5.2–12.8) the median is about one frame later (60 Hz); not measured again. L4's second change 325–412 ms after a step, with Location open, is gone |
| 2026-12-18 | Hand-checked | L5's hand check by the owner against ADR 0028 §4.13 and L5-Q1–L5-Q15, 18 points (T593–T596): all approved, except: point 2, the pointer while dragging is Windows' four-arrow move pointer, as winit shows `CursorIcon::Grabbing` on Windows, which has no grabbing hand; accepted for good by the owner (`known-limits-accepted.md`, the Map view). Point 16, a file that cannot be written: a read-only RAW file got the position, rightly, as its XMP sidecar is written; with a read-only sidecar or JPEG the file is refused and the others are written, approved. Point 17, a catalog tab on a disk not connected, not checked by hand (covered by T593's tests) |
