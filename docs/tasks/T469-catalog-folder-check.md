# T469. Catalog: an open folder changed from outside is checked at once (ADR 0030 K4c) — Open

- **Why:** ADR 0030 §3.4, K-Q38 and K-Q48 (decided by the owner 2026-12-07, §5.4): when the
  watcher of open folders (ADR 0026) sees a change in a folder inside a catalog folder, the
  catalog runs its change check for that folder alone, so a file added, changed or removed by
  another program is followed without Update Catalog. Last of three tasks: T467 → T468 → T469; it
  uses T467's quiet work and folder helper, and T468's cache of the catalog's places.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:**
  - `crates/rawstride-catalog/src/reader.rs`;
  - `crates/rawstride-catalog/src/tests.rs`;
  - `crates/rawstride/src/catalog_scan.rs`;
  - `crates/rawstride/src/catalog_index.rs`;
  - `crates/rawstride/src/catalog_follow.rs`;
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, and the index's queue and disk threads (concurrency).
- **What:**
  1. **One folder's stamps** (`rawstride-catalog`, `reader.rs`): `Reader::folder_stamps(volume_key,
     folder)` returns the `StoredStamp`s of exactly that folder, not its subfolders (`stamps`
     reads a whole subtree; for an open catalog folder itself that is every image of it, at every
     change). Same row form and order as `stamps`.
  2. **One folder's listing** (`catalog_scan.rs`): `list_folder(dir, folder, stop)` lists the
     images of one folder as `list_root` does (the same entry rules, sidecars and stamps; the same
     `Listing`), but does not go into subfolders and reports no subfolders (its
     `unreadable_folders` and `invalid_name_folders` stay empty). `list_root` keeps its behaviour;
     shared code is factored out rather than copied.
  3. **The folder check** (`catalog_index.rs`): `CatalogIndex::check_folder(root, folder)` queues
     a quiet item (T467) of a new `Work::Folder { folder }`, `folder` in stored form. It queues
     nothing when `folder` does not equal or `lies_under` `root.path`, when T467's helper says
     `list_root` would not enter it (an open hidden folder would otherwise get rows the next Update
     Catalog marks Missing), or when the root was forgotten (T467 point 8). It clears a pause as
     `add_written` does (T467 point 7) and is ordered as quiet work (T467 point 3). On the disk
     thread it works as `Work::Root` does, limited to the folder:
     - the listing by `list_folder`; the stored stamps by `folder_stamps`; `catalog_scan::plan`
       with `full = false`;
     - the metadata reader is started only when the plan has something to read (`process` starts
       it before planning today; for a folder check that would start an ExifTool process at every
       check);
     - a file in flight with its current stamp is left out (T467 point 4), so a rating's
       `add_written` read and the watcher's `Changed` that the same write causes read the file
       once;
     - the reads, and the `Missing` and found marks as deferred marks (T467 point 6). A folder
       check's deferred marks carry its folder; when they are sent, a folder that no longer
       exists drops them (a folder deleted in Explorer gives `Changed` before `Ended`; the folder
       check marks nothing for a folder it cannot see, as K-Q36 does for a whole catalog folder;
       a change check of the catalog folder still marks a deleted subfolder's images Missing, as
       today);
     - **notices:** as T467 point 5 for quiet work; a folder that cannot be listed does nothing
       (the tab shows its own message; the next change check takes it up).
  4. **No double queueing:** a `check_folder` is not queued while a `Work::Root` of its catalog
     folder **waits** (that check has not listed yet, so it will see the change), nor while a
     `Work::Folder` of the same root and folder waits. While a `Work::Root` of its catalog folder is
     being worked on, it is queued (that check listed before the change, and can last hours). A
     `Work::Root` queued by `start` removes the waiting `Work::Folder` items of its catalog folder.
  5. **The trigger** (`main.rs`): `poll_folder_watcher` collects the folders of the frame's
     `WatchEvent::Started(folder)` and `WatchEvent::Changed(folder)` (a watch's start counts as a
     change, T249) and passes them, once per frame, to
     `Loupe::catalog_folders_changed(&mut self, folders: Vec<PathBuf>)`. It does nothing when the
     list is empty or the catalog's state is not `Open`; otherwise it takes the connected roots and
     each folder's `CatalogPlace` from T468's cache (a new folder looked up once), maps each folder
     with a new entry point in `catalog_follow.rs` (a folder, not a file: no `is_listed` check)
     beside T468's, and calls `catalog_index.check_folder(root, stored folder)`. A folder under no
     catalog folder, or a refused `catalog_place`, does nothing. The tab's own handling of the
     events is unchanged.
  6. **Cost, said so it is not mistaken for a fault:** a watch starts at every tab open and Reload
     Folder, and RawStride's own write also gives `Changed` (at most one per folder every 2 s
     during a batch), so a folder check runs often; it costs a listing of one folder and one
     query of that folder's rows, and starts no ExifTool process when nothing is to be read.
- **Tests to add:**
  - `rawstride-catalog` (`tests.rs`): `folder_stamps` returns a folder's rows and not its
    subfolder's, in `stamps`' order.
  - `catalog_scan.rs`: `list_folder` lists a folder's images and their sidecar stamps but not a
    subfolder's images, and reports no subfolders; `list_root` on the same tree still lists both.
  - `catalog_index.rs` (the fixture with a fake `CatalogReads` that counts reads and starts): (1)
    `check_folder` reads a new and a changed file, marks a gone file `Missing`, removes the mark of
    a file found again, and leaves a subfolder's rows as they were; (2) with nothing to read, no
    file is read and no reader is started; (3) `add_written` of a file followed by `check_folder`
    of its folder reads it once; (4) no `Work::Folder` is queued while a `Work::Root` of its
    catalog folder waits, one is queued while it is worked on, and a `start` removes a waiting
    one; (5) `progress()` stays `None`; (6) a folder that does not exist changes nothing and gives
    no notice; (7) a folder removed after its listing and before its marks are sent gets no
    `Missing` marks; (8) a folder outside `root`, a hidden folder and a forgotten root queue
    nothing; (9) after a move and its undo (the row removed, the file back with its old stamp),
    a `check_folder` of its folder reads it again.
  - `main.rs` (`#[cfg(windows)]`, as T468's tests, skipped when the drive has no volume key):
    `catalog_folders_changed` with a folder in a catalog folder starts a check that marks a file
    deleted on disk `Missing`; a folder outside every catalog folder and the catalog `Off` start
    nothing.
- **Not in this task:** watching the catalog folders themselves (K-Q13: not done); a folder's
  subfolders; the drift check (K7).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's hand check of K4 (K-Q51 and the note of 2026-12-07 in ADR 0030 §5.4). The page
  Catalog's counts are read when the page opens, so Settings is closed and opened again before
  each reading: (1) an image in a catalog folder deleted in RawStride: the number of images
  falls; a RAW+JPEG pair deleted: it falls by two; (2) an image moved between two catalog
  folders: the counts follow; (3) an image moved out of every catalog folder: the count falls;
  (4) with a folder inside a catalog folder open, a file deleted in Explorer: the number of
  Missing images rises without Update Catalog.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added as T468 (ADR 0030 K4, K-Q44–K-Q51 decided by the owner 2026-12-07) |
| 2026-12-07 | Blocked | Cold read: rewritten. The stamps read for the folder's subtree, not the root's, and filtered; a folder `list_root` would not enter (hidden, system, invalid name) queues nothing; `list_folder` reports no subfolders; the reader started only when there is something to read; a folder check sends no listing, root or reads notices; its `Missing` marks dropped if the folder is gone when they are written (K-Q36); the double read avoided by the disk thread's kept stamps of files it read, since `active_files` and `chunk` are cleared before each item; a `start` removes waiting folder checks; `check_folder` clears a pause as `add_written`; the trigger collected once per frame into `catalog_folders_changed` with a folder entry point in `catalog_follow.rs`; the cost said; tests (2), (7), (8) and the hidden-folder test added |
| 2026-12-07 | Blocked | Chain review: renumbered T469 (T467 split into T467 and T468). Changed: `Reader::folder_stamps` for exactly one folder (`rawstride-catalog` added; the subtree of an open catalog folder was every image of it, every 2 s during a batch); the folder helper moved to T467 (with junctions); T467's in-flight stamps instead of kept stamps (test 9: a move and its undo); a folder check queued while a change check of its catalog folder is worked on (it listed before the change), not only while one waits; the marks' folder carried with them for the gone-folder rule, and the K-Q36 reason said exactly; the places from T468's cache; the hand check says to open the page Catalog again and adds a RAW+JPEG pair |
| 2026-12-07 | Open | T468 done (its cache of the catalog's places is built inline in `catalog_after_write`; point 5 takes it from there). Set Open |
