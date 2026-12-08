# T475. Catalog search: the catalog tab's model (ADR 0030 K5e) — Done

- **Why:** ADR 0030 §3.6, K-Q53–K-Q58 and K-Q64 (decided by the owner 2026-12-07, §5.5): a
  catalog tab is a tab like a folder's, built from a query's hits (T474) instead of a folder
  listing, with every value from the catalog: the filter values, the rating and label, the turn
  and the XMP capture time, so nothing is read from the files to show or filter the hits. After
  RawStride's own write the folder tab's machinery reads the written image again and filters it in
  Rust (K-Q55). This task is the model only, plain Rust with no window; T476 and T480 put it in the
  window. Fifth task of the chain: T471 → T472 → T473 → T474 → **T475** → T476 → T480 → T477 →
  T481 → T478 → T479.
- **Crates:** `rawstride` (library and binary). **Files:**
  - `crates/rawstride/src/catalog_tab.rs` (new);
  - `crates/rawstride/src/lib.rs` (the module and its `pub use`, as for the other catalog
    modules: `main.rs` is a separate binary crate);
  - `crates/rawstride/src/tabs.rs`;
  - `crates/rawstride/src/filter_values.rs`;
  - `crates/rawstride/src/catalog_text.rs` (the tab's title);
  - `crates/rawstride/src/catalog_index.rs` (the round-trip test only: `image_record` is private);
  - `crates/rawstride/src/metadata.rs` (`MetadataCache::begin_known`; a module of the binary);
  - `docs/glossary.md` (the tab's name, if the glossary lacks it);
  - `docs/test-inventory.md`.
- **Model:** Opus — the tab and the metadata cache must hold a list that spans folders and disks
  without reading the files, and the folder tab's code must keep working beside it.
- **What:**
  1. **What a catalog tab is** (`tabs.rs`, `catalog_tab.rs`): `Tab` gets `pub catalog:
     Option<CatalogSearch>` (`None` for a folder tab). A catalog tab has `folder: None` and
     `catalog: Some(…)`; an empty tab has both `None`. The tab's `filter` (stars and label) and
     `meta_filter` (search text and "Filter…" rows) are the query's conditions: the shell edits
     them as in a folder tab and builds each query from them; `CatalogSearch` holds no copy. The
     order the list is in is `Tab::sorted`. `CatalogSearch` (`catalog_tab.rs`, `pub`, `Clone,
     Debug, PartialEq, Default`) holds: `id: u64`, unique per catalog tab for the session (given
     by `open_catalog` from a counter in `Tabs`, kept by `set_catalog_files`), which the window
     uses where it finds a tab again by its folder (a catalog tab has none); `request: u64` (the
     number of the tab's last query, set by T480); `answered: u64` (the number of the last answer
     taken, so a query is out while `request != answered`; T480 sets it); `error:
     Option<String>` (the last answer's error, for the tab's empty text; `set_catalog_files`
     clears it); `not_connected` and `missing` (T474's counts); `labels`, the folder label of each hit's
     folder (point 4); and `known`, per path the rating, the XMP turn and the XMP capture time,
     which the window gives `begin_known` (point 6) each time the tab is loaded (a folder tab reads
     its files again then; a catalog tab does not). `CatalogSearch::note_written(path, rating,
     turn)` changes one path's kept rating and turn (T481 calls it). `Tab::open` and `Tab::clear`
     set `catalog` to `None`.
  2. **Building the tab** (`catalog_tab.rs`): `pub fn catalog_files(hits: Vec<Hit>, letters:
     &HashMap<String, char>) -> CatalogFiles`, where `letters` maps each connected volume key to
     its drive letter now (K-Q56: the tab holds paths, not catalog ids). Each hit's path is
     `folder_on_letter(letter, &hit.folder).join(&hit.file_name)` (`catalog_volumes.rs`); a hit
     whose volume has no letter in `letters` is left out and counted in `CatalogFiles`'
     `not_connected` (a disk lost between the query and the build). `CatalogFiles` (`pub`) holds,
     in the hits' order: the paths; per path the `ImageValues`, the `Rating` (`stars`, `label`),
     the turn and the XMP capture time. Then (`tabs.rs`):
     - `Tabs::open_catalog(filter: Filter, meta_filter: MetaFilter, order: SortOrder, files:
       CatalogFiles, counts: (u64, u64))` opens a new tab and makes it active (filling the active
       tab first only when it is empty, as `open_new` does), with `files` the paths; `current` 0;
       the grid; the two filters; `filter_values` filled through point 3; `sorted` `Some(order)`;
       `capture`, `unplaced`, `unread` and `exports_hidden` empty; `catalog` a `CatalogSearch`
       whose `known` and `labels` it builds from `files` itself and whose counts are `counts`
       stored as given (`not_connected` and `missing`; T476's `run_query` has already added the
       build's own count, so nothing is added here); then `visible` from
       `refilter(true, rating_of, None)` with `rating_of` the hits' ratings, after
       `filter_values` is filled, so every hit shows.
     - `Tabs::set_catalog_files(index, order, files, counts)` gives an existing catalog tab a new
       list the same way (a new search, F5 or another sort): its filters, mode, `id` and `request`
     kept;
       `filter_values`, `capture`, `unplaced`, `unread`, `exports_hidden`, `known`, `labels` and
       the counts made anew; the marking cleared; the old current image stays current when its
       path is in the new list, else the first.
  3. **Known values** (`filter_values.rs`): `TabValues::record_known(&mut self, path: &Path,
     values: ImageValues)`: the entry's image is `values` (both groups read), its IPTC state
     `NotAsked` without `reread`, and a new `known` flag set. For a known entry `exif_wanted`
     never lists the path (no inspection of each hit for the filter), and `publish_exif` changes
     nothing: an inspection reaching it through `Tabs::record_capture` (after a capture-time
     re-read, or under a capture-time order) would otherwise rebuild the Exif values from the
     file's summary. `forget_iptc` and `record_iptc` work on a known entry as on any other, so
     after RawStride's own write the shell's existing IPTC read gives the file's texts and the tab
     refilters in Rust (K-Q55, S2-Q5). `retain` and `clear` drop known entries as others.
  4. **The folder under each file name** (`catalog_tab.rs`): `pub fn folder_labels(paths:
     &[PathBuf]) -> HashMap<PathBuf, String>`: the distinct parent folders of the paths, named by
     `library::list_names` (the folder's name, with its parents added only where two folders have
     the same name, K-Q58, as the list Recent does, for example `fåglar (2024)`).
  5. **The title** (`catalog_text.rs`, `tabs.rs`): `catalog_tab_title_text(search: &str) ->
     String`: `Catalog` when the search text has no words (`split_whitespace` gives none), else
     `Catalog: {text}` with the text trimmed (K-Q53). `Tabs::titles` gives it for a catalog tab.
     Add the tab's name to `docs/glossary.md` if it is not there (K-Q9).
  6. **The metadata cache without a read** (`metadata.rs`): `MetadataCache::begin_known(&mut
     self, files: Vec<PathBuf>, known: Vec<(PathBuf, Rating, Option<u16>, Option<String>)>) ->
     Result<Vec<PathBuf>, String>`, as `begin` does it but without a read: the paths made
     absolute the same way; `added_reads` and `pending_added` cleared; `images` emptied; each path
     supported by a rating inserted `Loading`, an unsupported one `Unsupported` as in `begin`;
     `load_request`, `pending_read` and `read_error` cleared; the inspector emptied by `begin`'s
     rule and `camera_data.folder_loaded(&files, false)`; then, with request id 0 (the worker's
     ids start at 1, so every write already sent counts as newer and keeps its shown value),
     `ratings.read(0, …)` and `orientations.read(0, …)` with the known ratings and XMP turns,
     and `mark_ready(&paths, capture_times, HashMap::new())` with the known XMP capture times (no
     preserved names: each is `Preserved::Absent`). `ratings_ready` is true afterwards. Mark it
     `#[cfg_attr(not(test), allow(dead_code))]` until T480 calls it, as the other such functions
     in `metadata.rs` are.
  7. **Catalog tabs and the folder tabs' code** (`tabs.rs`): `open_new` fills the active tab only
     when it is empty (no folder and no catalog), so opening a folder from a catalog tab opens a
     new tab; `Tabs::follow_sort` and `Tabs::forget_sort` leave catalog tabs alone (a catalog
     tab's order comes from its query, K-Q58; T480 sends a query on a sort change).
  8. **Leaving the list** (`tabs.rs`): `Tabs::drop_from_catalog_tabs(&mut self, paths:
     &[PathBuf], ratings_ready: bool, rating_of: &dyn Fn(&Path) -> Option<Rating>) -> bool`:
     every catalog tab that lists one of `paths` loses it through `Tab::replace_files` (the
     current image and the marking follow its rules), and its `known` and `filter_values` lose
     it. A path matches a tab's path when equal as given, or when its parent is the same folder
     (`same_folder`, resolved once per distinct parent, not per file) and its file name is equal
     ignoring case on Windows (as `same_folder` compares). Returns whether the active tab lost a
     file (T481 then calls `active_reordered`).
  9. **The sort** (`catalog_tab.rs`): `pub fn sort_by(key: SortKey) -> SortBy`, one arm per key.
- **Tests to add** (plain Rust; the ones whose paths have drive letters `#[cfg(windows)]`):
  - `catalog_files`: two hits on two volumes give `E:\a\x.arw` and `G:\x.arw` (a hit in the
    volume's root folder `""`); a hit on a volume without a letter is counted, not listed; the
    values, rating, turn and XMP time follow their path.
  - **The round trip of the values** (`catalog_index.rs`'s tests, K-Q63's same hits): for a
    made-up `ExifSummary`, an XMP capture time and a `FilterValues` with two title languages, two
    keywords and one value each of headline, city, country and location, the `ImageValues` a
    folder tab holds (`exif_values_with_capture`, `iptc_values`) and the catalog's `image_values`
    of the record `image_record` builds from the same values give the same `Filter::matches` for
    a set of filters over every field (the values' shapes, `Text` or `List`, may differ).
  - `open_catalog`: the tab is active, has no folder, every hit visible, the title
    `Catalog: fiskgjuse`, and an empty search text gives `Catalog`; `set_catalog_files` keeps a
    current image that is in the new list and its mode, clears the marking, and makes the first
    image current when the old one is gone.
  - `open_new` from an active catalog tab opens a second tab; from an empty tab it fills it. Two
    catalog tabs get different `id`s, and `set_catalog_files` keeps a tab's `id`.
  - `follow_sort` leaves a catalog tab's order and `sorted` as they are.
  - `record_known`: `exif_wanted` leaves a known path out; a later `record_exif` and
    `record_xmp_capture` keep its Exif values; `forget_iptc` then a successful `record_iptc`
    replaces its IPTC values and a refilter drops an image whose new title no longer matches the
    search.
  - `folder_labels`: `E:\2024\fåglar` and `G:\2019\fåglar` give the two names `list_names` makes;
    a folder alone keeps its name.
  - `drop_from_catalog_tabs`: the moved path leaves a catalog tab (also given in other case) and
    not a folder tab; its `known` entry goes; the current image follows `replace_files`' rule.
  - `note_written` changes the kept rating and turn of one path only.
  - `begin_known` (in `metadata.rs`'s tests, with the test worker the other tests use): nothing
    is sent; `shown_rating`, `orientation` and `xmp_capture_time` give the known values;
    `ratings_ready` is true; a rating write sent before keeps its shown value.
  - `sort_by` maps each key.
- **Not in this task:** the command, the query thread and anything drawn (T476, T480, T477); the
  writes, moves and deletes in the window (T481); the value lists (T478). Limits for
  `known-limits.md` at Done: after a capture-time write in a catalog tab, its Capture Date filter
  value stays the catalog's until F5 (a known entry's Exif is not rebuilt); the images stored
  before schema 3 have no XMP turn or XMP capture time in a catalog tab until they are read again.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. The title text is made in `catalog_text.rs` (`docs/tasks/README.md` rule 13).
  `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T474 |
| 2026-12-07 | Blocked | Cold read: `begin_known` spelled out (paths inserted `Loading`, request id 0, `mark_ready`, the fields `begin` clears, `camera_data.folder_loaded`, `allow(dead_code)` until used); the reason for the `known` flag corrected (`record_exif` through `record_capture`, not an empty summary); `CatalogSearch` holds no copy of the filters (the tab's own are the query's) and gets `request`, `known` and `labels` built by `open_catalog`/`set_catalog_files`, whose resets are named; `open_new` must not fill an active catalog tab, `follow_sort`/`forget_sort` skip catalog tabs (point 7); `drop_from_catalog_tabs` resolves each parent once, ignores case on Windows, prunes `known` and `filter_values`; `catalog_index.rs` added for the round-trip test (single values of headline and places, T472's limit); the `list_names` example and Windows-only tests corrected. Chain renumbered: T476 and T477 split at their cold reads into T476 → T480 and T477 → T481 |
| 2026-12-08 | Open | T474 done: `Reader::query` gives the hits in the sort's order with their filter values, stars, label, turn and XMP capture time, and the counts `not_connected` and `missing`; `SortBy::Type` ties by the normalised name before the folder |
| 2026-12-08 | Ready for review | Implemented the catalog tab model and added 11 tests. Windows verification passed with 3782 passed, 135 ignored and 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 4c9e8408ba29cca28bca680fe6dfdfc820a60d81<br>Tested state: files 921a514f11ce1fb3f20a2fc0720581a49e2c0192f6e95fab4c2038f5de536599<br>Tested state at end:<br>Tested state: HEAD 4c9e8408ba29cca28bca680fe6dfdfc820a60d81<br>Tested state: files 921a514f11ce1fb3f20a2fc0720581a49e2c0192f6e95fab4c2038f5de536599<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-08 | Done | Review: every point of What and every test of Tests to add found as written; `replace_files` prunes `filter_values` through `keep_unread_listed`, so `drop_from_catalog_tabs` needs no prune of its own; `drop_from_catalog_tabs` resolves a parent only when a file name matches. The reviewer's `check.ps1` all OK (3782 passed, 135 ignored, 0 failed; no clippy warnings; same `files` state as the agent's run). One crate and seven code files, so no extra code review (`reviewing.md` §8). No owner decision in this task. Leftovers: the task's two limits (a catalog tab's Capture Date value after a capture-time write; no XMP turn or XMP capture time for images stored before schema 3) in `known-limits.md`, "The catalog's filter values (ADR 0030 K5)". No change-log line (nothing a user sees yet). T476 Open |
