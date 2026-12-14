# T518. The catalog's thumbnails filled in the background — Done

- **Why:** ADR 0030 K-Q87, K-Q99, K-Q101, K-Q102 and K-Q104 (3) (owner, 2026-12-09 and
  2026-12-11). T517 makes a thumbnail when an image is indexed. The images already in the catalog
  have none: they are filled in the background after the change check at start (and after Update
  Catalog), only on connected disks, at low priority and pausable, with their progress in the
  Tasks list.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/main.rs` (where `IndexNotice`,
  `IndexProgress` and T517's `thumbnail_errors` are handled), `crates/rawstride/src/lib.rs`
  (exports only), `docs/test-inventory.md`.
- **Model:** Opus — background work on the index's disk threads, with its own queue place, counts
  and pause, and a disk that goes away.
- **Looks like:** the catalog's indexing progress today: the same row in the Tasks list
  (`draw_tasks`) with its Pause and Resume buttons (`TaskAction::PauseCatalog`,
  `ResumeCatalog`) and progress bar, and the same short form in the status line
  (`catalog_status`).
- **What:**
  1. **A third kind of work, always last (`catalog_index.rs`).** A new `Work::Fill`. When a
     root's change check or full re-read (`Work::Root`) has finished without the disk going away,
     a `Work::Fill` for that root is queued on the same disk. The queue keeps fills behind all
     other work: quiet work still goes to the front and counted work (imports, folder checks,
     roots) is put before the first fill, so an import queued during a fill is indexed before the
     fill goes on. `next_item` and `start_disks` take a fill only when the disk has nothing else.
     A fill does not start the ExifTool reader (`process`'s reader is for read work only).
  2. **The fill's loop.** It asks T516's `Reader::images_needing_thumbnails(volume_key, root,
     READ_CHUNK)`, makes each with T515's `catalog_thumbnail` (the image's stored `orientation`),
     stores the result as T517's `stored_thumbnail` says, and sends a `Batch::Thumbnails`. It then
     **waits until that batch is written** before it asks again (writes go through `poll` on the
     UI thread, so the batch carries a reply channel that `poll` answers when the batch's receipt
     arrives or is dropped; the wait obeys `cancelled()`), so it never gets the same images
     twice; a dropped receipt or a reader error ends the fill of that root. It ends when the reader
     returns none. Before each thumbnail it checks `ready()` and `cancelled()` (pause, `give_way`,
     stop), as T517 does.
  3. **Slots.** Only two disk threads run at once (`Slot::reserve`). Between chunks a fill gives
     its slot back when another disk's work is waiting for one, and is queued again behind it, so
     a long fill never holds back another disk's change check or import.
  4. **Its own counts and pause.** The fill is not counted in `Counts` (done and total of
     indexing) and is not `quiet`. It has counts of its own: `total` is the sum of T516's
     `count_needing_thumbnails` for each root when its fill is queued, `done` the thumbnails
     made or stored as "none possible" since. `IndexProgress` gets a field `thumbnails: bool`;
     `progress()` returns the indexing progress while any indexing is counted, and the fill's
     (with `thumbnails: true`) while only a fill runs. `pause()` and `resume()` work on a fill as
     on indexing. `add_written` and `check_folder`, which call `resume()` when nothing is counted,
     do not clear a paused fill: a paused fill stays paused until the user resumes it.
  5. **Finished, running and Update Catalog.** `IndexNotice::Finished` still means indexing is
     done: it is sent when every counted and quiet item and its writes have drained, without
     waiting for a fill, so the library's counts (K-Q84) and a catalog tab's "updating" are as
     today. `running()` and `counting()` stay false while only a fill runs, so Update Catalog and
     Read Catalog Again stay enabled; starting either drops the queued and running fills, and the
     roots' change checks queue them again. `stop()`, `forget_root` and turning the catalog off
     stop a fill.
  6. **Only connected disks; a disk that goes.** A root whose volume does not match
     (`volume_matches`) is not filled. When the disk goes away during a fill, the fill ends
     without a `DiskGone` notice (`disk_loss` hands a quiet item's loss to a counted one; a fill
     alone gives none); the next start fills again.
  7. **Progress texts (`catalog_text.rs`).** `catalog_progress_text` and `catalog_status_text`
     read the new field. With `thumbnails: true`: the Tasks list "Making the catalog's
     thumbnails: {done} of {total} images." and, paused, "Making the catalog's thumbnails: paused
     at {done} of {total} images."; the status line "Thumbnails: {done} of {total}" and
     "Thumbnails: paused". The indexing texts are unchanged.
  8. **A failure (K-Q102, `main.rs`).** T517's `CatalogWritePoll::thumbnail_errors`, or an error
     answer of `images_needing_thumbnails` or `count_needing_thumbnails`, stops every fill (a new
     `CatalogIndex::stop_fill()`) and gives one new `IndexNotice::ThumbnailsFailed { error }`,
     whose text, from `catalog_thumbnails_failed_text(error)`, is "The catalog's thumbnails could
     not be saved: {error}. The catalog itself is not affected." It is shown once in the Tasks list
     through `catalog_index_notice_text` (its match gets the new arm), not as a catalog write
     error, and indexing goes on. The fill is tried again at the next start or Update Catalog.
  9. **Missing and unreadable images** are not filled: T516's reader leaves them out (K-Q73).
- **Tests to add** (`catalog_index.rs`, with the tests' existing fake reads, a catalog in a
  temporary folder and test JPEGs made with T515's `Encoder`):
  - after a change check that changed nothing, the images without thumbnails get them, the
    progress has `thumbnails: true`, and `Finished` came before the fill ended;
  - an import queued during a fill is indexed before the fill goes on;
  - with two disks' fills running, a third disk's change check gets a slot between chunks;
  - pause during a fill stops it before the next thumbnail; `add_written` while it is paused does
    not resume it; resume finishes it;
  - `running()` and `counting()` are false during a fill alone; Update Catalog during a fill
    drops it and fills again after the change check;
  - a root on a disk not connected is not filled; a disk removed during a fill gives no notice;
  - a fixture of text bytes is stored as "none possible" and not tried by a second fill;
  - a thumbnails batch the writer refuses stops the fill with one `ThumbnailsFailed` notice, and
    the image rows and indexing are unaffected;
  - `catalog_text.rs`: the four new progress texts, the unchanged indexing texts, and the failure
    text.
- **Not in this task:** a size limit or Empty Cache (K-Q89, K-Q103); showing the thumbnails
  (T519); disks not connected (K6d).
- **Rules:** `AGENTS.md`; `README.md` rule 13 (the new texts are made in `catalog_text.rs`).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (ADR 0030 K6b, chain T515 → T516 → T517 → T518 → T519) |
| 2026-12-11 | Blocked | Cold read: a fill is a third kind of work, always last; slots given back between chunks; counts and pause of its own, not cleared by `add_written`; `Finished`, `running()` and `counting()` mean indexing only; no ExifTool reader; no `DiskGone` for a fill; the failure reaches the index through T517's `thumbnail_errors` (`main.rs`, `lib.rs` added). Chain review: each batch's receipt waited for before the next query; `total` from `count_needing_thumbnails`; Update Catalog fills again |
| 2026-12-11 | Open | T517 done |
| 2026-12-11 | Ready for review | Added pausable thumbnail fill in the disk queues, separate progress and a single thumbnail failure notice. Added nine tests. `check.ps1` all OK (4035 passed, 139 ignored). The existing `catalog_search_releases_the_reader_for_starting_a_new_catalog` test failed once and passed on rerun with the same tested state.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7fb48a1052f23ec0a93d871d43deb804900a69cf<br>Tested state: files d58038556e219c865252b9f09d20e9b21205a0f3c1da663217f8a924c5e80b70<br>Tested state at end:<br>Tested state: HEAD 7fb48a1052f23ec0a93d871d43deb804900a69cf<br>Tested state: files d58038556e219c865252b9f09d20e9b21205a0f3c1da663217f8a924c5e80b70<br>Tested state: unchanged during the run |
| 2026-12-11 | Open | Review: sent back for one fix; the rest of the diff matches the task and stays. check.ps1 all OK in the reviewer's run (4035 passed, no clippy warnings). **Left:** `CatalogIndex::start()` calls `stop_fill()` for every root, but `start_catalog_index(Some(added), false)` (`main.rs`, a folder added in Settings ▸ Catalog) starts only the added roots, so the other roots' fills are dropped and not queued again until the next start or Update Catalog. `start()` drops only the fills of the roots it is given (their change checks queue them again); Update Catalog and Read Catalog Again, which give every connected root, still drop them all (point 5). Test to add: with a fill running on one root, `start` with another root leaves the first root's fill running (or queued) and it finishes. Noted, not sent back: a fill ends its root when a whole chunk (`READ_CHUNK`) is stale since the change check (`fill`, "Leave those images for the next check") instead of when the reader returns none (point 2); accepted, to `known-limits.md` at Done. The count in `queue_fills` runs on the UI thread; to `known-limits.md` at Done. `catalog_search_releases_the_reader_for_starting_a_new_catalog` passed in the reviewer's run |
| 2026-12-11 | Ready for review | Scoped fill cancellation to the roots being checked. Adding a root also preserves the pause state of unrelated fills. Added a regression test for two roots on the same disk. `check.ps1` all OK (4036 passed, 139 ignored).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7fb48a1052f23ec0a93d871d43deb804900a69cf<br>Tested state: files 98cd6ea2ad193f16a81094afe020fefce6cd190c31477bd9bdabaf0af22b85cd<br>Tested state at end:<br>Tested state: HEAD 7fb48a1052f23ec0a93d871d43deb804900a69cf<br>Tested state: files 98cd6ea2ad193f16a81094afe020fefce6cd190c31477bd9bdabaf0af22b85cd<br>Tested state: unchanged during the run |
| 2026-12-11 | Done | Review of the fix: `start()` drops only the fills of the roots it is given (`stop_fills_for`), a new change check of a root skips its earlier fill request (`skip_fill`), and `start_catalog_index` uses `resume_indexing()`, so a paused fill stays paused when a root is added or Update Catalog runs (point 4). New test `checking_an_added_root_keeps_another_roots_fill`. check.ps1 all OK in the reviewer's run (4036 passed, no clippy warnings). To `known-limits.md` (For developers, the catalog's thumbnails): a fill ends its root on a wholly stale chunk; the fill's total counted on the UI thread; T517's two notes updated (the fill reports a decoder or encoder that cannot start; the shell's handling of a refused batch still has no shell test). No change log line: the thumbnails are not shown before T519, whose line covers them |
| 2026-12-14 | Done | Found in the hand check of K8a and K8b: `queue_fills` runs `count_needing_thumbnails` on the window thread, 1.3–13.6 s for the query on a copy of a catalog of 258,000 images; T570 moves it |
