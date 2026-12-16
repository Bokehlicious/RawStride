# T582. ADR 0028 L4: a position's origin, Camera or Added — Open

- **Why:** ADR 0028 L-Q17 and L4-Q3 (owner, 2026-12-13 and 2026-12-16). The Location section says
  whether an image's position is the camera's or added. That is worked out each time from what the
  image holds, never stored: **Camera** when the only position is the camera's Exif GPS in the file,
  or when the one in XMP equals it; **Added** otherwise. Today the read keeps only the winning
  position, so a position in XMP equal to the camera's cannot be told from an added one. Chain:
  T582 (this task) → T583 → T584.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/value.rs`,
  `crates/rawstride-metadata/src/reconcile.rs`, `crates/rawstride-metadata/src/lib.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, four files, the functions and the rule named, nothing written.
- **What:** (find functions by name; line numbers move)
  1. `Metadata` keeps the camera's own position beside the winning one: a field
     `camera_position: Option<Box<Position>>` (source `PositionSource::Camera`), set in
     `reconcile_gps` from the usable camera position it already works out, whichever position wins.
     A `pub fn camera_position(&self) -> Option<&Position>`, a `pub(crate) fn
     set_camera_position(&mut self, position: Option<Position>)` beside `set_position`, and a
     `pub fn insert_camera_position(&mut self, position: Position)` beside `insert_position`, so a
     caller outside the crate (T583's tests) can build the case "XMP equals the camera's". The
     hand-written `Debug` shows the field as it shows `position`. The private
     `fn camera_position(exif: &ExifFields)` in `reconcile.rs` keeps its name. Nothing else of the
     read changes: the winning position, its source, the notices and the conflicts are as today;
     the write paths (`apply_position`, the fake backend) do not touch the field.
  2. `pub enum PositionOrigin { Camera, Added }` in `value.rs` and
     `pub fn position_origin(metadata: &Metadata) -> Option<PositionOrigin>`: `None` without a
     position (`metadata.position()`); `Camera` when the position's source is
     `PositionSource::Camera`, or when the camera's position is there and `same_position` holds
     between the two (the altitude is not compared, as in `same_position`); `Added` otherwise. A
     position change not yet saved (`position_change`) is not looked at: the origin is of what the
     file holds.
  3. Both exported from `lib.rs` beside `Position`.
- **Tests to add** (`value.rs` and `reconcile.rs` tests, through the read where a file is needed):
  - the camera's position only: `Camera`;
  - `exif:GPS*` in XMP equal to the camera's (within 0.0001°), with another altitude: `Camera`;
  - `exif:GPS*` in XMP that differs from the camera's: `Added`; and the camera's position still
    kept;
  - `exif:GPS*` in XMP without a camera position: `Added`;
  - only Location Created's coordinates, equal to the camera's: `Camera`; differing: `Added`;
    without a camera position: `Added`;
  - an unusable camera position (a notice is given): `Added` for a position in XMP, `None` without
    one;
  - unusable `exif:GPS*` in XMP and a usable camera position: `Camera`;
  - no position at all: `None`.
- **Not in this task:** any change in the interface (T583); the catalog, which keeps only the
  coordinates (L4-Q9).
- **Rules:** `docs/tasks/README.md`. No new dependencies. The safe write and the write plan are not
  touched.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Blocked | Added (ADR 0028 L4); cold read and chain review before Open |
| 2026-12-16 | Blocked | Cold read: the setter and a public `insert_camera_position` for tests outside the crate named; `Debug`; the private `camera_position` keeps its name; a test for unusable XMP GPS with a usable camera position; the write paths untouched |
| 2026-12-16 | Blocked | Chain review of T582–T584 (a fresh agent, approved by the owner): nothing to change here; `insert_camera_position` serves T583's unit test of `location_state`, not a window test. The other findings are in T583's and T584's logs |
| 2026-12-16 | Open | Cold read and chain review done |
