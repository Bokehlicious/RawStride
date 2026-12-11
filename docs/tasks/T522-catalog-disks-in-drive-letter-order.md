# T522. The catalog's disks are listed in drive-letter order — Open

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
     1. the letter of its `RootState::Connected(letter)` or `NotFound(letter)`;
     2. otherwise the root's `last_letter` (also for `NotConnected` and `Conflict`, as `disk_name`
        already does for the letter it shows);
     3. a disk with no letter at all comes after every disk that has one.
  3. Ties (the same letter, or both without a letter) are ordered by the disk row's name
     (`text`'s name, compared without regard to case, as the folder rows are), then by volume key.
     Keep the key in the disk's own data (do not parse it back out of the row text).
  4. Do not change `Reader::roots()`, `catalog_shell.rs` (the Settings list stays in volume-key
     order), the order of the folders under a disk, or `FolderTree`.
- **Tests to add** (in `library_catalog.rs`'s tests, through `catalog_rows`):
  - Three disks whose volume keys sort in the opposite order to their letters come out in letter
    order.
  - A disk that is not connected is placed by its `last_letter`, between connected disks.
  - A disk whose folder was not found is placed by its letter.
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
