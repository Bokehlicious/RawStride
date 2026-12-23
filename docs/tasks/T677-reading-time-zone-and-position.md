# T677. L7: reading images' capture time, zone and position — Blocked

- **Why:** ADR 0028 L7 (§2.4, §4.17: L7-Q5, L7-Q7, L7-Q14, L7-Q15). Task 1 of
  [`plans/l7-chain.md`](plans/l7-chain.md). To place an image on a GPX track the window needs its capture time
  with fraction and time zone, and whether it has a position. No read gives all of it today:
  `MetadataWorker::read_positions` gives only positions, and the times the program keeps have no zone.
- **The user notices:** nothing yet.
- **What must never happen:** a time zone made up; an image that could not be read, or whose zone could not be
  understood, reported as one without a position or without a zone; an image file changed.
- **Crates:** `rawstride-metadata`. **Files:** in `crates/rawstride-metadata/src/`: `worker.rs`, `read.rs`,
  `lib.rs`, `date.rs`, and a new module with the result's type if one is wanted;
  `crates/rawstride-metadata/tests/read.rs`; `docs/test-inventory.md`.
- **What:**
  1. **A new read in the metadata worker**, beside `read_positions` and with the same behaviour: the images are
     read in chunks, with progress, in the order given; it can be cancelled, and then no more chunks come; it
     is queued after earlier writes and sees what they wrote; an image that fails has its error, and the others
     go on. `read_positions` and its answers are not changed.
  2. **For each image, the capture time in use:** date, time to the second and fraction, chosen as `read.rs`
     does today: a usable XMP `exif:DateTimeOriginal` before the embedded one, the sidecar's for a manufacturer
     RAW file, with fraction and zone from Exif when the XMP value has none (ADR 0020 C2). No usable time is
     "no capture time". A missing fraction is none; an unreadable one is ignored, not an error.
  3. **The time zone, one of three:** minutes east of UTC; none; or there but not to be understood. `Z` and
     `+00:00` are 0. A zone that can be read but is impossible (`+23:59`) is given as it is: the matching
     refuses it (L6-Q14). An empty value, or one of only spaces or NULs, is none. A blank zone some cameras
     write as spaces with a colon (`   :  `) is none too.
  4. **The position, one of three:** the coordinates in use with whether they are the camera's or added; none;
     or an XMP position that is there but cannot be used. The last is told apart, so that a later task leaves
     such an image alone.
  5. The values are given as numbers and types, not as texts for the caller to parse.
- **Tests to add:** in the crate's unit tests with the worker's fake backend and with the reader's made-up
  JSON: each case of points 2–4 for a JPEG and a RAW file; XMP without and with a zone over an Exif one; the
  zone forms of point 3 and some that cannot be understood (`-00:00`, `+1:00`, letters); order, progress, an
  unreadable image between two others, cancelling between chunks, a read after a write. A real-file test beside
  the crate's others in `tests/read.rs`: a JPEG and a RAW sidecar written with ExifTool give time, fraction,
  zone and position back.
- **Not in this task:** the interface and its cache (`rawstride`); the computer's zone; choosing or matching;
  the catalog; writing.
- **Rules:** `AGENTS.md` §3, §5 and §7; `docs/TESTING.md` §4.8 for tests that follow the worker's thread. No
  existing test is changed and no dependency is added. The work is done on Linux, where `check.ps1` and the
  whole workspace do not build; the reviewer runs `check.ps1` on GitHub. While working,
  the crate may be formatted, tested and linted on its own (`-p rawstride-metadata`): an exception from
  `AGENTS.md` §5 for L7's chain (owner, 2026-12-23), since the whole workspace does not build on Linux.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added. Waits for its cold read |
| 2026-12-23 | Blocked | The owner allowed the crate to be checked on its own on Linux, for L7's chain. The cold read was started and broke off without a report (the agent's usage limit); it is done before Open |
