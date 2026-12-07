# T467. Catalog: the index's quiet work, for reads after a write (ADR 0030 K4a) — Done

- **Why:** ADR 0030 §3.4 and K-Q44, K-Q48, K-Q49 (decided by the owner 2026-12-07, §5.4): after
  RawStride's own write the catalog reads the written file again through its index, without
  showing it in the status line or the Tasks list, and soon enough that a search in the same
  session shows the new values. This task gives the index that kind of work (*quiet* work); T468
  hands RawStride's writes, moves and deletes to it, and T469 the watcher's folder changes. First
  of three tasks: T467 → T468 → T469.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_index.rs`;
  - `crates/rawstride/src/catalog_scan.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the index's run state, queues and disk threads (concurrency).
- **What:**
  1. **Quiet items** (`catalog_index.rs`): `CatalogIndex::add_written(root, files)` takes the same
     arguments as `add_files` and reads the files the same way (`Work::Files`, the same
     verification, the same K-Q37 stamp check at `poll` before a record is written), but the item
     is *quiet*: `ItemState` gets a `quiet` flag, and `Shared::add`, `read`, `subtract` and
     `discard` leave a quiet item out of `Counts::total` and `Counts::done`. An `add_written` while
     a quiet `Work::Files` item of the same root still waits adds its files to that item (no
     duplicates, kept in a set), so a batch of 2,000 rated images does not make 2,000 items or
     rebuild `Run::enqueue`'s `inputs` for each.
  2. **Counting** (`CatalogIndex::counting()`): true from the first counted (not quiet) item until
     the moment the run would give `Finished` if it held only that work: while a counted item waits
     or is worked on, a batch of a counted item waits to be written, or a counted item's deferred
     marks are not yet sent and written (point 6). The state for it is kept right on every path
     that ends an item: done, `discard`, `discard_queue`, a disk thread that fails to start,
     `forget_root` and `stop`. `progress()` returns `None` while `counting()` is false, so neither
     the Tasks row nor the status line's catalog part shows quiet work; while it is true, they show
     only the counted work, as today. `running()` keeps its meaning (any run), so
     `catalog_needs_poll` still polls quiet work and a write failure still stops it.
  3. **Order** (so a search in the same session shows the new values, ADR 0030 §6): a quiet item
     is queued before the disk's waiting counted items, after the quiet items already waiting. A
     counted item being worked on (a change check or a full re-read can take hours) takes the
     disk's waiting quiet items between its chunks (each chunk is at most 20 images), then goes
     on. Quiet work follows the give-way of K-Q43 (`give_way`) and the pause (point 7) as counted
     work does.
  4. **A write during a read, and no double read:**
     - today `Run::enqueue` drops a new file that is in the disk's `active_files` or `chunk`, and
       `prune_imports` drops waiting duplicates of a file just read. A file RawStride writes while
       the index reads it would then lose its quiet read, and the old record fails the K-Q37 check
       at `poll`, so the new values would wait for the next Update Catalog. So a quiet file is
       never dropped by those two, and `prune_imports` skips quiet items before it verifies any
       path (it touches the disk for every waiting file today);
     - `Shared` keeps the files **in flight**: for each record sent to the batch channel, its
       path and the stamp (`ListedImage`) it was read with, until its write is answered
       (`collect_writes`) or the record is dropped at `poll` (the K-Q37 check, a forgotten item,
       `can_write`). A quiet file whose current stamp equals its in-flight stamp is left out at its
       read (it was just read with that content; its record waits for the writer, so the stored
       stamp is still the old one). Only in-flight records count, not every file the thread ever
       read: after a move and its undo, or a restore from the Recycle Bin, a file has its old
       stamp again but its row was removed, and it must be read.
  5. **Failures and notices:** a quiet item sends no `ReadsFailed`, `RootNotFound` or
     `ListingFailed`, and its failure (the reader does not start, the tool fails) ends only that
     item: the disk thread goes on with the next item and keeps its deferred marks (today any
     failure in `process` ends the thread and drops every deferred mark). A disk gone is noticed
     as today when counted work waits or runs on that disk (so a change check still gets its line,
     K-Q36), and silently otherwise. A quiet item's unreadable files join the `Unreadable` sum only
     while `counting()` is true; otherwise they are not reported (the page Catalog counts them,
     K-Q41), so each rating of an unreadable image does not add a Tasks line.
  6. **Deferred marks** (`DiskThread::run`): today they are sent when the disk's queue is empty.
     With quiet items arriving at every rating, that could hold a change check's `Missing` and
     found marks without end. They are sent when no counted item is left on the disk, waiting or
     being worked on, even if quiet items wait. The reason they wait at all (a later item may find
     the disk gone) stays: they are not sent when the disk is gone.
  7. **Pause** (K-Q49): quiet work waits while the index is paused. With no counted work there is
     no Tasks row and so no Resume button, so whenever `counting()` is false the pause is cleared,
     as a start does: when quiet work is added to an index without counted work, and when counted
     work ends by `forget_root` or `stop` while paused.
  8. **A forgotten catalog folder:** after `forget_root(volume_key, path)`, `add_written` for that
     root queues nothing until a `start` names that root again (its `RemoveRoot` batch may not be
     written yet, and an upsert does not check that its root exists).
  9. **Folders the change check does not enter** (`catalog_scan.rs`): a pure helper, factored out
     of `list_root`'s own rule, says whether `list_root` would enter a folder below a catalog
     folder: not if the folder, or any folder between the catalog folder and it, is one
     `list_root` skips (hidden or system, a symbolic link or junction, `$RECYCLE.BIN`,
     `System Volume Information`, an invalid name). On the disk thread a quiet file in such a
     folder is left out (otherwise it gets a row the next Update Catalog marks Missing). T469 uses
     the same helper.
- **Tests to add** (`catalog_index.rs`, the existing fixture with a fake `CatalogReads` that counts
  reads and starts; `catalog_scan.rs` for the helper):
  1. `add_written` stores the file; `progress()` is `None` and `counting()` false throughout;
     `running()` true until the run finishes.
  2. `add_written` during a counted run leaves `total` unchanged; two `add_written` calls while the
     first waits make one item.
  3. A quiet file added while a counted item waits is read first; one added while a counted item is
     worked on (the fake reads blocked mid-run) is read before that item's next chunk.
  4. While a counted run is paused, a quiet file waits until `resume`; on an index paused with no
     counted work, `add_written` clears the pause and the file is stored; a counted run paused,
     its catalog folder forgotten: the pause is cleared and a waiting quiet file is read.
  5. A quiet file on a drive given way to is read only after the deadline.
  6. A file added by `add_written` while the same file is in the active chunk (reads blocked
     mid-chunk, the file's stamp changed) is read again and stored with its new stamp.
  7. A file whose record is in flight with an equal stamp is not read again; once that record is
     written, an `add_written` of the file with the same stamp (after its row was removed) reads
     it.
  8. A quiet item whose reader fails to start: a counted item queued after it still runs, and its
     `Missing` marks are written; no notice for the quiet item.
  9. Deferred marks of a change check are written while quiet items keep arriving; `counting()`
     stays true until they and the last batch are written.
  10. A quiet file's unreadable result gives no `Unreadable` notice when nothing is counted.
  11. After `forget_root`, `add_written` for that root queues nothing; after a `start` of it, it
      does.
  12. The helper (`catalog_scan.rs`): a hidden folder, a folder below one, and a junction are
      refused (`#[cfg(windows)]`, the test sets the attribute or makes the junction); a plain
      folder is accepted; a quiet file in a hidden folder is not stored.
- **Not in this task:** what calls `add_written` (T468) and the folder check (T469); the Catalog
  menu's commands and the resume before `start` in `main.rs` (T468).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text is added. `docs/tasks/README.md` rules 1–13. A test that
  seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added (ADR 0030 K4, K-Q44–K-Q51 decided by the owner 2026-12-07) |
| 2026-12-07 | Blocked | Cold read: `catalog_follow` is `pub` with a `pub use` in `lib.rs` (`main.rs` is a separate binary crate); the quiet flag on `ItemState`; `counting()` defined until the counted work's last batch is written and kept right on every path that ends an item; quiet work sends no reads, root or disk notices; the race of a write during the file's read fixed (quiet files are not dropped as duplicates; the disk thread's kept stamps leave out a file already read with the same stamp; T468 uses them too); the pause cleared whenever no counted work is left; relative paths made absolute; a `roots()` error skips silently; the collection as pure helpers over the answers in `main.rs`, gathered in an `own_writes` field and passed once per frame; the remove's exact spelling said, its limit for `known-limits.md`; tests (6)–(9) and the helper tests added |
| 2026-12-07 | Blocked | Chain review (T467–T469): the task was too big for one layer and is split; this task is the index only, the hook in the shell is T468, the watcher T469 (formerly T468). Changed here: the kept stamps replaced by the files *in flight* until their write is answered (kept stamps lost rows after a move and its undo, or a restore, since a rename keeps size and mtime); a quiet item's failure ends only that item and keeps the deferred marks (it ended a running change check without a line); deferred marks sent when no counted work is left on the disk (quiet items arriving at every rating held them); `counting()` covers the counted marks; quiet items queue before waiting counted work and are taken between a running check's chunks (they waited behind an hours-long check); waiting quiet items merged and skipped by `prune_imports` before any disk call (a 2,000-image batch was O(n²) and about 200,000 file-system calls); a quiet unreadable file reported only while counting (a Tasks line per rating); a forgotten root takes no quiet work until started again (an upsert could put rows back under a removed catalog folder); the folder helper moved here from T469, with junctions, and used for quiet files. Tests renumbered 1–12 |
| 2026-12-07 | Open | The owner approved the chain review's two additions to K-Q49 (quiet work before waiting change-check work, point 3; a quiet unreadable image reported only while counting, point 5), recorded in ADR 0030 §5.4. T468's own cold read done (its log). Set Open |
| 2026-12-07 | Open | Implemented quiet index work and added 15 tests. With owner approval, the existing stop test now verifies that stopping clears the pause. The ordinary check passed formatting, personal data, 3,730 tests (135 ignored), and clippy. Cargo audit failed on the existing serde_json 1.0.154 lockfile entry (RUSTSEC-2026-0649 and RUSTSEC-2026-0650). Tested state at start and end: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files c0b51d8d92bdd818e0cda726c355dd42645a9d9ff08b81c6c08a8bdd71fd5bbe`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files c0b51d8d92bdd818e0cda726c355dd42645a9d9ff08b81c6c08a8bdd71fd5bbe`, `Tested state: unchanged during the run`. |
| 2026-12-07 | Open | Pinned serde_json to 1.0.157 in rawstride and rawstride-metadata, preserving preserve_order, and updated Cargo.lock with the precise update. The ordinary check passed all five steps, including cargo audit (four allowed warnings). Tests: 3,730 passed, 135 ignored. Tested state at start and end: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files 191b3341cea9fb9131fe71a079c6d662fd9ff189adc82e5ce88e8cce603ab6e4`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files 191b3341cea9fb9131fe71a079c6d662fd9ff189adc82e5ce88e8cce603ab6e4`, `Tested state: unchanged during the run`. |
| 2026-12-07 | Open | Review, sent back. (1) Regression in `DiskThread::run`: the old code cleared the queue's `active_path`, `active_root`, `active_files` and `chunk` after the loop; the new code clears them only at the start of `next_item`, so a thread that breaks on a failure (disk gone, reader start failure) leaves them set. While the run lives on (another disk working, writes waiting, quiet work), `Run::enqueue` then drops a `start` of that same root (`active_root`) and imports whose path is in the stale `active_files` or `chunk`, and no thread starts to clear them. Fix: clear the four fields when `run` ends, on every path, as before; test: a disk thread ends on a failure while another disk keeps the run alive, then a `start` of the same root on the first disk is read. (2) Same kind, smaller: a quiet item never calls `prune_imports(.., true)`, so its chunk's paths stay in `queue.chunk` after the read (also when read between a counted item's chunks); clear `queue.chunk` after a quiet chunk's read. No other findings: the counting, pause, in-flight table, order, deferred marks, notices and the folder helper match points 1–9; tests 1–12 are present; the changed stop test follows point 7. serde_json 1.0.157 (owner, 2026-12-07) is recorded in the ADRs at Done |
| 2026-12-07 | Ready for review | Applied both review findings. Clear active queue state on worker exit and clear the chunk after quiet reads without pruning. A regression test retries the same root after reader startup fails while a second disk remains active. All five ordinary check steps passed (3,731 tests passed, 135 ignored). Tested state at start and end: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files 2fec033cdb13e58c3f17771b777d0752372b1d4f87ae71b91b9de56d9d4b8c16`, `Tested state: HEAD 90badd68d6a0f7b2f37e91733df9da32246fa728`, `Tested state: files 2fec033cdb13e58c3f17771b777d0752372b1d4f87ae71b91b9de56d9d4b8c16`, `Tested state: unchanged during the run`. |
| 2026-12-07 | Done | Second review: both findings fixed (`Queue::clear_active`, called by `next_item` and `discard_queue`, so every path that ends a disk thread or its start clears the active fields; a quiet chunk clears `queue.chunk` after its read); the new test `retries_the_same_root_after_its_disk_thread_fails` fails on the old code (the second `start` was dropped against the stale `active_root`). Approved. `list_root` now lists a subfolder whose metadata cannot be read as unreadable instead of entering it, so it agrees with `enters_folder`: accepted. serde_json `=1.0.157` (owner, 2026-12-07) recorded in ADR 0007 §17 D2 and ADR 0031 §9, committed on its own before this task. Windows `check.ps1` (reviewer's comparison with `test-state.ps1`: tree unchanged since the agent's run): all OK, 3731 passed, 135 ignored, 0 failed, no clippy code warnings. `test-inventory.md` updated by the agent (rawstride 2133). Leftovers: none; the known limits of the after-write hook are T468's (its "Limits for `known-limits.md` at Done"). No CHANGELOG line: nothing calls `add_written` until T468. T468 set Open |
