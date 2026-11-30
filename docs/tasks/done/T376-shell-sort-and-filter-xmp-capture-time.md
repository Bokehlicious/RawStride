# T376. ADR 0020 C2b: the sort and the filter take the XMP capture time — Done

- **Why:** ADR 0020 §2.6, C-Q8 and C2-Q1, C2-Q6 (answered by the owner, ADR 0020 §3.2). The sort
  by capture time and the filter's Capture Date (ADR 0022) use the XMP `exif:DateTimeOriginal`
  before the embedded one, and wait for the folder read that brings it, as the sort by rating
  does. Second task of the chain T375 → T376 → T377: T375 delivers the XMP times in
  `WorkerEvent::RatingsRead`'s `capture_times` (the Exif form `YYYY:MM:DD hh:mm:ss`, keyed by the
  absolute image path, only the images that have a readable one); T377 shows it in Info through the
  accessor this task adds.
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-loupe/src/metadata.rs`: `MetadataCache` keys its images by absolute path
    (`absolute_files` in `begin`, about line 515). `begin` (about line 515) marks each file
    `Loading` (it `supports_rating`) or `Unsupported`, and sends one `read_ratings` for the
    supported ones (or keeps them in `pending_read` when the queue is full, or `fail_read`s).
    `apply` (about line 1570) handles `WorkerEvent::RatingsRead` in two arms: the folder read
    (`load_request`) and an `add_files` read (`added_reads`), each with its `paths` still
    `Loading`, calling `ratings.read`, `orientations.read` and `mark_ready`; failures go through
    `fail_read` (about line 860, the whole folder read; it calls `fail_loading`) and `fail_added`
    (about line 627). `prune` (about line 722) drops what is kept for images no longer open.
    `take_orientation_changes` (about line 747) is the pattern for handing changes to `main.rs`.
  - `crates/pw-loupe/src/sort.rs`: `CaptureTimes` (about line 73) keeps one
    `HashMap<PathBuf, Option<CaptureTime>>` of the embedded reads, by the path as the tab lists it;
    `is_read`, `get`, `read_count` and `clear` use it. `plan` (about line 118) waits in
    `SortKey::Capture` until `read_count == files.len()` (`SortPlan::ReadingCaptureTimes`, shown
    in the status line), `key_known` (about line 170) uses `is_read`, `Keyed::new` (about line
    205) takes `capture.get(path)`.
  - `crates/pw-loupe/src/tabs.rs`: `Tab::open` empties `capture` (about line 78);
    `Tabs::record_capture` (about line 354) records an embedded read in every tab listing the path
    and gives its `ExifSummary` to `tab.filter_values.record_exif`; `for_filter_path` (about line
    368) finds a tab file by an absolute path, joining a relative tab path to `cwd`.
  - `crates/pw-loupe/src/filter_values.rs`: `TabValues::record_exif` (about line 284) sets the
    image's Exif group at once from `exif_values(path, summary)`, whose Capture Date (about line
    167) comes from `summary.date_time_original`. A filter row on an Exif field is `Unknown` until
    the Exif group is set (`ImageValues::set_exif`, `meta_filter.rs` about line 363), and `browse.rs`
    `refilter` keeps the marks of an `Unknown` file.
  - `crates/pw-loupe/src/main.rs`: `draw` (about line 10342) polls the metadata cache, then
    `follow_orientations`; `follow_sort` (about line 2962) takes the capture reader's answers
    through `record_capture` (about line 3006), which sets `exif_arrived` when the active tab's
    filter needs Exif and lists the file.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/metadata.rs`,
  `crates/pw-loupe/src/sort.rs`, `crates/pw-loupe/src/tabs.rs`,
  `crates/pw-loupe/src/filter_values.rs`, `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/browse.rs` (tests only, point 6), `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — state across the worker's answers, the tabs and the sort's waiting (a file
  that never gets its answer would keep the sort waiting for ever).
- **What:**
  1. **The cache keeps the XMP times** (`metadata.rs`): `MetadataCache` gets
     `capture_times: HashMap<PathBuf, String>` and `capture_reads: Vec<(PathBuf, Option<String>)>`.
     - In both `RatingsRead` arms, for each of the arm's `paths`: the value from the event's
       `capture_times` is inserted in `capture_times` (or the path removed when the event has
       none for it).
     - **One entry in `capture_reads` per file, each time `begin` or `add_files` takes it**, so a
       tab never waits for ever. The entry is made where a file **leaves `LoadState::Loading`**:
       in `mark_ready` (metadata.rs about line 879) with its `capture_times` value or `None`, in
       `fail_loading` (about line 867; it covers `fail_read`, a refused submit in `begin` and in
       `retry_pending_read`, and the worker disconnecting) and `fail_added` (about line 627; the
       `add_files` and `retry_pending_added` refusals) with `None` (C2-Q1: without ExifTool the
       embedded time is used). Both arms already filter their paths to `Loading`, so no file gets
       two. An `Unsupported` file gets `None` when `begin` or `add_files` takes it. A file still in
       `pending_read` or `pending_added` gets its entry when it leaves `Loading`. A late answer
       `apply` ignores (an old `load_request`, dropped by a new `begin`) gives none; the new
       `begin` reads the files again.
     - **`begin` returns `Err`** (`absolute_files` fails, metadata.rs about line 523): the files
       as given each get `None`, so their tab does not wait (before, the capture reader alone
       answered). The same when `add_files` returns `Err`, and in `main.rs`'s
       `follow_relisted_active` (about line 3618) when `resolve_paths` fails: each new file, as
       given, gets `None` (through a small `MetadataCache` method, for example
       `capture_unread(paths)`).
     - **`add_files` skips a path already in `images`** (about line 584): such a path that is not
       `Loading` gets an entry at once with its kept `capture_times` value or `None` (a moved file
       that comes back to a tab lost its kept filter values, `filter_values.retain` in
       `browse.rs` about line 499, and must get them again); one still `Loading` gets its entry
       when it leaves that state.
     - `begin` keeps the `capture_times` values (a switch between the contact sheet and the
       preview, or a tab activated again, calls `begin` for the same files; emptying them would
       make Info drop "(corrected)" until the read is back). `begin_reload` empties them for its
       files (C2-Q9). `fail_loading` and `fail_added` remove the value of each failed path (its
       entry is `None`, so the tabs and Info agree). `prune` and `forget_deleted` drop the entries
       of images no longer open.
     - **Accepted, as the capture reader already behaves:** the cache holds only the active tab's
       files, so a tab that is not active waits until it is activated (`load_activated_tab`
       reads it again). On Reload Folder `tab.capture` is not emptied, so the old values stand
       until the new ones come and a sorted tab is not reordered by them (U14-Q5), as with the
       embedded times.
     - `pub fn xmp_capture_time(&self, path: &Path) -> Option<&str>` (for T377) and
       `pub fn take_capture_reads(&mut self) -> Vec<(PathBuf, Option<String>)>` (empties the list),
       each with a doc comment (ADR 0020 C2).
  2. **The tabs' capture times** (`sort.rs`): `CaptureTimes` gets a second map,
     `xmp: HashMap<PathBuf, Option<CaptureTime>>`, filled by `pub fn insert_xmp(&mut self, path:
     PathBuf, time: Option<CaptureTime>)`. `is_read(path)` is true only when **both** the embedded
     read and the XMP read of `path` have come back (so `read_count`, `plan`'s waiting and
     `key_known` wait for both, C2-Q6; `ReadingCaptureTimes`, shown as "Sorting by capture time:
     {read} of {total}" by `sorting_text`, `shell_text.rs` about line 139, counts files with both).
     A new `pub fn embedded_read(&self, path: &Path) -> bool` tells whether the embedded read is
     back; `main.rs`'s `capture_requests` (about line 13580) uses it instead of `is_read`, or a
     file whose XMP read is still out would be asked for again every frame. `get` gives
     the XMP time when it has one, otherwise the embedded one (C-Q8). A later `insert_xmp` for the
     same path replaces the value. `clear` empties both. `CaptureTime` gets
     `pub fn as_str(&self) -> &str` (for `filter_values.rs`'s `capture_seconds`). Update
     the doc comments of `SortKey::Capture`, `CaptureTimes` and the module (the XMP time first,
     ADR 0020 C2). Times compare as the local time without zone, as before (C2-Q6).
  3. **The filter's Capture Date** (`filter_values.rs`): `TabValues` keeps, per path, the embedded
     summary and the XMP read until both have come back, and sets the image's Exif group only
     then; its Capture Date is the XMP time when there is one, otherwise the embedded one
     (`capture_seconds` of either). `record_exif` keeps its signature; add
     `pub fn record_xmp_capture(&mut self, path: &Path, time: Option<CaptureTime>)`. A later XMP
     read for a path whose Exif group is already set (a second `begin`, ADR 0020 C5's update)
     replaces the kept value and sets Capture Date again at once, so the sort and the filter
     never use different times. So every Exif
     row stays `Unknown` (marks kept, ADR 0022 S3-Q7) until the folder read is in, and a Capture
     Date row never matches on the embedded time of a corrected image. `exif_wanted` (about line
     371) does not want a path whose embedded summary is already kept (or `follow_filter_values`,
     main.rs about line 3083, would ask again every frame while its XMP read is out). `clear`
     and `retain` forget the kept values too. Doc comments name ADR 0020 C2.
  4. **The tabs** (`tabs.rs`): `pub fn record_xmp_capture(&mut self, cwd: Option<&Path>, path:
     &Path, time: Option<CaptureTime>)`: for every tab file that is `path` (found as
     `for_filter_path` finds an absolute path, and also a tab file equal to `path` as given, for
     the `None` entries of a failed `begin` or listing), `tab.capture.insert_xmp(file, time)` and
     `tab.filter_values.record_xmp_capture(file, time)`. Returns whether the active tab lists it
     and its filter `needs(Group::Exif)` (as `main.rs`'s `record_capture` decides `exif_arrived`).
  5. **`main.rs`**: in `draw`, right after `follow_orientations`, a new `follow_capture_reads`
     takes `take_capture_reads()` and gives each to `tabs.record_xmp_capture` with
     `CaptureTime::parse` of the value, setting `exif_arrived` from its answer. The sort and the
     refilter then follow as they do after an embedded read (`follow_sort`, the existing
     `exif_arrived` handling). `follow_sort` (about line 2979) asks for a frame after
     `CAPTURE_POLL_INTERVAL` not only while `capture_in_flight` is non-empty but also while the
     sort key is capture time and a file of the active tab is not `is_read`. The capture reader
     itself is not changed.
  6. **Existing tests** that record only the embedded read and expect a file to count as read,
     sorted or matched (`browse.rs`'s `sorted_by_capture` helper, about line 2096, and the tests
     using it, about lines 2180, 2334, 2367, 2457, 2483, 2503; `tabs.rs` about lines 1335, 1418,
     1512; `main.rs` about lines 16365 and 19405; `filter_values.rs` tests using `record_exif`
     alone, about lines 478 and 520; any other test the new rule breaks) also record the XMP read (`None`, or the value the test
     needs), with their assertions unchanged. This is the new rule of C2-Q6, not a weakened test;
     name each one in the report.
  7. **After the review of 2026-11-30** (points 1–6 are done in the working tree and stay, except
     as changed here; where this point differs from points 4 and 5, it applies):
     a. **One pass per delivery** (`tabs.rs`, `main.rs`): a folder read answers for every file in
        one frame, and `record_xmp_capture` walks every file of every tab for each answer
        (measured in release, one tab: 1.3 s for 3,000 files and 5.2 s for 6,000; with relative
        paths 3.1 s and 12.3 s), also with no sort or filter that needs it. Replace it by
        `pub fn record_xmp_captures(&mut self, cwd: Option<&Path>, reads: Vec<(PathBuf,
        Option<CaptureTime>)>) -> bool`: the reads go into a `HashMap` (a later read of the same
        path wins), and each tab's files are walked once, each looked up by its path made absolute
        with `cwd` and, when that gives nothing, as the tab lists it. For a file found:
        `tab.capture.insert_xmp` and `tab.filter_values.record_xmp_capture`, as now. It returns
        what it returned before, for any of the reads. `follow_capture_reads` makes one call with
        the whole list. The tests that call `record_xmp_capture` call the new function, with their
        assertions unchanged.
     b. **An undone move** (`main.rs`, `undo_done`, about line 8555): a move drops the image's
        filter values (`filter_values.retain`) but the image stays in the metadata cache, so the
        undo takes the `active_reordered()` branch, which reads nothing: the embedded read is made
        again but the XMP one never is, and the Exif group stays `Unknown`. In that branch, also
        call `self.metadata.add_files` with the active tab's resolved files: every one is in
        `images`, so nothing is sent, and each gives its kept value (or its entry when it leaves
        `Loading`). An error goes into `errors`. The other branch (`load_active_tab`) is not
        changed.
     c. **The frame request** (`main.rs`, `follow_sort`, about line 2979): when the active tab's
        `sorted` is the current order, only `unplaced` is looked through for a file not
        `is_read`; otherwise all files, as now. So a sorted folder costs nothing per frame. Make
        it a small function beside `capture_requests`, so it can be tested.
     d. **Doc comments** (`metadata.rs`) for the fields `capture_times` and `capture_reads`, as
        the fields beside them have (ADR 0020 C2).
     e. `forget_deleted` also taking the files out of `added_reads`, which point 1 does not name,
        is approved and stays.
- **Tests to add:**
  - `sort.rs`: `is_read` is false with only the embedded read, false with only the XMP read, true
    with both; `get` gives the XMP time before the embedded one, the embedded one when the XMP
    read gave `None`; `plan` under `SortKey::Capture` reports `ReadingCaptureTimes` until both
    reads of every file are in, then orders by the XMP time (a file whose XMP time is earlier than
    another's embedded time comes first); `key_known` follows `is_read`; `clear` empties both.
  - `filter_values.rs`: the Exif group of a path is unread after `record_exif` alone and after
    `record_xmp_capture` alone, read after both in either order; Capture Date is the XMP time when
    given, the embedded one when the XMP read is `None`; Camera, ISO and the other Exif fields are
    the summary's as before.
  - `metadata.rs` (with the existing fakes): a folder read answer with `capture_times` for one of
    two `Loading` files gives two `capture_reads` (`Some` and `None`) and `xmp_capture_time` of the
    first; an `Unsupported` file gives `None` at once; a failed folder read gives `None` for every
    `Loading` file; an `add_files` read's answer and its failure do the same for its paths; a
    stale answer (an old request id) gives no entry; a `begin` whose `absolute_files` fails gives
    `None` for each file; `add_files` of a path already read gives its kept value at once;
    `take_capture_reads` empties the list; a second `begin_load` of the same files keeps
    `xmp_capture_time` until the new answer, a reload forgets it; a failed read removes it;
    `prune` drops it.
  - `filter_values.rs`: a second `record_xmp_capture` after the Exif group is set changes
    Capture Date at once.
  - `main.rs` / `filter_values.rs`: `capture_requests` does not ask again for a file whose
    embedded read is back while its XMP read is out; `exif_wanted` does not want a path whose
    summary is kept while its XMP read is out.
  - `tabs.rs`: `record_xmp_capture` with an absolute path reaches a tab that lists the file by a
    relative path (with `cwd`) and by an absolute one, in every tab listing it, and reports the
    active tab's need of Exif.
  - `docs/test-inventory.md`: the counts and descriptions of `pw-loupe`'s unit tests, by script
    (`CLAUDE.md` §4).
  - Point 7a (`tabs.rs`): one call with several reads reaches each file it names in two tabs (a
    relative and an absolute path), leaves a file it does not name unread, the later of two reads
    of one path wins, and it reports the active tab's need of Exif. No timing test.
  - Point 7b (`main.rs` tests, with `MetadataCache`, a fake worker and `Tabs`, since no test builds
    a `Loupe`): a tab file whose embedded and XMP reads are in is taken out with `replace_files`
    and put back; after `record_capture`, `add_files` of the tab's files and delivery of
    `take_capture_reads`, its Exif group is read, Capture Date is the XMP time, and the worker got
    no new read.
  - Point 7c (`main.rs`): no frame is wanted for a sorted tab with nothing unplaced; one is for a
    sorted tab with an unread unplaced file, and for an unsorted tab with an unread file.
- **Not in this task:** Info, its texts and the glossary (T377); updating a kept time after
  RawStride's own write (ADR 0020 C5, C2-Q9); `pw-metadata` (T375); the import (C2-Q8).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency. No text the user
  sees is added ("Sorting by capture time: {read} of {total}" keeps its text).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0020 C2, C2-Q1–C2-Q10); waits for T375. |
| 2026-11-29 | Blocked | Cold read: not doable as first written. Worked in: `capture_requests` uses a new `embedded_read` and `exif_wanted` skips a kept summary (else reads repeat every frame); the entries made where a file leaves `Loading` (`mark_ready`, `fail_loading`, `fail_added`), "one per `begin` or `add_files`"; a failing `begin` and a path `add_files` skips get entries; inactive tabs and Reload Folder stated as accepted; the status text quoted; the frame request placed; `browse.rs` (tests) added and the existing tests that need the XMP read named (point 6). Model Opus confirmed. |
| 2026-11-30 | Open | T375 is done. |
| 2026-11-30 | Ready for review | Sorting and Capture Date wait for both reads and use XMP before embedded Exif, with embedded fallback on absent or failed XMP reads. Added 11 tests and reran the full check with the process locale set to C. All steps passed. |
| 2026-11-30 | Open | Sent back after the review (the owner 2026-11-30: point 7, a–d). `check.ps1` run by the reviewer: all OK. Found: the delivery of a folder's XMP reads is quadratic and freezes the program (point 4's own text asked for it; a), the Exif group stays `Unknown` after an undone move (point 1 covered only `add_files`; b; found by reading the code, not run), the sort's frame request looks through every file each frame (c), two fields without doc comments (d). `forget_deleted`'s change to `added_reads` is approved (e). The rest of points 1–6 is as written. |
| 2026-11-30 | Ready for review | Delivered folder XMP reads in one pass, restored cached XMP after undoing a move, limited sorted-tab repaint checks to unplaced files, and documented the capture cache fields. Three regression tests passed. The full check passed with process locale C. |
| 2026-11-30 | Done | Second review: point 7 done as written; a folder of 6,000 is delivered in 9 ms (a debug build; before, 5.2–12.3 s in release). The agent's request for a frame after the undo is right, since the frame's answers are already taken then. The reviewer took out the leftover helper `matches_filter_path` (`tabs.rs`), approved by the owner; `check.ps1` after it all OK. No leftovers. The hand check follows T377: an undone move under an Exif filter (`undo_done`'s call has no test of its own), and the sort and Capture Date of an image with a corrected XMP time. |
