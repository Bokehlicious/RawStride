# T537. This Volume Moved to…: the target, the check of the images, the open tabs and the texts — Done

- **Why:** ADR 0030 K-Q92, K-Q113 and K-Q118–K-Q120 (owner, 2026-12-09 to 2026-12-12). T538 adds
  the command This Volume Moved to…; this task makes the parts it needs outside `main.rs`, each
  tested on its own: which disk is refused, how many of the old disk's images are found on the new
  one, what changes in the library's rows and the open tabs, and the texts. Nothing in the program
  uses them yet. Second task of K6d's chain 3 (T536 → T537 → T538).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_volume_move.rs` (new),
  `crates/rawstride/src/catalog_locate.rs` (the shared parts of point 2 only),
  `crates/rawstride/src/library_catalog.rs`, `crates/rawstride/src/catalog_tab.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (the module and exports),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — a background thread, and eight files.
- **What:**
  1. **`volume_move_target` (`catalog_volume_move.rs`, pure).**
     `volume_move_target(roots: &[RootRow], volume_key: &str, place: &CatalogPlace) -> Result<(),
     VolumeMoveRefusal>`, with `enum VolumeMoveRefusal { SameDisk, Held }`: `SameDisk` when
     `place.volume_key` is `volume_key`; `Held` when any root has `place.volume_key` (K-Q113).
     `SameDisk` is checked first: the old disk has roots under its own key. (It is met only when the
     old disk is connected again while the folder dialog is open.) `place.path` is not looked at: a
     picked folder stands for its disk (K-Q118). Images without a catalog folder are not seen here;
     T536's write refuses them. The enum, and point 2's `VolumeFound`, derive `Debug, Clone, Copy,
     PartialEq, Eq`; `VolumeCheck` derives `Debug`.
  2. **The check of the images.** `VolumeCheck` is as `LocateCheck` (T532): `start(catalog: PathBuf,
     volume_key: String, place: CatalogPlace) -> io::Result<Self>` starts one named thread
     (`catalog-volume`); `pub` fields `volume_key` and `place`; `poll(&self) ->
     Option<Result<VolumeFound, CatalogError>>` with the same rules, also `CatalogError::Thread` when
     the thread ended without an answer. `pub struct VolumeFound { pub looked_for: usize, pub found:
     usize }`.
     - It looks for the same sample as Locate Folder… (at most `LOCATE_SAMPLE` images, spread over the
       list; the images not marked Missing, or all when every one is; the `Reader` dropped before the
       first file is looked for), but of the whole disk: `stamps(volume_key, "")`.
     - An image is found when `local_stamp` gives a stamp for the same path on `place.letter` with
       the same size. The mtime is not compared: the change check does that (K-Q120). It does **not**
       stop at the first one found: the question shows the count (K-Q119).
     - A disk without images gives `looked_for` 0.
     - The sample and the test of one image are shared with `catalog_locate.rs` (moved into
       `pub(crate)` functions there); `LocateCheck`'s behaviour and tests are not changed.
  3. **The library's rows (`library_catalog.rs`).** `CatalogRow` gets `pub not_connected_disk: bool`:
     true only for a disk's row with `RootState::NotConnected` (not `Conflict`). And
     `LibraryCatalog::catalog_volume_moved(&mut self, from: &str, to: &str)`: the open rows of the
     disk (`CatalogRowId::Disk`) and of its folders (`CatalogRowId::Folder`) stay open under the new
     key.
  4. **The open tabs (`catalog_tab.rs`).** `CatalogSearch::catalog_volume_moved(&mut self, from: &str,
     to: &str, name: &str)`, beside `catalog_folder_moved`:
     - `kind` `Folder` on the old disk gets the new key; its `name` becomes `name` only when its
       `folder` is empty (a whole disk, whose row is named after the disk);
     - each `known` entry of the old disk gets the new key (the map's keys, the paths, are not
       changed), so the stored thumbnails are asked for under the new key;
     - only when `disk_names` holds the old key: it is removed, and then `name` is put in under the
       new one; the old key leaves `not_unique`;
     - nothing changes when `from` and `to` are equal;
     - the existing `moved` is set when `kind` or `known` changed, so that `load_catalog_files` finds
       the current image by `same_image` first (T532). `tabs.rs` is not changed.

     The made-up offline paths (they carry the old key as hex) and `folder_disconnected` keep their
     old values until the tab's next answer, which replaces them all (T538 point 7).
  5. **The disks' names (`catalog_volume_move.rs`):** `old_volume_name(root: &RootRow) -> String` is
     `catalog_library_disk_name` with the root's label, last letter and volume key;
     `new_volume_name(place: &CatalogPlace) -> String` the same with the place's, only for point 4's
     `name`; `new_volume_text(place: &CatalogPlace) -> String` is `drive_text(place.letter,
     place.label.as_deref(), true)`, for example "Photos (F:)", for the texts.
  6. **The texts (`catalog_text.rs`, exported in `lib.rs`):** `old` is point 5's
     `old_volume_name` and `new` its `new_volume_text`. Both can be "E:", so a text with both says
     which is the old disk and which the new:
     - `CatalogText::MoveVolume`: "This Volume Moved to…"; `CatalogText::MoveVolumeTitle`: "Choose the
       New Disk"; `CatalogText::MoveVolumeConfirm`: "Use This Disk";
     - `volume_move_refusal_text(new: &str, refusal: VolumeMoveRefusal)`: `SameDisk` "{new} is the
       same disk as before. Nothing was changed."; `Held` "{new} already has catalog folders. Remove
       them in Settings, on the page Catalog, and try again.";
     - `volume_checking_text(new: &str)`: "Looking for the catalog's images on {new}…";
     - `volume_none_found_text(old: &str, new: &str)`: "None of the catalog's images from the old
       disk {old} were found on the new disk {new}. Nothing was changed.";
     - `volume_question_text(old: &str, new: &str, found: VolumeFound)`: "RawStride looked for
       {looked_for} of the catalog's images from the old disk {old} on the new disk {new} and found
       {found}. Use the new disk for all the catalog folders of the old one? Images that are not
       in their folders there are marked Missing; a catalog folder that is not there is shown as not
       found. No files are moved or changed."; with `looked_for` 0: "The catalog has no images from the old disk {old}.
       Use the new disk {new} for its catalog folders? No files are moved or changed.";
     - `volume_done_text(old: &str, new: &str)`: "The catalog now uses the new disk {new} in
       place of the old disk {old}. Its images are being checked.".
  7. **The glossary:** a row "This Volume Moved to…" after "Locate Folder…": the command on a catalog
     disk that is not connected, used to say which connected disk has its files now; it opens the
     folder dialog Choose the New Disk and then asks, with the button Use This Disk.
- **Tests to add:**
  - `volume_move_target`: a free disk; the same disk; a disk with one catalog folder, and one with
    the same path as the old disk's; a place with a path inside the disk gives the same answers;
  - point 5's names: a label; an empty one; none; neither label nor letter (the key); the new disk's
    name and text with and without a label;
  - the check (`#[cfg(windows)]`, its helpers written anew in `catalog_volume_move.rs`, those of
    `catalog_locate.rs` not changed), with a real catalog file and a temporary folder (as its `on_disk`
    tests; the stored folder is the temporary folder's path from its drive's top, under an invented
    key): all found; some found, with the exact counts; none; images of two catalog folders on the
    disk; another disk's images are not looked for; another size is not found, another mtime is; only
    Missing rows; Missing rows left out when there are others; no images gives 0 and 0; more than 200
    images: `looked_for` is 200; a catalog file that cannot be opened gives an error; a thread that
    ends without an answer gives the error;
  - `not_connected_disk`: true on a disk not connected only, not on one connected or in conflict, nor
    on a folder row;
  - the open rows after a move: the disk, a folder and one below it stay open under the new key;
    another disk's same path is unchanged;
  - the tabs: each rule of point 4, for a whole-disk folder, a folder inside it, another disk's folder
    and All Photos; equal keys; and, in `catalog_tab.rs` through `Tabs::open_catalog`, `active_mut`
    and `set_catalog_files`, that a tab keeps its current image, not first in the list, when the
    answer lists it under the new key: an offline one that gets an ordinary path, and one with an
    ordinary path on the old letter that gets another letter (as `tabs.rs`'s test of a moved folder);
  - every text of point 6, word for word, also with `looked_for` 0 and 1, and with both disks "E:".
- **Not in this task:** `main.rs` (T538); the catalog's write (T536).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13. A new public item that nothing uses yet must
  not give a `dead_code` warning: export it from `lib.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q92, K-Q113, K-Q118–K-Q120). Taken up here (`plans/adr-0018-0025-steps.md`, "Taken up when a step is written", K6d chains 2 and 3): (b) the tab's `known` and stored thumbnails follow the new key. Waits for T536, its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): doable as written, the named files are enough. Changed: the texts say "the old disk" and "the new disk", since both can be named "E:"; a function of its own for the new disk's name in the texts, with tests of the names; the order of the two refusals; equal keys; what keeps its old value until the tab's answer; the derives; where the tests and their helpers are; a tab test that fails without `moved` |
| 2026-12-12 | Blocked | Chain review (noted in T536): the question says what happens to a whole catalog folder that is not on the new disk |
| 2026-12-12 | Open | T536 is done. Set Open |
| 2026-12-12 | Ready for review | Added disk-key validation, the background image check, open row and tab updates, and names and messages. All seven checks are OK on Windows, with 4197 passed, 0 failed and 140 ignored. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD e9412bc243bb69a42059421fabf2b0a73f78cddb`<br>`Tested state: files 9ecc03518f8fa550eebfc53e325994c81b6f6ee50764c6c5c9a1e556063a654b`<br>`Tested state at end:`<br>`Tested state: HEAD e9412bc243bb69a42059421fabf2b0a73f78cddb`<br>`Tested state: files 9ecc03518f8fa550eebfc53e325994c81b6f6ee50764c6c5c9a1e556063a654b`<br>`Tested state: unchanged during the run` |
| 2026-12-12 | Done | Review (reviewer): points 1–7 and the named tests are there; `LocateCheck`'s behaviour and tests are unchanged. Point 4: the old key leaves `not_unique` also when `disk_names` does not hold it (a test shows it); accepted, since no image has the old key after the move and the tab's next answer replaces the set. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4197 passed, 0 failed, 140 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD e9412bc, files 9ecc0351…, the same as the agent's run). No leftovers. No `CHANGELOG.md` line: nothing in the program uses it until T538 |
