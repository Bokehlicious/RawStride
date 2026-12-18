# T606. ADR 0030 K9: a catalog tab built from the compact hit list, the cap still on — Open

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
    changed test. A changed test that waits on the query worker gets the load run
    (`docs/TESTING.md` §4.8).
- **Not in this task:** removing the cap; details fetched only for the rows shown (T607).
- **Rules:** `docs/tasks/README.md`. No new dependencies. No user-visible change.
- **Done when:** `.\tools\check.ps1` is all OK, the load run of any changed worker test is in the
  log, and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, §5.8's paths stored compactly, K-Q126); waits for T605 |
| 2026-12-18 | Blocked | Cold read: `catalog_tab_measure.rs` added; `details` defined (no values held twice); the `known` users named; moves and `note_*` writes placed; the map stays on `filter_values` so a written position still moves its pin; a hit without details left out; the catalog part's rules for each change, `drop_from_catalog_tabs` by `keep`; new signatures of `catalog_files`, `catalog_hidden_exports`, `folder_labels` and a test helper; the drive-letter point corrected (no rerun exists); how existing tests may change and the load run |
| 2026-12-18 | Open | T605 Done |
