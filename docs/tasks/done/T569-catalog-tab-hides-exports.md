# T569. ADR 0030 K8b: a catalog tab hides a confirmed export under its original — Done

- **Why:** ADR 0030 K-Q135, K-Q140, K-Q148 (§5.9; owner, 2026-12-13 and 2026-12-14). In a catalog
  tab a confirmed export is hidden under its original, as in a folder tab (ADR 0029 §2.3.2,
  P-Q27, P-Q29, P-Q33), and View ▸ Show Exports as Own Images applies there too. An export in a
  subfolder of the original's folder, which a catalog search finds as a hit of its own, is hidden
  too (K-Q148). Everything comes from the catalog (T566, T567), so nothing is read from the disk.
  This is K8b's last task; with it the owner hand-checks K8a and K8b together. The chain: T566
  (the hits carry their links) → T567 (the links per tab file) → T568 (marks, Edits and Shift+R)
  → T569 (this task), each Blocked until the one before is Done.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the tab's state when the shown files change (the current image, the
  selection, the loupe), in the shell's largest file.
- **What:** (find functions by name; line numbers move)
  1. **`update_hidden_exports` for a catalog tab.** Today it returns at once when the active tab
     has no `folder`. For a tab with `catalog`:
     - no hidden export when no profile is active (`profiles_active`) or
       `settings.shell.exports_as_images` is on;
     - otherwise the hidden exports are `catalog_hidden_exports(&tab.files, &search.known,
       &search.links, &search.missing, &self.settings.external_programs)` (T567, the same
       program filter as the marks), a map from each hidden export's path to its original's
       path (add it to `main.rs`'s `use rawstride::{…}`);
     - **no** metadata read is asked for (`read_values_again`, `request_export_values`) and no
       `editor_files_index` is used: the catalog holds the values (K-Q136);
     - `tab.exports_hidden` is set to the map's keys; when it is unchanged, return `false` as
       today.
     - **P-Q33:** when the current image becomes a hidden export, its original becomes the
       current image. `original_index` and `hidden_tab_files` key by lower-case file name, which
       does not work across folders; give the catalog branch its own lookup by path (the map's
       value, found in `tab.files` by equality), then `refilter_active(keep)` as the folder
       branch does.
     The folder branch is not changed.
  2. **When it runs.** One new trigger (added at the review, 2026-12-14): a Missing mark set or
     cleared while the tab is open (K-Q76) changes what is hidden (K-Q140), so `mark_missing` and
     `clear_missing` set `exports_stale` when they change a tab's `missing`. Otherwise
     `follow_hidden_exports` acts when `exports_stale` is set, and it is set by `load_tab` (every catalog answer is applied through
     it, Remove from Catalog's new query included), `active_changed` (a tab switch; Delete and the
     moves through `active_reordered` after `drop_from_catalog_tabs`; `replace_tab_files`), Save
     in Settings and `toggle_exports_as_images`. So an original deleted or moved leaves its
     export behind, shown as an image of its own at the next frame (P-Q29). Turning Show Exports
     as Own Images on or off in a catalog tab shows or hides the exports without a new query (the
     request number of the tab's `CatalogSearch` is unchanged). Accepted, as in a folder tab:
     `load_catalog_files` clears `exports_hidden`, so in the frame an answer arrives the status
     bar's count includes the exports once; say so in a comment over the catalog branch.
  3. **The rest follows the existing `exports_hidden`** (P-Q29): the tab's count
     (`shown_total`), Select All, the filter, the sort, Delete, the moves and Open in act on the
     shown images only, through `browse.rs` and `tabs.rs`, which are not changed. The capped text
     (`catalog_search_capped_text(listed, found)`) counts hits, hidden exports included, until
     K9 removes the cap: accepted, said in a comment where the text is made.
  4. **The edge cases (K-Q140)** need no code of their own; the tests show them: an original
     that is not among the hits (a search that finds only the export, an original Missing)
     hides nothing; a RAW+JPEG pair whose export names the RAW hides the export under the RAW
     only; with the catalog off there is no catalog tab.
- **Tests to add** (in `main.rs`'s catalog tab tests, with the `SearchWindow` fixture; the links
  and preserved names are stored with `Change::SetLinks` and `Change::SetPreservedName` as T568's
  tests store them, the DxO PhotoLab profile and a second program with the export rule
  `Exports\{base}_DxO.jpg` set in `settings.external_programs`; each file named below is made on
  disk, a copy of the fixture's sample image, and indexed, since an image shown but not on disk is
  marked Missing, ADR 0030 K6a. The fixture always indexes three JPEGs in `Photos`; put the
  files below in a folder of their own and open a catalog tab of that folder
  (`CatalogKind::Folder`), so the counts below hold. No helper makes them: write their own
  `Change::Upsert` records, modelled on the fixture's (with `file_type` `"RAW"` or `"JPEG"` as
  the name says), and their `Change::SetLinks` and `Change::SetPreservedName`):
  - A catalog tab with `IMG_1.ARW`, its export `IMG_1_DxO.jpg` in the same folder (preserved
    name `IMG_1.ARW`), `IMG_3.ARW` with `Exports\IMG_3_DxO.jpg` (preserved name `IMG_3.ARW`,
    K-Q148) and `IMG_2.ARW` with an export `IMG_2_DxO.jpg` whose value is `""` (absent): the two
    confirmed exports are in `exports_hidden` and not drawn as cells; `IMG_2_DxO.jpg` is shown;
    the tab's count says four images. Show Exports as Own Images on: all six cells, with no new
    query; off again: four.
  - No profile active: nothing hidden.
  - P-Q33: with Show Exports as Own Images on, make `IMG_1_DxO.jpg` the current image, then turn
    the setting off: the current image is `IMG_1.ARW`. The same after Reload Folder in the tab
    (a new answer keeps the current image by path, then hides it).
  - A search that finds only `IMG_1_DxO.jpg` (a File Type filter for JPEG): it is shown.
  - `IMG_1.ARW` marked Missing (`Change::SetMissing`), then the tab reloaded: the original is
    not listed (only counted), and `IMG_1_DxO.jpg` is shown as an image of its own (K-Q140).
  - `IMG_1.ARW` deleted on disk while the tab is open and its export hidden (added at the
    review): when its thumbnail read fails, it is marked Missing and `IMG_1_DxO.jpg` is shown
    with no new query; the file put back and its thumbnail made again (as
    `a_restored_catalog_thumbnail_clears_missing_from_both_tabs` does it): the export is hidden
    again. The test must fail without the new trigger.
  - RAW+JPEG: `IMG_4.ARW` and `IMG_4.JPG` both linked to `IMG_4_DxO.jpg` with the value
    `IMG_4.ARW`: the export is hidden, under `IMG_4.ARW` (P-Q26).
  - Delete of `IMG_1.ARW` from the catalog tab (or `drop_from_catalog_tabs` with its path): the
    export is shown at the next frame.
  - Select All in the tab with a hidden export marks only the shown images.
  - Offline: the original and its confirmed export on a disk not connected: both records and the
    link on the fake volume key (as `add_offline_image` moves one record), answered through
    `answer_catalog_with_offline`: the export is hidden.
- **Not in this task:** the finished picture as the thumbnail (K8c); the rows of "Filter…" on
  exports (`backlog.md`, "Searching on exports"); a catalog tab following the index by itself (it
  follows at its next query, as every catalog value does). Known limits for Done (the reviewer
  writes them): an export deleted or Missing keeps its original's mark and Shift+R target until
  the next check and the tab's next query (Shift+R then gives the preview's error); an edit
  file or export made or written again while the tab is open shows in its marks, Edits and
  Shift+R only then too (T568's review); a profile
  changed in Settings (a pattern, a new program, the order) shows in a catalog tab only after
  Update Catalog and a reload of the tab; an export's subfolder renamed only in case (`Exports`
  to `exports`) is not found, so its export is not hidden, until the original's links are counted
  again (T566 compares exactly; T566's review). The accepted limit "No edit marks, and exports are not
  hidden" in `known-limits-accepted.md` (T477) no longer holds and is removed at Done.
- **Rules:** `AGENTS.md`; `README.md`. No new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for the cold reads, the chain review and T568) |
| 2026-12-14 | Blocked | Cold read: `main.rs` is enough; the count uses `shown_total`, Select All and Delete act on `visible`, View ▸ Show Exports as Own Images is enabled in a catalog tab. Corrected: `exports_stale` is already set after every drop and answer (point 2 names where; Remove from Catalog goes through a new query, not `drop_from_catalog_tabs`); the one-frame count after an answer accepted, as in a folder tab. Tests: a folder of their own and a `CatalogKind::Folder` tab (the fixture's three JPEGs would change the counts), their own records, links and file types; how P-Q33 is set up; the Missing case made meaningful (a Missing original is only counted, so its export is shown); the offline case with both records on the fake volume |
| 2026-12-14 | Open | T568 is Done |
| 2026-12-14 | Ready for review | Catalog tabs hide confirmed exports using stored links and follow the original by path. Two shell tests cover the requested cases. All check steps OK, 4443 passed, 144 ignored, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD bf5231b1ee58d49862515310330499ea84f5ab63`<br>`Tested state: files 5522d2a0931552a9ade938ef0a7b5074d0c59b82771e574192415e0097d0965b`<br>`Tested state at end:`<br>`Tested state: HEAD bf5231b1ee58d49862515310330499ea84f5ab63`<br>`Tested state: files 5522d2a0931552a9ade938ef0a7b5074d0c59b82771e574192415e0097d0965b`<br>`Tested state: unchanged during the run` |
| 2026-12-14 | Open | Review: the reviewer's `check.ps1` all OK (4443 passed, 0 failed, 144 ignored; no clippy warnings; same tested state, `5522d2a0…`). Points 1, 3 and 4 and every test listed are there and as written; only the named files changed. **Sent back; left to do,** found by reading the code, not run, and a fault in the task's text (point 2 said no new trigger was needed), not in the run: `mark_missing` and `clear_missing` change a tab's `missing`, which `catalog_hidden_exports` reads, but do not set `exports_stale`. An original found gone while the tab is open gets its Missing mark at once (K-Q76), but its export stays hidden until a reload, a tab switch or another trigger, against K-Q140; an original that comes back is likewise shown beside its export. Fix: set `exports_stale` in both when a tab's `missing` changed, with the test added under Tests to add. Point 2 and the tests are corrected |
| 2026-12-14 | Ready for review | Setting or clearing a catalog tab's Missing mark now refreshes hidden exports. The thumbnail regression failed before the fix and passed afterwards, including restoration without a new query. All check steps OK, 4443 passed, 144 ignored, 0 failed. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD bf5231b1ee58d49862515310330499ea84f5ab63`<br>`Tested state: files 3197d7ac6deb720a71a15431a747e8b6d9d9ad27695b17c7c84d9ce8034b0798`<br>`Tested state at end:`<br>`Tested state: HEAD bf5231b1ee58d49862515310330499ea84f5ab63`<br>`Tested state: files 3197d7ac6deb720a71a15431a747e8b6d9d9ad27695b17c7c84d9ce8034b0798`<br>`Tested state: unchanged during the run` |
| 2026-12-14 | Done | Review: what was left is done: `mark_missing` and `clear_missing` set `exports_stale` only when a tab's `missing` changed, and the new test steps show the export when its original is found gone and hide it again when the file is back, with no new query. The whole diff matches the task; only the named files changed. The reviewer's `check.ps1` all OK (4,443 passed, 144 ignored, 0 failed; no clippy warnings; same tested state, `3197d7ac…`). That the test fails without the fix is the agent's statement, not run again. No extra code review (one crate, one code file). Where the leftovers went: what a catalog tab shows until the next check, and a profile changed in Settings, to `known-limits-accepted.md` (consequences of K-Q139, K-Q140 and K-Q149), where "No edit marks, and exports are not hidden" is removed; a subfolder renamed only in case, and the capped count with hidden exports in it, to `known-limits.md` |
| 2026-12-14 | Done | The owner's hand check of K8a and K8b: all approved. One fault found beside them: the program stood still for some seconds just when Update Catalog was done. The cause is T518's, not this chain's: the missing thumbnails are counted on the window thread; T570 |
