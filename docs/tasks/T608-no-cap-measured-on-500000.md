# T608. ADR 0030 K9: no cap of 10,000; the tab and the Map view measured on 500,000 — Open

- **Why:** ADR 0030 K-Q126 (owner, 2026-12-13, and 2026-12-18): the cap of 10,000 hits is removed.
  Measured on 500,000 made-up images: a tab with every hit opens in at most 2 s, its memory stays
  under 100 MB, also with every image marked (Ctrl+A), and scrolling is as quick as in a folder
  tab (`latency.ps1`, run by the reviewer with the owner). ADR 0028 L-Q22 and L3-Q15 (owner,
  2026-12-13 and 2026-12-14), named in `docs/tasks/plans/adr-0018-0025-steps.md`, "Taken up when a
  step is written": the Map view over All Photos with 500,000 made-up positions opens in at most
  1 s; T580 measured a full tab of 10,000 (33 ms). A limit not met is the owner's choice. Chain:
  T602 → … → T607 → T612 → T615 → T616 → T608 (this task) → T609 → T610 → T611 → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/catalog_text.rs`,
  `crates/rawstride/src/main.rs` (the cap's uses, one ignored test and `map_timing_records`
  taking a count), `crates/rawstride/src/lib.rs` (exports only),
  `crates/rawstride/tests/catalog_tab_measure.rs`, `tools/check.ps1` (the skipped list),
  `docs/test-inventory.md`.
- **Model:** Opus — measurements whose limits the owner decided, and the cap's removal from the
  query worker.
- **The cap removed (points A–B, before the map's points 1–3):**
  A. `QueryRequest::limit`, `CATALOG_HIT_LIMIT` and `Loupe::catalog_hit_limit` (and the fixture's
     setting of it) go; `run_query_with` asks `Reader::hit_list` with no limit.
     `catalog_search_capped_text`, `CatalogSearch::listed`/`found`, `CatalogFiles::listed`/`found`
     and `add_catalog_search_status`'s "Showing N of M" go; the status line in every view (the
     contact sheet, the preview, the Map view) names the number of images as a folder tab's does.
     The cap's tests go with it, named in the report: in `catalog_query.rs` the `run_query_caps_…`
     tests, in `catalog_text.rs` the capped text, in `main.rs`
     `all_photos_caps_the_newest_hits_before_sorting_by_name` and
     `catalog_search_shows_the_cap_until_reload_lists_all_hits`. A test in `catalog_query.rs`: a
     query over 12,000 made-up hits lists all 12,000.
  B. **The tab's measurement:** `catalog_tab_measure.rs` gets `catalog_tab_with_500000_hits` (the
     250,000 test stays, its `limit: Some(10_000)` taken out), with the made-up images of
     `crates/rawstride-catalog/tests/measure.rs` at 500,000 as T602 made them (keep the two copies
     the same), and made-up `library::Drive`s for its volumes. Five times, the median and the
     slowest of: the query to the open tab (`run_query_with` through `Tabs::open_catalog`),
     **limit 2 s**; the working set with the tab open, the working set before the catalog was
     opened subtracted, **limit 100 MB**; the same after every image is marked (`Selection`, as
     Ctrl+A does), and the peak while the paths of every marked image are built as a command over
     them builds them (`to_vec` of the marked); and one `Reader::hit_details` call for 200 keys
     (directly, not through the worker). When an environment variable `RAWSTRIDE_K9_CATALOG`
     names a folder outside the repository, the test also leaves its made-up catalog there as
     `RawStride\catalog.sqlite`, so the reviewer can start the program with `LOCALAPPDATA` set to
     that folder (`rawstride_catalog::default_path`) for `latency.ps1` (point 4). The log says what
     the figure covers (the tab and the selection; not the metadata
     cache, `thumb_files`, `ThumbGrid` or the preview's list, which the map's measurement below
     catches in the whole process). Limits printed "within"/"over", not asserted;
     `$skippedIgnoredTests` gets the name; run by hand as point 3 says
     (`catalog_tab_with_500000`).
- **Expected (cold read):** a pin holds a `PathBuf` (`MapPin`), `map_images` builds every pin anew
  in every frame, the pins are compared twice per frame (`built.pins == images.pins`,
  `MapClusters::request`), the cluster worker keeps its own copy, and `PinSelection::style`
  hashes every member's path. At 10,000 an idle frame took about 13 ms; at 450,000 the frames and
  the memory may be far over the limits. **This task measures and reports only;** a change to the
  map is a new task after the owner's choice (L-Q22).
- **The Map view's measurement:** (find functions by name; line numbers move)
  1. An `#[ignore]` test `timing_of_the_map_view_with_500000_positions` in `main.rs`, in
     `mod search`, beside `timing_of_the_map_view_with_10000_hits` and built the same way
     (T580's points 1–2): **500,000** made-up images in 5,000 folders on a made-up volume key that
     is not connected, **450,000** with a position (50 places, each image within 0.02 degrees of
     one, the same generator and seed as `map_timing_records`, which may take the count as a
     parameter; the positions come from the tab's `CatalogEntry`s, T606) and 50,000 without,
     written with `SearchWindow::write_changes` in batches of 1,000, the records made batch by
     batch (not all 500,000 held for the run). The tab is the made-up volume's
     `CatalogKind::Folder` with folder `""` (the whole volume, as All Photos with only these
     images). It asserts 500,000 files, 450,000 pins and 50,000 without. No window: the test
     fails. `open_kind` waits at most 10 s for the query; a longer query fails the test, and the
     log says so.
  2. It measures, in five fresh windows, **opening the map**: from `Command::ToggleMap` until a
     frame has drawn clusters whose count texts inside the map sum to 450,000, the background build
     included. **Limit: 1 s.** And, in the last window, five frames where nothing changed and five
     pan frames of 50 points at the fitted zoom and at zoom 10, as T580. No click is measured (a
     cluster of about 90,000 would mark them all; that is for the hand check). The times are
     printed, not asserted. **Memory:** in the last window the working set and its peak are printed
     after `open_kind` and before `ToggleMap`, and again with the map open; the difference is what
     the map adds (`working_set()` copied from `tests/catalog_tab_measure.rs`). When the wait for
     the clusters ends at the deadline, the failure names the sum seen and whether a build is
     running (`docs/TESTING.md` §4.8).
  3. `tools/check.ps1` gets the name in `$skippedIgnoredTests`. Run both measurements by hand with
     `cargo test --workspace --release -- --ignored --nocapture <name>`,
     its output sent to a file outside the repository, and put the printed lines, the CPU, the
     memory, Windows' version, the profile and the made-up images' numbers in the log row
     (`docs/TESTING.md` §4.6). An opening above 1 s, a drawn frame above 16 ms or what the map adds
     to memory is reported, not corrected in this task; the report names which of the costs under
     **Expected** the times point to.
  4. **`latency.ps1`** (run by the reviewer with the owner, not by the agent): scrolling an All
     Photos tab of the made-up 500,000 (point B's copy) against scrolling a folder tab (K-Q126),
     and a folder tab with the Map view open in that All Photos tab (L-Q22). The made-up images
     are on volumes not connected, so their cells are offline cells; the log says so.
- **Not in this task:** any change to the map (pins by index, `Arc` for the worker's copy, no
  per-frame rebuild): a new task after the owner's choice.
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.6. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, ADR 0028 L-Q22, L3-Q15); waits for T607. Cold read of T607: the cap's removal and the tab's measurement moved here from T607 (its uses and tests named, the status line in every view, made-up drives, what the memory figure covers) |
| 2026-12-18 | Blocked | Cold read: the map's costs at 450,000 pins (per-frame `map_images` and comparisons, copies of the pins, the style's hashing) named as expected; the conditional pin change taken out, a change to the map is a new task after the owner's choice; records made batch by batch; memory before and after the map in one window; no click; the 10 s query wait; the wait's failure text |
| 2026-12-18 | Blocked | Chain review: waits for T612 (moved before this task); the peak of the marked images' paths with Ctrl+A; the made-up catalog left for `latency.ps1` (`RAWSTRIDE_K9_CATALOG`); `latency.ps1` the reviewer's run with the owner (point 4) |
| 2026-12-18 | Blocked | Also waits for T614: T602 measured the hit list alone at 1.6–2.5 s; the owner gave it at most 1.5 s of the 2 s (ADR 0030 §5.8), so the tab's figure here is measured on the faster list |
| 2026-12-18 | Blocked | From T604's review: `FileList::paths()` gives owned paths, so the per-frame callers (`TabValues::counts`, `value_counts`, `iptc_chunk`, `CaptureTimes::read_count`, `PinSelection::from_tab`, `Tab::refilter`) now build one `PathBuf` per image each frame where they borrowed before; the measurements here show what it costs, and the report names it if a limit is missed |
| 2026-12-19 | Blocked | From T607's review: `note_catalog_write` (per write answer) and `Tabs::note_capture_written` (per image) walk every row of every catalog tab, and `marked_subjects` and `metadata_subject` look up every marked image one by one (`TabFiles::position` scans its folder); T607 made its own commands' lookups one pass (`positions_in`). With the cap gone, a rating key over every marked image of 500,000 makes these quadratic; the report names their cost, and a limit missed because of them is the owner's choice |
| 2026-12-19 | Blocked | T612 split (owner, 2026-12-19, ADR 0030 K-Q161): waits for T615, which follows T612; T614 is done |
| 2026-12-19 | Blocked | T615 split (owner, 2026-12-19): the delete's measurement is T616; waits for T616 |
| 2026-12-19 | Open | T616 done; the cold read and chain review notes above stand |
