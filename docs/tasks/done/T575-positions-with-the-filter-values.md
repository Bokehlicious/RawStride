# T575. ADR 0028 L3: a tab knows its images' positions — Done

- **Why:** ADR 0028 L3, §2.7, L-Q11, L-Q19, L3-Q11–L3-Q13 (§4.6, §4.7; owner, 2026-12-14). The Map
  view needs each image's position. A folder tab already reads its images' metadata in the
  background for the filter (ADR 0022 S2): in chunks of ten, so a rating goes in between, with a
  retry, a fresh read after RawStride's own write and a count of unreadable images. The same read
  now also gives the position, so the map needs no read of its own. A catalog tab gets the
  positions with its hits and reads no file. Nothing new is seen on screen. The chain: T575 (this
  task) → T576 (the map's state and clusters) → T577 (the map drawn) → T578 (pins and the marking)
  → T579 (the filmstrip) → T580 (the measurement), each Blocked until the one before is Done.
- **Crates:** `rawstride-metadata`, `rawstride-catalog`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/filter_values.rs`, `crates/rawstride-metadata/src/catalog_values.rs`,
  `crates/rawstride-metadata/tests/read.rs`, `crates/rawstride-catalog/src/query.rs`,
  `crates/rawstride-catalog/src/query_tests.rs`, `crates/rawstride/src/filter_values.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/catalog_index.rs` (one test literal), `docs/test-inventory.md`.
- **Model:** Opus — three crates and more than eight files.
- **What:** (find functions by name; line numbers move)
  1. **`FilterValues`** (`rawstride-metadata`) gets `pub position: Option<(f64, f64)>`, latitude and
     longitude in signed decimal degrees. `from_metadata` fills it as `CatalogValues::from_read`
     does today: both texts of `metadata.position()` parsed, `None` when either cannot be parsed.
     `CatalogValues::from_read` then takes `filter.position` instead of parsing itself, so the two
     cannot differ. `FilterValues` derives `PartialEq` but no longer `Eq` (an `f64` has none).
     `iptc_values` in `rawstride` does not use the new field: the filter is unchanged.
  2. **`Hit`** (`rawstride-catalog`) gets `pub position: Option<(f64, f64)>`, `Some` only when both
     `latitude` and `longitude` of the row are set, and `pub unreadable: bool`, the row's
     `unreadable`. The query already selects `i.*`; its SQL is not changed.
  3. **`CatalogFiles`** (`catalog_tab.rs`) gets `pub positions: HashMap<PathBuf, ImagePosition>`,
     one entry per hit, filled by `catalog_files`: `At` for a position, `Unreadable` for an
     unreadable hit without one, otherwise `None`.
  4. **`TabValues`** (`crates/rawstride/src/filter_values.rs`):
     ```rust
     /// What is known of an image's position (ADR 0028 L3-Q11, L3-Q12).
     #[derive(Clone, Copy, Debug, PartialEq)]
     pub enum ImagePosition { Unknown, None, At { latitude: f64, longitude: f64 }, Unreadable }
     pub fn position(&self, path: &Path) -> ImagePosition
     pub fn set_known_position(&mut self, path: &Path, position: ImagePosition)
     ```
     - `Entry` keeps the position. `record_iptc` with `Ok` sets `At` or `None` from
       `values.position`. A position outside −90..=90 or −180..=180, or not finite, is `None`.
     - `position` gives `Unknown` for a path without an entry and for one never read.
     - After `forget_iptc`, `At` and `None` are kept until the new answer comes, as the old IPTC
       values are; `Unreadable` becomes `Unknown`, since the image is to be read again. An image
       never read stays `Unknown`. `Entry::mark_unreadable` sets `Unreadable`.
     - `set_known_position` sets the position of an existing entry with `known`; otherwise it does
       nothing. `Tab::load_catalog_files` calls it for each entry of `CatalogFiles::positions`,
       after its `record_known` calls.
     - `record_known` itself gives `Unknown`.
  5. **Nothing starts a read for positions in this task.** Which read runs, and when, is unchanged
     (`follow_filter_values`); T577 asks for it.
- **Tests to add:**
  - `rawstride-metadata` `tests/read.rs`, with its own `jpeg`, `write` and `read_file`: one JPEG
    written with `-XMP-exif:GPSLatitude=-33.5` and `-XMP-exif:GPSLongitude=151.25`, one with
    `CAMERA_GPS`, one without either: `FilterValues::from_metadata` gives each one's position (the
    camera's within 1e-9, as `assert_camera_gps` compares) or `None`, and
    `ExifTool::read_catalog_values` gives the same. The tests in `tests/catalog_values.rs` stay
    unchanged and pass.
  - `rawstride-catalog` `query_tests.rs`: a hit with both coordinates, with neither, and an
    unreadable row.
  - `filter_values.rs`: unread, read with and without a position, out of range, after
    `forget_iptc` (the old one kept, then the new one), a first failure then a second
    (`Unreadable`), `forget_iptc` after `Unreadable` (`Unknown`; a folder entry and a catalog
    entry), a catalog entry set by `set_known_position`, and that call on an entry that is
    not known (nothing changes).
  - `catalog_tab.rs` and `tabs.rs`: `catalog_files` fills `positions` for connected and offline
    hits, and a catalog tab's `filter_values.position` gives them.
  - Existing literals of `FilterValues` and `Hit` in tests get the new fields; what they check does
    not change. Name them in the report.
- **Not in this task:** reading positions, the map, the metadata worker's `read_positions` (Apply to
  All Marked keeps it).
- **Rules:** `docs/tasks/README.md`. No new dependencies. A schema change is not needed; if one seems
  to be, stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK, the ignored tests that the task adds or changes have
  been run with `PW_TESTDATA` set, and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3); waits for the cold read and the chain review |
| 2026-12-14 | Blocked | Cold read: no blocker; `Unreadable` becomes `Unknown` after `forget_iptc`; the metadata tests named with `read.rs`'s own helpers |
| 2026-12-14 | Blocked | Chain review of T575–T580 (a fresh agent, approved by the owner): T575 and T576 unchanged; corrected: Ctrl+A with the check box (T579), what makes the map follow (T578), the view during an import, no copy of the tab per frame and the text when nothing could be read (T577), clicks beside Settings (T578, T579), the strip going to the image (T579); questions to the owner: the view at a new search, after a filtered-out or deleted image, and the preview's steps with the check box ticked |
| 2026-12-14 | Open | The owner's answers to the chain review's questions: L3-Q16–L3-Q18 (ADR 0028 §4.7), written into T576–T579; this task is not changed by them |
| 2026-12-16 | Ready for review | Folder tabs keep positions from the filter read and catalog tabs take them from the query hits, including offline images. Seven new ordinary tests passed. No ignored tests were added or edited. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 77b0b13dbc1ebf1f726962b9d5a874d154c255d7`<br>`Tested state: files 0ab56348fb3f7e79a9c79d459b96e83d9cbcdd773ca7b17daf67af71040ce62e`<br>`Tested state at end:`<br>`Tested state: HEAD 77b0b13dbc1ebf1f726962b9d5a874d154c255d7`<br>`Tested state: files 0ab56348fb3f7e79a9c79d459b96e83d9cbcdd773ca7b17daf67af71040ce62e`<br>`Tested state: unchanged during the run`. All checks OK. |
| 2026-12-16 | Done | Review: all five points and the tests as written; the literals given the new fields are in `catalog_index.rs` (one `FilterValues`) and `catalog_tab.rs` (three `Hit`s), not named in the agent's row. Extra code review (a fresh agent, approved by the owner): no bugs; three notes checked: `catalog_files` has no range check, but the catalog clears out-of-range positions on write (`record.rs`) and non-finite ones (`writer.rs`); an unreadable row is written without coordinates (`catalog_index.rs`), so an old position cannot stay on it; the `read.rs` test assumes `read_catalog_values` answers in input order (theoretical, left here). `check.ps1` all OK: 4488 passed, 144 ignored, 0 failed, no clippy warnings. Leftovers: none. No change log line: nothing a user sees. T576 set Open. |
