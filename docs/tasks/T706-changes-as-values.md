# T706. H2: what to write, in RawStride's own form — Blocked

- **Why:** ADR 0032 H2, Q-E24, Q-E27, Q-E28, Q-E31, Q-E33; task 3 of `plans/h2-chain.md`. A write plan holds only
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

## Cold read, 2026-12-25: corrections, to be worked into What before it is built

The reviewer has opened the code behind 1, 2, 4, 5 and 7. Where they differ from What above, these hold.

1. **The values as read from the file are not kept** where the plan is made: `Metadata::set` replaces them, and what is shown can come from
   the camera's XMP, the GPS tags or Exif instead of the sidecar. The reading must keep, for each structure and list of structures, the value of the
   **sidecar only**, before the reconciliation, with its empty and unreadable fields for each entry. A property the sidecar lacks has no old entries.
   It is kept in `Metadata`, not in `FileState`. Files: also `read.rs`, `reconcile.rs`, `value.rs`.
2. **Point 6's rule could give one place the details of another** (Lund and Sweden becoming Kiruna and Sweden) and lost them where Q-E33 keeps them (an entry
   with only a position; an item added in a field). The rule instead, with position and empty fields left out of every comparison:
   (a) entries with the same texts are a group; with as many old as new they are paired, equal ones first and then in order; else all its new ones are
   new, but a single old one goes to the first new one. (b) Of the rest, a new entry comes from an old one when every text in both is the same, at least one is, the new one
   has only added or only removed something (fields, items, languages, nested entries), and each fits only the other. (c) An old and a new entry with
   nothing but a position are paired when each is the only one. (d) Every other entry is new. The same rule in the nested lists of a paired entry. A single structure always keeps
   what is unknown in it. Accepted: two entries with equal texts that change positions with each other.
3. **An old entry with only unknown fields** is read as empty and dropped by the editor. It is not one the user removed: it is given with its `from` and no fields, before the entry
   that followed it. It goes when the whole property is cleared.
4. **A field that was not edited is given as kept**, at every depth (the chain asks for it; Q-E27): else untouched coordinates are rewritten.
5. **Empty fields:** an empty text is read; an empty date goes without a trace; an unreadable date is recorded without the entry's number; an empty number or list has the whole property
   refused. The entry's number is kept beside the notice, whose path stays. A refused property cannot be given, except when it is removed.
6. **An unreadable date in an entry whose text is changed** goes, by Q-E33; the chain's list said that it stays.
7. **The default plan says "not for a sidecar"**, so that a plan made by hand never reaches the engine. A RAW plan without changes says "a sidecar, no changes".
8. **Position:** exact decimal arithmetic on the text (degrees times 60), no floats; `-0`, `+5`, `.5` and exponents are accepted input. An altitude is a whole number over a power of ten, both at most
   4,294,967,295, with the most decimals that fit. The edge case "minutes that round to 60" is 59.99999999999999. ExifTool's own form is compared as numbers with a stated tolerance; so in 4b.
9. **PLUS:** only the six properties and fields named in `vocabulary.rs` get the prefix.
10. **Cannot be given:** also an empty item in a list, an empty changed field in a paired entry and a coordinate outside its range. Forbidden characters and languages are left to the engine's refusal.
11. **`template_file.rs` needs no change:** its plan has the values of its own arguments; `AddTo` is outside (H3b). Rotation and capture time make their plans in functions without ExifTool, so that they can be tested.
12. **Tests:** expected values also written out; every plan that can be given is accepted by `new_sidecar`; with ExifTool also an existing sidecar with an entry of only unknown fields before a known one.
    For 4b: the number and the values of the old entries are compared with the engine's before `from` is used.
13. **Proposed split:** first the values for everything but structures the sidecar already has ("cannot be given yet"); then 1–6 above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Blocked | Written by the reviewer from the chain's list and the code. Waits for the owner's answer to Q-E33 and for its cold read |
| 2026-12-25 | Blocked | The owner approved Q-E33 as proposed, and two agents: one for the cold read and one that builds. Waits for the cold read |
| 2026-12-25 | Blocked | Cold read (a fresh agent): not ready to build; its findings are above. The split waits for the owner's yes |
