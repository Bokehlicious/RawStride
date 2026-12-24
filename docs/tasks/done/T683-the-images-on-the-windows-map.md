# T683. L7: the images on the map in the Match GPX Track window — Done

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.17: L7-Q19, L7-Q30, L7-Q31), task 3b-2 of
  [`plans/l7-chain.md`](../plans/l7-chain.md): the user sees on the map where each image would be before anything is
  written. Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx.rs`, `src/match_gpx_map.rs`, `src/match_gpx_text.rs`,
  `src/match_gpx_window.rs`, `src/map_draw.rs`, `src/main.rs` (tests); `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the Map view's pins (`paint_pins` in `map_draw.rs`): the same circles, ring, sizes, numbers and
  grouping (`ClusterIndex`), in its Plain and Current colours.
  `paint_pins` itself takes a tab's current image and marks, and can have only one yellow image. The circle, ring and
  number may be shared with it; `BuiltClusters`, `PinSelection` and a made-up `Tab` are not used here, and
  `map_clusters.rs` and `tabs.rs` are not changed.
- **What:**
  1. **Which images:** exactly those of `MatchResult::to_write`, each at the position that would be written, over the line
     and under the map's buttons. None that is left out for any reason, and none of the tab's other pins. A pin
     for one image, or for several at exactly one place, stands at that position; one for several places at their mean, as in
     the Map view.
  2. **Never an old pin:** the pins, the counts and the write button come from the same result in the same frame, also in the
     frame of a click, a typed zone or gap, an answer from the metadata read, and a file's answer. (A file taken away goes in the next
     frame, as today: its row, line, pins and counts together.) So they are
     grouped in the frame itself and not by `MapClusters`, whose old pins stay until its thread answers.
     `MatchGpx::result()` and `files()` each take in the files' answers when called: after the choices are drawn, the pins, the
     counts and the button's text come from one single call of `result()`. No test can force an answer in
     between, so say in the log how it is ensured.
  3. **Grouped again** only when an image to be written, its place or its colour has changed, not when the map is moved or
     zoomed or a frame is drawn. The list is compared without a copy in each frame.
  4. **While the window says "Calculating…"** the track stands without images. While images are read, those already read are
     there, as in the counts.
  5. **Yellow** (`MapPinStyle::Current`'s colours and size) for an image of L7-Q19, and for a pin with a number if any of its
     images is one; all others Plain. No blue, no outer ring: what is marked or current in the tab does not show here.
     Yellow pins are drawn after all plain ones, so that none is hidden under a plain one.
     `ImageToWrite` gets `in_clock_change`.
  6. **The line of the counts** (L7-Q31): "1 image was taken in the hour of a clock change: check it on the map
     (yellow)." and "{n} images were taken in the hour of a clock change: check them on the map (yellow)."
  7. **The view** shows all of the track as before (T682): the images never move it. Fitted, it leaves room at the
     left for the map's buttons (L7-Q36): no part of the track, and no pin of any size on it, is under "+", "−" or "Show All", with
     the program's own fonts and text sizes. The room is there whether there are images or not, from the first frame, and does not change with
     them. The other three margins stay. When the user has moved or zoomed the map, a pin can be under the buttons, as in the Map
     view. Where the world's edge stops the map from being moved aside, as much room as there is.
  8. **Input:** pins take none. A click on one does nothing, a drag that starts on one moves the map, the wheel zooms, and
     there is no hover text and no Tab stop.
  9. **Edges:** at the 180th meridian a pin is at the map's right or left edge by its own longitude; images on either side are
     two pins, never one in the middle. Beyond the map's latitudes its centre is on the world's upper or lower edge
     (`to_world`). Between two track points far apart a pin can stand a little beside the line, since the matcher goes straight
     in degrees: the pin is right and is not moved to the line.
- **Tests to add,** through the drawing (`reviewing.md` §6), with the pins' places worked out from the positions that
  `to_write` gives: one image, several apart, and several at one place with their number; none for each reason of
  `NotWritten`; the pins of the very frame in which the list, the zone, a box, the gap and a file's answer change them, and of the first frame after a file is taken away; none while calculating and those read so far while
  reading; the tab's own positions, marks and current image not seen; yellow alone, in a group, and gone when the zone chosen makes the
  image's time certain; both forms of the line; over the line and under the buttons; the view unchanged by the images; click, drag and wheel on a pin;
  a yellow and a plain
  image a few metres apart at the street map's closest zoom, the yellow one drawn last whichever comes first in the list; an image at the 180th meridian and one beyond the map's latitudes at its edge. In every frame of these tests the sum of the images on the pins is the
  number in "{n} images get a position." when all of the track is shown, and 0 without that line; pins and map are read from
  the same frame. Point 3 is tested in `match_gpx_map.rs` with a counter as `times_thinned`: the same images again, moved,
  zoomed, and the altitude box: not again; an image more or less, another place, only another colour: again.
- **T679–T682's tests:** a pin's number is drawn on the map, so `texts` leaves it out already. Only the clock change's line may
  change in the existing lists.
- **Not in this task:** writing, Tasks and Stop (4a, 4b); names or thumbnails at the pins; the change log.
- **Rules:** nothing is written to any image, sidecar, setting or log. The Map view and the Location section look and
  work as before. No new dependency. Tests keep to `docs/TESTING.md` §4.8.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | What |
|---|---|---|
| 2026-12-24 | Blocked | Written from T682's first draft and its cold read; waits for its own cold read |
| 2026-12-24 | Open | Cold read (a fresh agent): ready after corrections, no questions for the owner. All eight findings are written in: one call of `result()` for pins and counts; a file taken away goes in the next frame; yellow pins last; the grouping's counter in the library; why `paint_pins` cannot be used as it is; where a pin with a number stands; the edges; the sum of the pins in every frame |
| 2026-12-24 | Ready for review | **Made:** the images and their grouping (`take_in`, `pins`) in `match_gpx_map.rs`; `paint_image_pins`, and `paint_pin` and `pins_in_view` shared with the Map view's pins, in `map_draw.rs`; `ImageToWrite::in_clock_change` and `MatchResult::files` in `match_gpx.rs`; the text; the window. **Point 2:** in `MatchGpxWindow::draw`, after the choices are drawn and the zone is brought up to date, one call of `result()` gives the pins (`GpxMap::take_in`), the counts' lines and the button's text; nothing after it in the frame calls `result()` or `files()`. `draw_counts` is gone, since it called `result()` itself. **Choices:** (1) `MatchResult` also holds the files, so the line comes from the same call too: with a call of `files()` of its own, an answer in between could give pins without their line for a frame. (2) An image exchanged for another at the same place and with the same colour does not group again, since nothing drawn changes; the same images in another order do. (3) Yellow pins lie over plain ones; between two of the same colour the order is the Map view's. (4) At the fitted zoom a pin with a number can be yellow for one image among many, as L7-Q31 says. **Tests:** 12 in `main.rs`, 1 in `match_gpx_map.rs`; the test of `in_clock_change` in `match_gpx.rs` now checks the images as well as the count. The sum of the pins is checked in `MapWindow::frame_with_modifiers` and `quiet_frame`, so in every frame of T679–T682's tests too; when the map has been moved, only that it is not more than the number; and in a program window lower than 600 points, where the line can be scrolled away, against the button's number when it has one. In T679–T682's lists only the clock change's line is changed. **Run** in the Linux copy, not Windows: `match_gpx_track`: 76 passed, 25 runs in a row; `--bin rawstride`: 674 passed, 60 failed, the same 60 as without L7; `--lib`: 2002 passed, 35 failed, 3 ignored, the same 35 as before. 29 rules broken one at a time, all restored: 27 were caught at once; a hover text on the pins only after the test was made stricter; one is not caught because it changes nothing seen (the pins kept while there is no track, when there is no map either). No test can show the single call of `result()`. In the repository: clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. The window was drawn to an image at 1280 × 720 in both themes with the built-in map: plain and yellow pins, alone and with numbers, are clear over the red line; one near the upper left corner is partly under Show All, as in the Map view, until the map is moved. Grouping took 6 ms for 5,000 made-up places and 76 ms for 50,000, on the interface's thread, each time an image, place or colour changes. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the window has not been seen on Windows, nor the pins on real street tiles. The count in `test-inventory.md` is from the source |
| 2026-12-24 | Open | Review, sent back: the code and the tests are approved as they are, and an independent code review found nothing. In the pictures the first pin was partly under "Show All", as the task then allowed; it could be a yellow one. The owner wants room for the buttons (L7-Q36), now in point 7. Tests to add: the pin of an image at the track's westernmost point, alone and with a number of three digits, beside a track high up and one low down, is outside the buttons' column with the program's fonts; the room is the same without images; a view the user has moved is left as it is |
| 2026-12-24 | Ready for review | **Made, the room for the buttons (L7-Q36):** `map_controls_room` in `map_draw.rs` measures the buttons' texts with the fonts and padding in use before they are drawn, and adds the largest pin (21 points and half its ring) and 3 points of air; `GpxMap::view` fits the track in the rest of the map. The Map view's `map_controls` is not changed. **Choices:** (1) A track that is clear of the buttons in the middle of the map stays in the middle; it is moved aside only as far as it needs. Otherwise a short track would leave the map when "+" is clicked, which zooms on the middle. (2) The room is for the buttons' whole column, also when the track's western end is below them. **Where the room is not whole:** a track close to the world's western edge, and one over the 180th meridian that is wide and low, where the whole world is narrower than the map and stands in its middle: by calculation its edge is then about 70 points from the map's left, the buttons end at about 85. The map is not zoomed out further for it. A map 200 points high or 617 wide has the room. **Tests:** 2 in `main.rs`, against the drawn buttons, with the program's fonts and egui's. No existing test's margins had to change. **Changed in the tests approved before:** `image_pins` knows a number of three digits; `assert_pins_add_up` asks for the line only when Cancel is drawn. That check could fail by chance: when the file's answer and its prepared track come in one frame, the window still has the place of its old size in it (T682), so the line and the buttons are below the program window for that frame. The first new test failed so in 23 of 25 runs before this. **Run** in the Linux copy, not Windows: `match_gpx_track`: 78 passed, 40 runs in a row; `--bin rawstride`: 676 passed, 60 failed, the same 60 as without L7; `--lib`: 2002 passed, 35 failed, 3 ignored, the same 35 as before. 12 rules broken one at a time, all caught and restored. Clippy for `x86_64-pc-windows-msvc`: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. Drawn again to images in both themes with the same data: the line and every pin are beside the buttons. **Not run:** `check.ps1`; not seen on Windows |
| 2026-12-24 | Done | Review: approved. Both diffs were read whole, the program's code and the tests, against each point of What; the single call of `result()` was read in `MatchGpxWindow::draw`. An independent code review of the first diff (`reviewing.md` §8) found nothing. The pictures show the first pin beside the buttons. `check.ps1` on GitHub (Windows, run 51556987718) all OK: 5513 passed, 0 failed, 172 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD a09704df2d364e9e6cf116af9894046e9367824c<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Accepted (L7-Q36, "as much room as there is"): beside the world's western edge, and for a wide track over the 180th meridian, a pin can be partly under the buttons. Left for the owner's one hand check of L7: the pins on a screen and on the real street map |
