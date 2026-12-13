# T555. ADR 0028 L2: the crate rawstride-map, Web Mercator, the view and tiles — Done

- **Why:** ADR 0028 step L2, §2.6, L2-Q1 and L2-Q6 (decided by the owner 2026-12-13, ADR 0028
  §4.5). The map's plain part gets a crate of its own without egui and without dependencies: the
  Web Mercator projection, a view that can be panned and zoomed without showing the world twice,
  and the addressing of 256-point tiles. Nothing uses the crate yet (L3). The chain: T555 → T556
  (the data format and the geometry) → T557 (the conversion tool and Natural Earth's data) → T558
  (the clusters and their measurement) → T559 (source A's shapes for a view); each Blocked until
  the one before is Done.
- **What the reviewer checked (2026-12-13):** every folder under `crates/` is a workspace member
  (`Cargo.toml`, `members = ["crates/*", …]`); internal crates are also listed under
  `[workspace.dependencies]`; `crates/rawstride-resample/Cargo.toml` is the pattern for a crate
  without dependencies (the `*.workspace = true` lines and `[lints] workspace = true`); unit tests
  live in `src/tests.rs` (`#[cfg(test)] mod tests;` in `lib.rs`).
- **Crates:** `rawstride-map` (new). **Files:** `crates/rawstride-map/Cargo.toml` (new),
  `crates/rawstride-map/src/lib.rs` (new), `crates/rawstride-map/src/projection.rs` (new),
  `crates/rawstride-map/src/tests.rs` (new), `Cargo.toml` (the root: one line, point 1),
  `Cargo.lock` (written by cargo), `docs/architecture.md` (point 6), `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Sonnet — one new crate, four code files, every function and test named, no design
  choice left.
- **What:**
  1. **The crate.** `crates/rawstride-map/Cargo.toml` as `rawstride-resample`'s, with
     `name = "rawstride-map"`, `description = "The map's plain part: Web Mercator, the view,
     tiles, clusters and the built-in background (ADR 0028)"`, **no `[dependencies]` and no
     `[dev-dependencies]`** (L2-Q5). In the root `Cargo.toml`, under `[workspace.dependencies]`
     after `rawstride-resample`: `rawstride-map = { path = "crates/rawstride-map" }`. No other
     crate depends on it.
  2. **The projection** in `projection.rs`, re-exported from `lib.rs`:
     ```rust
     pub const TILE_SIZE: f64 = 256.0;
     pub const MAX_LATITUDE: f64 = 85.051_128_779_806_59;
     pub const SOURCE_A_MAX_ZOOM: f64 = 12.0; // L2-Q6
     #[derive(Clone, Copy, Debug, PartialEq)] pub struct LatLon { pub lat: f64, pub lon: f64 }
     #[derive(Clone, Copy, Debug, PartialEq)] pub struct WorldPoint { pub x: f64, pub y: f64 }
     pub fn to_world(p: LatLon) -> Option<WorldPoint>
     pub fn to_lat_lon(w: WorldPoint) -> LatLon
     ```
     A `WorldPoint` is Web Mercator scaled to 0–1: `x` from 180° W (0) eastwards, `y` from the
     top (`MAX_LATITUDE` N, 0) southwards. `to_world` returns `None` for a value that is not
     finite, `|lat| > 90` or `|lon| > 180`; it clamps the latitude to ±`MAX_LATITUDE`;
     `x = (lon + 180)/360`, `y = (1 − ln(tan φ + 1/cos φ)/π)/2`, each then at most `1 − 1e-12`
     (so 180° E and the southern edge stay in the last tile). `to_lat_lon` is the inverse
     (`lat = atan(sinh(π(1 − 2y)))` in degrees), for any finite input; outside 0–1 the longitude
     is not wrapped and the latitude goes towards ±90.
  3. **The view** in `projection.rs`:
     ```rust
     #[derive(Clone, Copy, Debug, PartialEq)]
     pub struct MapView { pub centre: WorldPoint, pub zoom: f64, pub width: f64, pub height: f64, pub max_zoom: f64 }
     impl MapView {
         pub fn new(width: f64, height: f64, max_zoom: f64) -> Option<MapView>
         pub fn world_size(&self) -> f64                     // TILE_SIZE · 2^zoom, in points
         pub fn to_screen(&self, w: WorldPoint) -> [f64; 2]
         pub fn to_world_point(&self, screen: [f64; 2]) -> WorldPoint
         pub fn visible_world_rect(&self) -> (WorldPoint, WorldPoint) // min, max, clipped to 0–1
         pub fn set_size(&mut self, width: f64, height: f64)
         pub fn pan_by(&mut self, dx: f64, dy: f64)
         pub fn zoom_at(&mut self, zoom: f64, screen: [f64; 2])
         pub fn fit(&mut self, min: WorldPoint, max: WorldPoint, margin: f64)
     }
     ```
     - Screen coordinates are points with the origin at the view's top left:
       `sx = (w.x − centre.x)·world_size + width/2`, the same for `y` with `height`.
       `to_world_point` is the inverse (not clamped).
     - `new` returns `None` unless `width` and `height` are finite and above 0 and `max_zoom` is
       finite and within 0–22; it starts at zoom 0 with the centre (0.5, 0.5). `set_size`
       ignores a size that is not finite or not above 0.
     - `pan_by` moves the content with the pointer: a drag of (dx, dy) points moves the centre by
       (−dx, −dy)/world_size. `zoom_at` sets the zoom (clamped to 0–`max_zoom`, a value that is not
       finite ignored) so the world point under `screen` stays under it. `fit` sets the largest
       zoom (clamped to 0–`max_zoom`) at which the rectangle fits within the view less `margin`
       points on each side, centred on it; a rectangle of no size gives `max_zoom`; a view no
       larger than `2·margin` on an axis gives zoom 0. The clamp below wins over the margin near
       the world's edges.
     - **The world is shown once** (L2-Q6): after each of `set_size`, `pan_by`, `zoom_at` and
       `fit` the centre is clamped per axis: when `world_size` is at most the view's size on that
       axis, the centre is 0.5 on it; otherwise it is kept within
       `[half/world_size, 1 − half/world_size]`, `half` being half the view's size on that axis.
  4. **Tiles** in `projection.rs`:
     ```rust
     #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
     pub struct TileId { pub z: u8, pub x: u32, pub y: u32 }
     impl TileId { pub fn containing(w: WorldPoint, z: u8) -> Option<TileId> }
     pub fn tile_zoom(view: &MapView) -> u8
     pub fn tiles_in_view(view: &MapView, z: u8) -> Vec<(TileId, [f64; 4])>
     ```
     `tile_zoom` is `floor(zoom)` clamped to 0–`max_zoom`. `containing` gives the tile at zoom
     `z` (at most 30, else `None`) holding the point; the world is half-open, `[0, 1)` on each
     axis, so a point outside it (1.0 included) gives `None`. `tiles_in_view` gives every tile at
     zoom `z` whose screen rectangle `[min_x, min_y, max_x, max_y]` overlaps the view strictly
     (`max_x > 0 && min_x < width`, the same for `y`; a tile that only touches an edge is left
     out), never a tile outside `0..2^z` (no wrapping), ordered by the distance of the tile's
     centre from the view's centre, ties by `y`, then `x`. For `z` above 30 or above
     `tile_zoom(view) + 1` it returns an empty `Vec` (no list of millions of tiles).
  5. **No panic paths** (`AGENTS.md` §3): checked arithmetic or `f64` where an integer could
     overflow; no `unwrap`, `expect`, `panic!` or indexing in non-test code (arrays such as
     `[f64; 2]` are destructured, `let [sx, sy] = screen;`).
  6. **`docs/architecture.md`:** one row in the crate table after `rawstride-resample`:
     `rawstride-map` — the map's plain part without egui and without dependencies: Web Mercator,
     the view, tiles; later the clusters and the built-in background (ADR 0028 L2, L2-Q1).
- **Tests to add** (in `crates/rawstride-map/src/tests.rs`):
  - `to_world`: (0, 0) gives (0.5, 0.5); lon 90 gives x 0.75; lat 45 gives y 0.359 725 0 within
    1e-7 (`(1 − ln(1 + √2)/π)/2`); lat 90 gives y 0 (within 1e-12); lat −90 and lon 180 give
    y and x below 1 and above 1 − 1e-9; lon −180 gives x 0; `None` for NaN, infinity, lat 90.000 01 and lon
    −180.000 01.
  - The round trip `to_lat_lon(to_world(p))` within 1e-9° for a grid of points over
    lat −85…85 and lon −180…179.
  - `to_screen` and `to_world_point` are inverses within 1e-6 points at zooms 0, 3.5 and 12.
  - `zoom_at` in an 800×600 view keeps the world point under the pointer at (600, 200) within
    1e-6 points, from zoom 3 to 7.25 (away from the clamp); the zoom is clamped to 0–`max_zoom`;
    NaN ignored.
  - The world shown once: at zoom 0 in an 800×600 view the centre is (0.5, 0.5) after any
    `pan_by`; at zoom 5, `pan_by(-1e6, 0.0)` leaves the world's right edge exactly at the view's
    right edge (within 1e-6), and `pan_by(0.0, -1e6)` its bottom edge at the view's bottom.
  - `fit` in an 800×600 view with `max_zoom` 18 and margin 20, for two points near the world's
    middle (0.49, 0.495) and (0.51, 0.505): both end up inside the view at least 20 points from
    its edges, and at the zoom plus 0.01 they would not; one point gives `max_zoom`; a margin of
    400 gives zoom 0.
  - `new` and `set_size` refuse 0, negative and NaN sizes; `new` refuses `max_zoom` 23.
  - Tiles: zoom 0 in a 512×512 view gives the single tile (0, 0, 0) at [128, 128, 384, 384];
    at zoom 3.5 in a 1000×800 view centred on (0.3, 0.4) (set through `fit` and `zoom_at`),
    `tiles_in_view(view, 3)` gives exactly the tiles whose rectangles overlap the view strictly
    (checked against a loop over all 64, some of which are outside), sorted by distance; a tile
    touching the view's edge only is left out; at a view against the world's left edge no tile
    has a negative or too large `x`; `tiles_in_view(view, 30)` at zoom 0 is empty; `containing`
    at the boundary between two tiles gives the right-hand / lower one, `None` at x 1.0, and
    `None` for z 31.
- **Not in this task:** the data format and the geometry (T556); Natural Earth's data (T557);
  clusters (T558); the background's shapes (T559); egui and any use in `rawstride` (L3).
- **Rules:** `docs/tasks/README.md` rules 1–12; no dependency in the new crate; the only change
  to the root `Cargo.toml` is the line of point 1.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` and `git diff --stat` show only
  the files above (the new crate's files untracked).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Open | Added (ADR 0028 L2, L2-Q1, L2-Q6) |
| 2026-12-13 | Open | Cold read (the formulas and test values computed and right): `y` capped below 1 like `x`; `to_lat_lon` outside 0–1; `fit` clamped, a too-large margin gives zoom 0, the world clamp wins; tiles overlap strictly, the world half-open for `containing`, `tiles_in_view` empty above `tile_zoom + 1`; arrays destructured; the tile test moved to zoom 3.5 so some tiles fall outside; the pan, `zoom_at` and `fit` tests made exact. No chain review: the chain is one crate's plain part, with nothing across layers or running while the user works (`reviewing.md` §7.2) |
| 2026-12-13 | Ready for review | Added the dependency-free map crate and nine unit tests. All seven checks passed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 399af862efc981701d8e1e0b11c3f6a523bc0f74; Tested state: files 74af32018c5abc2cf71db7cf7ef8d574c150abe67b44edfff4bdc7859e047e24; Tested state: unchanged during the run. |
| 2026-12-13 | Done | Review: every point of What and every test of Tests to add is there and as specified; no panic paths (arrays destructured, `checked_shl`, float-to-integer casts only on values within 0–2^30); no dependencies, the root `Cargo.toml` changed by the one line. Small things, not sent back: the `docs/architecture.md` row was reworded by the agent and is set back to the task's text by the reviewer; `SOURCE_A_MAX_ZOOM` lacks its `// L2-Q6` comment; `pan_by` and `fit` ignore input that is not finite or a rectangle with min above max, beyond the task's text and harmless. The inventory's total went from 4338 to 4348 for nine new tests, matching the run (the earlier total was one short). Reviewer's `.\tools\check.ps1`: all seven checks OK, 4348 passed, 142 ignored, `rawstride-map` 9 passed, no warnings; Tested state as the agent's row. Leftovers: none. T556 set Open |
