# T468. Catalog: an open folder changed from outside is checked at once (ADR 0030 K4b) — Blocked: waits for T467

- **Why:** ADR 0030 §3.4, K-Q38 and K-Q48 (decided by the owner 2026-12-07, §5.4): when the
  watcher of open folders (ADR 0026) sees a change in a folder inside a catalog folder, the
  catalog runs its change check for that folder alone, so a file added, changed or removed by
  another program is followed without Update Catalog. Second of two tasks: T467 → T468; it uses
  T467's quiet work and its path-to-catalog-folder mapping.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_scan.rs`;
  - `crates/rawstride/src/catalog_index.rs`;
  - `crates/rawstride/src/catalog_follow.rs`;
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the index's queue and disk threads (concurrency), and the interplay with
  T467's quiet work.
- **What:**
  1. **One folder's listing** (`catalog_scan.rs`): `list_folder(dir, folder, stop)` lists the
     images of one folder as `list_root` does (the same entry rules, sidecars and stamps; the same
     `Listing`), but does not go into subfolders and reports no subfolders (its
     `unreadable_folders` and `invalid_name_folders` stay empty). `list_root` keeps its behaviour;
     shared code is factored out rather than copied. A pure helper says whether `list_root` would
     enter a folder: it would not if the folder, or any folder between the catalog folder and it,
     is one `list_root` skips (hidden or system, `$RECYCLE.BIN`, `System Volume Information`, an
     invalid name); the same rule as `list_root`'s, factored out.
  2. **The folder check** (`catalog_index.rs`): `CatalogIndex::check_folder(root, folder)` queues
     a quiet item (T467 point 1) of a new `Work::Folder { folder }`, `folder` in stored form. It
     queues nothing when `folder` does not equal or `lies_under` `root.path`, or when the helper of
     point 1 says `list_root` would not enter it (otherwise an open hidden folder would get rows
     the next Update Catalog marks Missing). Like `add_written`, it clears a pause when
     `counting()` is false (T467 point 2). On the disk thread it works as `Work::Root` does,
     limited to the folder:
     - the listing by `list_folder`; the stored stamps from `Reader::stamps(volume_key, folder)`
       (the folder and its subfolders), kept only where the stamp's folder equals `folder` exactly,
       so subfolders are never touched; `catalog_scan::plan` with `full = false`;
     - the metadata reader is started only when the plan has something to read (`process` starts
       it before planning today; for a folder check that would start an ExifTool process at every
       check);
     - the reads, and the `Missing` and found marks as deferred marks, as for a root. Before a
       folder check's `Missing` marks are written, its folder must still exist: if it is gone (a
       folder deleted in Explorer gives `Changed` before `Ended`), its marks are dropped (K-Q36: a
       missing folder is not marked image by image). As for a root, the marks are written when the
       disk's queue is done;
     - **notices:** a folder check sends none of `ListingFailed`, `UnreadableFolders`,
       `RootNotFound` or `ReadsFailed` (a folder that cannot be listed or read does nothing; the
       tab shows its own message; the next change check takes it up). Its unreadable images join
       the run's `Unreadable` sum (K-Q49), and a write failure is reported as for any batch.
  3. **No double work** (K-Q48):
     - T467's kept stamps (each disk thread keeps the stamp each file had when it read it) also
       apply to a `Work::Folder` item: a file whose current stamp equals the one already read is
       left out (its record may still wait in the batch channel or the writer, so the stored
       stamp is still the old one). A `Work::Root` item does not use them. So a rating's
       `add_written` read and the watcher's `Changed` that the same write causes read the file
       once. A file the folder check reads that waits in a later `Work::Files` item is left to
       that item's own check of the kept stamps (T467 point 1);
     - a `check_folder` is not queued while a `Work::Root` of its catalog folder waits or runs
       (`active_root`), nor while a `Work::Folder` of the same root and folder waits (one that runs
       may have listed before the change, so a new one is queued then); a `Work::Root` queued by
       `start` removes the waiting `Work::Folder` items of its catalog folder.
  4. **The trigger** (`main.rs`): `poll_folder_watcher` collects the folders of the frame's
     `WatchEvent::Started(folder)` and `WatchEvent::Changed(folder)` (a watch's start counts as a
     change, T249) and passes them, once per frame, to
     `Loupe::catalog_folders_changed(&mut self, folders: Vec<PathBuf>)`. It does nothing when the
     list is empty or the catalog's state is not `Open`; otherwise it reads the roots and drives
     once and calls `catalog_place` once per distinct folder, and maps each folder with a new
     entry point in `catalog_follow.rs` (a folder, not a file: no `is_listed` check) beside
     T467's, then calls `catalog_index.check_folder(root, stored folder)`. A folder under no
     catalog folder, or a refused `catalog_place`, does nothing. The tab's own handling of the
     events is unchanged.
  5. **Cost, said so it is not mistaken for a fault:** a watch starts at every tab open and Reload
     Folder, and RawStride's own write of a file also gives `Changed`, so a folder check runs
     often; with point 2 and 3 it costs a listing of one folder and one stamps query, and starts
     no ExifTool process when nothing is to be read.
- **Tests to add:**
  - `catalog_scan.rs`: `list_folder` lists a folder's images and their sidecar stamps but not a
    subfolder's images, and reports no subfolders; `list_root` on the same tree still lists both;
    the helper refuses a hidden folder and a folder below one (the test sets the attribute,
    `#[cfg(windows)]`).
  - `catalog_index.rs` (the fixture with a fake `CatalogReads` that counts reads and starts): (1)
    `check_folder` reads a new and a changed file, marks a gone file `Missing`, removes the mark of
    a file found again, and leaves a subfolder's rows as they were; (2) with nothing to read, no
    file is read and no reader is started; (3) `add_written` of a file followed by `check_folder`
    of its folder reads it once; (4) no `Work::Folder` is queued while a `Work::Root` of its
    catalog folder waits, and a `start` removes a waiting one; (5) `progress()` stays `None`; (6) a
    folder that does not exist changes nothing and gives no notice; (7) a folder removed after its
    listing and before its marks are written gets no `Missing` marks; (8) a folder outside `root`
    queues nothing.
  - `main.rs` (`#[cfg(windows)]`, as T467's tests, skipped when the drive has no volume key):
    `catalog_folders_changed` with a folder in a catalog folder starts a check that marks a file
    deleted on disk `Missing`; a folder outside every catalog folder and the catalog `Off` start
    nothing.
- **Not in this task:** watching the catalog folders themselves (K-Q13: not done); a folder's
  subfolders; the drift check (K7); a query of exactly one folder in `rawstride-catalog` (the
  folder's subtree is read and filtered instead).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's hand check of K4 (K-Q51 and the note of 2026-12-07 in ADR 0030 §5.4): (1) an
  image in a catalog folder deleted in RawStride: the page Catalog's number of images falls; (2)
  an image moved between two catalog folders: the counts follow; (3) an image moved out of every
  catalog folder: the count falls; (4) with a folder inside a catalog folder open, a file deleted
  in Explorer: the number of Missing images rises without Update Catalog.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added (ADR 0030 K4, K-Q44–K-Q51 decided by the owner 2026-12-07) |
| 2026-12-07 | Blocked | Cold read: rewritten. The stamps read for the folder's subtree, not the root's, and filtered; a folder `list_root` would not enter (hidden, system, invalid name) queues nothing; `list_folder` reports no subfolders; the reader started only when there is something to read; a folder check sends no listing, root or reads notices; its `Missing` marks dropped if the folder is gone when they are written (K-Q36); the double read avoided by the disk thread's kept stamps of files it read, since `active_files` and `chunk` are cleared before each item; a `start` removes waiting folder checks; `check_folder` clears a pause as `add_written`; the trigger collected once per frame into `catalog_folders_changed` with a folder entry point in `catalog_follow.rs`; the cost said; tests (2), (7), (8) and the hidden-folder test added |
