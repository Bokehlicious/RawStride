# T463. Catalog: the index that reads and writes, with pause and stop (ADR 0030 K3d) — Done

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
| 2026-12-06 | Ready for review | Implemented the catalog index engine, the pending-write count and 23 Windows tests. All five checks passed, with 3659 tests passed and 135 ignored. `cargo audit` reported four allowed warnings. The accepted ExifTool overlap after stop or timeout applies. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 3e85af1f766a9dadba3e1d2a838a1ab39b180a1f3136248376bb7a3888a4e310<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 3e85af1f766a9dadba3e1d2a838a1ab39b180a1f3136248376bb7a3888a4e310<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Review return. **K-Q36:** Missing batches are sent before metadata reads and accepted by poll without revalidation. Index old.jpg, delete it while the disk is attached, add new.jpg, block its read, poll the Missing batch, and disconnect the disk. DiskGone then leaves old.jpg marked Missing. Test 12 starts with no planned Missing changes and misses this scenario. Resolve the conflict with point 4.4 and cover pending Missing changes across roots of the same disk. **Volume identity:** a queued item uses the original drive letter and only checks for a directory. If another volume takes that letter with the same folder path, its files can be indexed under the old volume key and old rows marked Missing. Verify the volume identity before using its paths and before accepting queued changes. **ExifTool timeout:** WorkerReads stops waiting, but the worker drop detaches the in-flight request. ExifTool waits on a blocking stdout read and can remain alive indefinitely if it never sends its ready marker. Retries can then create more than one overlapping extra process. The accepted one-chunk overlap does not cover this. Enforcing the bound may require a metadata-crate change, which needs a scope decision. **Progress:** forgetting a root or clearing a failed disk queue leaves discarded files in total. For example, queue an import on a paused disk, forget its root, and resume while another disk is still reading. Its total includes the discarded import. Cover both cancellation and failure while another disk is active. |
| 2026-12-06 | Open | Reviewer verification: the ordinary check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C and PW_TESTDATA set. The tested state matched the Ready for review row and stayed unchanged. 3,659 passed including all 23 index tests, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | Review fixes defer Missing and Found changes until the disk queue completes successfully, superseding the order in point 4.4. Volume identity is checked before reads and writes. Discarded work is removed from progress. The owner approved the metadata-crate scope extension to terminate a timed-out or stopped catalog ExifTool process before retrying or freeing the disk slot. Five regression tests were added and the disk-loss test now covers pending changes across roots. The installed ExifTool also exited and closed stdout in a direct termination check. All five verification checks passed with 3664 passed, 135 ignored, 0 failed and four allowed cargo audit warnings.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files dab4c6f93545640697c3b77b04d5fa61c2c2aaaa0930e7f01dbaf96754927f30<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files dab4c6f93545640697c3b77b04d5fa61c2c2aaaa0930e7f01dbaf96754927f30<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Re-review return: the deferred Missing and Found observations can become stale. For Missing, delete a previously indexed file, let the disk thread send the prepared batch without polling, restore the file on the same connected volume, then poll. The batch still marks the present image Missing. For Found, restore a Missing image with its original stamp, block a second read on the disk, and change the restored image or its sidecar before releasing the read. The worker tests only that the image is still a file and clears Missing while the old metadata remains in the catalog. Keep sufficient evidence for both changes and revalidate it at the write handoff, as for Upsert. Add regression tests for both cases. This multi-crate change also needs an independent review before final approval. |
| 2026-12-06 | Open | Related disk-loss finding: when a prepared batch reaches poll after its root directory was renamed, poll treats the missing directory as loss of the volume even if the volume check succeeds. The shared disk flag then also drops healthy roots on the same volume. The deferred-mark path has the same conflation. Protect the affected root without discarding other roots when the original volume is still connected, and cover a renamed root and a healthy sibling. |
| 2026-12-06 | Open | Re-review verification: ordinary check outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C and PW_TESTDATA set. All five steps passed against the unchanged Ready for review tested state. 3,664 passed, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | Revalidated deferred Missing and Found observations at the catalog write handoff. Found uses the original image and sidecar stamps. A renamed or absent root on a connected volume gives RootNotFound and leaves sibling roots running. Five regression tests passed, including prepared records and deferred marks for siblings. Ordinary Windows check outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C: all five steps passed, 3669 passed, 135 ignored, 0 failed, four allowed cargo audit warnings and no clippy code warnings. Independent review remains before final approval.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files eb2e00305954934ba5d87230ac3b47f525f548497f95edf67f7d28f2dd3bd796<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files eb2e00305954934ba5d87230ac3b47f525f548497f95edf67f7d28f2dd3bd796<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Re-review with one independent reviewer. The fixes for deferred marks and renamed-root isolation passed. Independent example: “Rename an already registered root X:\Photos to X:\Old, then make X:\Photos a junction to a folder on volume Y. The X volume check still passes, list_root follows the junction because it skips only directory entries inside the root, and the next scan can upsert Y images under X's volume key while marking original X images Missing.” A junction in an ancestor or one added to a listed subfolder before a read or write can redirect the same path operations. Cover listing, import reads, and the write handoff, including Missing and Found, with regressions for redirected paths. The ordinary reviewer check passed outside the sandbox with the process locale set to C and PW_TESTDATA set. The tested state matched the Ready for review row and stayed unchanged. 3,669 passed, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | The index checks the directory chain for junctions before listing, reading metadata and handing writes to the catalog. Prepared Upserts and Missing and Found marks are dropped when a subfolder has been redirected. Five Windows regression tests use directory junctions. The ordinary check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C. All five steps passed, 3674 tests passed including all 37 index tests, 135 ignored, 0 failed, four allowed cargo audit warnings and no clippy code warnings.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 8ac4eee9ba01a12d084a94d57821408452f6545cb387d2d9175a79a409b1ee3a<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 8ac4eee9ba01a12d084a94d57821408452f6545cb387d2d9175a79a409b1ee3a<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | The same independent reviewer verified the junction protections and found an import regression. Independent example: “Thus C:\photos\image.jpg is silently dropped against reconstructed C:\Photos even on the same case-insensitive directory.” The lexical parent equality rejects the path T465 supplies with the original import spelling while its stored folder uses disk spelling. Preserve the verified folder identity and junction checks while accepting this handoff. Add a Windows regression through add_files for the case in T465 test 2. The exact parent comparison occurs in the Files branch; Root work builds its paths from stored spellings. |
| 2026-12-06 | Open | Reviewer verification on the unchanged Ready for review tested state. The ordinary Windows check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C and PW_TESTDATA set. 3,674 passed including all 37 index tests, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | The import handoff accepts different directory case when the local paths identify the same directory. Reads and writes then use the stored folder spelling. A Windows add_files regression covers alternate case, a junction alias, and a different directory. The ordinary check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C. All five steps passed, 3675 tests passed including all 38 index tests, 135 ignored, 0 failed, four allowed cargo audit warnings and no clippy code warnings.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 330ae325bea2dd3cc7a63e821fdc42f8d004e4635929f79603e73f2763f08ba3<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 330ae325bea2dd3cc7a63e821fdc42f8d004e4635929f79603e73f2763f08ba3<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Consolidated review with the same independent reviewer across T463 and the T464/T465 handoffs. The mixed-case import regression passed, including rejection of a junction alias and a separate directory. **Deduplication:** “While paused, enqueue the same real image once as C:\Photos\import.jpg and once as C:\photos\import.jpg, each with the same stored folder. Both queue and are read; with two spellings in one item they both normalize to the same path and are sent in the same chunk.” The same raw-versus-stored spelling mismatch affects separate queued Files items, active Files bookkeeping, and an import overlapping a Root chunk. Reconcile the identities without allowing a rejected alias to suppress a valid candidate and without moving filesystem work onto the UI thread. **Unreadable notice:** “Repro: add fresh new.jpg; fake CatalogReads touches it (changes stamp) and returns Ok([(new.jpg, Err(...))]).” The stamp check drops the Upsert but T464 says the image is in the catalog by filename. The claim is also unsupported when a prepared record is dropped after disk or root loss, or a queued write fails. Align the notice with persisted records or make the T464 text report the read failure without making a storage claim. Cover both findings with regression tests. No additional blocking junction or subprocess issue was found. The ordinary reviewer check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C and PW_TESTDATA set. The tested state matched the Ready for review row and stayed unchanged. 3,675 passed, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | Mixed-case import paths are deduplicated within and across items and against verified active Files and Root work. The worker validates alternate paths before they can suppress other candidates. Unreadable notices use committed Upserts acknowledged by CatalogShell, excluding stale records, records discarded after root or disk loss, and failed batches. Five Windows regressions passed. The ordinary check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C. All five steps passed, 3680 tests passed including all 43 index tests, 135 ignored, 0 failed, four allowed cargo audit warnings and no clippy code warnings.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 3d2df8d894903c3dc7058947fa3807fe00e68cb1a7910a404de19dc783c5c42a<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 3d2df8d894903c3dc7058947fa3807fe00e68cb1a7910a404de19dc783c5c42a<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Consolidated re-review with the same independent reviewer. Alternate parent spelling deduplicates and Unreadable waits for committed Upserts. One filename identity finding remains. Independent example: “A realistic single-input variant is pausing the import index, renaming import.jpg to IMPORT.JPG on disk, then resuming: stale lowercase spelling can be upserted; a later root scan can add the uppercase row alongside it.” Two supplied basename spellings can also evade the within-item, queued, and active import and Root comparisons. Sibling write paths share the issue. A root scan after a case-only rename lists the new spelling and plans Missing for the old spelling, but Missing revalidation resolves the old path to the renamed file and drops the mark. Both rows can then remain active. Prepared Found and Upsert stamps also accept the old spelling if the renamed file keeps its size and timestamp. Use actual disk spelling for queued identity and storage, and verify exact spelling at the write handoff. Preserve distinct names where Windows permits case-sensitive directories. Cover the paused import and root refresh, including queued marks and records. Ordinary reviewer check outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C and PW_TESTDATA set matched the Ready for review state and stayed unchanged. All five steps passed, 3,680 passed including all 43 index tests, 135 ignored, 0 failed, no clippy code warnings, and four allowed cargo audit warnings. |
| 2026-12-06 | Ready for review | The index resolves import basenames to their disk spelling before deduplication and storage. The write handoff checks filename spelling for Upsert, Found and Missing. Four new Windows regressions cover a paused import, overlapping reads, a root refresh and queued writes after a case-only rename. The ordinary check passed outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C. All five steps passed, 3684 tests passed including all 47 index tests, 135 ignored, 0 failed, four allowed cargo audit warnings and no clippy code warnings. A direct check with two distinct names in a case-sensitive directory was unavailable because Windows denied setting the flag on the disposable test directory.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 0401368ec69ac492aef25c2e2a9d31e9fa95cb5367882fb948a70246f64a0629<br>Tested state at end:<br>Tested state: HEAD d6997b49dec7a98a7b52a3e39f966dc3fc31158e<br>Tested state: files 0401368ec69ac492aef25c2e2a9d31e9fa95cb5367882fb948a70246f64a0629<br>Tested state: unchanged during the run |
| 2026-12-06 | Done | Final review of the case-only rename fix: the disk's own spelling (`canonicalize`) is used for an import's name before it is queued or compared, `exact_local_file` filters a chunk before its read and checks Upserts and Found marks at the write, and a Missing mark is kept when the old spelling now opens a file of another spelling; the four regressions cover the paused import, overlapping reads, the root refresh and queued writes. No new finding. Reviewer's `.\tools\check.ps1`: all five steps OK, 3684 passed (all 47 index tests), 135 ignored, 0 failed, no clippy code warnings; Mode ordinary, PW_TESTDATA set, the same tested state as the row above (HEAD d6997b4, files 0401368e…), unchanged during the run. The task needed four files outside its list (`rawstride-metadata`'s `backend.rs`, `exiftool.rs`, `test_support.rs`, `worker.rs`, approved by the owner) and many review rounds; a later task of this size is split. Leftovers: point 6's third ExifTool is overtaken by the ending of the process at stop and timeout, recorded in ADR 0030 §5.3 (owner, 2026-12-06), so it is not in `known-limits.md`; case-sensitive folders untested and the UI thread's checks before each write in `known-limits.md`, "The catalog's index (ADR 0030 K3)". `docs/test-inventory.md` updated by the agent and checked against the run. No change log line: nothing a user sees until T464. T464 Open. |
