# T676. L6: matching images to GPX tracks — Done

- **Why:** ADR 0028 §2.4 and §4.16 (L6-Q2, L6-Q3, L6-Q6–L6-Q9, L6-Q12–L6-Q14). The second and last of L6's
  tasks; it uses the tracks that T675 reads.
- **The user notices:** nothing yet. L7's dialog shows the results, counts them and writes the positions.
- **What must never happen:** a position that the rules below do not give; a position given to the wrong image;
  a crash on a strange time.
- **Crates:** `rawstride-map`. **Files:** in `crates/rawstride-map/src/`: `lib.rs`, `gpx.rs` (only to share its
  calendar calculation), a new module for the matching and a new test file of its own;
  `docs/architecture.md` (the crate's row); `docs/test-inventory.md`.
- **What:**
  1. **In:** the tracks of one or more files (`GpxTrack`), in the order given; each image's capture time or
     that it has none; and for the whole run the chosen time zone, the clock's error and the longest gap. A
     capture time is a local date and time with an optional fraction of a second and an optional zone of its
     own, in minutes east of UTC. **Out:** one result per image, in the images' order.
  2. **The image's time in UTC:** its own zone when it has one, otherwise the chosen one (L6-Q7). The clock's
     error is added to the camera's time in both cases: a clock 37 seconds slow is +37 (L6-Q8). It can be any
     number of whole seconds, also many hours, and can move the image to another day. A sum too large to count
     gives an image outside every track, never a crash.
  3. **No capture time** (L6-Q9), or a date or time that does not exist (24:00:00 and second 60
     among them, and a year outside 1–9999): no position, with that as the reason.
     **An own zone more than 14 hours from UTC** (L6-Q14): no position, with a reason of its own; the chosen
     zone is not used instead. Exactly 14 hours is allowed. The chosen zone has the same limit, and a run
     with one beyond it is refused as a whole. An image without a capture time has that as its reason,
     whatever its zone.
  4. **The position in one track:** the track's points are taken in time order, also when the file has them in
     another. Of several points at the same time only the first in the file is ever used, also for an image
     beside them. An image at the very time of a point gets that point's position and altitude, whatever the gaps
     beside it. An image between two points gets a
     position in proportion to the time between them (linear in latitude and longitude), if the two are at most
     the longest gap apart: exactly the limit counts, anything above it does not. Segments make no difference
     (L6-Q3). Times are compared with their fractions, without rounding.
  5. **Altitude** is interpolated in the same way when both points have one; otherwise the image gets its
     position without altitude (L6-Q6). A result that is not a finite number is no altitude.
  6. **Several tracks:** points from two tracks are never mixed (L6-Q2). Of the tracks that can give the image a
     position (L6-Q13), the one with the point nearest the image's time, before or after it, is used. When two
     are equally near, the one given first.
  7. **No position** for an image with a usable time, with one of two reasons: the image lies in a gap that is too long, in at least one track;
     or it is outside every track, before its first or after its last point. An image between the end of one
     track and the start of another is outside.
  8. **The 180th meridian:** between 179.9 and −179.9 the image is placed the short way, and a longitude is
     always within ±180.
  9. **Speed:** the tracks are prepared once, and an image is then found without going through every point, so
     that L7 can match again when the user changes the zone, the clock's error or the gap.
- **Tests to add:** each rule of points 2–8, with made-up tracks written in the tests (L6-Q12). Among them: an
  own zone and the chosen one in the same run; a clock's error of both signs, and one that moves an image over
  midnight and over a year's end; the longest gap exactly, and one nanosecond above it; an image just inside and
  just outside each end; an own zone of exactly 14 hours and one minute more, both ways; a track of one point; points out of order and at the same time; two tracks where the
  nearest has too long a gap; the same track given twice; the result's order with images of every kind; no
  tracks and no images. One test compares the matching with a plain search through every point, over many
  made-up times and tracks.
- **Not in this task:** reading capture times or zones from images; which images already have a position (L-Q3);
  the interface, its texts and counts; writing; the offset from a photo of a clock (L-Q14).
- **Rules:** `AGENTS.md` §3, §5 and §7. No existing test is changed and no dependency is added. The work is done
  on Linux, where `check.ps1` does not run; the reviewer runs it on GitHub. While working, run
  `cargo fmt -p rawstride-map --check`, `cargo test -p rawstride-map` and
  `cargo clippy -p rawstride-map --all-targets`: an exception from `AGENTS.md` §5 for this chain only (owner,
  2026-12-23), since the whole workspace does not build on Linux.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files named
  above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 2 of [`plans/l6-chain.md`](../plans/l6-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): it can be done with the named files. Written in: only the first of several points at the same time is ever used; which times do not exist for an image; sums too large to count; an altitude that is not finite. Waits for the owner: an image whose own time zone is impossible, more than 14 hours from UTC (L6-Q7 is about images without a zone) |
| 2026-12-23 | Open | The owner decided: such an image gets no position and is counted separately (L6-Q14, ADR 0028 §4.16). Written into point 3 |
| 2026-12-23 | Ready for review | A new module `matching.rs`: `TrackMatcher::new` sorts each track once and keeps the first of the points at the same time; `match_images` finds each image by binary search and gives one result per image. Chosen: times are counted in whole nanoseconds in 128 bits, so no clock's error overflows; a missing capture time and one that does not exist share one reason (`NoCaptureTime`), which also comes before an impossible zone; the longest gap is a `Duration`. `gpx.rs`: two calendar functions made visible in the crate. 25 new tests in `matching_tests.rs`. `cargo fmt -p rawstride-map --check`: no differences. `cargo test -p rawstride-map`: `test result: ok. 107 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.05s`, and for the documentation tests `test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s`. `cargo clippy -p rawstride-map --all-targets`: no warnings. `check.ps1` was not run (Linux); the reviewer runs it on GitHub |
| 2026-12-23 | Done | Review: approved. The code and the tests were read against each point of What; the comparison with a plain search follows the rules by a way of its own. No file outside the list. No independent code review: one crate, four code files. `check.ps1` on GitHub (Windows, run 51359181104) all OK: 5347 passed, 0 failed, 170 ignored; no code warnings.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 754247b8b2bba4d59d67efb4f5d092bd895ce8ca<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: nothing for a later step; the counts and the texts are L7's |
