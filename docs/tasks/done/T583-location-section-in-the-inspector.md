# T583. ADR 0028 L4: the Location section in the inspector — Done

- **Why:** ADR 0028 L4, §2.2, §4.8, L4-Q1–L4-Q3, L4-Q6–L4-Q9, L4-Q11 (owner, 2026-12-16). The inspector
  shows where the current image was taken: a small map with a pin, the coordinates and the
  altitude, and whether the position is the camera's or added. The buttons and the preview's
  section come in T584. Chain: T582 → T583 (this task) → T584.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/settings.rs`, `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/location_text.rs` (new), `crates/rawstride/src/lib.rs`,
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — state followed over frames in the shell's largest file, the inspector's read
  shared by two sections.
- **Looks like:** the band: the inspector's other sections (`draw_library_band`, as Histogram and
  Camera Data). The lines: `draw_label_value_rows` and `column_note`, as the Info section. The map:
  the Map view's background and current pin (`MapBackground::paint`, `map_colours`, T577's pin
  colours), in the column's width.
- **What:** (find functions by name; line numbers move)
  1. **The setting** (L4-Q1): `ShellSettings::inspector_location`, `inspector_location` in the
     settings file, `Collapsed` by default, saved and read as `inspector_camera_data` is.
  2. **The band:** `BandSection::InspectorLocation`, last in `draw_inspector`'s list, after
     `InspectorHistogram`, titled `Location`. `draw_inspector` returns one more toggled flag, and its
     caller turns `inspector_location` as it turns the others. `band_menu` gives it no menu, as
     Histogram.
  3. **The read** (§2.7, L4-Q1): the Location section uses the inspector's metadata read
     (`MetadataCache::inspector_request` and `inspector_state`), with its 200 ms delay and its
     dropped old answers. In `follow_inspector` its `shown` is true while the right column is open
     and the Metadata **or** the Location section is open (not in the preview; that is T584).
     Collapsed, with Metadata collapsed too, nothing is read. No other read is added.
  4. **What is shown** (`draw_location_section(ui, state, theme, background)` in `main.rs`, from a
     plain `LocationState` made by `location_state(...)`, which takes the inspector's state and, for
     an offline image, the tab's `filter_values`. `LocationState` is `Position { latitude: f64,
     longitude: f64, altitude: Option<f64>, origin: Option<PositionOrigin> }` (`origin` is `None`
     for the catalog's coordinates), `NoPosition`, `Reading` and `Unreadable`; T584 uses it outside
     the drawing as well. `draw_inspector` gains a `&mut Option<MapBackground>` for point 5's
     background and loads it there when first needed):
     - **a position** (L4-Q2, L4-Q3): the small map (point 5), then the line
       `location_line(latitude: f64, longitude: f64, altitude: Option<f64>)` (the read's
       `Position` holds text, parsed with `str::parse::<f64>`; text that does not parse, which the
       read's validation should never let through, gives `Position could not be read`; the
       catalog's `ImagePosition::At` is already `f64`): the coordinates with five decimals
       (`location_coordinates(latitude, longitude)`, which T584's Copy uses too), and when
       the image holds an altitude ` · {n} m`, rounded to whole metres, negative below sea level
       ("59.32930, 18.06860 · 12 m"); then `Source: Camera` or `Source: Added` from T582's
       `position_origin`. The position 0, 0 is shown as it is (L4-Q7);
     - **no position**, or a file type without metadata support (`InspectorState::Unsupported`,
       L4-Q7): `No position` (the existing `no_position_text`), no map;
     - **reading** (`InspectorState::Loading`): the text the Metadata section shows while it reads
       (`panel_text(&PanelText::Loading)`) in an empty area of the small map's size, so the
       section keeps its height while stepping (L4-Q11); no background or pin is drawn there;
     - **a read that failed** (`InspectorState::Error`): `Position could not be read`, no map.
  5. **The small map** (`paint_location_map` in `map_draw.rs`, a painter and plain data): the
     column's width, its height two thirds of it; the background with `MapBackground::paint` of a
     `MapBackground` of its own (a field `location_background: Option<MapBackground>` in
     `struct Loupe` beside `map_background`, and in its initialiser; loaded when the section first
     shows a map, so the Map view's kept scene is not made again each frame); a `MapView` of the
     map's size with `max_zoom` at least 10, `zoom` 10 (L4-Q2) and `centre` the position's
     `to_world` point, in the theme's colours; one pin at that point drawn as the Map view's current
     image of one (`MapPinStyle::Current`, its radius and colours) with `map_colours(theme).ring`
     2 points wide. The pin is drawn where the view puts the point, so it stays right when the view
     is clamped at the world's edges. A position `to_world` cannot place (beyond about 85°
     latitude) gives the line without a map. If the data cannot be read the map is the sea with the
     pin. It takes no input in this task (T584 adds the click).
  6. **An offline catalog image** (L4-Q9): `draw_inspector` hides every section but Edits for an
     image on a disk not connected; the Location section is drawn as well. Its position is the
     catalog's, `tab.filter_values.position(path)`: `At` gives the map and the coordinates alone,
     without the altitude or the source line and without a note; `None` or `Unknown` gives
     `No position`; `Unreadable` gives `Position could not be read`. No file is read for it. A
     catalog image on a connected disk is read as in a folder tab.
  7. **Changes** (L4-Q8): a position saved in the metadata window shows as soon as the
     inspector's read after the write is answered (`inspector_written`), its source included. While
     the window is open the inspector keeps its image and reads nothing (`inspector_ask`), so the
     read comes when the window has closed; this is not changed. A file
     changed outside RawStride is read again as the Metadata section's is today; a file that
     disappears leaves the list as in the contact sheet. Nothing new is added for these: the
     section follows the inspector's read.
  8. **Several marked images** (L4-Q6): the section shows the current image (`inspector_subject`),
     as the other sections. An edited image whose export is hidden under it shows the original's
     position (L-Q20), since the original is the current image.
  9. **The texts** (rule 13), in `location_text.rs`: `Location`, `location_coordinates`,
     `location_line`, `Source: Camera`, `Source: Added`, `Position could not be read`.
     `docs/glossary.md`: one row for the Location section and its texts (Camera and Added as a
     position's source); No position is already in the Map view's row and is referred to, not
     added again.
- **Tests to add** (the interface's through the drawing or the band, `reviewing.md` §6):
  - `settings.rs`: `inspector_location` saved and read, `Collapsed` without a line; the tests that
    list the whole settings file extended.
  - `main.rs`, a unit test of `location_state` on a hand-built `MetadataRead`: `exif:GPS*` in XMP
    equal to the camera's (T582's `insert_camera_position`) gives `Camera`; differing, `Added`;
    each `InspectorState` and each `ImagePosition` gives the state point 4 and point 6 say.
  - `main.rs`: while reading, the section's height is that of a shown position's map area (the
    band's rectangle within 1 point, L4-Q11).
  - `location_text.rs`: `location_line` with and without an altitude, negative and rounded
    altitudes, negative coordinates, 0, 0, and five decimals from a longer value; the other texts.
  - `map_draw.rs`: the small map's pin is in the middle of its rectangle, in the current-image
    colours, with the ring, in both themes.
  - `main.rs`, with the window fixture the inspector's tests use:
    - with Location collapsed and Metadata collapsed, stepping over three images sends no metadata
      read; with Location open, one read is sent for the image the user stops on, after the delay,
      and none for the images passed quickly;
    - an image with the camera's position shows the map, the line and `Source: Camera`; an image
      with an added position shows `Source: Added`; an image without one shows `No position` and no
      map; an unsupported file type shows `No position`; a failed read shows
      `Position could not be read`;
    - a position saved in the metadata window shows in the section after the write and the
      window's close, the source changing to Added;
    - a JPEG with `EXIF:GPS*` and an equal `XMP-exif:GPS*`, written by ExifTool as the existing
      position tests write them, shows `Source: Camera`;
    - an offline catalog image (`SearchWindow::open_catalog_with_offline`, with a hit that has a
      position; the fixture extended for it if needed) shows the catalog's coordinates without a
      source line, and no metadata read is sent;
    - an edited image whose export is hidden under it shows the original's position;
    - the band's state is saved and read with the settings.
- **Not in this task:** Copy and Show on Map, the click on the small map and the preview's section
  (T584); Set on Map… and Remove Position (L5).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Blocked | Added (ADR 0028 L4); waits for T582 |
| 2026-12-16 | Blocked | Cold read: `location_line`'s types and text that does not parse; the read after a save comes when the metadata window has closed; the pin as `MapPinStyle::Current` (not radius 7), placed where the view puts it, no map beyond ~85°; the second background's field in `struct Loupe`; a test for XMP equal to the camera's |
| 2026-12-16 | Blocked | Chain review (for T582–T584): `location_state` and `LocationState`'s variants named, as T584 uses them; `location_coordinates` for the line and Copy; `draw_inspector` gets the background; the "XMP equals the camera's" case as a unit test of `location_state` and a window test with ExifTool (no faked backend exists); the offline test in `SearchWindow`; the whole-file settings tests; a test of the original under a hidden export; No position referred to in the glossary. **For the owner before Open:** while a new image is read the section shows only "Reading metadata …", so its height shrinks and grows at each step, against §4.8's "the section stays still"; proposed: the section keeps the map's space (an empty area of the map's size) while it reads |
| 2026-12-16 | Blocked | Owner, 2026-12-16: the section keeps the map's place while it reads (ADR 0028 L4-Q11); point 4 and a test changed. Waits for T582 |
| 2026-12-16 | Open | T582 Done |
| 2026-12-16 | Ready for review | Points 1–9 done: `inspector_location` (collapsed by default); `BandSection::InspectorLocation` last, no menu; one inspector read for Metadata or Location; `LocationState`/`location_state` (catalog position passed as `Option<ImagePosition>` from `tab.filter_values.position(path)`; altitude text that is no number also gives Unreadable); `draw_location_section`; `paint_location_map`, `location_map_point` (no map beyond `MAX_LATITUDE`), `location_map_height` in `map_draw.rs`; `Loupe::location_background`; offline images show Edits and Location; `location_text.rs`; one glossary row. 22 tests (`rawstride` 2693 → 2715). The window tests call `follow_inspector` after each frame as the app's `ui` does; the failed read is a listed file not on disk (ExifTool reads a garbage `.jpg` without an error). `.\tools\check.ps1`: all OK, 4572 passed, 145 ignored, 0 failed; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d56853d3f38edf8e7e1fdb83bb493205d39d77d4, files d5f5cb7b364b619dc5eeccb139cc235aa68e5067a3d418ed71a663d99c8206cc, unchanged during the run |
| 2026-12-16 | Open | Reviewer: points 1–9 and every other test accepted; `check.ps1` by the reviewer all OK (4572 passed, 145 ignored, no clippy warnings), same Tested state. One test left: `an_offline_image_shows_the_catalogs_coordinates_without_reading_its_file` does not show that no metadata read is sent. It asserts `inspector_state(&path)` is `Loading`, which it is also while a sent read is unanswered, and for 600 ms only, so a read sent after the 200 ms delay that has not answered by then passes. Show it as `the_location_section_reads_only_the_image_stopped_on_and_nothing_collapsed` does: take the worker's `MetadataRead` events with `follow_reads` while stepping onto the offline image and for 1.5 s after, and assert that none came. The rest of the work stays; change only that test and report |
| 2026-12-16 | Ready for review | Only `an_offline_image_shows_the_catalogs_coordinates_without_reading_its_file` changed: it skips without ExifTool; it checks the drawing with a frame that does not follow the inspector (a frame's poll would take a read's answer); then it steps from another offline image onto the offline image and stays 1.5 s with `follow_reads` only, and asserts that no `MetadataRead` event came and the state is still `Loading`. Checked by hand: without `follow_inspector`'s offline filter the test fails on the offline image's read, and passes again with the filter back. Test count unchanged. `.\tools\check.ps1`: all OK, 4572 passed, 145 ignored, 0 failed, no clippy warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d56853d3f38edf8e7e1fdb83bb493205d39d77d4, files 708ca94fd9ea7dba6f22e7d1b4bc8337293b770ef64dc73af42a90ca441fd57f, unchanged during the run |
| 2026-12-16 | Done | Reviewer: the offline test now counts the worker's `MetadataRead` events for 1.5 s on the offline image and asserts none; the agent showed it fails without `follow_inspector`'s offline filter. The lines are whole texts with `column_note` for the source rather than `draw_label_value_rows`, accepted as rule 13 asks for whole sentences. No extra code review (one crate, eight files with the documents). `check.ps1` by the reviewer: all OK, 4572 passed, 145 ignored, no clippy warnings; same Tested state as the row above. `CHANGELOG.md`: an Added line for the Location section. No leftovers. T584 set Open |
