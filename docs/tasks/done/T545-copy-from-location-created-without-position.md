# T545. "Copy from Location Created" leaves the coordinates out — Done

- **Why:** the button under Location Shown in the Image copies the whole first entry of Location
  Created, with the coordinates and altitude the window does not show. The camera's position then
  stands as the position of the place in the picture, which IPTC's mapping guideline rules out
  (ADR 0007 §6.1: Location Shown is never mapped from GPS), and it follows Location Shown to other
  images. Decided by the owner 2026-12-12 (ADR 0017 U11a-Q4).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/editor.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, two files, functions and tests named, no design choice left.
- **What:** (find functions by name; line numbers move). "The position" is the four sub-fields
  `exif:GPSAltitude`, `exif:GPSAltitudeRef`, `exif:GPSLongitude` and `exif:GPSLatitude`.
  1. `first_location_created` gives the entries of Location Created as they would be written
     (`list_values`) to the public function T544 made in `rawstride-metadata`'s `edit.rs`, which
     takes the position out and drops an entry left with no field, and returns the first one
     left. The four ids are not written again. An entry with only a position is thus skipped as
     an empty one is.
  2. Nothing else changes: `can_copy_location_created` and `copy_location_created` use that
     function, so the button is disabled when Location Created has nothing but a position. The
     other sub-fields the form does not show (Location Name) are copied as today.
  3. The comments of `first_location_created`, `can_copy_location_created` and
     `copy_location_created` say that the position is left out and that an entry with only a
     position counts as empty.
- **Tests to add,** in `editor.rs` beside
  `copy_from_location_created_adds_an_entry_and_changes_no_other`:
  - an entry with a city, a Location Name and all four position sub-fields (`Value::Number`) gives
    `form.edits()` exactly one `Set` of Location Shown with the city and the name; the shown texts
    alone would not show a hidden position;
  - a first entry with only a position, followed by one with a city: the second is copied;
  - Location Created with only a position: the button cannot be used, and the call adds no
    entry and gives no edit.
- **Not in this task:** coordinates Location Shown already has, in a file or from another program,
  which are kept; coordinates this button has already copied; Apply to All Marked and Copy and
  Paste All Fields (T544).
- **Rules:** `docs/tasks/README.md`. No new dependency, no new text for the user.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added; waits for T544. Cold read (a fresh agent, by reading only): can be done with the named files, no existing test fails, Sonnet is right. Changed after it: T544's function drops empty entries and keeps the order of the fields (said in both tasks), the comments named, the tests compare the edits. T544's function as built is compared with point 1 before this task is opened |
| 2026-12-13 | Open | T544 is done. Its function is `locations_without_position` in `edit.rs` (takes `&[StructValue]`, returns a `Vec<StructValue>`), already imported in `editor.rs`; compared with point 1: it fits as written |
| 2026-12-13 | Ready for review | Implemented T545. `.\tools\check.ps1` passed. Mode: ordinary; PW_TESTDATA: set. Tested state: HEAD ebb29dcbb743712557fdc6d6eefac3781109cf9e; files bb32330eaaf58564754f9fc7fb3c44c6af6a787c7cb13f71debe585165bb865c; unchanged during the run |
| 2026-12-13 | Done | Reviewed: points 1–3 and the three tests as written, nothing to change in the code. The reviewer moved T545's sentence in `docs/test-inventory.md`, which had split T544's text, and brought its total up to 4258. The reviewer's `.\tools\check.ps1` on the agent's tested state, before the document changes: all OK, 4258 passed, 0 failed, 140 ignored, no clippy warnings. The rule is in ADR 0017 U11a-Q4; a line in `CHANGELOG.md`. Nothing left over. No hand check: the window does not show the position, and the tests compare the edits |
