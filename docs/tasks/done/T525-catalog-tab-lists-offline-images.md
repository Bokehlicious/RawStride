# T525. A catalog tab lists the images of disks not connected, and nothing reads or changes them — Done

- **Why:** ADR 0030 K-Q90, K-Q93, K-Q94, K-Q97 and K-Q111 (owner, 2026-12-09 to 2026-12-11). T524
  lets the query return the images of disks not connected. This task, the second of K6d's chain 1
  (T524 → T525 → T526 → T527 → T528 → T529), puts them in a catalog tab's list and makes sure that
  nothing reads their files, asks the metadata or thumbnail workers about them, or writes or
  deletes them. How a cell, the loupe and the refusing texts look is T526–T529. **The feature is
  switched off for the user until T529** (point 3): the program must work after every commit of
  the chain, and until T529 an offline image would be listed unmarked, a loupe on it would be
  wrong and commands would skip it silently (chain review, 2026-12-11). The tests of T525–T528
  turn it on; T529 turns it on for good, and the owner's hand check of K6d follows.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_tab.rs`,
  `crates/rawstride/src/catalog_query.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/catalog_text.rs`,
  `crates/rawstride/src/lib.rs` (exports only), `crates/rawstride/tests/catalog_tab_measure.rs`
  (only the assertion on `files.not_connected`, near line 386), `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — the one central rule is used in more than ten places, and background reads
  must not start for these images.
- **What:**
  1. **The path of an offline image (`catalog_tab.rs`).** A tab lists paths (`Tab.files`), so an
     image on a disk not connected gets a made-up one:
     `offline_image_path(volume_key: &str, folder: &str, file_name: &str) -> PathBuf`, of the form
     `\\?\RawStrideOffline\<the volume key's UTF-8 bytes in lower-case hexadecimal>\<folder>\<file
     name>` (folder as the catalog stores it, backslash separated, empty for the disk's top). The
     hex makes two keys never share a path. The path never exists and nothing opens it; Windows
     fails such a path at once, without a network lookup.
  2. **`CatalogFiles` and `CatalogSearch` (`catalog_tab.rs`).** Both get
     `offline: HashSet<PathBuf>`. `catalog_files(hits, letters)` makes a path for every hit that is
     not connected (`Hit.connected == false`, T524) **or** whose volume key has no letter in
     `letters`, with `offline_image_path`, adds it to `paths`, `values` and `known` like any other
     hit and to `offline`. A disk that several connected drives claim (`Conflict`) has its key in
     neither `letters` nor `connected`, so its images are listed offline too although the disk is
     plugged in (K-Q110; T527 gives the text "not unique"). `CatalogFiles.not_connected` is
     removed and its users follow (`catalog_query.rs`, the helper in `tabs.rs` near 884–889,
     the tests in `catalog_tab.rs` near 217 and `tests/catalog_tab_measure.rs` near 386). The
     hits of `Missing` and `Unreadable` come from `Reader::query` (all `connected: true`, every
     letter present), so `catalog_files` makes no offline path for them. The calls `catalog_files(vec![], &HashMap::new())` in `main.rs` (near 4284
     and 4511) keep working. `CatalogSearch::is_offline(&self, path: &Path) -> bool` is the one
     question every place below asks; no code recognises the `\\?\RawStrideOffline` form itself.
  3. **The query asks for them (`catalog_query.rs`), behind a switch.** `pub(crate) const
     LIST_OFFLINE_IMAGES: bool = false;` and `run_query_with(reader, request, drives,
     list_offline: bool)`, which holds the body; `run_query(reader, request, drives)` is
     `run_query_with(.., LIST_OFFLINE_IMAGES)` and is what the program calls (`run_request`).
     While the switch is `false` the answer is exactly today's (offline images not listed,
     `not_connected` counted as today); T529 sets it `true`. With `list_offline` true,
     `run_query_with` calls
     `Reader::query_with_offline` for every kind but `Missing` and `Unreadable`, which stay on
     `Reader::query` and behave exactly as today (their `not_connected`, "not shown", stays). For
     the other kinds: `files.found = hits.total`, `files.listed` the number of paths, and the
     `not_connected` returned is 0: the images the cap cut are in the cap's own "listed of found"
     text (K-Q94: the images the cap cut show only as `found > listed`, "Showing N of M
     images"), and a disk's images are listed, not "not shown". `folder_disconnected` stays.
  4. **The tab keeps the set (`tabs.rs`).** `Tab::load_catalog_files` (near 113–151, which
     `open_catalog` also uses) clears `catalog.offline` beside `catalog.missing.clear()` (near
     138) and fills it from the answer before `files.known` is moved (near 148). A tab whose query runs again after a disk is connected (K-Q111) gets ordinary paths
     for those images and no offline ones; the tab is the same tab.
  5. **Nothing reads, asks or changes an offline path (`main.rs`).** Each of these skips a path for
     which `is_offline` is true; the report lists each place found with what it does:
     - the file thumbnail requests of the contact sheet (near 7716–7731) and of the filmstrip
       (near 10909–10924): the skip comes before `read_orientation`, `added_files.note_requested(
       path, file_stamp(path))` (which reads the file system), `thumb_grid.mark_requested` and
       `thumb_worker.request`; the cell stays unrequested and shows its stored thumbnail, and the
       loop does not make a request for it each frame (the report says how it is skipped);
     - `follow_inspector` (near 9980–10038: `exif.request`, `metadata.inspector_request`,
       `histograms.request`, `camera_data_request`);
     - `follow_filter_values` (near 5282–5380: the exif reads through `request_captures` and the
       IPTC reads through the metadata worker, `iptc_chunk` in `filter_values.rs`): an offline
       path is not read; the catalog's `values` are all it has;
     - `mark_missing` (near 3891; the guard is its first lines) and `mark_missing_after_failure`
       (near 3968; the guard comes before its `symlink_metadata` call): an offline path is never
       marked Missing (an explicit test, although `window_disk` already refuses the form today);
     - `key_targets` (near 11044): it leaves offline paths out, so every command that takes its
       targets from it (rating and label keys, rotate, Open in, Delete, Move Picked, the capture
       time command, Apply Template) never sees one. T529 gives the texts. A key with the current
       image offline and nothing marked finds no target and does nothing, silently, until T529;
     - the report lists, from a search of every use in non-test code of `tab.files`, `.targets(`,
       `frame.path` and `core.path`, what each does with an offline path (T529 and T527 repeat
       the search for their own commands and views);
     - checked and left alone, with the reason in the report: Delete Rejected (it returns at once
       for a catalog tab: `tab.folder` is `None`, near 11727), Remove from Catalog (Missing tab
       only, near 4215–4244), `capture_reread_paths` (after a write answer only) and
       `request_capture_times` (excludes catalog tabs, near 5213).
     A use that opens a file and cannot be made to skip it: stop and ask. Not here (named so they
     are not forgotten): the loupe's file load, `editor_crop_request` and `focus_point_request`
     in the loupe's drawing (near 14674, 14687, which take the core's path), `hold_current_image`
     and `shown_export`, the inspector's heading and folder (T527, T528); the metadata window, Show in
     File Explorer, Go to Folder, `open_capture_window`'s reference image (T529).
  6. **The status line (`main.rs` near 5552, `catalog_text.rs`).** For a kind other than
     `Missing` and `Unreadable`, `search.not_connected` is 0, so "N images not shown: their disk
     is not connected" is not said. A new part `catalog_offline_listed_text(count)`: "N images on
     disks not connected" ("1 image on a disk not connected"), is shown while the tab lists any
     offline image (`count` is `catalog.offline.len()`, the offline images in the list, not those
     left after a filter); it is added after the cap's "Showing N of M" part. One function, the
     number inside (`README.md` rule 13). `catalog_search_not_connected_text` stays for the two
     kinds that use it. With a filter that hides every image the existing disk message of a
     disconnected folder (near 7966–7969) may still show: accepted.
  7. **Glossary.** `docs/glossary.md` gets "Offline" (the mark on an image whose disk is not
     connected), if it lacks it.
- **Existing tests whose expectations change** (rule 5 allows it here, and only for these): the
  tests near `main.rs` 27576–27614 (`disconnected_catalog_folders_show_the_disk_message_…`: a
  disconnected disk's folder now lists its images and `search.not_connected` is 0; the folder
  message stays only when the tab lists nothing), `catalog_query.rs` 433–485 (the offline paths are
  listed, `found` is the total), `catalog_tab.rs` 190–265 (the lost disk is listed offline, and the
  `Hit` literal has T524's `connected`), `tabs.rs` near 887. Each change is named in the report.
- **Tests to add** (every test that needs an offline image calls `run_query_with(.., true)` or
  builds the tab's `CatalogFiles` directly; one test shows `run_query` with the switch off gives
  today's answer):
  - an offline cell with no stored thumbnail, drawn for 10 frames: no spinner and no repaint
    request (a cell that is never `Ready` must not keep the grid repainting);
  - `offline_image_path`: distinct for two keys that differ in punctuation (`{1234-ABCD}` and
    `[1234-ABCD]`), two folders and two file names; `std::fs::metadata` and `canonicalize` on it
    fail in under 2 s (the bound is in the test);
  - `catalog_files`: a connected and an offline hit give two paths, `offline` holds the second,
    `known` both, a hit without a letter is offline;
  - `run_query` with a drive list of one connected and one disconnected disk: both listed,
    `found` the total, `not_connected` 0; with a small limit (as `run_query_caps_*` does) the
    cap's newest are listed whatever disk they are on and `found` is the total (K-Q94, K-Q97: a
    whole-disk folder lists the disk's newest); `Missing` and `Unreadable` still list connected
    images only and keep their `not_connected`;
  - a catalog tab test through `main.rs`'s test window (as 27576): the disconnected disk's folder
    lists its images; the status line has the new part and not the old one; with the tab's disk
    connected again and the query run again the images are ordinary and `offline` is empty;
  - an offline image is never marked Missing: with the tab drawn, and with a load failure forced
    through `mark_missing`, `mark_missing_after_failure` and `preview_missing` (near 4072),
    `catalog_missing_writes` is 0, `search.missing` is empty and the catalog's `missing` row is
    unchanged;
  - no request reaches `thumb_worker`, `exif`, `metadata`, `histograms` or the camera-data
    reader, and no `file_stamp`, `note_requested` or `mark_requested` is made, for an offline
    path, in a grid and in a filmstrip, with the current image offline and the right column open;
    the same with a filter active (`follow_filter_values` reads nothing for it);
  - `key_targets` leaves an offline image out of a marked set (two connected, one offline: two);
    a rating key on it writes only the connected ones, and with only offline images marked writes
    nothing (through the key, not the inner function);
  - `run_query` with a duplicate volume key (`Conflict`): its image is listed offline (the test
    near `catalog_query.rs` 433 now expects `conflict.jpg` and `offline.jpg` listed);
  - `run_query` for `Missing` and `Unreadable` with an offline-only catalog: no offline path,
    `found` equals `total`, `not_connected` as before;
  - the status line's new part, singular and plural (`catalog_offline_listed_text(1)` and
    `(12)`), in the `catalog_text.rs` tests;
  - a mixed tab (connected and offline) sorted by name, by rating and by capture time keeps both
    in order (the capture order comes from the stored times: `request_capture_times` skips
    catalog tabs).
- **Not in this task:** how a cell, the loupe or the inspector draws an offline image (T526,
  T527, T528); the texts and the refusals of the other commands (T529); a change in `rawstride-catalog`.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14 (every text is made by a function in
  `catalog_text.rs`; English; glossary; the status part follows the existing status parts).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (K-Q90, K-Q93, K-Q94, K-Q97, K-Q111); waits for T524, its cold read and the chain review. Leftover taken up here (`plans/adr-0018-0025-steps.md`, "Taken up when a step is written"): a whole-disk folder lists that disk's 10,000 newest images as offline (the `run_query` test above; a hand-check point of K6d) |
| 2026-12-11 | Blocked | Cold read of the first text (fresh agent): too big and incomplete. Fixed: the work is split (cells T526, loupe T527, commands T529); the names are `mark_missing`, `Tab::load_catalog_files`; the path uses hex so two volume keys never collide; the central rule is `CatalogSearch::is_offline` and `key_targets`; `follow_inspector`, `editor_crop_request`, `focus_point_request` and `delete_rejected` added; the `not_connected` meaning is settled (0 for the kinds that list offline images); the existing tests that change are named; the Conflict test moves to T527 (it needs an injected drive list). Text of this version needs a new cold read |
| 2026-12-11 | Blocked | Cold read of the second text (fresh agent): doable once fixed. Fixed: `tests/catalog_tab_measure.rs` (near 386) added to the files; a `Conflict` disk's images are listed offline (stated, tested); `Missing` and `Unreadable` make no offline path; `editor_crop_request` and `focus_point_request` moved to T527 (they take the core's path); `follow_filter_values` added, the skip comes before `file_stamp`, `note_requested` and `mark_requested`; the guard of `mark_missing` / `mark_missing_after_failure` is placed; `delete_rejected` dropped (it returns for a catalog tab); the status count is the listed offline images; tests for the Conflict, the two kinds, the texts and the capture-time order added; rule list 11–14 |
| 2026-12-11 | Blocked | Chain review (fresh agent, 2026-12-11): the feature is switched off for the user until T529 (`LIST_OFFLINE_IMAGES`, point 3), so no commit of the chain shows an unmarked, silently skipped or wrongly drawn offline image; a grep step for every use of `tab.files`, `.targets(`, `frame.path`, `core.path` added; a test that a cell with no stored thumbnail neither spins nor repaints. This log's earlier line that the Conflict test moves to T527 is out of date: the Conflict listing is tested here (`catalog_query.rs` near 433) and `not_unique` in T527. **Leftover for `known-limits.md` at Done (K-Q111):** the report says which actions run a tab's query again; a disk connected while a tab is open shows its images offline until the tab is refreshed, if no drive-change trigger exists
| 2026-12-12 | Open | T524 is Done; the cold reads and the chain review are noted above. Set Open |
| 2026-12-12 | Ready for review | Offline paths, catalog values, query caps and status are covered by the tests. Grid and filmstrip file reads, inspector and filter requests, Missing checks and command targets exclude offline paths. The listing switch remains off until T529. F5 or reopening the catalog entry refreshes the tab after reconnecting a disk. `Mode: ordinary`, `PW_TESTDATA: set`. At start and end: `Tested state: HEAD f949ac3c6405c902d3762c8ef355e8df4523b998`, `Tested state: files 96b0f5b7893b4b83a5837c42f54685e41b4c4a568c3b069b246026ef868e5a37`. `Tested state: unchanged during the run`. All seven checks in `tools/check.ps1` passed. |
| 2026-12-12 | Done | Review (reviewer): the diff follows points 1–7 and only the named files changed. `is_offline` is the one question; besides the places the task names, `drop_from_catalog_tabs`, the filter answers and `note_written` skip offline paths, so their folders are not looked up. With the switch off `run_query` answers as before. The reads test holds: a read asked for or waited for by the inspector would ask for a repaint, which it refuses. `image_edits` and `preview_paths` still read an offline path's folder: T528 point 3. **Fixed by the reviewer with the owner's yes (2026-12-12):** two new tests (`failed_offline_image_is_never_marked_missing`, `mixed_catalog_tab_sorts_…`) are skipped like the others where the drive has no volume key, instead of failing; the comment of `mark_missing` names the offline image. The reviewer also updated the heading line of `docs/test-inventory.md`, which the run left out. `.\tools\check.ps1` after the fixes: all seven steps OK, 4082 passed, 0 failed, 139 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD f949ac3, files cd0b4db1…). No extra code review (one crate, seven code files). Leftover (K-Q111): no drive change runs a tab's query again → `known-limits.md`, "When the catalog is behind the disk". Switched off for the user until T529, so no `CHANGELOG.md` line and no hand check. T526 set Open |
