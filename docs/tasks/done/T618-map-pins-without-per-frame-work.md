# T618. ADR 0028 L-Q22: the Map view over 500,000 without work over every pin in each frame — Done

- **Why:** T608 measured the Map view over 500,000 made-up images (450,000 with a position): it
  opens in 0.9 s (limit 1 s), but every drawn frame takes 250–340 ms, an idle one as long as a
  pan, and the map adds 203 MB to the working set. The owner chose (ADR 0028 L-Q22, 2026-12-19):
  the map holds each image's place in the tab and its position, not its path (as L2-Q7, about
  12 MB for 500,000), and a frame where nothing changed does no work over every pin. T617 gave
  each tab a value that changes with everything the pins come from (`Tab::change_value`). Step
  K9b: T617 → T618 (this task) → …
- **What the user notices:** the Map view over a large catalog tab stays smooth when idle, panned
  or zoomed. Right after the shown images, their order or a position changed, a click or
  right-click on the map does nothing until the clusters are built again in the background (under
  1 s at 500,000): a right-click then opens no menu at all, on a pin or off one, and a double-click
  opens an image only when its first click was let through (owner, 2026-12-20). Everything else the Map view does stays: the counts in the status line, the
  strip, following the current image, the fitted view, the street map, the right-click menu,
  placing an image and dragging images onto the map.
- **What must never happen to the user's files:** a click or right-click marking, opening or
  making current another image than the ones the clusters under the pointer were built from. The
  map's right-click menu (Remove Position among others) writes to the images the right-click
  marked. So a click or right-click on clusters built before the tab's T617 value changed, or
  built for another tab, does nothing: no image marked, made current or opened, no menu. Two tabs
  can give equal T617 values, so the clusters are dropped, and a build asked for before is never
  used, whenever the shown tab changes or closes and when the map is hidden, as today; every one
  of these stays.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/map_state.rs`, `map_clusters.rs`,
  `map_draw.rs`, `selection.rs`, `main.rs` (the map's drawing and menu, and tests), `lib.rs`
  (exports only), `docs/test-inventory.md`.
- **Model:** Opus — the clusters are built on a background thread, and a click marks images that
  a later command writes to.
- **What:** (the design is the agent's)
  1. The map, the built clusters and the background build share one copy of the pins; a pin is
     an image's place in the tab and its position, without a path.
  2. In a frame where the tab's T617 value and the shown tab are the same as in the frame before,
     nothing runs over every pin or every shown image to make the pins: no new list of pins, no
     comparison of all pins, no new build asked for. The fitted view, the status line's counts
     and whether the drawn clusters are the tab's are kept with the pins, not worked out again
     over them; following the current image finds its pin by its place.
  3. How a drawn cluster looks (holding the current or a marked image) is worked out again only
     when the clusters, the marking or the current image changed; a pan or zoom works out only
     the clusters it brings into view. The marking gets a value that changes with it, also where the whole marking is
     replaced, left out
     of its comparisons so the existing tests comparing markings pass unchanged. `rawstride-map`
     is not changed; a large cluster coming into view may still cost a pass over its members.
  4. The guard under "What must never happen", with the tab's value as it is when the click is
     handled, after anything earlier in the same frame (a drag or a placed image) changed it.
     When it lets a click through, the cluster's places are the tab's places now and the click
     acts as today.
  5. Existing map tests that build pins or the cluster's look from paths, or read a pin's path,
     may be adapted to the new form if they assert the same (owner, 2026-12-19); the report names
     each one and what changed. Also (owner, 2026-12-20): `cluster_files_match_paths_in_the_new_display_order`
     (`map_state.rs`), which shows clusters built for an earlier list still acting, is replaced by a
     test showing that a click on them does nothing; an existing map test that clicks on the map
     may first wait until the clusters are built for the tab as it is now, asserting the same. No
     other test is changed.
- **Tests to add:** through the key, the menu or the drawing; what a test waits for as
  `docs/TESTING.md` §4.8 says.
  - No pins made and no build asked for in a frame where nothing changed, a pan frame, or after
    Ctrl+A; both after a sort to another order and after a position written; a sort to the same
    order changes nothing. The test reads a count the code keeps for this.
  - A folder tab sorted by name ascending is turned to descending; a click on a cluster, its
    move, press and release all events of the frame right after the sort's command ran, marks
    nothing, and a right-click the same way opens no menu (the test shows that this frame drew
    the build from before the sort). After the test has waited for the new build, the same click
    marks the cluster's images in their new places. A right-click off every pin in that first
    frame opens no menu either, and a double-click whose first click was refused opens no image.
  - Two folder tabs, both with the map shown; the first is closed, and a click on the map, all
    its events in the frame where the close takes effect, marks nothing in the tab now shown.
  - A cluster's look follows Ctrl+A and a click on another image in the next frame (existing
    tests may cover part; the report says which).
- **Measurement:** run `timing_of_the_map_view_with_500000_positions` (T608) by hand as T608's
  point 3 says, with the printed lines and the conditions in the log row (`docs/TESTING.md`
  §4.6). Against: opening at most 1 s; an idle and a pan frame at most 16 ms; what the map adds
  to memory against L2-Q7's estimate of about 12 MB. A limit missed is reported, not worked
  around; the owner chooses.
- **Not in this task:** the catalog tab's own memory (T608, accepted); other per-frame passes over
  the shown images (the strip of images without a position, the filter's and capture times'
  counts): the measurement's report says if they keep the map over its limits.
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.6 and §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Written from T617's first cold read (T617's log); waits for T617 |
| 2026-12-19 | Blocked | Cold read 1 found that no identity survives a sort, so "acts on exactly the images they were built from" could not be met without one; an identity task (T619) was written, and its cold read found it would need the owner's choices for every kind of list change. Owner, 2026-12-19: T619 struck; a click or right-click on clusters built before the list changed does nothing until they are built again (ADR 0028 L-Q22); tests reading a pin's path may be adapted too. Written again from the start (reviewing.md §12 point 4), with cold read 1's other findings: the style's per-frame work (`PinSelection::from_tab`, `ClusterIndex::members`) and a marking version; the strip under Not in this task. The changed points checked against the code by the reviewer (§12 point 5) |
| 2026-12-19 | Blocked | From the cold read started before the rewrite (its findings that still hold): the built clusters also carry which tab they were built for (`clear_map_clusters`), since two tabs' T617 values can be equal and a click could otherwise mark another tab's images; `draw_map` takes the built clusters before it asks for new ones and keeps the build's value; the tests sort to another order and click in the first frame after it, and a test for a closed tab; a large cluster's members may still cost a pass when it comes into view (`rawstride-map` not changed). Not read again (§12 point 4)
| 2026-12-20 | Blocked | T617 done (`Tab::change_value`, `tabs.rs`); this file is written again against the code before its cold read (K9b's row in `plans/`, `reviewing.md` §12) |
| 2026-12-20 | Blocked | Written again against the code (`reviewing.md` §12), without function names. Cold read (one): fixed in the text: the stale-click tests give the move, press and release in one frame (the frame right after the sort's command, and the frame where the close takes effect), since a small list's build can answer between frames; both tabs show the map in the close test; the guard reads the tab's value when the click is handled (a drag or a placed image earlier in the frame changes it); the fitted view, the counts and the "drawn clusters are the tab's" check are kept with the pins; following the current image by its place; the marking's value also where the whole marking is replaced; no tab id is needed, since every change or close of the shown tab and hiding the map already drop the clusters and any build asked for before (read in `main.rs`: `load_activated_tab`, `load_active_tab`, the map toggle; `map_clusters.rs` `clear`), which must stay. Needs the owner: a right-click on stale clusters (today a right-click before any build counts as off a pin and opens Set Position for Marked, `main.rs` `map_menu`); a double-click whose first click was refused (the second click can open the old current image, `main.rs` `draw_map`); the existing test `cluster_files_match_paths_in_the_new_display_order` (`map_state.rs`) asserts that stale clusters still act, and existing map tests that click right after a pin appears may be refused if a read renews the value in between |
| 2026-12-20 | Open | Owner, 2026-12-20, all three as proposed (ADR 0028 L-Q22): while the clusters are built again a right-click opens no menu at all and a double-click opens an image only when its first click was let through; the stale-cluster test in `map_state.rs` is replaced and existing map tests may wait for the current build. Written into What the user notices, What point 5 and the tests; set Open |
| 2026-12-20 | Ready for review | Shared file indexes and points, cached fit, counts and styles, selection stamps and click guards. Four new drawing tests, the stale-list test replaced and path fixtures adapted. Five existing Set Position tests missed the menu on the first run. The tests now wait for the current build before that right-click. Ordinary check all OK, 4877 passed, 153 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1c525185875e4a5e43f6aee0561913b631639d3d<br>Tested state: files 3546d6021e32845aac7714eee0b11fe8f10fbfe693a6cdb3830f2283e2557a00<br>Tested state at end:<br>Tested state: HEAD 1c525185875e4a5e43f6aee0561913b631639d3d<br>Tested state: files 3546d6021e32845aac7714eee0b11fe8f10fbfe693a6cdb3830f2283e2557a00<br>Tested state: unchanged during the run<br>Manual `cargo test --workspace --release -- --ignored --nocapture timing_of_the_map_view_with_500000_positions` passed on Intel Core i7-9700K @ 3.60 GHz (8 threads), 32 GB RAM, Windows 11 Home 10.0.26300, release. Five fresh windows from ToggleMap through the first frame counting 450,000 pins, five samples per frame type in the last window. All openings within 1 s and all sampled frames within 16 ms including the remaining strip and count work. The working set increase of 36.7 MB exceeds L2-Q7's estimate of about 12 MB for pins. It includes more than pin storage. Left for the owner.<br>Window 1: 500000 made-up images written in 39.5 s<br>Window 1: opening the map 528.4 ms in 13 frames<br>Window 2: 500000 made-up images written in 39.3 s<br>Window 2: opening the map 595.5 ms in 13 frames<br>Window 3: 500000 made-up images written in 39.2 s<br>Window 3: opening the map 587.8 ms in 13 frames<br>Window 4: 500000 made-up images written in 39.4 s<br>Window 4: opening the map 598.9 ms in 13 frames<br>Window 5: 500000 made-up images written in 40.1 s<br>Window 5: opening the map 518.8 ms in 13 frames<br>Map view, 500,000 made-up images in 5,000 folders on a volume not connected (450,000 with a position in 50 places, 50,000 without), window 1000×700 points, pixels_per_point 1; a drawn frame is draw_frame and tessellation, without the GPU<br>Opening the map until 450,000 in clusters, 5 fresh windows: 528.4 ms, 595.5 ms, 587.8 ms, 598.9 ms, 518.8 ms; slowest 598.9 ms (frames: [13, 13, 13, 13, 13]); median 587.8 ms (limit 1000.0 ms): within the limit<br>Frame with nothing changed: 14.0 ms, 13.7 ms, 14.1 ms, 14.0 ms, 13.8 ms; slowest 14.1 ms<br>Pan frame of 50 points at the fitted zoom: 14.2 ms, 14.3 ms, 14.4 ms, 14.2 ms, 14.1 ms; slowest 14.4 ms<br>Pan frame of 50 points at zoom 10: 13.6 ms, 14.0 ms, 13.3 ms, 13.5 ms, 13.2 ms; slowest 14.0 ms<br>Last window, after open_kind and before ToggleMap: working set 220618752 bytes (210.4 MB), peak 386969600 bytes (369.0 MB)<br>Last window, with the map open and its clusters drawn: working set 259096576 bytes (247.1 MB), peak 386969600 bytes (369.0 MB)<br>What the map adds to the working set: 38477824 bytes (36.7 MB) |
| 2026-12-20 | Done | Reviewed: the guard reads the tab's value when the click is handled (`draw_map`, `map_menu`), a double-click needs its first click let through, the pins and fitted view are kept with the tab's value, the cluster styles are kept per build and marking stamp; `visible` is ascending (`refilter`), so the binary searches hold. Reviewer's `check.ps1` all OK, 4877 passed, 153 ignored, 0 failed, no clippy warnings, same tested state as the agent's run; the ignored tests not run again (the measurement is the agent's). Tests adapted (point 5): the fixtures building pins from paths in `map_clusters.rs`, `map_state.rs` and `map_draw.rs`; `cluster_files_match_paths_in_the_new_display_order` replaced by `a_click_on_clusters_from_an_earlier_list_does_nothing`; `set_position_at` and the greyed Set Position test wait for the current build; the main.rs test reading a pin's path reads its place. The colour test covers Ctrl+A and a click (new). Owner, 2026-12-20, approved as is: the 36.7 MB (ADR 0028 L-Q22) and an open map menu closed while the clusters are built again (`known-limits-accepted.md`, The Map view). Left: for the under 1 s of a rebuild the old clusters may be drawn with the new marking's colours (looks only; stays here) |
