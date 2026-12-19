# T617. ADR 0028 L-Q22: the Map view over 500,000 without work over every pin in each frame — Blocked: waits for T613

- **Why:** T608 measured the Map view over 500,000 made-up images (450,000 with a position): it
  opens in 0.9 s (limit 1 s), but every drawn frame takes 250–340 ms, an idle frame as long as a
  pan, and the map adds 203 MB to the working set. The owner chose a new task (ADR 0028 L-Q22,
  2026-12-19): the map holds each pin as the image's place in the tab and its position, not a
  path (L2-Q7: "only each image's id and position, about 12 MB for 500,000"), and a frame where
  nothing changed does no work over every pin. Chain (ADR 0030 K9, after it): T602 → … → T613 →
  T617 (this task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/map_state.rs` (`MapPin`,
  `map_images`, `cluster_files`), `crates/rawstride/src/map_clusters.rs` (`MapClusters::request`),
  `crates/rawstride/src/map_draw.rs` (`PinSelection`, `paint_pins`), `crates/rawstride/src/main.rs`
  (`Loupe::draw_map` and the map's tests), `crates/rawstride/src/lib.rs` (exports only),
  `docs/test-inventory.md`.
- **Model:** Opus — the cluster worker (a background thread and its generations) and the map's
  per-frame state.
- **What:** (find functions by name; line numbers move; the design is the agent's)
  1. **The pins without paths.** A pin names its image by its place in the tab's file list (or
     another value without a `PathBuf`) and its position. The map, the built clusters and the
     cluster worker share one copy of the pins, not one each.
  2. **No work over every pin in a frame where nothing changed.** `Loupe::draw_map` builds and
     compares the pins only when what they come from has changed: the tab's shown images (a
     filter, a sort, a reload, a catalog answer), a position read or written, or another tab. An
     idle frame and a pan frame do work in proportion to the clusters drawn, not to the pins.
     The style of a drawn cluster (current, marked) is found without hashing every member's
     path in every frame (`PinSelection`).
  3. **What protects the user's files.** A click on a cluster marks exactly the images whose
     pins it holds, also when the tab's list changed after the clusters were built (a sort, a
     filter, a catalog answer, a delete): an image is never marked, made current or acted on
     because another image took its place in the list. When the list changed and the clusters
     are not rebuilt yet, the click either uses the clusters of the current list or resolves
     each member to the image it was built from (`cluster_files` does this by path today).
  4. Everything the Map view does today stays: the position counts in the status line, the
     strip of images without a position, following the current image, the fitted view, the street
     map, a folder tab's map. The existing map tests pass unchanged.
- **Tests to add:**
  - The pins of a tab are not built again in a frame where nothing changed, and are built again
    after each of: a sort, a filter, a position written, a catalog answer (through the command or
    the drawing, `docs/TESTING.md` §4.8 for what a test waits for).
  - A click on a cluster after the tab was sorted again, before the clusters were rebuilt, marks
    the same images as before the sort (a folder tab and a catalog tab).
  - The style of a cluster holding the current or a marked image is unchanged (the existing
    style tests may cover it; the report says which).
- **Measurement:** run `timing_of_the_map_view_with_500000_positions` (T608) by hand as T608 point
  3 says, and put the printed lines and the conditions in the log row (`docs/TESTING.md` §4.6).
  The figures to report against: opening at most 1 s (L-Q22); an idle and a pan frame at most
  16 ms; a pan at most 50 ms in any case (L-Q22); what the map adds to memory against L2-Q7's
  estimate of about 12 MB. A limit missed is reported, not worked around; the owner chooses.
- **Not in this task:** the catalog tab's own memory (T608, accepted); the per-frame callers of
  `FileList::paths()` outside the map (`TabValues::counts`, `value_counts`, `iptc_chunk`,
  `CaptureTimes::read_count`, `Tab::refilter`), unless the measurement shows they keep the map
  over its limits, which the report then says.
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.6 and §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T608's review (owner, 2026-12-19, ADR 0028 L-Q22); waits for T613 |
| 2026-12-19 | Blocked | Cold read 1: to be written again before its second cold read. (1) Nothing tells `draw_map` cheaply that the shown list or the positions changed: a change counter touches `tabs.rs`, `browse.rs`, `tab_files.rs`, `filter_values.rs` and maybe `catalog_tab.rs`, not named, so the task is split (§6 size). (2) `Loupe::map_menu` also resolves cluster members (`cluster_files`, `PinSelection`) and its Remove Position writes to the marked files: point 3 must cover the right-click too. (3) A pin holding only an index goes stale after a sort, `remove`, `insert` or `retain`; something stable per build must name the image. (4) "The existing map tests pass unchanged" contradicts points 1–2: tests in `map_state.rs`, `map_clusters.rs`, `map_draw.rs` and `main.rs` build `MapPin` and `PinSelection` from paths. (5) "Not rebuilt in an idle frame" needs a counter the test can read; the click after a sort must land before `draw_map`'s new request, and "uses the clusters of the current list" marks nothing then. Questions to the owner: which map tests may be adapted, and what a click on stale clusters does
