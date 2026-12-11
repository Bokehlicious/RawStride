# T522. The catalog's disks are listed in drive-letter order — Done

- **Why:** ADR 0030 K-Q107 (owner, 2026-12-11). In the library's Catalog section the disks come in
  the order of `Reader::roots()` (by volume key, which the user cannot see), while the Folders tree
  lists the drives by letter. Both are to be in drive-letter order.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/library_catalog.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, one file, the rule is fully given.
- **Looks like:** the Folders tree (`FolderTree::from_drives` in `library.rs`, sorted by letter).
- **What:**
  1. In `catalog_rows`, after the disk rows are made (the loop over `roots`) and before the rows
     are returned, order the disk rows (`CatalogRowId::Disk`) and leave the rows before them
     (All Photos, Last Import, Missing, Unreadable) where they are.
  2. The sort key of a disk, in this order:
     1. the letter of its disk state when that is `RootState::Connected(letter)` (the disk state
        is made with `root_state(&root.volume_key, "", drives, |_| true)`, so `NotFound` does not
        occur at disk level; a folder that is not found does not move its disk);
     2. otherwise the root's `last_letter` (also for `NotConnected` and `Conflict`, as `disk_name`
        already does for the letter it shows). A connected disk's current letter wins over its
        `last_letter`;
     3. a disk with no letter at all comes after every disk that has one.
  3. Ties (the same letter, or both without a letter) are ordered by the disk's name, the first
     element `disk_name` returns for its first root (not the row's `text`, which carries the
     "(on E:)" or "(not connected)" decoration), compared as
     `(name.to_lowercase(), name)` as the folder rows are, then by volume key.
     `CatalogRow` has no field for the key: collect `(volume_key → (letter, name))` in the loop
     that makes the disk rows, and sort the disk rows by it, looking each row up through its
     `CatalogRowId::Disk(volume_key)`. Do not parse the letter or name back out of the row text.
  4. Do not change `Reader::roots()`, `catalog_shell.rs` (the Settings list stays in volume-key
     order), the order of the folders under a disk, or `FolderTree`.
- **Tests to add** (in `library_catalog.rs`'s tests, through `catalog_rows`):
  - Three disks whose volume keys sort in the opposite order to their letters come out in letter
    order.
  - A disk that is not connected is placed by its `last_letter`, between connected disks.
  - A connected disk whose current letter differs from its stored `last_letter` is placed by the
    current letter.
  - A disk whose key is on two letters (`Conflict`) is placed by its `last_letter`.
  - A disk with no letter (not connected, `last_letter` `None`) comes last; two such disks are
    ordered by name, then by volume key.
  - Two disks with the same letter are ordered by name, then by volume key.
  - The first four rows (All Photos, Last Import, Missing, Unreadable) are still first.
- **Not in this task:** the Folders tree, the Settings list of catalog folders, a new setting.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13 (no new user-visible text here).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Open | Added (owner's decision K-Q107) |
| 2026-12-11 | Open | Cold read (reviewer, against `library_catalog.rs`, `catalog_volumes.rs`, `library_text.rs`): doable with the named files; one file of code, no other file needs to change; other tests that call `catalog_rows` (`main.rs`) have one disk and are unaffected, and `rows_follow_catalog_order…` (local on E before remote last Z) still holds. Fixed in the text: (1) the tie-break said "`text`'s name" while forbidding the row text: now `disk_name`'s name; (2) the disk state is made with `|_| true`, so `NotFound` never occurs at disk level: the rule and the test for it are replaced by a connected disk's letter beating `last_letter` and a `Conflict` test; (3) where the key is kept is now named. No new text for the user, so no glossary or text-module change |
| 2026-12-11 | Ready for review | Implemented Catalog disk ordering and added six tests. Ordinary check: all seven steps OK, 4067 passed, 139 ignored, 0 failed. HEAD moved in a documentation-only commit for T523, and the tested files fingerprint matched at start and end. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state at start:` · `Tested state: HEAD fe0fe4c03995e106f6cb466b8d3a334f5edca13a` · `Tested state: files be83ab00c1c9e99f59de32b9a4ee67d8e7d5b4c2c74ccc6b59c078506d61fde3` · `Tested state at end:` · `Tested state: HEAD b465186726e47abb83cc244c8dc767ba3ba1e9db` · `Tested state: files be83ab00c1c9e99f59de32b9a4ee67d8e7d5b4c2c74ccc6b59c078506d61fde3` · `Tested state: CHANGED during the run` |
| 2026-12-11 | Done | Review (reviewer): the diff matches every point of What; `Reader::roots()`, `catalog_shell.rs`, the folders under a disk and `FolderTree` are unchanged; no panic path; the six tests cover all seven test bullets (the first four rows are checked in every test through `assert_disk_order`). Reviewer's `.\tools\check.ps1`: all seven steps OK, 4067 passed, 0 failed, 139 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD b465186). `docs/test-inventory.md`: the total 4067 also takes in T521's two `rawstride-catalog` tests, whose total T521 had not raised; T521 added to the heading's list. `CHANGELOG.md`: one line under Changed. ADR 0030 K-Q107 already recorded. No leftovers |
