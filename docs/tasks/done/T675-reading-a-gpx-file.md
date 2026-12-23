# T675. L6: reading a GPX file — Done

- **Why:** ADR 0028 §2.4 and §4.16 (L6-Q1, L6-Q3–L6-Q6, L6-Q10–L6-Q12). The first of L6's two tasks; the
  matching comes next and builds on what this one returns.
- **The user notices:** nothing yet. L7's dialog shows the results and makes the texts.
- **What must never happen:** a damaged file used in part; a point with a wrong time or position used; the
  GPX file changed; a crash or endless memory use from a strange file.
- **Crates:** `rawstride-map`. **Files:** `crates/rawstride-map/Cargo.toml`; in `crates/rawstride-map/src/`:
  `lib.rs`, a new module for GPX and a new test file of its own; the root `Cargo.toml` (the line for
  `quick-xml`) and `Cargo.lock`; `docs/architecture.md` (its line on `rawstride-map`, "without
  dependencies"); `docs/test-inventory.md`.
- **The dependency:** `quick-xml`, exactly 0.41.0, without optional features, approved by the owner (L6-Q11).
  It is already in `Cargo.lock`; no other package is added and no version changes.
- **What:**
  1. **From a file's path** come its tracks, or one reason why the file is refused. Each track holds its
     points in the file's order: the time in UTC with its fraction of a second, the position, and the
     altitude in metres when the point has one. The number of skipped points comes with them. The same
     reading works on bytes in memory, for the tests.
  2. **Only recorded tracks count** (`trk`, `trkseg`, `trkpt`). Routes and saved places are passed over and
     not counted. The segments of one track become one track (L6-Q3); two `trk` elements stay two tracks
     (L6-Q2). GPX 1.0 and 1.1 are read, with or without a namespace prefix.
  3. **Only a point's own values count:** a `time` or `ele` inside `extensions` or another element, or in
     another namespace than the file's `gpx`, is not the point's. A value split by a comment, CDATA or a
     character reference (`1&#48;0` is 100) is joined first; with any other reference it is unreadable. A
     `time` or `ele` given twice in one point is unreadable.
  4. **The time** is an ISO 8601 date and time, `Z` or with an offset, which is converted to UTC. One without
     either is taken as UTC, which is what GPX says. A date that does not exist is not a time.
  5. **Skipped and counted** (L6-Q5): a point without a readable time, or without a latitude within ±90 and a
     longitude within ±180. A point whose altitude is missing or not a finite number is kept without it.
  6. **Refused whole** (L6-Q4, L6-Q5, L6-Q10), each with a reason of its own that L7 can turn into a text:
     - the file cannot be opened or read;
     - it is over 100 MB (more than 100,000,000 bytes). This is seen before it is read, and the reading also
       stops there if the file grows meanwhile;
     - it is damaged: not well-formed, or it ends before its elements are closed, also when many good points
       came first. `quick-xml` does not find all of this by itself, so the module also refuses: elements
       still open at the end; a second root, or text outside the root; a NUL byte anywhere (a logger that
       lost its power can leave them); a point with malformed or repeated attributes; an unknown entity
       directly inside `trk`, `trkseg` or `trkpt`. Every error from the library is final;
     - it is not a GPX file (another XML file, another kind of file, an empty file);
     - it has no recorded track, only routes or places, for example;
     - it has tracks but no usable point; the number of skipped points comes with this reason.
  7. **Characters:** a name in another encoding (an old program's Latin-1, for example) does not stop a file,
     since names are not used. A byte-order mark for UTF-8 is accepted. UTF-16 may be refused.
  8. **Strange files:** a document type or entities in the file never open another file or address and never
     make the memory grow beyond the file's own size by expansion. Deep nesting does not
     crash: the library's namespace reader counts levels in 16 bits, so either a lower limit refuses the file
     or that reader is not used.
- **Tests to add:** each rule of points 2–8, with made-up tracks written in the tests (L6-Q12), never a
  recorded one. Among them: a good file cut off at several places, also just before its last closing tag; each kind
  of damage in point 6; more than 65,535 levels; the size limit exactly and one byte above, without a 100 MB file in the repository; fractions of a second, an
  offset across midnight, 29 February in a leap year and in another year; a file read from the disk, and a
  missing file. The file on the disk is unchanged after the reading.
- **Not in this task:** matching; the interface and its texts; remembering a file (L-Q16); making
  `THIRD-PARTY-NOTICES.txt`, which is done at a release.
- **Rules:** `AGENTS.md` §3, §5 and §7. No existing test is changed. The work is done on Linux, where
  `check.ps1` does not run; the reviewer runs it on GitHub. While working, run
  `cargo fmt --all --check`, `cargo test -p rawstride-map` and
  `cargo clippy -p rawstride-map --all-targets`: an exception from `AGENTS.md` §5 for this chain only
  (owner, 2026-12-23), since the whole workspace does not build on Linux.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 1 of [`plans/l6-chain.md`](../plans/l6-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent, which also read `quick-xml`'s source): it can be done with the named files and `docs/architecture.md`, now named. Written in: the damage `quick-xml` does not report, values in pieces, other namespaces, repeated values, and nesting past 65,535 levels. Waits for the owner: whether `rawstride-map` may be tested and linted on its own on Linux, which `AGENTS.md` §5 forbids (`cargo test -p`, `cargo clippy -p`) |
| 2026-12-23 | Open | The owner decided: `rawstride-map` may be tested and linted on its own on Linux, for this chain only. Written into Rules |
| 2026-12-23 | Ready for review | `read_gpx` in the new `gpx.rs`. Chosen: the library's namespace reader with a limit of 256 levels, deeper is refused as damaged; a track without a usable point is left out of the tracks, its points still counted; a time needs its seconds, and second 60 or an offset over 14 hours is unreadable; an unknown entity directly inside `gpx` is refused too; every start tag's attributes are checked, not only a point's; other control characters are refused like NUL. 25 new tests in `gpx_tests.rs`. `cargo test -p rawstride-map`: `test result: ok. 82 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out` and, for the documentation tests, `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out`. `cargo clippy -p rawstride-map --all-targets`: no warnings. `cargo fmt --all --check` fails on Linux on four `mod jpeg_fixture` paths in other crates, unchanged here, and shows no difference; `cargo fmt -p rawstride-map --check` passes. `check.ps1` was not run (Linux) |
| 2026-12-23 | Done | Review: approved. The code and the tests were read against each point of What. The refusals stricter than point 6 (control characters, `--` in a comment, a misplaced XML declaration, malformed attributes on any element) are files that are not well-formed, so they follow L6-Q4. A NUL byte inside the letters of `<gpx` gives "not a GPX file" instead of "damaged"; the file is refused either way. No file outside the list. No independent code review: one crate, two new files. `check.ps1` on GitHub (Windows, run 51353321976) all OK: 5322 passed, 0 failed, 170 ignored; no code warnings.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 752559b39e6dd9e559e0b272d3d3ea9c27392c88<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: the time and memory for a file near 100 MB are not measured, written into "Taken up when a step is written" for L7 |
