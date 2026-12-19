# T609. ADR 0030 K9: a catalog tab follows the catalog without F5 — Done

- **Why:** ADR 0030 K-Q152 (owner, 2026-12-18; changes K-Q56): the tab follows the catalog
  without F5. Newly indexed images appear in their place in the sort order and removed ones leave;
  the marking, the current image and the scroll position stay, as in a folder tab when the folder
  watch sees new files. Chain: T602 → … → T608 → T609 (this task) → T610 → T611 → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/catalog_shell.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/browse.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tab_files.rs` (the merge),
  `crates/rawstride/src/catalog_tab_measure.rs`, `crates/rawstride/src/main.rs`,
  `tools/check.ps1` (the skip list), `docs/test-inventory.md`.
- **Model:** Opus — answers from the query worker arriving while the user works in the tab, a
  signal from the index's writes, and a merge that must keep the marking and the current image.
- **What:** (find functions by name; line numbers move)
  1. **What starts a follow:** (a) a committed index batch that adds, changes or removes images —
     the index's writes go through `write_with_receipt` and are seen only in
     `Run::collect_writes` (`catalog_index.rs`); it reports such a commit to the shell (thumbnail
     batches, `SetThumbnail`, and batches of marks only are not reported); this covers new images
     and RawStride's own writes sent through `catalog_index.add_written`; (b) a numbered batch in
     `poll_catalog` whose `WriteReport` has `upserted` or `removed` above 0. A batch whose only
     change is `missing_changed` starts none (point 4).
  2. **The follow query:** every open catalog tab is then due one. It is a request of its own kind
     (a `follow` marker on `QueryRequest` and in `catalog_query_running`): it does **not** raise
     the tab's `request` number or clear its `error` or deferred answer, and a user's query (a
     search, a filter, F5, a sort) replaces a waiting follow query and makes an answer of a follow
     already sent be dropped. At most one follow per tab is in flight; the next for that tab is sent
     no sooner than `FOLLOW_INTERVAL` (2 s, a shell field so the test fixture can set 0) after
     that tab's previous answer; only the active tab follows at once, an inactive tab is due one
     when it is activated. A due follow asks for a repaint after the interval
     (`request_repaint_after`), so it is sent without user input. A follow answer does not clear
     `catalog_value_lists`. It is held by `catalog_answer_held` like any other answer while a
     move, a delete, the capture window or a metadata-window save is busy, and applied when that
     ends (a later follow answer for the same tab replaces a held one), except as the next
     sentence says. **When a move or a delete takes images out of catalog tabs**
     (`drop_from_catalog_tabs`), every held follow answer and every follow answer still on its way
     for those tabs is thrown away when it comes, and each such tab is due a follow again (ADR 0030
     K-Q152, owner, 2026-12-19): an answer read before the move's or delete's catalog write would
     otherwise put the moved or deleted images back under their old paths. An error answer to a
     follow is ignored (no error shown, the list kept) and the tab is due a follow again after the
     interval. A follow answer counts as "the next answer" for T607's rows without details.
  3. **The merge:** a follow answer does not replace the list as `load_catalog_files` does.
     Images are matched by catalog identity (T606), not by path. Images in both lists keep their
     old order (an own write moves no image, U14-Q5) and their details, and take the new answer's
     `CatalogEntry` (flags, position) and links; images only in the new list are inserted where it
     puts them, after the nearest image before them that the old list also has (at the start if
     none); images only in the old list leave, as a delete does (`drop_from_catalog_tabs`'s rules
     for the current image). It is one named `TabFiles` method in `tab_files.rs` that builds the
     new list in one pass and takes the answer's folder table (paths and connected flags), so a
     folder that moved or a volume that came back shows its new form. It runs in linear time (a
     map by identity) on the window thread.
     Afterwards: the `Selection`'s indexes are remapped to the same images; the current image is
     kept; the contact sheet keeps its first fully shown row through `anchor_from_note`/
     `grid_anchor` (T242) when the tab is active; `missing` keeps the images still listed,
     `exports_hidden` and `labels` are made again, `capture` and `filter_values` drop the images
     that left; then, for the active tab, `load_tab`'s refresh of the shown list,
     `loupe_follows_visible` and `follow_catalog_metadata_window` run as after a query answer.
  4. **K-Q155, Missing images** stay in the tab with their mark until F5 or a user's query, as
     today (K-Q83): the worker answers a follow query with `Reader::hit_details` of the tab's
     images the new list leaves out; one whose details say Missing is kept (and added to the tab's
     `missing` set), one gone from the catalog (`None`) or no longer matching leaves.
  5. **K-Q156, the Map view** following all places (`map.view` is `None`) does not fit itself again
     on a follow answer: it stays where it is until the user steps, clicks or presses Show All, as
     L3-Q17.
  6. A query the user starts still replaces the list as today. F5 stays and is such a query.
  7. **Measurement** (`catalog_tab_measure.rs`, ignored, in `check.ps1`'s skip list as T608's):
     one follow merge into a tab of the made-up 500,000 with 1,000 new images and 1,000 removed,
     5,000 marked; the time (limit 200 ms, the window thread) and the peak memory are printed and
     the limit asserted; the failure names both.
- **Tests to add:**
  - in `tabs.rs` / `browse.rs`: the merge keeps the old order of kept images, inserts new ones after
    their nearest kept predecessor (and at the start), drops removed ones, remaps the marking,
    keeps the current image when it moved index, keeps a Missing image, and matches an offline
    image whose path form changed by identity;
  - in `catalog_query.rs`: a follow is not sent while one is in flight, waits the interval after
    the tab's answer (time given to the function, not slept), is replaced by a user's query, and
    after an error answer is due again;
  - in `main.rs`: a follow answer arriving during a move is held and applied after it; a follow
    answer held, or on its way, when a move takes images out of the tab is thrown away, the moved
    images do not come back, and the tab is due a follow again;
  - in `catalog_index.rs`: a commit with new images is reported, a thumbnail-only commit is not;
  - in `main.rs`, `mod search`, with `FOLLOW_INTERVAL` 0 and made-up images on a volume that is
    not connected (so no thumbnail read marks them missing): with All Photos open and two images
    marked, **an index run** that adds three images makes them appear without F5, the marking and
    the current image unchanged; one removed leaves; a rating written in the tab through the
    shell's own write (`catalog_after_write`, `add_written`) under a rating sort does not move the
    image after the follow answer; the Map view open over the tab keeps its view. Each wait names
    what it waits for ("no follow due or running, and the files contain X"; `docs/TESTING.md`
    §4.8), and its failure says what it saw.
- **Not in this task:** the switch and its modes (T610).
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the merge measurement's printed time and peak are in
  the log, and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q152); waits for T608 |
| 2026-12-18 | Blocked | Cold read: the trigger moved to the index's commits (`catalog_index.rs`, `catalog_shell.rs` added), thumbnail and marks batches left out; a follow query of its own kind, not raising `request`; per tab and active tab only, a repaint, the interval a field; the merge by identity with what happens to each part of the tab; Missing images and the Map view's fit decided by the owner (K-Q155, K-Q156); tests start from an index run and an own write; waits and load run |
| 2026-12-18 | Blocked | Chain review: follow answers held while a move or delete is busy; an error answer ignored and the follow due again; the merge one `TabFiles` method taking the new folder table; a follow answer counts for T607's rows without details; a merge measurement on 500,000 |
| 2026-12-19 | Open | T608 done; the cold read and chain review notes above stand |
| 2026-12-19 | Ready for review | Done by the agent. Owner's answers: `CaptureTimes::retain` added in `sort.rs` (outside the list); after a follow merge on the active tab the shown list is refreshed with thumbnails kept (`active_changed(false)`), a full `load_tab` only when a kept image's path changed form. Follow answers are also held while a compare is open. `folder_labels` now calls `list_names` only within groups of folders with the same name (same labels, linear). Merge measurement `follow_merge_into_a_tab_of_500000` (release, by hand): median 0.100 s, slowest 0.105 s (limit 0.200 s); peak above the working set before at most 71.6 MB; its state `HEAD 7e2d0e3de9981a04e8f954bc6edbb880016c331b`, files `c6b8c7cf17f384fc1d09d477e1beed1debe8b12f06fe8556f6e10c0907539aa8`. `check.ps1`: all OK, 4797 passed, 151 ignored, 0 failed; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 7e2d0e3de9981a04e8f954bc6edbb880016c331b, files c6b8c7cf17f384fc1d09d477e1beed1debe8b12f06fe8556f6e10c0907539aa8, unchanged during the run |
| 2026-12-19 | Open | Review: sent back. The reviewer's `check.ps1` on the same state: all OK, 4797 passed, 151 ignored, 0 failed, no clippy warnings. `sort.rs` outside the list (the owner's answer, noted). Extra code review (`/code-review`, reviewing.md §8 point 3), checked against the code by the reviewer; left, each with a test: (1) **a stale follow answer brings moved or deleted images back** under their old paths (also found by the reviewer): the owner decided the rule now in point 2 and ADR 0030 K-Q152; (2) a held follow answer is applied only at the next input: nothing asks for a repaint when the hold ends, unlike `catalog_query_deferred` in `update`; (3) record batches still in flight when `CatalogIndex::stop` drops the `Run` commit without being reported (`records_committed` is set only in `collect_writes`), so their images stay out of the tab until F5: count them as committed; (4) Show All can be undone by a follow answer in the next frame: `map_drawn_view` is saved before the `show_all` branch sets `map.view` to `None`, so the merge pins the view from before Show All (K-Q156); (5) a follow that changes only links or Missing marks (`changed` false) leaves `exports_stale` unset, so hidden exports follow the old links: set it after every merge into the active tab. Not asked: the measurement covers `Tab::follow_catalog` only, not `catalog_keys()` when sending or the refresh after it |
| 2026-12-19 | Ready for review | Review points done, each with a test (the Show All and exports tests checked to fail without their fix): (1) a tab that a move or a delete took images out of (`drop_from_catalog_tabs`) throws away its held follow answer and one on its way (`follow_stale`, `follow_after_drop`, `follow_thrown_away`) and is due a follow again; besides, no follow is sent while the shell's own catalog removes of a move or delete are not committed (`catalog_follow_after_write`), so the follow sent again cannot read before them either; (2) `repaint_for_held_answers` asks for a frame when a held follow answer can be applied; (3) `CatalogIndex::stop` keeps the receipts of record batches in flight and `take_images_committed` reports them when they commit (a failed one is not); (4) the Show All frame keeps no `map_drawn_view`; (5) `exports_stale` set after every merge into the active tab. Merge measurement `follow_merge_into_a_tab_of_500000` (release, by hand) on this state: median 0.100 s, slowest 0.101 s (limit 0.200 s); peak above the working set before at most 71.9 MB. `check.ps1`: all OK, 4804 passed, 151 ignored, 0 failed, no clippy warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 7e2d0e3de9981a04e8f954bc6edbb880016c331b, files 31f8ea789afc702c3e9271ea3878cea88df715ba6ce44ddac81155afd01c38c1, unchanged during the run |
| 2026-12-19 | Done | Review: the five points checked against the code and their tests (a held or travelling follow answer thrown away after a move or delete, and no follow before the shell's own removes commit; a repaint for held answers; a stopped run's record batches reported; no kept view in the Show All frame; `exports_stale` after every merge). The reviewer's `check.ps1` on the same state: all OK, 4804 passed, 151 ignored, 0 failed, no clippy warnings. The owner's decision is in ADR 0030 K-Q152 (2026-12-19). Leftovers: the measurement times `Tab::follow_catalog` only, not `catalog_keys()` or the refresh after it, which `docs/test-inventory.md` says; nothing for `known-limits.md`. Change log: a line under Changed. T610 Open |
