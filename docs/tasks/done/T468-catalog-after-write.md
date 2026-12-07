# T468. Catalog: RawStride's own writes, moves and deletes reach the catalog (ADR 0030 K4b) — Done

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
     parent folder already looked up (`Option<CatalogPlace>`, `None` for a refused one; the key is
     the absolute parent path as given). It is built lazily, at the first hook call that has
     writes, and kept, not rebuilt per frame (`read_drives` asks every drive, and `catalog_place`
     makes several disk calls per folder: on the UI thread at every frame with an answer, a
     sleeping disk would stall the window). It is cleared:
     - where the catalog's roots change: `save_catalog_page` (the catalog turned on or off, catalog
       folders added or removed) and Start a New Catalog…;
     - wherever the window reads the drives: every call of `see_volumes` (Settings opened, the
       library's Refresh, startup), `start_catalog_index` and `import_catalog_place`;
     - when it is older than 60 seconds at the time of use, since a disk can be plugged in, moved
       to another letter or woken without any of the above (a catalog disk on a new letter would
       otherwise keep its old letter here, and T467 would drop its work as a disk gone; a refusal
       of a sleeping disk would stay).
     A `roots()` error leaves the cache empty and hands nothing over (the page Catalog shows the
     roots error). T469 uses the same cache.
  3. **The hook** (`main.rs`): `Loupe::catalog_after_write(&mut self, writes: Vec<OwnWrite>)`,
     called at most once per frame with all of that frame's answers. It does nothing when `writes`
     is empty or the catalog's state is not `Open` (off, in use by another window, failed: K-Q50).
     Otherwise it makes each relative path absolute against the current directory (as the
     `take_written` loop resolves its paths today), takes the places from the cache (looking up a
     new parent folder once), and applies point 1: the removes in one `self.catalog.write(changes)`
     (an error is handled as `poll_catalog_after_writes` handles a write error:
     `add_catalog_write_error(error, self.catalog_index.running())`, then the index is stopped),
     then `catalog_index.add_written(root, files)` per root. Nothing waits for a read.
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
       partners included: deleting a RAW+JPEG pair removes both rows); each
       `DeleteAnswer::Deleted { result: Err(error), .. }` gives `Removed(p)` for every path in
       `error.deleted` (a delete that failed part-way: those files are already in the Recycle Bin).
     Each of the three is a pure helper in `main.rs` over a slice of the answers
     (`&[WriteAnswer]`, `&[MoveAnswer]`, `&[DeleteAnswer]`) returning `Vec<OwnWrite>`.
     `follow_moves` and `follow_deletes` call theirs on the answers they take before consuming
     them and push the result into a new `Loupe` field (`own_writes: Vec<OwnWrite>`); the
     `take_written` loop pushes its own; `draw` takes the field once per frame, after those three
     have run, and passes it to `catalog_after_write`.
  5. **The Catalog menu** (`main.rs`): `command_enabled` greys `Command::UpdateCatalog` and
     `Command::ReadCatalogAgain` only while `catalog_index.counting()` is true (T467), not for
     quiet work alone. The block before `start` in `start_catalog_index`
     (`if !self.catalog_index.running()`, which resumes and clears `catalog_index_write_error`)
     uses `counting()` instead, both parts.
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
    skipped with a message when the test's drive has no volume key; a second catalog folder made
    by a new helper beside `photos()`, which makes only `Photos`): (1) `catalog_after_write` with `Written` of an image in a catalog
    folder: stored after the index finishes; (2) `Moved` between two catalog folders: the old row
    gone, the new one stored; (3) `Removed` of an image and its partner: both rows gone; (4) the
    catalog `Off`: nothing stored and no run; (5) Update Catalog is enabled while only quiet work
    runs; (6) the cache: a `#[cfg(test)]` count of cache builds shows that a second call does not
    build it again, that a call after `save_catalog_page` does, and that a call more than 60 s
    after the build does (the build time set back in the test); after a catalog folder is removed
    through `save_catalog_page` (as the existing tests call it), a write in it hands nothing over;
    (7) a delete that failed part-way: the rows of the files in its `deleted` list are gone.
- **Not in this task:** the watcher of open folders (T469, K-Q48); ADR 0021's rename and copy
  (they call the hook when they are built); moving a row without reading the image again
  (K-Q46). Limits for `known-limits.md` at Done: a move that failed halfway and left files at the
  new place (the answer's error is a text, so the files left are not known): Missing rows and new
  rows at the next change check; a written, removed or moved file whose path is spelled in another
  case than the disk's (for example opened from the command line): a written one is not read (the
  index's `exact_local_file` refuses it) and a removed one's row stays, until the next change
  check reads it or marks it Missing; for up to 60 s after a disk is plugged in or moved to
  another letter, writes on it are not handed over (the cache); a move or delete while the catalog is off, in another window or
  just before closing leaves a Missing row that nothing removes (K7's drift check may).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added at the chain review of T467–T469, split from T467 (its cold read is in T467's log): the hook in the shell, with the chain review's changes: a cache of the connected roots and the folders' places instead of a lookup per frame on the UI thread, cleared where the roots or drives change; a delete removes every file sent to the Recycle Bin (a RAW+JPEG pair left the JPEG's row); the Catalog menu and the resume moved here from T467; the limits for `known-limits.md` listed |
| 2026-12-07 | Blocked | Cold read: the cache's clearing places named (`save_catalog_page`, Start a New Catalog…, every `see_volumes`, `start_catalog_index`, `import_catalog_place`) and a 60 s age limit added, since a disk can be plugged in or change letter without a window action; a refused place kept as `None`, built lazily; a delete that failed part-way removes the rows of its `deleted` files; the hook's write error handled as `poll_catalog_after_writes`; the command names and the `catalog_index_write_error` reset follow `counting()`; test (6) through a test-only build count, test (7) added, a helper for the second catalog folder; the case limit extended to written files and the cache's 60 s to the known limits |
| 2026-12-07 | Open | T467 done; the chain review is in T467's log. Set Open |
| 2026-12-07 | Ready for review | Completed catalog hand-over for metadata writes, moves, undo and deletes, including the recycled files from a partial failure. The connected-root and parent-place cache expires after 60 seconds and is cleared by drive and catalog changes, including when a queued root edit finishes. Catalog update commands remain available during quiet reads. All five check steps OK, 3745 passed, 135 ignored, 0 failed. The existing pause-button test failed on the first run and passed on the unchanged-state verification run. All 17 connected catalog window tests also passed with output visible and no skips. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state: HEAD 2295c7e3dd27a7492731eb64384cf926a4415b05` · `Tested state: files 7dbdd9d13134595c67debe7ea77ce30a135da618fa9c4318631a159fd005b589` · `Tested state: unchanged during the run`. |
| 2026-12-07 | Ready for review | Review: the code follows points 1–5 and every test asked for is there; the added `catalog_root_write_pending` (the cache cleared again when Save's root write has gone through) is accepted. A write followed at once by a move leaves no old row: the index checks the file's stamp again before its upsert (`catalog_index.rs`). The reviewer's `check.ps1` failed: `catalog_task_buttons_pause_and_resume_the_index` (also in the agent's first run), and on its own it failed 20 of 20 runs; `catalog_commands_require_an_open_idle_catalog` has the same race since `command_enabled` follows `counting()`, and T470's cold read found it in `a_paused_catalog_index_only_needs_polling_for_pending_writes` too. All three are made deterministic in T470; Done waits for it. At Done: the four limits above to `known-limits.md`, a `CHANGELOG.md` line |
| 2026-12-07 | Done | T470 done (the three tests hold a counted run). The reviewer's `check.ps1` on T468 and T470 together: all OK, 3745 passed, 135 ignored, 0 failed, no clippy code warnings. The four limits under "Not in this task" moved to `known-limits.md` ("The catalog following RawStride's writes"); a `CHANGELOG.md` line under Added; plan K4 row: T468 done; T469 set Open |
