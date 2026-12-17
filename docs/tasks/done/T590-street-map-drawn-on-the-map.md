# T590. ADR 0028 L9: the street map drawn in the Map view and the Location section — Done

- **Why:** ADR 0028 L9, §4.10, L9-Q4, L9-Q5, L9-Q6, L9-Q8, L9-Q9, L9-Q12 (owner, 2026-12-17). With
  Settings ▸ Map on the street map (T589), the Map view and the Location section's small map show
  online tiles over the built-in map, in the theme's colours (coloured by the worker, T587 and
  T588), with the attribution. After this task the reviewer runs `latency.ps1` with the owner and
  the owner hand-checks L9 against §4.10. Chain: T587 → T588 → T589 → T590 (this task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_text.rs`,
  `crates/rawstride/src/lib.rs`, `crates/rawstride/src/main.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — a worker's answers followed over frames in the shell's largest file; GPU
  textures; parameters threaded through the inspector and the preview.
- **Looks like:** the tiles: the Map view's background (`MapBackground::paint`), drawn over it. The
  attribution and the fault line: the map's place names (`paint_map_text`, its halo), at
  `shell::SMALL_TEXT_SIZE`, in the map's corners.
- **What:** (find functions by name; line numbers move) Every new public type has `Debug`
  (`TileTextures` by hand: it holds `egui::TextureHandle`, which has none; it prints the count of
  textures). New items main.rs needs are exported from `lib.rs`.
  1. **The state in the shell** (`main.rs`), new `Loupe` fields: `map_tiles: Option<MapTiles>`
     (T588), `tile_textures: TileTextures` (point 2), and two seams set in `prepare_loupe` and
     replaced by the `MapWindow` fixture for every test:
     - `start_map_tiles: fn(TileSource, PathBuf, u64, TileTheme, Box<dyn Fn() + Send>) ->
       io::Result<MapTiles>`, set to `MapTiles::start`; the fixture sets a function that starts
       the worker with T588's `start_with`, one fetch thread, a fake fetch that counts its calls
       and answers from the test, and a fake clock. No test reaches the network, T589's included;
     - `open_web_page: fn(&str) -> Result<(), String>`, set to `update_check::open_release_page`;
       the fixture records the address.
  2. **Starting and stopping:** at the start of each frame (`Loupe::ui`, and the fixture's
     `frame_with_modifiers`), a method `follow_map_tiles`:
     - reads `take_ready` and turns its images into textures (point 3), and polls T589's Empty;
     - starts the worker through `start_map_tiles` when `Settings::map_source` is `Street`,
       `map_tile_folder` (T589) is `Some`, T589's `map_empty` is not `Running`, no worker runs, and
       the frame will draw a map (the active tab shows the Map view, or the inspector's or the
       preview's Location section is open); with `tile_source()`, the folder, `map_cache_mb ×
       1,048,576` bytes, the theme, and a repaint callback as `MapClusters::start` has. A failed
       start is written with `eprintln!`, and the map draws the built-in map alone;
     - calls `set_theme` on the worker when the theme changed.
     The worker is dropped and every texture released when a Save changes `map_source` to
     `BuiltIn`, `map_tile_address` or `map_cache_mb` (a changed address or size starts a new worker
     at the next frame that draws a map). T589's Empty takes the worker out of `map_tiles` and moves
     it into its thread, which calls `MapTiles::stop` before `empty_all`. With the source `BuiltIn`
     or no folder it is never started.
  3. **The textures** (§2.7, `map_draw.rs`): `pub struct TileTextures`, keyed by `TileId`, made
     from the worker's already coloured `TileImage`s with linear filtering, at most 8 new textures
     per frame (the rest wait for the next frame, with a repaint asked for), so the window's
     thread stays light when many tiles come at once. At the end of each frame (`end_map_frame`,
     called last in `Loupe::ui` and in the fixture's frame) every texture of a tile in neither list
     (point 4) is released. After a theme change a tile's old texture is drawn until its new one
     arrives, so the map does not flash. A tile answered `Missing` or `Failed` has no texture and is
     drawn with the built-in map.
  4. **Asking for tiles** (L9-Q6): a map drawn in a frame asks for exactly the tiles
     `tiles_in_view(view, tile_zoom(view))` lists for it (nearest the centre first), under
     `TileUse::MapView` or `TileUse::Location`; `want` is sent only when that list differs from the
     last one sent. The Location's list is sent only after it has stayed the same for the
     inspector's delay (`INSPECTOR_READ_DELAY`), so stepping, also through images on a disk not
     connected (whose catalog position shows at once), asks for nothing until the user stops;
     meanwhile the small map shows the built-in map. At `end_map_frame`, a use whose map was not
     drawn in the frame gets an empty list (once). The worker answers a tile once while it stays
     listed (T588), so a tile that leaves the view and comes back is answered again from the kept
     tiles on disk.
  5. **The Map view** (`draw_map`): the built-in map (`MapBackground::paint`) is painted first as
     now, then every listed tile that has a texture, in the screen rectangle `tiles_in_view` gives
     it (the view's fractional zoom scales it), clipped to the map; then the pins as now. While a
     zoom step's tiles arrive, the built-in map shows through (§4.10: "shown for a moment with the
     built-in map").
  6. **The zoom** (L9-Q5): `fitted_view` and `shown_view` (`map_state.rs`) get a parameter
     `max_zoom: f64`; `draw_map` passes the tile source's `max_zoom()` (19) with the source `Street`
     and `SOURCE_A_MAX_ZOOM` otherwise, so the + and the wheel reach it (a double click on a group
     zooms as `splitting_zoom` says, at most to 17, as now). `shown_view` caps a kept view's zoom
     with it (`kept.zoom.min(max_zoom)`); the `KeptView` itself is left as it is, so a zoom of 19
     comes back if the street map is turned on again. Their existing callers and tests in
     `main.rs` and `map_state.rs` pass `SOURCE_A_MAX_ZOOM` and are otherwise unchanged.
  7. **The small map** (L9-Q5): `paint_location_map` takes the zoom and the tiles:
     `LOCATION_STREET_ZOOM` = 15 with the source `Street` (its view made with that max zoom too),
     `LOCATION_ZOOM` (10) otherwise; it paints the built-in map, then its tiles as point 5, then the
     pin. To reach the worker and the textures, `draw_inspector`, `draw_preview`'s call,
     `draw_location_section` and `draw_location_details` take a `&mut StreetMap<'_>` (a small
     struct in `map_draw.rs`, deriving or implementing `Debug`, holding the worker, the textures,
     the source and whether the street map is on) in place of `&mut Option<MapBackground>` plus the
     background; their callers and tests follow, otherwise unchanged.
  8. **The attribution** (L9-Q9): with the source `Street`, `tile_source().attribution()` in the
     bottom right corner of the Map view and of the small map, 4 points inside, drawn by
     `paint_map_text`, which now returns the text's `Rect`. A `ui.interact` over that rect with
     `Sense::click` and a hand pointer, registered after the map's own response: a click opens
     `https://www.openstreetmap.org/copyright` through `open_web_page`, with the hover `Open
     OpenStreetMap's copyright page`, while the tile address is the default; with another address
     the text has no link. On the small map a click on the attribution is not taken as the map's
     click (Show on Map); in the Map view it does not select. The link follows the map's `enabled`
     (no link while a dialog is open). A failure to open is written with `eprintln!`.
  9. **When tiles cannot be fetched** (L9-Q8): while `MapTiles::status()` is `Failing` or
     `Blocked` and at least one listed tile of the Map view has no texture, its bottom left corner
     shows `Map tiles could not be fetched` in the style of point 8, without a link; no dialog, and
     the map keeps working with the built-in map where a tile is missing. With every tile kept and
     shown (offline, say) there is no line. The small map shows no such line.
  10. **The texts** (rule 13), in `map_text.rs`: `Map tiles could not be fetched`, the hover
      `Open OpenStreetMap's copyright page`, and the copyright page's address as a constant.
      `docs/glossary.md`: the two texts added to the Map view's rows.
- **Tests to add** (`main.rs`, with the `MapWindow` fixture and its seams of point 1, a test folder
  as `map_tile_folder`, and the source set to `Street` unless the test says otherwise):
  - with the source `BuiltIn` no worker is started and the fake is never called, in the Map view and
    in the small map; with no folder, none either;
  - the Map view asks for the tiles of its view, nearest the centre first, and a tile the fake
    answers is drawn: the painted shapes hold an image mesh with a texture id other than the default
    at the tile's screen place (within 0.5 point), after the built-in map's shapes and before the
    pins';
  - twenty tiles answered at once make 8 textures in the first frame and the rest in the next ones;
  - zoomed with + up to the max, the view's zoom is 19 with `Street` and 12 with `BuiltIn`; a kept
    view of 19 is drawn at 12 after a Save to `BuiltIn` and at 19 again after a Save to `Street`;
  - leaving the Map view releases its textures and sends one empty list; the small map's tile stays
    while the small map is drawn;
  - the small map with `Street` asks for zoom-15 tiles, and only after the inspector's delay;
    stepping faster than the delay asks for none, through read images and through images of a disk
    not connected (`SearchWindow::open_catalog_with_offline` or the map fixture's catalog tab);
  - the attribution is drawn in both maps; a click on it records the copyright address, and on the
    small map does not switch to the map;
  - with the fake failing and a listed tile without a texture, the Map view shows `Map tiles could
    not be fetched` and the built-in map; after a success it is gone; with the fake failing but
    every listed tile kept and drawn, no line;
  - a theme change calls `set_theme`, keeps drawing the old textures until the new ones arrive, and
    the fake is not called again (the tiles come from the kept files);
  - a Save that changes the source to `BuiltIn` drops the worker and the textures;
  - T589's Empty: the worker is stopped on the Empty thread, and a frame drawing the Map view while
    the job is held running starts no worker.
- **Not in this task:** the measurement with `latency.ps1`, which the reviewer runs with the owner
  before the hand check (L9-Q12); the GPX dialog's map (L7); a coarser tile shown while a zoom
  step's tiles arrive.
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies. Existing tests change
  only as points 6 and 7 say (the new parameters). `docs/test-inventory.md` has very long lines:
  change its rows by a script.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L9); waits for T589 |
| 2026-12-17 | Blocked | Cold read: `fitted_view` and `shown_view` get a `max_zoom` parameter, their callers and tests follow; the kept zoom capped in `shown_view`, kept as it is; textures only for listed tiles, released at a named end of frame, and T588 answers a tile again when it is listed anew, so no fixed budget; the worker started in `follow_map_tiles` at the frame's start; the small map reaches it through a `StreetMap` passed down from `draw_inspector` and `draw_preview`; the small map's max zoom raised; the attribution through `paint_map_text`'s returned rect and `ui.interact`, ordered over the map's click; `open_web_page` as a seam for the tests; no folder means no worker; Empty drops the worker (T589); the HSL formula's reason corrected (the tile's water lighter than its land, judged in the hand check); ±1 per channel |
| 2026-12-17 | Blocked | Chain review: a seam `start_map_tiles`, faked by `MapWindow`, so no test (T589's included) reaches the network; `tile_colours` moved to T587 and done by the worker (`set_theme`), at most 8 new textures a frame, old textures kept through a theme change; `rawstride-map` no longer in this task; `lib.rs` added; `Debug` for `TileTextures` and `StreetMap`; the Location's list sent only after the inspector's delay, so stepping through offline images fetches nothing; the fault line only while a listed tile lacks a texture; no worker started while Empty runs, which stops the old one on its own thread; MB as 1,048,576 bytes; a double click reaches 17, not 19 |
| 2026-12-17 | Open | T589 Done; cold read and chain review noted |
| 2026-12-17 | Ready for review | Done as written; 13 tests added (11 in `main.rs`, 1 each in `map_state.rs` and `map_text.rs`). Beyond the listed fields: `Loupe::map_tiles_failed` (a failed start is not retried every frame; reset by a Save that changes the map settings); `TileTextures::new(delay)` takes the inspector's delay, which lives in the binary; the double click on coincident points capped at 17 (was the view's max). `check.ps1` all OK, no clippy warnings: 4660 passed, 145 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD a045b419d33c831ef6f9ab9c63b71236da3d7aa6, files 17f6103340ac17896ea12613bb96dde99e9df1f88552b63dede8d3e546bf38dc, unchanged during the run |
| 2026-12-17 | Done | Review: the diff holds only the listed files and this task's; every point and listed test done; texts in `map_text.rs` and the glossary; the tiles drawn over `MapBackground::paint` and the attribution and fault line through `paint_map_text`, as Looks like says; no panic paths in non-test code; `MapTiles`' drop does not wait, so an Empty whose thread cannot start does not block the window. No extra code review (one crate, eight files). Notes: 14 tests were added, not 13 (12 in `main.rs`), as `docs/test-inventory.md` already says (+14); the leaving test checks that the Map view's sent list is empty, not that `want` was called exactly once; `paint_location_map` has `#[allow(clippy::too_many_arguments)]` with its reason; the attribution is no link while the Map view has no positions (the map is disabled then). `map_tiles_failed` (a failed start not retried until a Save of the map settings) and these notes stay here: theoretical, nothing a user meets in normal use. No owner decisions in this task. `CHANGELOG.md`: the street map added to the Map view's Added line. Reviewer's `check.ps1` all OK, no clippy warnings: 4660 passed, 145 ignored, 0 failed; Tested state the agent's (HEAD a045b41, files 17f61033…). Next: `latency.ps1` with the owner (L9-Q12), then the owner's hand check of L9 |
| 2026-12-17 | Done | `latency.ps1` with the owner (L9-Q12), as L3's: 13 × RIGHT, region 384,240,1152,720, All Photos in the Map view, folder s6/a1 in the preview, inspector closed, release build of HEAD 583dffd. Street map: first median 4.7 ms (4.3–16.1, one press), settled the same; built-in map (control, the same images just after): 4.8 ms (4.2–6.8). No difference from the street map. Both series show one change per press where L3 (b170777) showed two, the sharp image after about 480 ms, with about half the CPU per press; seen with both maps, so not L9's; accepted by the owner (no task, no known limit; taken up if a late or missing sharp image is seen in use). Results in `latency-l9.csv` and `run-log-l9.txt` beside L3's. Owner's hand check of L9 against §4.10: all points OK; the dark map was less clear than the light one, decided as L9-Q13 and written as T592. Backlog sort after L9: T587–T590 added nothing to `known-limits.md` or `backlog.md`; their theoretical leftovers stay in their logs; the owner's question on where the catalog and the map tiles are kept is in `backlog.md` |
