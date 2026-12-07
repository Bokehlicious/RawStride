# T467. Catalog: RawStride's own writes, moves and deletes reach the catalog (ADR 0030 K4a) — Blocked: waits for the chain review

- **Why:** ADR 0030 §3.4 and K-Q44–K-Q47, K-Q49, K-Q50 (decided by the owner 2026-12-07, §5.4):
  after RawStride's own write has answered, the catalog reads the written file again through its
  index, so a search in the same session shows the new values; a move removes the old row and reads
  the new place; a delete removes the row. These reads are quiet: they are not counted in the
  status line or the Tasks list. First of two tasks: T467 → T468 (the watcher of open folders).
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_index.rs`;
  - `crates/rawstride/src/catalog_follow.rs` (new);
  - `crates/rawstride/src/lib.rs` (the module's declaration and `pub use` of its items, as for
    the other catalog modules: `main.rs` is a separate binary crate that imports the library);
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the index's run state and threads (concurrency), and more than one layer of the
  shell.
- **What:**
  1. **Quiet work in the index** (`catalog_index.rs`): `CatalogIndex::add_written(root, files)`
     takes the same arguments as `add_files` and reads the files the same way (`Work::Files`, the
     same verification, the same K-Q37 stamp check before a record is written), but the item is
     *quiet*: `ItemState` gets a `quiet` flag, and `Shared::add`, `read`, `subtract` and `discard`
     leave a quiet item out of `Counts::total` and `Counts::done`.
     - A new `CatalogIndex::counting()` is true from the first counted (not quiet) item until the
       moment the run would give `Finished` if it held only that work: while a counted item waits
       or is worked on, or a batch of a counted item waits to be written. The state for it (for
       example a count of live counted items in `Shared`) is kept right on every path that ends an
       item: done, `discard`, `discard_queue`, a disk thread that fails to start, `forget_root`
       and `stop`. So the Tasks row and status part end when they do today, not earlier.
     - `progress()` returns `None` while `counting()` is false, so neither the Tasks row nor the
       status line's catalog part shows quiet work. `running()` keeps its meaning (any run), so
       `catalog_needs_poll` still polls quiet work and a write failure still stops it.
     - **Notices:** quiet work sends no `ReadsFailed`, `RootNotFound` or disk-gone notice (the
       next change check takes it up); its unreadable images join the run's `Unreadable` sum
       (K-Q49); a write failure is reported as for any batch.
     - **A write during a read** (the cold read found the race): today `Run::enqueue` drops a new
       file that is in the disk's `active_files` or `chunk`, and `prune_imports` drops waiting
       duplicates of a file just read. A file RawStride writes while the index reads it would then
       lose its quiet read, and the old record fails the K-Q37 check, so the new values would wait
       for the next Update Catalog. Instead, a quiet file is never dropped by those two; each disk
       thread keeps, while it lives, the stamp (`ListedImage`) each file had when it read it, and a
       quiet file whose current stamp equals the one already read is left out at its own read.
       T468 uses the same kept stamps for its folder check.
  2. **Pause** (K-Q49): quiet work waits while the index is paused. With no counted work there is
     no Tasks row and so no Resume button: whenever `counting()` is false, the pause is cleared,
     as a start does (`main.rs` resumes before `start` when nothing runs): when quiet work is added
     to an index without counted work, and when counted work ends by `forget_root` or `stop` while
     paused. Quiet work follows the give-way of K-Q43 (`give_way`) unchanged.
  3. **The Catalog menu**: `command_enabled` greys Update Catalog and Read Every Image Again only
     while `counting()` is true, not for quiet work alone. The resume before `start` in `main.rs`
     (`if !self.catalog_index.running()`) uses `counting()` instead. A start during quiet work adds
     its catalog folders to the same run (`start` already does `get_or_insert_with`).
  4. **What a write hands over** (`catalog_follow.rs`, plain Rust; `pub`, reached from `main.rs`
     through `lib.rs`): `pub enum OwnWrite {
     Written(PathBuf), Moved { from: PathBuf, to: PathBuf }, Removed(PathBuf) }`, the shared
     after-write hook's input, which ADR 0021's rename and copy will use too (ADR 0030 §8). A pure
     function turns a list of `OwnWrite`s, the stored catalog folders as connected `IndexRoot`s, and
     each parent folder's `CatalogPlace` (looked up by the caller and passed as a map from the
     parent folder's `PathBuf`) into (a) the `Change::Remove`s
     and (b) the files to read grouped by root, `(stored folder, path)` each, as
     `import_catalog_files` does for an import:
     - only paths that `is_listed` (`lib.rs`) are taken; a sidecar or other file is skipped;
     - a path's stored folder is its parent's `CatalogPlace::path`, its root the connected root on
       the same volume whose path the folder equals or `lies_under`; a path under no catalog
       folder is skipped; its file name is the one in the path (a remove matches the stored name
       exactly; the folder tabs' paths come from the disk's listing, so they have its spelling);
     - `Written(p)`: `p` read; `Removed(p)`: `p`'s row removed; `Moved { from, to }`: `from`'s row
       removed and `to` read (K-Q46); each half only where its path lies in a catalog folder.
  5. **The hook** (`main.rs`): `Loupe::catalog_after_write(&mut self, writes: Vec<OwnWrite>)`,
     called at most once per frame with all of that frame's answers. It does nothing when `writes`
     is empty or the catalog's state is not `Open` (off, in use by another window, failed: K-Q50).
     Otherwise it makes each relative path absolute against the current directory (as the
     `take_written` loop resolves its paths today), reads the catalog's `roots()` (an error skips
     the whole call silently; the page Catalog shows a roots error) and `read_drives()` once,
     keeps the `Connected`
     roots (`root_state`, as `import_catalog_place` does; a disk in `Conflict` is skipped), calls
     `catalog_place` once per distinct parent folder (a refusal skips that folder's files), and
     applies point 4: the removes in one `self.catalog.write(changes)` (an error is reported and
     stops the index as `poll_catalog_after_writes` does with a write error), then
     `catalog_index.add_written(root, files)` per root. Nothing waits for a read.
  6. **Where it is called** (`main.rs`), only for answers that succeeded (K-Q45):
     - the loop over `self.metadata.take_written()` in `draw`: each `WriteAnswer` with
       `succeeded` gives `Written(path)`;
     - `follow_moves`: each `MoveAnswer::Moved { result: Ok(moved), .. }` gives one
       `Moved { from, to }` per entry of `moved`; each `MoveAnswer::MovedBack { moved, result:
       Ok(()), .. }` gives `Moved { from: entry.to, to: entry.from }` per entry. This is taken from
       every answer, before the `match` that applies it to the running batch or undo (the file has
       moved whichever batch it belongs to);
     - `follow_deletes`: each `DeleteAnswer::Deleted { image, result: Ok(_), .. }` gives
       `Removed(image)`.
     Each of the three is a pure helper in `main.rs` over a slice of the answers
     (`&[WriteAnswer]`, `&[MoveAnswer]`, `&[DeleteAnswer]`) returning `Vec<OwnWrite>`, so it can be
     tested without the metadata worker. `follow_moves` and `follow_deletes` call theirs on the
     answers they take before consuming them, and push the result into a new `Loupe` field
     (`own_writes: Vec<OwnWrite>`); the `take_written` loop pushes its own; `draw` takes the field
     once per frame, after those three have run, and passes it to `catalog_after_write`.
- **Tests to add:**
  - `catalog_follow.rs` (plain, every platform): a written image in a catalog folder is read; a
    sidecar (`.xmp`) and a file outside every catalog folder are skipped; a move inside one
    catalog folder, between two catalog folders, out of every catalog folder (remove only) and
    into one from outside (read only); a delete gives one remove; files of two roots come in two
    groups.
  - `catalog_index.rs` (the existing fixture with a fake `CatalogReads`): (1) `add_written` stores
    the file, `progress()` is `None` and `counting()` false throughout, `running()` true until the
    run finishes; (2) `add_written` during a counted run leaves the run's `total` unchanged; (3)
    while a counted run is paused, a quiet file waits until `resume`; (4) on an index paused with
    no counted work, `add_written` clears the pause and the file is stored; (5) a quiet file on a
    drive given way to (`give_way`) is read only after the deadline; (6) a file added by
    `add_written` while the same file is in the active chunk (the fake reads blocked mid-chunk, the
    file's stamp changed) is read again and stored with its new stamp; (7) `add_written` of a file
    whose stamp equals the one the disk thread just read is not read again; (8) a counted run
    paused, its catalog folder forgotten (`forget_root`): the pause is cleared and a waiting quiet
    file is read; (9) `counting()` stays true while a counted item's last batch waits to be
    written.
  - `main.rs` (`#[cfg(windows)]`, a `Loupe` with a catalog as T464's and T465's tests build one,
    skipped with a message when the test's drive has no volume key): (1) `catalog_after_write`
    with `Written` of an image in a catalog folder: stored after the index finishes; (2) `Moved`
    between two catalog folders: the old row gone, the new one stored; (3) `Removed`: the row
    gone; (4) the catalog `Off`: nothing stored and no run; (5) Update Catalog is enabled while
    only quiet work runs (test 2 adds a second catalog folder, built as `photos()` builds one).
    And, on every platform, one test per helper of point 6: a succeeded `WriteAnswer`, `Moved`,
    `MovedBack` and `Deleted` give `Written`, `Moved`, the reversed `Moved` and `Removed`; a failed
    one gives nothing.
- **Not in this task:** the watcher of open folders (T468, K-Q48); ADR 0021's rename and copy
  (they call the hook when they are built); a move that failed halfway and left files at the new
  place (`MoveError::left`): nothing is handed over, the next change check finds them; moving a
  row without reading the image again (K-Q46); a removed or moved file whose path is spelled in
  another case than the disk's (for example opened from the command line): its row is not
  removed, and the next change check marks it Missing (to `known-limits.md` at Done).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added (ADR 0030 K4, K-Q44–K-Q51 decided by the owner 2026-12-07) |
| 2026-12-07 | Blocked | Cold read: `catalog_follow` is `pub` with a `pub use` in `lib.rs` (`main.rs` is a separate binary crate); the quiet flag on `ItemState`; `counting()` defined until the counted work's last batch is written and kept right on every path that ends an item; quiet work sends no reads, root or disk notices; the race of a write during the file's read fixed (quiet files are not dropped as duplicates; the disk thread's kept stamps leave out a file already read with the same stamp; T468 uses them too); the pause cleared whenever no counted work is left; relative paths made absolute; a `roots()` error skips silently; the collection as pure helpers over the answers in `main.rs`, gathered in an `own_writes` field and passed once per frame; the remove's exact spelling said, its limit for `known-limits.md`; tests (6)–(9) and the helper tests added |
