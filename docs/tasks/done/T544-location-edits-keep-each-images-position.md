# T544. An edit of Location Created leaves each image's own position alone — Done

- **Why:** found by the reviewer in the code when ADR 0028 L1 was prepared (owner's go, 2026-12-12,
  ADR 0028 §4.1); not tried on files. The metadata window shows seven sub-fields of Location
  Created and keeps the others, among them the coordinates, hidden in the entry. Two commands
  carry the hidden coordinates of one image to others without saying so:
  (a) "Apply to All Marked" sends a changed Location Created as a whole list (`batch_lists`), so
  changing the city gives every marked image the window's image's coordinates;
  (b) "Copy All Fields" and "Paste All Fields" (`copy_shown`, `paste_shown`) replace the whole
  entries, so the pasted image gets the copied image's coordinates.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `crates/rawstride-metadata/src/edit.rs`,
  `crates/rawstride-metadata/tests/edits.rs`, `crates/rawstride/src/editor.rs`,
  `crates/rawstride-metadata/src/write_plan.rs` (point 6), `docs/test-inventory.md`.
- **Model:** Opus — two crates, and the edits go through the safe write in `rawstride-metadata`.
- **What:** (find functions by name; line numbers move). "The position" below is the four
  sub-fields `exif:GPSAltitude`, `exif:GPSAltitudeRef`, `exif:GPSLongitude` and `exif:GPSLatitude`.
  1. **A new edit (`edit.rs`).** `Edit` gets the variant
     `Locations { entries: Vec<StructValue> }`: it sets Location Created
     (`Iptc4xmpExt:LocationCreated`) to `entries` and keeps the image's own position.
     `apply_edit` handles it in a function of its own:
     - the position sub-fields are taken out of every entry of `entries`, and an entry left with
       no field is dropped;
     - **the same places:** when the result equals the image's current entries treated the same
       way (each entry's fields compared in the order of the structure), the list is left as it
       is, with every position in it; an `Open` conflict is then decided with the current value;
     - otherwise the image's own position is the position sub-fields of the **first** entry of its
       current Location Created, which the read has already filled from the camera's Exif GPS when
       it had none (ADR 0007 §6.7; not when Location Created was refused, and then there is no
       position to keep). If there are any, they are put in the first entry of the new list, or
       in an entry of their own when the list is empty;
     - the fields of every entry are sorted in the order of the structure
       (`template::sort_fields`);
     - an empty result, or `ValueError::Empty` from `set_if_changed`, clears the property by the
       rule of **Clear**; any other is set with `set_if_changed`, so an `Open` conflict is decided
       as by a **Set**.

     The four ids stand in one place in the crate (today private constants in `reconcile.rs`;
     `edit.rs` may have its own list if `reconcile.rs` is not to change). `edit.rs` gets public
     functions that (a) take the position out of a list of entries and drop an entry left with no
     field, keeping the order of the entries and of their fields, (b) put a position into the
     first entry of a list (that entry then sorted), and (c) compare two lists without their
     positions; point 4 uses them, and T545 uses (a).
  2. **Variables (`fill_edits`).** First the position is taken out of the edit's entries, and an
     entry left with no field is dropped. If nothing is left **before** filling, the edit is kept
     with no entries: the list was emptied. Otherwise the entries are filled and cleaned by the
     rules of a **Set** of a list of structures, and when they have no content **after** filling,
     the edit is left out. (Without this order an entry with a city that fills to nothing and a
     position would empty the city of the other images.) `entries_left_alone` is not affected.
     The module comment gets a paragraph on **Locations**.
  3. **Apply to All Marked (`editor.rs`).** In `batch_lists` an edit of Location Created goes into
     `others` as `Edit::Locations`: with the entries of the `Set`, or with none for the `Clear`.
     `this_image` is unchanged. Every other list is sent as today. `BatchEdits::lists` counts an
     `Edit::Locations` as Location Created: as changed when an entry has a sub-field other than
     the position, else as emptied. The confirmation's texts do not change.
  4. **Copy and paste (`editor.rs`).** `copy_shown` leaves the position out of the copied entries of
     Location Created; an entry left with no field is dropped, and a list left with no entry is
     left out, so `CopiedFields::count` does not count it. `paste_shown`, for Location Created:
     - when the copied entries equal the target's unsaved entries without their positions, the
       target's list is left as it is;
     - otherwise the position of the first entry of the list's **start** value (`list_start`: the
       chosen conflict value's entries, else those read; not the unsaved entries, which the user
       may have removed) is put into the first pasted entry before the entries are made with
       `ListEntry::pasted`. When there is no such position the entries are pasted as copied, not
       sorted.

     Every other list is pasted as today.
  5. The comments that say the whole list is replaced (`BatchEdits::others`, `batch_lists`,
     `CopiedFields`, `copy_shown`, `paste_shown`) say the new rule for Location Created.
  6. **The altitude reference (`write_plan.rs`, added after the review, 2026-12-13).** `xmp_args`
     writes every property of the kind `ValueKind::Struct("Location")` with `#=`: Location Shown as
     well as Location Created, chosen by the kind and not by the tag's name. With `=` ExifTool 13.68
     writes `GPSAltitudeRef=1` (below sea level) as 0 (above) and reports nothing. Clearing
     (`-<tag>=`) and every other structure are unchanged. The function's comment says so.
- **Tests to add:**
  - `edit.rs`, beside the **Entries** tests: an image with a city and a position given another city
    keeps its position; an image without a position gets none, also when `entries` holds one; an
    image without Location Created gets the entries; `entries` empty leaves an entry with only
    the position, and clears the property when there is no position; the
    same places with a position in the second entry are no change and keep it; an `Open` conflict is decided; a variable in an entry is filled, and
    entries with nothing left after filling are no change, also when the entry holds a position.
  - `tests/edits.rs`, on disposable files as the tests there: two JPEGs with different Exif GPS
    positions given the same `Edit::Locations` with a city each have the city and their own
    coordinates in Location Created after the write (compared with a tolerance, as in
    `tests/read.rs`), and their Exif GPS tags are unchanged.
  - `editor.rs`: the batch of a form whose Location Created has a position and a changed city
    gives the window's image its position in a `Set` and the others an `Edit::Locations`; the
    list emptied gives the others an `Edit::Locations` without entries and the confirmation names
    it as emptied; Location Shown is still sent as a `Set`. A copy with a position pasted into an
    image with another position keeps the target's; pasted into an image without one adds none; a
    Location Created with only a position is not copied and not counted; a copy pasted into the
    same form gives no edits, also with a position in the second entry; a paste after every
    entry was removed keeps the position that was read.
  - Point 6: in `write_plan.rs`, the arguments of a Location Shown with a position use `#=`; in
    `tests/edits.rs`, a disposable JPEG whose Location Shown has a city, coordinates, an altitude
    and the altitude reference 1 (written with `#=`) is given another city by an `Edit::Set` of the
    whole list with the same position, and still has the altitude and the reference 1 after the
    write.
  - `apply_to_all_marked_replaces_a_changed_list_and_empties_an_emptied_one` asserts that `others`
    equals `this_image`. Its Location Created edit in `others` becomes the `Edit::Locations`, and
    its comment follows; nothing else in it changes.
- **Not in this task:** showing or editing a position (ADR 0028 L1); "Copy from Location Created",
  which copies the hidden position into Location Shown of the same image, from where it can
  follow Location Shown to other images (T545); which images get Location Shown's coordinates,
  which are a part of the place that is shown (point 6 only writes them correctly); a position already written to other images by this fault.
- **Rules:** `docs/tasks/README.md`. No new dependency, no new text for the user. A file outside the
  list that does not compile without an arm for the new variant: stop and say which.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Open | Added. Cold read (a fresh agent, by reading only): the fault is real in the code and no other file needs the new variant. Changed after it: the position is taken out before the variables are filled (point 2, otherwise a city could be emptied on other images); the same places leave the list alone, so a position in a later entry is not lost; a paste takes the position from the start value; sorting, `ValueError::Empty` and a refused Location Created said; tests for these |
| 2026-12-13 | Ready for review | Location Created edits keep the target image's position in batch writes and copy and paste. The owner approved including `write_plan.rs` to preserve the numeric altitude reference during the XMP write. All checks OK, 4253 passed, 140 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 09eb1c265f5e45b85249b71d2f2fe63101778a2e<br>Tested state: files 0f560333608f1545f8ff8eadbe05e45bd7af4fd96a407ada087b3ab7f088c422<br>Tested state at end:<br>Tested state: HEAD 09eb1c265f5e45b85249b71d2f2fe63101778a2e<br>Tested state: files 0f560333608f1545f8ff8eadbe05e45bd7af4fd96a407ada087b3ab7f088c422<br>Tested state: unchanged during the run |
| 2026-12-13 | Open | Review: points 1–5 and their tests approved, nothing to change in them; `check.ps1` run by the reviewer on the same tested state, all OK (4253 passed, 0 failed, 140 ignored). `write_plan.rs` was outside the file list but needed: tried with ExifTool 13.68, `=` turns an altitude below sea level into one above. Location Shown has the same, older fault, as only Location Created got `#=`. Sent back for point 6 and its tests only (owner, 2026-12-13). After it: the extra code review (two crates and the safe write) by one fresh agent, approved by the owner the same day |
| 2026-12-13 | Ready for review | Point 6 uses numeric assignment for the Location structure. The write-plan test and the disposable JPEG test verify that Location Shown keeps its altitude reference of 1 after a city edit. All checks OK, 4255 passed, 140 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 09eb1c265f5e45b85249b71d2f2fe63101778a2e<br>Tested state: files 1f60c79b4d766da0bcb8c565defcaf477a458565c27972e1b6e6652ba550ad90<br>Tested state at end:<br>Tested state: HEAD 09eb1c265f5e45b85249b71d2f2fe63101778a2e<br>Tested state: files 1f60c79b4d766da0bcb8c565defcaf477a458565c27972e1b6e6652ba550ad90<br>Tested state: unchanged during the run |
| 2026-12-13 | Done | Point 6 reviewed and approved. The extra code review (one fresh agent, read-only) found no fault in points 1–6; it also compared `=` and `#=` for the Location sub-fields with ExifTool 13.68, and only the altitude reference differs. The reviewer corrected two slips in `tests/edits.rs`: a comment that had ended up over the wrong test, and the two-JPEG test's missing `s.remove()`. The reviewer's `.\tools\check.ps1` after them: all OK, no clippy warnings. Left: a position in a later entry is lost when the places differ (`known-limits.md`, Metadata and the safe write). The rule is in ADR 0017 U11a-Q5. No hand check: the window does not show the position, and tests on files cover it |
