# T547. Writing and removing the position — Open

- **Why:** ADR 0028 L1, the chain T546 → … → T552. ADR 0007 §6.7 (revision 37, L1-Q2, L1-Q4):
  when the user changes the position it is written both in the first entry of Location Created
  and in `exif:GPS*` of the XMP (the sidecar for a manufacturer RAW), so the two are equal; the
  Exif GPS tags in the file are never written. Emptying it removes it from both; the camera's
  position then shows again at the next read. Tried with ExifTool 13.68 on copies (2026-12-13):
  `exif:GPS*` can be written and removed in JPEG and DNG and in an `.xmp`, the camera's GPS tags
  are left as they were, and a second removal reports "unchanged".
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/edit.rs`,
  `crates/rawstride-metadata/src/value.rs`, `crates/rawstride-metadata/src/write_plan.rs`,
  `crates/rawstride-metadata/src/verify.rs` (a test only),
  `crates/rawstride-metadata/tests/edits.rs`, `crates/rawstride-metadata/tests/write_plan.rs`,
  `crates/rawstride-metadata/tests/safe_write.rs`, `crates/rawstride/src/editor.rs` (one match
  arm, point 5), `docs/test-inventory.md`.
- **Model:** Opus — the safe write in `rawstride-metadata`.
- **What:** (find functions by name; line numbers move)
  1. **A new edit (`edit.rs`).** `Edit` gets
     `Position { position: Option<PositionEdit>, keep_other: bool }`, and a public type
     `PositionEdit { latitude: String, longitude: String, altitude: Option<String> }` in T546's
     forms (plain signed decimal texts; altitude in signed metres), deriving `Debug`, `Clone`,
     `PartialEq` and `Eq` as `Edit` does, and living in `edit.rs` beside `Edit` (reached as
     `rawstride_metadata::edit::PositionEdit`, as `Edit` is). `apply_edit` handles it in a
     branch of its own that returns early, as **Entries** and **Locations** do, and refuses texts
     that are not such numbers or are out of range with an `EditError` (the window checks first,
     T549; this is the last guard).
  2. **Setting (`position: Some(p)`).**
     - With `keep_other` and a current position (T546's `Metadata::position()`, any source)
       that is not the same position as `p` (T546's `same_position`): no change. Used by T552.
     - When the current position has source `Xmp`, its three texts equal `p`'s and the first
       entry of Location Created has the same values: no change.
     - Otherwise the first entry of Location Created gets `p`: latitude, longitude, and the
       altitude as `GPSAltitude` (the amount, never negative) and `GPSAltitudeRef` (0 above, 1
       below sea level); without an altitude both altitude fields are removed. An absent or empty
       Location Created gets one entry. The entry's fields are sorted
       (`template::sort_fields`), the property is set with `set_if_changed` (an `Open` conflict
       on it is then decided, as by a **Set**), and `Metadata` records the pending position
       change (a new field with a getter, see point 4).
  3. **Removing (`position: None`).**
     - When `Metadata::has_xmp_gps()` (T546) is true, the pending change records the removal of
       `exif:GPS*`, whatever the position's source: so unusable tags can be removed too.
     - With source `Xmp` or `LocationCreated`, the four position fields are also taken out of
       the first entry of Location Created; an entry left with no field is dropped, and an empty
       list clears the property by the rule of **Clear**.
     - With no position or source `Camera`, Location Created is not touched (L1-Q4: the camera's
       position is not in XMP), and without `has_xmp_gps()` the edit is no change at all.
  4. **The plan (`value.rs`, `write_plan.rs`).** `plan` must not return an empty plan when only
     the pending position change is there. The position args count as an XMP value write
     (`writes_xmp_value`), and a plan whose only change is the position does exactly what a plan
     whose only change is one XMP-only property of the table does today (the same conflict
     notices, IIM handling and checksum rule); write a test that compares the two on a JPEG with
     IIM. With a position set, the args are
     `-XMP-exif:GPSLatitude=<lat>`, `-XMP-exif:GPSLongitude=<lon>` (signed decimal degrees,
     which ExifTool turns into XMP's own form), and with an altitude
     `-XMP-exif:GPSAltitude=<amount>` and `-XMP-exif:GPSAltitudeRef#=<0|1>`, without one
     `-XMP-exif:GPSAltitude=` and `-XMP-exif:GPSAltitudeRef=`. `#=` is required for the reference:
     with `=` ExifTool 13.68 writes 1 as 0 and says nothing (T544); a negative amount loses its
     sign silently, so the amount is always written without one. A removal is the four
     `-XMP-exif:GPS…=`. The same args serve a sidecar. No arg ever names the file's Exif GPS
     (`GPS:` or `EXIF:` groups). Location Created is written by its existing args.
  5. **The camera's position is not written by a place edit.** `apply_locations` (T544's
     `Edit::Locations`) puts back the image's own position only when `Metadata::position()` has
     source `Xmp` or `LocationCreated`; with source `Camera` the new entries get no position
     (it is read again from the camera, L1-Q4). Its test with a camera-filled first entry
     changes with this; say so in the report. The two comments of `write_plan.rs` that say "GPS
     are never written" (the module comment, and the comment that names OffsetTimeOriginal and
     ImageUniqueID further down) say that the file's Exif GPS tags are never written and
     `exif:GPS*` in XMP is, for a position. (ADR 0028 L1-Q13.)
  6. **Variables (`fill_edits`) and the other matches on `Edit`** pass `Edit::Position` through
     unchanged. The exhaustive match in `crates/rawstride/src/editor.rs` (the `has` closure of
     `BatchEdits::lists`) gets an arm that counts `Edit::Position` as no list (`false`); T552
     decides how the confirmation names it. The module comment of `edit.rs` gets a paragraph on
     **Position**.
  7. **Verification (`verify.rs`).** `Allowed::from_plan` should already accept
     `-XMP-exif:GPSAltitudeRef#=1` (it strips `#`); add a test that it does, and that a changed
     `GPS:GPSLatitude` is still refused with these args.
- **Tests to add:**
  - `src/edit.rs` tests (no ExifTool): set on an image without Location Created, with a city,
    with a conflict; the same position again is no change; `keep_other` with another position
    (camera's too), the same within 0.0001° (written, made equal), and none; a place edit
    (`Edit::Locations`) with source `Camera` adds no position; remove with source `Xmp`,
    `LocationCreated` and `Camera`, and with only unusable `exif:GPS*`; an entry left empty is
    dropped, an empty list cleared; a bad text is an `EditError`.
  - `tests/write_plan.rs`: the args for set with and without altitude, below sea level, and
    removal; a plan with only the position is not empty and matches point 4's comparison; no arg
    names a `GPS:` or `EXIF:` tag.
  - `tests/edits.rs` (with ExifTool, through `write_edits_safely`, as that file's tests run):
    the small JPEG, the tiny TIFF and the fake ARW's sidecar (none there first, so one is made),
    each first given a camera position with the file's `write` helper (`-GPS:GPSLatitude=` …, as
    the file already does for the JPEG and TIFF; the ARW's camera GPS cannot be written, so for it
    only the sidecar is checked). Write a southern and western position with an altitude below
    sea level, read back through the normal read: the first entry of Location Created and
    `exif:GPS*` agree within 1e-9° (59.32932345678901 was read back as 59.3293234568333), the
    altitude reference is 1, `position()` has source `Xmp`, and every `GPS:` tag of the file is
    as before. Then remove: `exif:GPS*` is gone and the camera's position is read again. Remove a
    second time: no write.
  - `tests/safe_write.rs`, ignored with `PW_TESTDATA` (beside `every_real_dng_is_written_safely`):
    the same write and removal on a copy of each real DNG.
- **Not in this task:** the window (T550); Apply to All Marked (T552); the other `exif:GPS*` tags
  another program may have written (`GPSTimeStamp`, `GPSImgDirection` …) are left as they are;
  that goes to `known-limits.md` at Done.
- **Rules:** `AGENTS.md`; `README.md`. This task changes the safe write's crate: run the ignored
  tests of `rawstride-metadata` as `docs/TESTING.md` says and log them (`README.md` rule 9).
- **Done when:** `.\tools\check.ps1` is all OK, the ignored tests of `rawstride-metadata` pass
  with `PW_TESTDATA` set, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T546) |
| 2026-12-13 | Blocked | Cold read: `editor.rs`'s exhaustive match and `tests/write_plan.rs` added, `lib.rs` dropped (`Edit` is reached through `edit`); the position-only plan defined as an XMP-only change; unusable `exif:GPS*` can be removed; the "restore" sentence dropped (only `restore` per property exists, for qualified lists); the tests placed by the fixtures that exist (no built-in DNG; the ARW has no camera GPS); `same_position` from T546 |
| 2026-12-13 | Open | T546 is done; the cold read and the chain review (T546's log) are done |
