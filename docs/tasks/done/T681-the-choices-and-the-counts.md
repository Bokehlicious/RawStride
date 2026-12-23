# T681. L7: the choices and the counts in the Match GPX Track window — Done

- **Why:** ADR 0028 L7 (§2.4, §4.15, §4.17: L7-Q5, L7-Q7, L7-Q9, L7-Q14, L7-Q18, L7-Q19, L7-Q24, L7-Q27–L7-Q29), task 3a-2b of
  [`plans/l7-chain.md`](../plans/l7-chain.md): the user sees how many images get a position and why the others do not,
  and can change the zone, the longest gap and the two boxes. Nothing is written.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_window.rs`, `src/match_gpx_text.rs`, `src/match_gpx.rs`,
  `src/lib.rs`, `src/main.rs` (tests; the program's code only if the window needs it); `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Looks like:** the window as T680 made it, and the zone row of Adjust Capture Time… (`draw_capture_inputs` in
  `main.rs`): label, `with_field_border`, `button_row`, hint and error beside the field;
  for the gap the row of Map cache size in `main.rs` (label, `with_field_border`, `DragValue`, `suffix`).
- **What:** from the top: T680's files, the choice of images with "Reading metadata…", then
  1. **"Time zone for the {n} images without one (empty: this computer's)"** (L7-Q28), only when some image read in the
     chosen list has a capture time but no zone of its own; {n} is their number (`MatchCounts::without_zone`), and for one
     "Time zone for the 1 image without one (empty: this computer's)". `parse_zone`, its hint and its error text. Empty is the computer's
     (`ZoneChoice::Computer`); a text with an error is `NotUnderstood`, never the computer's.
     - A hidden field keeps its text but changes nothing: the choice is then `Computer`.
     - The zone in use also gives the times in the files' rows: a chosen one its own offset, otherwise the computer's
       as on that date; UTC while the text cannot be understood. It is worked out twice in a frame: before the rows, when
       the metadata answers are taken in, and again when the choices are drawn. The counts and the button come from a
       result taken after that, never from the zone the frame began with. If it changed, another frame is asked for.
  2. **"Longest gap in the track"**: a drag value in whole minutes, shown as "5 min", 1 to 1,440, five from the start.
     A typed number counts at once. Outside the range the nearest end is used; an empty or unreadable text keeps the
     last number; the field shows the number in use when it is left.
  3. **Two boxes,** ticked: "Leave images that have a position as they are" and "Include altitude".
  4. **The counts** (L7-Q29), a line each, only when not 0, in this order; for one image "1 image gets", "1 of them has",
     "1 image was taken … check it", "1 image is", "1 image has":
     - "{n} images get a position."; in its place "No track is chosen" or "Calculating…";
     - "{n} of them have a position that is replaced.";
     - "{n} images were taken in the hour of a clock change: check them on the map." (L7-Q19);
     - T679's lines (skipped, unreadable, already with a position), moved here, in today's order;
     - "{n} images are outside the track.", "{n} images are in too long a gap in the track.",
       "{n} images have no capture time.", "{n} images have a time zone that cannot be used."
     - Without a track or while calculating only the reasons that do not depend on one are there; `NoTrack` has no line.
  5. **The button,** before Cancel: "Write {n} Images", "Write 1 Image", and "Write Images" when there is none, when it is
     calculating and until every image of the chosen list has been read (L7-Q27). Greyed always in this task (4b makes it work), and it can never be reached by a key.
  6. **Fixed ids** for the field, the drag value and the boxes, or typing loses the focus when a line comes or goes: each in a
     `fixed_scope` of its own, with nothing before it there that comes and goes (a `DragValue` takes an automatic id). The
     focus at opening is still on Cancel. Escape in a field closes the window (L7-Q24).
  7. **Input from the file dialog's time** (T680) changes none of the new choices either: not the text, the gap or a box. They
     are drawn from copies, kept only when the frame is not from that time. The focus may move, the choices may not.
- **Tests to add,** through the drawing (`reviewing.md` §6): each line with one and several images, and none for 0; the
  zone field shown, hidden by the other choice of images and shown again with its text; an understood, an empty and a
  wrong zone, each with the counts and the rows' times; the gap at both ends, typed 0, 2000 and empty, and one that changes the counts; each box
  both ways; the button's three texts, that it is drawn faded (`text_look`) and that Tab through the window never stops on it; in the
  zone and in the gap, a character before and one after the last metadata answer and a file's answer, and the whole text
  kept; a zone or list changed and the counts right in the same frame; Escape in the field; the window opened again
  with the choices as from the start; with the real readers, images with a capture time and a zone of their own,
  one matched and one outside (tags set as in `write_location`), and their files unchanged. Input from the dialog's
  time, in ways that reach a choice without the rule: on the zone, press and hold, a character in the next frame, release;
  on the gap, press, move sideways, release over several frames; on a box, a click, and a press released later.
- **T679's and T680's tests:** the lists of lines may get the new ones and a new order; no line they check is taken away. The
  helpers `texts`, `answer`, `track` and `gpx_zone` may be changed or get siblings; `gpx_zone` must give a zone at a local
  time too, with the hour of a clock change marked.
- **Not in this task:** the map (3b); writing, Tasks and Stop (4a, 4b); the change log; remembering any choice.
- **Rules:** nothing is written to any image, sidecar, setting or log. No new dependency. Tests that follow threads keep
  to `docs/TESTING.md` §4.8. What can be tested in a library module, so that it also runs on Linux, is. No solution of its
  own for very many images (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` and
  `git status` show only files named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3a-2b of [`plans/l7-chain.md`](../plans/l7-chain.md), with the points of T680's cold read. Waits for its own cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent): ready after corrections. **Written in:** the zone worked out again after the choices, so that no count or button is of the zone before; what the drag value does with typed text; how the ids are fixed; the choices drawn from copies; tests that fail when their rule is broken; the test helpers that may be changed. **For the owner:** (1) "Write Images" without a number until every chosen image is read, or an early click in 4b would write only some of them; (2) the zone's label says what empty means: "Time zone for the {n} images without one (empty: this computer's)", {n} being the images read with a capture time but no zone; (3) the lines and their order: "No track is chosen" or "Calculating…" in the place of "{n} images get a position."; "{n} of them have a position that is replaced."; "{n} images were taken in the hour of a clock change: check them on the map."; T679's lines; "{n} images are outside the track."; "{n} images are in too long a gap in the track."; "{n} images have no capture time."; "{n} images have a time zone that cannot be used."; the gap as "5 min"; the write button before Cancel, as Apply in Adjust Capture Time… |
| 2026-12-23 | Open | The owner approved the three proposals (L7-Q27–L7-Q29). They are written in |
| 2026-12-23 | Ready for review | **Made:** the zone, the gap, the two boxes, the counts and the greyed button in `match_gpx_window.rs`; their texts and the lines' order in `match_gpx_text.rs`; what the zone's text means, the offset of the files' times and the reading of a typed gap in `match_gpx.rs`. `main.rs` has only tests. **Choices:** (1) "nan" and "inf" typed as the gap count as unreadable; egui's own reading takes them for numbers and would use 1,440. A decimal number is cut to whole minutes: 7.9 is 7. (2) While a zone is being typed ("+0"), it is not understood: the error stands beside the field, the images without a zone lose their position and the files' times are in UTC, until the text is whole. (3) The button has its number as soon as no chosen image waits, also before the read reports its end. (4) In a frame from the file dialog's time a box or a field can show the change for that one frame; it is not kept, and another frame is asked for. (5) When a list is chosen that brings the zone's field, the window grows one frame later, so the lowest lines can be missing from that first frame; the button is right in it. (6) The write button and Cancel are drawn in one `fixed_scope`. (7) `match_gpx_not_written_text` is private now; the window takes all lines from one function. (8) `altitudes`, only for tests, shows what "Include altitude" does, since the window does not. **Tests:** 15 in `main.rs`, 4 in `match_gpx.rs`, 4 in `match_gpx_text.rs`. In T679's and T680's lists the line of the tracks' state now stands before the images' lines, and lines about capture times are added; none is taken away. `texts` leaves out the gap, the boxes and the button, and checks that they are in their places. **Run** in the Linux copy, not Windows: `match_gpx_track`: 48 passed, 25 runs in a row; `--bin rawstride`: 646 passed, 60 failed, the same 60 as without L7; `--lib`: 1996 passed, 35 failed, 3 ignored, the same 35 as before; the library modules in the harness: 38 passed, 2 ignored. `only_visible_preview_cores_receive_the_channel_view`, which this task does not touch, failed in one earlier full run and in 16 of 40 runs alone; whether it did so before this task was not measured. 30 rules broken one at a time: 28 made a test fail at once. The zone's fixed id did not, and the typing test got a new row above the field, which then failed. Asking for another frame after a changed zone did not and has no test: egui asks for one itself after every input. All restored. In the repository: clippy for `x86_64-pc-windows-msvc` with the tests: only the expected warning about rc.exe; `cargo fmt --all --check`: clean. **Not run:** `check.ps1`, and so no `Mode`, `PW_TESTDATA` or `Tested state` lines; the window has not been looked at on a screen. The count in `test-inventory.md` is from the source |
| 2026-12-23 | Done | Review: approved. The diff was read whole, the program's code and the 23 tests, against each point of What. An independent code review of the diff (`reviewing.md` §8) found nothing. `check.ps1` on GitHub (Windows, run 51455851045) all OK: 5477 passed, 0 failed, 172 ignored; `only_visible_preview_cores_receive_the_channel_view` passed there.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 1aec1bfb19f366a509e1c71b92fb994cdda96c48<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: nobody has seen the window on a screen; that is in the owner's one hand check of L7 |
