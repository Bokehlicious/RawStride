# T607. ADR 0030 K9: a catalog tab fetches values for the rows shown, the cap still on — Open

- **Why:** ADR 0030 K-Q126 (owner, 2026-12-13; paths stored compactly, owner, 2026-12-18): a
  catalog tab holds every hit and fetches values and thumbnails only for the rows shown. This task
  makes the fetch, with the cap of 10,000 still on, so a user sees no change; T608 removes the cap
  and measures. Chain: T602 → … → T606 → T607 (this task) → T612 → T614 → T608 → … → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/browse.rs`, `crates/rawstride/src/filter_values.rs`,
  `crates/rawstride/src/metadata.rs`, `crates/rawstride/src/map_state.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/catalog_text.rs` (two texts),
  `crates/rawstride/src/lib.rs` (exports only),
  `crates/rawstride/tests/catalog_tab_measure.rs` (adapted to the new `catalog_files` only, its
  measurement unchanged; T608 measures), `docs/test-inventory.md`.
- **Model:** Opus — a worker request answered while the user scrolls, the metadata cache the cells
  and rating keys read, and the filter's two evaluations (K-Q55).
- **What:** (find functions by name; line numbers move)
  1. **The request.** `CatalogRequest::Details { path, tab, number, keys: Vec<HitKey> }` and
     `CatalogAnswer::Details { tab, number, result }` on the query worker (`Pending`,
     `Inbox::recv`), answered with `Reader::hit_details` (T602). It waits behind a user's query as
     value counts do; a newer Details request of the same tab replaces one still waiting; an
     answer for an older query number of the tab is dropped. Answers are applied by `HitKey`, never
     by row index (the list may have changed meanwhile). An error answer is not shown; its keys are
     asked again when shown, no sooner than 2 s later. The shell tracks per tab which keys are
     asked and running, so a test can wait for "no details request running".
  2. **What is asked:** the rows the contact sheet (`draw_grid`, the rows `request_stored_thumbnails`
     covers), the filmstrip (`filmstrip_range`, in the preview and the Map view's strip) and the
     preview show, with a margin of one screen before and after, and the current image and the
     inspector's subject. A row whose answer was dropped is asked again when shown; a `None` answer
     is remembered (the image left the catalog): the row stays listed, drawn as a cell whose rating
     is not read, and is not asked again until the next answer of the tab's query (a user's query,
     or from T609 a follow answer, which leaves it out). This replaces T606's rule of leaving out a
     hit whose details are `None`, since no details come with the answer now.
  3. **Where the answers go.** T606's answer no longer carries details for every hit. Details answers
     go into `CatalogSearch::details` and, for the cells and rating keys, into `MetadataCache`
     through a new incremental method (rating, label, turn, XMP capture time, as `begin_known`
     seeds them today), and the values into `filter_values`. `begin_tab_metadata` no longer seeds
     every path of a catalog tab (`begin_known`, `prepare_load`'s `images`), only what has come.
     Since `filter_values` then holds only the rows with details, `map_state` takes a catalog
     image's position from `filter_values` when present (a position written, T606 point 5), else
     from its `CatalogEntry`, so the Map view still shows every hit's pin.
     Both the tab's `details` and the `MetadataCache` entries of a catalog tab keep at most 5,000
     images, the oldest dropped first, never a shown row or one with a write pending (a marked row
     not shown may be dropped: K-Q126's memory limit holds with every image marked).
  4. **The filters (K-Q55).** In a catalog tab every hit has passed the filter in SQL. So:
     `star_label_list` treats a catalog image without a rating in `MetadataCache` as passing;
     `refilter` treats an image's values that came from a details answer as passing without
     evaluating them; only an image RawStride has written in this tab (and read again, S2-Q5) is
     evaluated in Rust and may leave the list, as today. `follow_filter_values` never reads IPTC or
     Exif from files for a catalog tab (with a metadata filter or the Map view shown), except
     S2-Q5's read again after a write. `filter_counts`/`search_counts` count a catalog tab's images
     as done, so no "Reading metadata" text is shown for it, and do not clone every path per frame.
  5. **Thumbnails:** they are asked for the rows shown, as today. A connected cell's thumbnail is
     made with the turn from `MetadataCache`; one made before its details came is made again when
     the turn comes, if the turn differs.
  6. **Commands over marked images (K-Q154).** A rating, label, reject or turn key, the Rating menu
     and the capture-time shift need each marked image's current values. For marked images without
     details, the shell first fetches them through the worker in batches of 5,000, holds them for
     that command only (not in the 5,000 cache), and then runs the command. The waiting command
     holds the marked images' paths, not row indexes, so a list that changes meanwhile (a follow,
     T609) does not move it onto other images. While it waits the status line shows a new text
     `catalog_reading_marked_text(done, total)` in `catalog_text.rs`, "Reading the ratings of the
     marked images: 5000 of 120000."; if the user starts a query in the tab meanwhile, the command
     is dropped with a new text `catalog_command_dropped_text()`, "The search changed before the
     command could run. Try again." A command that needs only paths (Apply to All Marked of the
     metadata window, Delete) runs at once. Undo of such a command names the images by path.
- **Tests to add:**
  - in `catalog_query.rs`: a details request answers the asked keys in order and `None` for one
    removed meanwhile; a newer request of a tab replaces a waiting one; an answer for an older
    query number is dropped;
  - in `browse.rs`: in a catalog tab, an image without a rating passes an active star filter, an
    image whose values came from details passes an active metadata filter, and an image written
    whose new values fail the filter leaves the list, as today;
  - in `filter_values.rs`: a catalog tab's counts are done with no values held;
  - in `catalog_text.rs`: the two new texts;
  - in `metadata.rs`: the incremental method seeds rating, label, turn and capture time; the cap of
    5,000 drops the oldest, not a shown one;
  - in `main.rs`, `mod catalog_window` (where `wait_for_answer` is): a catalog tab of 3,000 made-up
    hits, in three steps: (1) with their volume not connected, a row's stars show only after
    scrolling to it, once its details have come (the wait names "the last row's details are in
    the cache and no details request is running"), and no file is read for filter values with a
    metadata filter set; (2) the volume is connected and the query runs again, as the catalog
    tests do (`refresh_catalog_tab()`, then `answer_catalog_with_offline(&[drive])` with the
    volume's drive; K-Q111), and none of the 3,000 is offline any more; (3) with all 3,000
    marked, a three-star key reaches all
    3,000 through `pending_rating_writes()` and leaves their labels as stored, also for rows whose
    details were never fetched. (A write to an image on a volume not connected is skipped, K-Q90,
    K-Q108, so the write is tested only after step 2.)
  - Existing tests change only where they relied on every hit's details coming with the answer;
    each is named in the report.
- **Not in this task:** removing the cap and the measurements (T608); following changes without F5
  (T609).
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.8. No new dependencies. No user-visible
  change except that a row's stars may come a moment after the row.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q126, K-Q154, §5.8's paths stored compactly); waits for T606 |
| 2026-12-18 | Blocked | Cold read: the task split; the cap's removal and the measurement moved to T608. Details answers go into `MetadataCache` too (`metadata.rs`, `filter_values.rs` added); the request and answer defined with their queue rules; the star filter, the "Reading metadata" counts and file reads for a catalog tab settled; a thumbnail's turn; commands over more marked images than the cache holds; the test moved to `mod catalog_window` with a rating key instead of Apply to All Marked |
| 2026-12-18 | Blocked | Chain review: answers applied by `HitKey`; an error answer retried after 2 s; a row without details stays listed until the next answer; the cache never drops a shown row; a waiting command holds paths, Undo by path; the two status texts written out |
| 2026-12-18 | Open | T606 Done |
| 2026-12-18 | Open | From the agent's question: the `mod catalog_window` test had the three-star write reach 3,000 images on a volume not connected, against K-Q90 and K-Q108 (such writes are skipped). The test now runs in three steps: stars after scrolling while not connected, the volume connected and the query run again, then the write |
| 2026-12-18 | Open | From the agent's second question: `tests/catalog_tab_measure.rs` added to the files (it calls `catalog_files`, so it must be adapted to compile; its measurement unchanged; approved by the owner); step 2 connects with `answer_catalog_with_offline(&[drive])`, since the helper takes the connected drives (`&[]`, as written before, leaves none connected) |
