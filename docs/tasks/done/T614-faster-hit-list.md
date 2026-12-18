# T614. ADR 0030 K9: the hit list within 1.5 s on 500,000 images — Done

- **Why:** T602 measured `Reader::hit_list` on 500,000 made-up images (median / slowest of five):
  Search by capture time descending 1.605 / 1.638 s, by name 1.783 / 1.966 s, the search text `a`
  2.500 / 2.531 s, one whole volume 0.725 / 0.727 s. A catalog tab must open in at most 2 s
  (K-Q126), and the list alone took more. The owner decided (2026-12-18, ADR 0030 §5.8) that the
  hit list gets at most 1.5 s of the 2 s, so the tab keeps 0.5 s. This task makes the hit list
  fast enough before T608 measures the whole tab. Chain: T602 → T603 → … → T607 → T612 → T614
  (this task; it may run beside T603–T612, since it changes only `rawstride-catalog`) → T608 → T609
  → T610 → T611 → T613.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/query.rs`,
  `crates/rawstride-catalog/src/query_tests.rs`, `crates/rawstride-catalog/tests/measure.rs`,
  `crates/rawstride-catalog/src/schema.rs` (only point 4's reader settings, if used),
  `docs/test-inventory.md`.
- **Model:** Opus — the SQL of a query over 500,000 rows within a time limit the owner decided,
  with the results unchanged.
- **What:** (find functions by name; line numbers move)
  1. **Find where the time goes first, then change.** On the measurement's catalog (T602's
     `hit_list_with_500000_images`) and with `EXPLAIN QUERY PLAN`, find what each part of
     `hit_list` costs: the counts statement, the hits statement (with and without the
     `normalized_name` subquery; for the search text `a`, which is shorter than three characters and
     so searched with `instr` by `reader.rs`' `search_condition`, not with `MATCH`), reading the
     rows into `HitList`, and the links statement. Timing added to the code for this is temporary
     and taken out before the report; the figures and the plans go in the log row.
  2. **Make every `hit_list` the measurement runs take at most 1.5 s as the median of five**
     (Search by capture time descending, by name ascending, the search text `a`, one whole volume).
     The figures before and after are measured on the same machine in the same sitting, since
     capture time descending is only 7 % over. Change how `rawstride-catalog` reads the list: the
     statements, how many times the filter and the search are evaluated (for example the counts
     taken from the same pass as the hits), the sort keys (for example the tie keys not built where
     they are not needed), and how the rows are read. Allowed and not:
     - `hit_list`, `hit_list_with_offline` and `hit_details` keep their signatures and give the
       same results: the same hits in the same order, the same counts, flags, positions and links;
     - **the order stays SQL's**, by `order_by`; the hits are not sorted again in Rust;
     - every statement runs inside the existing transaction, so the list is one snapshot;
     - a `TEMP` table or temporary view inside that transaction is allowed if it works on the
       reader's read-only connection; it is no schema change;
     - `HitList::heap_bytes()` of the first list is at most T602's 34,235,085 bytes.
  3. **`Reader::query` and `query_with_offline`** give the same results as before. They may use
     the same improvement where it is shared (`HitsSql`), but are not changed for their own sake.
  4. **No schema change, no new index and no new dependency.** The reader's connection settings in
     `schema.rs` (`temp_store`, `cache_size`) may change only if point 1 shows the sort spilling to
     disk, with the figures with and without it and the memory it costs in the log; they apply to
     every reader connection, so say which other readers that touches. If only an index or a
     schema change reaches 1.5 s, stop and report the figures with and without it: that is the
     owner's choice. Likewise if a query cannot reach 1.5 s at all: report the best figures and
     what takes the time; do not cut what the list holds.
  5. **The measurement:** `hit_list_with_500000_images` stays as T602 made it (each `hit_list` and
     `hit_details` as the median and the slowest of five, `heap_bytes()`, "within"/"over" 1.5 s).
     Nothing is asserted. Run it by hand as T602 says, before and after, and put both sets of lines,
     the parts of point 1, the CPU, the memory and Windows' version in the log row
     (`docs/TESTING.md` §4.6).
- **Tests to add:** in `query_tests.rs`, T602's tests unchanged and passing, and `query`'s own
  tests of the order and the counts unchanged and passing (a change in the shared `HitsSql` that
  broke both `query` and `hit_list` alike would pass the comparison, but not those). A new test
  comparing `hit_list` with `query` as T602's does, for the cases T602's does not hold: a search
  word of three or more characters (`MATCH`), two words, a search word only an unreadable image's
  file name holds, an empty `connected`, and a group of hits with the same capture time and folder
  but different names. For each statement whose SQL changes, an `EXPLAIN QUERY PLAN` test of the
  shape the change relies on, named in the log (for example the capture index used for the sort
  with a temporary B-tree only for the right part of the `ORDER BY`), as
  `hit_details_use_the_unique_indexes_without_a_scan` does.
- **Not in this task:** any change in the shell (`rawstride`); the tab's own time and memory
  (T608); `query`'s speed for its own sake; links, Missing, unreadable and offline images in the
  measurement (the made-up images have none; the tests cover them).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies; no schema change.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement (before and after, and the parts)
  is in the log, and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added after T602's review (the hit list over 1.5 s; owner, 2026-12-18); placed before T608. Its public interface is T602's unchanged, so the chain review's answers (T602–T613) still hold |
| 2026-12-18 | Open | Cold read: the search text `a` searched with `instr`, not `MATCH`, named; the parts measured temporarily, not printed for good (`measure.rs` cannot reach the private functions); before and after in one sitting; the heap limit T602's figure, no tolerance; the order stays SQL's, no sort in Rust; a `TEMP` table allowed inside the transaction; `schema.rs`' reader settings allowed only on a measured spill; the impossible plan examples (no temporary B-tree with the tie keys, the full-text table searched once) replaced; a new comparison test for `MATCH`, two words, an unreadable image's name, an empty `connected` and ties; `query`'s own order tests named as the guard for shared changes |
| 2026-12-18 | Ready for review | Unlimited lists count and keep hits from the same ordered rows. Text search drives the join from FTS, the sort derives the ASCII filename key directly and uses the stored key for Unicode, and editor links are read by matching the ordered list's image IDs.<br>**Machine and method.** Intel Core i7-9700K at 3.60 GHz, 32 GB RAM, Windows 11 Home 26H2 build 26300.10251. Release build with the same deterministic catalog of 500,000 synthetic images, 100 in each of 5,000 folders, generated before each timed run. Each line is the median and slowest of five reads in one reader. The catalog has no editor links, Missing rows or unreadable rows.<br>**Before.** The workspace initially referenced a missing `tab_files` module. The baseline used `cargo test --workspace --exclude rawstride --release --test measure -- --ignored --nocapture hit_list_with_500000_images`.<br>`hit_list, Search, capture time descending: 500000 hits, total 500000, 5000 folders, median 1.819 s, slowest 1.887 s (over 1.500 s, reported)`<br>`hit_list, Search, name ascending: 500000 hits, total 500000, 5000 folders, median 1.923 s, slowest 2.032 s (over 1.500 s, reported)`<br>`hit_list, Search text "a", capture time descending: 500000 hits, total 500000, 5000 folders, median 2.874 s, slowest 2.942 s (over 1.500 s, reported)`<br>`hit_list, Folder volume-1 "" (the whole volume), capture time descending: 250000 hits, total 250000, 2500 folders, median 0.787 s, slowest 0.804 s (within 1.500 s)`<br>`hit_details, 200 keys spread over the list: 200 found, median 0.002 s, slowest 0.007 s (within 1.500 s)`<br>`HitList::heap_bytes() of the first list: 34235085 bytes (34.2 MB)`<br>**Baseline profile**, median of five on the same catalog. In capture descending, name ascending, `a`, whole-volume order, seconds for counts / hits stepping with `normalized_name` / hits stepping with that key replaced by `NULL` / Rust conversion into `HitList` / links were `0.274 / 1.220 / 0.645 / 0.201 / 0.000`, `0.264 / 1.367 / 0.650 / 0.198 / 0.000`, `0.540 / 1.588 / 0.994 / 0.197 / 0.260`, and `0.153 / 0.516 / 0.244 / 0.096 / 0.000`. Each diagnostic run stepped the version without the name lookup before timing the real hits statement. Removing the key changes the diagnostic sort for Name.<br>**Baseline plans.** The unfiltered counts scanned `i` and looked up `f` and `v` by rowid. The volume counts searched the unique volume-key, folder-by-volume and image-by-folder indexes. The `a` counts built a list subquery from `SCAN search VIRTUAL TABLE INDEX 0:` with `instr`, then looked up images by rowid and checked unreadable filenames by the `image_values` primary key. Baseline hits used the volume, folder and image indexes and a full `TEMP B-TREE FOR ORDER BY` in all four cases. The `a` hits also built the FTS list subquery and a Bloom filter. The name lookup was a correlated `image_values` primary-key search (two in the Name plan). Replacing it with `NULL` removed those lookups and kept the full sorts. The links walked `editor_links` and looked up image, folder and volume by rowid for the non-text cases. For `a`, the links plan drove the `editor_links` primary key from the FTS list and reused that list for the image lookup.<br>**After.** `cargo test --workspace --release -- --ignored --nocapture hit_list_with_500000_images`.<br>`hit_list, Search, capture time descending: 500000 hits, total 500000, 5000 folders, median 0.984 s, slowest 0.996 s (within 1.500 s)`<br>`hit_list, Search, name ascending: 500000 hits, total 500000, 5000 folders, median 1.326 s, slowest 1.377 s (within 1.500 s)`<br>`hit_list, Search text "a", capture time descending: 500000 hits, total 500000, 5000 folders, median 1.279 s, slowest 1.292 s (within 1.500 s)`<br>`hit_list, Folder volume-1 "" (the whole volume), capture time descending: 250000 hits, total 250000, 2500 folders, median 0.479 s, slowest 0.480 s (within 1.500 s)`<br>`hit_details, 200 keys spread over the list: 200 found, median 0.002 s, slowest 0.007 s (within 1.500 s)`<br>`HitList::heap_bytes() of the first list: 34235085 bytes (34.2 MB)`<br>**Plan tests.** `uncut_hit_list_uses_the_capture_index_or_drives_a_search_from_fts` verifies `images_capture_time` with a temporary B-tree for the last four sort terms, a full temporary sort for Name, and a single FTS scan (`0:` for `instr`, `0:M1` for `MATCH`) followed by image rowid lookups without an ID list subquery. `hit_list_links_scan_the_link_primary_key_without_a_sort_or_search` verifies the ordered link scan and image and folder rowid lookups. `hit_list_matches_query_for_search_words_disconnected_volumes_and_capture_ties` checks the extra result cases. The reader settings and schema stayed as they were.<br>**Verification.** `check.ps1` passed with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. The run during the release build had nine timeouts in the application and metadata tests. The rerun after the measurement passed 4,741 tests, with 146 ignored and zero failures.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD ac54d0c02b0ea7b6f57d387a5bfdc83e59574936`<br>`Tested state: files e9d22d7d7eed83a37f32f7d813aa6f24bde564165f2d91355851b59730654d4a`<br>`Tested state at end:`<br>`Tested state: HEAD ac54d0c02b0ea7b6f57d387a5bfdc83e59574936`<br>`Tested state: files e9d22d7d7eed83a37f32f7d813aa6f24bde564165f2d91355851b59730654d4a`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`commit message hooks: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK`<br>`cargo doc --workspace --no-deps: OK` |
| 2026-12-18 | Done | Review (a Codex task; it ran beside T603's agent, which `reviewing.md` §7 point 5 does not allow, on the reviewer's word that the two could run together; its first `check.ps1` had nine timeouts under the load, its rerun was all OK). The diff follows points 1–5: an uncut list with a non-empty `connected` (or offline) reads the counts and the hits from one ordered pass; a search text drives the join from `search` by rowid (one row per image, so no duplicates where `IN` was); the order stays `order_by`'s, the name key computed in SQL for ASCII names (`trim` of the same six characters, `lower`, empty as NULL, equal to the stored `normalized_text`) and the stored key otherwise; the links read in one scan of `editor_links` by primary key; the cut list and an empty `connected` keep `HitsSql`. All four `hit_list` within 1.5 s (0.98, 1.33, 1.28, 0.48 s), `heap_bytes()` unchanged. No schema, index, setting or dependency change. Noted, kept here: the uncut list grows its vectors without the count known, so its peak while reading is above the final size until `shrink_to_fit` (T608 measures the working set); the links scan reads all of `editor_links` also for a small list; the name sort, 1.33 s, has the least margin. Reviewer's `check.ps1`: see T603's Done row (the same run); the ignored measurement not rerun (K9's end reruns it). `docs/test-inventory.md` had already been updated in the run. No change log line |
