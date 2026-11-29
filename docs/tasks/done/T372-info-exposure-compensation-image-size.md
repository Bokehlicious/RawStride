# T372. ADR 0023 A3: Exposure Compensation and Image Size in Info — Done

- **Why:** ADR 0023 §2.5 and A-Q10, A3-Q1–A3-Q3 (answered by the owner, ADR 0023 §3, §3.1;
  amends ADR 0017 U2-Q2). Info (the inspector's and the preview's) gets two rows from
  `pw_raw::ImageInfo`, which already reads both values: **Exposure Compensation** after ISO and
  **Image Size** last, after Taken. Serial Number comes with ADR 0020 C1, not here. After the
  chain T369 → T370 → T371 (ADR 0023 §4: A3 after A2).
- **What the reviewer checked (2026-11-29, a code read and ExifTool 13.64 on the owner's files):**
  - `crates/pw-raw/src/lib.rs` `ImageInfo` (about line 126): `exposure_bias: Option<f64>` (Exif
    0x9204 as a signed rational, `None` when the denominator is 0, `tiff.rs` about line 240),
    `width: Option<u32>` and `height: Option<u32>` ("Dimensions of the sensor image (RAW) or of
    the JPEG itself": the RAW's sensor size with its borders, the same as ExifTool's Composite
    `ImageSize`, for example 8672 × 5784 for an ILCE-1 ARW, 9600 × 6376 for an ILCE-7RM4A ARW
    turned 270°, 4592 × 3448 for a GM1 RW2, 6240 × 4160 for an X-T30 RAF; a plain TIFF's IFD0
    size; a JPEG's own size). Every one of the owner's ARW and RW2 files has exposure
    compensation 0.
  - `crates/pw-loupe/src/inspector.rs`: `exif_rows(info: &ImageInfo) -> Vec<ExifRow>` (about line
    31) pushes the rows in order with `push(label, Option<String>)` (a `None` gives no row); the
    helpers `positive` and `one_decimal` (about lines 95–105: one decimal, `.0` dropped, **a
    decimal point**: Info's numbers have been written with a point since T116/T117, "24.5 mm",
    "f/2.8"); the tests (about line 380, `fn info()` and `fn row`).
  - `crates/pw-loupe/src/inspector_text.rs`: `ExifLabel` and `exif_label` (about lines 41–62),
    `ExifValue` and `exif_value_text` (about lines 65–100), and the test of every label (about line
    128) and value (about line 150).
  - `docs/glossary.md` §4: "Kamera, Objektiv, Brännvidd, Bländare, Exponeringstid, ISO, Tagen |
    Camera, Lens, Focal Length, Aperture, Exposure Time, ISO, Taken".
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/inspector.rs`,
  `crates/pw-loupe/src/inspector_text.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule
  12), and this task's own file (status and log).
- **Model:** Sonnet — one layer, four files, the functions and tests named, no design choice left.
- **What:**
  1. **Labels:** `ExifLabel::ExposureCompensation` ("Exposure Compensation") after `Iso`, and
     `ExifLabel::ImageSize` ("Image Size") after `Taken`, in the enum's order (its doc says "in
     the order they are shown").
  2. **Values** (`ExifValue`, `exif_value_text`):
     - `ExifValue::ExposureCompensation(String)` → `{value} EV`, where the value is made in
       `inspector.rs` from `exposure_bias`: rounded to one decimal, `.0` dropped (as
       `one_decimal`), a decimal point (A3-Q2 as changed by the owner on 2026-11-29), with the sign of
       the **rounded** value: `+` before a rounded value above zero, `-` before one below; a value
       that rounds to zero is `0` (no sign). `one_decimal` cannot be called on the signed value as
       it is: `format!("{:.1}", -0.04)` gives `-0.0`, so `one_decimal` would give `-0`; round the
       absolute value and add the sign. So 0.7 → `+0.7 EV`, -1.3 → `-1.3 EV`, 0.0 and -0.0 →
       `0 EV`, 1/3 → `+0.3 EV`, -0.04 → `0 EV`, 2.0 → `+2 EV` (exact halves such as 0.05 round as
       Rust's float formatting does). A missing or non-finite value gives no row; **0 gives a
       row** (A3-Q2).
     - `ExifValue::ImageSize { width: u32, height: u32 }` → `{width} × {height}` (the
       multiplication sign U+00D7 between two spaces), from `width` and `height` as they are, not
       turned by the orientation (A3-Q1). No row when either is missing or 0.
  3. **The rows** in `exif_rows`: Exposure Compensation pushed after ISO and Image Size after
     Taken (A3-Q3). The module doc comment, `exif_rows`' doc and `ExifLabel`'s doc
     (`inspector_text.rs` about line 40) keep pointing to U2-Q2 and add "ADR 0023 A3".
  4. **The glossary** §4 (about line 180): the line of Info's labels gets
     "Exponeringskompensation, Bildstorlek | Exposure Compensation, Image Size" (in the same line
     or a new one, "added by T372"), and "EV" (exposure value, the unit of Exposure Compensation)
     if the glossary lacks it.
- **Tests to add** (`inspector.rs`, `inspector_text.rs`): the label texts of both; the values
  above (`+0.7 EV`, `-1.3 EV`, `0 EV` for 0.0 and for -0.0, `+0.3 EV` for 1/3, `0 EV` for
  -0.04, `+2 EV`) and `8672 × 5784`; **`info()` (`inspector.rs` tests, about line 385) gets
  `exposure_bias: Some(0.0)`, `width: Some(8672)` and `height: Some(5784)`, and
  `every_row_in_order` (about line 414) is extended to the nine rows** in the order Camera,
  Lens, Focal Length, Aperture, Exposure Time, ISO, Exposure Compensation, Taken, Image Size (the
  reader tests that compare with `exif_rows(&info())` follow by themselves); `exposure_bias: None` and
  `Some(f64::NAN)` give no Exposure Compensation row; a missing width, a missing height and a
  width of 0 give no Image Size row. The existing tests of `exif_rows` are extended where their
  expected rows change, not weakened.
- **Hand check (the owner, after the commit):** Info in the inspector and in the preview shows
  `Exposure Compensation 0 EV` after ISO and `Image Size 8672 × 5784` last on an ILCE-1 ARW; a
  turned ILCE-7RM4A ARW shows `9600 × 6376`, not turned; a JPEG shows its own size.
- **Not in this task:** Serial Number (ADR 0020 C1, A-Q10); Exif's own pixel size (A3-Q1: not
  used); turning the size by the orientation; the All Camera Data section (T369–T371).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (the texts in `inspector_text.rs`).
  No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0023 A3, A-Q10, A3-Q1–A3-Q3); waits for T371. |
| 2026-11-29 | Blocked | Cold read: the task can be done with the named files; no other user of `ExifLabel`/`ExifValue` needs changing (`main.rs` only calls `exif_label`). Worked in: `info()` and `every_row_in_order` named as the tests that change; the sign taken from the rounded value and the `-0.0` trap of `one_decimal` named, -0.0 added to the tests; `ExifLabel`'s doc and "EV" in the glossary added. Model Sonnet confirmed. |
| 2026-11-29 | Blocked | Chain review (T369–T372): no overlap with T371's files; a hand check added. |
| 2026-11-29 | Open | T371 Done; cold read and chain review already in the log. |
| 2026-11-29 | Ready for review | Added both Info rows and tests for row order, signed EV rounding, omitted values, and dimensions independent of orientation. `check.ps1` all OK outside the sandbox (3089 passed, 118 ignored). Owner hand check pending. |
| 2026-11-29 | Done | Reviewed: matches points 1–4 and every test listed (also ±infinity, 0.04, ±0.25 and orientation 8 tested); the sign comes from the rounded magnitude, so -0.04 and -0.0 give `0 EV`. `check.ps1` all OK (3089 passed, 0 failed, 118 ignored; no clippy warnings). One crate, five files, no extra review. No leftovers. Awaits the owner's hand check of A3. |
| 2026-11-29 | Done | Owner's hand check of A3: approved with no change (an ILCE-1 ARW `0 EV` and `8672 × 5784`, a portrait ILCE-7RM4A ARW `9600 × 6376` as Composite ImageSize, a JPEG its own size). ADR 0023 done. |
