# T533. Locate Folder… in the library's Catalog section — Done

- **Why:** ADR 0030 K-Q91, K-Q112, K-Q114 and K-Q115–K-Q117 (owner, 2026-12-09 to 2026-12-12). A
  catalog folder (a root) moved within its disk outside RawStride is shown as "Photos (not
  found)". The user right-clicks that row, picks the folder's new place, and the catalog moves its
  rows there without reading the images again; then a change check finds what differs. Last task of
  K6d's chain 2 (T531 → T532 → T533).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — background work, the index, the open tabs and the catalog's writes together.
- **Looks like:** the right-click menu of the Folders tree's rows (`whole_row.context_menu` in
  `draw_tree`): the same `ui.button(…)` and `ui.close()`.
- **What:** (find functions by name; line numbers move)
  1. **The menu (`draw_catalog_rows`).** A row whose `CatalogRow::not_found_root` (T532) is true
     gets a context menu with one item, `catalog_text(CatalogText::LocateFolder)`, on the row's
     `response` united with its triangle's, as `draw_tree` does with `whole_row`. It pushes the new
     `LibraryAction::LocateFolder { volume_key, path }`, taken from the row's
     `CatalogRowId::Folder`. No other row gets a menu. A click on the row is unchanged.
  2. **Before the folder dialog (`library_action` → `locate_catalog_folder`).** In this order:
     nothing happens when `dialog_open()`, when the catalog is not `Open`, or when a locate check
     or a locate write is pending. When `catalog_index.counting()` (an index or a change check,
     paused or not; the thumbnail fill and the quiet reads after RawStride's own writes do not
     count, as for Update Catalog), `self.message` becomes `catalog_being_updated_text()` and no
     dialog opens. The row can be old, so the root is looked up in `self.catalog.roots()` and its
     letter found with `root_state` and `read_drives()`: a root no longer there gives
     `request_library_catalog()` and no dialog; `NotConnected` or `Conflict` gives
     `volume_not_connected_text()` and no dialog; `Connected` (the folder is back in its old
     place) is handled as `LocateTarget::Same` in point 3 and opens no dialog. Then
     `pick_folder(catalog_text(CatalogText::LocateFolderTitle), <&str>::default(), Some(…))` with
     the old place's nearest parent that exists as the start folder (`folder_on_letter`). Cancel
     changes nothing.
  3. **After the dialog (`locate_catalog_folder_at(&mut self, volume_key, path, folder: &Path)`,
     separate from the dialog so that the tests call it).** The root is looked up again as in point
     2 (the dialog can have been open for long). `catalog_place(folder)`; a
     `PlaceRefusal` gives `catalog_place_refusal_text`; `catalog_place_conflict` with
     `read_drives()` gives `catalog_conflict_text`; a folder `index_reads_folder` (T532) says no to
     gives `locate_link_text`. Then T532's `locate_target` with
     `self.catalog.roots()`:
     - a refusal gives its text;
     - `LocateTarget::Same` (the folder is back in its old place): no move;
       `start_catalog_index(Some(vec![that root]), false)` and `request_library_catalog()`, and an
       earlier text of this command is cleared;
     - `LocateTarget::Move`: T532's `LocateCheck::start`, and `self.message` becomes
       `locate_checking_text(folder)`. A thread that does not start gives the error's text.

     Every refusal and result here is shown in `self.message` (the status line), as chain 1's
     refusals are, not in a message box.
  4. **The check's answer (`poll_locate_folder`, called each frame right after `poll_catalog`).**
     `catalog_needs_poll` is also true while a check is pending, so the window is redrawn. An
     answer is taken only when `dialog_open()` is false (a Settings page opened meanwhile holds a
     draft of the old folders). Then everything is checked again, since time has passed:
     - the catalog is not `Open`, or `catalog.roots()` no longer holds the old root: the check is
       dropped, and the checking text is cleared if it still stands;
     - `counting()`: `catalog_being_updated_text()`;
     - the disk is no longer connected on the same letter (`volume_matches` on an `IndexRoot` of
       the new place): `volume_not_connected_text()`;
     - the old place exists again, or the new one does not or is no longer one
       `index_reads_folder` accepts: nothing is moved; the library's rows are asked for again and,
       for the new place, `catalog_place`'s refusal text or `locate_link_text`;
     - `locate_target` on the fresh roots now refuses: its text;
     - the check found none of the images: `locate_none_found_text(folder)`;
     - the check failed: `catalog_write_error_text`.

     In every one of these cases nothing is written, and one without a text of its own clears the
     checking text if it still stands in `self.message`. Otherwise
     `self.catalog.write(vec![CatalogChange::MoveFolder { … }])`, and its number is kept with the
     old and the new place (`locate_pending`). A write that cannot be queued is handled as
     `confirm_remove_missing` does, and `self.message` is `catalog_write_error_text`.
  5. **The write's answer (`poll_catalog`, beside `catalog_root_write_pending`).**
     - **Failed:** the pending state is cleared and `self.message` is
       `catalog_write_error_text(error)`. The Tasks row comes from the existing
       `poll_catalog_after_writes`. The catalog is as before (one transaction, T531), and the row
       is still "(not found)".
     - **Done**, in this order: `catalog_index.forget_root` with the old place (its waiting
       thumbnail fill ends); `catalog_places = None`; T532's `catalog_folder_moved` on the open
       rows (`library_catalog`) and on every catalog tab; **every** open catalog tab is queried
       again with `queue_catalog_query`, not only those of the folder (All Photos, months and
       searches list its images too); `start_catalog_index` with the new root only and `full`
       false; `request_library_catalog()`; `self.message` is `locate_done_text`.
     - The change check then reads the images whose size or mtime differ, marks those not found
       Missing and takes up new files, as after any start (K-Q112). Nothing else is written here.
     - **The catalog turned off while the write waits:** `turn_off` commits the write and the next
       `poll_with_reports` gives its answer, which is handled as Done or Failed whatever the
       catalog's state. `forget_root`, `catalog_folder_moved` and `queue_catalog_query` always run
       (else the tabs would ask for the old folder when the catalog is turned on again);
       `start_catalog_index` and `request_library_catalog` return by themselves when the catalog
       is not `Open`, and the next start checks the new root.
     - **Settings while the write waits:** its draft would hold the old place, and a Remove saved
       for it would remove nothing. `open_settings_window` therefore does nothing while
       `locate_pending` is set (the write takes a moment; the user presses again). Settings opened
       during the check is covered by point 4.
     - **An import that is running:** `import_catalog` holds the catalog folders as they were at
       the import's first image. On Done, when it is `Some`, its `roots` are read again as
       `import_catalog_place` reads them (share that part) and its `number` is kept, so images
       imported into the new place go to the index and to Last Import, and none is read for the
       old place.
  6. The images already on the screen keep their old paths until the tab's query has answered;
     a thumbnail or preview that fails meanwhile must not mark an image Missing. `missing_change`
     checks the catalog's folder on the disk, and `catalog_folder_moved` has given the tab's
     `known` the new folder, so the check finds the file. A test shows it.
- **Tests to add** (Windows, through the window, beside the `missing_removal_…` and the
  `catalog_places_are_reused_…` tests; reuse `SearchWindow`, `Window::photos` and
  `Window::store`; the folder is moved with `std::fs::rename` in the test's own folder). **No test
  may open the folder dialog:** `library_frame` runs every action, so it is split so that a helper
  returns the actions without running them (as `task_frame` does), and the menu's test uses that.
  `finish` and `wait_for_library_row` do not call `poll_locate_folder`: a new helper polls
  `poll_catalog`, `poll_locate_folder` and `poll_catalog_queries` until no locate is pending:
  - the right-click menu: drawn on a "(not found)" root with "Locate Folder…"; not on a connected
    folder, a folder below a not-found root, a disk row, All Photos, or a root whose disk is not
    connected; a click on the item gives `LibraryAction::LocateFolder` with the row's key and path;
  - the whole way: a stored root with images in it and in a subfolder, renamed on the disk;
    `locate_catalog_folder_at` with the new place; after the polls `roots()` holds only the new
    path, the images' ids are the same (`Reader::search` on the file name, the one that gives ids),
    no image is read again (Update Catalog and `finish()` before the move, since the fixture has a
    file the catalog does not hold yet; then `reads.calls` is the same after it), none is Missing, the row in the library has no
    "(not found)", and the status line shows the done text;
  - a file changed and a file deleted before the move: the first is read again and the second
    marked Missing after the check;
  - a wrong folder on the same disk that holds none of the images: the none-found text, and the
    roots and rows are unchanged;
  - the new place inside another catalog folder, and one that holds another catalog folder: the
    held text, no check started;
  - the folder back in its old place: no `MoveFolder`, the check starts;
  - while `counting()`: the being-updated text before any dialog (`library_action` returns without
    opening one), and again when a check starts between the locate check and its answer; a paused
    index refuses too; only the thumbnail fill running does **not** refuse, and the old root's
    fill is gone after the move;
  - an open All Photos tab, a tab of the moved folder, one of a folder below it and one of
    another folder: after the answers the first three list the new paths, the tab of the moved
    folder is still the same tab (same id) with its new name, and the current image is still the
    same image;
  - a thumbnail failure between the write and the tab's answer marks nothing Missing (point 6);
  - Settings opened while the check runs: the answer waits until it is closed; a root removed in
    it and saved: nothing is moved;
  - a write that fails (the test queues a `MoveFolder` with an empty `volume_key` itself, sets
    `locate_pending` to its number and polls): the error text, the roots unchanged, and the command
    can be used again;
  - `turn_off()` right after the write is queued, then the catalog on again: the open tab of the
    folder lists the images at the new place;
  - Settings does not open between the write and its answer, and opens after it with the new place
    on its page;
  - an import into the new place that started before the move: an image placed after Done is handed
    to the index and is in Last Import;
  - a new place that is, or lies below, a junction: the link text, no check started;
  - a wrong folder with one file of the same name and another size: the none-found text;
  - the folder back in its old place before the menu's item is chosen: no dialog, the check
    starts;
  - the old place back when the check answers: nothing is moved and the checking text is gone;
  - an old row: a root that is no longer in the catalog, and one whose disk is not connected, open
    no dialog;
  - a second Locate Folder… while one is pending does nothing.
- **Not in this task:** a plain click on a not-found row (unchanged, K-Q115); Settings' page
  Catalog (K-Q115); a folder below a catalog folder (K-Q116); This Volume Moved (chain 3);
  Favourites, Recent and folder tabs that hold the old place.
- **Accepted, for `known-limits.md` at Done:** with the compare view open, the tab shows the new
  places only when the compare is closed (the existing limit "A catalog tab while comparing"); the
  check tries at most 200 of the folder's images (T532), so a folder that holds only a few of them
  can be refused; a wrong folder that holds a file with the name and size of one of them, for
  example a copy on the same disk, is accepted, and the way back is to rename that folder outside
  RawStride, which makes the row "(not found)" again (owner, K-Q117).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above, and
  the report lists the hand-check points for the owner.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q91, K-Q112, K-Q114, K-Q115–K-Q117). Taken up here (`plans/adr-0018-0025-steps.md`, "Taken up when a step is written", K6d chains 2 and 3): (b) every open catalog tab is queried again after the move; (c) refused while an index or a change check runs. Waits for T532, its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): not doable as first written. Fixed: the answer of a write drained by turning the catalog off is handled as any other (the tabs would have asked for the old folder); a Settings draft opened while the write waits follows the move; every end of a check clears the checking text; the letter and a row that is old; the menu's test opens no dialog, the failing write is an invalid one the test queues, ids through `Reader::search`, the read count taken after an Update Catalog, a polling helper. Checked and kept: one menu is enough (the library is drawn in one place), `counting()`, the order of the steps on Done, point 6 |
| 2026-12-12 | Blocked | Chain review (noted in T531): Settings does not open while the write waits (replaces the cold read's change of the draft); a running import gets the new catalog folders; a folder reached through a link is refused; a row whose folder is back opens no dialog; the way back from a wrong folder is a known limit (owner, K-Q117) |
| 2026-12-12 | Open | T532 is done; cold read and chain review noted above. Set Open |
| 2026-12-12 | Ready for review | Added the menu item, the checks before and after the folder dialog, the search's answer, the move and what follows it. Beyond the text: the answer also waits while a Settings save of the catalog folders is being written, and the check for a disk with the same number as another runs at the answer too. All 20 new tests passed. `Mode: ordinary`, `PW_TESTDATA: set`. `Tested state at start:` `Tested state: HEAD a70e058e15fa525f7f7b91abb738e8f47361d914`, `Tested state: files ae43ab976292e6c38196e6071f41325a5325c5080a7e8794bbfba6b137bc2b83`. `Tested state at end:` `Tested state: HEAD a70e058e15fa525f7f7b91abb738e8f47361d914`, `Tested state: files ae43ab976292e6c38196e6071f41325a5325c5080a7e8794bbfba6b137bc2b83`. `Tested state: unchanged during the run`. All seven checks OK, 4177 passed, 140 ignored by default, 0 failed. |
| 2026-12-12 | Done | Review (reviewer): points 1–6 are done as written, in the order the text gives, and every named test is there. The menu is drawn as `draw_tree`'s. The two additions are right: the answer also waits for a Settings save of the catalog folders still being written, and the check for a disk that is not unique is repeated at the answer. For point 6, `mark_missing` also waits while the move of the image's catalog folder is written. A write whose catalog closes or fails always gets an answer, so `locate_pending` cannot keep Settings shut. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4177 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD a70e058, files ae43ab97…, the same as the agent's run). No extra code review (one crate, one code file). No new owner decision. The accepted limits are in `known-limits.md`, "When the catalog is behind the disk". **Hand check of K6d chain 2**, on a copy of some images in a catalog folder: (1) rename the folder in File Explorer, start RawStride: its row says "(not found)", and only such a row has Locate Folder… in its right-click menu; (2) choose it: the folder dialog starts near the old place; pick the renamed folder: the status line says where the folder is now, the row has the new name, and ratings and thumbnails are there at once; (3) the same with All Photos and the folder's own tab open: both stay open on the same image; (4) rename the folder once more and press Refresh in the library, so that the row says "(not found)" again; pick a wrong folder, one on another disk and one inside another catalog folder: each is refused with its text and nothing changes; (5) without Refresh, give the folder back the name it had before (4) in File Explorer and choose Locate Folder… on the row: no dialog opens and "(not found)" goes away |
| 2026-12-12 | Done | **Hand check of K6d chain 2** (owner, 2026-12-12): done and OK. No fault reported |
