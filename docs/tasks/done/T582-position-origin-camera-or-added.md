# T582. ADR 0028 L4: a position's origin, Camera or Added — Done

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
     hand-written `Debug` shows the field only when it is `Some`, as
     it shows `position_change`, so the golden files are unchanged (none of their images has a
     camera position). The private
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
| 2026-12-16 | Blocked | Everything done except one sentence of point 1, "the hand-written `Debug` shows the field as it shows `position`" (not done). The golden tests compare `{read:#?}` exactly, so an always-shown field adds `camera_position: None` to the 12 `tests/golden/expected/*.read_metadata*.txt`, outside this task's files. Either show it only when `Some` (as `position_change`; no golden file changes) or add the golden files to the task. The owner chose to stop here and change the task text first. `check.ps1` on the work as it is, before this row and the status: fmt, personal data, commit message hooks, cargo audit, test, clippy, doc all OK. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD a40a1ed784f58bcef144c0213b0c2ece2802a680, files d55b0c2d8ceb67c47a4b8546a1db07e2d452a4b743e392129d80657945605f6b, unchanged during the run |
| 2026-12-16 | Open | Reviewer: point 1 changed; `Debug` shows `camera_position` only when it is `Some`, as `position_change`, so the golden files stay as they are (none of their images has a camera position). The rest of the work stays; finish that sentence and report |
| 2026-12-16 | Ready for review | `Debug` shows `camera_position` only when it is `Some`, with assertions for both cases in `the_origin_of_the_cameras_position_alone_or_of_no_position`. No golden file changed. `check.ps1` after the last code change, before this row and the status: fmt, personal data, commit message hooks, cargo audit, test, clippy, doc all OK. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD a40a1ed784f58bcef144c0213b0c2ece2802a680, files 76920bf1512a2bf620169c6c57ee9570fd5840527174957f26228c2f5e1e1caf, unchanged during the run |
| 2026-12-16 | Done | Reviewed against points 1–3 and the tests: `camera_position` set in `reconcile_gps` from the usable camera position whichever wins, `Debug` only when `Some`, the write paths untouched, `position_origin` as written, both exported; six tests cover every case listed. No extra code review (one crate, four files, no safe write). `check.ps1` by the reviewer: all OK, `rawstride-metadata` unit tests 695 passed, 5 ignored; 4550 passed, 145 ignored in all; no clippy warnings; same Tested state as the row above. The reviewer added T582 and the new total to `docs/test-inventory.md`'s summary line. No leftovers; nothing for `CHANGELOG.md` (nothing a user sees yet). T583 set Open |
