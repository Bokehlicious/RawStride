# T677. L7: reading images' capture time, zone and position — Ready for review

- **Why:** ADR 0028 L7 (§2.4, §4.17: L7-Q5, L7-Q7, L7-Q14, L7-Q15). Task 1 of
  [`plans/l7-chain.md`](plans/l7-chain.md). To place an image on a GPX track the window needs its capture time
  with fraction and time zone, and whether it has a position. No read gives all of it today:
  `MetadataWorker::read_positions` gives only positions, and the times the program keeps have no zone.
- **The user notices:** nothing yet.
- **What must never happen:** a time zone made up; an image that could not be read, or whose zone could not be
  understood, reported as one without a position or without a zone; an image file changed.
- **Crates:** `rawstride-metadata`. **Files:** in `crates/rawstride-metadata/src/`: `worker.rs`, `read.rs`,
  `backend.rs`, `test_support.rs`, `lib.rs`, `date.rs`, and a new module for the result if one is wanted;
  `crates/rawstride-metadata/tests/read.rs`; `crates/rawstride/src/metadata.rs`, only so that its exhaustive
  match on the worker's events ignores the new ones; `docs/test-inventory.md`.
- **What:**
  1. **A new read in the metadata worker**, beside `read_positions` and with the same behaviour: the images are
     read in chunks, with progress, in the order given; it can be cancelled, and no chunk is published after
     the cancelling has returned; it is queued after earlier writes and sees what they wrote; an image that
     fails has its error, and the others go on. A damaged image or sidecar is an error, never an image without
     time or position: ExifTool can answer for a file it could not read, so its error and the file's MIME type
     are asked for and checked, as the catalog's read does (`read_catalog_metadata`). When the whole batch
     fails, each image in it gets the error. The backend's new method has a default answer "not supported", as
     `read_catalog_values`. `read_positions`, `MetadataRead`, `Reconciled` and their answers are not changed.
  2. **For each image, the capture time in use:** date, time to the second and fraction, chosen as `read.rs`
     does today: a usable XMP `exif:DateTimeOriginal` before the embedded one, the sidecar's for a manufacturer
     RAW file, with fraction and zone from Exif when the XMP value has none (ADR 0020 C2). No usable time is
     "no capture time". Time, fraction and zone are read separately, without the spaces and NULs around them:
     an unreadable fraction is ignored, and neither it nor a bad zone takes the time away.
     **One difference from today's reads, in this read only** (L7-Q14): an XMP value whose date and time are
     valid but whose zone is not gives that time with "zone not to be understood", never the embedded time in
     its place, which could be the one the user has corrected.
  3. **The time zone, one of three:** minutes east of UTC; none; or there but not to be understood. `Z` and
     `+00:00` are 0. A zone that can be read but is impossible (`+23:59`) is given as it is: the matching
     refuses it (L6-Q14). An empty value, or one of only spaces or NULs, is none. A blank zone some cameras
     write as spaces with a colon (`   :  `) is none too.
  4. **The position, one of three:** the coordinates in use with whether they are the camera's or added; none;
     or one that is there but cannot be used, so that a later task leaves such an image alone. An XMP GPS
     position that is not blank and cannot be used gives the last answer, also when the camera or Location
     Created has one. Tags that are all blank count as absent. Coordinates in Location Created's first entry
     that cannot be used, with no other position, give it too.
  5. The values are given as numbers and types, not as texts for the caller to parse.
- **Tests to add:** in the crate's unit tests with the worker's fake backend and with the reader's made-up
  JSON: each case of points 2–4 for a JPEG and a RAW file; XMP without and with a zone over an Exif one; the
  zone forms of point 3 and some that cannot be understood (`-00:00`, `+1:00`, letters); order, progress, an
  unreadable image between two others, a batch that fails, cancelling while the second chunk is held, a read
  after a position is written. A real-file test beside
  the crate's others in `tests/read.rs`: a JPEG and a RAW sidecar written with ExifTool give time, fraction,
  zone and position back, a malformed XMP zone among them if ExifTool can write one; a damaged JPEG and a
  damaged sidecar give errors.
- **Not in this task:** the interface and its cache (`rawstride`); the computer's zone; choosing or matching;
  the catalog; writing.
- **Rules:** `AGENTS.md` §3, §5 and §7; `docs/TESTING.md` §4.8 for tests that follow the worker's thread. No
  existing test is changed, except that an exhaustive match may get the new variants, and no dependency is
  added. The work is done on Linux, where `check.ps1` and the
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
| 2026-12-23 | Open | Cold read (a fresh agent; the reviewer checked it in the code): it could not be done with the named files. Written in: `backend.rs`, `test_support.rs` and the one match in `rawstride`'s `metadata.rs`; damaged files checked as in the catalog's read; time, fraction and zone read separately; which positions cannot be used; what cancelling guarantees. An XMP time with a malformed zone follows from L7-Q14, noted in ADR 0028 |
| 2026-12-23 | Ready for review | Built: `MetadataWorker::read_times_and_positions` with its two events, sharing the chunk loop and `PositionsCancel` with `read_positions`; the backend method (default "not supported"); the result types in the new `time_and_position.rs`; the reading in `read.rs`, whose check of error and MIME type is now shared with `read_catalog_metadata`. Choices: (1) besides error and MIME type, this read also refuses a sidecar that is not XML, and an image or sidecar for which ExifTool only *warns* that it stopped reading (`XMP format error`, `JPEG format error`, missing CDATA or comment end; the texts read in ExifTool 13.64's source, not seen in a run): a cut-off sidecar gives no error, so it would be read as one without time or position. The catalog's read is unchanged. (2) Characters after a fraction's digits that are no zone (`.5CET`) count as a zone not to be understood; `.x+02:00` ignores the fraction and keeps the zone. (3) An XMP date that ExifTool leaves with `-` or `T`, because it does not know what follows, is read too. (4) XMP GPS with only an altitude counts as unusable, as `read.rs` reports it today. (5) No fraction is 0; digits after the ninth are dropped. Commands: `cargo fmt --all --check` clean. `cargo test -p rawstride-metadata --no-fail-fast`, unit tests: `test result: FAILED. 645 passed; 5 failed; 1 ignored; 0 measured; 0 filtered out`; the 5 failed before the change too (630 passed; 5 failed), since moving files exists only on Windows; the 15 new ones passed. `tests/read.rs`: `test result: FAILED. 0 passed; 22 failed; 3 ignored; 0 measured; 0 filtered out`, all for want of ExifTool. `cargo clippy -p rawstride-metadata --all-targets`: 7 `dead_code` warnings for code used only on Windows, none in new code. The Windows type check of the workspace with clippy, tests included: only the expected `rc.exe` warning. **Not run:** the two new tests with ExifTool in `tests/read.rs` (`times_zones_and_positions_are_read_back`, `damaged_files_give_no_times_and_positions`), every other ExifTool test, and `check.ps1`. The total in `docs/test-inventory.md` is left for the Windows run; the crate's rows are updated (780 and 26) |
