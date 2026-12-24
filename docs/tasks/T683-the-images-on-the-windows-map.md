# T683. L7: the images on the map in the Match GPX Track window — Open

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.17: L7-Q19, L7-Q30, L7-Q31), task 3b-2 of
  [`plans/l7-chain.md`](plans/l7-chain.md): the user sees on the map where each image would be before anything is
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
  7. **The view** shows all of the track as before (T682): the images never move it.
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
