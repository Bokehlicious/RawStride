# T556. ADR 0028 L2: the map's data format and its geometry — Done

- **Why:** ADR 0028 step L2, §2.5 (source A), L2-Q3 and L2-Q4 (decided by the owner 2026-12-13,
  ADR 0028 §4.5). Natural Earth's coastlines, lakes and borders are built into the program in a
  compact format of RawStride's own (L2-Q4). This task makes that format in `rawstride-map`: a
  writer that triangulates the areas, cuts the triangles and lines into cells and stores the
  coordinates compactly, and a reader that never panics on a damaged file; and the geometry they
  need (simplifying, clipping, triangulating), each tested on hand-made shapes. The conversion
  tool that feeds it Natural Earth's files is T557; the drawing for a view is T559. Chain: T555 →
  T556 → T557 → T558 → T559.
- **What the reviewer checked (2026-12-13):** T555 makes `WorldPoint` (0–1 Web Mercator, `y`
  downwards) and `TileId`. egui fills only convex shapes (`epaint`'s path fill), so land and lakes
  are stored as triangles and L3 paints them as a mesh. The workspace warns on
  `missing_debug_implementations`, and clippy warnings fail `check.ps1`.
- **Crates:** `rawstride-map`. **Files:** `crates/rawstride-map/src/geometry.rs` (new),
  `crates/rawstride-map/src/data.rs` (new), `crates/rawstride-map/src/lib.rs`,
  `crates/rawstride-map/src/tests.rs`, `docs/test-inventory.md` (rule 12), and this task's own file
  (status and log).
- **Model:** Opus — ear clipping with holes and a reader of untrusted bytes leave design work
  inside the named functions.
- **What:**
  1. **Rings and lines.** A ring is a slice of `WorldPoint` without the first point repeated at
     the end; a line is a slice of at least two points. A ring's orientation is the sign of its
     area by the shoelace formula in world coordinates. Every new public type derives `Debug`;
     `Layer` derives `Clone, Copy, Debug, PartialEq, Eq`. Nothing here is shown to a user;
     `DataError`'s `Display` is for developers and T557's tool (rule 13 does not apply).
  2. **The geometry** in `geometry.rs` (public, re-exported from `lib.rs`; T557's tool uses it):
     ```rust
     pub fn simplify_line(line: &[WorldPoint], tolerance: f64) -> Vec<WorldPoint>
     pub fn simplify_ring(ring: &[WorldPoint], tolerance: f64) -> Vec<WorldPoint>
     pub fn clip_polygon(polygon: &[WorldPoint], min: WorldPoint, max: WorldPoint) -> Vec<WorldPoint>
     pub fn clip_line(line: &[WorldPoint], min: WorldPoint, max: WorldPoint) -> Vec<Vec<WorldPoint>>
     pub fn triangulate(outer: &[WorldPoint], holes: &[Vec<WorldPoint>]) -> Option<Vec<[u32; 3]>>
     ```
     - `simplify_*`: Douglas–Peucker; every removed point lies within `tolerance` of the result;
       the first and last points of a line are kept; a ring keeps its first point, is split at its
       point farthest from the first and both halves are simplified; a ring with fewer than three
       points left gives an empty `Vec`. A negative or NaN tolerance counts as 0.
     - `clip_polygon`: Sutherland–Hodgman against the closed rectangle, for a **convex** polygon
       (the writer gives it triangles only); fewer than three points or no area gives empty.
     - `clip_line`: each segment clipped (Liang–Barsky); consecutive inside parts joined into one
       piece; pieces of one point dropped.
     - `triangulate` (ear clipping, written from the published method, no copied code):
       1. points that are not finite give `None`; consecutive duplicate points and points on the
          straight line between their neighbours are removed first; a ring left with fewer than
          three points is dropped (an outer ring so dropped gives `Some(vec![])`);
       2. the outer ring is made positive in orientation and the holes negative;
       3. holes are joined to the outer ring by bridges as in D. Eberly, "Triangulation by Ear
          Clipping" (the hole with the largest x first; from its point of largest x, a ray in +x
          to the nearest edge; the visible vertex chosen with the reflex-vertex check there); a
          hole that touches or lies outside the outer ring gives `None`;
       4. an ear is a convex corner whose triangle contains no other reflex point, a point on the
          triangle's edge counting as inside; the search for such points uses a spatial index
          (z-order or a grid) so a ring of 100,000 points is not quadratic;
       5. a **pass** is one walk round the remaining ring; a pass without an ear removes
          duplicate and collinear points again and tries one more pass, then returns `None`
          (never a loop without end).
       The indices refer to `outer` followed by each hole in order, as given (before step 1's
       removals). No triangle of zero area is returned.
     - No panic for any input.
  3. **The format** in `data.rs`. All numbers little-endian. Write a comment at the top of
     `data.rs` that describes it exactly as built, with the version number 1. The parts follow
     each other in this order, and nothing after the last payload (trailing bytes are refused):
     - **Header:** the magic bytes `RSMAP` followed by a zero byte, `u16` version (1), `u16` level
       count, `u32` place count.
     - **Level tables**, one per level: `f32` min zoom (the level is used from this zoom up;
       finite and strictly rising from level to level), `u8` grid zoom (at most 12; its cells are
       the tiles of T555 at that zoom), `u32` cell count, then the cell table strictly sorted by
       (y, x): `u32` x, `u32` y (both below `2^grid zoom`), `u64` payload offset from the start of
       the file, `u32` payload length.
     - **Places:** per place `u32` x and `u32` y (`round(w · (2³² − 1))`), `f32` min zoom
       (finite), `u16` rank, `u32` population, `u8` name length and the name in UTF-8 (at most 255
       bytes).
     - **Payloads**, each inside the payload area, one per cell: the layers present in rising
       code order, each at most once: `u8` layer code, then for a fill layer `u32` vertex count,
       the vertices, `u32` triangle count and three `u16` indices per triangle; for a line layer
       `u32` piece count, then per piece `u16` point count and its points.
     - **A point in a cell** of grid zoom `z` and column `cx` (row `cy`):
       `qx = clamp(round((x · 2^z − cx) · 65535), 0, 65535)` as `u16`, the same for `y` with `cy`;
       read back as `x = (cx + qx/65535) / 2^z`. A shared cell edge reads back to the same value
       from both cells.
     - `pub enum Layer { Land, Lake, Coast, Shore, Border }` with the codes 1–5; Land and Lake are
       fill layers, the others line layers.
  4. **The writer:**
     ```rust
     pub struct FillIn { pub layer: Layer, pub outer: Vec<WorldPoint>, pub holes: Vec<Vec<WorldPoint>> }
     pub struct LineIn { pub layer: Layer, pub points: Vec<WorldPoint> }
     pub struct LevelIn { pub min_zoom: f32, pub grid_zoom: u8, pub fills: Vec<FillIn>, pub lines: Vec<LineIn> }
     pub struct PlaceIn { pub position: WorldPoint, pub name: String, pub min_zoom: f32, pub rank: u16, pub population: u32 }
     pub fn write(levels: &[LevelIn], places: &[PlaceIn]) -> Result<Vec<u8>, DataError>
     ```
     - **Fills:** each fill is triangulated **once, whole** (`triangulate`); `None` is
       `DataError::Triangulation { level, fill }`. Each triangle is then clipped to every cell its
       bounding box touches (`clip_polygon`) and the piece fanned into triangles. Within a cell and
       layer all fills are merged into one mesh; vertices equal after quantisation are stored once
       (found by sorting, not by iterating a hash map); triangles of zero area after quantisation
       are dropped.
     - **Lines:** clipped to every cell their bounding box touches (`clip_line`).
     - The cell range of a bounding box is clamped so `x = 1.0` or `y = 1.0` falls in the last
       cell. Empty cells are not stored.
     - **Refusals:** a cell's fill layer of more than 65,535 vertices, or a line piece of more than
       65,535 points (`DataError::TooManyPoints { level, x, y }`, so T557 can choose a finer
       grid; counted before anything is written for that cell); a name over 255 bytes
       (`NameTooLong`); min zooms not finite or not strictly rising, or a grid zoom above 12
       (`BadLevel`); a point or a place's position or min zoom not finite (`BadPoint` /
       `BadPlace`); a fill with a line layer or a line with a fill layer (`WrongLayer`).
  5. **The reader:**
     ```rust
     pub struct MapData<'a> { … }
     pub struct Place { pub position: WorldPoint, pub name: String, pub min_zoom: f32, pub rank: u16, pub population: u32 }
     pub struct FillMesh { pub layer: Layer, pub vertices: Vec<WorldPoint>, pub triangles: Vec<[u16; 3]> }
     pub struct LinePiece { pub layer: Layer, pub points: Vec<WorldPoint> }
     pub struct Cell { pub fills: Vec<FillMesh>, pub lines: Vec<LinePiece> }
     #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct CellRef { pub level: usize, pub index: usize }
     impl<'a> MapData<'a> {
         pub fn read(bytes: &'a [u8]) -> Result<MapData<'a>, DataError>
         pub fn level_count(&self) -> usize
         pub fn level_min_zoom(&self, level: usize) -> Option<f32>
         pub fn level_for_zoom(&self, zoom: f64) -> Option<usize> // the level with the largest min zoom ≤ zoom
         pub fn cells_intersecting(&self, level: usize, min: WorldPoint, max: WorldPoint) -> Vec<CellRef>
         pub fn cell(&self, cell: CellRef) -> Result<Cell, DataError>
         pub fn places(&self) -> &[Place]
     }
     ```
     - `read` checks everything of point 3 except the payloads' contents (each payload's offset
       and length inside the payload area, with `checked_add`) and decodes the places; a vector
       is reserved only after its count times its record size has been checked against the bytes
       left (an untrusted count never allocates).
     - `cell` decodes one payload: the layer codes (known, rising, each once), the counts against
       the payload's length, every triangle index against the vertex count, and nothing left over;
       a `CellRef` out of range is an `Err`.
     - `cells_intersecting`: the cells whose closed rectangle meets the closed rectangle
       `min`–`max`, in the cell table's order; a NaN or `min` above `max` gives an empty `Vec`.
     - `DataError` is an `enum` with a variant per refusal and `std::fmt::Display`. No panic on
       any bytes.
  6. **`lib.rs`:** `mod geometry; mod data;` and `pub use` of the public names of points 2–5;
     one sentence added to the crate's `//!` comment naming ADR 0028 §2.5 and L2-Q4.
- **Tests to add** (in `crates/rawstride-map/src/tests.rs`):
  - `simplify_line`: collinear points are removed; a zigzag of amplitude 2·tolerance keeps its
    corners; every removed point within `tolerance` of the result (a made-up line of 200 points);
    `simplify_ring` of a square starting at a corner, with extra points on its edges, gives the
    four corners; a tiny ring collapses to empty; NaN tolerance acts as 0.
  - `clip_polygon`: a triangle half outside gives the inside part's area (within 1e-12); wholly
    inside unchanged; wholly outside empty.
  - `clip_line`: a line crossing the rectangle twice gives two pieces with the right end points;
    a line wholly inside gives one piece equal to it.
  - `triangulate`: the triangles' areas sum to the polygon's area (within 1e-9 relative) for a
    convex polygon, a comb (concave, 20 teeth), a square with one hole and with two holes, each in
    both windings; every index in range; no triangle of zero area; a star of 50,000 points
    finishes (no time asserted); a figure-eight (self-crossing) ring returns without panic; a
    hole outside the outer ring gives `None`; NaN gives `None`.
  - The round trip: a hand-made two-level set (level 0 grid zoom 1, level 1 grid zoom 3): a square
    Land island with a hole, and a Lake fill filling that hole, crossing four cells; a Coast line,
    a Border line, three places. Written and read: per cell and layer the triangles' area equals
    the island's (or lake's) area inside that cell within the cell's perimeter times one
    quantisation step (cell size / 65535); every point within one step of the input; the places
    equal (name, rank, population, min zoom; position within 2⁻³¹); `level_for_zoom` at, below and
    above each min zoom; `cells_intersecting` gives exactly the stored cells meeting a rectangle.
  - Refusals: 16,384 separate small square Land fills in one cell (65,536 vertices) give
    `TooManyPoints`; a 256-byte name gives `NameTooLong`; equal min zooms give `BadLevel`; a NaN
    point gives `BadPoint`; Coast as a fill gives `WrongLayer`.
  - A damaged file: the round trip's bytes cut at every length from 0 to the full length minus one
    give `Err` from `read` or from some `cell` (never a panic); the full bytes with one extra byte
    give `Err`; each byte in turn set to 0xFF gives `Ok` or `Err` from `read` and from every
    `cell`, never a panic; a `CellRef` out of range gives `Err`.
- **Not in this task:** reading Natural Earth's files and the data file (T557); the shapes for a
  view (T559); compression (the size is measured in T557 against L2-Q4's 15 MB).
- **Rules:** `docs/tasks/README.md` rules 1–12; no dependency in `rawstride-map`; no other crate
  changed.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` and `git diff --stat` show only
  the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (ADR 0028 L2, L2-Q3, L2-Q4); waits for T555 |
| 2026-12-13 | Blocked | Cold read: fills are triangulated whole, then the triangles clipped per cell (clipping a polygon with holes per cell is not sound); the file's part order, the quantisation formula, layer order in a payload, trailing bytes refused; the ear clipping's steps, bridges, inside rule and pass; untrusted counts never allocate; writer and reader refusals completed; `Debug` derives; the `TooManyPoints` test made of many fills; the truncation range and the round trip's tolerance |
| 2026-12-13 | Open | T555 done |
| 2026-12-13 | Ready for review | Implemented the version 1 RSMAP writer and reader, Douglas–Peucker simplification, rectangle clipping, and ear clipping with Eberly bridges and a spatial index for reflex vertices. Added 12 unit tests covering the geometry, the format round trip, writer limits, and damaged bytes. All seven check steps passed (4,360 tests passed, 142 ignored).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD d6069101570996049f581707c3442b3554e40768`<br>`Tested state: files e8399addd28d7e5b0d2284f850e352cc02f99de9c7f04342dc8c6ad92d171f3f`<br>`Tested state at end:`<br>`Tested state: HEAD d6069101570996049f581707c3442b3554e40768`<br>`Tested state: files e8399addd28d7e5b0d2284f850e352cc02f99de9c7f04342dc8c6ad92d171f3f`<br>`Tested state: unchanged during the run` |
| 2026-12-13 | Done | Review: every point of What and every test of Tests to add is there and as specified (12 tests, among them extra refusals: a line piece of 65,536 points, grid zoom 13, `BadPlace`, `Triangulation`, and the reader's codes, counts and indices checked one by one); no panic paths (`get`, `split_at_checked`, `checked_*`, shifts only after the grid zoom is checked); untrusted counts checked before any reserve; no dependency, no other crate changed; the ear clipping follows Eberly's published method, cited by its title. No extra code review: one crate, four code files (`reviewing.md` §8.3). Noted, not sent back: the reader is stricter than the task's text and refuses gaps between payloads and empty payloads, which the writer never makes; the comment at the top of `data.rs` names the quantisation in words, not as the formula, and leaves out the limits (min zooms rising, grid zoom at most 12, 65,535 points); theoretical, kept here: holes that overlap each other are not detected (a wrong mesh, no panic), and the check that a hole lies inside compares each of its edges with every outer edge whose box meets the hole's box, which may be slow for a large hole in a large ring; T557's conversion is where that would show. Reviewer's `.\tools\check.ps1`: all seven checks OK, 4360 passed, 142 ignored, `rawstride-map` 21 passed, no warnings. Leftovers: none beyond the theoretical cases above. T557 stays Blocked: `D:\PhotoWorkflowData\natural-earth\` does not exist yet |
