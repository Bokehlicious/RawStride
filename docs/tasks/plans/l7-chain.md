# ADR 0028 L7: the chain

The Match GPX Track window and its writing (ADR 0028 §2.4, the walkthrough §4.15, L7-Q1–L7-Q11 §4.17;
the owner, 2026-12-23). Written by the reviewer, 2026-12-23, the last task's lines first.

**The two parts approved by the owner, 2026-12-23** (L7-Q2, L7-Q3): L7a writes nothing, L7b writes; one
hand check when both are done; the code stays on the branch `l7/match-gpx-track` until then. The owner
works from the phone, so `check.ps1` runs on GitHub on that branch. No task number is given until the
task before it is Done (`reviewing.md` §6 point 5).

**Chain review:** not done. L7b writes files through the metadata worker while the user works, so the
chain is read whole before the first task's file is written (`reviewing.md` §7 point 2).

Built on (read in the code, 2026-12-23): `read_gpx` and `TrackMatcher` (`rawstride-map`); the position
batch of Set Position for Marked (`start_position_batch`, `metadata.rs`) and its write, which checks
again on the file whether the image has another position; the reading of positions
(`request_positions`); the map's drawing (`map_draw.rs`) and its tiles; the window of Adjust Capture
Time… (`draw_capture_window`), which already waits for capture times; the computer's zone at a given
time (`local_offset_seconds`, `tasks.rs`).

**Found in the code:** the capture time the tabs keep (`CaptureTime`, `sort.rs`) has neither the time
zone nor the fraction of a second, which the matching needs (L6-Q7). The position batch has no Stop;
only the import has one.

## Part L7a: the window, nothing is written

1. **What the images hold.** The user notices nothing. For the chosen images: the capture time in use
   (ADR 0020: XMP before Exif) with its fraction and its own zone, and whether the image has a position,
   the camera's included; or that it could not be read.
   - The same answer in a folder tab and a catalog tab.
   - A zone is never made up: without one the image has none.
   - An image that could not be read is never taken as one without a position.
2. **The window's calculation**, without drawing. From the files, the images and the choices: which
   image gets which position, and every count the window shows (L7-Q4–L7-Q9, L7-Q11).
   - The GPX files are read away from the interface's thread; time and memory for a file near the
     100 MB limit are measured (T675, L6-Q10).
   - The same file added twice counts once. A file can be taken away again.
   - The number on the button is the number of images that would be written.
3. **The window.** Edit ▸ Match GPX Track…; the files, the images, the zone, the clock, the longest gap,
   the two boxes, the map with the track and the images, the counts. The write button is there but
   greyed until L7b.
   - The map moves and the counts change as the user types, without the window stopping.
   - Closing the window forgets the files (L-Q16) and stops the reading.

## Part L7b: the writing

4. **The write with Stop** (L7-Q10). The button closes the window and starts the batch; Tasks shows the
   progress and Stop.
   - Protects the files: each file is its own safe write. With the box ticked, an image that has got a
     position since the window counted keeps it. A RAW file is never changed. Stop never breaks a write
     that has begun; it only leaves out those not begun.
   - Never two batches at once. Closing the program waits as for the other batches.
   - Altitude is written when the box is ticked and the track has one; an altitude that belonged to a
     replaced position is never kept (L5-Q7).
5. **Afterwards** (L7-Q1). A summary with written, failed and not reached, and Mark Written Images.
   - Exactly the images written are marked, never one that was left as it was, since Remove Position
     acts on the marked ones.
   - It is right also when the tab has been changed, filtered or reloaded meanwhile.

Then the owner's hand check of both parts, after the walkthrough (§4.15).
