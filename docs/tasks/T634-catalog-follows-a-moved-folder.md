# T634. The catalog follows a folder RawStride renamed or moved on one drive — Open

- **Why:** ADR 0035 FO3a, §2.6 (FO-Q11). When RawStride renames or moves a folder within one drive
  (T632's file part; the shell is FO4a), the catalog must follow without failing on what the disk
  has already done. T531's `Change::MoveFolder` already moves the rows of `folders` **and** `roots`
  under the folder, so a catalog folder renamed itself already gets its new path; but it refuses
  (`FolderOutsideRoots`, `FolderHeld`, `NestedRoot`, `FolderNotInCatalog`), as Locate Folder…
  needs. This task adds the change FO4a sends after a move, which handles those cases as K-Q46
  says. Nothing in the program uses it yet.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/record.rs`,
  `crates/rawstride-catalog/src/writer.rs`, `crates/rawstride-catalog/src/tests.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — it moves or removes the rows of every image of a folder; a fault costs the
  owner a new index of the folder or, at worst, the archive.
- **What the user will notice (with FO4a):** a folder renamed or moved inside a catalog folder
  keeps its images' ratings, texts, thumbnails and Last Import, and they are not read again; a
  folder moved out of every catalog folder leaves no Missing images behind.
- **What:**
  1. **A new change in `Change`** (`record.rs`), with the same fields as `MoveFolder` (volume key,
     `from`, `to`, both from the volume's root, checked as `MoveFolder` checks them), except that an
     empty `to` is `InvalidRecord("to")`: a folder renamed or moved on the disk never becomes the
     volume's top, and an empty `to` would count every row of the volume as held. `MoveFolder`
     and Locate Folder… are not changed. As every change, it is part of the batch's one
     transaction: an error leaves the catalog exactly as before the batch.
  2. **What it does,** decided **before any row is changed** (`move_folder` deletes rows at `to`
     and moves paths before its last checks, so calling it and catching its error would leave a
     half-made move), in this order:
     - nothing of the catalog at or under `from` (no folder, no root, or an unknown volume), or
       `from == to`: nothing is changed and **no error** (the plan's "Taken up when a step is
       written": a folder without catalog rows is normal here);
     - otherwise the move is made exactly as `MoveFolder` makes it, when `MoveFolder` would
       succeed;
     - when `MoveFolder` would refuse and **no root lies at or under `from`** (refused because
       `to` lies outside every catalog folder, or `to` holds images, Missing ones included, that
       are not under `from`): K-Q46. Every image row in a folder at or under `from` is removed,
       as `Change::Remove` removes one: its `search` row deleted by hand (no cascade covers it),
       texts, keywords and Last Import by the cascade, and its id added to the batch's removed ids
       so its stored thumbnail is deleted after the commit. The folder rows at or under `from`
       (empty ones too) are removed. Nothing at `to` is touched:
       rows already there stay as they are (a Missing image there may be found again when FO4a
       reads `to`);
     - when `MoveFolder` would refuse and **a root lies at or under `from`**: the same error as
       `MoveFolder` gives, and nothing is changed (§2.6: repaired as after a move in File
       Explorer; FO4a shows it).
  3. **The report:** the removed images are counted in `WriteReport`'s `removed`, as `Remove`
     counts them; nothing else in `WriteReport` changes. A move counts nothing, as `MoveFolder`.
  4. No other table, no schema change, no new `CatalogError` variant.
- **Tests to add** (`tests.rs`; each reads the catalog back through `Reader`, and through
  `open_read` and SQL where `Reader` shows nothing (empty folder rows, Last Import, thumbnails);
  each error test shows that roots, folders and images are as before):
  - a folder inside a root to another place in it, and a root renamed itself: the same result as
    `MoveFolder` (ids, fields, Last Import, thumbnails kept);
  - a folder from one root into another root on the same volume: moved, ids kept;
  - only the letter case changed (`summer` → `Summer`), for a folder and for a root: moved;
  - an empty `to`: `InvalidRecord("to")`, nothing changed;
  - a folder moved onto a catalog folder that is "not found" (a root at `to`, no rows under it):
    the rows under `from` are removed, the root stays;
  - unknown folder, unknown volume, `from == to`: no error, nothing changed;
  - a folder with images in it and in a subfolder, and an empty subfolder row, moved out of every
    root: its image rows, folder rows, `search` hits, keywords, Last Import entries and thumbnails
    are gone, `removed` counts them, the rest of
    the root and other volumes are untouched;
  - `to` holding a Missing image and an image not Missing, not under `from`: the rows under `from`
    are removed, the rows at `to` are unchanged (Missing mark included);
  - a root moved into another root (`NestedRoot`), a folder holding a root moved onto a place that
    holds images (`FolderHeld`): the error, and nothing changed;
  - a batch of a `SetMissing` and the new change that fails: the mark is not stored either;
  - after a removal, `Upsert` at `to` makes new rows; after a move, `Upsert` with the new path
    changes the same row.
- **Not in this task:** any change in `rawstride` (FO4a: reading `to` afterwards, waiting for a
  running catalog check, the texts); a move to another drive (FO3b); `MoveFolder` itself.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11 and 12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Blocked | Added (ADR 0035 FO3a; T531's `MoveFolder` already moves the `roots` rows, so FO3a is the K-Q46 cases). Waits for its cold read |
| 2026-12-20 | Open | Cold read (fresh agent): doable with the named files (`rawstride`'s only other match on `Change` has a catch-all arm). Made clear: the choice is made before any row changes, since `move_folder` changes rows before its last checks; an empty `to` is refused (it would count every row of the volume as held); the `search` rows and the removed ids for the thumbnails; tests for a case-only rename, an empty `to` and a "not found" root at `to`. Nothing for the owner |
