# T607. ADR 0030 K9: a catalog tab fetches values for the rows shown, the cap still on — Done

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
| 2026-12-18 | Ready for review | Agent: details by `CatalogRequest::Details` for the rows shown, the current image and a margin; `MetadataCache::add_catalog_details` and the 5,000 cap; filters treat SQL hits as passing and evaluate written images (`written_values` also during the read again, as a folder tab's `values`); commands over marked images wait for their values. Test helpers `wait_for_answer`, `wait_for_reply` and `answer_catalog_with_offline` now also wait for the shown rows' details (`wait_for_shown_details`). `check.ps1` all OK, 4755 passed, 146 ignored. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD a18a6837e3ad639be1eda49387068a5560d5e68a`; `Tested state: files fb1c9fcd1820384111e80873c5579a4634d413dca7a754a80d906c7cfd7fc5bb`; `Tested state: unchanged during the run` |
| 2026-12-19 | Open | Review: sent back. `check.ps1` all OK (4755 passed, 146 ignored, same `files` as the agent's run). **To fix:** a command over marked images (rating, label, reject or turn key, the Rating menu, the capture-time shift) silently skips a marked image whose rating `MetadataCache` already knows from another tab (the cache is shared, e.g. a folder tab open on a folder in the hits) but which is not in the catalog tab's `details`: `wait_for_catalog_command` puts it neither in `remaining` nor in `loaded`, and `finish_catalog_commands` keeps only paths in `details`, `loaded` or with a write pending, so the command never reaches it. Accept `rating_known` there too, and add a test with such an image among the marked. **Noted, not to fix in this task:** a turn that waited passes `all_writable = false`, so `rotated_export_unchanged_text` is not shown after the wait; `forget_catalog_details` can evict cache entries a folder tab shows (restored when that tab is loaded again); point 5 relies on the existing `take_changes` of orientations, no new test |
| 2026-12-19 | Ready for review | Agent: `finish_catalog_commands` also keeps a marked path whose rating `MetadataCache` knows (`rating_known`), so a waiting command reaches an image known from another tab but not in the tab's `details`. New test `a_marked_hit_whose_rating_another_tab_knows_is_rated_after_the_wait` (`mod catalog_window`): 300 hits, the last one seeded in the cache only, all marked, a three-star key reaches all 300 and keeps the seeded label; it fails without the fix (299 of 300). `docs/test-inventory.md`: counts and the description. `check.ps1` all OK, 4756 passed, 146 ignored. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD a18a6837e3ad639be1eda49387068a5560d5e68a`; `Tested state: files 04fb9f1d91c5782d6fbf36ca1769de5d966c51f431200f290db0b89fc7dfa53d`; `Tested state: unchanged during the run` |
| 2026-12-19 | Open | Review 2: the `rating_known` fix and its test are right; `check.ps1` all OK (4756 passed, 146 ignored, same `files` as the agent's run). Extra code review (`reviewing.md` §8.3, a fresh agent) found more; sent back. **To fix:** (1) `wait_for_catalog_command` returns false when `catalog_queries` is an error or the catalog is not `Open`, so the command runs at once and `set_many` starts unknown images from `Rating::default()`: a three-star key on all marked rows erases their stored labels (a turn starts from the embedded orientation, the capture shift without the XMP time); in T606 every hit had its details. Never run a command over images without known values: refuse it for them with a status text, or wait. (2) A command whose values are all known runs at once even when an earlier command of the tab still waits (`remaining.is_empty() && absent.is_empty()`), so a later key is overwritten when the earlier command finishes; queue it behind a waiting one. (3) `trim_active_catalog_details` forgets a written path of `catalog_command_details` from `MetadataCache` once its write ends; a row not shown then passes the star filter again (`catalog && rating.is_none()`) on the next `refilter`, and a details answer can seed the values from before the write if the catalog has not read the file again yet; keep the values RawStride wrote in this tab until the tab's next query answer, and do not let a details answer override them. (4) `TabFiles::position` scans the folder's images, and is called per marked path in `wait_for_catalog_command`, `finish_catalog_commands` (`contains`, `is_offline`), `apply_catalog_details` and per written path every frame in `follow_filter_values` (`offline_in`): quadratic in a folder's hits (10,000 in one folder, about 10⁸ comparisons per key); look paths up once per command or answer. Each gets a test. **Noted, not to fix in this task:** the details answer's length is not checked against the keys asked (`zip` truncates; return `InvalidRecord`); a command waiting in a tab not active does nothing until the tab is active again, and closing the tab shows `catalog_command_dropped_text`; a marked image that left the catalog (`absent`) is skipped without a message; a command's fetched values stay in `MetadataCache` until its writes end, not only for the command (point 6) |
| 2026-12-19 | Open | Review 2, one more point to fix: (5) the agent's first run made `written_values` keep a written image's values for the filter while it is read again, but its test covers only an IPTC write (a title). A capture-time shift in a catalog tab goes through `Tabs::note_capture_written`, which sets the new date with `set_known_capture` and does not mark the image written (`catalog_written`), so `refilter` seems to pass it without evaluating it (`written_values` is `None`): an image whose capture time is moved out of the filter's month would stay listed. Not confirmed by a run; check it with a test (a catalog tab with a capture-date filter, a capture time moved outside it, the image leaves the list as in a folder tab) and fix it if it fails |
| 2026-12-19 | Ready for review | Agent, review 2: (1) `wait_for_catalog_command` became `catalog_command_targets`, which returns the images to run on now: with the catalog not open (or no worker) and no command waiting, images without known values are left out and the status line gives `catalog_search_off_text`, `catalog_state_text`, `catalog_being_updated_text` or `catalog_search_error_text` (existing texts, none new); otherwise the command waits. (2) A command waits behind an earlier waiting command of the tab even when all its values are known. (3) `CatalogSearch::written`: a rating, label, reject or turn command keeps its images' values in `details` (`keep_catalog_written`, built from the cache when absent), `trim_details` never drops them, a details answer does not replace them, and the set is emptied on the tab's next answer; such images can hold `details` past 5,000 until then. (4) `positions_in` looks up a command's or an answer's paths in one pass (`catalog_command_targets`, `finish_catalog_commands`, `apply_catalog_details`, `rotate_paths`); `follow_filter_values` looks up only written images still to be read; `key_targets_split` tests offline by index. (5) Checked by a test, nothing to fix: a capture write's `take_written` reaches `Tabs::forget_iptc`, which calls `catalog_written`, so the image is evaluated (a probe without that call makes the test time out). New tests: `a_key_with_the_catalog_off_leaves_out_marked_hits_without_values`, `a_key_whose_values_are_known_waits_behind_an_earlier_waiting_command`, `values_written_by_a_waiting_command_stay_until_the_next_answer`, `positions_in_finds_every_path_in_one_pass_as_position_does`, `trim_details_keeps_an_image_written_in_the_tab_past_the_cap`, `a_capture_shift_of_marked_hits_out_of_a_capture_date_filter_hides_them`; the tests for 1–3 fail with their fix taken out. Not changed: `marked_subjects`, `metadata_subject`, `note_catalog_write` and `Tabs::note_capture_written` still look up or walk every path per image (outside the task's points). `check.ps1` all OK, 4762 passed, 146 ignored. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD a18a6837e3ad639be1eda49387068a5560d5e68a`; `Tested state: files bfd670795b823bd8ec4493383a0efefe441aba2c4ca32b5fcd34564314c20db7`; `Tested state: unchanged during the run` |
| 2026-12-19 | Done | Review 3: points 1–5 done (5 needed no fix: a capture write reaches `catalog_written` through `take_written` and `Tabs::forget_iptc`, now tested); `check.ps1` all OK by the reviewer, 4762 passed, 146 ignored, same `files` as the agent's run, no clippy warnings. Extra code review (§8.3): a fresh agent, its findings in review 2's row; (1)–(4) fixed, the rest below. No owner decision to record; no change-log line (no change a user sees). Leftovers: the per-image walks over every row (`note_catalog_write`, `Tabs::note_capture_written`, `marked_subjects`, `metadata_subject`) → a log row in T608, which removes the cap; a command waiting in a tab not active, a marked image that left the catalog skipped without a word, and no `rotated_export_unchanged_text` after a turn that waited → `known-limits.md`, "Searching and filtering in a catalog tab"; the unchecked length of a details answer, the cache entries a folder tab shows evicted (restored on its next load), a command's fetched values held in `MetadataCache` until its writes end, and the unnamed `until` in `a_capture_shift_of_marked_hits_out_of_a_capture_date_filter_hides_them` stay here (theoretical or not seen by a user). T612 not opened: it has no cold read of its own yet |
