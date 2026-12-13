# T559. ADR 0028 L2: source A's background as shapes for a view — Done

- **Why:** ADR 0028 step L2, §2.5 (source A), §2.6, L2-Q1, L2-Q3, L2-Q6 and L2-Q9 (decided by the
  owner 2026-12-13, ADR 0028 §4.5). The map's plain part works out, for one view, the shapes the
  Map view (L3) will paint: land and lakes as triangles, coastlines, lake shores and borders as
  lines, and place names placed so they do not cover each other. Nothing paints them yet; egui
  comes with L3 (L2-Q1). The last task of the chain T555 → T556 → T557 → T558 → T559.
- **What the reviewer checked (2026-12-13):** T555 makes `MapView` with `to_screen`,
  `visible_world_rect` and `zoom`; T556 makes `MapData`, `Layer`, `level_for_zoom`,
  `cells_intersecting`, `cell` and `places`; T557 makes the data file
  `crates/rawstride-map/data/natural-earth.rsmap` with three levels (min zoom 0, 4 and 8). Read
  their files under `docs/tasks/done/` only for those names if the code differs from this text;
  the code is what counts, and a difference that changes a point below is a reason to stop and ask.
- **Crates:** `rawstride-map`. **Files:** `crates/rawstride-map/src/background.rs` (new),
  `crates/rawstride-map/src/lib.rs`, `crates/rawstride-map/src/tests.rs`, `tools/check.ps1` (the
  list of skipped time measurements, point 7), `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Sonnet — one crate, four files, every function and test named, no design choice left.
- **What:**
  1. **The built-in data.** In `background.rs`:
     `pub fn built_in() -> Result<MapData<'static>, DataError>`, which reads
     `include_bytes!("../data/natural-earth.rsmap")` with T556's reader. It is read each time it
     is called (the caller keeps the result); no global state, no `LazyLock`.
  2. **The scene.** The types, all `#[derive(Clone, Debug, PartialEq)]`, coordinates in screen
     points of the view (origin at the view's top left, as `MapView::to_screen`), as `f32`:
     ```rust
     pub struct Scene { pub fills: Vec<SceneMesh>, pub lines: Vec<SceneLine>, pub labels: Vec<SceneLabel>, pub skipped_cells: usize }
     pub struct SceneMesh { pub layer: Layer, pub vertices: Vec<[f32; 2]>, pub indices: Vec<u32> }
     pub struct SceneLine { pub layer: Layer, pub points: Vec<[f32; 2]> }
     pub struct SceneLabel { pub name: String, pub point: [f32; 2], pub text_min: [f32; 2], pub text_size: [f32; 2] }
     pub fn scene(data: &MapData<'_>, view: &MapView, measure: &dyn Fn(&str) -> [f32; 2]) -> Scene
     ```
     `measure` gives a text's width and height in points; L3 passes egui's font measure, the tests
     a fixed width per character. `scene` never panics, on any data `MapData::read` accepted.
  3. **The level and the cells.** The level is `data.level_for_zoom(view.zoom)`; none gives an
     empty scene. The cells are those of that level intersecting `view.visible_world_rect()`. A
     cell whose `cell` call returns an error is left out and counted in `skipped_cells`.
  4. **Fills.** One `SceneMesh` per fill layer present, in the order Land, then Lake (lakes are
     painted over land). Each cell's triangles are appended to its layer's mesh, the indices offset
     by the vertices already there (`u32::try_from` and checked addition; on overflow the cell is
     skipped and counted in `skipped_cells`); every vertex is converted with `view.to_screen` and
     cast `as f32`. A layer with no triangles in the view gives no mesh.
  5. **Lines.** One `SceneLine` per polyline piece, in the order Shore, Coast, Border (borders on
     top), each layer's pieces in cell order. Points converted with `view.to_screen`; a point less
     than 0.5 points from the last point kept is dropped; the piece's last point always ends the
     line: if it was dropped, it replaces the last point kept, unless that is the first point,
     then it is appended. A piece with fewer than two points left is dropped.
  6. **Labels** (L2-Q9). The candidates are the places with `f64::from(min_zoom) <= view.zoom`
     whose point is inside the view (inclusive: `0 ≤ x ≤ width`, `0 ≤ y ≤ height`). They are taken
     in the order `rank` ascending (a smaller number first), then population descending, then name
     ascending. Each label's text box is `measure(name)` placed with its left edge 6 points right
     of the point and its middle at the point's height. A label is kept when its whole text box
     lies inside the view (inclusive) and, expanded by 2 points on every side, does not intersect
     any kept box expanded the same way; otherwise it is left out. The constants (6 and 2 points)
     are named `const`s with a comment.
  6a. **The tests' views:** a test makes its view with `MapView::new(width, height,
     SOURCE_A_MAX_ZOOM)`, then `zoom_at(zoom, [width/2, height/2])` and sets the centre with
     `fit(p, p, 0.0)` followed by `zoom_at` again, or any other way through T555's methods, so the
     clamp of the world shown once applies; never by writing `centre` directly. Every `measure` in
     the tests is 7 points per character wide and 12 high.
  7. **A time measurement**, an `#[ignore]` test `timing_of_map_background_scene` in `tests.rs`:
     with `built_in()`, a 1920×1080 view centred on Stockholm (59.3293, 18.0686) at zooms 2, 5, 9
     and 12, and on Europe's middle (50.0, 10.0) at zooms 4 and 7, it prints for each the time of
     `scene` (median of five calls), the number of vertices, line points and labels. It asserts
     only that each scene has a Land mesh. Run once by hand with
     `cargo test --workspace --release -- --ignored --nocapture timing_of_map_background_scene`
     and put the printed lines and the PC's CPU in the log row (no limit is decided; L3's hand
     check judges the drawing). Add its name to `$skippedIgnoredTests` in `tools/check.ps1`.
  8. **`lib.rs`:** `mod background;` and `pub use` of the names of point 2 and `built_in`; the
     module comment names this task's part (ADR 0028 §2.5, source A).
- **Tests to add** (in `crates/rawstride-map/src/tests.rs`):
  - `built_in()` reads: three levels (if T557 shipped another number of levels, stop and ask);
    at least 5,000 places; a place named "Stockholm" within 0.05° of 59.33, 18.07.
  - The level by zoom: hand-made data (T556's `write`) with levels of min zoom 0, 4 and 8, each
    holding one Land square of a different size around the same point; in an 800×600 view centred
    on it, the mesh's screen bounding box shows that zoom 3.9 uses the first level, 4.0 the second
    and 8.0 the third.
  - Stockholm (59.3293, 18.0686) at zoom 9 in an 800×600 view: a Land mesh, a Lake mesh
    (Mälaren) and Coast lines; every index smaller than its mesh's vertex count; a label
    "Stockholm".
  - Mid-Atlantic (30.0, −40.0) at zoom 8 in an 800×600 view: no Land mesh.
  - The labels at (0, 0) at zoom 2 in an 800×600 view: every text box inside the view; no two
    boxes, each expanded by 2 points, intersect.
  - Rank before population: hand-made data with two places 3 points apart at the view's zoom, the
    smaller `rank` number with the smaller population: only that one is kept.
  - The 0.5-point rule: hand-made data with one level whose grid zoom is the view's zoom minus 2,
    holding a line of 100 points 0.1 points apart on screen inside one cell: the scene's line has
    fewer points, and its first and last points equal (within 1e-4) `to_screen` of the first and
    last points `cell` decodes.
  - A broken cell: hand-made data with one level of grid zoom 0 (one cell); the test reads the
    cell's payload offset from the cell table at the byte positions of T556's format comment and
    sets the payload's first byte (the layer code) to 0: `skipped_cells == 1` and no panic.
  - The `#[ignore]` timing test of point 7.
- **Not in this task:** painting, colours and egui (L3); pins and clusters on the scene (L3);
  tiles from a file or the network (L8, L9); caching scenes between frames (L3 decides from point
  7's numbers).
- **Rules:** `docs/tasks/README.md` rules 1–12; no dependency in `rawstride-map`; no other crate
  changed; `docs/TESTING.md` is not changed (its §5 already says how time measurements are run).
- **Done when:** `.\tools\check.ps1` is all OK, point 7's timing is in the log, and
  `git status` and `git diff --stat` show only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (ADR 0028 L2, L2-Q1, L2-Q3, L2-Q6, L2-Q9); waits for T558 |
| 2026-12-13 | Blocked | Cold read: the API names match T555–T558; `f64`/`f32` casts named; the tests' views made through T555's methods (the clamp applies) with their centres and sizes; one `measure`; the level-by-zoom, 0.5-point and broken-cell tests made exact; the label rule's gap, inclusive bounds and the line's last point defined; index overflow skips the cell; "stop and ask" if T557 shipped another number of levels |
| 2026-12-13 | Open | T558 done |
| 2026-12-13 | Ready for review | Implemented source-A built-in loading and the background scene with mesh, line and label ordering and collision rules. Timing on Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz, median of five, 1920×1080: Stockholm z2 0.904 ms (6347 vertices, 8624 line points, 14 labels); Stockholm z5 4.587 ms (52290 vertices, 50266 line points, 50 labels); Stockholm z9 0.531 ms (4781 vertices, 4520 line points, 5 labels); Stockholm z12 0.124 ms (1752 vertices, 1729 line points, 1 label); Europe z4 12.941 ms (139167 vertices, 96968 line points, 78 labels); Europe z7 1.218 ms (9897 vertices, 13236 line points, 155 labels). |
| 2026-12-13 | Open | Review: sent back; `background.rs`'s points 1–8 are otherwise followed. Left: (1) `map_background_level_changes_at_zoom_boundaries` cannot fail: with squares 0.01, 0.03 and 0.01 wide it only asserts growing widths, which also hold if every zoom read the first level (38, 41 and 655 points); assert each width against the expected level's square (`2 · size · view.world_size()`, tolerance 1 point), so 3.9 shows the first level, 4.0 the second and 8.0 the third. (2) `map_background_rank_precedes_population`: the places are 0.001 apart, about 1 point at zoom 2; place them 3 points apart at the view's zoom, as the test's line says. (3) `map_background_counts_a_broken_cell` writes byte 43 as a fixed number; read the payload offset (u64) from the cell table at the position the format comment gives and set that byte to 0. (4) `scene` decodes every cell four times (once for fills, once per line layer); decode each cell once and collect the lines per layer in that pass, keeping the order of point 5. (5) The Ready-for-review row lacks the summary of `test-output.txt` and the `Mode`, `PW_TESTDATA` and `Tested state` lines (README rule 9); run `.\tools\check.ps1` again after the fixes and the timing of point 7 again after (4), and put both in the new row. |
| 2026-12-13 | Ready for review | Applied the review fixes for zoom widths, rank fixture spacing, payload offset decoding and single-pass cell reads with ordered lines. <br>**Workspace verification**<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state: HEAD 8586c1fc75faa006132fdbacbcfe2c441fb9eb51<br>Tested state: files 2a894aaae46596a52a5bde9536367850593a3ea61853e0fca45dd6217ba36ad3<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>commit message hooks: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>cargo doc --workspace --no-deps: OK<br>**Timing**<br>Mode: release timing (`cargo test --workspace --release -- --ignored --nocapture timing_of_map_background_scene`)<br>PW_TESTDATA: set (the timing reads the built-in Natural Earth data)<br>Tested state: HEAD 8586c1fc75faa006132fdbacbcfe2c441fb9eb51<br>Tested state: files 2a894aaae46596a52a5bde9536367850593a3ea61853e0fca45dd6217ba36ad3<br>Tested state matched before and after the timing. Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz, Windows build 26300, median of five scene calls per view. The timing test passed.<br>1920×1080 Stockholm (59.3293, 18.0686) z2: 0.624 ms, 6347 vertices, 8624 line points, 14 labels<br>1920×1080 Stockholm (59.3293, 18.0686) z5: 2.982 ms, 52290 vertices, 50266 line points, 50 labels<br>1920×1080 Stockholm (59.3293, 18.0686) z9: 0.271 ms, 4781 vertices, 4520 line points, 5 labels<br>1920×1080 Stockholm (59.3293, 18.0686) z12: 0.081 ms, 1752 vertices, 1729 line points, 1 labels<br>1920×1080 Europe (50.0000, 10.0000) z4: 8.273 ms, 139167 vertices, 96968 line points, 78 labels<br>1920×1080 Europe (50.0000, 10.0000) z7: 0.800 ms, 9897 vertices, 13236 line points, 155 labels |
| 2026-12-13 | Done | Second review: (1)–(5) fixed; the level test now fails on a wrong level (each width against its level's square, 1 point), the rank places are 3 points apart, the broken cell's payload offset is read from the cell table, each cell is decoded once (Europe z4 12.9 → 8.3 ms). Reviewer's `check.ps1` all OK (4,388 passed, 144 ignored, 0 failed; no clippy warnings). The reviewer set the inventory's total line (4,388 and 144), which the run left at T558's numbers. L2 has no hand check (L2-Q2); its row in `plans/` set done. No leftovers. |
