# T618. ADR 0028 L-Q22: the Map view over 500,000 without work over every pin in each frame — Blocked: written again against the code before its cold read

- **Why:** T608 measured the Map view over 500,000 made-up images (450,000 with a position): it
  opens in 0.9 s (limit 1 s), but every drawn frame takes 250–340 ms, an idle one as long as a
  pan, and the map adds 203 MB to the working set. The owner chose (ADR 0028 L-Q22, 2026-12-19):
  the pins hold the image's place in the tab and its position, not a path (as L2-Q7: "only each
  image's id and position, about 12 MB for 500,000"), a frame where nothing changed does no work
  over every pin, and a click or right-click on clusters built before the tab's list or positions
  changed does nothing until they are built again. T617 gives the tab a value that changes with
  what the pins come from. Chain (ADR 0030 K9, after it): T602 → … → T613 → T623 → T617 → T618 (this
  task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/map_state.rs` (`MapPin`,
  `MapImages`, `map_images`, `cluster_files`), `crates/rawstride/src/map_clusters.rs`
  (`MapClusters::request`, `BuiltClusters`), `crates/rawstride/src/map_draw.rs` (`PinSelection`,
  `paint_pins`, `hit_pin`), `crates/rawstride/src/selection.rs` (`Selection`: a version of the
  marking), `crates/rawstride/src/main.rs` (`Loupe::draw_map`, `Loupe::map_menu`, and the map's
  tests), `crates/rawstride/src/lib.rs` (exports only), `docs/test-inventory.md`.
- **Model:** Opus — the cluster worker (a background thread and its generations), the map's
  per-frame state, and clicks that mark images a later command writes to.
- **What:** (find functions by name; line numbers move; the design is the agent's)
  1. **The pins without paths.** A pin holds its image's place in the tab's file list and its
     position, no `PathBuf`. The map, the built clusters and the cluster worker share one copy
     of the pins. The built clusters keep T617's value of the tab they were built from.
  2. **No work over every pin in a frame where nothing changed.** `Loupe::draw_map` builds the
     pins, compares them and asks the cluster worker only when T617's value changed or another
     tab is shown. Following the current image and `built.pins == images.pins` use places and
     T617's value, not paths.
  3. **The style without per-frame work.** The style of the drawn clusters (current, marked;
     `PinSelection`, also used by `hit_pin`) is worked out again only when the clusters, the
     marking or the current image changed, not in every frame: `PinSelection::from_tab` and
     `ClusterIndex::members` (`rawstride-map`, which collects every member) are not called for
     every drawn cluster in every frame. `Selection` gets a version that changes with the marked
     images and the anchor; where the marking is replaced whole (`Selection::default()`), the
     list is too, so T617's value and the version together tell the change. `Selection`'s
     equality leaves the version out, so the existing tests comparing selections pass unchanged.
     A cluster's style is worked out once per build, marking and current image and kept; a pan
     or zoom frame that brings clusters into view works out only theirs (`ClusterIndex::members`
     of a large cluster may still cost a pass over its members then; `rawstride-map` is not
     changed, and the measurement shows what it costs).
  4. **What protects the user's files (owner, 2026-12-19).** The built clusters also know which
     tab they were built for, by a value that changes whenever the map's clusters are cleared
     (`clear_map_clusters`: another tab, a tab closed, the map left), so two tabs whose T617
     values happen to be equal are never taken for each other. `draw_map` takes the built
     clusters before it asks for new ones, and keeps the T617 value of the build that the frame
     drew and a click uses. When that build is for another tab, or its T617 value differs from
     the tab's now, a click and a right-click on the
     map (`draw_map`'s click, `map_menu`, and so its Remove Position, which writes to the images
     the right-click marked) do nothing: no image is marked, made current or opened, no menu
     opens. When the values are equal, a cluster's places are the tab's places now, and the
     click acts on them as today.
  5. Everything else the Map view does today stays: the position counts in the status line, the
     strip of images without a position, following the current image, the fitted view, the
     street map, a folder tab's map, the right-click menu.
  6. **The existing map tests (owner, 2026-12-19):** a test that builds `MapPin`, `MapImages` or
     `PinSelection` from paths, or reads a pin's path (for example from `map_images`), may be
     adapted to the new form, asserting the same; the report names each one and what changed
     in it. No other test is changed.
- **Tests to add:** (`docs/TESTING.md` §4.8 for what a test waits for)
  - The pins are not built again, and the cluster worker is not asked, in a frame where nothing
    changed, a pan frame, or after Ctrl+A; they are after a sort that changes the order (name
    ascending to descending; the same order again changes nothing) and after a position written.
    The test reads a count the code keeps for this, added for the test.
  - In a folder tab sorted by name ascending: the sort turned to descending, and a click on a
    cluster in the first frame drawn after it (menu commands run after the drawing) marks
    nothing, and a right-click opens no menu; the test checks by the kept T617 value that the
    frame used the build from before the sort. After the test has waited for the new clusters
    (`MapClusters::building` false and the kept value equal to the tab's), the same click marks
    the cluster's images in their new places.
  - Two folder tabs with the map open in the first: the first closed, and a click on the map in
    the first frame of the tab now shown marks nothing in it.
  - The style of a cluster holding the current or a marked image is unchanged, and follows
    Ctrl+A and a click on another image in the next frame (the existing style tests may cover
    the first; the report says which).
- **Measurement:** run `timing_of_the_map_view_with_500000_positions` (T608) by hand as T608 point
  3 says, and put the printed lines and the conditions in the log row (`docs/TESTING.md` §4.6).
  Against: opening at most 1 s (L-Q22); an idle and a pan frame at most 16 ms; what the map adds
  to memory against L2-Q7's estimate of about 12 MB. A limit missed is reported, not worked
  around; the owner chooses.
- **Not in this task:** the catalog tab's own memory (T608, accepted); the strip with "only images
  without a position" (`strip_list`, `images_without_position`, a pass over the shown images
  per frame) and the per-frame callers of `FileList::paths()` outside the map
  (`TabValues::counts`, `value_counts`, `iptc_chunk`, `CaptureTimes::read_count`,
  `Tab::refilter`): the measurement's report says if they keep the map over its limits.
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
