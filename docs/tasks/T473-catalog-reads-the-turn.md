# T473. Catalog: the index keeps each image's XMP turn and XMP capture time (ADR 0030 K5c) — Open

- **Why:** the owner, 2026-12-07 (writing K5's tasks, recorded in ADR 0030 §5.5): a catalog tab
  shows a turned image turned without reading the file, so the index keeps the XMP turn that
  schema 3 has room for (T472), and the XMP capture time as read. The catalog's read already asks
  ExifTool for both: `read_catalog_values` calls `read_folder_values`, whose
  `FolderValues::orientations` holds `XMP-tiff:Orientation` (1–8) of each image whose rating file
  has one, and `CatalogValues::xmp_capture_time` is already filled (today only folded into
  `capture_time`). Every image read from now on gets it: the change
  check, Read Every Image Again…, and the read after RawStride's own turn (K4, T468: a turn is a
  write through the metadata cache's written list). Third of eleven tasks: T471 → T472 → **T473** →
  T474 → … → T479.
  A JPEG, TIFF or DNG that RawStride turns gets its turn in the file's own Exif orientation (IFD0),
  not in XMP (`edit.rs` touches `tiff:Orientation` only where one is already there); such a file's
  thumbnail and preview take the embedded orientation from the file itself, in a catalog tab as in
  a folder tab, so the catalog needs only the XMP turn.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  - `crates/rawstride-metadata/src/catalog_values.rs`;
  - `crates/rawstride-metadata/tests/catalog_values.rs` (the tests of point 1);
  - `crates/rawstride/src/catalog_index.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — two crates (the rule in `docs/tasks/reviewing.md` §6), though the change is
  small.
- **What:**
  1. **`CatalogValues`** (`catalog_values.rs`): a field `pub orientation: Option<u16>`, the
     image's entry of `folder.orientations` in `from_read` (`None` when absent).
  2. **The record** (`catalog_index.rs`, `image_record`): `record.orientation =
     values.orientation` and `record.xmp_capture_time = values.xmp_capture_time` (a clone, since
     the capture time is also used above for `capture_time`) beside the rating, where `values` is
     `Some`; an unreadable image keeps `None` for both (T472's default).
- **Tests to add:**
  - `crates/rawstride-metadata/tests/catalog_values.rs` (the integration tests with ExifTool;
    `from_read` is private and its input cannot be made by hand): extend
    `raw_rating_capture_time_and_position_come_from_the_sidecar` so its sidecar also gets
    `XMP-tiff:Orientation` 6 and the read gives `Some(6)`; a new test with a JPEG copy given
    embedded `XMP-tiff:Orientation` 8 gives `Some(8)`; an image without one gives `None`.
  - `catalog_index.rs`, in `maps_metadata_and_stamps_in_folder_chunks` (it asserts `stars` and
    `label` against its `values()` helper): the stored `orientation` and
    `xmp_capture_time` equal the values' too, with an orientation of 6 in its made-up
    `CatalogValues` (its XMP time is set already).
- **Not in this task:** using the turn in a catalog tab (T475, T480); reading the images stored
  before schema 3 again.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. No user-visible text. `docs/tasks/README.md` rules 1–13. A test that seems
  wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T472 |
| 2026-12-07 | Blocked | Cold read: no unit test of `from_read` exists (it is private, its input cannot be made by hand), so the tests of point 1 go in the ExifTool integration file `crates/rawstride-metadata/tests/catalog_values.rs`, now in the Files list (the RAW sidecar test extended, a JPEG with embedded XMP orientation added); the catalog_index test named (`maps_metadata_and_stamps_in_folder_chunks`); no ignored `PW_TESTDATA` test of `read_catalog_values` exists, so point 3's test is dropped. Why: a JPEG/TIFF/DNG turned by RawStride gets IFD0 orientation, which the thumbnail reads from the file, so only the XMP turn is needed in the catalog |
| 2026-12-08 | Open | T472 done: `ImageRecord` has `orientation` and `xmp_capture_time`, schema 3 stores them. From T472's review: the upsert does not check the orientation itself, so one outside 1–8 fails the whole batch on the column's CHECK; `catalog_index.rs` calls `clear_invalid` on the record before it is sent, which clears it, and that call stays |
