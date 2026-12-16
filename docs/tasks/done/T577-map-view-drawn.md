# T577. ADR 0028 L3: the map in the contact sheet's place — Done

- **Why:** ADR 0028 L3, §2.2, §4.6, L3-Q1–L3-Q4, L3-Q11, L3-Q12, L3-Q14 (owner, 2026-12-14). The user
  switches a tab between the contact sheet and the map, sees where its images were taken, and zooms
  and pans. Choosing images on the map comes in T578 and the filmstrip in T579. Chain: T575 → T576 →
  T577 (this task) → T578 → T579 → T580.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/map_draw.rs` (new), `crates/rawstride/src/shell.rs`,
  `crates/rawstride/src/shell_text.rs`, `crates/rawstride/src/keymap.rs`,
  `crates/rawstride/src/lib.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — state followed over frames in the shell's largest file.
- **Looks like:** the switch: the command bar's own controls (`draw_command_bar`), as two
  `selectable_label`s side by side, drawn as the folder tabs are. The map's buttons: the command
  bar's buttons in the theme's palette. The background in the contact sheet's place. The pins are new
  and described in point 6.
- **What:** (find functions by name; line numbers move)
  1. **The command and the key** (L3-Q1): `Command::ToggleMap` (`Where::Grid`), text `Map`, a check
     item in the View menu right after `ToggleView`, checked while the active tab shows the map.
     `KeyAction::Map` (name `map`, group View, `KeyView::Sheet`, default `T`, placed after `Preview`
     in `ALL`), its text in Settings `Map`. It is enabled when the active tab has a folder or a
     catalog search (the empty start tab has neither). A repeat of a held `T` does nothing, as for
     `ReloadFolder`. `load_key_map` treats an omitted `map` line as it treats an omitted `show_crop`:
     Map gets `T` only when the file's own bindings leave it free, so a user's `T` is not lost.
     `T` is free in both views today; the tests that list every action, key and menu item are
     extended. In the preview the key does nothing.
  2. **The switch** in the command bar, after Open Folder and its separator, only drawn when the
     active tab has a folder or a catalog search: `Contact Sheet | Map` (`map_switch_text`). A click on the other half pushes
     `Command::ToggleMap`. The thumbnail size slider is disabled while the map is shown.
  3. **Turning it on or off** sets `tab.map.shown` of the active tab and asks for a repaint; going
     back to the contact sheet sets `scroll_request` to the current image. Nothing else of the tab
     changes: the marking, the current image and the filter are the same in both (§4.6).
  4. **The frame:** where `draw` calls `draw_grid` for `ViewMode::Grid`, it calls the new
     `draw_map(ui, full, rect, commands)` when `tab.map.shown`. The Ctrl + wheel block that changes
     the thumbnails' size is skipped there. While the map is shown no thumbnail is asked for.
     `grid_note` is not written by `draw_map`. `draw_map` and the shared status method (point 9) borrow
     the tab; they do not clone it, as `draw_grid` does.
  5. **The positions** (§2.7, L3-Q11): in `follow_filter_values` the IPTC scope is
     `ReadScope::Folder` while the active tab is in `ViewMode::Grid` with `map.shown`, whatever the
     filter needs; the Exif scope is unchanged. Everything else of that function holds as it is: ten
     images at a time, held back while a batch runs, offline images left out, read again after
     RawStride's own write (which moves a pin, L3-Q13). With the map not shown nothing is read for
     it. When the scope is `Folder` only because of the map, the read's order is not built while no
     image of the tab needs a read.
  6. **The map** (`map_draw.rs`, functions that take a painter or a `Ui` and plain data):
     - `pub struct MapColours { sea, land, lake, coast, border, label, halo, ring }` and
       `pub const fn map_colours(theme: Theme) -> MapColours` (L3-Q3):
       | | sea, lake | land | coast, shore | border | label | halo | ring |
       |---|---|---|---|---|---|---|---|
       | Dark | `#1b2329` | `#33372f` | `#6b7680` | `#7d7460` | `#d2d2d2` | `#1b1b1b` | `#f0f0f0` |
       | Light | `#cddde5` | `#f1efe8` | `#8a9aa3` | `#a8987a` | `#303030` | `#f8f8f8` | `#202020` |
     - The pins' colours are the same in both themes: fill `#f4f4f4` with text `#202020`; an image of
       the marking fill `#1f5fd0` with text `#ffffff`; the current image fill `#f0c040` with text
       `#101010` . T577 paints all pins plain; T578 chooses
       the colours. Every pin has the theme's `ring`, 2 points wide, around it.
     - The background is `rawstride_map::scene` painted into `rect` with a clip: the sea as a filled
       rectangle, `fills` as `egui::Mesh`es, `lines` 1 point wide, `labels` as 12-point text with the
       `halo` colour drawn one point away in four directions under it. The text sizes for `scene`'s
       `measure` come from egui's fonts at that size.
     - The scene is kept and made again only when the view, the size, the theme or the pixels per
       point changed. The map data (`built_in()`) is read once, when the first map is shown, and
       kept; if it cannot be read the map has only the sea and one line on standard error.
     - A cluster of one image is a circle of radius 7; of several, a circle whose radius is 12, 15 or
       18 (under 10, under 100, 100 or more) with the count in 12-point text. The current one's
       radius is 3 points larger, so it is told from a plain one by more than its colour. They are painted in
       `query`'s order, the marked ones after the others and the current one last (from T578).
     - The clusters come from `MapClusters` (T576), started when the first map is shown (on failure
       one line on standard error and a map without pins): `draw_map` makes `map_images(tab)` each drawn
       frame, gives its pins to `request`, and draws `built()`. Pins are read in the visible world
       rectangle widened by 20 points.
  7. **Zoom and pan** (L3-Q4): the wheel over the map changes the zoom by `smooth_scroll_delta.y /
     100` around the pointer (`zoom_at`); dragging with the left button pans (`pan_by`); the buttons
     `+` and `−` at the top left change the zoom by 1 around the middle; `Show All`, under them,
     sets `tab.map.view = None`. They act only through the map's own response and when
     `dialog_open()` is false (Settings and the import window have no backdrop). Every change is kept in
     `tab.map.view`. When `unknown` is 0, the ratings are ready, the filter's own read
     is finished (`tab_search_counts` is `None` or done = total), `tab.unread` is empty, no import is
     under way (`import_tabs` is `None`), `view` is `None`, there is at least
     one pin and the clusters drawn are those of the present pins, the view shown is kept, so the map stays where it is afterwards (§4.6 point 1); `Show All`
     then keeps the fitted view in the same way.
     **In a catalog tab** (L3-Q16) a changed search, filter row, star or label filter sets
     `tab.map.view = None`, and the view is not kept while the search's `request` differs from
     `answered`; a query sent again for another reason (a disk, the sort order, the index) keeps the
     view. In a folder tab a changed filter keeps the view.
  8. **No image with a position** (L3-Q14): when there are no pins, `unknown` is 0 and `without` is above 0, the whole world
     with `no_positions_text()` in the middle, in the `label` colour with the halo. With nothing
     visible in the tab, the same text as the contact sheet paints then, its fallback to `message` or
     `DropHere` included, drawn in the same colours.
  9. **The status line:** the part of `draw_grid` that works out `nothing_shown` and the status line is
     moved into a method both call, with a parameter for the position texts; without them its result is
     unchanged, and the existing status tests pass unchanged. `draw_map` adds, after the file name: `reading_positions_text(total − unknown,
     total)` while `unknown` > 0, else `position_counts_text(pins, without)`; then
     `unreadable_images_text(unreadable)`. While the filter's own read is unfinished its `reading_metadata` is
     shown instead of the position texts; the filter's unreadable count is left out, so nothing is said
     twice. `total` is
     `tab.visible.len()`.
  10. **Leaving the map:** any change of the active tab, the contact sheet, or a closed tab calls
     `MapClusters::clear`, so one tab's pins are never drawn in another. The preview opened from the map keeps the tab's `map.shown`, so Escape and
     Enter come back to it (§4.6 point 4).
- **Tests to add** (the interface's through the key, the menu or the drawing, `reviewing.md` §6):
  - `keymap.rs`, `shell.rs`, `shell_text.rs`, `lib.rs` (its `command_of_key`): the action, the key, the
    menu place and the texts. A keys file with `preview = T` and no `map` line keeps it, Map has no
    key, and no problem is reported.
  - `map_draw.rs`: in both themes the label reaches `TEXT_CONTRAST` against land and sea, the ring 3:1
    against land and sea, each pin's text `TEXT_CONTRAST` against its fill, and the marked
    fill 3:1 against the plain and the current one.
  - `main.rs`, with the window fixture the contact sheet's tests use: `T` shows the map and the
    contact sheet again, with the same marking and current image; the same through the menu and the
    command bar's click; `T` in the preview does nothing; Enter from the map opens the preview and
    Escape comes back to the map; a new tab starts in the contact sheet; another tab keeps its own, and two
    tabs with the map never show each other's pins; on the empty start tab there is no switch and `T`
    does nothing.
  - The positions are asked for only with the map shown, ten at a time, and a pin is drawn for an
    answered position; a rating queued meanwhile is sent before the next chunk.
  - With a metadata filter over more than ten images, the view is not kept and the counts are not said
    before the filter's read is finished.
  - A catalog tab: a new search whose hits lie elsewhere shows all of them, also when its answer comes
    some frames later; the same for the star filter; a changed sort order keeps the view. A folder
    tab's view is the same after its filter changes.
  - A folder that an import fills: the view follows the new pins until the import has ended.
  - With every image unreadable the map does not say that no image has a position.
  - The status line while reading, when done, and with an unreadable image; the texts of no
    position and of nothing visible.
  - The wheel zooms around the pointer (in a zoomed-in view away from the world's edges, the world
    point under it stays within 1 point), a drag pans, `+`, `−` and `Show All` act; the metadata
    window, and the Settings window beside the pointer, stop them; the view is kept
    over a visit to the contact sheet.
  - A catalog tab shows its hits' pins, offline ones too, and no metadata read is sent.
- **Not in this task:** choosing images on the map (T578), the filmstrip and its check box (T579),
  right-clicks on the map (L5), online tiles (L9). A position another program changes in an open folder
  is read at F5, as the filter's values are today.
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3); waits for T576 |
| 2026-12-14 | Blocked | Cold read: a user's own `T` kept, as for Show Crop; the view kept and the counts said only when the filter's read is finished; nothing acts beside Settings or the import window; the empty start tab has no map; the clusters cleared at every change of tab; the empty tab's text; `+` and `−` as texts (T576) |
| 2026-12-14 | Blocked | Chain review: see T575 |
| 2026-12-16 | Open | T576 done |
| 2026-12-16 | Ready for review | Added the Map view switch, themed map and pins, per-tab framing, positions and shared status. The ordinary check was all OK (4514 passed, 144 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD cd6555068f9cafed135aaab714aeb5952bd7d05d`<br>`Tested state: files bd2cd270c8427a5a407972c36e15c43666f6c79f1ebcee61034ca5ae8c82f687`<br>`Tested state at end:`<br>`Tested state: HEAD cd6555068f9cafed135aaab714aeb5952bd7d05d`<br>`Tested state: files bd2cd270c8427a5a407972c36e15c43666f6c79f1ebcee61034ca5ae8c82f687`<br>`Tested state: unchanged during the run` |
| 2026-12-16 | Open | Review (the reviewer and an extra code review by a fresh agent, approved by the owner): points 1–10 and the tests are there; `check.ps1` all OK (4514 passed). Sent back for three things, all in `main.rs`: (1) **No image with a position** (point 8): `draw_map` shows the whole world, but `map_controls` still acts, and a wheel, drag, `+` or `−` writes `tab.map.view` from the whole world, so a folder tab's kept view is lost (against point 7) while the map seems not to move. While that text is shown the wheel and the drag do nothing and `+`, `−` and `Show All` are disabled; `tab.map.view` is not written. A test: a folder tab with a kept view, a filter that leaves only images without a position, a wheel and a click on `+`, then the filter removed: the kept view is the same. (2) **A month tab clicked again** (`open_catalog_kind`, the existing tab's branch): its rows are set with `tab.meta_filter.set_rows`, not through `set_tab_rows`, so a changed row does not set `tab.map.view = None` (point 7, L3-Q16). Reset it there when the rows change. A test through that path. (3) **The test `tabs_keep_their_own_map_without_drawing_another_tabs_pins`**: before `TabAction::Close`, wait (deadline 10 s) until the tab's clusters are built, so `built().is_none()` after the close shows the clear and not a build not yet finished. Left as they are: `map_cluster_count_text` in `shell_text.rs` (`map_text.rs` is not in this task's files); the rating check of `map_reads_positions_in_chunks_and_lets_a_rating_go_ahead` runs only when the write is still pending; the meshes made from the kept scene every frame, and `map_images` and the pin comparisons every frame (for T580's measurement). |
| 2026-12-16 | Ready for review | Preserved the kept view while no images have a position, reset a reopened month tab's view only when its rows change, and waited for the reopened tab's pins before testing that closing clears the clusters. The ordinary check was all OK (4516 passed, 144 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD cd6555068f9cafed135aaab714aeb5952bd7d05d`<br>`Tested state: files 5aae520c0fcc5d27a410d9fa2366a1357d56f5d785936a589dc38c4caa84ce33`<br>`Tested state at end:`<br>`Tested state: HEAD cd6555068f9cafed135aaab714aeb5952bd7d05d`<br>`Tested state: files 5aae520c0fcc5d27a410d9fa2366a1357d56f5d785936a589dc38c4caa84ce33`<br>`Tested state: unchanged during the run` |
| 2026-12-16 | Done | Second review: the three points done as asked. While "No images with a position" is shown the map's controls are disabled and `tab.map.view` is not written (test `a_folder_map_keeps_its_view_when_the_filter_leaves_only_images_without_positions`); a month tab clicked again sets its rows through `set_tab_rows`, which resets the view only when they change (test `a_month_clicked_again_only_resets_its_map_view_if_the_rows_change`); the tab test waits for the pin before the close. `check.ps1` all OK: 4516 passed, 144 ignored, 0 failed, no clippy warnings. Leftovers: none; the notes of the first review stay in its row, and the per-frame work goes to T580's measurement. Change log: the Map view under Added. T578 set Open. |
