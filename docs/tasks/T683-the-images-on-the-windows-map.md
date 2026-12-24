# T683. L7: the images on the map in the Match GPX Track window — Blocked

- **Why:** ADR 0028 L7 (§2.4 with its sketch, §4.17: L7-Q19, L7-Q30, L7-Q31), task 3b-2 of
  [`plans/l7-chain.md`](plans/l7-chain.md): the user sees on the map where each image would be before anything is
  written. Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx.rs`, `src/match_gpx_map.rs`, `src/match_gpx_text.rs`,
  `src/match_gpx_window.rs`, `src/map_draw.rs`, `src/main.rs` (tests); `docs/glossary.md`, `docs/test-inventory.md`.
- **Looks like:** the Map view's pins (`paint_pins` in `map_draw.rs`): the same circles, ring, sizes, numbers and
  grouping (`ClusterIndex`), in its Plain and Current colours.
- **What:**
  1. **Which images:** exactly those of `MatchResult::to_write`, each at the position that would be written, over the line
     and under the map's buttons. None that is left out for any reason, and none of the tab's other pins.
  2. **Never an old pin:** the pins, the counts and the write button come from the same result in the same frame, also in the
     frame of a click, a typed zone or gap, an answer from the metadata read, and a file that comes or goes. So they are
     grouped in the frame itself and not by `MapClusters`, whose old pins stay until its thread answers.
  3. **Grouped again** only when an image to be written, its place or its colour has changed, not when the map is moved or
     zoomed or a frame is drawn. The list is compared without a copy in each frame.
  4. **While the window says "Calculating…"** the track stands without images. While images are read, those already read are
     there, as in the counts.
  5. **Yellow** (`MapPinStyle::Current`'s colours and size) for an image of L7-Q19, and for a pin with a number if any of its
     images is one; all others Plain. No blue, no outer ring: what is marked or current in the tab does not show here.
     `ImageToWrite` gets `in_clock_change`.
  6. **The line of the counts** (L7-Q31): "1 image was taken in the hour of a clock change: check it on the map
     (yellow)." and "{n} images were taken in the hour of a clock change: check them on the map (yellow)."
  7. **The view** shows all of the track as before (T682): the images never move it.
  8. **Input:** pins take none. A click on one does nothing, a drag that starts on one moves the map, the wheel zooms, and
     there is no hover text and no Tab stop.
- **Tests to add,** through the drawing (`reviewing.md` §6), with the pins' places worked out from the positions that
  `to_write` gives: one image, several apart, and several at one place with their number; none for each reason of
  `NotWritten`; the pins of the very frame in which the list, the zone, a box, the gap and the files change; none while calculating and those read so far while
  reading; the tab's own positions, marks and current image not seen; yellow alone, in a group, and gone when the zone chosen makes the
  image's time certain; both forms of the line; over the line and under the buttons; the view unchanged by the images; click, drag and wheel on a pin;
  grouped again only for point 3's reasons; an image at the 180th meridian and one beyond the map's latitudes at its edge.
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
