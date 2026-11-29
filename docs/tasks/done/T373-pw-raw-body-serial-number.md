# T373. ADR 0020 C1a: `pw-raw` reads the body serial number — Done

- **Why:** ADR 0020 §2.2, C-Q3 and C1-Q1–C1-Q2 (answered by the owner, ADR 0020 §3.1). A camera
  is its make, model and body serial number; the Info row and the filter's Camera (T374) and the
  grouping by camera in ADR 0020 C4 take the number from `pw_raw::ImageInfo`. First task of the
  chain T373 → T374.
- **What the reviewer checked (2026-11-29, a code read and ExifTool 13.64 on the owner's files):**
  - `crates/pw-raw/src/lib.rs`: `ImageInfo` (about line 126) has `make`, `model`, `lens`, …; every
    `ImageInfo { … }` literal in the workspace (`pw-raw`'s `jpeg.rs`, `raf.rs`, `tiff.rs`;
    `pw-thumbcache/src/extract.rs`; `pw-loupe`'s `inspector.rs` and `filter_values.rs` tests) ends
    with `..Default::default()` or is built from `Default`, so a new field breaks none of them.
  - `crates/pw-raw/src/tiff.rs`: the tag constants (about lines 11–40); `read_exif_ifd` (about line
    222) fills the empty fields of an Exif IFD with `match e.tag { … if info.x.is_none() => … }`;
    `inspect_tiff` (about line 334) reads IFD0's `MAKE` and `MODEL` with `if is_ifd0` (about line
    398); `fill_from_exif_tiff` (about line 270) reads IFD0 and the Exif IFD of a JPEG's APP1 and a
    RAF's embedded Exif (`jpeg.rs` about line 105, `raf.rs` about line 119), so both get the Exif
    number through `read_exif_ifd`. `Parser::ascii` (about line 200) reads an ASCII entry up to the
    first NUL, trimmed, `None` when empty; it reads at most 256 bytes.
  - The owner's test files (`PW_TESTDATA`, `D:\PhotoWorkflowData\RAW`): `_DSF4243.RAF` and
    `_DSF4271.RAF` (X-T30) have `ExifIFD:SerialNumber` (0xA431) `9BQ04387`; `TN005956.ARW`
    (ILCE-1), `TN100423.ARW` (ILCE-7RM4A) and the RW2 files have none (only a maker-note internal
    number, which is not read, C1-Q1). No DNG of the owner's has CameraSerialNumber (0xC62F).
  - `crates/pw-raw/tests/real_files.rs`: `fujifilm_raf` (about line 99, `_DSF4243.RAF`),
    `fujifilm_raf_second_file` (`_DSF4271.RAF`), `sony_a1` (`TN005956.ARW`), `panasonic_rw2`.
- **Crates:** `pw-raw`. **Files:** `crates/pw-raw/src/lib.rs`, `crates/pw-raw/src/tiff.rs`,
  `crates/pw-raw/tests/real_files.rs`, `docs/test-inventory.md` (rule 12), and this task's own
  file (status and log).
- **Model:** Sonnet — one layer, three code files, the functions and tests named, no design choice
  left.
- **What:**
  1. **The field:** `ImageInfo` gets `pub serial_number: Option<String>`, after `model`, with a doc
     comment: the body serial number from Exif BodySerialNumber (0xA431) or, when that is missing,
     DNG CameraSerialNumber (0xC62F) in IFD0 (ADR 0020 C1-Q1); `None` when neither has a value.
  2. **The tags** in `tiff.rs`: constants `BODY_SERIAL_NUMBER: u16 = 0xA431` and
     `CAMERA_SERIAL_NUMBER: u16 = 0xC62F`.
     - `read_exif_ifd`: `BODY_SERIAL_NUMBER if info.serial_number.is_none()` sets it from
       `serial_text(p.ascii(e))` (point 3). This covers TIFF-based RAW, JPEG (APP1) and RAF.
     - `inspect_tiff`: IFD0's `CAMERA_SERIAL_NUMBER` is kept in a **local variable** (`if
       is_ifd0`, like `MAKE`), not in `info` (or `read_exif_ifd`'s `is_none()` guard would block
       the Exif value), and used only when no Exif source gave a BodySerialNumber: **after the
       embedded-JPEG fallback** (the `fill_from_exif_tiff` loop for RW2, about line 488), just
       before the "Plain TIFF" size step and `Ok(info)`,
       `if info.serial_number.is_none() { info.serial_number = serial_text(<the IFD0 value>) }`.
       So an Exif value wins, also one found only in an embedded JPEG.
     - JPEG files and RAF read only the Exif 0xA431 (through `read_exif_ifd`); 0xC62F is a DNG
       IFD0 tag and is not read in `fill_from_exif_tiff`.
  3. **The value** (C1-Q2): a private `fn serial_text(value: Option<String>) -> Option<String>`:
     the text without surrounding whitespace and NUL (`Parser::ascii` already stops at the first
     NUL and trims); `None` when it is empty or every character is `'0'`. Nothing else is changed
     (case, inner spaces and leading zeros such as `043011000327` are kept).
- **Tests to add:**
  - `lib.rs` tests (synthetic, with the existing `put_ifd` / `tiny_tiff` style): an Exif IFD with
    0xA431 `"ABC123"` gives `Some("ABC123")`; with `"  ABC123 "` gives `Some("ABC123")`; with
    `"0000000"`, `""` and `"   "` gives `None`; `"043011000327"` keeps its leading zero; IFD0 with
    0xC62F `"DNG42"` and no 0xA431 gives `Some("DNG42")`; both present gives the 0xA431 value; a
    file with neither gives `None` (`tiny_tiff`); a JPEG whose APP1 Exif IFD has 0xA431 gives it.
    An ASCII value longer than 4 bytes must lie outside the entry (an offset), as `tiny_tiff`'s
    `Make` does. Neither existing helper takes a serial number, so a new test helper is added
    (built like `exif_colour_tiff`: IFD0 with width and height, or `inspect_tiff` returns
    "no image data found"; an optional 0xC62F in IFD0; an Exif IFD with an optional 0xA431); the
    JPEG case wraps it in APP1 as `exif_colour_space_of_a_jpeg_file_from_app1` does.
  - `real_files.rs` (ignored, `PW_TESTDATA`): `fujifilm_raf` and `fujifilm_raf_second_file` assert
    `serial_number == Some("9BQ04387")`; `sony_a1` and `panasonic_rw2` assert `None`.
  - `docs/test-inventory.md`: the counts and the descriptions of `pw-raw`'s unit tests and
    `real_files.rs` (the serial number added), by script (`CLAUDE.md` §4: the file is never read
    whole).
- **Not in this task:** the Info row and the filter's Camera (T374); maker-note serial numbers
  (C1-Q1: not read); the grouping by camera (ADR 0020 C4); any change to `pw-metadata` or ExifTool.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, the ignored `real_files.rs` tests pass with
  `PW_TESTDATA` set (`.\tools\check.ps1 -Ignored`, or as `docs/TESTING.md` says), and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Open | Added (ADR 0020 C1, C1-Q1–C1-Q5). |
| 2026-11-29 | Open | Cold read: doable with the named files; no `ImageInfo` literal breaks. Worked in: the IFD0 CameraSerialNumber kept in a local and applied after the embedded-JPEG fallback (not after `exif_offsets`), so an Exif value from an RW2's embedded JPEG still wins; JPEG and RAF read only 0xA431; a new synthetic helper named, with IFD0 width and height (else "no image data found"). Model Sonnet confirmed. No chain review: the two tasks only read a value, no concurrency or writes (README's chain-review cases). |
| 2026-11-29 | Ready for review | Added Exif BodySerialNumber and the IFD0 CameraSerialNumber fallback, with six synthetic tests. `check.ps1` was all OK (3,095 passed, 118 ignored). All six `pw-raw` real-file tests passed with `PW_TESTDATA` using the workspace-built test binary. |
| 2026-11-29 | Done | Reviewed: matches points 1–3 and every test asked for (plus `aB 01` and the JPEG without 0xA431 giving `None`); the IFD0 value is applied after the embedded-JPEG fallback, as asked. `check.ps1` all OK (3,095 passed, 0 failed, 118 ignored; the 48 "generated 1 warning" lines are only the incremental cache's hard-link notice, no clippy warning); the six ignored `real_files.rs` tests pass with `PW_TESTDATA`. Nothing left over; no CHANGELOG line (nothing a user sees until T374). T374 set Open. |
