# T391. ADR 0020 C5: Info reads the file again after a capture-time write — Done

- **Why:** the independent review of C5's diff (2026-12-01, C5-Q13). After a capture-time write the
  kept XMP time becomes the new one at once, but Info's embedded read is from before the write, so a
  JPEG, TIFF or DNG shows the new time with "(corrected)" and the old time as "Camera time" until
  another image has been current or the folder is reloaded. ADR 0020 C5-Q8 says the embedded time
  becomes the new one in Info too, and C2-Q3 that a correction made in the file shows no
  "(corrected)". The owner's yes to this task the same day. Chain T391 → T392; the owner's hand check
  of C5 follows T392.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/inspector.rs` (`ExifInspector` and its
  tests), `crates/pw-loupe/src/main.rs` (`follow_capture_answers`, and the condition of
  `capture_reread_paths` moved to a small function, with its test), `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — a read in flight, and a write that comes between its sending and its answer.
- **What the reviewer checked (2026-12-01, a code read):**
  - `ExifInspector` (`inspector.rs`, about line 301) keeps `result` (the rows), `info` (the embedded
    read), `xmp_taken`, `needs_read` and `in_flight: bool`. `needs_read` is set only when the image
    changes; `set_xmp_taken` builds the rows again from `info`; `drain` takes any answer whose path
    is the current image; `empty` (a folder loaded or reloaded) keeps only `in_flight`.
  - `MetadataCache::take_capture_answers` gives a `CaptureAnswer { path, new }` for every answer of a
    capture-time write except `Unchanged`; the path is absolute, formed as `inspector_subject`'s
    (both by `resolve_path` with the current directory). `follow_capture_answers` (`main.rs`) takes
    them in `draw`, before `follow_inspector` calls `request` and then `set_xmp_taken` in the frame.
  - `ExifInspector` serves Info in both the inspector and the preview's column.
- **What:**
  1. **`ExifInspector::written(&mut self, path: &Path)`:** RawStride has answered a write of `path`
     that may have changed its embedded capture time.
     - When `path` is the current image: `info` becomes `None` (so `set_xmp_taken` does not build
       rows from the old read) and `needs_read` becomes true. The rows or the error already shown
       stay until the new read is back or the reader is found stopped (the error as today, nothing
       asked again), so the section does not show Loading in between; one that shows Loading (no
       answer yet) goes on showing it.
     - When a read of `path` is in flight, its answer is out of date, whether or not `path` is the
       current image when the answer comes: `drain` takes it as no longer in flight and otherwise
       drops it (no rows, no `info`, `needs_read` not cleared). When `path` is then the current
       image, `needs_read` is still true and `ask` sends the read by point 3's rules (in the same
       `request` when Info is shown and the delay has passed).
     - Any other path changes nothing.
  2. **The read in flight** keeps its path and whether it is out of date, in place of the `bool`
     (for example an `Option` of a small private struct). `empty` keeps both, as it keeps `in_flight`
     today. A stopped reader with a read in flight, out of date or not: the
     read ends, the current image gets ReaderStopped and `needs_read` becomes false. The doc comments
     that become untrue are updated (`needs_read`, `in_flight`, `info`, `drain`, `empty`, the module's). The test that reads `exif.in_flight` as a `bool`
     (`a_reload_empties_the_summary_and_keeps_a_read_in_flight`) may be changed to ask the same of
     the new type, and nothing else in it.
  3. The new read is sent when Info is shown, with the same rules as today (`INSPECTOR_READ_DELAY`
     from when the image became the current one, one read in flight); while it is not shown,
     `needs_read` stays.
  4. **`main.rs`:** the filter's condition in `capture_reread_paths` (no new time, or a path that is
     not `supports_sidecar`) becomes a plain function of a `CaptureAnswer`, used there unchanged and
     in `follow_capture_answers`, which calls `self.exif.written(&answer.path)` for the answers that
     meet it, before the embedded rereads are asked for. A RAW's `Written` changes only the sidecar,
     so its row follows `set_xmp_taken` at once, as today. No other change.
- **Tests to add** (1–9 in `inspector.rs`, with the module's `FakeReader`, in the program's order of
  a frame: `written`, `request`, `set_xmp_taken`):
  1. An image read with the old time; `written`; `request` sends one new read; `set_xmp_taken(new)`
     answers `false` and the shown rows are still the old ones, without "(corrected)"; the answer with
     the new embedded time gives the new time without a tooltip and without "(corrected)". Then
     nothing more is sent.
  2. As 1, but the file still holds the old embedded time: one new read is sent, the row is the old
     one without "(corrected)" until it is back, then the corrected one.
  3. (a) The first read in flight when `written` comes: nothing is sent before its answer; that
     answer is dropped, the section stays Loading, that `request` returns `INSPECTOR_POLL_INTERVAL`
     and sends a new read, and only the new answer is shown. (b) The same with a second `written`
     while the reread of 1 is in flight: the old rows stay until the last answer.
  4. The first image's read in flight, the second image made current, `written(first)`, the first
     made current again, then the old answer: it is dropped, and the first is read again once its
     200 ms have passed.
  5. `written` of another path, and of the current image's file name in another folder, sends nothing
     and changes no row; the current image's read in flight, `written` of another path: its answer is
     taken.
  6. `written` while Info is not shown sends nothing; a stale answer that comes meanwhile is dropped;
     the read is sent when Info is shown.
  7. `written` for an image whose read had failed: the error stays until the new read is back.
  8. A read in flight, `written`, then `folder_reloaded` (and, apart, `folder_loaded` of another
     folder), the same image current again, the old answer: dropped, then one new read.
  9. A read in flight, `written`, the reader stops: ReaderStopped, nothing more sent. Rows shown,
     `written`, the reader already stopped: the same, once.
  10. `main.rs`: the condition is true for a `Written` JPEG, TIFF and DNG and for any answer without a
      time (also a RAW's), false for a `Written` RAW.
- **Not in this task:** the batch, the queue and the texts (T392); Info after other writes (no other
  write of RawStride changes what Info reads); after an answer without a time, the XMP reread may
  come after Info's read, and the row can be "(corrected)" until it comes (`known-limits.md`). The
  call in `follow_capture_answers` itself is covered by the owner's hand check.
- **Rules:** `docs/tasks/README.md` rules 1–13; no `.unwrap()`, `.expect()` or unchecked indexing
  outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (the independent review of C5's diff, finding 1; the owner's yes the same day); waits for its cold read |
| 2026-12-01 | Open | Cold read: possible with the named files, no existing test breaks, no other use of the embedded time stays old. Changed: `written` only for the answers whose file itself may have changed (a written RAW keeps its row at once, as today), with that condition as a function; "read again in the same `request`" made to fit point 3; the stopped reader, Loading and the doc comments written out; tests 2–6 made precise, tests 8–10 added; what can still be shown for a moment named. No chain review: T391 and T392 change different files' functions and share no state |
| 2026-12-01 | Ready for review | `inspector.rs`: `ExifInspector::written`, the read in flight as `Option<InFlight>` (path, out of date), `drain` drops an out-of-date answer, `empty` keeps it; doc comments updated; tests 1–9 (nine tests) and the `in_flight` lines of `a_reload_empties_the_summary_and_keeps_a_read_in_flight`. `main.rs`: `capture_answer_changes_file`, used in `capture_reread_paths` and in `follow_capture_answers` (calls `written` before the rereads); test 10. `docs/test-inventory.md`: pw-loupe 1795 → 1805, total 3249. `check.ps1`: fmt, personal data, audit, test, clippy all OK; 3249 passed, 122 ignored, 0 failed; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 467c1d2`, `files 35f29fb9…`, unchanged during the run. No ignored run (the task adds no ignored tests and does not touch the safe write) |
| 2026-12-01 | Done | Reviewed, no change by the reviewer; the owner's yes the same day. The reviewer's `.\tools\check.ps1`: all OK, 3249 passed, 0 failed, 122 ignored, `Mode: ordinary`, `PW_TESTDATA: set`, the same `HEAD` and `files` as the row above. No ignored run (none added, the safe write untouched). Not tested by a test: the call in `follow_capture_answers` (its place in the frame checked by reading); the owner's hand check of C5, after T392, covers it. No new leftovers: what can be shown for a moment ("(corrected)" after a refused image, an error after a failed reread) is already in `known-limits.md`. No change-log line (C5 is not released and has its own) |
