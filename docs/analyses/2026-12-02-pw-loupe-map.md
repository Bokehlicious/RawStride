# 2026-12-02 – pw-loupe: a map of the crate (ADR 0034 Z1)

- Module: `pw-loupe`
- Question: which code of `pw-loupe` is logic, which is interface and which is mixed; which
  modules must move together; how `main.rs` could be split; what a split or a move breaks; and
  which modules could move first for ADR 0032 H1 and the catalog of ADR 0030 (T401, ADR 0034 Z1).
  The Windows-specific code is T402.
- Build: commit `f79229d`

## Measured / observed

### 1. Every file of `crates/pw-loupe/src`

**How the figures were made** (a counting script outside the repository, not delivered; it can be
written again from this description):

- **Lines:** *all* is the file's number of lines. *Before tests* is the number of lines before
  the line `#[cfg(test)]` that opens the file's top-level test module (`mod tests` or
  `pub(crate) mod tests`), blank and comment lines included; for a file without one, all lines.
  Every file's test module is its last item. `#[cfg(test)]` items outside the test module stay in
  both counts and are named in the last column.
- **Non-test code:** the file with its comments blanked and the contents of its string and
  character literals blanked (line breaks kept), the test module removed, and the
  `#[cfg(test)]` items outside it removed.
- **Kind:** *logic* has none of the words `egui`, `eframe`, `wgpu` (nor `epaint`, `emath`,
  `ecolor`, `glow`) in its non-test code; the others are *interface* when their main work is
  making egui drawing values (shapes, styles, the window) and *mixed* when they are plain logic
  whose items take or give egui value types (a key, a rectangle, a colour). For a logic file the
  column says which interface or mixed modules it uses, directly or through others (the closure
  of its non-test uses); *egui-free* means none.
- **egui types in `pub` and `pub(crate)` items:** the signatures of `pub`/`pub(crate)` functions,
  constants, statics and type aliases, the bodies of such enums and traits, the `pub` fields of
  such structs, and the headers of every `impl … for …`, searched for egui paths and for names
  the file imports from egui. Every case found is listed.
- **Uses:** every `use` (nested trees expanded) and every path that starts with `crate::`,
  `pw_loupe::` or, outside an inline module, `super::`; in `lib.rs` and `main.rs` also paths that
  start with one of their own modules. The first name after the root is **resolved**, not matched
  as text: a module's name is that module; in the library a name re-exported by `lib.rs`'s
  `pub use` is the module it comes from, and a name defined in `lib.rs` is `lib.rs`; in the program
  a name defined in `main.rs` is `main.rs`, and a name `main.rs` imports is the module it comes
  from. So `crate::Field` in `import_dialog.rs` is `import.rs`, while `crate::meta_filter::Field` is
  `meta_filter.rs`. In `lib.rs`'s own code the re-exported names used bare were matched (a macro
  `matches!` and the variant `PreviewKey::Compare` left out). No path was left unresolved. A use
  only in test code is listed apart ("tests also").
- **Threads, processes, files written:** a search of the non-test code for thread starts,
  `Command::new`, ExifTool and `WritePool` starts and file writes, each hit read by hand.

**Totals**

| What | Files | Lines before tests | All lines |
|---|---:|---:|---:|
| The library (`lib.rs` and the 54 modules it declares) | 55 | 27,464 | 67,659 |
| The program (`main.rs` and the 7 modules it declares) | 8 | 20,933 | 33,838 |
| **`src` in all** | **63** | **48,397** | **101,497** |
| `build.rs` and `tests/exe_resources.rs` | 2 | – | 362 |
| *interface* files (`main.rs`, `icons.rs`, `style_lab.rs`) | 3 | 17,456 | 22,265 |
| *mixed* files | 11 | 6,174 | 15,210 |
| *logic* files, egui-free with everything they use | 23 | 6,370 | 14,806 |
| *logic* files that use an interface or mixed module, directly or through others | 26 | 18,397 | 49,216 |

The library and the program share the folder `src`; which one a file belongs to is decided only by
the `mod` lines of `lib.rs` and `main.rs`.

**The files**

| File | Crate | Lines before tests / all | Kind | egui types in `pub`/`pub(crate)` items and trait impls | Uses (non-test) | Used by (non-test) | Threads, processes, files written |
|---|---|---:|---|---|---|---|---|
| `browse.rs` | library | 775 / 2701 | logic; uses directly grid; through others keymap, ratings, shell, shell_text, style_lab | – | filter, grid, meta_filter, selection, sort, tabs; tests also: loupe_text | main; tests also: lib | – |
| `camera_data.rs` | program | 316 / 800 | logic; uses through others focus_point, grid, keymap, orientations, ratings, shell, shell_text, style_lab | – | camera_data_text, histogram, inspector, metadata | main, metadata | none of its own; reads through the metadata worker |
| `camera_data_text.rs` | program | 47 / 89 | logic, egui-free | – | – | camera_data, main | – |
| `capture_shift.rs` | library | 406 / 825 | logic, egui-free | – | filter_values, sort | capture_time_text, capture_window, main | – |
| `capture_summary.rs` | program | 208 / 629 | logic; uses through others focus_point, grid, keymap, orientations, ratings, shell, shell_text, style_lab | – | capture_time_text, capture_window, metadata | main | – |
| `capture_time_text.rs` | library | 383 / 855 | logic, egui-free | – | capture_shift, info_panel | capture_summary, capture_window, main, metadata | – |
| `capture_window.rs` | library | 238 / 514 | logic, egui-free | – | capture_shift, capture_time_text; tests also: sort | capture_summary, main | cfg(test) outside the test module: field `plans_made` (l. 47–48), its start value (l. 69–70), two counting statements (l. 130–133, 198–201) |
| `clipping.rs` | library | 257 / 651 | logic, egui-free | – | – | focus, main, settings, shell_text; tests also: shell | – |
| `compare.rs` | library | 142 / 466 | mixed | Rect (fn sides) | – | main | – |
| `deletes.rs` | library | 322 / 753 | logic, egui-free | – | deletes_text | main, moves | – |
| `deletes_text.rs` | library | 125 / 239 | logic, egui-free | – | – | deletes, main | – |
| `editor.rs` | library | 3706 / 9897 | logic; uses directly ratings | – | editor_layout, filter, info_panel, rating_text, ratings; tests also: template_form | editor_layout, field_values, import_text, import_worker, main, metadata, settings, template_form | – |
| `editor_layout.rs` | library | 449 / 1124 | logic; uses through others ratings | – | editor, info_panel | editor, main, settings, template_form | – |
| `external.rs` | library | 213 / 443 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | settings | main | starts the chosen program and Explorer (`Command::new`, processes) |
| `external_text.rs` | library | 113 / 198 | logic, egui-free | – | – | main, shell_text | – |
| `field_values.rs` | library | 327 / 623 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | editor, settings | keymap, main | writes the field values file (temporary file, then rename) |
| `filter.rs` | library | 223 / 845 | logic, egui-free | – | –; tests also: rating_text | browse, editor, main, rating_text, tabs; tests also: lib | – |
| `filter_text.rs` | library | 169 / 301 | logic, egui-free | – | filter_window, info_panel, meta_filter | filter_values, main | – |
| `filter_values.rs` | library | 496 / 1061 | logic, egui-free | – | filter_text, meta_filter, sort | capture_shift, filter_window, main, sort, tabs | – |
| `filter_window.rs` | library | 337 / 589 | logic, egui-free | – | filter_values, meta_filter | filter_text, main | – |
| `focus.rs` | library | 124 / 345 | logic, egui-free | – | clipping | main | – |
| `focus_point.rs` | program | 217 / 599 | mixed | Pos2, Rect (enum FocusShape) | inspector | main, metadata | none of its own; reads through the metadata worker |
| `grid.rs` | library | 235 / 439 | mixed | Key (fn grid_key_action; fn loupe_key_action) | – | browse, keymap, main; tests also: lib, ratings, thumb_buttons | – |
| `histogram.rs` | library | 798 / 2086 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | preview_text | camera_data, main, settings, thumbs; tests also: shell | 1 thread (`HistogramReader`) |
| `icons.rs` | library | 110 / 216 | interface | Color32 (fn icon_colour); Color32, Rect, Shape (fn icon_shapes) | library, shell | main | – |
| `import.rs` | library | 201 / 529 | logic; uses through others ratings | – | import_text | import_dialog, import_text, import_worker, main; tests also: shell | – |
| `import_dialog.rs` | library | 406 / 1376 | logic; uses through others ratings | – | import, import_text, import_worker | main | – |
| `import_tabs.rs` | library | 224 / 480 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | tabs | main | – |
| `import_text.rs` | library | 462 / 1087 | logic; uses through others ratings | – | editor, import, import_worker | import, import_dialog, import_worker, main, tasks_text; tests also: shell | – |
| `import_worker.rs` | library | 1194 / 3552 | logic; uses through others ratings | – | editor, import, import_text | import_dialog, import_text, main, tasks | 1 thread (the import); ExifTool: 1 process on that thread or a `WritePool` of several (T268); copies through `pw-ingest` (files, register, eject) and writes the template into the copies |
| `info_panel.rs` | library | 515 / 1642 | logic, egui-free | – | – | capture_time_text, editor, editor_layout, filter_text, main, template_form | – |
| `inspector.rs` | program | 519 / 1591 | logic, egui-free | – | inspector_text | camera_data, focus_point, main, metadata | 1 thread (`ExifReader`, `pw_raw::inspect`) |
| `inspector_text.rs` | program | 141 / 240 | logic, egui-free | – | – | inspector, main | – |
| `keymap.rs` | library | 1150 / 2170 | mixed | Key (fn is_modifier_key); `KeyChord` of `shell.rs` in many | field_values, grid, ratings, settings, shell; tests also: lib, orientations | main, shell, shell_text; tests also: library_text, loupe_text, preview_text | writes the keys file (temporary file, then rename) |
| `lib.rs` | library | 699 / 2232 | mixed | Key (fn key_action; fn tab_action; fn shell_key_action; fn move_key_action; fn delete_key_action; fn reload_key_action; fn open_in_key_action; fn preview_key_action; fn opens_import; fn editor_key_action; fn editor_rating_key; fn dialog_key_action) | ratings, shell; tests also: browse, filter, grid, orientations, shell_text, tabs | main, watcher; tests also: keymap, ratings | – |
| `library.rs` | library | 698 / 1188 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | library_text, settings | icons, main | none; reads the drives (`read_drives`) and folders |
| `library_text.rs` | library | 103 / 185 | logic; uses directly shell, shell_text; through others grid, keymap, ratings, style_lab | – | shell, shell_text; tests also: keymap | library, main | – |
| `loupe_text.rs` | library | 305 / 849 | logic; uses directly shell, shell_text; through others grid, keymap, ratings, style_lab | – | shell, shell_text; tests also: keymap | main; tests also: browse | – |
| `main.rs` | program | 17176 / 21782 | interface | `impl eframe::App for Loupe` | browse, camera_data, camera_data_text, capture_shift, capture_summary, capture_time_text, capture_window, clipping, compare, deletes, deletes_text, editor, editor_layout, external, external_text, field_values, filter, filter_text, filter_values, filter_window, focus, focus_point, grid, histogram, icons, import, import_dialog, import_tabs, import_text, import_worker, info_panel, inspector, inspector_text, keymap, lib, library, library_text, loupe_text, meta_filter, metadata, monitor_profile, moves, moves_text, orientations, preview, preview_text, rating_text, ratings, settings, shell, shell_text, sort, style_lab, tabs, tasks, tasks_text, template_form, template_io, thumb_buttons, thumbs, watcher | – | 2 short threads for warning boxes; starts 2 view cores, the metadata worker (4 ExifTool write processes), the import worker, the thumbnail worker, `TemplateIo`, the folder watcher and the readers of `inspector.rs`, `histogram.rs`, `sort.rs` and `orientations.rs`; opens and recovers the write journal; writes the settings, keys and field values files (through `settings.rs`, `keymap.rs`, `field_values.rs`) and makes the templates folder (cfg(test) outside the test module: `fn window_editor_properties` (l. 12210–12213)) |
| `meta_filter.rs` | library | 570 / 1072 | logic, egui-free | – | – | browse, filter_text, filter_values, filter_window, main, tabs | – |
| `metadata.rs` | program | 2309 / 8108 | logic; uses directly focus_point, orientations, ratings, shell_text; through others grid, keymap, shell, style_lab | – | camera_data, capture_time_text, editor, focus_point, inspector, orientations, rating_text, ratings, shell_text, sort | camera_data, capture_summary, main | none of its own; asks the metadata worker (`pw-metadata`: its thread and ExifTool processes) for every write: ratings, labels, edits, templates, capture times, turns, moves, deletes (its test module is `pub(crate) mod tests` (helpers used by `capture_summary.rs`)) |
| `monitor_profile.rs` | library | 155 / 258 | logic, egui-free | – | – | main, shell_text | none; reads the monitor profile |
| `moves.rs` | library | 308 / 707 | logic, egui-free | – | deletes | main | – |
| `moves_text.rs` | library | 44 / 80 | logic, egui-free | – | – | main | – |
| `orientations.rs` | library | 497 / 1258 | mixed | Key (fn rotation_key_action) | rating_text, ratings | main, metadata; tests also: keymap, lib | 1 thread (`EmbeddedOrientationReader`) |
| `preview.rs` | library | 215 / 452 | logic; uses directly shell; through others grid, keymap, ratings, shell_text, style_lab | – | settings, shell | main | – |
| `preview_text.rs` | library | 792 / 2043 | logic; uses directly shell, shell_text; through others grid, keymap, ratings, style_lab | – | shell, shell_text; tests also: keymap | histogram, main; tests also: shell | – |
| `rating_text.rs` | library | 146 / 274 | logic, egui-free | – | filter | editor, main, metadata, orientations, ratings, shell_text; tests also: filter | – |
| `ratings.rs` | library | 460 / 1528 | mixed | Key (fn rating_key_action) | rating_text; tests also: grid, lib | editor, keymap, lib, main, metadata, orientations | – |
| `selection.rs` | library | 118 / 320 | logic; uses through others grid, keymap, ratings, shell, shell_text, style_lab | – | tabs | browse, tabs | – |
| `settings.rs` | library | 1346 / 3944 | logic; uses directly shell; through others grid, keymap, ratings, shell_text, style_lab | – | clipping, editor, editor_layout, histogram, shell, sort | external, field_values, keymap, library, main, preview, shell | writes the settings file (temporary file, then rename) |
| `shell.rs` | library | 1485 / 3309 | mixed | Event (fn take_key_press); Vec2, vec2 (const SETTINGS_WINDOW_MIN; const SETTINGS_WINDOW_DEFAULT; const TEMPLATE_WINDOW_MIN; const TEMPLATE_WINDOW_DEFAULT; const METADATA_WINDOW_DEFAULT); Vec2 (fn settings_window_size; fn template_window_size; fn metadata_window_size); Color32 (struct Palette; const BACKGROUND; const CELL; const CELL_HOVERED; const TEXT; const WEAK_TEXT; const MARKED; const MARKED_FILL; struct ImageAreaColours; const THUMB_BUTTON_DISC; const THUMB_BUTTON_DISC_HOVERED; const THUMB_BUTTON_SYMBOL; fn contrast_ratio; fn text_pairs; fn non_text_pairs); Frame (fn settings_card); Style (fn apply_text_sizes); FontDefinitions (fn font_definitions); FontId (fn band_title_font); Visuals (fn visuals); Key (struct KeyChord; const HIDE_KEY; const OPEN_IN_KEY; const MENUS; const IMAGE_CONTEXT_MENU) | keymap, settings, sort, style_lab; tests also: clipping, histogram, import, import_text, preview_text, shell_text, tasks_text | icons, keymap, lib, library_text, loupe_text, main, preview, preview_text, settings, shell_text, style_lab, thumb_buttons | – |
| `shell_text.rs` | library | 787 / 1927 | mixed | none public; `egui::Key` inside (`key_text`) | clipping, external_text, keymap, monitor_profile, rating_text, shell, sort | library_text, loupe_text, main, metadata, preview_text, tabs, tasks_text; tests also: lib, shell | – |
| `sort.rs` | library | 420 / 1087 | logic, egui-free | – | filter_values | browse, capture_shift, filter_values, main, metadata, settings, shell, shell_text, tabs; tests also: capture_window | 1 thread (`CaptureReader`, `pw_raw::inspect`) |
| `style_lab.rs` | library | 170 / 267 | interface | Vec2 (struct LabValues); Style (fn apply_shapes) | shell | main, shell | – |
| `tabs.rs` | library | 627 / 1825 | logic; uses directly shell_text; through others grid, keymap, ratings, shell, style_lab | – | filter, filter_values, meta_filter, selection, shell_text, sort | browse, import_tabs, main, selection, watcher; tests also: lib | – |
| `tasks.rs` | library | 321 / 657 | logic; uses through others ratings | – | import_worker | main, tasks_text | – |
| `tasks_text.rs` | library | 93 / 185 | logic; uses directly shell_text; through others grid, keymap, ratings, shell, style_lab | – | import_text, shell_text, tasks | main; tests also: shell | – |
| `template_form.rs` | library | 972 / 2043 | logic; uses through others ratings | – | editor, editor_layout, info_panel | main; tests also: editor | – |
| `template_io.rs` | library | 312 / 590 | logic, egui-free | – | – | main | 1 thread with 1 ExifTool process of its own (`-config`); writes template files and the ExifTool config file (cfg(test) outside the test module: `fn take_thread` (l. 152–155)) |
| `thumb_buttons.rs` | library | 97 / 267 | mixed | Rect (fn button_rect); Pos2, Rect (fn button_at) | shell; tests also: grid | main | – |
| `thumbs.rs` | library | 405 / 1015 | mixed | ColorImage (fn color_image) | histogram | main | – |
| `watcher.rs` | library | 1219 / 2090 | logic; uses directly lib; through others grid, keymap, ratings, shell, shell_text, style_lab | – | lib, tabs | main | 1 watch thread, short-lived threads that open a folder; Windows directory handles (no writes) |

### 2. The groups

**Cycles** (modules that use each other, directly or in a ring, non-test code; strongly connected
components of the use graph):

| # | Modules | What closes the ring |
|---|---|---|
| G1 | `shell`, `keymap`, `settings`, `shell_text`, `preview_text`, `histogram`, `field_values`, `style_lab` | `shell` uses `keymap` (`KeyAction`, `KeyMap`), `settings` (`ShellSettings`, `WindowRect`) and `style_lab` (`palette_from`, `current`); `keymap` uses `shell` (`Command`, `KeyChord`), `settings` (`settings_path`) and `field_values` (`write_synced`); `settings` uses `shell` (`ColumnState`, `Theme`, the default widths) and `histogram` (`HistogramScale`); `histogram` uses `preview_text`, which uses `shell` and `shell_text`; `shell_text` uses `shell` and `keymap`; `style_lab` uses `shell` (`Palette`, `Theme`) |
| G2 | `filter_values`, `filter_text`, `filter_window`, `sort` | `filter_values` uses `filter_text` (`camera_with_serial_text`) and `sort` (`CaptureTime`); `filter_text` uses `filter_window` (`Missing`); `filter_window` uses `filter_values` (`civil_date`, `day_number`, `SECONDS_PER_DAY`); `sort` uses `filter_values` (`ExifSummary`, `exif_summary`) in its reader |
| G3 | `import`, `import_text`, `import_worker` | `import` uses `import_text` (its error texts); `import_text` uses `import` and `import_worker` (`ImportDone`, `Preview`, …); `import_worker` uses both |
| G4 | `editor`, `editor_layout` | `editor` uses `EditorItem`, `EditorLayout`; `editor_layout` uses `EditorField`, `EditorForm`, `EditorSection`, `list_section` |
| G5 | `tabs`, `selection` | `tabs` holds a `Selection`; `selection` uses `Tab` |
| G6 | `metadata`, `camera_data` (program) | `metadata` holds a `CameraDataCache`; `camera_data` uses `metadata::submit_error` |

**What must move with a module** (the closure of its non-test uses, the module itself counted in
the lines):

| Module | Must take along | egui inside | Lines before tests / all |
|---|---|---|---:|
| `meta_filter` | nothing | no | 570 / 1,072 |
| `filter` | nothing | no | 223 / 845 |
| `template_io` | nothing | no | 312 / 590 |
| `info_panel` | nothing | no | 515 / 1,642 |
| `meta_filter` + `filter_values` | `filter_text`, `filter_window`, `info_panel`, `sort` (G2) | no | 2,507 / 5,752 |
| `sort` | the same as the row above | no | 2,507 / 5,752 |
| `ratings` | `rating_text`, `filter` | yes: `ratings` itself (`rating_key_action`) | 829 / 2,647 |
| `editor` | `editor_layout`, `filter`, `info_panel`, `rating_text`, `ratings` | yes: `ratings` | 5,499 / 15,310 |
| `import_worker` | `editor`, `editor_layout`, `filter`, `import`, `import_text`, `info_panel`, `rating_text`, `ratings` | yes: `ratings` | 7,356 / 20,478 |
| `tabs` | G1 and G2 whole, `selection`, `filter`, `meta_filter`, `clipping`, `editor`, `editor_layout`, `external_text`, `grid`, `info_panel`, `monitor_profile`, `rating_text`, `ratings` | yes | 15,851 / 39,480 |
| `settings` | almost the same as `tabs` | yes | 15,106 / 37,335 |
| `metadata` (program) | the rest of the program but `capture_summary`, and most of the library | yes | 19,941 / 51,700 |

Two links put most of the logic behind egui types:

- **`ratings::rating_key_action(key: egui::Key, …)`** is the only egui item of `ratings.rs`. Through
  it, eight logic files (`editor`, `editor_layout`, `import`, `import_dialog`, `import_text`,
  `import_worker`, `tasks`, `template_form`; 7,711 lines before tests) reach egui; none of them
  calls it. `grid.rs` (`grid_key_action`, `loupe_key_action`) and `orientations.rs`
  (`rotation_key_action`) are mixed for the same reason, while `lib.rs` holds the other twelve
  key-to-action functions.
- **`shell.rs`'s `KeyChord` (an `egui::Key`) and `Palette` (`Color32`)** sit in G1, and
  `shell_text.rs` (every text of the main window) uses them. Every logic file that uses
  `shell_text` or `settings` (`tabs`, `metadata`, `tasks_text`, `preview_text`, `library_text`,
  `loupe_text`, `library`, `external`, `preview`, `selection`, `browse`, `import_tabs`, `watcher`,
  `histogram`, `field_values`, `camera_data`, `capture_summary`) therefore reaches egui through
  others. `tabs.rs` uses only `ShellText` and `shell_text` from it (the tab texts).

### 3. `main.rs` by part

`main.rs` has 17,176 lines before its test module: 263 lines of imports, modules and constants,
`struct Loupe` (l. 1963–2280, **132 fields**), one `impl Loupe` of 9,442 lines (l. 2282–11723, 217
methods), about 4,700 lines of free functions and small types (l. 11727–16439, mostly drawing),
`impl eframe::App for Loupe` (l. 16440–16624) and the start (`run`, l. 16880–17152, which builds all
132 fields). The areas below cover every line once. A field counts as used by an area when a
method of the area reads or writes `self.<field>`; free functions get their data as arguments and
use no field. The tests column counts the 148 tests of `main.rs` by the area of the items each one
names (a test may name items of two areas; 15 tests name no item of `main.rs`).

| Area | Lines of `main.rs` | Main structs and functions | Lines | `egui`/`eframe` words | `Loupe` fields: own / shared | Tests |
|---|---|---|---:|---:|---|---:|
| Metadata window | 264–356, 768–1180, 5564–6424, 12210–12216, 12774–13546, 13746–13775 | `MetadataWindow`, `EditorStatus`, `WindowLeave`, `LeaveDecision`, `ApplyPlan`; `draw_metadata_window` (571 lines), `write_window`, `leave_metadata_window`; `draw_window_form`, `draw_window_section`, `draw_window_field`, `draw_values_field`, `draw_structure_list_body`, `leave_decision`, `metadata_window_position` | 2,177 | 126 | 3 (`copied_fields`, `field_values_path`, `metadata_window_shown`) / 11 (`metadata_window`, `metadata`, `metadata_worker`, `tabs`, `core`, `settings`, `settings_window`, `message`, `scroll_request`, `image_area`, `field_values`) | 27 |
| Preview (loupe, compare, adjustments, filmstrip) | 381–413, 1588–1878, 1890–1914, 3569–3616, 7428–8326, 11727–12142 | `PreviewExposure`, `CompareOpen`, `ImageAreaShown`; `draw_preview_column`, `draw_filmstrip`, `open_compare`, `swap_images`, the `wish_*` and `toggle_*` methods; `draw_image_area`, `paint_adjustment_marks` | 1,712 | 95 | 3 (`filmstrip_followed`, `filmstrip_offset`, `preview_camera_view`) / 31 (among them `core`, `second_core`, `compare`, `exposure`, `sharpening`, `fine_details`, the `last_*` fields, the thumbnail fields) | 17 |
| Template window and template answers | 1181–1587, 6425–6886, 9948–10062, 13547–13745, 16639–16719 | `TemplateWindow`, `ImportTemplateWait`, `ApplyTemplateWait`, `ImportTemplateEdit`; `draw_template_window`, `poll_template_io`, `apply_template_answer`; `draw_template_section`, `draw_template_item`; the template file dialogs | 1,264 | 37 | 2 (`template_batch_name`, `template_opening`) / 13 (`template_window`, `template_io`, `apply_template_wait`, the four `import_*` template fields, `metadata_window`, …) | 14 |
| Commands, menus, keys, command and status bar, window state | 369–380, 423–430, 576–594, 1879–1889, 6992–7355, 9701–9947, 10207–10508, 10573–10730, 15199–15218, 16411–16432 | `StatusBar`; `command_enabled`, `command_checked`, `run_command`, `shell_action`, `key_map_action`, `draw_menu_bar`, `draw_command_bar`, `draw_status_bar`, `remember_window`, `toggle_column` | 1,163 | 43 | 0 / 34 | 2 |
| File operations (ratings and turns sent, moves, deletes, Open in, Show in Explorer) | 1915–1962, 4992–5052, 8356–8634, 8784–9554 | `Moves`, `MoveRun`; `rate`, `rotate`, `send_moves`, `follow_moves`, `undo_done`, `follow_deletes`, `draw_delete_window`, `open_in`, `follow_open`, `draw_open_window`, `deletes_done` | 1,159 | 14 | 7 (`delete_rejected`, `delete_partners`, `delete_ids`, `delete_focus_cancel`, `open_focus_cancel`, `orientation_reader`, `orientation_reads`) / 19 | 0 |
| Settings window and About | 414–422, 2316–2893, 12217–12773 | `KeyDone`, `KeyColumns`, `LayoutClick`; `draw_settings_window` (351 lines), `save_settings_window`, `take_key_for_change`; `draw_general_settings`, `draw_marks_section`, `draw_layout_rows`, `draw_key_rows` | 1,144 | 114 | 9 (`settings_keys`, `settings_page`, `settings_opening`, `key_wait`, `key_refusal`, `key_scroll_x`, `keys_path`, `suffixes_text`, `pending_options`) / 12 (`settings`, `settings_path`, `settings_window`, `key_map`, `library`, `metadata_worker`, `core`, `second_core`, `histograms`, `exposure`, `about_window`, `metadata_window`) | 1 |
| The frame | 10801–11726, 16440–16624 | `draw` (740 lines), `draw_columns`, `impl eframe::App` (`ui`, `on_exit`) | 1,111 | 41 | 9 (`textures`, `second_textures`, `clip_overlay`, `focus_overlay`, `indicator_after`, `inspector_camera_view`, `last_preview_path`, `library_took_f5`, `wheel_notches`) / 56 | 0 |
| Contact sheet | 5053–5563, 14597–14709, 14808–15176 | `GridView`, `GridNote`, `AnchorStep`, `CellRects`; `draw_grid` (427 lines), `poll_thumbnails`; `grid_note`, `anchor_step`, `paint_cell`, `paint_rating_glyphs`, `paint_rating_badge` | 993 | 109 | 1 (`thumb_button_clicked_at`) / 15 | 4 |
| Search and filter | 431–481, 536–575, 3022–3190, 3322–3468, 6887–6991, 10509–10572, 13985–14198, 14206–14234, 14710–14796 | `SearchTab`, `FilterWindowState`, `FilterMenuChoice`, `ReadScope`; `follow_filter_values`, `draw_filter_window`, `draw_search_box`, `filter_combo`, `label_combo`, `draw_filter_row` | 906 | 47 | 3 (`search_tab`, `search_focus_wanted`, `filter_read_paths`) / 13 | 17 |
| Import | 3617–3780, 4063–4738, 10773–10800, 14797–14807 | `start_import`, `run_import`, `poll_import_worker`, `fill_import_tabs`, `draw_import_dialog` (411 lines), `task_action` | 879 | 17 | 4 (`import_worker`, `last_form`, `detected_cards`, `card_refresh`) / 17 | 0 |
| Folder listing and watching | 3781–4062, 4739–4776, 4786–4951, 8635–8783, 14235–14442 | `PlacedTabs`; `open`, `load_tab`, `reload_active_tab`, `relist_folder_tabs`, `follow_disk_changes`, `poll_folder_watcher`; `relist_tab`, `list_into_tab`, `disk_listing_held` | 843 | 4 | 1 (`watched_folders`) / 25 | 17 |
| Library and Tasks (left column) | 4777–4785, 10731–10772, 15219–16008 | `LibraryAction`, `BandSection`, `TaskAction`; `library_action`, `save_library`; `draw_library`, `draw_library_band`, `draw_tree`, `draw_folder_list`, `draw_tasks` | 841 | 83 | 0 / 3 (`library`, `settings`, `settings_path`) | 9 |
| Start | 2282–2315, 16625–16638, 16720–17176 | `check_exiftool`, `run`, `open_journal`, `start_settings`, `start_key_map`, `image_check`, `release_before_write`, `main` | 505 | 9 | 1 (`exiftool_checked`) / 1 | 7 |
| Inspector | 357–368, 7356–7427, 16009–16410 | `follow_inspector`, `histogram_for`; `draw_inspector`, `draw_camera_data`, `draw_histogram`, `draw_exif_rows`, `draw_inspector_metadata` | 486 | 76 | 1 (`exif_reader`) / 10 | 0 |
| Capture time window and summary | 482–535, 9581–9700, 10063–10206, 13776–13921 | `CaptureDialog`; `draw_capture_window`, `draw_capture_summary`, `finish_capture_batch`; `draw_capture_inputs`, `draw_capture_plan` | 464 | 20 | 2 (`capture_left_out`, `capture_summary_focus`) / 19 | 3 |
| Sort | 3191–3321, 3469–3504, 14443–14596 | `EmbeddedCaptureReads`, `SortChange`; `set_sort`, `follow_sort`, `request_capture_times`; `capture_requests`, `finish_capture_sort` | 321 | 2 | 2 (`capture_reader`, `capture_sort_due`) / 10 | 11 |
| `struct Loupe` | 1963–2281 | the 132 fields | 319 | 10 | – | – |
| Browsing (moves, clicks, marks, view mode) | 2894–3021, 3505–3568, 4952–4991, 8327–8355, 9555–9580, 14199–14205 | `grid_move`, `click`, `loupe_move`, `active_changed`, `switch_mode`, `key_targets`, `select_all` | 294 | 2 | 0 / 17 | 1 |
| Imports, modules, constants | 1–263 | the `use` lines, the seven program modules, 25 constants | 263 | 7 | – | – |
| Style Lab and theme | 595–767 | `egui_theme`, `draw_style_lab`, `restyle_for_lab` | 173 | 22 | – | 0 |
| Small helpers | 12143–12209, 13922–13984, 15177–15198, 16433–16439 | `index_span`, `image_folders`, `resolve_paths`, `shown_rating`, `read_orientation`, `pick_folder`, `submit_error_text` | 159 | 0 | – | 3 |

**How the fields are shared:** 48 fields are used by one area, 38 by two, 17 by three and 28 by
four or more; the most shared are `settings` and `metadata` (14 areas each), `tabs` (13),
`metadata_worker` (11), `message` (10) and `library` (8). `monitor_profile` is set in `run` and
read by no method.

**What each area could become** (Rust's privacy taken into account: a child module sees every
private item of its parents, so a `mod x;` file of the program sees `struct Loupe`'s private
fields and `main.rs`'s private functions; `main.rs` and sibling modules do **not** see the child's
private items, so what they call must become `pub(super)` or `pub(crate)`, including the fields of
a moved struct that the frame reads):

| Could become | Areas |
|---|---|
| A module of the program with a struct of its own | **Settings window**: the 9 own fields as one struct; `draw_settings_window` uses only them and `settings` (it calls `draw_settings_card`, `close_key_page`, `save_key_page` and `save_settings_window`; the last touches the view cores, `histograms`, `exposure` and `library`, so it stays an `impl Loupe` method). **Metadata window**, **template window** and **capture-time window**: their state is already a struct (`MetadataWindow`, `TemplateWindow`, `CaptureDialog`), their own fields can join it. **The delete and Open in dialogs**: the 5 own fields with `delete`, `delete_button`, `open`, `open_button` (the shell checks `delete` and `open` only to know whether a dialog is open) |
| A module of the program with free functions only | **Library and Tasks** (2 methods only), the drawing of the **inspector**, the **contact sheet**'s painting, the **image area**, the **Style Lab**, the settings sections, the metadata window's form, the filter rows |
| Only as `impl Loupe` in another file | **Preview** (51 methods, 31 shared fields), search and filter, sort, folder listing, import, file operations, `draw_grid`, browsing |
| Not at all | `struct Loupe`, the frame (65 fields), the commands, menus and keys (34 fields of every area), the imports; `run` could move but builds all 132 fields |

**How the tests of `main.rs` would follow:** they never build a `Loupe`; they call free functions
and small types (`leave_decision`, `grid_note`, `list_into_tab`, `release_before_write`, …), some in
nested modules by topic (`search`, `preview_exposure`, `template_window`,
`window_template_status`, `import_template`, `import_template_edit`,
`batch_failures_in_error_colour`, `capture_window`, `apply_template`,
`write_waits_for_the_histogram_read`, `reload_folder`). A test moves into the test module of the
file its function moves to; `use super::*` there gives the child's items, and `main.rs`'s items
need `use crate::…`. Five areas have no test in `main.rs` (import, file operations, the frame,
the inspector, the Style Lab) and browsing has one: their wiring is checked only by the compiler and the
hand check. The literal check and its test stay in `main.rs` (point 4).

### 4. What a split or a move breaks, also silently

| What | Where | Breaks how |
|---|---|---|
| The check for string literals passed to a text call | `main.rs` tests: `literal_text_calls(include_str!("main.rs"))` (l. 19929–20005) | **Silently.** Code moved out of `main.rs` is no longer read; no test fails. The cut at `"\n#[cfg(test)]\nmod tests"` also does not match `pub(crate) mod tests` (the form of `metadata.rs`), so such a file would be read with its tests (loud, false findings). Findings say `main.rs:` |
| The check for Swedish letters | `info_panel.rs` tests (l. 1395–1640) | Scans every `crates/*/src` folder recursively, so a file moved to another crate under `crates/` is still scanned; a file moved outside `crates/` is not (**silent**). Skips by name `tests.rs` and every file a top-level `#[cfg(test)] mod x;` or `#[path]` declares **in the same crate**: a non-test file given such a name is skipped (**silent**). `SV_LABELS_FILE` is the fixed path `pw-loupe/src/info_panel.rs`: moving `info_panel.rs` or its table `SV_LABELS` makes the check fail on the table (loud). Only column-0 `#[cfg(test)]` items are left out; indented ones (`template_io.rs`, `capture_window.rs`) are checked as non-test code (stricter, not silent) |
| A module path kept as a string | `import_worker.rs` tests: `FAKE_ENTRY = "import_worker::tests::fake_exiftool_entry"` | libtest's test name is the module path in its crate. In another crate at the root the name stays right; as a nested module (`import::worker`) it does not match, the fake ExifTool runs no test and ends, and ExifTool cannot start. The tests that use it assert the "too old" line, so they fail (loud), but the failure names ExifTool, not the path (read from the tests, not tried) |
| Paths to other crates' and the crate's own files | `import_worker.rs` tests: `#[path = "../../../../pw-thumbcache/src/jpeg_fixture.rs"]` (Windows only); `main.rs` tests: `include!(concat!(env!("CARGO_MANIFEST_DIR"), "/../pw-thumbcache/src/jpeg_fixture.rs"))`; `main.rs`: `include_bytes!("../assets/rawstride-128.png")`; `shell.rs`: `include_bytes!("../assets/fonts/Inter-*.ttf")`; `main.rs` test: `include_str!("main.rs")` | `#[path]` is relative to `src/import_worker/tests/`: the same depth in another crate works, a subfolder does not compile (loud). The `include!` works from any crate under `crates/`. The asset paths are relative to the file: a move without the assets does not compile (loud) |
| `build.rs` | `RAWSTRIDE_COMMIT`, the icon and version resource, the Common Controls manifest (`rustc-link-arg-bins`) | `shell.rs`'s `COMMIT = env!("RAWSTRIDE_COMMIT")` does not compile in another crate (loud). `VERSION`, `AUTHORS` and `REPOSITORY` use `env!("CARGO_PKG_…")` of the crate they are compiled in: in a crate with other package fields they change **silently** (all are `workspace = true` today), and the test at `shell.rs` l. 2165 compares with the same crate's value, so it still passes. The manifest and resource follow the binary |
| `tests/exe_resources.rs` | `env!("CARGO_BIN_EXE_rawstride")` | Needs the binary in the same package (loud if it moves) |
| Test helpers shared between modules | `metadata.rs`: `pub(crate) mod tests` with `FakeSubmit`, `capture_change`, `capture_written_report`, `queue_capture_answer`, used by `capture_summary.rs`'s tests | Both must stay in one crate, or the helpers move to a test-support module first |
| Tests that use private items and other modules | every unit test uses `super::*`, private items included; tests also use modules their code does not (the "tests also" lists of point 1: `shell`'s tests use `clipping`, `histogram`, `import`, `import_text`, `preview_text`, `shell_text`, `tasks_text`; `lib.rs`'s use `browse`, `grid`, `orientations`, `tabs`; `keymap`'s use `lib`, `orientations`) | A module moved to another crate keeps such a test only if what it uses moves too or is reachable from there; a test may not be weakened or dropped (AGENTS §5), so it must be moved to where both are seen (loud at compile time) |
| `docs/test-inventory.md` | one row for `pw-loupe` (library and program together, 1,838 tests), whose text names files (`main.rs`, `metadata.rs`, …) | A move inside the crate keeps the count but makes the file names in the text wrong, and nothing checks it (**silent**). A move to another crate needs the counts split between two rows. A text count of `#[test]` in `pw-loupe` gives 1,840; the difference of 2 was not looked into |
| Which crate a file is in | `lib.rs` and `main.rs` declare their files in the same `src` | A new file declared in the wrong one, or in both (compiled twice, two types), is a compile error in most cases (loud) |
| The re-exports of `lib.rs` | `main.rs` takes the library's items as `pw_loupe::X` | A module moved to another crate can be re-exported by `lib.rs` (`pub use other::X`), so `main.rs` need not change; the `#[cfg(debug_assertions)]` re-export of `style_lab::{set, values_text}` must keep its `cfg` |

## Interpretation

Proposals, not decisions. A new crate is a change of the workspace's `Cargo.toml` and of `[dependencies]`
in the crates that use it, so it needs the owner's approval (AGENTS §3); no external dependency
is proposed. Build times and gains are estimates, none was measured.

**(a) ADR 0032 H1: the code that starts ExifTool.** Only two files of `pw-loupe` start ExifTool:
`template_io.rs` and `import_worker.rs`. The metadata worker, which `main.rs` starts, is already in
`pw-metadata`.

- **`template_io.rs` could move to `pw-metadata` as it is.** *Inference* (point 2: it uses no
  other `pw-loupe` module, only `pw_metadata`). Cost: one task, 590 lines with their tests; `lib.rs`
  can re-export it, so `main.rs` does not change; the test inventory's rows. Gives: the template
  files' ExifTool process starts in the crate that will own `MetadataBackend`, so H1 needs no public
  ExifTool type for templates. **Could** be done before or after H1, it is not needed for H1: the
  trait can be used where the file is. ADR 0032 §4 leaves the place of the template files to H0;
  this is one input for that.
- **`import_worker.rs` stays in `pw-loupe` for H1.** *Inference:* its ExifTool code is in three
  places of `ShotWriter` (`ExifTool::start`/`start_with` l. 1131–1150, `WritePool::start`/
  `start_with` l. 1053–1057, the job on `&mut ExifTool` l. 1078), which H1 can change where they
  are. Moving the file first means moving 7,356 lines before tests with it (point 2: through
  `WriteReason` and `write_reason_text` it needs `editor.rs`, and through `editor.rs` the egui item
  of `ratings.rs`), and the same file would be changed twice. If a move is wanted later, two small
  steps inside `pw-loupe` come first: (1) `rating_key_action` from `ratings.rs` to `lib.rs` next to
  the other key-to-action functions (with `grid.rs`'s two and `orientations.rs`'s one), which makes
  `ratings` and the eight files behind it egui-free (8,171 lines before tests); (2) `WriteReason`,
  `write_reason_text`, `notice_text` and `variable_error_text` from `editor.rs` to a text module of
  their own, which shrinks the import's closure to `import`, `import_text`, `import_worker`,
  `info_panel` and that module (about 2,450 lines before tests, an estimate). The target could be
  `pw-ingest`, which then needs `pw-metadata` (its `Cargo.toml` already says so), or a crate of its
  own. **Not** before H1; could be after.
- *Inference:* `metadata.rs` already has a seam at the level ADR 0032 Q-E2 proposes: the trait
  `MetadataSubmit` (l. 29–91) over `MetadataWorker`'s requests, with a fake in its tests
  (l. 2761). H1's `MetadataBackend` sits below it and can be checked against it.

**(b) The catalog (ADR 0030 K1, K5): the filter's model and value conversion.**

- `meta_filter.rs` (570 lines before tests) uses nothing else and moves alone; so does `filter.rs`
  (the star and label filter, 223 lines; only `pw_metadata`'s `Rating`), which the backlog item
  "The catalog search against the folder tab's search" also wants evaluated in SQL. *Inference.*
- `filter_values.rs` is in G2. To move it without the filter window's texts and drafts: (1) move
  `CaptureTime` (`sort.rs` l. 50–77) to `filter_values` or to a small module of its own; `sort.rs`
  then uses the new place; (2) `camera_with_serial_text` (`"{camera} ({serial})"`) is a value that
  is stored and matched, not a sentence; it moves with the value conversion (the owner decides
  whether README rule 13 allows that); (3) the date functions stay in `filter_values`, and
  `filter_text` and `filter_window` stay in `pw-loupe`. The set `meta_filter`, `filter`,
  `filter_values` and `CaptureTime`, about 1,320 lines before tests (an estimate), then needs only
  `pw-raw` (`exif_summary`) and `pw-metadata` (`FilterValues`) and can go to a crate that both
  `pw-loupe` and `pw-catalog` use (`pw-catalog` has 9 lines today). *Inference.* Cost: two or three
  tasks; gives one filter model for a folder tab and a catalog tab, and one place for the test
  cases that both evaluations must pass. **Must** be done before K5 (ADR 0030 §6: the two tabs share
  one filter model); before K1 only if K1's schema takes its fields from `meta_filter::Field`
  (*hypothesis*).
- *Inference:* K4's shared after-write hook will sit where the writes' answers arrive, which is
  `MetadataCache::apply` in `metadata.rs` (l. 1922), a module of the program, not of the library.

**(c) An order for splitting `main.rs`** (each step a task, no change in behaviour, the same tests,
sizes from point 3). *Inference* for the order; the risks are *hypotheses*.

| Step | What | Size | Files | Risk |
|---|---|---|---|---|
| 0 | The literal check reads every file of the program: a list of `(name, include_str!(…))`, findings with the file's name, the cut also for `pub(crate) mod tests`, and a test that every `mod x;` of `main.rs` is in the list | a test change only | `main.rs` | low; **must** come before step 1, or the moved code is silently unchecked |
| 1 | Library and Tasks drawing | about 840 lines, 2 methods, 9 tests | `main.rs`, one new file | low (free functions) |
| 2 | Inspector drawing and the Style Lab | about 660 lines, 0 tests | `main.rs`, one or two new files | low |
| 3 | Settings window, with its 9 fields as a struct | about 1,140 lines, 1 test | `main.rs`, one new file | medium: every `self.<field>` of those fields changes |
| 4 | Metadata window | about 2,180 lines, 27 tests | `main.rs`, one new file | medium: many fields of `MetadataWindow` become `pub(super)` |
| 5 | Template window and template answers | about 1,260 lines, 14 tests | `main.rs`, one new file | medium: shares the import's fields |
| 6 | Capture-time window and summary | about 460 lines, 3 tests | `main.rs`, one new file | low to medium |
| 7 | Contact sheet (painting, then `draw_grid`) | about 990 lines, 4 tests | `main.rs`, one new file | medium |
| 8 | Search and filter, sort, folder listing (as `impl Loupe`) | about 2,070 lines, 45 tests | `main.rs`, up to three new files | medium |
| 9 | Preview (as `impl Loupe`, the image area as free functions) | about 1,710 lines, 17 tests | `main.rs`, one or two new files | higher: 31 shared fields, the second view core |
| 10 | Import and file operations (as `impl Loupe`) | about 2,040 lines, 0 tests | `main.rs`, two new files | higher: no test in `main.rs`, so only the compiler and the hand check |

What remains in `main.rs` after step 10: about 3,800 lines (imports, `struct Loupe`, the frame,
commands and menus, browsing, the start, the small helpers) and the tests that stay. Cost: about
eleven tasks with one review each. Gives: files that one task can read whole. Build time:
*hypothesis*, no change, since modules of one crate are still compiled together; not measured.
None of the steps is needed before ADR 0032 or ADR 0030; they **could** be done when a step
touches an area.

**(d) What is better left where it is.** *Inference.*

- `struct Loupe`, the frame and the commands and menus: they use 65 and 34 fields of every area.
- G1 (`shell`, `keymap`, `shell_text`, `settings`, `preview_text`, `histogram`, `field_values`,
  `style_lab`) as long as `KeyChord` holds an `egui::Key` and `Palette` holds `Color32`. Moving it is
  a design change (a key and a colour type of RawStride's own), not a move; ADR 0034 Q-Z3 says such
  a module is split, not copied.
- `editor.rs` and `template_form.rs` (11,940 lines): logic, but no step of ADR 0030 or ADR 0032 needs
  them elsewhere.
- The program's own modules (`metadata.rs`, `camera_data.rs`, `capture_summary.rs`,
  `focus_point.rs`, `inspector.rs`, and their texts): they stay in the binary unless K4 or H1 needs
  them in the library; `focus_point.rs` holds egui rectangles in `FocusShape`.

## Follow-up

**Corrections to ADR 0034 §1** (figures of 2026-11-30 and 2026-12-01 against this map):

- "about 93,000 lines in 57 files": `src` holds **63** files with **101,497** lines; with `build.rs`
  and `tests/exe_resources.rs`, 65 files and 101,859 lines. The recount of 2026-12-01 ("about
  102,000") agrees.
- "About 34,000 of the lines are in files that do not mention egui at all": 37 files with
  38,580 lines do not have the word `egui` or `eframe` anywhere, comments included; 49 files with
  64,022 lines (24,767 before their tests) have none in their non-test code. Not mentioning egui is
  not being free of it: of the files the ADR names, `metadata.rs`, `tabs.rs`, `library.rs`,
  `histogram.rs` and `import_worker.rs` use modules with egui types through others (point 2); only
  `sort.rs` and `filter.rs` are free of egui with everything they use. `metadata.rs` is in the
  program, not the library.
- "`main.rs` alone is almost 20,000 lines with about 770 references to egui": **21,782** lines;
  the words `egui` and `eframe` occur 936 times (on 849 lines), 880 times in its non-test code
  without comments. The 770 of the first count could not be reproduced.
- "about 17,200 of them before its test module": right, 17,176.
- "376 tasks are done": not a figure of the map; `docs/tasks/done/` holds 399 files whose names
  start with `T` today (files, not tasks, counted).

**For the reviewer** (not changed by this task):

- `docs/architecture.md`'s row for `pw-loupe` says "UI logic is plain Rust in its library and
  tested; `main.rs` only draws". The map shows 7 program modules with 3,757 lines before tests
  besides `main.rs`, and state logic in `main.rs` itself.
- The difference between the inventory's 1,838 tests and the 1,840 `#[test]` lines in `pw-loupe`.
- The proposals of (a)–(d) and the questions in them (the place of the template files, a shared
  filter crate, README rule 13 for `camera_with_serial_text`, the split order) are the owner's.
