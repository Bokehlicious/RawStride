# T584. ADR 0028 L4: Show on Map, Copy and the Location section in the preview — Done

- **Why:** ADR 0028 L4, §4.8, L4-Q1, L4-Q4, L4-Q5, L4-Q7, L4-Q9 (owner, 2026-12-16). The Location
  section of T583 gets its two buttons and a place in the preview's right column, so the user goes
  from an image to its place on the map and copies its position. After this task the reviewer runs
  `latency.ps1` with the owner and the owner hand-checks L4 against §4.8. Chain: T582 → T583 →
  T584 (this task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/settings.rs`, `crates/rawstride/src/location_text.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/shell.rs` (the `Command` variant;
  `acts_in` falls to `Where::Both`, which is right for the inspector and the preview),
  `crates/rawstride/src/shell_text.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — state followed over frames in the shell's largest file, the preview left for
  the map.
- **Looks like:** the buttons: the Camera Data section's Copy button (`draw_camera_data`) and the
  preview's Zoom section's buttons, side by side under the section's lines. The preview's section:
  the inspector's Location section of T583, drawn by the same function.
- **What:** (find functions by name; line numbers move)
  1. **The preview's section** (L4-Q1): `BandSection::PreviewLocation`, last in
     `draw_preview_column`'s list after `PreviewCameraData`, with `ShellSettings::preview_location`
     (`preview_location` in the settings file, `Collapsed` by default, saved and read as
     `preview_camera_data` is; the settings tests that list the whole file are extended). It is
     drawn by T583's `draw_location_section`, with the same content as in the inspector. The
     column's `toggled` array and its destructuring grow to six.
  2. **The preview's read:** in `follow_inspector` the metadata read's `shown` gets a preview
     branch, as `camera_data_shown` has: in the preview it is true while the preview's column is
     open and `preview_location` is `Open`; outside the preview it stays T583's rule. The Exif,
     histogram and camera data rules are unchanged. Offline catalog images are already left out of
     `image` there, so no read is sent for them.
  3. **An offline image in the preview** (L4-Q9): `draw_preview_column` returns after
     `draw_image_column_heading` for an image whose catalog kind is offline (`NotConnected` and
     `NotUnique` alike). The column is restructured so that it then still draws the Location band
     and, open, the section as T583 point 6 says (the catalog's coordinates alone). Nothing else of
     the column changes for such an image.
  4. **Copy** (L4-Q4): a button `Copy` under the lines, in both places. It puts T583's
     `location_coordinates` of the section's `LocationState::Position` (five decimals,
     "59.32930, 18.06860", no altitude) on the clipboard with
     `ui.ctx().copy_text`. It is disabled while the section has no position (No position, reading,
     Position could not be read). An offline image's catalog coordinates are copied in the same way.
  5. **Show on Map** (L4-Q5): a button `Show on Map` beside Copy, in both places, with the same
     disabled rule. A click on the small map does the same while a position is shown (the pointer
     shows a hand over it then); the small map's view never changes with the wheel or a drag (§4.8
     point 3; the wheel may scroll the column as elsewhere in it). Both push a new
     `Command::ShowOnMap`. Its text in `command_text` (`shell_text.rs`, which matches every command)
     is `Show on Map`; `command_enabled` gets a real rule: the active tab has a current image and
     the section shows a position for it. It is not in a menu and has no `KeyAction` (L4-Q5: **T**
     switches to the map already). To get the command out of the drawing, `draw_inspector`,
     `draw_columns` and `draw_preview_column` take a `commands: &mut Vec<Command>` (or return the
     click), all in `main.rs`; their callers and the test that calls `draw_columns` follow.
  6. **What Show on Map does** (a method in `main.rs`; the pending point in `map_state.rs`):
     - in the preview, the preview is left as Escape leaves it (gray picking ended and an open
       compare closed first), through `switch_mode(ViewMode::Grid)` with its returned scroll kept,
       as `ToggleView` does;
     - the active tab's `map.shown` is **set** (not toggled), and the rest is done as
       `Command::ToggleMap` does when it turns the map on (the map strip's follow cleared,
       `followed` and `follow_target` set to `None`); the clusters start at the next `draw_map` as
       they do today;
     - the image stays current and the marking is set as a plain click on an image in the map's
       filmstrip sets it (`Selection::click` on its index: the marked set emptied, the anchor set).
       It is not done through `strip_click`, which ignores an image the check box "Show only images
       without a position" hides from the strip;
     - the map shows the pin: when `tab.map.view` is `None` (the map follows all places, §4.6
       point 1) it is left `None`, since the fitted view holds every pin. Otherwise a new
       `TabMap::show_point: Option<WorldPoint>` is set to the image's point: the Map view's own pin
       for it when it has one (`map_state`'s `position(tab, path)`, so the pin shown is the one
       brought into view, also in a catalog tab whose file changed after indexing), otherwise the
       section's position (`to_world`); and
       the next `draw_map`, which knows the map's size, applies `view_showing` to its view, keeps
       the result in `tab.map.view` (zoom unchanged, as L3-Q5) and clears `show_point`;
       `view_showing` giving `None` (the pin already in view) leaves the view as it is. The
       section's position is the fallback because `filter_values` may not hold one yet in a folder
       tab whose map was never shown.
  7. **The texts** (rule 13), in `location_text.rs`: `Copy`, `Show on Map` (also used by
     `command_text`), and the hover texts `Copy the position` and `Show the image on the map`.
     `docs/glossary.md`: Show on Map, Copy (as in the Camera Data row), Copy the position and Show
     the image on the map added to the Location section's row of T583.
- **Tests to add** (the interface's through the button, the click or the drawing, `reviewing.md` §6):
  - `settings.rs`: `preview_location` saved and read, `Collapsed` without a line.
  - `location_text.rs` and `shell_text.rs`: the texts and the command's text.
  - `main.rs`, with a window fixture that draws the columns and calls `follow_inspector` (the
    map's `MapWindow` fixture extended to do both, and to keep `platform_output.commands` so
    `OutputCommand::CopyText` can be read):
    - the preview's section collapsed reads nothing; open, it shows the image's position after the
      delay, as in the inspector; its state is remembered apart from the inspector's;
    - Copy puts "59.32930, 18.06860" on the clipboard and is disabled for an image without a
      position, for an unreadable file and while reading; the copied text is read back by
      `position_text::parse_coordinates` as the same position (§4.8 point 1);
    - Show on Map from the inspector in a folder tab whose map was never shown: the map is shown,
      the image is current and nothing else is marked, `tab.map.view` is `None`, and its pin is
      drawn when the positions are read;
    - Show on Map with the map already shown: it stays shown (not toggled off);
    - Show on Map with a kept view elsewhere: after the next frame the pin is inside the map, the
      zoom the same within 1e-9; with the pin already in view the kept view is unchanged;
    - Show on Map with "Show only images without a position" ticked: the image becomes current;
    - Show on Map from the preview: the preview is closed and the map is shown;
    - a click on the small map does what the button does; the wheel and a drag over it leave its
      view unchanged;
    - an offline catalog image in the preview (`SearchWindow::open_catalog_with_offline`, with a
      hit that has a position): the Location section shows the catalog's coordinates, Copy and
      Show on Map work, and no metadata read is sent;
    - the preview with an edited image's export shown: the section shows the original's position.
- **Not in this task:** Set on Map… and Remove Position (L5); the measurement with `latency.ps1`,
  which the reviewer runs with the owner before the hand check (§4.9 L4-Q10).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Blocked | Added (ADR 0028 L4); waits for T583 |
| 2026-12-16 | Blocked | Cold read: `shell_text.rs` added (`command_text` matches every command) and a real enabled rule; the drawing functions take the commands; the map moved through a pending `show_point` applied in `draw_map`, since the map's size is known only there; the map set, not toggled; the marking as a plain click, not through `strip_click`; the preview left through `switch_mode` as Escape does (the test of Escape not opening the preview dropped: it never does); the preview's read branch; offline kinds `NotConnected` and `NotUnique`; the fixture extended for the columns and the clipboard |
| 2026-12-16 | Blocked | Chain review: see T583. Here: `shell.rs` added; Copy from `location_coordinates`, and a test that `parse_coordinates` reads it back; `show_point` from the Map view's own pin when there is one; the offline test in `SearchWindow`; the glossary's Copy texts; a test of the original's position with the export shown |
| 2026-12-16 | Open | T583 Done |
| 2026-12-16 | Ready for review | Added the independent preview Location section and the Copy and Show on Map controls in both columns, including offline catalog images. The map brings the current image's pin into a kept view at the same zoom. Added 12 tests. All seven checks in `check.ps1` passed (4584 tests passed, 145 ignored, 0 failed). `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 0af4631bdd0f529f8edbc3837851e11d76976b78`, `Tested state: files 2ff778ddae928955429fdcebd5c9ffa440daacb01e7755a4354e371cc00b1703` at start and end. |
| 2026-12-16 | Done | Review: every point and test of the task is there; the buttons are `egui::Button` with `add_enabled`, as the Camera Data section's Copy; the preview is left as Escape leaves it; the marking through `Selection::click`. One crate and eight files of the task's list, so no extra code review (`reviewing.md` §8.3). The reviewer's `check.ps1`: all OK, 4584 passed, 0 failed, 145 ignored, the same `Tested state` (HEAD and files) as the agent's run, no clippy warnings. Noted, not changed (cosmetic, a user cannot notice them): the button texts go through three new `ShellText` variants that only call `location_text`; the new doc comments and `preview_location`'s field and key lack the ADR references their neighbours have; the settings tests sit under T583's heading. Theoretical: a `show_point` stays pending if the map is not drawn in the next frame and is applied when it is. No owner decisions; no leftovers for `known-limits.md`. Next: `latency.ps1` with the owner, then the owner's hand check of L4 against ADR 0028 §4.8 |
| 2026-12-16 | Measured | **`latency.ps1` (L4-Q10),** release build at HEAD ff13307, RIGHT 13 times in a folder tab's preview (14 images of one file type, all with a position), the preview's column open: Location collapsed, region 384,240,1152,720, first change median 9.4 ms (4.7–16.6), one change per step; Location open, same region, 8.2 ms (5.2–12.8), a second change 325–412 ms later in 8 of 13 steps; a control run with Location open and region 384,240,1000,720, 8.2 ms (4.8–15.8), the second change about 330 ms later in the same steps. **The limit is met:** the image comes as fast with the section open. **For the hand check:** the owner sees All Camera Data and Location flash once after each image change, only with Location open. Not yet reproduced (`reviewing.md` §6). The likely cause is in the code: All Camera Data keeps the answers of the last 64 images, while the Location section's read keeps one image and is read again after `INSPECTOR_READ_DELAY`; while reading, the section is only the map's height, and the coordinate line and "Source: …" are added when the position arrives, so the column's content changes height once per step. To be reproduced in the hand check and made a task |
| 2026-12-16 | Hand-checked | L4's hand check by the owner against ADR 0028 §4.8 and L4-Q1–L4-Q11, 18 points: 17 passed (the inspector's section, its place and start, the map, line and source, Camera and Added, stepping, No position, several marked, a change in the metadata window; Copy pasted into the Position field and another program; Show on Map with the first and a kept view; the small map's click, no zoom or drag; the preview's section, remembered apart, after a restart; Show on Map from the preview and Escape; an edited image's export; a catalog tab; a disk not connected; an unreadable file and 0, 0; both themes). **Failed:** with All Camera Data open the column is scrolled to reach Location; at each new image the section shows "Reading metadata …" in an area only the map's height, two rows lower than the map with its line and source, so the column grows shorter, scrolls up, and All Camera Data jumps (the flash of the measurement). The cause is in `draw_location_details`'s reading branch, against L4-Q11. Taken up by T585 |
