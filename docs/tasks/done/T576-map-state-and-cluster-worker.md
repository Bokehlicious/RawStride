# T576. ADR 0028 L3: the map's state, its clusters in the background and its texts — Done

- **Why:** ADR 0028 L3, L2-Q7 (the clusters are built outside the interface's thread), L3-Q2, L3-Q4,
  L3-Q5, L3-Q11, L3-Q12, L3-Q14 (§4.7; owner, 2026-12-14). This task makes the part of the Map view
  that needs no drawing: what a tab remembers, which images have pins, the counts, the thread that
  builds the clusters, and the texts. Nothing is seen on screen. Chain: T575 → T576 (this task) →
  T577 → T578 → T579 → T580.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/Cargo.toml`, `Cargo.lock`,
  `crates/rawstride/src/map_state.rs` (new), `crates/rawstride/src/map_clusters.rs` (new),
  `crates/rawstride/src/map_text.rs` (new), `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/lib.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — a background thread with cancellation.
- **What:** (find functions by name; line numbers move)
  1. **The dependency:** `rawstride-map.workspace = true` in `crates/rawstride/Cargo.toml`. It is the
     project's own crate (ADR 0028 L2-Q1); nothing else is added.
  2. **What a tab remembers** (`map_state.rs`):
     ```rust
     #[derive(Clone, Debug, Default, PartialEq)]
     pub struct TabMap {
         /// The tab shows the map instead of the contact sheet (L3-Q2).
         pub shown: bool,
         /// Where the user left the map; `None` while it follows all the pins.
         pub view: Option<KeptView>,
         /// "Show only images without a position" (§4.6 point 2).
         pub only_without: bool,
     }
     #[derive(Clone, Copy, Debug, PartialEq)]
     pub struct KeptView { pub centre: WorldPoint, pub zoom: f64 }
     ```
     `Tab` gets `pub map: TabMap`. `Tab::open` resets it to the default, as it sets
     `mode = ViewMode::Grid`; a reload (F5), a new query of a catalog tab and a relisting keep it (T577
     sets `view` to `None` at a changed search or filter in a catalog tab, L3-Q16).
     It is not saved in the settings (L3-Q2). `ViewMode` gets no new variant: the map is another
     look of `ViewMode::Grid`, so every key, command and target of the contact sheet acts there
     unchanged (L3-Q9), and leaving the preview returns to the map.
  3. **The pins** (`map_state.rs`):
     ```rust
     #[derive(Clone, Debug, PartialEq)]
     pub struct MapPin { pub path: PathBuf, pub point: WorldPoint }
     #[derive(Clone, Debug, Default, PartialEq)]
     pub struct MapImages { pub pins: Vec<MapPin>, pub without: usize, pub unreadable: usize, pub unknown: usize }
     pub fn map_images(tab: &Tab) -> MapImages
     pub fn images_without_position(tab: &Tab) -> Vec<usize>
     ```
     Both go over `tab.visible` in its order (L-Q15) with `tab.filter_values.position`. `At` whose
     `to_world` is `Some` is a pin, otherwise it counts as without. `images_without_position` gives
     the file indexes of exactly the images that `without` counts: not the unread ones and not the
     unreadable ones (L3-Q12).
  4. **The view** (`map_state.rs`):
     - `pub const FIT_MARGIN: f64 = 60.0;` and `pub const FIT_MAX_ZOOM: f64 = 10.0;`
     - `pub fn fitted_view(pins: &[MapPin], width: f64, height: f64) -> Option<MapView>`: a
       `MapView` with `SOURCE_A_MAX_ZOOM`, fitted to the pins' bounds with `FIT_MARGIN`; a zoom
       above `FIT_MAX_ZOOM` is lowered to it with the same centre, then clamped with `set_size`. No pins: the whole world
       (`MapView::new`). `None` only when `MapView::new` gives `None`.
     - `pub fn shown_view(map: &TabMap, pins: &[MapPin], width: f64, height: f64) ->
       Option<MapView>`: the kept view at this size (its centre and zoom set, then `set_size`, so
       the centre is clamped), else `fitted_view`.
     - `pub fn view_showing(view: MapView, point: WorldPoint) -> Option<MapView>` (L3-Q5): `None`
       when the point lies at least 30 points inside every edge of the view; otherwise the view with
       the point as its centre (through `pan_by`, so it is clamped), the zoom unchanged. `None` also
       when the clamped view equals the one given (the point is as far in as the world's edge allows).
     - So while a folder's positions are read the map follows all the pins found so far, until the
       user moves it or presses a zoom button; `view` is then kept. T577 also keeps the view when
       the last position has been read.
  5. **The clusters in the background** (`map_clusters.rs`), in the form of `catalog_thumbs.rs`'
     worker:
     ```rust
     #[derive(Debug)]
     pub struct BuiltClusters { pub pins: Vec<MapPin>, pub index: ClusterIndex }
     #[derive(Debug)]
     pub struct MapClusters { … }
     impl MapClusters {
         pub fn start(wake: Box<dyn Fn() + Send>) -> io::Result<Self>
         /// Builds for `pins` unless they are the last ones asked for. A build under way is stopped.
         pub fn request(&mut self, pins: Vec<MapPin>)
         /// Takes a finished answer, if any, and gives the newest clusters built.
         pub fn built(&mut self) -> Option<&BuiltClusters>
         /// Whether the last request has no answer yet.
         pub fn building(&self) -> bool
         /// Stops a build under way and forgets the clusters (the map is left, or another tab).
         pub fn clear(&mut self)
     }
     ```
     One thread with a channel; only the newest waiting request is built. `ClusterIndex::build`'s
     `stop` is an atomic generation compared with the request's. An answer of an older generation is
     dropped. `wake` is called after each answer is sent. Dropping `MapClusters` stops the build and
     joins the thread. The old clusters stay until the new ones are ready, so the map does not
     blink. `clear` also forgets the last request: `building()` is then false, `built()` is `None`,
     and the same pins asked for again are built. `ClusterIndex::build` leaves out no pin here (every point is inside 0–1), so a member's
     number is its index in `pins`.
  6. **The texts** (`map_text.rs`, English, each made by a function; `MapSwitch` is `#[derive(Clone,
     Copy, Debug, PartialEq, Eq)] pub enum MapSwitch { Sheet, Map }` there):
     | Function | Text |
     |---|---|
     | `map_switch_text(MapSwitch::Sheet / Map)` | `Contact Sheet` / `Map` |
     | `show_all_places_text()` | `Show All` |
     | `show_all_places_hover()` | `Show all places on the map` |
     | `zoom_in_text()` / `zoom_out_text()` | `+` / `−` |
     | `zoom_in_hover()` / `zoom_out_hover()` | `Zoom in` / `Zoom out` |
     | `no_positions_text()` | `No images with a position` |
     | `only_without_text()` | `Show only images without a position` |
     | `position_counts_text(with, without)` | `{with} with a position · {without} without` |
     | `reading_positions_text(done, total)` | `Reading positions {done} of {total} …` |
     | `has_position_text()` / `no_position_text()` | `Has a position` / `No position` |
     Unreadable images use the existing `unreadable_images_text`. The glossary gets the new texts
     in one or more rows naming ADR 0028 L3 and T576.
  7. `lib.rs` declares the three modules with `mod` and re-exports **every** `pub` item of them with
     `pub use`: `pub` in a private module without a re-export still gives a dead-code warning, and
     most of them are first used in T577–T579.
- **Tests to add:**
  - `map_state.rs`: pins, without, unreadable and unknown counted over `visible` only (a filtered-out
    image and a hidden export are in none of them); the order of the pins; a tab opened again resets
    `map`, a relisting keeps it; `fitted_view` with no pin, one pin (zoom 10) and two pins far apart
    (both at least `FIT_MARGIN` − 1 point from every edge); `shown_view` with a kept view at two
    sizes; `view_showing` inside, outside, and near the world's edge (`Some` first, `None` for the
    view that gave); the images of `images_without_position` are as many as `without`.
  - `map_clusters.rs`: an answer has the pins asked for and `members` names them; the same request
    twice builds once; a newer request replaces an older one (the last pins are the ones built);
    `clear` drops a late answer, and the same pins are built again after it; dropping it with a build under way returns. Wait with a deadline
    of 10 s, as the other worker tests do, never with a fixed sleep.
  - `map_text.rs`: every text.
- **Not in this task:** any drawing, key or menu item, and the read of the positions.
- **Rules:** `docs/tasks/README.md`. No dependency besides `rawstride-map`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3); waits for T575 |
| 2026-12-14 | Blocked | Cold read: every `pub` item re-exported (dead-code warnings); what `clear` forgets; `view_showing` at the world's edge; `Debug` on both structs; `MapSwitch` defined; the fitted view clamped |
| 2026-12-16 | Open | T575 done |
| 2026-12-16 | Ready for review | Added per-tab map state, visible positions and framing, the cancellable cluster worker, and the Map view texts. Fifteen tests added. All seven checks OK. Mode: ordinary; PW_TESTDATA: set; start: Tested state: HEAD 5a6d75058640671a6876ee904cb1db85d17240a6, Tested state: files 43c6e0f5d0ce4cdf16236c0d13d445e81ba875c17f443eb8a0500a2f734db6f0; end: Tested state: HEAD 5a6d75058640671a6876ee904cb1db85d17240a6, Tested state: files 43c6e0f5d0ce4cdf16236c0d13d445e81ba875c17f443eb8a0500a2f734db6f0; Tested state: unchanged during the run. |
| 2026-12-16 | Done | Review: all seven points and the tests as written; `rawstride-map` is the only dependency added, as the task allows. Extra code review (a fresh agent, approved by the owner; a background thread with cancellation): no bugs, no deviations. Notes, all theoretical and left here: `building()` stays true if `ClusterIndex::build` gives `None` without a stop (over `u32::MAX` pins) or the thread panics; no test has an answer arrive after `clear` or a newer request (the generation check in `built()`); the newest-request test would also pass without `try_iter().last()`; the drop test shows only that the drop returns; the pins are kept twice; `building()` turns false when `built()` collects the answer. `check.ps1` all OK: 4503 passed, 144 ignored, 0 failed, no clippy warnings. Leftovers: none. No change log line: nothing a user sees. T577 set Open. |
