# T606. ADR 0030 K9: a catalog tab built from the compact hit list, the cap still on — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-18): a catalog tab identifies its images by path, stored
  compactly, each folder once with its disk's volume key, and per image its folder and file name.
  This task moves the catalog tab onto T602's `HitList` and T603–T605's `TabFiles`, with **no
  change a user can see**: the cap of 10,000 stays until T607, and the values of every listed hit
  still come with the answer. Chain: T602 → T603 → T604 → T605 → T606 (this task) → T607 → … →
  T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tab_files.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/map_state.rs` (tests only),
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `crates/rawstride/tests/catalog_tab_measure.rs` (adapted to `hit_list`, its measurement
  unchanged), `docs/test-inventory.md`.
- **Model:** Opus — more than one module's model changed at once, and the catalog tab's identity
  of an image is what every command on it relies on.
- **What:** (find functions by name; line numbers move)
  1. **Per image catalog data in `TabFiles`:** an optional catalog part. Per folder: its volume key,
     the folder's path from the volume's root (as stored in the catalog) and whether its disk is
     connected. Per image: a `CatalogEntry` with the flags missing, unreadable and rejected and the
     position, if any. Methods give an image's catalog identity (volume key, catalog folder, file
     name) by index or by path. The part is kept in step by `take`, `keep`, `reverse_order`,
     `reorder_by` and `clear_all`; `append_path`, `insert_at` and `set_path` on a list with a
     catalog part are refused (`Ok(false)`/an error, nothing changed) unless given the entry with
     the path (`append_catalog`, `insert_catalog`), and `replace_all` drops the part. A folder tab
     has no catalog part. `Tabs::drop_from_catalog_tabs` removes images with `keep`, not by
     rebuilding the list.
  2. **`catalog_files(list: HitList, details: Vec<Option<HitDetails>>, letters)`** builds
     `CatalogFiles`: the folder table once (the path from the drive letter the volume has now, or
     `offline_image_path`'s form for a disk not connected, as today), the images with their
     `CatalogEntry`s, the links (only hits with links) and the counts. `CatalogFiles::paths`,
     `values`, `positions`, `known` and `offline` go. A listed hit whose details are `None` (removed
     between the two reads) is left out of the list, as if the query had not found it.
  3. **`CatalogSearch::details`**, a new field: per path, `HitDetails`' stars, label, turn and XMP
     capture time (not its `ImageValues`, which go into `filter_values` as today, so they are not
     held twice). **`CatalogSearch::known` goes.** Each use takes the image's catalog identity from
     `TabFiles` and its rating, turn and XMP capture time from `details`; among them
     `begin_tab_metadata` (feeding `begin_known`), `catalog_answer_action`,
     `metadata_window_goes_offline`, the catalog thumbnails, `catalog_folder`,
     `draw_offline_catalog_rows`, `mark_missing`, `clear_missing`, Remove Missing, and the others
     the compiler names. `CatalogFileMetadata::same_image` becomes a comparison of identities.
     `is_offline(path)` asks the folder's flag. `note_written`, `note_rating`, `note_turn` and
     `Tabs::note_capture_written` write into `details`.
  4. **Moves:** `catalog_folder_moved` and `catalog_volume_moved` become `Tab` methods (they change
     the folder table's volume key, catalog folder and paths, and the search's kind), called from
     `main.rs` through `Tabs` rather than `catalog_tabs_mut()`.
  5. **Positions:** `load_catalog_files` fills `filter_values` from the details' values and the
     positions from the `CatalogEntry`s as it does today from `values` and `positions`; `map_state`
     stays on `filter_values`, so a position written (`set_written_position`) moves its pin as
     today. `set_written_position` also sets the image's `CatalogEntry.position`.
  6. **`catalog_hidden_exports(files: &TabFiles, links, missing, programs)`** takes identities from
     `files`; **`folder_labels(files: &TabFiles)`** makes one label per folder of the folder table.
     Their tests build a `TabFiles` with a catalog part through a test helper
     (`catalog_files_for_test(&[(volume, folder, name, entry)])` in `catalog_tab.rs`), which the
     tests in `tabs.rs`, `map_state.rs` and `main.rs` that build `CatalogFiles` by hand use too.
  7. **`run_query_with`** asks `Reader::hit_list` (T602) with today's cap (`CATALOG_HIT_LIMIT`, the
     newest by capture time as K-Q94) and then `Reader::hit_details` for the listed hits, in the
     same worker request. `Reader::query` is no longer used by the shell; it stays in
     `rawstride-catalog`.
  8. **Drive letters:** unchanged; no query runs again on a drive change today, and this task adds
     none.
- **Tests to add:**
  - in `tab_files.rs`: the catalog part stays in step through `take`, `keep`, `reverse_order` and
    `reorder_by`; `append_path` on a list with a catalog part is refused; identity by index and by
    path; a folder tab has none;
  - in `catalog_tab.rs`: `catalog_files` from a made-up `HitList` with a connected and an offline
    disk gives the paths, offline set, positions and values today's `catalog_files_*` tests
    expect; a hit with `None` details is left out.
  - **Existing tests:** a test that reads a removed field (`files.paths`, `files.offline`,
    `files.known`, `files.values`, `files.positions`, `search.known`) reads the same value from its
    new place, its expectation unchanged in meaning; one that set one image's volume key (in
    `main.rs`, around the stale-identity test) sets its folder's instead. The report lists each
    changed test.
- **Not in this task:** removing the cap; details fetched only for the rows shown (T607).
- **Rules:** `docs/tasks/README.md`. No new dependencies. No user-visible change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, §5.8's paths stored compactly, K-Q126); waits for T605 |
| 2026-12-18 | Blocked | Cold read: `catalog_tab_measure.rs` added; `details` defined (no values held twice); the `known` users named; moves and `note_*` writes placed; the map stays on `filter_values` so a written position still moves its pin; a hit without details left out; the catalog part's rules for each change, `drop_from_catalog_tabs` by `keep`; new signatures of `catalog_files`, `catalog_hidden_exports`, `folder_labels` and a test helper; the drive-letter point corrected (no rerun exists); how existing tests may change and the load run |
| 2026-12-18 | Open | T605 Done |
| 2026-12-18 | Ready for review | Catalog tabs use the compact hit list and retain the 10,000-hit cap. All ordinary checks passed (4747 passed, 146 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD cb1f5d795a6a9b0df6ec0c129f8d65b5938001dd`<br>`Tested state: files c34b3a241ae52fb7ef7e6561e98fec8f9c8bfe7cced5e75d8c082e6a7cd93c54`<br>`Tested state at end:`<br>`Tested state: HEAD cb1f5d795a6a9b0df6ec0c129f8d65b5938001dd`<br>`Tested state: files c34b3a241ae52fb7ef7e6561e98fec8f9c8bfe7cced5e75d8c082e6a7cd93c54`<br>`Tested state: unchanged during the run`. The optional repeated run stopped at the owner’s request after 17 complete rounds with no failures. |
| 2026-12-18 | Open | Review: sent back; the rest of the diff is approved as it is (points 1–8 done, tests kept in meaning, `drop_from_catalog_tabs` by `keep` gives the same current image and marks as `replace_files`). Left to do: (1) `TabFiles::is_offline(path)` looks the path up (`position`, a walk of its folder's images) also on a list without a catalog part, so a folder tab now pays per drawn cell (`CellMark::for_path`) and in `offline_in`, where it paid nothing before: return `false` at once without a catalog part, and where the index is known (the grid's cells, `CellMark`) use `is_offline_at(index)`. (2) `add_catalog_search_status` runs per frame and now counts the offline images over the whole list (before: `offline.len()`): count from the folder table (the images of the folders not connected), not per image. (3) The report lists each changed test, as **Tests to add** says; the log row did not. (4) `catalog_tab_measure.rs`: the doc comment's first line puts "and" inside one pair of backticks and runs past 100 characters, as does the comment before `held`. No `check.ps1` run by the reviewer (the code goes back) |
| 2026-12-18 | Ready for review | Folder tabs skip offline path lookups. Cell marks use the image index, and the status line sums offline folder sizes. Wrapped the measurement comments and checked the count through removal and clearing. All ordinary checks passed (4747 passed, 146 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 7ec81eb441ba85f98c293d1798439c4916e424ed`<br>`Tested state: files 1e66fab9d3a4c79108a16a031219e4faff796ce500f8ef062415dadc80680c28`<br>`Tested state at end:`<br>`Tested state: HEAD 7ec81eb441ba85f98c293d1798439c4916e424ed`<br>`Tested state: files 1e66fab9d3a4c79108a16a031219e4faff796ce500f8ef062415dadc80680c28`<br>`Tested state: unchanged during the run`<br>Tests added or changed by T606, including tests using adapted fixtures.<br>`tab_files.rs` · `catalog_entries_follow_removal_retention_and_order`, `catalog_paths_require_entries_and_replacement_can_open_a_folder_list`<br>`catalog_tab.rs` · `moving_a_volume_changes_matching_folder_scopes_and_only_renames_the_whole_disk`, `moving_a_volume_changes_known_keys_and_disk_names_in_all_photos`, `moving_a_volume_retires_its_conflict_key_even_without_a_disk_name`, `a_tab_keeps_its_current_image_when_the_moved_volume_gets_new_paths`, `moving_a_catalog_folder_updates_only_matching_tab_scopes_and_names`, `moving_a_catalog_folder_updates_known_identities_under_their_old_keys`, `catalog_files_follow_hit_order_and_keep_offline_hits_with_their_values`, `catalog_files_skip_a_removed_hit_and_its_links`, `catalog_files_keep_positions_by_connected_and_offline_path`, `catalog_files_keep_links_by_connected_and_offline_path`, `catalog_hides_confirmed_offline_exports_next_to_the_original_and_in_subfolders`, `catalog_hides_shared_exports_only_under_the_confirmed_raw_in_the_tab`, `catalog_candidate_exports_cannot_hide_other_exports`, `catalog_uses_the_first_eligible_original_with_an_active_profile`, `folder_labels_disambiguate_only_distinct_folders_with_the_same_name`, `offline_folder_labels_use_catalog_names_and_skip_the_disk_top`, `note_written_changes_only_the_written_paths_rating_and_turn`, `note_rating_and_note_turn_each_change_only_the_written_value`<br>`catalog_query.rs` · `run_query_resolves_only_unique_volume_keys_and_counts_omitted_hits`, `the_programs_own_queries_list_offline_images_except_for_missing_and_unreadable`, `query_reports_conflict_even_when_the_disk_has_no_hits`, `run_query_caps_connected_hits_but_keeps_their_total`, `run_query_caps_the_newest_hits_across_disks_and_in_an_offline_whole_disk_folder`, `missing_and_unreadable_keep_their_connected_only_results_with_listing_enabled`<br>`tabs.rs` · `catalog_tab_installs_positions_for_connected_and_offline_hits`, `catalog_tab_keeps_the_current_image_when_its_folder_moves`, `catalog_tab_stores_listed_and_found_counts`, `catalog_tab_shows_hits_and_replaces_them_while_keeping_its_view`, `catalog_tab_replaces_links_on_each_answer`, `folder_opening_and_catalog_ids_distinguish_catalog_tabs_from_empty_tabs`, `a_capture_write_updates_online_catalog_hits_and_reports_only_the_active_exif_filter`, `folder_sort_and_forget_leave_catalog_query_order_alone`, `known_exif_survives_file_reads_and_written_iptc_can_change_filtering`, `dropping_from_catalog_tabs_keeps_folder_listings_and_advances_the_current_image`<br>`map_state.rs` · `replacing_catalog_hits_keeps_the_map_state`<br>`main.rs` · `the_catalog_map_strip_uses_an_offline_thumbnail_and_its_position`, `a_reconnected_disk_and_new_catalog_hits_update_current_without_panning`, `a_catalog_map_draws_offline_hits_and_refits_for_search_and_filter_answers`, `a_catalog_tab_writes_its_connected_image_moves_its_pin_and_refuses_offline_alone`, `a_catalog_tab_reads_and_writes_only_its_connected_image_and_names_the_offline_one`, `set_on_map_is_shown_only_for_no_position_with_metadata_support_and_greyed_offline`, `no_tile_worker_starts_with_the_built_in_map_or_without_a_tile_folder`, `leaving_the_map_view_releases_its_textures_and_the_small_maps_stay`, `the_small_map_asks_for_zoom_15_tiles_only_after_the_inspectors_delay`, `the_attribution_is_drawn_in_both_maps_and_opens_the_copyright_page`, `the_catalog_filmstrip_only_requests_stored_thumbnails_after_a_step`, `disconnected_catalog_folders_list_images_and_show_the_disk_message_when_empty`, `failed_offline_image_is_never_marked_missing`, `mixed_catalog_tab_sorts_online_and_offline_images_using_catalog_values`, `the_current_offline_image_allows_filmstrip_requests_after_decode_fails`, `compare_draws_each_offline_side_and_keeps_its_thumbnail_after_reordering`, `query_reconnects_both_compare_sides_and_restores_the_preview_column`, `swapping_which_disk_is_connected_keeps_both_compare_images`, `offline_cells_and_inspector_send_no_file_reads_or_repaints`, `rating_a_returned_image_keeps_the_stored_mark_on_a_different_volume`, `a_failed_missing_removal_keeps_the_images_and_reenables_the_command`, `every_catalog_tab_refreshes_and_the_current_image_and_tab_ids_survive`, `a_thumbnail_failure_marks_only_a_file_missing_from_the_new_disk_after_done`, `a_restored_catalog_thumbnail_clears_missing_from_both_tabs`, `rating_key_refilters_and_persists_in_both_catalog_tabs`, `a_rating_answer_updates_both_catalog_tabs_from_an_unrelated_folder_tab`, `a_turn_answer_updates_both_catalog_tabs_from_an_unrelated_folder_tab`, `adjusting_capture_time_refilters_the_catalog_month_without_a_query`, `folder_writes_reach_a_catalog_hit_with_other_path_case`, `catalog_cells_prefer_the_live_export_and_fall_back_after_a_failure`, `catalog_export_cells_follow_preserved_names_stored_availability_and_view_settings`, `catalog_export_follows_its_raw_in_a_pair_and_when_the_disk_is_offline`, `an_offline_image_shows_the_catalogs_coordinates_without_reading_its_file`, `offline_preview_location_uses_catalog_coordinates_and_both_buttons`<br>`catalog_tab_measure.rs` · `catalog_tab_with_250000_hits` |
| 2026-12-18 | Done | Second review: the four points of the send-back done. `is_offline(path)` answers `false` at once without a catalog part; the grid's cells take `CellMark::for_file` with the index (`is_offline_at`); the status line counts offline images by `offline_count` over the folder table; the changed tests are listed; the measurement's comments wrapped. Accepted as they are: a path-only change on a catalog list is refused with `TooManyFiles` (point 1 allows an error; no caller adds to a catalog tab by path); `catalog_files` turns a `TooManyFiles` into a catalog error (needs over 4,294,967,295 hits); the test helpers `catalog_files_for_test` and `catalog_files_at_for_test` are exported, hidden from the docs, since the tests in `main.rs` use them. `catalog_tab_measure.rs` not run (ignored; not in "Done when"); T608 measures the whole process. No extra code review (one crate, eight code files). `check.ps1` all OK: 4747 passed, 146 ignored, 0 failed; no clippy warning. No change a user sees, so no `CHANGELOG.md` line. T607 set Open |
