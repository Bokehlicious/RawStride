# T468. Catalog: RawStride's own writes, moves and deletes reach the catalog (ADR 0030 K4b) — Blocked: waits for T467

- **Why:** ADR 0030 §3.4 and K-Q44–K-Q47, K-Q50 (decided by the owner 2026-12-07, §5.4): after
  RawStride's own write has answered, the written file is handed to the index's quiet work (T467),
  which reads it again; a move removes the old row and reads the new place; a delete removes the
  rows. This is the shared after-write hook that ADR 0021's rename and copy will call too (§8).
  Second of three tasks: T467 → T468 → T469.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_follow.rs` (new);
  - `crates/rawstride/src/lib.rs` (the module's declaration and `pub use` of its items, as for
    the other catalog modules: `main.rs` is a separate binary crate that imports the library);
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the hook meets the move, delete and write flows of the window, and the cache
  must follow the catalog's roots and the drives.
- **What:**
  1. **What a write hands over** (`catalog_follow.rs`, plain Rust, `pub`): `pub enum OwnWrite {
     Written(PathBuf), Moved { from: PathBuf, to: PathBuf }, Removed(PathBuf) }`. A pure function
     turns a list of `OwnWrite`s, the connected catalog folders as `IndexRoot`s, and each parent
     folder's `CatalogPlace` (passed as a map from the parent folder's `PathBuf`) into (a) the
     `Change::Remove`s and (b) the files to read grouped by root, `(stored folder, path)` each, as
     `import_catalog_files` does for an import:
     - only paths that `is_listed` (`lib.rs`) are taken; a sidecar or other file is skipped;
     - a path's stored folder is its parent's `CatalogPlace::path`, its root the connected root on
       the same volume whose path the folder equals or `lies_under`; a path under no catalog
       folder is skipped; its file name is the one in the path (a remove matches the stored name
       exactly; the folder tabs' paths come from the disk's listing, so they have its spelling);
     - `Written(p)`: `p` read; `Removed(p)`: `p`'s row removed; `Moved { from, to }`: `from`'s row
       removed and `to` read (K-Q46); each half only where its path lies in a catalog folder.
  2. **A cache of the catalog's places** (`main.rs`, a `Loupe` field): the connected catalog
     folders (the catalog's `roots()` with `read_drives()` and `root_state`, `Connected` only, as
     `import_catalog_place` does; a disk in `Conflict` is skipped) and the `CatalogPlace` of each
     parent folder already looked up. It is built at first use and kept, not rebuilt per frame
     (`read_drives` asks every drive, and `catalog_place` makes several disk calls per folder: on
     the UI thread at every frame with an answer, a sleeping disk would stall the window). It is
     cleared where the catalog's roots or the drives change: the catalog turned on or off, Save
     on the page Catalog, Start a New Catalog…, a catalog folder forgotten (`forget_root`'s call
     sites), and wherever the window reads the drives again (`see_volumes`, the library's
     Refresh). A `roots()` error leaves the cache empty and hands nothing over (the page Catalog
     shows the roots error); a refused `catalog_place` is kept as refused. T469 uses the same
     cache.
  3. **The hook** (`main.rs`): `Loupe::catalog_after_write(&mut self, writes: Vec<OwnWrite>)`,
     called at most once per frame with all of that frame's answers. It does nothing when `writes`
     is empty or the catalog's state is not `Open` (off, in use by another window, failed: K-Q50).
     Otherwise it makes each relative path absolute against the current directory (as the
     `take_written` loop resolves its paths today), takes the places from the cache (looking up a
     new parent folder once), and applies point 1: the removes in one `self.catalog.write(changes)`
     (an error is reported and stops the index as `poll_catalog_after_writes` does with a write
     error), then `catalog_index.add_written(root, files)` per root. Nothing waits for a read.
  4. **Where it is called** (`main.rs`), only for answers that succeeded (K-Q45):
     - the loop over `self.metadata.take_written()` in `draw`: each `WriteAnswer` with
       `succeeded` gives `Written(path)`;
     - `follow_moves`: each `MoveAnswer::Moved { result: Ok(moved), .. }` gives one
       `Moved { from, to }` per entry of `moved` (sidecars and partners included; point 1 keeps
       the images); each `MoveAnswer::MovedBack { moved, result: Ok(()), .. }` gives
       `Moved { from: entry.to, to: entry.from }` per entry. This is taken from every answer,
       whichever running batch or undo it belongs to;
     - `follow_deletes`: each `DeleteAnswer::Deleted { result: Ok(paths), .. }` gives
       `Removed(p)` for every path in `paths` (the files sent to the Recycle Bin, the image's
       partners included: deleting a RAW+JPEG pair removes both rows).
     Each of the three is a pure helper in `main.rs` over a slice of the answers
     (`&[WriteAnswer]`, `&[MoveAnswer]`, `&[DeleteAnswer]`) returning `Vec<OwnWrite>`.
     `follow_moves` and `follow_deletes` call theirs on the answers they take before consuming
     them and push the result into a new `Loupe` field (`own_writes: Vec<OwnWrite>`); the
     `take_written` loop pushes its own; `draw` takes the field once per frame, after those three
     have run, and passes it to `catalog_after_write`.
  5. **The Catalog menu** (`main.rs`): `command_enabled` greys Update Catalog and Read Every Image
     Again only while `catalog_index.counting()` is true (T467), not for quiet work alone. The
     resume before `start` (`if !self.catalog_index.running()`) uses `counting()` instead.
- **Tests to add:**
  - `catalog_follow.rs` (plain, every platform): a written image in a catalog folder is read; a
    sidecar (`.xmp`) and a file outside every catalog folder are skipped; a move inside one
    catalog folder, between two catalog folders, out of every catalog folder (remove only) and
    into one from outside (read only); a delete gives one remove; files of two roots come in two
    groups.
  - `main.rs`, every platform: one test per helper of point 4: a succeeded `WriteAnswer`, `Moved`,
    `MovedBack` and `Deleted` (with a partner) give `Written`, `Moved`, the reversed `Moved` and a
    `Removed` per file; a failed one gives nothing.
  - `main.rs` (`#[cfg(windows)]`, a `Loupe` with a catalog as T464's and T465's tests build one,
    skipped with a message when the test's drive has no volume key; a second catalog folder built
    as `photos()` builds one): (1) `catalog_after_write` with `Written` of an image in a catalog
    folder: stored after the index finishes; (2) `Moved` between two catalog folders: the old row
    gone, the new one stored; (3) `Removed` of an image and its partner: both rows gone; (4) the
    catalog `Off`: nothing stored and no run; (5) Update Catalog is enabled while only quiet work
    runs; (6) the cache: a second call in a later frame does not read the roots again, and after
    a catalog folder is removed through the page Catalog's Save, a write in it hands nothing
    over.
- **Not in this task:** the watcher of open folders (T469, K-Q48); ADR 0021's rename and copy
  (they call the hook when they are built); moving a row without reading the image again
  (K-Q46). Limits for `known-limits.md` at Done: a move that failed halfway and left files at the
  new place (the answer's error is a text, so the files left are not known): Missing rows and new
  rows at the next change check; a removed or moved file whose path is spelled in another case
  than the disk's (for example opened from the command line): its row is not removed, and the next
  change check marks it Missing; a move or delete while the catalog is off, in another window or
  just before closing leaves a Missing row that nothing removes (K7's drift check may).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added at the chain review of T467–T469, split from T467 (its cold read is in T467's log): the hook in the shell, with the chain review's changes: a cache of the connected roots and the folders' places instead of a lookup per frame on the UI thread, cleared where the roots or drives change; a delete removes every file sent to the Recycle Bin (a RAW+JPEG pair left the JPEG's row); the Catalog menu and the resume moved here from T467; the limits for `known-limits.md` listed |
