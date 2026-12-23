# T682. L7: the map in the Match GPX Track window — Blocked

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17: L7-Q7, L7-Q19, L7-Q30), task 3b of
  [`plans/l7-chain.md`](plans/l7-chain.md): before anything is written the user sees the track and where the images
  end up, and sees them move when a choice is changed. Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx.rs`, `src/match_gpx_map.rs` (new, in the
  library: what is drawn, without egui's input), `src/map_draw.rs`, `src/map_tiles.rs`, `src/main.rs`, `src/lib.rs`;
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the Map view (`draw_map` in `main.rs`): its background, street map, colours, pins with numbers,
  buttons (`map_controls`), attribution and the line when tiles cannot be fetched. No heading (L7-Q30).
- **What:**
  1. **The place:** between the boxes and the counts, as in §2.4's sketch. There as soon as one file has a track, also while
     another is read; without one there is no map and no empty room. The window gets wider and the map as high as the
     screen allows, with the counts and the buttons still seen without scrolling in a program window of 1280 × 720.
  2. **The track:** a line for each track of the usable files, never one between two tracks, and broken where two points are
     further apart in time than the longest gap chosen, since no image gets a position there. A track of one point is a dot. It is
     thinned out for the drawing only (`simplify_line`), never for the matching, and not again in every frame.
  3. **The images:** exactly those of `MatchResult::to_write`, at the positions that would be written; none of the tab's other
     pins, and none of the images left out. From the same result as the counts and the button, in the same frame.
     Those of L7-Q19 look different from the others, so that "check them on the map" can be followed.
  4. **The view** is the window's own: the tab's map keeps its place, zoom and area. It shows all of the track when the map
     comes, and follows when a file comes or goes, until the user moves or zooms; Show All goes back to
     following. A change of the images, the zone, the gap or a box never moves it. A short track is not zoomed in further
     than the Location section's street map (`LOCATION_STREET_ZOOM`), and never past `map_max_zoom`.
  5. **The wheel** over the map zooms and does not scroll the window; outside it scrolls. Drag moves the map. Clicks on
     pins do nothing, and there is no menu.
  6. **The street map** follows the setting (Street or Built-in). The window's map asks for tiles with a use of its own (`TileUse`),
     beside the tab's map and the Location section, whose tiles are kept; `frame_draws_map` counts it, or no worker starts. When
     the window closes, its tiles are let go.
  7. **Input from the file dialog's time** (T680) does not move the map. The focus: the map takes none; the buttons on it are
     reached by Tab, have fixed ids, and none of the window's other controls loses its focus when the map comes.
- **Tests to add,** through the drawing (`reviewing.md` §6): no map, then a map when the first file is read, and none when it is taken
  away; the line broken by the gap, and whole again when the gap is made longer; two tracks not joined; the
  pins exactly the images to be written, and their places, when the zone, the list, a box and the gap change; the
  images of L7-Q19; the view on the whole track, kept after a drag, following again after Show All; the tab's map unchanged
  after closing; the wheel over and outside the map; both settings, with the tiles asked for and let go; a track across the
  180th meridian and one of a single point; input from the dialog's time; the counts and the buttons inside 1280 × 720.
- **T679–T681's tests:** the lists of lines may get the map's texts; no line they check is taken away.
- **Not in this task:** writing, Tasks and Stop (4a, 4b); marking images from the map; the images' names or thumbnails on
  it; the change log.
- **Rules:** nothing is written to any image, sidecar, setting or log, and nothing of a track is kept after closing (L-Q16). The tiles
  fetched go into the map's ordinary tile cache, as for the tab's map. No new dependency. Tests keep to
  `docs/TESTING.md` §4.8 and never use the network. No solution of its own for very many images (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3b of [`plans/l7-chain.md`](plans/l7-chain.md). Points 1–5 hold the reviewer's proposals on what the user sees, for the owner after the cold read. Waits for its own cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): ready after corrections, and too much for one run. **For the owner:** (1) the images of L7-Q19 yellow, a pin with a number too if any of its images is one, and the line under the map says "(yellow)"; (2) the track a red line, the same for all tracks, under the pins; (3) the map never lower than about 200 points; in a smaller program window the content scrolls and the two buttons are always seen; (4) the window wide from the start, about 900 points or 90 % of the program window; (5) two tasks: **3b-1** the place, the track, the view, the wheel, the focus and the tiles; **3b-2** the images. **To write in, line:** the points in time order and of several at one time the first, as `TrackMatcher::new`; two points exactly the longest gap apart are joined; broken first, thinned after; a piece of one point or without length on the screen is a dot, since an image at a point's own time gets its position; thinned to within half a point on the screen at the zoom shown, again only when the tracks, the gap or the whole zoom level change; over the 180th meridian out at one edge and in at the other; beyond the map's latitudes at its edge; a gap means that *that track* gives no position there. **View:** the map's height only from the program window's size, never from the lines around it, or a choice would move the map; the full size reached without input (a `Modal` grows a little each frame); a margin of its own, not `fitted_view`; a map that comes back shows all of the track again. **Wheel:** taken by the map, also over its buttons and link and at the zoom's ends; what egui spreads over later frames from the dialog's time is ignored too. **Focus:** `map_pointer`'s sense takes the focus, so this map needs one without. **Tiles:** `TILE_USES` must get the third use, or its tiles are never let go; the window's first, then the Location section's, then the Map view's; the street map comes without input after the file's answer; a `MapBackground` of its own, since `draw_map` starts the cluster thread only while `self.map_background` is `None`. **Images:** grouped in the frame itself, not by `MapClusters`, whose old pins stay until its thread answers; `in_clock_change` into `ImageToWrite`; no images while "Calculating…". **Tests:** the wheel in a program window so low that the content scrolls; `frame_draws_map` from the contact sheet with the Location section closed; the setting Street and a tile folder; the tab's map open and moved; draw only when a frame is asked for; `texts` leaves out what is drawn inside the map |
