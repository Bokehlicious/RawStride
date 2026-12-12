# T538. This Volume Moved to… in the library's Catalog section — Done

- **Why:** ADR 0030 K-Q92, K-Q113, K-Q114 and K-Q118–K-Q120 (owner, 2026-12-09 to 2026-12-12). A
  disk that was formatted and restored, or replaced by a new one with the same files, has a new
  volume key. The catalog shows the old disk as "Photos (not connected)" and knows nothing of the
  new one. The user right-clicks the old disk's row, picks the new disk, confirms, and the catalog
  moves all the old disk's rows to it; then a change check finds what differs. Last task of K6d's
  chain 3 (T536 → T537 → T538), and of K6.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — background work, the index, the open tabs and the catalog's writes together.
- **Looks like:** the menu: Locate Folder…'s in `draw_catalog_rows` (T533). The question: the one
  of Remove from Catalog (`draw_remove_missing_question`): the same `egui::Modal`, width, spacing,
  buttons and focus on Cancel.
- **What:** (find functions by name; line numbers move. "As Locate Folder…" means T533's code in
  `main.rs`: `locatable_root`, `locate_catalog_folder_at`, `poll_locate_folder`,
  `move_located_folder`, `catalog_folder_moved`)
  1. **The menu (`draw_catalog_rows`).** A row whose `CatalogRow::not_connected_disk` (T537) is
     true gets a context menu with one item, `catalog_text(CatalogText::MoveVolume)`, on
     `whole_row` as Locate Folder…'s. It pushes the new `LibraryAction::MoveVolume { volume_key }`,
     taken from the row's `CatalogRowId::Disk`. No other row gets this item. A click on the row is
     unchanged.
  2. **Before the folder dialog (`library_action` → `move_catalog_volume`).** A helper
     `movable_volume(&mut self, volume_key) -> Option<Vec<RootRow>>` gives the disk's catalog
     folders when the command can run now. In this order:
     - nothing when `dialog_open()`, when the catalog is not `Open`, or when a check or a write of
       Locate Folder… or of this command is pending. `locatable_root` likewise gives nothing while
       one of this command is pending;
     - `catalog_index.counting()`: `catalog_being_updated_text()`;
     - the row can be old: the disk's roots are read from `self.catalog.roots()` and its state from
       `root_state(volume_key, "", &read_drives(), |_| true)`. No root left:
       `request_library_catalog()`. `Connected` (the old disk is back):
       `start_catalog_index(Some(<its roots>), false)`, `request_library_catalog()` and an earlier
       text of the command is cleared. `Conflict`: `request_library_catalog()` and
       `volume_not_connected_text()`. Only `NotConnected` goes on.

     Then `pick_folder(catalog_text(CatalogText::MoveVolumeTitle), <&str>::default(), None)`.
     Cancel changes nothing. All texts of this command are shown with `show_locate_text`, in the
     status line; it already clears only its own last text.
  3. **After the dialog (`move_catalog_volume_to(&mut self, volume_key, folder: &Path)`, separate
     from the dialog so that the tests call it).** `movable_volume` again, since the dialog can have
     been open for long. `locate_place(folder)`: its refusals (a network drive, no serial number, no
     drive letter, two disks with the same number, a link) give their texts. A folder picked on the
     new disk stands for the whole disk (K-Q118): only `place.volume_key`, `label` and `letter` are
     used. T537's `volume_move_target` with `self.catalog.roots()`; a refusal gives
     `volume_move_refusal_text`. Then T537's `VolumeCheck::start`, and the text is
     `volume_checking_text`. A thread that does not start gives the error's text.
  4. **The check's answer (`poll_move_volume`, called each frame right after
     `poll_locate_folder`).** `catalog_needs_poll` is also true while a check or a write of this
     command is pending. As Locate Folder…, an answer is taken only when `dialog_open()` is false and
     `catalog_root_write_pending` is `None`. Then:
     - the checks of point 5 are made, and one that fails ends the command;
     - an error: `catalog_write_error_text`;
     - images were looked for and none was found: `volume_none_found_text`; nothing is written;
     - else the new `move_volume_question` is set (the check's fields, the counts, `focus_cancel`
       and the old disk's name, `old_volume_name` of the first of its fresh roots), and the checking
       text is cleared. A check without images to look for also asks.
  5. **Checked again, at the answer and when the question is confirmed** (one helper): the catalog is
     `Open` and still has roots on the old disk (else the command ends without a text); not
     `counting()` (else `catalog_being_updated_text()`); the old disk is still `NotConnected` (else as
     in point 2); the new disk is still on the same letter (`volume_matches` on an `IndexRoot` with
     its key, letter and an empty path) and no other connected disk has its key
     (`catalog_place_conflict`), else `volume_not_connected_text()` or `catalog_conflict_text`
     with the new disk's top, `folder_on_letter(place.letter, "")`;
     `volume_move_target` on the fresh roots, else its text. In each of these cases nothing is
     written.
  6. **The question (`draw_move_volume_question`, called beside `draw_remove_missing_question`).**
     `volume_question_text` and the buttons `catalog_text(CatalogText::MoveVolumeConfirm)` and
     `CatalogText::Cancel`. Cancel has the focus at first; Escape and a click outside are Cancel,
     which changes nothing. `move_volume_question` is added to every place that names
     `remove_missing_question`: `dialog_open`, a dropped file, the keys, and the tests'
     `draw_frame`, without which no test can click its buttons. On confirm: point 5, then
     `self.catalog.write(vec![CatalogChange::MoveVolume { from, to, label, letter }])` (T536); its
     number is kept with the old key, the new place, the paths of the old disk's roots and the old
     disk's name (`move_volume_pending`): after the write the roots carry the new disk's name. A write that cannot be queued is handled as in `move_located_folder`.
  7. **The write's answer (`poll_catalog`, beside `locate_pending`).**
     - **Failed:** the pending state is cleared and the text is `catalog_write_error_text(error)`.
       The catalog is as before (one transaction).
     - **Done** (`catalog_volume_moved`), in this order: `catalog_index.forget_root` with the old key
       for each kept root path; `catalog_places = None`; T537's `catalog_volume_moved` on
       `library_catalog` and on every catalog tab; **every** open catalog tab is queried again with
       `queue_catalog_query` (an offline image's made-up path carries the old key, and All Photos,
       months and searches list the disk's images too); a running import's `roots` are read again
       as `catalog_folder_moved` does (share that part), so an import to the new disk is taken up;
       `start_catalog_index` with the kept paths as roots of the new disk and `full` false;
       `request_library_catalog()`; the text is `volume_done_text`.
     - The change check then reads the images whose size or mtime differ (K-Q120), marks those not
       found Missing and takes up new files. A catalog folder that is not on the new disk gives the
       usual "not found" notice and row, and Locate Folder… can be used on it. Nothing else is
       written here.
     - **The catalog turned off while the write waits:** handled as Done or Failed whatever the
       catalog's state, as Locate Folder…'s.
     - `open_settings_window` does nothing while `move_volume_pending` is set, as for
       `locate_pending`.
  8. A failed thumbnail or preview of an image still listed at an ordinary path: before Done it
     marks nothing Missing (`missing_change` asks whether the disk on the path's letter has the key in
     `known`, which is the old one); after Done, with the same letter, it marks only an image that is
     really not at that path on the new disk. No new code is expected; a test shows it.
- **Tests to add** (Windows, through the window, beside T533's, with a helper like its `Locate`).
  **The other disk is made by the catalog, not by a real disk:** the fixture is indexed as usual
  (Update Catalog and `finish()`), then the test writes `MoveVolume` from the real key to an invented
  one (`NTFS:0000-0001`), so the catalog has a disk that is not connected, whose files lie on the
  test's real disk; the command moves it back. The helper writes, calls `finish()` and sets `catalog_places = None`;
  tabs are opened after it unless the test says otherwise. No test opens the folder dialog:
  - the menu: drawn on a disk not connected with "This Volume Moved to…"; not on a connected disk,
    one in conflict, a folder row (connected, not connected, not found) or All Photos; Locate
    Folder… is still only on a "(not found)" root; a click on the item gives
    `LibraryAction::MoveVolume` with the row's key;
  - the whole way, with images in the catalog folder and in a subfolder: the question has the counts,
    and after Use This Disk the roots have the real key and the same paths, the image ids are the
    same, no image is read again (`reads.calls`), none is Missing, the library has one row for the
    disk, connected, and the status line shows the done text;
  - Cancel, Escape: nothing is written, and the command can be used again;
  - a file with another mtime and the same size, one with another size, and one deleted before the
    move: the first two are read again and the third is marked Missing after the check (shown by the
    stored size and mtime and by `reads.calls` having grown, not by an exact count: one call can read
    several images);
  - none of the images on the new disk: the none-found text, no question, nothing changed;
  - a disk with two catalog folders, one not on the new disk: both move, and that row says
    "(not found)" and has Locate Folder…;
  - catalog folders without images: the question without counts, and the move;
  - the new disk already has a catalog folder: the held text, no check started; the same when it gets
    one between the check and the confirmation;
  - while `counting()`: refused before any dialog, at the answer and at the confirmation. T533's
    `store_archive` puts a catalog folder on the real disk, which is this command's target: start the
    check first, then store and block it, and end the test with the refusal;
  - Settings opened while the check runs: the answer waits until it is closed; the old disk's folders
    removed in it and saved: no question, nothing written;
  - the new disk gone at the answer and at the confirmation (the test changes the kept
    `place.volume_key`): `volume_not_connected_text()`, nothing written. The old disk connected again
    at those two points cannot be made in a test, since its key is invented: say so in the report;
  - the old disk's key connected when the item is chosen (the row is old), and a disk no longer in
    the catalog: no dialog;
  - a folder picked deep inside the new disk gives the same move as its top;
  - open tabs with offline images: All Photos, the disk's catalog folder, a folder below it and a
    folder on another disk (made first: Photos moved to `NTFS:0000-0001`, then Archive indexed and
    moved to `NTFS:0000-0002`): after the answers the moved disk's images are ordinary ones with
    their real paths in the first three, the other disk's stay offline, no tab has another id, and
    the current image is the same image;
  - point 8: a tab opened before the helper's write, then given the invented key with T537's
    `catalog_volume_moved` and no new query, so that it lists ordinary paths under the old key; one
    file is deleted. Before Done a failed thumbnail of it marks nothing; after Done it is marked, and
    an image whose file is there is not;
  - the question open: a key, a dropped file and Settings do nothing; Settings does not open between
    the write and its answer;
  - Locate Folder… does nothing while this command is pending, and the other way round;
  - a write that fails (made as T533's test does): the error text, the roots unchanged;
  - `turn_off()` right after the write is queued, then the catalog on again: the open tab of the
    folder lists the images;
  - an import to the new disk that started before the move: an image placed after Done goes to the
    index.
- **Not in this task:** merging two disks' rows (K-Q113); a disk under the same id on two drives
  (not unique, K-Q110); a catalog folder that has another path on the new disk (Locate Folder… after
  the move); Favourites, Recent and folder tabs; a command in the Catalog menu or Settings (K-Q118).
- **Accepted, for `known-limits.md` at Done:** a backup disk that holds some of the images can be
  confirmed, and the rest are marked Missing; the way back is to disconnect that disk, refresh the
  Catalog section and use the command on its row. A wrong disk that cannot be disconnected (an
  internal one) has no such way back: its catalog folders are removed in Settings and the right
  disk's are added again, which reads the images again and loses Last Import (K-Q119). A disk
  disconnected while RawStride runs is shown as not connected, and has the command, only after
  Refresh in the Catalog section's menu or F5 over the left column. When every catalog folder has another path on the new disk none of the
  images are found and the move is refused; the way out is to put a folder with many of the images
  where it was. At most 200 images, spread over the whole disk, are looked for, so a right disk that
  holds only a few of them can be refused too. A disk
  whose file system keeps times less exactly (exFAT) has all its images read again (K-Q120). Images
  an import placed on the new disk before the move are found by the change check and are not in Last
  Import. The existing limit "A catalog tab while comparing" gets this command as one more example.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff --stat` shows only the files above, and
  the report lists the hand-check points for the owner, among them Refresh after the old disk was
  disconnected while RawStride runs.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q92, K-Q113, K-Q114, K-Q118–K-Q120). Taken up here (`plans/adr-0018-0025-steps.md`, "Taken up when a step is written", K6d chains 2 and 3): (b) every open catalog tab is queried again after the move, point 7; (c) refused while an index or a change check runs, points 2 and 5; (d) that query also turns the images of a disk connected while the tab was open into ordinary ones. Waits for T537, its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): doable with the named files; no order of events found that loses rows or leaves the command stuck. Changed: the old disk's name is kept for the question and the done text; the folder in the conflict text; point 8 says what may be marked after Done, with a test that can fail; the setup of the tests for two disks not connected, a running index and images read again; tests for Settings during the check and for the new disk gone; the tests' `draw_frame`. Checked and kept: the order of the steps on Done, the menu's only place, the question over other dialogs |
| 2026-12-12 | Blocked | Chain review (noted in T536): the accepted limits completed (Refresh after a disk is disconnected, a wrong internal disk, the sample of 200, the compare view) |
| 2026-12-12 | Open | T537 is done. Set Open |
| 2026-12-12 | Ready for review | Added the disconnected disk command with the image sample, confirmation, catalog move, tab and import refresh, and change check. All 19 new Windows window tests passed. Reconnecting the original disk during the sample or confirmation remains a hand check because the tests use an invented disk key. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>At start and end: `Tested state: HEAD 6e04f5da18b82adce8d87dbb0ab4e79d386f3144`<br>`Tested state: files d7019ce26725b61148427658295b25a84d6f83be63367eb2aa4f648fe3d42c67`<br>`Tested state: unchanged during the run`. |
| 2026-12-12 | Done | Review (reviewer): points 1–8 are done as written, in the order the text gives, and the named tests are there. The menu is drawn as Locate Folder…'s and the question as Remove from Catalog's. One addition, and right: `open_settings_window` also does nothing while the question is open. Not covered by a test, as the task says: the old disk connected again at the answer or at the confirmation; it is in the hand check. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4216 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD 6e04f5d, files d7019ce2…, the same as the agent's run). No extra code review (one crate, one code file). No new owner decision. The accepted limits are in `known-limits.md`, "When the catalog is behind the disk". **Hand check of K6d chain 3**, with copies of some images on a USB stick that holds nothing else, in a catalog folder that is up to date and has some ratings: (1) with RawStride running, take the stick out and press Refresh in the Catalog section's menu: the stick's row says it is not connected, and only such a row has This Volume Moved to… in its right-click menu; (2) put the same files in the same folders on another stick (or copy them to the PC, format the stick and copy them back), connect it, open All Photos and the folder's own tab, and choose the command: pick any folder on the new disk; the question shows how many images were looked for and found; Cancel and Escape change nothing; (3) choose it again and Use This Disk: the status line says that the new disk is used, the Catalog section has one row for it, ratings and thumbnails are there at once, and both tabs show the images as ordinary ones; (4) take the new disk out, Refresh, and pick a disk without the images: "None of the catalog's images…"; pick a disk that has a catalog folder: refused with its text; nothing changes; (5) with two sticks that hold the same files: choose the command, and with the question open connect the old disk again, then Use This Disk: nothing is moved, and the old disk's row is connected again |
| 2026-12-12 | Done | **Hand check of K6d chain 3** (owner, 2026-12-12): done and OK. No fault reported |
