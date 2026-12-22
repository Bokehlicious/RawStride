# T647. The catalog forgets a deleted folder — Done

- **Why:** ADR 0035 step FO5 (§2.10), the third task of `docs/tasks/plans/fo5-chain.md`. When a
  folder has gone to the Recycle Bin, its images leave the catalog as a deleted image does
  (ADR 0030 K-Q47), and a catalog folder in it leaves the list (FO-Q44).
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/record.rs`, `writer.rs`,
  `tests.rs`; `docs/test-inventory.md`.
- **What the user notices:** nothing yet; a later task sends the change after a delete.
- **What:** one new change for a write batch, beside the one that removes a catalog folder. It names
  a volume and a folder, with the path from the volume's root as the other folder changes have it.
  1. **Removed, not marked Missing:** the folder and every folder under it, with their images and
     everything stored for those: search rows, their links to keywords (the shared list of keyword
     words stays, as today), texts, values, editor links, the mark of the last import, thumbnails.
     Images already marked Missing or unreadable go too. Existing code
     removes a set of folders this way; it is used, not written again.
  2. **Catalog folders:** each one that is the folder or lies under it leaves the list. One above
     it stays, with its other folders and images.
  3. **The volume:** when this change took the volume's last catalog folder, the volume is removed
     as when a catalog folder is removed today. Rows on it that lie under no catalog folder go with
     it and are counted, their search rows and thumbnails too (removing the volume alone would leave
     those behind). While the volume keeps a catalog folder, or when the change took none, the volume
     stays and such rows outside the folder are not touched.
  4. **What counts as under:** whole parts of the path on the same volume, as the other folder
     changes compare them, also where letter case is concerned. `Sommar 2` is not under `Sommar`.
  5. **Nothing to remove** (an unknown volume, a folder the catalog does not hold) is not an error
     and changes nothing.
  6. **Refused, with nothing changed:** an empty volume key and a path the other folder changes
     refuse. The volume's own root is refused too: a drive's root is never deleted.
  7. **The report** counts the images and catalog folders removed, as for the other changes.
- **What must never happen:** a row outside the folder removed or changed, except with the volume
  (point 3); half of the change kept.
  It is part of the batch's one transaction: if anything in the batch fails, the catalog is as it
  was. Thumbnails lie in a file of their own and are removed after the batch is saved, as today; a
  failure there does not undo the change.
- **Tests to add,** each through the writer on a catalog the test makes:
  - an ordinary subfolder with folders under it, one of them without images, and images with search
    text, a keyword, an editor link, a last-import mark and a thumbnail, one image marked Missing:
    all of it gone, the counts right; the catalog folder above it, `Sommar 2` beside `Sommar`, a
    folder that differs only in letter case and the same path on another volume all keep their rows
    and thumbnails;
  - the folder is a catalog folder; it lies above two catalog folders; it lies under one and holds
    none: the right ones leave the list;
  - the volume goes with its last catalog folder, and stays when another is left; an image under no
    catalog folder is kept while the volume stays, and goes with its search row and thumbnail when
    the volume does;
  - an unknown volume and an unknown folder change nothing; each refusal of point 6 changes nothing;
  - a batch whose later change fails leaves every row, search row and thumbnail as before;
  - after the change, a folder restored to the same path is stored as new images, without the old
    thumbnails.
- **Not in this task:** sending the change, tabs, the list in Settings, waiting for a closed catalog,
  and catalog work running at the same time (later tasks of the chain).
- **Rules:** `AGENTS.md` §3 and §5; no schema change, no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-22 | Blocked | Added (ADR 0035 FO5, chain task 3). Waits for its cold read |
| 2026-12-22 | Open | Cold read (a fresh agent): nothing stops the task, nothing needs the owner. Written in: what goes with the volume (rows under no catalog folder), which contradicted "What must never happen"; the shared keyword words stay. For the chain: the sender uses the catalog's own spelling of the folder |
| 2026-12-22 | Ready for review | Added `Change::RemoveFolder` and five writer tests. `check.ps1` all OK, 5064 passed, 169 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD a041cd7bc1e79eafc9615003e6c1baa8283cc321<br>Tested state: files 1e391cafc2c5edee52f899eb5cd9610d666ce6fec30bf48fb46625fa2742ff86<br>Tested state at end:<br>Tested state: HEAD a041cd7bc1e79eafc9615003e6c1baa8283cc321<br>Tested state: files 1e391cafc2c5edee52f899eb5cd9610d666ce6fec30bf48fb46625fa2742ff86<br>Tested state: unchanged during the run |
| 2026-12-22 | Done | Review: approved, nothing sent back. The change was read against every point and test of the task: `remove_folders`, `path_under_root` and `validate_folder_path` are used, not written again, and a drive's root is refused. The reviewer's `check.ps1` all OK (5064 passed, 0 failed, 169 ignored), same `Tested state` as the row above, no code warnings. Only the named files changed. No new decision. Left: nothing. CHANGELOG: none (the user notices nothing yet) |
