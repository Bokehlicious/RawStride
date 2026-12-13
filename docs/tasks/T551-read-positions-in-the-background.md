# T551. Reading many images' positions in the background — Open

- **Why:** ADR 0028 L1-Q5: before Apply to All Marked writes a position, its confirmation says how
  many of the other images already have another position. Those positions are not in memory:
  they are read first, in the background, in batches with progress and Cancel (T552 shows it).
  No request of the metadata worker reports progress or can be cancelled today: each request
  gives one event (`handle`, `run_serial`, `run_pooled`), and the only stops are the worker's
  `stopped` and `interrupt_low_priority`. This task adds both for this read only.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/worker.rs`, `crates/rawstride-metadata/src/test_support.rs`,
  `crates/rawstride-metadata/src/lib.rs`, `crates/rawstride/src/metadata.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker, progress and cancellation, two crates.
- **What:** (find functions by name; line numbers move)
  1. **The request (`worker.rs`).** `MetadataWorker::read_positions(images: Vec<PathBuf>)
     -> Result<(RequestId, PositionsCancel), SubmitError>` queues
     `Request::ReadPositions { id, images, cancel }`, where `PositionsCancel` holds an
     `Arc<AtomicBool>` shared with the request and has `cancel(&self)`. It is queued as
     `read_filter_values` is, so it runs after every earlier write (`run_pooled` waits for them);
     a position just written is read as written.
  2. **The read.** The images are read in chunks of at most 50 by `read_metadata_many` (the
     same read and `metadata_from_objects` as the window's, so T546's order and
     `Metadata::position()` with its source). After each chunk the worker sends
     `Event::PositionsRead { id, results: Vec<(PathBuf, Result<Option<Position>, String>)>,
     done: usize, total: usize }`, where an image's `Ok` value is its `Option<Position>` and
     `Metadata::has_xmp_gps()` (T546), as a pair, so T552 can count unusable `exif:GPS*` that a
     removal takes away (the type in the line above is then
     `Result<(Option<Position>, bool), String>`); after the last, or when the cancel is set (checked before each
     chunk), one `Event::PositionsFinished { id, cancelled: bool }`. No result is sent after a
     cancel. To send several events for one request, the path that runs this request is given
     the event sender (or returns the events in order); the other requests keep their one event.
     `Position` derives `Clone` and `Debug` (T546) for the event.
  3. **The test backend (`test_support.rs`).** `FakeBackend::read_metadata_many` answers an error
     for every image today; give it per-image results with positions (built with T546's
     `Metadata::insert_position`) and an error for a chosen image, and let a write it was given
     change what a later read returns, so the tests below can be written.
  4. **The shell's side (`metadata.rs`).** On `MetadataCache`, beside `request_filter_values`,
     a method that starts the read through the `MetadataSubmit` trait (and its test double
     `FakeSubmit`) and keeps its state: the images asked for, the results so far, done of total,
     finished, and the `PositionsCancel`; one read at a time (a second is refused while one
     runs, as `request_filter_values` refuses one); a method to cancel it, which sets the cancel
     and clears the state at once, so a new read can start; events of a cleared read's id are
     ignored (the worker may still finish its current chunk of up to 50 images); and one to take
     the results when finished. The two events get their arms in the event match. Nothing is
     shown in this task: the new methods, fields and trait method are used only by T552, so they
     get `#[allow(dead_code)] // used by T552`, which T552 removes, or clippy fails.
  5. A long read holds back later writes until it is finished or cancelled; that is acceptable:
     T552 starts no write while it waits. Say so in `read_positions`'s comment.
- **Tests to add:** the worker with the test backend: 120 images give three `PositionsRead`
  events in order (50, 50, 20) and one `PositionsFinished { cancelled: false }`; a cancel after
  the first gives `PositionsFinished { cancelled: true }` and no more results; an error in one
  image does not stop the others; a read queued after a write sees the write. The shell's state:
  progress, finished, cancel, a second read refused. Ignored with ExifTool (as the worker's other
  ExifTool tests): three files, one with `exif:GPS*`, one with only Location Created, one
  without, give the right positions and sources.
- **Not in this task:** the confirmation and its check box (T552).
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T550) |
| 2026-12-13 | Blocked | Cold read: no request has a cancel or progress today, so both are designed here (an `Arc<AtomicBool>` in the request, one event per chunk and a finishing event); `read_metadata_many` read in chunks of 50; `test_support.rs` added (its fake read only fails today); the trait is `MetadataSubmit` with `FakeSubmit`, not `MetadataClient`; a long read holding back writes accepted |
| 2026-12-13 | Open | T550 is done; the cold read and the chain review (T546's log) are done |
