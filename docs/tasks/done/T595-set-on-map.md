# T595. ADR 0028 L5: Set on Map… in the Location section — Done

- **Why:** ADR 0028 L5, §4.13, L5-Q5 (owner, 2026-12-17). An image without a position gets one by
  a click on the map, started from its Location section in the inspector or the preview. The
  write is T593's. Chain: T593 → T594 → T595 (this task) → T596.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/location_text.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — a mode of the map followed over frames, entered from the preview, in the
  shell's largest file.
- **Looks like:** the button: Show on Map and Copy in `draw_location_section` (`egui::Button` with
  `add_enabled`). The line on the map: the map's own texts (`paint_map_text`), at the top centre.
- **What:** (find functions by name; line numbers move)
  1. **The button** (L5-Q5): `Set on Map…`, first in `draw_location_section`'s button row, shown
     only while the section's state is `LocationState::NoPosition` for a file with metadata support
     (a file type without it shows "No position" alone, as in L4). `location_state` gives
     `NoPosition` for both, and `draw_location_section` knows no path, so it gets two parameters
     from its two callers (`draw_inspector` and the preview's column): whether the image has
     metadata support (`supports_rating`) and whether it is offline. For an image on a disk not
     connected it is greyed out with `on_disabled_hover_text(volume_not_connected_text())` (a
     disabled button shows no plain hover text). It pushes a new `Command::SetOnMap`;
     `command_text` gives `Set on Map…`; `command_enabled`: the active tab has a current image
     shown (checked as `offline_current` checks it; `current_location` alone gives `NoPosition`
     without one), connected, with metadata support, whose section shows No position, and no batch
     or editor's write running (T593 point 5). It is in no menu and has no `KeyAction` (L5-Q13).
     By design, a placing cancelled later has already closed the preview and marked the image
     alone (point 2).
  2. **What it does** (a method beside `show_on_map`): from the preview, the preview is left as
     `show_on_map` leaves it; the tab's `map.shown` is set and the map strip's follow cleared as
     there; the image stays current and is marked as a plain click marks it
     (`Selection::click`). The view is **not** moved: a kept view stays, and with none the map
     shows what it shows now (L5-Q5: the map stays where it last was). A new
     `TabMap::placing: Option<PathBuf>` holds the image in the tab's own form
     (`tab.files[tab.current]`, as `offline_in` and `ask_set_position` take it, not the
     cwd-resolved path of `inspector_subject`).
  3. **While placing:** a line at the top of the map, `place_on_map_text(name)`, "Click on the map
     where {name} was taken. Press Esc to cancel.", `name` the file name. It wraps within the map's
     width less the zoom buttons' column, so a long name is never cut off (rule 13): a wrapping
     variant of `paint_map_text` in `map_draw.rs` (today's uses `layout_no_wrap`), on the map's own
     text background, below nothing and beside the zoom buttons, not over them. The pointer over
     the map is `egui::CursorIcon::Crosshair`. Wheel, drag and the zoom buttons work as usual, also
     with no image of the tab positioned (T593 point 1). A click on a pin or a cluster does not
     select while placing, and a right-click opens no menu.
  4. **The click:** placing has its own branch in `draw_map`, before the pin branch (which runs
     only with pins and a hit). A primary click on the map (not a drag, not on its buttons) gives
     the point under the pointer (`MapView::to_world_point`, `to_lat_lon`) to T593's
     `ask_set_position` with the placing image alone, and ends placing; the second click of a
     double click in the same gesture does nothing (no selection, no preview). An image without a
     position is written at once (T593, L5-Q3); one that got a position meanwhile gets T593's
     question. A point outside the world (x or y outside 0..1) does nothing and placing goes on.
  5. **Cancelled** (L5-Q5): Escape, handled in the key loop after the dialog and modal checks
     (T593's question included) and before `key_map.action_of`, then `continue`, so it does
     nothing else; not while the keyboard is taken by a text field (`keyboard_taken`). Everything
     else in one check once a frame, not in each route (`Tabs::activate` is also used for a moment
     by `update_catalog_search` and must not end placing): `placing` is cleared on every tab that
     is not the active one, whose mode is not the grid with `map.shown` (**T**, the preview), whose
     current image is not the placing image (the user moved to another image), or whose `visible`
     list no longer holds it (removed, or hidden by a filter). None of these writes anything. T596
     adds one more: a drag from the strip started while placing ends placing, so the two are never
     held at once and one Escape always has one thing to cancel.
  6. **Texts** (rule 13), in `location_text.rs`: `set_on_map_label()` "Set on Map…" (also used by
     `command_text`), `set_on_map_hover()` "Click on the map to set the position", and
     `place_on_map_text(name)`. `docs/glossary.md`: the Location section's row gets Set on Map…
     and its hover text; the Map view's row gets the line.
- **Tests to add** (through the button, the click and the drawing, `reviewing.md` §6), with the
  `MapWindow` fixture drawing the columns as in T584:
  - the inspector's section of an image without a position shows Set on Map…; with a position,
    while reading, for an unreadable file and for a file type without metadata support it is not
    there; for an offline catalog image it is greyed;
  - Set on Map… from the inspector: the map is shown, the image current and alone marked, the
    kept view unchanged within 1e-9, and the frame's shapes hold the line with the file name;
  - a click on the map then writes that image's position (the worker's `write_edits`, the point
    under the click within 1e-6 degrees, no altitude) without a question, and the line is gone;
  - Set on Map… from the preview: the preview is closed and the map is shown, placing;
  - a click on a pin while placing writes the position and selects nothing;
  - Escape, switching tab, **T**, opening the preview and stepping to another image each end
    placing; no write follows a later click on the map; a double click while placing writes once
    and neither selects nor opens the preview;
  - a long file name on a narrow map: the line's galley is wrapped within the map;
  - placing in a tab where no image has a position: the wheel zooms and the click writes.
- **Not in this task:** Remove Position (T594); the drag (T596).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L5); waits for T594 |
| 2026-12-17 | Blocked | Cold read: `draw_location_section` gets the metadata support and offline flag from its callers (`NoPosition` covers both); the greyed hover through `on_disabled_hover_text`; `command_enabled` checks a current image as `offline_current`; `placing` holds the tab's own path; the line wraps (`map_draw.rs` added) beside the zoom buttons; placing's own branch in `draw_map` before the pin branch, the double click and the right-click settled; Escape's place in the key loop; ending placing in one check per frame (not in `Tabs::activate`), stepping to another image and a filter hiding it included |
| 2026-12-17 | Blocked | Chain review: Set on Map… greyed while a batch runs; a drag ends placing (T596), so one Escape has one thing to cancel; what a cancelled placing leaves (the preview closed, the image marked) stated |
| 2026-12-17 | Open | T594 done |
| 2026-12-17 | Ready for review | Done as written, with two additions: `tabs.rs` gets `Tabs::tabs_mut` for the once-a-frame check on every tab (approved by the owner in the session); `draw_location_section` gets one `SetOnMapButton` (metadata support, offline, and `command_enabled` so the button is greyed while a batch runs). The hover text reaches `main.rs` as `ShellText::SetOnMapHover`, and the line through `map_draw::paint_placing_line`, as `lib.rs` is not in the list. 6 unit tests and 7 window tests. check.ps1 all OK: 4714 passed, 145 ignored, 0 failed; no clippy warning. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 1d33f42dd03daa8a96dfa8bec90f433ed2d47911`, `files 97dea0106f4432394b6a9b33fba6e1cfe3f2d611cfdebd687facdc4b5497abf8`, unchanged during the run |
| 2026-12-17 | Done | Review: points 1–6 and the eight tests as written; the button follows Show on Map and Copy, texts in `location_text.rs`. `tabs.rs` outside the list (`Tabs::tabs_mut`, approved by the owner in the agent's session). The log's split of the tests is 5 unit and 8 window tests (13 in all, as in `docs/test-inventory.md`). No extra code review (one crate, seven code files). Reviewer's first `check.ps1` (same `files` state 97dea010…) failed only on `map_view::the_map_view_shows_when_tiles_cannot_be_fetched_and_a_tile_is_missing` ("never: every tile drawn"), the known flaky test; the second run all OK, 4714 passed, 145 ignored, no clippy warnings. Leftovers: that test became T598 (owner, 2026-12-17), its `known-limits.md` item says so. No new owner decision for the ADR. Change log: Set on Map… added to the Location section's line. T596 Open |
