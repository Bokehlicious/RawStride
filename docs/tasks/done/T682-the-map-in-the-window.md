# T682. L7: the track on a map in the Match GPX Track window — Done

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.15, §4.17: L7-Q30, L7-Q32–L7-Q35), task 3b-1 of
  [`plans/l7-chain.md`](../plans/l7-chain.md): the user sees the track of the chosen files. The images on the map are the
  next task (3b-2). Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx_map.rs` (new, in the library: the line and the
  view, without egui's input), `src/match_gpx.rs` only if the tracks are not reached otherwise, `src/map_draw.rs`,
  `src/map_tiles.rs`, `src/main.rs`, `src/lib.rs`; `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the Map view (`draw_map` in `main.rs`): its background, street map, colours, buttons (`map_controls`),
  attribution and the line when tiles cannot be fetched. No heading (L7-Q30).
- **What:**
  1. **The place:** between the boxes and the counts. There as soon as one file has a track, also while another is
     read; otherwise no map and no empty room.
     - The window is wide from the start: 900 points, or 90 % of the program window when that is less (L7-Q34).
     - The map's height depends only on the program window's size, never on the lines around it, or a choice would
       move the map. In 1280 × 720 points everything is seen without scrolling with one file, the choice of images, the zone's
       field and four lines of counts. Never lower than 200 points; then, or with more lines, the content scrolls, and the
       write button and Cancel are always seen (L7-Q33).
     - When the map comes, the window reaches its full size without any input (a `Modal` grows a little each frame).
  2. **The line,** red and the same for all tracks (L7-Q32), clearly seen on both maps in both themes. One for each track of
     the usable files, never one between two tracks.
     - Through the points as the matcher uses them (`TrackMatcher::new`): in time order, and of several at one time only
       the first in the file. Broken between two points further apart than the longest gap chosen, since that track gives
       no position there; exactly the gap apart they are joined.
     - A piece of one point, or without length on the screen, is a dot: an image at a point's own time gets its position.
     - Broken first, thinned after (`simplify_line`), for the drawing only: never more than half a point on the screen
       from the real line at the zoom shown. Again only when the tracks, the gap or the whole zoom level change.
     - Across the 180th meridian it goes out at one edge and in at the other, and the view shows the world's whole width. Places
       beyond the map's latitudes are at its edge (`to_world`).
  3. **The view** is the window's own: the tab's map keeps its place, zoom and area. It shows all of the track, with a margin
     that suits the small map (not `fitted_view`), and follows when a file comes or goes until the user moves or zooms;
     Show All goes back to following. A choice never moves it. A map that comes back after the last file was taken away shows all of the
     track again. Fitted, no closer than `LOCATION_STREET_ZOOM`; never past `map_max_zoom`.
  4. **The wheel** over the map zooms and never scrolls the window, also at the zoom's ends and over the map's buttons and link;
     outside the map it scrolls. Drag moves the map. There is no menu.
  5. **Tiles:** the setting (Street or Built-in) decides. A third `TileUse`, served first, before the Location section's and the Map
     view's; it must also be in `TILE_USES`, or its tiles are never let go when the window closes. `frame_draws_map` counts the
     window's map. The street map comes without any input after the file's answer. The window has a `MapBackground` of its own:
     `draw_map` starts the Map view's cluster thread only while `self.map_background` is `None`.
  6. **Input from the file dialog's time** (T680) does not move the map or press its buttons or link; that holds for the whole
     movement of a wheel, which egui spreads over several frames.
  7. **The focus:** the map itself takes none (`map_pointer`'s sense does; the Map view keeps it). Its buttons are reached by Tab, have
     fixed ids, and no other control loses its focus when the map comes or goes.
- **Tests to add,** through the drawing (`reviewing.md` §6): no map, a map when the first file is read, none when it is taken away; the line
  with points out of order and two at one time, broken by the gap and whole again with a longer one, a point alone between two gaps,
  two tracks not joined, across the 180th meridian, and thinned within its limit; the view on the whole track, kept after a
  drag, following after Show All, not moved by any choice, fitted again after the last file went; with the Map view open and moved, the tab's map
  unchanged after closing, and its pins there when it is first opened after the window; the wheel in a program window so low that the content scrolls;
  the sizes of point 1; the setting Street with a tile folder, from the contact sheet with the Location section closed, its tiles asked for and
  let go; input from the dialog's time; coming without input, by drawing only when a frame is asked for.
- **T679–T681's tests:** the helper `texts` may leave out what is drawn inside the map's rectangle; no line outside it is taken away.
- **Not in this task:** the images on the map (3b-2); writing, Tasks and Stop (4a, 4b); the change log.
- **Rules:** nothing is written to any image, sidecar, setting or log, and nothing of a track is kept after closing (L-Q16). The tiles
  fetched go into the map's ordinary tile cache. No new dependency. Tests keep to `docs/TESTING.md` §4.8 and never use
  the network.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3b of [`plans/l7-chain.md`](../plans/l7-chain.md). Points 1–5 hold the reviewer's proposals on what the user sees, for the owner after the cold read. Waits for its own cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): ready after corrections, and too much for one run. **For the owner:** (1) the images of L7-Q19 yellow, a pin with a number too if any of its images is one, and the line under the map says "(yellow)"; (2) the track a red line, the same for all tracks, under the pins; (3) the map never lower than about 200 points; in a smaller program window the content scrolls and the two buttons are always seen; (4) the window wide from the start, about 900 points or 90 % of the program window; (5) two tasks: **3b-1** the place, the track, the view, the wheel, the focus and the tiles; **3b-2** the images. **To write in, line:** the points in time order and of several at one time the first, as `TrackMatcher::new`; two points exactly the longest gap apart are joined; broken first, thinned after; a piece of one point or without length on the screen is a dot, since an image at a point's own time gets its position; thinned to within half a point on the screen at the zoom shown, again only when the tracks, the gap or the whole zoom level change; over the 180th meridian out at one edge and in at the other; beyond the map's latitudes at its edge; a gap means that *that track* gives no position there. **View:** the map's height only from the program window's size, never from the lines around it, or a choice would move the map; the full size reached without input (a `Modal` grows a little each frame); a margin of its own, not `fitted_view`; a map that comes back shows all of the track again. **Wheel:** taken by the map, also over its buttons and link and at the zoom's ends; what egui spreads over later frames from the dialog's time is ignored too. **Focus:** `map_pointer`'s sense takes the focus, so this map needs one without. **Tiles:** `TILE_USES` must get the third use, or its tiles are never let go; the window's first, then the Location section's, then the Map view's; the street map comes without input after the file's answer; a `MapBackground` of its own, since `draw_map` starts the cluster thread only while `self.map_background` is `None`. **Images:** grouped in the frame itself, not by `MapClusters`, whose old pins stay until its thread answers; `in_clock_change` into `ImageToWrite`; no images while "Calculating…". **Tests:** the wheel in a program window so low that the content scrolls; `frame_draws_map` from the contact sheet with the Location section closed; the setting Street and a tile folder; the tab's map open and moved; draw only when a frame is asked for; `texts` leaves out what is drawn inside the map |
| 2026-12-24 | Open | The owner approved the five proposals (L7-Q31–L7-Q35). The findings are written in; this file is the first of the two parts, and the second part's points are in the chain, 3b-2 |
| 2026-12-24 | Ready for review | **Made:** the tracks, the view and the line's pieces in `match_gpx_map.rs` (new); the map's place, size, wheel, drag and buttons in `match_gpx_window.rs`; the street map in it, `paint_track` and the red in `map_draw.rs`; `TileUse::MatchGpx`; the window's `MapBackground` and `frame_draws_map` in `main.rs`. `match_gpx.rs` is not changed. For 3b-2, pins go between `paint_track` and the buttons in `draw_map`. **Choices:** (1) The map is 36 % of the program window's height, at least 200 points; the window is at most 95 % of it, also without a map (it was 75 % for its content). With the program's own fonts 40 % did not fit at 1280 × 720. (2) The line is 3 points wide, #B80014; a piece shorter than 3 points on the screen is a dot with radius 4. (3) The wheel's place is looked at in every frame: a movement begun beside the map that scrolls the map under the pointer goes on as zoom. (4) The wheel zooms also over the buttons and the link, as the task says; over the Map view's it does not. (5) What is shown of the world does not depend on the longest gap: a track with a step over the 180th meridian shows the whole width also when it is broken there. (6) Wheel turning that follows the file dialog's time without a pause of about 0.15 s counts as the same movement and is ignored. (7) No new text: "+", "−", "Show All", the attribution and "Map tiles could not be fetched" are the Map view's, with their hover texts, so Show All's says "Show all places on the map". (8) The three buttons, and with the street map the link, are new Tab stops between the boxes and Cancel. **Tests:** 16 in `main.rs`, 3 in `match_gpx_map.rs`, 1 in `map_draw.rs`, 1 in `map_tiles.rs`. **Changed in T679–T681's:** `all_texts` leaves out what is drawn inside the map; `texts` waits until the window's size is settled; the names in `a_long_name_keeps_its_button_inside_the_window` are longer and the edge is that of the 900 points; 12 Tab stops for 9; `a_list_that_shows_the_zone_counts_with_it_in_the_same_frame` now checks the lines too, since they are drawn in that frame. **Run** in the Linux copy, not Windows: `match_gpx_track`: 64 passed, 25 runs in a row; `--bin rawstride`: 662 passed, 60 failed, the same 60 as without L7; `--lib`: 2001 passed, 35 failed, 3 ignored, the same 35 as before. 51 rules broken one at a time: in the first run five made no test of their own fail, and tests were added or made stricter for four. One is still not caught: the request for a frame when the map comes or goes, since egui draws two frames for each request and the file's answer makes one. All restored. In the repository: clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. The window was drawn to an image at 1280 × 720 in both themes with the built-in map: everything is seen without scrolling, and the line and the dot are clear on land and water. A made-up track of 86,400 points is thinned in at most 23 ms. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the window has not been seen on Windows, and the line not on real street tiles, only its contrast against three of their colours. The count in `test-inventory.md` is from the source |
| 2026-12-24 | Done | Review: approved. The diff was read whole, the program's code and the 21 tests, against each point of What. An independent code review of the diff (`reviewing.md` §8) found nothing. `check.ps1` on GitHub (Windows, run 51540360163) all OK: 5498 passed, 0 failed, 172 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD b35b3a06dddf70f3861386df88472942f69b71bc<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left for the owner's one hand check of L7: the window on a screen; the red line on the real street map; in a low program window, a wheel movement that scrolls the map under the pointer goes on as zoom |
