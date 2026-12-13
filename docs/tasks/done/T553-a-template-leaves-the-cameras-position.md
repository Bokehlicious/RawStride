# T553. A metadata template does not write the camera's position — Done

- **Why:** ADR 0028 L1-Q13, which holds for metadata templates too (owner, 2026-12-13), and
  ADR 0007 §6.7: a position is written to XMP only when the user changes the position itself. The
  reader fills the first entry of Location Created with the camera's Exif GPS. A template with a
  place (the city, for example) sets its field in that filled entry, so the camera's position is
  written to Location Created with it, and from then on counts as a position in XMP. This is the
  same in the import, which applies its template through the same function. T547 corrected it for
  `Edit::Locations`; T550 does it for the metadata window's own image.
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/template.rs`,
  `crates/rawstride-metadata/tests/template.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one function in one crate, three files, everything named.
- **What:** (find functions by name; line numbers move)
  1. **`replace_in_first_entry` (`template.rs`).** When the template's field changes the first
     entry, and `Metadata::position()` has the source `PositionSource::Camera`, the fields of
     `value::LOCATION_POSITION` (the four `exif:GPS…` fields) are taken out of the first entry
     before the list is set. With any other source, and without a position, the entry's position
     fields are kept as today. Later entries are never changed.
     - Only when the template's field (`sub`) is not itself one of `LOCATION_POSITION`. The
       template window has no position, but a template file from another program can hold one
       (`read_template_file` keeps it), and it is applied as today. The place fields come before
       the position fields in a template, so a changed place takes out the camera's values and
       the template's own follow.
     - All four go, also when the first entry had an altitude without coordinates, or unusable
       coordinates, of its own in the file: `Edit::Locations` does the same (T547).
       `stored_location_position` is not used.
  2. **"No change" is decided first, as today:** the result with the template's field set is
     compared with the current list before the position fields are taken out; they are taken out
     after that comparison and before `metadata.set`. A template whose
     place is already in the image is still no change and writes nothing, also on an image whose
     entry the camera filled.
  3. **Several fields of the place in one template** (city and country) are applied one after the
     other through the same function: the first one that changes takes the position fields out, and
     the later ones find them gone. Nothing more is needed for that; point 4's test shows it.
  4. **The module comment**, at "A field of Location Created", says that a position the reader
     filled from the camera is left out of what is written (ADR 0028 L1-Q13); the function's own
     comment says the same in a few words.
- **Tests to add:**
  - `src/template.rs` tests (no ExifTool; the position given with `Metadata::insert_position`
    after the values are read in; an entry's fields are written in the structure's order: city,
    altitude, altitude reference, longitude, latitude, or an equal entry is not seen as equal):
    - source `Camera`, an entry with a city and all four position fields, and a second entry with
      a city and coordinates of its own: a new city leaves the first entry with only the city, and
      the second entry as it was;
    - source `Camera`, an entry with only the position fields: city and country in one template
      give one entry with only those two;
    - source `Camera`, the template's city already there: nothing is changed
      (`changed(&metadata)` is empty and the metadata is equal to the one before);
    - sources `LocationCreated` and `Xmp`: a new city keeps the four position fields;
    - source `Camera`, an entry with only the position fields, and a template with only
      `exif:GPSLatitude` and `exif:GPSLongitude`: no error, and the entry has the template's
      coordinates.
  - `tests/template.rs` (with ExifTool, through `Scratch::apply_file`): the small JPEG given a
    camera position with the file's `write` helper (`-GPS:GPSLatitude=55.6`,
    `-GPS:GPSLatitudeRef=N`, `-GPS:GPSLongitude=13.2`, `-GPS:GPSLongitudeRef=E`,
    `-GPS:GPSAltitude=11.2`, `-GPS:GPSAltitudeRef#=0`) and no Location Created. A template with a
    city gives `Written`. The raw `XMP-iptcExt:LocationCreated` (read with `-struct`, as
    `tests/edits.rs` does for the two JPEGs) has the city and none of the four GPS fields. Read
    again: `position()` has the source `Camera` with the same latitude and longitude within
    1e-9°, and `has_xmp_gps()` is false. The same template a second time is
    `WriteReport::Unchanged` and leaves the file's bytes as they were.
- **Not in this task:** images that already got the camera's position in Location Created from an
  earlier template or place edit (the file does not say who wrote it); Load Template… in
  the metadata window, which fills the form and does not use this function (the window's own image
  is T550, the other marked images are done, T547); a position in the template window (it has
  none, L1-Q6).
- **Rules:** `AGENTS.md`; `README.md`. No existing test should need to change; if one does, stop
  and explain.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (T547's independent review found the fault; the owner decided that L1-Q13 holds for templates). Waits for its cold read; to be done before T552 |
| 2026-12-13 | Open | Cold read: a template file from another program can hold a position of its own, which is applied as today (the first text would have made such a template fail or lose it); an altitude or unusable coordinates of the entry's own go too, as in T547; the order against the equality check; the fields' order in the unit tests; the raw XMP checked in the ExifTool test; Load Template… named under Not in this task. Apply Template and both ways of the import go through the changed function; no other file or test changes |
| 2026-12-13 | Ready for review | `replace_in_first_entry` removes all four Location Created position fields only after a place field has changed and the source is `Camera`; unit and ExifTool integration tests cover camera, other sources, multi-field templates, no-change and template-owned coordinates. Ordinary `.\tools\check.ps1` is all OK: format, personal data, commit hooks, cargo audit, workspace tests, clippy and docs pass. |
| 2026-12-13 | Done | Review: the function, its comments and the tests are as the task says; nothing to change in the code. The reviewer's `.\tools\check.ps1` before the document changes: all OK, 4299 passed, 0 failed, 141 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, HEAD `594ba672…`, files `66d758a3…`, unchanged during the run; the agent's own run, whose lines its row lacks, was on the same state. The reviewer added to `docs/test-inventory.md` what was missing: the five unit tests and the total. No ignored run: the task names none. No independent review: one crate, and neither the shim nor the safe write itself is changed. The decision is in ADR 0028 L1-Q13 and ADR 0007 §6.7. Leftover: `known-limits.md`, "Metadata and the safe write" (images that already got the camera's position from a template or a place edit). A line in `CHANGELOG.md`. The hand check comes after T552 |
