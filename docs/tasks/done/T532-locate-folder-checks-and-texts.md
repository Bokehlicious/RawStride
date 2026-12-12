# T532. Locate Folder…: the target, the check of the images, the open tabs and the texts — Done

- **Why:** ADR 0030 K-Q91, K-Q112 and K-Q115–K-Q117 (owner, 2026-12-09 to 2026-12-12). T533 adds
  the command Locate Folder…; this task makes the parts it needs outside `main.rs`, each tested on
  its own: which new places are refused, whether the catalog's images are found there, what changes
  in the library's rows and the open tabs, and the texts. Nothing in the program uses them yet.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_locate.rs` (new),
  `crates/rawstride/src/catalog_index.rs` (`local_stamp`'s visibility, `index_reads_folder` and its
  test only), `crates/rawstride/src/catalog_volumes.rs`, `crates/rawstride/src/library_catalog.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (the module and exports),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — a background thread, and about ten files.
- **What:**
  1. **`moved_path(path: &str, from: &str, to: &str) -> Option<String>`** (`catalog_volumes.rs`,
     beside `lies_under`, paths within one volume): `None` when `path` does not lie under `from`;
     else the path with `from` replaced by `to`. `from` itself gives `to`; an empty `to` gives the
     rest without a leading `\`; an empty `from` puts `to` before the path. The comparison is
     exact, as `lies_under`'s.
  2. **`locate_target` (`catalog_locate.rs`, pure).**
     `locate_target(roots: &[RootRow], volume_key: &str, from: &str, place: &CatalogPlace) ->
     Result<LocateTarget, LocateRefusal>`, with `enum LocateTarget { Same, Move }` and
     `enum LocateRefusal { OtherDisk, Held(String) }`:
     - `place.volume_key` differs from `volume_key`: `OtherDisk`;
     - `place.path == from`: `Same`;
     - `nesting` of the place against every root **except** the moved one: `Separate` gives `Move`;
       `Same`, `Inside(root)` and `Above(roots)` give `Held` with the other root's path (the first
       one of `Above`). So a new place inside a catalog folder, on one or above one is refused, and
       one inside or above the moved folder's own old place is not.
  3. **The check of the images (`catalog_locate.rs`, K-Q117).**
     - `LocateCheck::start(catalog: PathBuf, volume_key: String, from: String, place: CatalogPlace,
       folder: PathBuf) -> io::Result<Self>` (`folder` is the one the user picked) starts one named
       thread. The struct keeps `volume_key`, `from`, `place` and `folder` as `pub` fields (T533
       reads them from `main.rs`, another crate) and the `Receiver` of the answer as a private one.
       `poll(&self) -> Option<Result<bool, CatalogError>>` does not block and gives
       `CatalogError::Thread` (as `CatalogShell::finish_opening` does for `catalog-open`) when the
       thread ended without an answer. The caller drops the check after the first `Some`; a second
       `poll` after it is not supported (say so in its comment). There is no wake callback: T533
       polls it each frame. Dropping the check does not join the thread.
     - The thread opens its own `Reader`, reads `stamps(volume_key, from)` and drops the `Reader`
       before it looks for the first file, so a slow disk does not keep the catalog file open. The
       list is the rows not marked Missing, or all rows when every row is Missing; `count` is the
       smaller of its length and `LOCATE_SAMPLE` = 200, and the rows tried are the indexes
       `i * len / count` for `i` in `0..count`. For each, `moved_path` of
       its folder, `folder_on_letter` and the file name give the place to look at; it counts as
       found when `catalog_index.rs`'s `local_stamp` (made `pub(crate)`) gives a stamp for it with
       the **same size** as the stored row (owner, K-Q117). `local_stamp` is the index's own rule:
       no link anywhere in the path, the exact file name. It stops at the first one found. The
       mtime is not compared: the change check does that.
     - The answer is `true` when one was found **or when the catalog folder has no images** (an
       empty catalog folder can be moved), else `false`.
     - **A folder reached through a link** (a junction or a symbolic link): the index never reads
       it (`local_dir` in `catalog_index.rs`), while the library would show it as found, so it
       could neither be checked nor located again. `pub fn index_reads_folder(path: &Path) ->
       bool` in `catalog_index.rs`, exported in `lib.rs`, is `local_dir(path).is_ok()`; T533
       refuses the folder with it before the check.
  4. **The library's rows (`library_catalog.rs`).** `CatalogRow` gets
     `pub not_found_root: bool`: true only for a root's own row with `RootState::NotFound` (in
     `folder_row`, the same condition that gives its text "(not found)"). And
     `LibraryCatalog::catalog_folder_moved(&mut self, volume_key, from, to)`: the open rows of the
     folder and the folders below it (`CatalogRowId::Folder`) stay open under their new paths.
  5. **The open tabs (`catalog_tab.rs`, `tabs.rs`).**
     `CatalogSearch::catalog_folder_moved(&mut self, volume_key, from, to)`:
     - `kind` `Folder` on the moved folder or below it gets its new `folder`; its `name` becomes
       the new path's last part only when the tab is of the moved folder itself and `to` is not
       empty, else it is kept;
     - each `known` entry of that volume under `from` gets its new `folder` (the map's keys, the
       old paths, are not changed);
     - a new field `moved: bool` is set when anything above changed.

     `load_catalog_files` in `tabs.rs` finds the current image by `same_image` only when one side
     is offline, and only when no path is equal. When `catalog.moved` is true it tries `same_image`
     first, for every image, and the equal path after it: a folder moved inside or above its own
     old place can give one image the path another one had. It clears `moved` when the answer has
     been loaded.
  6. **The texts (`catalog_text.rs`, exported in `lib.rs`):**
     - `CatalogText::LocateFolder`: "Locate Folder…"; `CatalogText::LocateFolderTitle`: "Locate a
       Catalog Folder" (beside `AddFolder` and `AddFolderTitle`);
     - `catalog_being_updated_text()`: "The catalog is being updated.";
     - `locate_refusal_text(folder: &Path, refusal: &LocateRefusal, letter: char)`: `OtherDisk`
       "{folder} is on another disk. Pick a folder on the same disk."; `Held` "{folder} cannot be
       used: the catalog already holds {root}.", the root by `folder_on_letter`;
     - `locate_link_text(folder: &Path)`: "{folder} is reached through a link, which the catalog
       does not follow. Pick the folder itself.";
     - `locate_checking_text(folder: &Path)`: "Looking for the catalog's images in {folder}…";
     - `locate_none_found_text(folder: &Path)`: "None of the catalog's images were found in
       {folder}. Nothing was changed.";
     - `locate_done_text(from: &Path, to: &Path)`: "The catalog folder {from} is now {to}. Its
       images are being checked.".
  7. **The glossary:** a row "Locate Folder…" beside "Update Catalog": the command on a catalog
     folder shown as not found, which says where on the same disk the folder is now; it opens the
     folder dialog Locate a Catalog Folder (as the row "Add Folder…" names its dialog).
- **Tests to add:**
  - `moved_path`: the folder itself, one below it, a folder with a similar name (`Photos2`), an
    empty `to`, an empty `from`, `å` in a name, another letter case (not under);
  - `locate_target`: another disk; the old place; a free place; the same path on another disk's
    root does not hold it; on, inside and above another root; inside and above its own old place;
  - the check, with a real catalog file and a temporary folder: found; none found; found only in
    a subfolder; no images in the catalog folder gives `true`; only Missing rows; the same
    name with another size is not found, also when it is the only file; a name that is a folder is
    not a file; `index_reads_folder` for a folder, a missing one, and one at and below a junction
    (made as the existing junction tests of `catalog_index.rs` make theirs); a catalog file that cannot be opened gives an error; more than 200
    images: at most 200 are tried, spread over the whole list (test the choice of indexes as a
    function of its own; the very last index need not be among them); a thread that ends without
    an answer gives the error (a check built from a given receiver in the test module);
  - `not_found_root`: true on a not-found root only, not on a folder below it, not on a root not
    connected, in conflict or connected;
  - the open rows after a move: the folder and one below it stay open, a similar name and another
    disk's same path are unchanged;
  - the tabs: the kinds and names of point 5, `known` under and not under the folder, `moved`; and
    that `load_catalog_files` keeps the current image after a move, also when its old path now
    belongs to another image (`P\2024` moved to `P`, with `P\2024\x.jpg` current and
    `P\2024\2024\x.jpg` in the tab), and that `moved` is false afterwards. `tabs.rs`'s helper
    `catalog_hits` gives every file the same empty key, folder and name: the test sets its own,
    with the current image not first;
  - every text of point 6, word for word.
- **Not in this task:** `main.rs` (T533); the catalog's write (T531).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13. A new public item that nothing uses yet must
  not give a `dead_code` warning: export it from `lib.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added (K-Q91, K-Q112, K-Q115–K-Q117); waits for T531, its cold read and the chain review |
| 2026-12-12 | Blocked | Cold read (fresh agent): doable as written, the named files are enough. Made clear: `LocateCheck::start`'s arguments and public fields, no wake callback, one `poll` answer; the `Reader` is dropped before the files are looked for; the sample's list and indexes; `same_image` before the equal path after a move; the dialog's title in the glossary; the tests for a thread without an answer and for the current image |
| 2026-12-12 | Blocked | Chain review (noted in T531): an image is found by name and size (owner, K-Q117) and by the index's own rule; a folder reached through a link is refused (`index_reads_folder`, `locate_link_text`); `catalog_index.rs` added to the files |
| 2026-12-12 | Open | T531 is done; cold read and chain review noted above. Set Open |
| 2026-12-12 | Ready for review | Added the target and image checks, moved library rows and tab identities, and added the command, dialog and status texts. All 15 new tests passed. `Mode: ordinary`, `PW_TESTDATA: set`. `Tested state at start:` `Tested state: HEAD 861ab7d402080e3a1222b2fe66cac3e85251d62a`, `Tested state: files 8fb59c15299af404a1ec90490d516ad44d8cfe0ad163f7b4649d09cb616b1edb`. `Tested state at end:` `Tested state: HEAD 861ab7d402080e3a1222b2fe66cac3e85251d62a`, `Tested state: files 8fb59c15299af404a1ec90490d516ad44d8cfe0ad163f7b4649d09cb616b1edb`. `Tested state: unchanged during the run`. All seven checks OK, 4157 passed, 140 ignored by default, 0 failed. |
| 2026-12-12 | Done | Review (reviewer): points 1–7 are done as written and every named test is there. The `Reader` is dropped before the first file is looked for; the sample's indexes are `i * len / count`; a file counts only by the index's own rule (`local_stamp`) and the same size. The test of the current image has the old path taken by another image, so it fails if the equal path is tried first. Only the files of the list are changed. Reviewer's `.\tools\check.ps1`: all seven steps OK, 4157 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD 861ab7d, files 8fb59c15…, the same as the agent's run). No extra code review (one crate, eight code files). No new owner decision, no leftovers (the limit of 200 images is in T533's list for `known-limits.md`). No `CHANGELOG.md` line: nothing in the program uses it yet |
