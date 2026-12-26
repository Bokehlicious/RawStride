# T678. L7: what the Match GPX Track window calculates — Done

- **Why:** ADR 0028 L7 (§2.4, §4.17), task 2 of [`plans/l7-chain.md`](../plans/l7-chain.md). The window must
  say which image gets which position, and how many get none and why, before anything is written. The user
  notices nothing yet: the window is the next task.
- **Crates:** `rawstride`. **Files:** new modules in `src/` (the state and its reading of files; the
  computer's time zone in one of its own), `src/lib.rs`, `Cargo.toml` (only the feature `Win32_System_Time`
  of `windows-sys`, L7-Q16), `tools/check.ps1` (only the names of the measuring tests in the list its
  `-Ignored` run skips), `docs/test-inventory.md`.
- **What:** the window's state without drawing. The shell gives it the images, the files and the choices;
  it gives back everything the window and later the write need.
  1. **The files.** GPX files are added and taken away. Each is read, and the tracks of all of them prepared,
     away from the interface's thread, and only when the files change. For each file: being read; its error
     (`GpxError`), while the other files are still used (L7-Q8); or its tracks (3b draws them), their number, the
     earliest and latest time (points are not always in time order) and the number of skipped points.
     - The same file added again, also with other letter case, counts once.
     - Tracks are prepared in the order the files were added, whichever is read first: the order decides
       between two that are equally near (L6-Q2).
     - **From any change of the files until the tracks of exactly the present files are prepared, the state
       says that it is calculating and gives no image as one to be written.** A file with an error does not
       hold this up.
     - A late answer, from a file taken away or a window closed, is thrown away. A file taken away and added
       again is read again. Closing never waits for a file being read: the thread is not joined.
  2. **The images.** Two lists, the marked and all shown, fixed from the start; first the marked if there are
     any, otherwise all, and the choice can be changed (L7-Q4). Each image has the tab's path and its absolute
     path; answers are matched on the absolute one, and one given twice counts once. The shell says of each
     whether it can be written, or that it is on a disk not connected, is missing from its disk, or is a file
     that Set Position for Marked skips (a type without metadata support, an export the tab knows). What the
     others hold comes in parts from T677's read. The shell can say that the read ended, or could not start:
     images without an answer then count as could not be read.
  3. **The zone** (L7-Q5, L7-Q14). The image's own zone first. Without one: the zone chosen, otherwise the
     computer's as on **that image's own local date and time**, with the rules of that year. A zone that
     cannot be understood, or is more than 14 hours from UTC, gives no position, and no other zone is used
     for it; a chosen zone that is impossible concerns only the images without their own.
     - `TrackMatcher` takes an unknown zone as the run's, and refuses the whole run when that one is
       impossible. So the state gives it each image's zone, and never lets one that cannot be understood
       pass as none.
     - Windows answers with `TzSpecificLocalTimeToSystemTimeEx`; the form without `Ex` differs in the hour a
       change skips. `local_offset_seconds` (`tasks.rs`) is not used: it gives today's zone, and 0 when it fails.
     - The computer's zone cannot be had for the image's date: no position, counted as an impossible time
       zone; never UTC or today's zone in its place (L7-Q18).
     - In the hour that a clock change repeats, summer time is used, and in the hour it skips, winter time, as
       Windows does. The result says how many of the images to be written got the computer's zone in such an
       hour (L7-Q19).
  4. **The other choices:** the longest gap (five minutes from the start); the box that leaves images that have
     a position as they are, ticked from the start (L7-Q7); whether the altitude is written. The clock's
     error is always 0 (L7-Q6). An altitude the write refuses (beyond 100,000 m either way) counts as none;
     its image still gets its position.
  5. **The result.** Every image of the chosen list is in exactly one group, the first that fits: not
     connected; missing; skipped; not read yet; could not be read; has a position and is left (box ticked); no
     capture time; impossible time zone; no track to match with (no usable file, or still calculating); too long
     a gap or outside the tracks, as the matcher says; to be written. For each to be written: both paths, the
     position, the altitude, and whether it replaces a position; and the number that do.
     - The camera's position counts as one the image has, and so does one that is there but cannot be used.
     - An image that could not be read is never to be written, whatever the box says.
     - The result also gives the choices it was made with, how many of the chosen list are read, and how many of
       them have a capture time but no zone of their own (one not understood does not count there).
  6. **Speed:** changing a choice gives the new result without reading a file, preparing the tracks or asking
     Windows for the same image again. Measure, in release, and write in the log: reading and preparing a file near
     the 100 MB limit (made by the test, not kept in the repository), its peak memory on Linux (`VmHWM`), and a
     changed gap for 10,000 and 500,000 images with that file. These tests are ignored by default.
- **Tests to add:** each group and each rule of 5, one image in each and the sum equal to the list; the order of
  the groups for an image that fits several; the box and the number replaced; the lists switched; no image to be
  written between a change of the files and the new tracks; two equally near tracks with the second file read
  first; the zone from the image, chosen, and the computer's; not understood beside a chosen zone; 14 hours and
  one minute more, the image's and the chosen; summer and winter dates in the same run, with the rules given by
  the test; on Windows, the zone W. Europe Standard Time given by the test (GitHub's computer may be on UTC): a
  summer and a winter date, the repeated and the skipped hour, and two years that change on different dates; an
  altitude at and over the limit; a damaged file beside a good one; the same file twice; a file taken away while
  it is read; closed while a file is read; results that come in parts; a read that ends early or never starts; no zone from the computer; the number in a repeated and a skipped hour,
  none for an image with its own or a chosen zone.
  Tests with the thread follow `docs/TESTING.md` §4.8.
- **Not in this task:** the window, its texts and the map (tasks 3a and 3b); asking the metadata worker or
  `main.rs`; writing; remembering a file (L-Q16).
- **Rules:** nothing is written to any file. No path or position in a log or an error text beyond the file's
  own name. No new dependency. The new modules use only std, `rawstride-map`, `rawstride-metadata`
  and `windows-sys`, so that their tests can also be run on Linux, where the program's crate does not build, from a
  crate outside the repository; the exception from `AGENTS.md` §5 holds for L7's chain (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 2 of [`plans/l7-chain.md`](../plans/l7-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked it in the code): not ready. Written in: nothing to be written while tracks are prepared; the order of the files; a group for no track; an impossible chosen zone no longer stops every image; the end of the metadata read; both paths; Windows' function and its test; `check.ps1`; what 3a, 3b and 4 need. Two questions for the owner: a date for which Windows gives no zone, and the hour that a clock change repeats |
| 2026-12-23 | Open | The owner approved both proposals: L7-Q18 and L7-Q19 (ADR 0028 §4.17) |
| 2026-12-23 | Ready for review | **Made:** `match_gpx.rs` (the state), `match_gpx_files.rs` (reading and preparing), `computer_zone.rs`; two names in `check.ps1`. `Cargo.lock` is unchanged. **Choices:** (1) Each adding of a file has its own number, and the prepared tracks carry the numbers they were made from; they are used only while those are exactly the usable files present and none is being read. (2) One thread per file, at most three at a time; one taken away does not count, so a file that hangs holds up nothing else. One more thread prepares the tracks. None is joined. (3) Every image goes to the matcher with a zone, so the matcher never uses the run's. The chosen zone can also be "not understood", which gives no position. (4) The computer's zone is asked for when an image's metadata comes, once, and only for a time without a zone. (5) An hour repeated or skipped is found with Windows' conversion back to local time and the offsets one day before and after; the zone itself is always the answer of `TzSpecificLocalTimeToSystemTimeEx`, whose documentation states summer time in the repeated hour and winter time in the skipped one. (6) An image given twice with different answers about whether it can be written is not written. (7) Images are told apart by the exact absolute path; GPX files also regardless of letter case. (8) "Read" counts the images with an answer, also a failed one. (9) The Windows tests find their zones by key name with `EnumDynamicTimeZoneInformation`; Eastern Standard Time 2006 and 2007 is added, since its rules changed between those years. **Measured** (Linux, 4 cores, release, made-up file of 99,999,935 bytes with 1,042,751 points): read in 1.55 s, tracks ready after 1.58 s, `VmHWM` 149,872 kB (3,148 kB before). A changed gap: 10,000 images 10–11 ms; 500,000 images 443–465 ms with times in mixed order, 95–97 ms in time order (a temporary change of the test). It runs on the thread that asks for the result. **Run:** from a crate outside the repository, `cargo test`: 32 passed, 0 failed, 2 ignored, and the same in 60 runs in a row; `cargo test --release -- --ignored --nocapture --test-threads=1` with each measurement's name: passed; `cargo clippy --all-targets`: no warning. In the repository, clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. 15 rules broken one at a time (old tracks, a late answer, the files' order, the zones, the box, the altitude, the clock change and others): each made at least one test fail; restored. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the five Windows tests of `computer_zone.rs`, which are only type-checked; the time Windows takes to answer for many images. The count in `test-inventory.md` is from the source, not from a Windows run |
| 2026-12-23 | Done | Review: approved. The three modules were read whole, and the tests that protect positions against each point of What; the tests were run again on Linux. No independent code review: one crate, three new files, nothing written to a file. `check.ps1` on GitHub (Windows, run 51398089356) all OK: 5403 passed, 0 failed, 172 ignored, the five Windows zone tests among them; no code warnings.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 19bf7bcd50cfadb2b232ae870c18f29224c5d719<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: the pause of up to half a second with 500,000 images is accepted: the owner's files are at most a day long with a few thousand images (owner, 2026-12-23; noted in the chain, 3a) |
