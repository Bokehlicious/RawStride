# ADR 0028 L6: the chain

Reading a GPX file and matching images to it (ADR 0028 §2.4, §4.15, §4.16; the owner, 2026-12-23).
Calculation only: the user notices nothing until L7, nothing is written to an image, and there is no
hand check. Written by the reviewer, 2026-12-23, the last task's lines first.

**The split in two approved by the owner, 2026-12-23,** with L6-Q13. The owner works from the phone
for some days, so for this chain also (owner, 2026-12-23): each task is done by an agent of its own;
the work is committed and pushed to a branch of its own before `check.ps1`, which runs on GitHub on
that branch; `feature/gui-workspace` is not moved before the owner says so. While working on Linux,
`rawstride-map` may be tested and linted on its own (`-p`), an exception from `AGENTS.md` §5 for this
chain only.

No chain review: both tasks are plain calculation in one crate. No threads, nothing running while the
user works, and no file written (`reviewing.md` §7 point 2).

Built on (read in the code, 2026-12-23): `rawstride-map`'s `LatLon` (`projection.rs`). The crate had no
dependencies before T675 and is used by `rawstride` only.

## The tasks

1. **Reading a GPX file** (T675, done; `rawstride-map`). From one file: its recorded tracks, each with its
   points in UTC time with position and altitude, and how many points were skipped; or the reason the
   file is refused (L6-Q1, L6-Q3–L6-Q6, L6-Q10–L6-Q12).

   Protects the files: the GPX file is opened for reading only. A damaged file is never used in part.
2. **Matching images to tracks** (T676, done; `rawstride-map`). From the tracks of one
   or more files, the images' capture times, the chosen zone, the clock's error and the longest gap: for
   each image a position with or without altitude, or why it has none (outside the track, in a gap too
   long, no capture time, an impossible time zone). L6-Q2, L6-Q3, L6-Q6–L6-Q9, L6-Q13, L6-Q14.
   - An image's own zone goes before the chosen one; the clock's error is added to both (L6-Q8).
   - Two tracks: only those that can give the image a position are compared (L6-Q13).
   - The gap's limit is exact: a gap of exactly the limit counts, one above it does not. An image at
     the very time of a point gets that point's position, whatever the gaps beside it.
   - Points out of time order, and several points at the same time, give a definite answer and no
     division by zero.
   - Two points on either side of the 180th meridian: the image is placed the short way.
   - Quick for a whole folder against a long track: the search does not go through every point for
     every image.
   - One result per image, in the images' order, so that L7 can count them.

   Protects the files: a position is never guessed. Where a rule does not give one, there is none.
