# T681. L7: the choices and the counts in the Match GPX Track window — Blocked

- **Why:** ADR 0028 L7 (§2.4, §4.15, §4.17: L7-Q5, L7-Q7, L7-Q9, L7-Q14, L7-Q18, L7-Q19, L7-Q24), task 3a-2b of
  [`plans/l7-chain.md`](plans/l7-chain.md): the user sees how many images get a position and why the others do not,
  and can change the zone, the longest gap and the two boxes. Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx_text.rs`, `src/match_gpx.rs`,
  `src/lib.rs`, `src/main.rs` (tests; the program's code only if the window needs it); `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Looks like:** the window as T680 made it, and the zone row of Adjust Capture Time… (`draw_capture_inputs` in
  `main.rs`): label, `with_field_border`, `button_row`, hint and error beside the field.
- **What:** from the top: T680's files, the choice of images with "Reading metadata…", then
  1. **"Time zone"** with the number of images it is for, only when some image read in the chosen list has none of its own
     (`MatchCounts::without_zone`). `parse_zone`, its hint and its error text. Empty is the computer's
     (`ZoneChoice::Computer`); a text with an error is `NotUnderstood`, never the computer's.
     - A hidden field keeps its text but changes nothing: the choice is then `Computer`.
     - The zone in use also gives the times in the files' rows: a chosen one its own offset, otherwise the computer's
       as on that date; UTC while the text cannot be understood. It is worked out before the rows are drawn; if it
       changes during a frame, another frame is asked for.
  2. **"Longest gap in the track"**: a drag value in whole minutes, 1 to 1,440, five from the start.
  3. **Two boxes,** ticked: "Leave images that have a position as they are" and "Include altitude".
  4. **The counts,** a line each and only when not 0:
     - the images that get a position (`to_write`), and how many of them replace one (`replaced`);
     - T679's lines (skipped, unreadable, already with a position), moved here;
     - outside the track, too long a gap, no capture time, a time zone that cannot be used (L7-Q9);
     - those of L7-Q19: taken in the hour of a clock change, to be checked on the map.
     - "No track is chosen" and "Calculating…" are here too. Then only the reasons that do not depend on a track are
       counted, and `NoTrack` gets no line.
  5. **The button** beside Cancel: "Write {n} Images", "Write 1 Image", and "Write Images" when there is none or it is
     calculating. Greyed always in this task (4b makes it work), and it can never be reached by a key.
  6. **Fixed ids** for the field, the drag value and the boxes, or typing loses the focus when a line comes or goes. The
     focus at opening is still on Cancel. Escape in a field closes the window (L7-Q24).
  7. **Input from the file dialog's time** (T680) changes none of the new choices either: not the text, the gap or a box.
- **Tests to add,** through the drawing (`reviewing.md` §6): each line with one and several images, and none for 0; the
  zone field shown, hidden by the other choice of images and shown again with its text; an understood, an empty and a
  wrong zone, each with the counts and the rows' times; the gap at both ends and one that changes the counts; each box
  both ways; the button's three texts, and that a click or Enter on it does nothing; typing that goes on
  when the last metadata answer and a file's answer arrive; Escape in the field; input from the dialog's time; the window opened again
  with the choices as from the start; with the real readers, images with a capture time and a zone of their own,
  one matched and one outside, and their files unchanged.
- **T679's and T680's tests:** the lists of lines may get the new ones and a new order; no line they check is taken away.
- **Not in this task:** the map (3b); writing, Tasks and Stop (4a, 4b); the change log; remembering any choice.
- **Rules:** nothing is written to any image, sidecar, setting or log. No new dependency. Tests that follow threads keep
  to `docs/TESTING.md` §4.8. What can be tested in a library module, so that it also runs on Linux, is. No solution of its
  own for very many images (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a-2b of [`plans/l7-chain.md`](plans/l7-chain.md), with the points of T680's cold read. Waits for its own cold read |
