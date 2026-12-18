# T609. ADR 0030 K9: a catalog tab follows the catalog without F5 — Blocked: waits for T608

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
     ends (a later follow answer for the same tab replaces a held one). An error answer to a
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
  - in `main.rs`: a follow answer arriving during a move is held and applied after it;
  - in `catalog_index.rs`: a commit with new images is reported, a thumbnail-only commit is not;
  - in `main.rs`, `mod search`, with `FOLLOW_INTERVAL` 0 and made-up images on a volume that is
    not connected (so no thumbnail read marks them missing): with All Photos open and two images
    marked, **an index run** that adds three images makes them appear without F5, the marking and
    the current image unchanged; one removed leaves; a rating written in the tab through the
    shell's own write (`catalog_after_write`, `add_written`) under a rating sort does not move the
    image after the follow answer; the Map view open over the tab keeps its view. Each wait names
    what it waits for ("no follow due or running, and the files contain X"; `docs/TESTING.md`
    §4.8), its failure says what it saw, and the load run of 30 is reported.
- **Not in this task:** the switch and its modes (T610).
- **Rules:** `docs/tasks/README.md`, `docs/TESTING.md` §4.8. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the load run of the new thread-following tests and
  the merge measurement's printed time and peak are in the log, and `git diff --stat` shows only
  the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, K-Q152); waits for T608 |
| 2026-12-18 | Blocked | Cold read: the trigger moved to the index's commits (`catalog_index.rs`, `catalog_shell.rs` added), thumbnail and marks batches left out; a follow query of its own kind, not raising `request`; per tab and active tab only, a repaint, the interval a field; the merge by identity with what happens to each part of the tab; Missing images and the Map view's fit decided by the owner (K-Q155, K-Q156); tests start from an index run and an own write; waits and load run |
| 2026-12-18 | Blocked | Chain review: follow answers held while a move or delete is busy; an error answer ignored and the follow due again; the merge one `TabFiles` method taking the new folder table; a follow answer counts for T607's rows without details; a merge measurement on 500,000 |
