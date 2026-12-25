# T706. H2: what to write, in RawStride's own form — Blocked

- **Why:** ADR 0032 H2, Q-E24, Q-E27, Q-E28, Q-E31, and Q-E33 (proposed below, for the owner); task 3 of `plans/h2-chain.md`. A write plan holds only
  ExifTool's arguments, as text. RawStride's own writer (T692–T695) needs the property and its value. After this task each plan for a sidecar has both.
- **The user notices:** nothing. Nothing uses the values yet; ExifTool writes as before.
- **What must never happen:** the values say something else than the arguments, or lack one of them, without a test or the plan saying so; a detail of
  one place or person is given to another; ExifTool's arguments change.
- **Crates:** `rawstride-metadata`. **Files:** `write_plan.rs`; a new module for the values with its own tests; `edit.rs`; `capture_time.rs`;
  `template_file.rs`, `safe_write.rs` and `verify.rs` only where a `WritePlan` is made; `sidecar_build.rs` and its modules only for visibility;
  `lib.rs` (a line); `docs/architecture.md` and `docs/test-inventory.md` (the crate's row).
- **What:**
  1. **`WritePlan` also holds the sidecar's changes**: for each property its name in the property table and what is to be done, in the engine's own types
     (`NewValue`, or removed), or **why they cannot be given**. In that case the engine is not to be used for this write (Q-E24). A plan for a JPEG, TIFF or
     DNG says that it is not for a sidecar. The arguments, options and notices are the same as before, byte for byte.
  2. **Made at the same place as the argument**, from the same value, in all three makers: `write_plan::plan`, `write_orientation_safely` and
     `write_capture_time_safely`. No argument is read back into a value. A capture time with a Date Created gives the changes of both.
  3. **The values are taken before anything is escaped** for ExifTool (`escape_struct`, `escape_c`) and written in XMP's form:
     - a date as `IptcDate::to_xmp` gives it, also in a structure; the capture time's three (`exif:DateTimeOriginal`, `exif:DateTimeDigitized`,
       `xmp:CreateDate`) from their dates, not from the argument's text;
     - a PLUS code with its prefix, once, whether the value has it or not; `True` and `False` as text; a number as its text;
     - a position as `exif:GPSLatitude` and `exif:GPSLongitude` in degrees and minutes with N, S, E or W, an altitude as a fraction with `exif:GPSAltitudeRef` 0 or 1.
       The same inside a Location. No digit that RawStride has may be lost in the minutes: reading them back gives the same decimal text, or
       differs by less than the last digit ExifTool shows. A position without an altitude removes both altitude properties;
     - a text in languages at the top gives only what `xmp_args` writes; inside a structure all its languages.
  4. **Outside the property table:** `lr:hierarchicalSubject` with the keywords, `xmp:RatingPercent`, `tiff:Orientation`, the four `exif:GPS…`, and point 3's three dates.
  5. **A structure's fields** are all the fields the new value has. A field is given as **kept** when the reading could not understand it (an unreadable
     date, by its path), or when the file has it empty. The reading says which today only for dates; it is to say so for the empty ones too. A
     field the user removed is left out, so it goes.
  6. **Which old entry an entry in a list comes from** (Q-E33). Compared with the values **as read from the file**, before RawStride filled in or replaced
     a position from the GPS tags (`value.rs` keeps those apart). First entries that are equal, in order. Then an entry whose fields that are in
     both are equal, the position's four fields left out of the comparison, with at least one equal field, when only one old and one new entry fit each other.
     Every other entry is new. `from` counts every `rdf:li` in the file, so a list where the reading left out an entry gives "cannot be given".
  7. **Cannot be given,** at least: a property or field without a place in the engine's types; a value that is not of the table's kind; a kept field in an
     entry that is taken as new is not such a case, it goes as today.
- **Edge cases:** no change gives an empty plan in both forms; everything cleared; a value with a line break, `|`, `[`, `\` or a space first; an
  altitude of 0, below the sea, and with many decimals; latitude 0, 90 and 180 for longitude, and minutes that round to 60; a duplicate entry twice in a list; two
  RAW files that share a sidecar (as today).
- **Tests to add:**
  - for every property of the table and every kind of write (rating, label, rotation, capture time, edits, position, template): the arguments and the values name the same properties
    and say the same. The test goes through the arguments, so a new argument without a value fails it. Its own reading of the arguments is in the test only;
  - with ExifTool, in the ordinary run: for each kind of write, the engine's new sidecar from the values and ExifTool's from the arguments read the same in ExifTool.
    What differs is stated exactly;
  - each point of 3 written out in full; the edge cases;
  - point 6: an entry added, removed, moved, given a position, a field added, a text changed, two equal, two that fit the same; unknown details end in the right entry or are gone;
  - a kept unreadable date and a kept empty field, beside a changed one.
- **Tests that change:** those that build a `WritePlan` by hand get the new field. What they expect is the same.
- **Not in this task:** using the values (task 4b); comparing the sidecar before the replace (4a); embedded metadata (H6, H7).
- **Rules:** `AGENTS.md` §3, §4 (clean room: not from ExifTool's source), §5, §7. No new dependency. The branch is `h2/changes-as-values`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## For the owner: Q-E33

Another program may have saved a detail in a place, a person or an artwork that RawStride does not know. When the user changes a text in it, for example the
city, RawStride cannot know whether the place was corrected or replaced by another. **Proposed:** such details stay when something is added or removed, when the entry is
moved, and when the position changes; when a text that was there is changed they go, as they do today. The cost: a corrected spelling also loses them.
The alternative, to let them stay, could give one place the details of another.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Blocked | Written by the reviewer from the chain's list and the code. Waits for the owner's answer to Q-E33 and for its cold read |
