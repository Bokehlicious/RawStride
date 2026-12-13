# T558. ADR 0028 L2: the map's clusters and their measurement — Done

- **Why:** ADR 0028 step L2, §2.2 (numbered clusters), L-Q22, L2-Q7 and L2-Q8 (decided by the
  owner 2026-12-13, ADR 0028 §4.4 and §4.5). Images close together on the map are shown as one
  numbered cluster. The clusters are worked out in advance per zoom level, once, when the
  positions have been read; a pan or a zoom only reads from that index, within 50 ms for 500,000
  positions, and the build takes at most 2 s. This task makes the index in `rawstride-map` and
  measures it; the background thread that builds it and the pins on the map are L3. Chain:
  T555 → T556 → T557 → T558 → T559.
- **What the reviewer checked (2026-12-13):** T555 makes `WorldPoint` (0–1 Web Mercator) and
  `TileId`; `tools/check.ps1` skips time measurements in the ignored run by name
  (`$skippedIgnoredTests`), and `docs/TESTING.md` §5 says they are run by hand with
  `cargo test --workspace --release -- --ignored --nocapture <name>`.
- **Crates:** `rawstride-map`. **Files:** `crates/rawstride-map/src/cluster.rs` (new),
  `crates/rawstride-map/src/lib.rs`, `crates/rawstride-map/src/tests.rs`, `tools/check.ps1` (the
  skipped list, point 6), `docs/test-inventory.md` (rule 12), and this task's own file (status and
  log).
- **Model:** Opus — a performance limit decided by the owner and a data structure whose layout
  is left to the task.
- **What:**
  1. **The interface** in `cluster.rs`, re-exported from `lib.rs`:
     ```rust
     pub const CLUSTER_RADIUS: f64 = 40.0;   // points on the screen
     pub const CLUSTER_MAX_ZOOM: u8 = 16;    // above it only identical positions are grouped
     #[derive(Clone, Copy, Debug, PartialEq, Eq)] pub struct ClusterKey { /* level and index */ }
     #[derive(Clone, Copy, Debug, PartialEq)] pub struct ClusterItem { pub position: WorldPoint, pub count: u32, pub key: ClusterKey }
     pub struct ClusterIndex { … }
     impl ClusterIndex {
         pub fn build(positions: &[WorldPoint], stop: &dyn Fn() -> bool) -> Option<ClusterIndex>
         pub fn len(&self) -> usize                     // positions in the index
         pub fn query(&self, zoom: f64, min: WorldPoint, max: WorldPoint) -> Vec<ClusterItem>
         pub fn members(&self, key: ClusterKey) -> Vec<u32>
         pub fn memory_bytes(&self) -> usize
     }
     ```
     A position's number is its index in `positions` (`u32`; more than `u32::MAX` positions gives
     `None`). A position that is not finite or outside 0–1 is left out (not counted in `len`).
     `stop` is called at least once per level and between chunks of at most 65,536 positions;
     when it returns `true`, `build` returns `None` at once (L3 stops a build for a tab that has
     changed).
  2. **The levels** (L2-Q7):
     - **The base** (level 17 in a `ClusterKey`): positions exactly equal (`x == x'` and
       `y == y'` as `f64`) are one item, also at the largest zoom. The base items are ordered by
       the smallest position number in each.
     - **Levels 16 down to 0:** level `z` is made from level `z + 1` (level 16 from the base). The
       items of the level above are taken in their order there; an item not yet taken (the seed)
       becomes a cluster with every untaken item whose Euclidean distance from the **seed's**
       position is at most (`<=`) `CLUSTER_RADIUS` points at zoom `z`
       (`r = CLUSTER_RADIUS / (256 · 2^z)` in world units), found in the 3 × 3 cells around the
       seed in a grid of cell size `r`; no wrapping at 180°. The cluster's position is the mean of
       its items weighted by their counts, summed in `f64` in the items' order and divided once at
       the end; its count is the sum. An item with no neighbour is carried to level `z` alone.
       The clusters of level `z` are ordered as their seeds were taken.
     - Each level keeps, per item, its position, count and the items of the level above it was
       made from, so `members` can go down to the positions. The layout is the task's choice, with
       two rules: **no `HashMap` or `HashSet` is iterated** (their order differs between runs);
       grids are sorted `Vec`s of `(cell key, index)`, so a grid of zoom 16 (65,536² cells of 256
       points) stays sparse. `memory_bytes` is the sum of the `Vec`s' capacities times their
       element sizes.
     - `stop` is called at least once also for an empty input.
  3. **`query`:** below zoom 17 the level is `floor(zoom)` clamped to 0–16 (a negative zoom reads
     level 0); from zoom 17 up it is the base, whose query grid uses zoom 17. It returns the items
     of that level whose position lies within `min`–`max` (inclusive), through a grid per level
     (cells of 256 points at that zoom, built in `build`), in a fixed order (by cell, then index).
     A zoom that is not finite, or `min` above `max` on either axis, gives an empty `Vec`.
  4. **`members`:** the numbers of the positions under a key, sorted ascending; an unknown key
     gives an empty `Vec`.
  5. **No panic paths** (`AGENTS.md` §3); no threads in this task (L3 calls `build` on its own
     thread).
  6. **The measurement** (L-Q22, L2-Q8), an `#[ignore]` test `timing_of_map_clusters_500000` in
     `tests.rs`:
     - 500,000 made-up positions from SplitMix64 with the seed `0x5EED` (written in the test, no
       dependency), converted with `to_world`, in this order: 300 places uniform within lat 35–70,
       lon −10–30; then 450,000 positions (90 %), each around a place chosen uniformly, offset in
       lat and lon by the sum of three uniform values within ±0.02/3° (so at most ±0.02°, about
       ±2 km); then 10,000 (2 %), each a copy of a uniformly chosen earlier position; then 40,000
       (8 %) uniform within lat −60–70, lon −180–180.
     - It prints: the time of `build` (the slowest of three; limit 2 s); `memory_bytes`; and the
       time of each of these reads, each the slowest of five: the whole world at zooms 0, 2 and 4;
       a 1920×1080 view centred on the place with the most positions, at zooms 6, 10, 13, 16, 17
       and 19 (the rectangle is the centre ± (960, 540)/(256 · 2^z), clipped to 0–1, no margin);
       and a pan of 20 steps of 200 points eastwards from that place at zoom 8 and at zoom 12, the
       slowest step. **Limit: 50 ms for every read** (L-Q22). The memory has no limit decided; the
       reviewer shows the number to the owner.
     - It asserts that at every level (`query(z, (0, 0), (1, 1))` for z 0–17) the items' counts sum
       to 500,000 and that `members` of one item at zoom 0 has as many numbers as its count; the
       times are printed, not asserted.
     - Run once by hand with
       `cargo test --workspace --release -- --ignored --nocapture timing_of_map_clusters` and put
       in the log row the printed lines, the PC's CPU, Windows' version, the profile (release),
       the number of runs and the seed (`docs/TESTING.md` §4.6). Add the name to
       `$skippedIgnoredTests` in `tools/check.ps1`. A time limit not met: report it and stop (the
       owner chooses, L2-Q8).
- **Tests to add** (in `crates/rawstride-map/src/tests.rs`):
  - Two positions 10 points apart at zoom 5 are one cluster of count 2 at zoom 5 and two items at
    zoom 8 (80 points apart); no test sits on the 40-point boundary; three identical positions are one item of count 3 at zoom
    19, and `members` gives their three numbers.
  - At every level (`query(z, (0, 0), (1, 1))` for z 0–17) the counts sum to `len` (a made-up
    set of 5,000 positions); each position's
    number appears in exactly one item's `members` per level.
  - The same input gives the same items and keys twice (determinism).
  - `query` returns only items within the rectangle, and all of them (checked against a scan of
    the level); a NaN zoom gives an empty `Vec`; zoom 16.5 reads level 16, 17.0 the base.
  - A NaN position and one at x 1.5 are left out; `len` counts the rest.
  - `stop` returning `true` from the start gives `None`; returning `true` after a few calls gives
    `None`.
  - An empty input gives an index with `len` 0 and empty reads.
  - The `#[ignore]` measurement of point 6.
- **Not in this task:** the background thread, cancelling by tab, pins and clicks (L3); reading
  positions from files or the catalog (L3); the background's shapes (T559).
- **Rules:** `docs/tasks/README.md` rules 1–12; no dependency in `rawstride-map`; no other crate
  changed; the `--release` run of point 6 is the owner's "optimised run" of L2-Q8.
- **Done when:** `.\tools\check.ps1` is all OK, point 6's numbers are in the log, and
  `git status` and `git diff --stat` show only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (ADR 0028 L2, L-Q22, L2-Q7, L2-Q8); waits for T557 |
| 2026-12-13 | Blocked | Cold read: the base's order and key level (17), the distance from the seed (`<=`), the weighted mean's summing, no iterated hash maps (sparse sorted grids); negative zoom and an empty rectangle in `query`; the made-up data fixed (SplitMix64, seed, 90/2/8 split, ±0.02° in all) and the reads' rectangles; the build timed as the slowest of three; the §4.6 record; memory printed, no limit decided (shown to the owner); tests kept off the 40-point boundary |
| 2026-12-13 | Open | T557 done |
| 2026-12-13 | Ready for review | Ordinary check all OK (4,380 passed, 143 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD b6ae088d0a578060c2646830e292f26cd14085f3`<br>`Tested state: files ddae8f2195873a60eccb8ce71753aa6d52e02549ecd7f275e1cac69891376983`<br>`Tested state at end:`<br>`Tested state: HEAD b6ae088d0a578060c2646830e292f26cd14085f3`<br>`Tested state: files ddae8f2195873a60eccb8ce71753aa6d52e02549ecd7f275e1cac69891376983`<br>`Tested state: unchanged during the run`<br>Release timing test passed on Intel Core i7-9700K at 3.60 GHz (8 logical processors), Windows 11 Home 26H2 build 26300.10251. Synthetic dataset of 500,000 positions from SplitMix64 seed `0x5EED`. One test run, reporting the slowest of three builds and five reads per rectangle or pan step, with 20 steps per pan zoom. Both time limits met.<br>`Build (slowest of 3): 394.752 ms`<br>`Index memory: 62204020 bytes`<br>`Whole world z0: 0.006 ms`<br>`Whole world z2: 0.008 ms`<br>`Whole world z4: 0.085 ms`<br>`1920×1080 view z6: 0.017 ms`<br>`1920×1080 view z10: 0.003 ms`<br>`1920×1080 view z13: 0.003 ms`<br>`1920×1080 view z16: 0.017 ms`<br>`1920×1080 view z17: 0.027 ms`<br>`1920×1080 view z19: 0.002 ms`<br>`20-step eastward pan z8 (slowest step): 0.007 ms`<br>`20-step eastward pan z12 (slowest step): 0.015 ms` |
| 2026-12-13 | Done | Review: the interface, the levels (seed distance `<=`, weighted mean in item order, base by first occurrence, `-0.0` equal to `0.0`), the sorted sparse grids (the one `HashMap` is only looked up, never iterated), `query`'s row skipping, `members` and the `stop` checks follow points 1–6; no panic paths; `is_empty` added beside `len` for clippy. Reviewer's `check.ps1` all OK (4,380 passed, 143 ignored, 0 failed; no clippy warnings). Times well within the limits (build 395 ms of 2 s, every read under 0.1 ms of 50 ms); the index's memory (62 MB for 500,000 positions, no limit decided) shown to the owner. No leftovers. |
