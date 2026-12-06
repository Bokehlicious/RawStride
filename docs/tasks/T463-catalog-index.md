# T463. Catalog: the index that reads and writes, with pause and stop (ADR 0030 K3d) — Open

- **Why:** ADR 0030 §3.4 and §5.3: the first index and the change check read every new or changed
  image of the catalog folders and write it to the catalog (K-Q29, K-Q32), at low priority with
  one ExifTool process per disk and at most two at once (K-Q33), pausable, quick to stop
  (K-Q34), in bounded batches with read errors kept apart (K-Q35), without marking anything
  Missing for a disk that went away (K-Q36), and never writing values older than the file
  (K-Q37); an import's files are handed to it (K-Q38). This task is that engine as plain Rust in
  the program's library, with no egui: T464 puts it in the window, T465 gives it an import's
  files. Fourth of six tasks: T460 → T461 → T462 → T463 → T464 → T465.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_index.rs` (new);
  - `crates/rawstride/src/catalog_shell.rs` (point 7 only);
  - `crates/rawstride/src/filter_values.rs` (`exif_values_with_capture` made `pub(crate)`, nothing
    else);
  - `crates/rawstride/src/lib.rs` (the module and its `pub use`);
  - `docs/test-inventory.md`.
- **Model:** Opus — threads, a work queue, cancellation and a pause (a state machine), and a
  Windows call (FFI).
- **What:**
  1. **The types** (`catalog_index.rs`):
     - `pub struct IndexRoot { pub volume_key: String, pub label: Option<String>, pub letter: char,
       pub path: String }` (`Debug, Clone, PartialEq, Eq`): a catalog folder on a connected disk
       (`RootState::Connected`).
     - `pub trait CatalogReads: Send { fn read(&mut self, images: &[PathBuf], stop: &AtomicBool)
       -> Result<Vec<(PathBuf, Result<CatalogValues, String>)>, String>; }`
       (`rawstride_metadata::CatalogValues`, T461), so tests give a fake. **`Err` is a failure of
       the whole call** (ExifTool cannot be started or crashed, the worker stopped or did not
       answer, or `stop` was set while waiting); an inner `Err` is one image's own failure.
     - `pub struct WorkerReads` with `pub fn start() -> Result<Self, String>` (over
       `MetadataWorker::start_low_priority()`, T461, with the timeout below) and `pub fn
       new(worker: MetadataWorker, timeout: Duration) -> Self` (for tests) implements it:
       `read` sends `read_catalog_values` and waits for the `Event::CatalogValuesRead` with its id
       with `try_recv` and short sleeps, checking `stop` between them; other events are ignored.
       It returns the outer `Err` when the request cannot be sent (`SubmitError`), the event
       channel disconnects, the event's own outer result is an error (T461 point 3), `stop` is set,
       or no answer has come after **120 s** (a chunk of 20 images takes a few seconds; a hung
       ExifTool must not hold the disk forever).
     - `pub enum IndexNotice` for T464's texts: `RootNotFound { root: IndexRoot }`,
       `UnreadableFolders { root: IndexRoot, folders: Vec<String> }`, `DiskGone { root:
       IndexRoot }`, `ListingFailed { root: IndexRoot, error: String }`, `ReadsFailed { root:
       IndexRoot, error: String }` (the outer `Err` of `CatalogReads::read`, or `reads()` failing),
       `Unreadable { paths: Vec<PathBuf> }` (sent once when the run ends: the images whose own
       read failed in it), `WriteFailed(CatalogError)` (a `write` refused at once), `Finished`
       (`Debug, Clone, PartialEq`).
     - `pub struct IndexProgress { pub done: u64, pub total: u64, pub disks: Vec<String>, pub
       paused: bool }`: `done` the images read in this run, `total` those to be read so far (it
       grows as catalog folders are listed and files are added), `disks` the label (else the
       letter, as `E:`) of each disk being read now, at most two, in the order they started.
  2. **`pub struct CatalogIndex`**, owned by the shell beside `CatalogShell`:
     - `pub fn new(catalog_path: Option<PathBuf>, reads: Arc<dyn Fn() -> Result<Box<dyn
       CatalogReads>, String> + Send + Sync>) -> Self`: makes nothing. With `None` (no data
       folder), `start` and `add_files` do nothing. T464 passes `CatalogShell::path()`.
     - **The work queue:** per disk (`volume_key`) a queue of work items, `Root { root, full }`
       (list, plan, mark, read) and `Files { root, files: Vec<(String, PathBuf)> }` (stored folder
       and path; read only, no listing, no Missing marks), shared with that disk's thread
       (`Arc<Mutex<…>>`, the lock held only to take or add an item). A disk's thread takes items
       until its queue is empty, then ends.
     - `pub fn start(&mut self, roots: Vec<IndexRoot>, full: bool)`: adds a `Root` item for each
       root that is not already waiting or being worked on for its disk, in the order given (T464
       gives path order). A disk without a thread gets one when a slot is free (point 3).
     - Every work item gets its own id. `start` and `add_files` take a root out of the forgotten
       set (point `forget_root` below), so a folder removed and added again in one run is read;
       records and items of the old, forgotten item stay dropped by its id.
     - `pub fn add_files(&mut self, root: IndexRoot, files: Vec<(String, PathBuf)>)`: adds a
       `Files` item, leaving out a path already waiting in that disk's queue (as a `Files` entry) or
       in the chunk being read; T465 calls it. A file that a `Root` item of the same disk also
       reads later is read twice; harmless, as the second read writes the same values.
     - `pub fn running(&self) -> bool`, `pub fn progress(&self) -> Option<IndexProgress>`
       (`None` when not running).
     - `pub fn pause(&mut self)`, `pub fn resume(&mut self)`, `pub fn paused(&self) -> bool`: one
       flag owned by the `CatalogIndex` for its whole life (not reset by `start`, so a pause made
       before `start` holds). A thread waits while paused before its next folder and before its
       next chunk, checking the stop flag while it waits (a paused thread that is stopped ends at
       once and frees its slot); it does not stop mid-read (K-Q34). Files an import adds while
       paused wait for Resume.
     - `pub fn stop(&mut self)`: sets the run's stop flag, empties the queues, drops its channels
       and forgets the run; it **never waits** for a thread (K-Q34: RawStride closes quickly). A
       stopped thread ends at its next check; what it still sends goes nowhere. `Drop` calls
       `stop`. A new run after `stop` uses a new stop flag and channels.
     - `pub fn forget_root(&mut self, volume_key: &str, path: &str)`: removes the root's waiting
       items; a thread working on it stops that item before its next chunk (a forgotten set the
       thread checks), and `poll` drops any record of it not yet written (K-Q34: a catalog folder
       removed in Settings).
     - `pub fn stop_if_catalog_failed(&mut self, catalog: &CatalogShell)`: stops the run when the
       catalog's state is not `Open` (T464 calls it each frame after `catalog.poll()`, which may
       have moved the catalog to `Failed`), so no batch is offered to a closed writer.
     - `pub fn poll(&mut self, catalog: &mut CatalogShell) -> Vec<IndexNotice>`: never waits for a
       thread. It takes the threads' notices, starts waiting disks while slots are free, and
       writes batches (point 5). When no thread is alive and no queue holds work: `Unreadable` (if
       any) and `Finished`, and `running` is false. **The caller runs `catalog.poll()` before it**
       each frame (T464), so answered batches leave `pending_writes`.
  3. **At most two disks at once (K-Q33):** a shared count of live disk threads, lowered by a
     guard in each thread when it really ends (also after `stop`), so a stopped thread still
     holding ExifTool counts until it ends; `poll` starts a waiting disk only while the count is
     below 2.
  4. **One disk's thread:** first `SetThreadPriority(GetCurrentThread(),
     THREAD_MODE_BACKGROUND_BEGIN)` (`0x0001_0000`) on Windows through a small `unsafe extern
     "system"` block for `kernel32` (low processor and disk priority for the listing and the fast
     read, K-Q33; a failure is ignored); elsewhere nothing. `windows-sys` is not used for it (its
     threading feature is not enabled; no `Cargo.toml` change). Then `reads()` (an error:
     `ReadsFailed` for the disk's first item and the thread ends, dropping the disk's queue).
     For a `Root { root, full }`:
     1. `root_dir = folder_on_letter(letter, path)`; not a directory: `RootNotFound`, and nothing
        of the root is marked (K-Q36; Locate Folder is K6's).
     2. `catalog_scan::list_root` (T462); an error other than `Interrupted`: `ListingFailed`;
        combine `unreadable_folders` and `invalid_name_folders` for the `UnreadableFolders`
        notice when either is nonempty. Only `unreadable_folders` contains stored paths used
        by the plan to protect catalog entries from being marked Missing.
     3. A `Reader::open(catalog_path)` (readers need no lock, T455) and `stamps(volume_key, path)`
        (T460); `catalog_scan::plan(…, is_fat(volume_key), full)`; the reader is dropped. (A batch
        still in the writer's queue is not seen; its images may be read again. Harmless.)
     4. `missing` and `found` become `Change::SetMissing` batches of at most 200 changes, sent
        before any read of the root.
     5. `read` as below.
     For a `Files { root, files }`: each file is stamped with `catalog_scan::stamp_file` (an
     error: the file is skipped), then read as below.
     **Reading,** in chunks of at most **20** images of **one folder** (T461's read requires one
     folder per call; a folder's last chunk may be smaller), so a pause or stop takes effect
     within seconds:
     before each chunk, wait while paused; end if stopped; end the item if its root was
     forgotten. For each image, `rawstride_raw::inspect` and `filter_values::exif_summary` (an
     error: no Exif values, not unreadable); then `CatalogReads::read(chunk, stop)`:
     - outer `Err` and `root_dir` no longer a directory: the chunk is dropped, `DiskGone`, and
       the thread ends and drops its disk's queue (nothing is marked unreadable or Missing;
       K-Q36);
     - outer `Err` with the disk present (stop not set): the chunk is **read again one image at a
       time**, so one file that crashes or hangs ExifTool cannot stop the disk for good. An image
       whose own read gives an outer `Err` is marked unreadable as below (K-Q35); the others are
       stored. If **two images in a row** give an outer `Err`, the tool itself is taken to have
       failed: nothing more of the chunk is stored, `ReadsFailed`, and the thread ends and drops
       its disk's queue (the images are read at the next check). A new `CatalogReads` is made
       with `reads()` after each outer `Err` (the old worker may hold a crashed process);
     - inner errors with `root_dir` no longer a directory: as `DiskGone` above;
     - otherwise a record per image (`ImageRecord`, T460): the volume key, the stored folder,
       name, size, mtime and sidecar; the Exif fields, file type and capture time as
       `filter_values::exif_values_with_capture(path, summary, xmp)` gives a folder tab, with `xmp`
       the `CatalogValues::xmp_capture_time` parsed by `CaptureTime::parse` (`sort.rs`): `camera`
       the Camera value as the folder tab's filter has it (with the serial number, so K5's filter
       compares the same text; K-Q29), `lens` and `file_type` the text values; `focal_length`,
       `aperture`, `exposure_time`, `iso` the numbers; `capture_time` the `Value::Date` seconds;
       the rating's stars and label; `title`, `description` and `copyright_notice` from `shown`,
       their `others` as `other_languages` in `LanguageField`'s order (Title, Description,
       CopyrightNotice); `headline`, `city`, `country`, `location`; `keywords`, `person_shown`,
       `creators`; the position. An image whose inner result is an error is kept with name,
       size, mtime and sidecar only and `unreadable = true` (K-Q35), and its path is kept for
       `Unreadable`. Then `clear_invalid()` (T460).
     Records are collected into batches of **200** (an item's last batch may be smaller) and sent
     to `poll` with each image's path, through a channel of capacity **1**; the thread tries
     again with short sleeps while it is full, ending if stopped. Notices and "thread ended" go
     through a separate unbounded channel, so a held-back batch never holds a notice back. `done`
     and `total` are shared counters.
  5. **Writing in `poll`** (K-Q35, K-Q37): a batch is taken only while `catalog.pending_writes()`
     (point 7) is below **2** (every batch counts, the Settings page's too), so at most two
     batches wait in the writer's queue and the threads are held back by the full channel. Before
     a batch is written, each record is stamped again with `catalog_scan::stamp_file`: when the
     file's size or mtime, or the sidecar's presence, size or mtime, differs from the record's, or
     the stamp fails, the record is dropped (it is read at the next check; a file RawStride has
     written since is one of these). This runs on the UI thread on purpose: a write of RawStride's
     own (K4) is answered on the UI thread too, so a record checked here can never be written
     after an update K4 queues later. The files were read seconds before, so their metadata is
     in the system's cache. A record of a forgotten root is dropped too. The rest go to
     `catalog.write` as `Change::Upsert`s in one batch. The `SetMissing` batches are written as
     they come, under the same bound. A `write` refused (`Closed`: the catalog was turned off or
     failed) gives one `WriteFailed` and stops the run (`stop`). The shell's own `poll` still
     reports a failed batch's error (T457).
  6. **Not touched:** the window's metadata worker, the folder tabs and their reads.
     **Known and accepted:** a `MetadataWorker` that is dropped does not wait for its thread, so
     after a `stop` or a timeout an old ExifTool process may finish its current request while a
     new disk starts; "at most two" holds for the disk threads, and a third process lives at most
     for one chunk's read. The reviewer notes it in `known-limits.md` at Done.
  7. **`catalog_shell.rs`:** `pub fn pending_writes(&self) -> usize`, the batches queued and not
     yet answered (the receivers it keeps).
- **Tests to add** (in `catalog_index.rs`'s test module, `#[cfg(windows)]` since a catalog folder
  needs a drive letter: the temporary folder's letter and its path from the volume's root, as
  `catalog_volumes::relative_path` gives it, with a made-up volume key; a real catalog through
  `CatalogShell`; a fake `CatalogReads` that returns set values, counts calls and concurrent
  calls, can block on a flag and can fail the whole call or one image; each loop runs
  `catalog.poll()` then `index.poll()` with short sleeps, bounded, failing the test if it does not
  end; under `#[cfg(test)]` the index keeps the sizes of the `Upsert` batches it wrote):
  1. A root of three images (one RAW stand-in with a sidecar) and a subfolder with one: after
     the run, `Reader::image` gives each with the fake's values, the listing's stamps, and the
     Exif values that `exif_values_with_capture` gives for the same file; `Finished`; the fake was
     called twice, each call with the images of one folder.
  2. Run again unchanged: the fake is not called. Change one file's mtime: only it is read.
  3. A file deleted: it is Missing after the run; put back unchanged: no longer Missing, and not
     read.
  4. The fake fails one image: it is stored `unreadable`, `Unreadable` names it, the next run
     does not read it, and a change of its mtime reads it again.
  5. The fake fails every call: `ReadsFailed`, no image of the chunk stored, none marked
     unreadable; a later run reads them. The fake fails the whole call only when one given file
     is among the images: after the one-by-one read, that file is stored `unreadable`, the others
     with their values, and the disk's next root is read too.
  6. A value out of range from the fake (latitude 95): the image is stored without a position.
  7. 450 images: `Upsert` batches of 200, 200 and 50; `pending_writes` never above 2 after any
     `poll`.
  8. A record whose file's mtime is changed after its read (a fake that changes it) is not
     stored; the next run reads it.
  9. `pause` before `start`: no read over several polls, `progress` says paused; after `resume`
     the run ends.
  10. `stop` while the fake blocks: `stop` returns at once; after release, nothing of the run is
      written; a `start` right after does not run a third disk while the stopped thread lives.
  11. `forget_root` while its reads are blocked: none of its images is written. Then `start`
      with the same root again: it is read and stored.
  11a. `stop` while paused: the thread ends without `resume` (a new run gets its slot).
  11b. `WorkerReads::new` over a `MetadataWorker::start_with_backend` with a fake backend of the
      test's own (implementing `read_catalog_values`): its values pass through; a backend that
      blocks gives the outer `Err` after a short test timeout, and at once when `stop` is set.
  12. The root folder removed while the fake blocks, then the fake fails: `DiskGone`, nothing
      stored, nothing marked Missing.
  13. A root whose folder does not exist: `RootNotFound`, its stored images not marked Missing.
  14. Three disks (three made-up volume keys, roots in three folders): at most two concurrent
      calls of the fake, and all three finish.
  15. `full`: every image is read again although unchanged.
  16. `start` with a second root of the same disk while the first is being read: both are
      stored in one run, and a root given twice is read once.
  17. `add_files` with two files, no run going: both stored, no other image of the folder read,
      nothing marked Missing; the same path added twice before its read is read once; added
      while a `Root` item of the same disk is blocked: stored after it.
  18. The catalog turned off (`turn_off`) during a run, with the test's loop not calling
      `stop_if_catalog_failed`: the next batch's `write` is refused, one `WriteFailed`, and the
      run stops. With `stop_if_catalog_failed` called: the run stops without `WriteFailed`.
- **Not in this task:** when a run starts, the menu, the Tasks row, the status line and every
  text (T464); finding an import's catalog folder (T465); RawStride's own writes (K4).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests;
  the `unsafe` block has a `// SAFETY:` comment, as `rawstride-catalog`'s `file_id`. No new
  dependency and no `Cargo.toml` change. `docs/tasks/README.md` rules 1–13. A test that seems
  wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read (with T465's): rewritten. A failure of the whole read (ExifTool, the worker, a 120 s timeout, stop) is told from one image's and marks nothing unreadable; a work queue per disk takes catalog folders and, for T465, an import's files (`add_files`, moved here from T465); a live-thread count keeps two disks after a `stop`; the pause flag lives as long as the index; notices on their own channel; `disks` a list; `headline`, `city`, `country`, `location` and the order of other languages mapped; the camera stored as the folder tab's filter value, with the serial number; the stat check uses T462's `stamp_file` and stays on the UI thread (why said); the caller polls the catalog first; a refused write stops the run; tests Windows-only with a drive letter, batch sizes kept under `cfg(test)`, tests 5, 16, 17, 18 added |
| 2026-12-06 | Blocked | Chain review: after an outer read error with the disk present the chunk is read one image at a time, so one bad file is marked unreadable instead of stopping the disk at every run (two outer errors in a row: the tool failed); a root forgotten and started again is read (item ids); the pause wait checks the stop flag; an import's files wait for Resume; `WorkerReads::start` and `new` named and tested (11b); a third ExifTool for at most one chunk after a stop accepted, for `known-limits.md` at Done; test 18 made exact |
| 2026-12-06 | Open | T462 is Done. The folder notice takes both the unreadable folder paths and the display names of folders with invalid UTF-8. |
