# T546. The position is read from `exif:GPS*` in XMP first — Done

- **Why:** ADR 0028 L1, the first task of the chain T546 → T547 → T548 → T549 → T550 → T551 →
  T552. ADR 0007 §6.7 (revision 37, ADR 0028 L1-Q3): the position is read from `exif:GPSLatitude`,
  `exif:GPSLongitude`, `exif:GPSAltitude` and `exif:GPSAltitudeRef` at the top level of the
  primary XMP (the sidecar for a manufacturer RAW) first, then from the first entry of Location
  Created, then from the camera's Exif GPS. Today `xmp_values` keeps only the property table's
  properties, so `exif:GPS*` is never read outside the catalog, and the catalog reads in another
  order (XMP, the camera, then the first complete entry of Location Created).
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/value.rs`,
  `crates/rawstride-metadata/src/read.rs`, `crates/rawstride-metadata/src/reconcile.rs`,
  `crates/rawstride-metadata/src/catalog_values.rs`, `crates/rawstride-metadata/src/edit.rs`
  (the position's ids, point 3), `crates/rawstride-metadata/src/filter_values.rs` (its tests'
  `Readings` literal), `crates/rawstride-metadata/src/lib.rs`,
  `crates/rawstride-metadata/tests/catalog_values.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the reading rules of the safe write's crate, and a test the ADR changes.
- **What:** (find functions by name; line numbers move)
  1. **The position (`value.rs`).** A public type `Position` with `latitude: String`,
     `longitude: String` (signed decimal degrees, plain decimal text: no exponent, no `+`),
     `altitude: Option<String>` (signed metres, negative below sea level) and
     `source: PositionSource`; `PositionSource` is `Xmp` (from `exif:GPS*`), `LocationCreated` or
     `Camera`. Texts, not `f64`: `Metadata` derives `Eq`. `Metadata` gets a field for it with
     `Metadata::position() -> Option<&Position>`, and a second field saying whether the primary
     XMP held **any** of the four `exif:GPS*` tags, usable or not, with
     `Metadata::has_xmp_gps() -> bool` (T547 removes them). Besides the reading's setters, one
     public method `Metadata::insert_position(position: Position, has_xmp_gps: bool)`, documented
     as for metadata built by hand (as `insert_read` is), lets other crates' tests make a position
     of each source (T550). A public function or method
     `same_position` tells whether two positions are the same by the tolerance of point 3
     (`SAME_COORDINATES_DEGREES`, 0.0001° in latitude and in longitude, altitude not compared),
     so T547 and T552 use the one tolerance and keep no copy of it. Both are set only by the reading
     (`pub(crate)` setters); `Metadata::new()` has neither. `Reconciled` gets no new field.
  2. **Reading the tags (`read.rs`).** The four tags are taken from the primary XMP object as
     ExifTool gives them with `-n` (`XMP-exif:GPSLatitude` …, embedded XMP for JPEG, TIFF and DNG,
     the sidecar for a manufacturer RAW). A value may be a JSON string or a JSON number; both are
     accepted. A number written with an exponent (`1e-05`) becomes plain decimal text. They are
     **not** added to the property table (`properties.rs`): Other Metadata, the template test and
     the property count stay as they are. The read already asks for them: `-XMP:all` is in
     `JSON_OPTIONS` (not in `IMAGE_TAGS`); check it. The four values as read reach `reconcile`
     through a new field of `Readings` (beside `xmp`), filled in `metadata_from_objects`; the
     literal `Readings { … }` in `filter_values.rs`'s tests gets the field (empty).
  3. **The order (`reconcile.rs`).** A new step before `reconcile_camera_gps`:
     - **usable** `exif:GPS*`: latitude and longitude both present, numbers, |latitude| ≤ 90 and
       |longitude| ≤ 180. The altitude is used when `GPSAltitude` is a number ≥ 0 and
       `GPSAltitudeRef` is 0 or 1 or absent (absent counts as 0, above sea level); with another
       `GPSAltitudeRef`, or a negative `GPSAltitude`, the position is used without its altitude.
     - **not usable** (one coordinate missing, not a number, out of range): `Notice::Unreadable`
       for Location Created with the XMP's origin and the values present as read, joined with a
       space as `camera_position` joins its text, and the rules go on as
       if there were no `exif:GPS*`.
     - **usable, against the first entry of Location Created** (only the first entry, §8):
       absent or empty Location Created is filled with one entry holding the position, origin the
       XMP's (`XmpEmbedded` or `XmpSidecar`); a first entry without coordinates gets them added
       (the altitude only when the entry has neither altitude field), keeping the property's
       origin, no conflict; the same coordinates within `SAME_COORDINATES_DEGREES` change
       nothing; other coordinates: the first entry's four position fields are replaced by
       `exif:GPS*`'s (its altitude fields removed when `exif:GPS*` has no altitude), and a
       conflict is recorded with the sides (Location Created's origin, the value as read) and
       (the XMP's origin, the replaced value), rule `ConflictRule::Xmp`. A Location Created the
       model refused is not replaced (as for the camera).
     - with a usable `exif:GPS*` the camera's Exif GPS is **not compared** (`reconcile_camera_gps`
       is skipped): a difference is the user's choice (L-Q3). Its `Notice::Unreadable` for
       unusable camera GPS is still given.
     - `Metadata::position()` is then: `exif:GPS*`'s values with source `Xmp` when usable; else,
       when the first entry has **both** coordinates, its coordinates (and altitude, signed from
       GPSAltitude and GPSAltitudeRef) with source `Camera` when `reconcile_camera_gps` filled or
       added them, else `LocationCreated`; else the camera's position when it is usable, source
       `Camera` (also when `reconcile_camera_gps` recorded a conflict with a first entry holding
       only one coordinate, which it keeps as today); else none.
     The position's four XMP ids used by the reading and the edits — the private constants in
     `reconcile.rs` and `LOCATION_POSITION` in `edit.rs` — become one list in the crate that both
     use. The property table's entries (`iptc_table.rs`), `template_file.rs` and other crates'
     copies stay as they are.
     `Metadata` derives `PartialEq` and `Eq`: the two new fields take part in its equality, so a
     test comparing a read `Metadata` with one built by hand may need them; say which in the
     report.
  4. **The catalog (`catalog_values.rs`).** `position` takes the same value as point 3 by using
     `Metadata::position()` of the reconciled metadata `CatalogValues::from_read` already has,
     instead of reading the JSON objects itself: `exif:GPS*` when usable, then the first entry of
     Location Created when it has both coordinates, then the camera's. `CatalogValues::position`
     stays `Option<(f64, f64)>`, parsed from the texts. A position that is only
     in a later entry of Location Created is no longer used (ADR 0007 §6.7: only the first
     entry). The test `position_uses_xmp_then_exif_then_the_first_complete_location_created` in
     `tests/catalog_values.rs` changes with the ADR: rename it after the new order and make it
     check the new order, a position only in the second entry giving none, and Location Created
     before the camera. Say in the report what the old test asserted and what the new one does.
  5. `Position` and `PositionSource` derive `Debug`, `Clone`, `PartialEq` and `Eq` (as
     `Metadata`); export them and `same_position` from `lib.rs`, so `rawstride` reaches them
     (T550, T551, T552). The module comments of `reconcile.rs` and
     `catalog_values.rs` say the new order.
- **Tests to add:** in `reconcile.rs`, beside the camera GPS tests: `exif:GPS*` fills an absent
  Location Created (origin the sidecar's for a RAW); is added to a first entry without
  coordinates, its other fields and the second entry unchanged; the same coordinates within
  0.0001° give nothing and keep Location Created's own values; other coordinates give the
  conflict and the replaced first entry; the camera's different position is then no conflict;
  a missing `GPSAltitudeRef` reads as above sea level; `GPSAltitudeRef` 2 and a negative
  `GPSAltitude` drop the altitude; 95° latitude, a missing longitude and a text give
  `Notice::Unreadable` and the old rules; `1e-05` and a JSON number are read; `position()` and
  its source in each case, also `Camera` and `LocationCreated` without `exif:GPS*`;
  `has_xmp_gps()` with an unusable tag. In `tests/catalog_values.rs`: point 4.
- **Not in this task:** writing or removing the position (T547); the catalog reading its images
  again (T548); the window (T550). Both sides of the new conflict have an XMP origin, so the info
  panel shows "XMP" twice; note it in the report, it goes to `known-limits.md` at Done, where the
  existing item on a position in a second entry of Location Created is also updated: it now
  holds for the catalog too.
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for the cold reads and the chain review) |
| 2026-12-13 | Blocked | Chain review (T546–T552): T551 got `allow(dead_code)` until T552; `Position`'s derives and the exports of `PositionSource` and `same_position` written out (T546); the old "GPS are never written" comments of `write_plan.rs`, the camera's position not written to XMP by a place edit (`apply_locations`) and images with only unusable `exif:GPS*` in the removal count (T547, T551, T552); the position named in the confirmation's lines already in T550; a cancelled read cleared at once (T551); the lines read-only with Location Created (T550); known limits named in T546, T547 and T548; L1-Q7's export removal noted for ADR 0025 X4 in the plan; the hand check list widened (T552). Can run together: T549 beside any of T546–T548; T547 and T548 after T546; T551 after T546 beside T547–T550 (`docs/test-inventory.md` is in each: one at a time there) |
| 2026-12-13 | Blocked | Cold read: `edit.rs` and `filter_values.rs` added to the files; the values reach `reconcile` through a new `Readings` field; `-XMP:all` is in `JSON_OPTIONS`, not `IMAGE_TAGS`; a first entry with one coordinate falls back to the camera's position in `position()`; the catalog uses `Metadata::position()`; "one list" of ids limited to the reading and the edits; the unreadable text's joining and `Metadata`'s equality named |
| 2026-12-13 | Open | The owner approved L1-Q12 (the names Position and Altitude) and L1-Q13 (a place edit never writes the camera's position), written in ADR 0028 §4.1 and ADR 0007 §6.7; cold reads and the chain review done |
| 2026-12-13 | Open | Review: sent back, points 1–5 and the tests are otherwise as written. Left: (1) a new clippy warning, hidden by "clippy: OK": `large_enum_variant` on `EditorEvent` in `crates/rawstride/src/metadata.rs`, as `Metadata` grew by 16 bytes (`AGENTS.md` §3: no warnings). That file is added to the task for this only: `#[allow(clippy::large_enum_variant)]` with a reason, as on `catalog_query.rs`'s and `record.rs`'s enums. (2) `GpsPosition::to_position` gives the altitude `-0` for height 0 with reference 1; it is to be `0` (as `signed_degrees` does), with a test. (3) `location_position` takes a first entry's coordinates without the range check the catalog's removed `coordinates` had (95° becomes the position and hides a usable camera position); out of range counts as no coordinates for `position()`, Location Created itself unchanged, with a test. (4) The agent's log row and report are missing (`README.md` rule 9): the check's `Mode`, `PW_TESTDATA` and `Tested state` lines, what the old and the new catalog test assert, which tests `Metadata`'s equality affected, and the two XMP sides of the conflict. Accepted: the twelve golden files outside the list (two added lines each, the new fields in `Metadata`'s `Debug`); the task's list missed them. The check on disk (`Mode: ordinary`, `PW_TESTDATA: set`, files `ce0de040…`) is of the reviewed code and all OK except (1); not run again, as the code changes. Before Done: an extra code review (more than eight files, `reviewing.md` §8) |
| 2026-12-13 | Ready for review | Added the approved local Clippy exception for the by-value editor event. Zero altitude with reference 1 is reported as 0. Out-of-range Location Created coordinates leave the stored entry intact and allow camera fallback. Added both regression tests. The old catalog test preferred camera Exif over the first complete Location Created entry anywhere in the list. The renamed test checks primary XMP first, a complete first entry before camera Exif, and no catalog position from a later entry alone. No hand-built `Metadata` comparisons needed changes. The single and batch golden reads still compare equal and the twelve golden files add only `position: None` and `has_xmp_gps: false`. Both sides of a primary XMP GPS conflict with Location Created display as XMP. Ordinary check all OK (4269 passed, 140 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 7b7562567b5aaa56229c97ce9b40b8dbe2d77185`<br>`Tested state: files 48b3ce7cdc31c2401da22b7db7e62cb8d31e4f9832c6c7361e0d865ef1e4ae54`<br>`Tested state at end:`<br>`Tested state: HEAD 7b7562567b5aaa56229c97ce9b40b8dbe2d77185`<br>`Tested state: files 48b3ce7cdc31c2401da22b7db7e62cb8d31e4f9832c6c7361e0d865ef1e4ae54`<br>`Tested state: unchanged during the run`. |
| 2026-12-13 | Open | Second review: the four points are corrected; the reviewer's `check.ps1` all OK on the same code (4269 passed, 140 ignored, 0 failed, no clippy warning; files `48b3ce7c…`). The extra code review (a fresh agent) found two things to correct, the first confirmed in the code by the reviewer, not run: (1) `set_position` appends missing fields, so a first entry with coordinates but no altitude, replaced by an `exif:GPS*` position with one, becomes the current value with its fields out of the structure's order. `template.rs`'s `replace_in_first_entry` sorts the entry and compares exactly, so a template that gives the city the image already has counts as a change and writes Location Created, with the `exif:GPS*` position over the file's own. Sort the entry after `set_position` with `template::sort_fields` (as `edit.rs` does), wherever the entry is stored. Tests: the fields' order in that case, and that such a template gives no change. (2) A blank `exif:GPS*` tag (ExifTool with `-n` gives an empty text both for an empty tag and for one that is not a number) counts as absent when the position is judged and in the notice's text, as `present` does for the camera's: four blank tags, or a blank pair of coordinates alone, give no notice; one blank coordinate beside a filled one is still `Unreadable`; a blank `GPSAltitudeRef` is above sea level. `has_xmp_gps()` still counts blank tags (T547 removes them). With tests. Left in the log, theoretical: a coordinate text `-0` stays `-0` in `Position`; ExifTool gave `0` for `0,0.0S` |
| 2026-12-13 | Ready for review | Restored canonical Location field order after storing GPS fields. A template with the current city leaves Location Created unchanged. Blank top-level XMP GPS fields still count towards tag presence and are treated as absent for position parsing and notices. A blank altitude reference defaults to above sea level. Added three regression tests. Ordinary check all OK (4272 passed, 140 ignored, 0 failed, no Clippy lint warnings).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 7b7562567b5aaa56229c97ce9b40b8dbe2d77185`<br>`Tested state: files b8b24bd22a3467e6f9b44b6d099396922639f966788381fd2389139296b38ea4`<br>`Tested state at end:`<br>`Tested state: HEAD 7b7562567b5aaa56229c97ce9b40b8dbe2d77185`<br>`Tested state: files b8b24bd22a3467e6f9b44b6d099396922639f966788381fd2389139296b38ea4`<br>`Tested state: unchanged during the run`. |
| 2026-12-13 | Done | Third review: both points of the extra code review are corrected as written, with three tests; nothing more to change. The reviewer's `.\tools\check.ps1` on the agent's tested state (files `b8b24bd2…`), before the document changes: all OK, 4272 passed, 0 failed, 140 ignored, no clippy warnings. The extra code review was not repeated for the last, small corrections; the reviewer read them. The decisions are in ADR 0007 §6.7 and ADR 0028 §4.1. Leftovers: `known-limits.md`, "Metadata and the safe write" (the conflict's two sides both named XMP; the item on a second Location Created entry now covers the catalog too). A line in `CHANGELOG.md`. Files outside the first list: the twelve golden files and `crates/rawstride/src/metadata.rs`. The hand check comes after T552 |
