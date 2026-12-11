# T517. A catalog thumbnail made when an image is indexed — Done

- **Why:** ADR 0030 K-Q87, K-Q98, K-Q99, K-Q101 and K-Q104 (2) and (4) (owner, 2026-12-09 and
  2026-12-11). An image gets its catalog thumbnail when it is indexed: the first index, an import,
  a file read again because it changed, and a write of RawStride's own that changes the picture
  (a rotation). T515 makes the JPEG, T516 stores it.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/catalog_shell.rs` (`PendingWrite::finish`, `CatalogWritePoll`),
  `crates/rawstride/src/main.rs` (`poll_catalog_after_writes` only), `docs/test-inventory.md`.
- **Model:** Opus — the index's disk threads and its write batches.
- **What:**
  1. **Which images get one (`catalog_index.rs`).** In `DiskThread::process`, where a record and
     its path are both at hand (`image_record(item, path, stamp, …)`, near 1817, after
     `read_chunk` and the `rawstride_raw::inspect` calls), a thumbnail is made for each record
     that will be written and whose current stored thumbnail stamp (T516's
     `Reader::thumbnail_stamps(volume_key, root)`, read once per item with a `Reader` opened as
     `plan()` opens one) is missing or differs from the record's `size`, `mtime` and
     `orientation`. The record's `orientation` is `values.orientation`, the XMP orientation the
     catalog already stores and a catalog tab passes as the thumbnail's turn (`Hit::orientation`):
     so a rotation of a RAW, written to its sidecar, changes it and gives a new thumbnail (K-Q98),
     and a JPEG rotated in its Exif gets one through its changed mtime. When
     `thumbnail_stamps` answers an error (no thumbnails file), no thumbnails are made for that
     item.
  2. **Every path that indexes.** The first index and the change check (`Work::Root`), a folder
     check (`Work::Folder`), an import (`FileInputs::Imported`) and a write of RawStride's own
     (`FileInputs::Written`, which reads every file again without a stamp plan, so point 1's
     check alone decides) all go through point 1. An image the read reports as unreadable
     (K-Q73, `IndexNotice::Unreadable`) gets none.
  3. **Made, with pause and give way.** Each thumbnail is made with T515's
     `catalog_thumbnail(path, orientation, …)`. The `Decoder`, `Encoder` and `TransformCache`
     are kept by the disk thread for its whole run, not made per image. Before each thumbnail
     the thread checks `ready()` and `cancelled()`, as the read does per chunk, so a pause, a
     `give_way` or a stop waits at most one thumbnail. (`thumbnail` inspects the file again and
     reads its preview: a changed file is read about twice; that is accepted.)
  4. **What is stored (K-Q101).** After each thumbnail, the file's stamp is checked again with
     `local_stamp`, as the record batches are. When the file is gone, cannot be stat'ed (a disk
     removed) or its stamp changed, nothing is stored: it is tried again later. Otherwise `Ok(jpeg)`
     is stored, and `ThumbError::NoPreview` and `ThumbError::Unreadable` are stored as "none
     possible" (`jpeg: None`), tried again when the file changes. (A file locked by another
     program while it is still there is therefore "none possible" until it changes; accepted.)
     A small function `stored_thumbnail(result, stamp_unchanged: bool) ->
     Option<Option<Vec<u8>>>` makes this choice, so it can be tested without a camera file.
  5. **Written in batches of their own.** A new `Batch::Thumbnails(Vec<Change>)` carries
     `Change::SetThumbnail` (T516) for records already sent in a `Batch::Records`; it is sent
     right after the records batch it belongs to, and a thumbnail whose record is dropped (by
     `can_write` or the stamp re-check in `poll`, near 1151) is dropped with it. `poll` writes it
     with `write_with_receipt` as a batch of its own; it does not set `upsert_batches`, does not
     count as images in `IndexWrite` or in the progress, and its failure does not mark the item
     failed.
  6. **A failed thumbnails batch stops nothing (`catalog_shell.rs`, `main.rs`).** Today every
     failed batch lands in `CatalogWritePoll::errors`, and `poll_catalog_after_writes` shows the
     catalog's write error and stops the index. `PendingWrite::finish` puts a
     `CatalogError::Thumbnails` into a new `CatalogWritePoll::thumbnail_errors` instead, and
     `poll_catalog_after_writes` passes those over in this task: no `stop()`, no write-error
     text (T518 reports them). The image rows are already written in their own batch (K-Q102).
- **Tests to add** (`catalog_index.rs`, with the tests' existing fake reads and a catalog in a
  temporary folder; the fixtures' files are written as real JPEGs made with T515's `Encoder`
  where a test needs a thumbnail, since `Fixture::put` writes text bytes today):
  - the first index of a folder stores a current thumbnail for each readable image, and none for
    an unreadable one;
  - an imported file gets a thumbnail;
  - a change check that finds nothing changed makes no new thumbnail (the stored row is the same);
  - a file whose size or mtime changed gets a new thumbnail;
  - a written file (`add_written`) whose read orientation changed (the fake's values set to
    another orientation with `Fake::set`) gets a new thumbnail, with the new orientation stored;
  - a fixture file of text bytes is stored as "none possible"; `stored_thumbnail` maps `Ok`,
    `NoPreview` and `Unreadable`, each with the stamp unchanged and changed, as point 4 says;
  - a file deleted between its read and its thumbnail stores nothing;
  - a thumbnails batch the writer refuses (the thumbnails file replaced by a directory) leaves the
    image rows written, does not stop the index and shows no catalog write error;
  - a pause while thumbnails are being made stops before the next one.
- **Not in this task:** the background fill of images already in the catalog, its progress and
  its failure notice (T518); showing the thumbnails (T519).
- **Rules:** `AGENTS.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (ADR 0030 K6b, chain T515 → T516 → T517 → T518 → T519) |
| 2026-12-11 | Blocked | Cold read: the record and path found in `process`; stamps read once per item through a `Reader`; writes go through `poll`, so a `Batch::Thumbnails` after the records batch; written files have no stamp plan; how a rotation changes the orientation; `ready()` before each thumbnail; test JPEGs made with the encoder. Chain review: a failed thumbnails batch no longer stops the index (`catalog_shell.rs`, `main.rs` added); a file gone or changed after its thumbnail stores nothing (a removed disk is not "none possible" for good) |
| 2026-12-11 | Open | T516 done |
| 2026-12-11 | Done | Review: the run stopped without a log row; `check.ps1` failed on one existing test, `a_paused_catalog_index_only_needs_polling_for_pending_writes` (`main.rs`), which paused the index during a read and waited for it to finish without resuming. Point 3's `ready()` before each thumbnail now holds a paused index there, as asked. The owner approved (2026-12-11) one line in that test resuming the index before its `finish()`; its assertions are unchanged. Otherwise the diff matches the task, the ten tests are there. check.ps1 all OK (4026 passed, no clippy warnings); the reviewer updated `docs/test-inventory.md`'s heading line. Two notes to `known-limits.md` (For developers, the catalog's thumbnails): no word when the decoder or encoder cannot start; the shell's leaving out of a thumbnails error is untested (T518). No change log line: nothing is shown before T519 |
