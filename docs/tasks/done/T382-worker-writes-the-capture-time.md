# T382. ADR 0020 C3d: the metadata worker writes the capture time — Done

- **Why:** ADR 0020 C3-Q13, C3-Q14 (owner, 2026-11-30, §3.3). C5's batch sends its writes to the
  worker, as ratings, rotations and edits are sent. Last task of the chain T379 → T380 → T381 → T382.
- **What the reviewer checked (2026-11-30):** `crates/pw-metadata/src/worker.rs`:
  `write_orientation` (about line 425) queues `Request::WriteOrientation`; `WriteHeader`,
  `Write::from_request`, `into_request`, `WriteHeader::path`, `failed`, `answered` and `Write::run`
  (about lines 825–1015) carry a write to the pool (T266), and the worker's own `handle` (about
  line 1086) runs it with one process; `Event::OrientationWritten` is its answer. Its tests:
  `orientation_result` (about line 1430), without a setup (about 1758), an old ExifTool (about
  1898), the pool (about 2741), the order after a rating (about 3056). `pw-loupe/src/metadata.rs`
  matches the events in `MetadataCache::apply` (about line 1655), without a catch-all.
- **Crates:** `pw-metadata` (and, only so the workspace builds, `pw-loupe`'s `src/metadata.rs`).
  **Files:** `crates/pw-metadata/src/worker.rs`, `crates/pw-metadata/src/lib.rs` (only if an export
  is missing), `crates/pw-loupe/src/metadata.rs` (point 4 only), `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — concurrency (the write pool), more than one crate.
- **What:**
  1. `MetadataWorker::write_capture_time(&mut self, path: PathBuf, change: CaptureTimeChange) ->
     std::result::Result<RequestId, SubmitError>`, queued without blocking, in the same queue and
     pool as the other writes, one image's writes in order. Its request is
     `Request::WriteCaptureTime { id, path, change }`. `Write::from_request` ends in a catch-all, so
     the compiler does not ask for its arm there: add it, or the shift runs outside the pool.
  2. `Event::CaptureTimeWritten { id, path, change: CaptureTimeChange, result:
     std::result::Result<CaptureTimeReport, WriteError> }`, with `path` and `change` as they were
     sent. The request goes through `WriteHeader::CaptureTime { id, path, change }` (its `changes`
     is `Changes::Edits(Vec::new())`, as a rating's), so a lost job, a too old ExifTool, a missing
     journal and a failed start answer as a rating write does. `Write::run` passes the current
     `options` (the orientation's arm does not). `EditError` becomes `WriteError` by the existing
     `From`. Both types are exported from the crate root by T381.
  3. The comments that list the write kinds name it: the module comment (the pool's writes, about
     line 6; the list at about line 39; `set_options`, about line 42) and `Write`'s (about line 903).
  4. `pw-loupe/src/metadata.rs`, **only so the workspace builds:** `apply` gets an arm
     `WorkerEvent::CaptureTimeWritten { .. } => {}` with a comment that C5 handles it. No other
     change in `pw-loupe`.
- **Tests to add** (`worker.rs`; a helper `capture_time_result` beside `orientation_result`). Two
  existing tests match every event (`reports_exiftool_start_errors_asynchronously`, about line 1636,
  and `pooled::id_of`, about 2687): add the new event to them; that is no rewrite (rule 5).
  `expected`, `old`, `new` and `found` are local times `YYYY:MM:DD hh:mm:ss`.
  - Without a setup → `NoJournal`, nothing written (as the orientation's, about line 1758); an old
    ExifTool → `ExifToolTooOld` (about 1898); `start_without_exiftool(name, Some(test_setup(…)))` →
    `Other` with "could not start" (with `None` it would be `NoJournal`).
  - In `mod pooled`, with 2 and 4 processes, as `a_template_and_edits_of_different_images_overlap`
    (about line 2751): a shift of a slow JPEG and a rating of a quick one overlap; a shift and a
    rating of one slow image answer in order and do not overlap.
  - In `mod real_exiftool`, with `start_pooled(journal, 2)`. A fake RAW is `TN0001.ARW` with the bytes
    `FAKE_RAW` and `TN0001.xmp`, a valid XMP packet with `exif:DateTimeOriginal` written by the test
    (`raw_with_sidecar` has none); a JPEG is the fixture given
    `-ExifIFD:DateTimeOriginal=2026:11:04 10:15:30` with `write_tags` (without a time the answer is
    `NoCaptureTime`).
    - Three shifts of +3600 s of one RAW, sent without waiting, with `expected` T0, T0+1 h and T0:
      `Written { old: T0, new: T0+1 h }`, `Written { old: T0+1 h, new: T0+2 h }`,
      `Changed { found: T0+2 h }`, in that order with the ids, path and change as sent; the sidecar
      holds T0+2 h.
    - A rating, a shift and an orientation of one RAW, sent without waiting, are answered in order
      and the sidecar holds all three.
    - Two JPEGs, the first read-only: `Err(WriteError::ReadOnly)` with its bytes unchanged, and
      `Written` for the other (matched by id; the read-only flag is removed at the end).
    - Options: an IIM-free JPEG with a Date Created equal to its time, shifted before and after
      `set_options` with `create_iim: true` (as
      `set_options_between_two_writes_with_two_processes`, about line 3534): IIM Date Created is
      written only the second time.
  - `docs/test-inventory.md`: `pw-metadata`'s count, its description and its Prerequisites cell (the
    number of worker tests that need ExifTool and Windows), by script (`CLAUDE.md` §4).
- **Not in this task:** the shell's use of the event, its kept times, Info, the batch (C5); texts.
- **For the reviewer at Done:** an independent review of the diff; C3's row in the plan; no hand
  check of its own (it follows C5).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked | Added (ADR 0020 C3, C3-Q1–C3-Q14). |
| 2026-11-30 | Blocked | Cold read: doable with the named files; line numbers right. Worked in: `from_request`'s catch-all and a test that the shift overlaps in the pool; the fixtures with a capture time; the three shifts sent without waiting; the form of the times; `Other` needs a setup; the options passed, with a test; the two exhaustive test matches; the comments; the inventory's Prerequisites cell. Model Opus confirmed. |
| 2026-11-30 | Open | T381 is done. Its three types are exported as written here, and `worker.rs` is unchanged since the cold read. |
| 2026-11-30 | Ready for review | All four points and all tests as written; nine new tests. The options test uses two JPEGs, sent without waiting as `set_options_between_two_writes_with_two_processes` does, and then shifts the first one again, so one JPEG is also shifted before and after `set_options`. Two mutations caught: without `from_request`'s arm the overlap test fails, with default options in `Write::run` the options test fails. `check.ps1`: fmt, personal data, cargo audit, test, clippy all OK; 3168 passed, 0 failed, 122 ignored; no code warnings. The ignored tests were not run (none added). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD d2b68969c1ff612417b25ece92ebeca4e7c2294c`; `Tested state: files 1427210cf2174d8db6ade6e2394e9a6acf8f233510653817325e48139a0318d8`; `Tested state: unchanged during the run`. |
| 2026-11-30 | Done | Reviewed: all four points and all tests done as written, no change by the reviewer. `HEAD` and `files` equal the row above; the reviewer's ordinary `.\tools\check.ps1`: all OK, 3168 passed, 0 failed, 122 ignored, unchanged during the run. No ignored run: the safe write is untouched, the task adds no ignored test, and the only one in `worker.rs` (the real Recycle Bin) was excepted by the owner, 2026-11-30. The two mutations were not repeated by the reviewer. Independent review (a fresh agent): no finding above low; two low ones (the overlap test's time limit, a read-only file left in the temporary folder if the test panics), both as in the existing tests, accepted by the owner. Leftovers: those two and three test gaps in `test-inventory.md`; the path form of C5's writes in C5's row of the plan (the rest of what C5 must do was there). No `CHANGELOG.md` line (nothing uses it until C5); no hand check of its own (after C5). |
