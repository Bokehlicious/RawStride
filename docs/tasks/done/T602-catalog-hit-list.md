# T602. ADR 0030 K9: the catalog's whole hit list in compact form, and details for some rows — Done

- **Why:** ADR 0030 K-Q126 (owner, 2026-12-13) and §5.8 (owner, 2026-12-18): the cap of 10,000
  hits is removed; a catalog tab holds every hit by path, stored compactly (each folder once, with
  its disk's volume key; per image its folder and file name), and fetches values only for the rows
  shown. Today `Reader::query` gives every hit as a `Hit` with all its values and links, which cost
  675 MB for 250,000 hits (T479). This task gives the catalog's side: the whole list, small, and
  the details of chosen rows. Chain: T602 (this task, the first) → T603 → T604 → T605 → T606 →
  T607 → T612 → T608 → T609 → T610 → T611 → T613.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/query.rs`,
  `crates/rawstride-catalog/src/lib.rs` (exports), `crates/rawstride-catalog/src/query_tests.rs`,
  `crates/rawstride-catalog/tests/measure.rs`, `tools/check.ps1` (the skipped list),
  `docs/test-inventory.md`.
- **Model:** Opus — the SQL of a query over 500,000 rows within a time limit the owner decided, in
  one snapshot with the counts.
- **What:** (find functions by name; line numbers move)
  1. **`Reader::hit_list(&Query) -> Result<HitList, CatalogError>`** and
     **`hit_list_with_offline`**, with the same scopes, filter, rating filter, sort (in the order
     `order_by` gives, K-Q58), descending, `connected` and `limit` (the newest by capture time
     when cut, K-Q94) as `query` and `query_with_offline`, giving **the same hits in the same
     order**, and the same counts (`total`, `not_connected`, `missing`), all in one snapshot.
     `read_hits`'s counts, `hits` CTE, `order_by` and limit ("kept") SQL are shared by both, not
     copied. `HitList` holds:
     - `volumes: Vec<HitVolume>`: each volume key of the hits once, with whether it is in
       `connected`;
     - `folders: Vec<HitFolder>`: each hit folder once, as (index into `volumes`, the folder's path
       from the volume's root as stored);
     - `hits: Vec<HitEntry>`: per hit, in order,
       `HitEntry { folder: u32, file_name: String, flags: HitFlags, position: Option<(f64, f64)> }`,
       with `HitFlags` (one byte) answering `missing()`, `unreadable()` and `rejected()` (stars −1);
     - `links: Vec<(u32, Vec<HitLink>)>`: only for hits with editor links, as `Hit::links` has
       today, with `export_preserved`. **Read in one statement** over the hits joined to
       `editor_links`, ordered by image and position (not `LINKS_BY_ID` per hit), and
       `EXPORT_BY_PATH` only for links with an export file; Missing hits have no links, as today;
     - the counts.
     No `ImageValues`, label, stars, orientation or XMP capture time per hit. More than `u32::MAX`
     folders or hits gives `CatalogError::InvalidRecord(..)` (no new variant), not a panic.
     `HitList::heap_bytes()` is the sum of the capacities of every `String` and `Vec` it holds.
     `lib.rs` exports `HitList`, `HitVolume`, `HitFolder`, `HitEntry`, `HitFlags`, `HitKey` and
     `HitDetails`.
  2. **`Reader::hit_details(&[HitKey]) -> Result<Vec<Option<HitDetails>>, CatalogError>`**, where
     a `HitKey` is (volume key, folder, file name): in one snapshot, for each key in order, `None`
     when no such image is in the catalog, else its stars, label, orientation, XMP capture time,
     unreadable and missing flags, and its `ImageValues` built as `Reader::query` builds a hit's
     today (`values_with_numbers` and the text fields, unreadable images without values). It uses
     the `UNIQUE (volume_id, path)` and `UNIQUE (folder_id, file_name)` indexes, no scan.
  3. `Reader::query` and `query_with_offline` stay unchanged (the shell moves off them in T606
     and T607).
  4. **The measurement:** in `tests/measure.rs`, `write_made_up_catalog` and `write_catalog` take the
     number of folders (the 250,000 test keeps 2,500 folders of 100, unchanged); an `#[ignore]`
     test `hit_list_with_500000_images` writes 5,000 folders of 100 (500,000 images) and prints,
     each as the median and the slowest of five runs: `hit_list` over `Scope::Search` with no
     condition sorted by capture time descending, the same sorted by name, the same with the search
     text `a` (most images), `hit_list` with `Scope::Folder { volume_key: "volume-1", folder: "" }`
     (the whole of one made-up volume, about half the images), and `hit_details` for 200 keys
     spread over the list; and `HitList::heap_bytes()` of the first; `connected` is both volumes, as
     in `measure_library_and_scopes`. `write_catalog`'s images/s line uses folders × 100, not
     `IMAGE_COUNT`. The made-up images have no links and none is missing or unreadable, so the log
     says links are not measured. `write_made_up_catalog`'s doc comment says which copy in
     `catalog_tab_measure.rs` follows it (T608 updates that copy). Nothing is asserted. Run it by hand with
     `cargo test --workspace --release -- --ignored --nocapture hit_list_with_500000`, the output
     sent to a file outside the repository, and put the lines, the CPU, the memory and Windows'
     version in the log row (`docs/TESTING.md` §4.6). The whole tab's limit is 2 s (T608); a
     `hit_list` slower than 1.5 s is reported, not corrected here. `tools/check.ps1` gets the
     name in `$skippedIgnoredTests`.
- **Tests to add:** in `query_tests.rs`:
  - for every `SortBy`, both directions, every scope (Search, a folder, Last Import, Undated,
    Missing, Unreadable), with and without offline, with a search text, a metadata filter and a
    rating filter, and with a limit below the total: `hit_list` gives the same images (volume key,
    folder, file name) in the same order, and the same counts, as `query`;
  - the flags and positions match the stored rows; links only for hits with links, equal to
    `query`'s;
  - `hit_details` gives the same stars, label, orientation, XMP capture time and values as `query`'s
    hit for the same image, `None` for a key not in the catalog, and keeps the keys' order;
  - a hit list's folders and volumes are each listed once;
  - `EXPLAIN QUERY PLAN` of the `hit_details` statement shows no SCAN of `images` or `folders`, as
    the existing plan test of `VALUES_BY_ID` does.
- **Not in this task:** any change in the shell (`rawstride`); the cap's removal (T608).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies; no schema change.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q126, §5.8's paths stored compactly); the first of the chain, Open after the cold reads and the chain review |
| 2026-12-18 | Blocked | Cold read: links in one statement, not per hit; the types, exports and the overflow error named; the order as `order_by` gives it; `heap_bytes` defined; an `EXPLAIN QUERY PLAN` test for `hit_details`; the measurement's folder scope, `connected`, images/s line and what it does not cover (links) named |
| 2026-12-18 | Open | Chain review (T602–T613): T612 moved before T608, so the measurements run on the scaled delete; T607's answers applied by `HitKey`, error answers retried, a waiting command holds paths; T608 measures the peak of the marked images' paths, leaves its catalog for `latency.ps1` and names it as the reviewer's run with the owner; T609's follow answers held while a move or delete is busy, error answers ignored, the merge one `TabFiles` method with a measurement; T610 finds Details and follow answers by id, a hidden tab never active, the switch held during a delete or move, late answers dropped; T611 a reused tab's current at once; T613's targets fixed as paths at the confirmation, its tab read by id; Undo by path (T607, T612); K9 ends with the reviewer rerunning the measurements, `latency.ps1` with the owner, then the hand check |
| 2026-12-18 | Ready for review | Agent: `hit_list`, `hit_list_with_offline` and `hit_details` in `query.rs`, the counts, `hits` CTE, `order_by` and kept SQL shared with `read_hits` (`HitsSql`); links in one statement (plan: `SCAN e`, then primary keys, no temporary sort); 5 tests in `query_tests.rs`; `hit_list_with_500000_images` in `measure.rs` and in `$skippedIgnoredTests`; `docs/test-inventory.md`. Measurement (`cargo test --workspace --release -- --ignored --nocapture hit_list_with_500000`, Intel i7-9700K, 31.9 GB, Windows 11 Home 10.0.26300; 500,000 images in 5,000 folders, `connected` both volumes; median / slowest of five): write 263.777 s (1895.540 images/s); `hit_list` Search capture time descending 1.605 / 1.638 s; Search name ascending 1.783 / 1.966 s; Search text `a` capture time descending 2.500 / 2.531 s (500,000 hits); Folder `volume-1` `""` 0.725 / 0.727 s (250,000 hits); `hit_details` 200 keys 0.002 / 0.007 s; `heap_bytes()` 34,235,085 bytes. Three `hit_list` runs are over 1.5 s and the search text `a` is over the tab's 2 s: reported, not corrected (T608). Links not measured. check.ps1: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 3f81970dbd161726290b9c4f1e84a5ec3442d571`, `files f2fddf2ee88c7cf90d759439afb7d4dcf9b873f60258f8732e1c3250b7429d35`, unchanged during the run; all OK, 4733 passed, 146 ignored, 0 failed |
| 2026-12-18 | Done | Review: the diff follows points 1–4 and every test asked for; `query`'s counts, hits CTE, order and kept SQL shared through `HitsSql`, not copied; `order_by` ends in a total order (file name, volume key), so the two statements give ties in the same order; no panic paths; `hit_details`' plan without a scan. Noted, kept here: the links statement scans all of `editor_links` (`CROSS JOIN`), also for a small scope; milliseconds at today's link counts. No extra code review (one crate, seven files). Reviewer's `check.ps1`: `Mode: ordinary`, `PW_TESTDATA: set`, the same `Tested state` as the agent's, unchanged during the run; all OK, 4733 passed, 146 ignored, 0 failed, no warnings. The ignored measurement was not rerun (K9's end reruns it). Leftover: the hit list over 1.5 s (up to 2.5 s with the search text `a`) → T614, before T608 (owner, 2026-12-18, ADR 0030 §5.8). No change log line (no change a user sees) |
