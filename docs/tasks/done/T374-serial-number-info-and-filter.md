# T374. ADR 0020 C1b: Serial Number in Info and in the filter's Camera — Done

- **Why:** ADR 0020 C1-Q3 and C1-Q4 (answered by the owner, ADR 0020 §3.1), ADR 0023 A-Q10 and
  ADR 0022 S-Q4: Info gets a **Serial Number** row right after Camera, and in the filter a body
  with a serial number is a camera of its own. Second task of the chain T373 → T374; it uses
  `pw_raw::ImageInfo::serial_number` from T373 (already cleaned: no spaces, `None` for an empty
  value or one of only zeros).
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-loupe/src/inspector_text.rs`: `ExifLabel` (about line 42, "in the order they are
    shown") and `exif_label` (about line 55); the test `every_exif_label` (about line 140).
  - `crates/pw-loupe/src/inspector.rs`: `exif_rows` (about line 31) pushes the rows in order with
    `push(label, Option<String>)`; `text_value` (about line 87) trims spaces and NUL; the tests
    `fn info()` (about line 407) and `every_row_in_order` (about line 438). Info in the inspector
    and in the preview both draw `exif_rows` (`main.rs`' `draw_exif_rows`, which needs no change:
    it draws every row with `exif_label`).
  - `crates/pw-loupe/src/filter_values.rs`: `ExifSummary` (about line 16) and `exif_summary`
    (about line 28) keep the filter's Exif fields from the sort's read (S2-Q3); `exif_values`
    (about line 102) makes the Camera value (about lines 129–139): the model alone when it begins
    with the make, else `format!("{make} {model}")`, either alone when the other is empty; the
    test `camera_combines_trimmed_make_and_model` (about line 577). Every `ExifSummary { … }`
    literal elsewhere (`main.rs` about line 16374, `tabs.rs` about line 1210,
    `filter_values.rs` tests) ends with `..Default::default()`.
  - `crates/pw-loupe/src/filter_text.rs`: the filter's English texts, one function each
    (`value_count_text` about line 133 is the pattern); its tests (about line 165 on).
  - The filter's "contains" condition matches the Camera text, so `X-T30` still finds
    `FUJIFILM X-T30 (9BQ04387)` (`meta_filter.rs`: `normalized` trims and lowers, "contains" is a
    substring match); "is", "is not" and "is one of" compare the whole value, so `Camera is
    FUJIFILM X-T30` no longer matches a body with a serial number (as C1-Q4 decides); "is one of"
    lists each distinct Camera text (`TabValues::value_counts` in `filter_values.rs`, about line
    390). Camera is not in the quick search's `SEARCH_FIELDS`, so the search box does not see the
    number; no change there.
  - `docs/glossary.md` §4 (about line 180): "Kamera, Objektiv, Brännvidd, Bländare,
    Exponeringstid, ISO, Tagen | Camera, Lens, …" and T372's Exposure Compensation and Image Size.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/inspector.rs`,
  `crates/pw-loupe/src/inspector_text.rs`, `crates/pw-loupe/src/filter_values.rs`,
  `crates/pw-loupe/src/filter_text.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12),
  and this task's own file (status and log).
- **Model:** Sonnet — one layer, four code files, the functions and tests named, no design choice
  left.
- **What:**
  1. **Info's label:** `ExifLabel::SerialNumber` ("Serial Number") right after `Camera` in the
     enum and in `exif_label`.
  2. **Info's row:** `exif_rows` pushes `ExifLabel::SerialNumber` with
     `text_value(info.serial_number.as_deref())` right after the Camera row, so a file without the
     number has no row (C1-Q3). The value is shown as it is (no template needed: a value alone,
     like Lens). The doc comments of the module, `exif_rows` and `ExifLabel` add "ADR 0020 C1".
  3. **The filter's summary:** `ExifSummary` gets `pub serial_number: Option<String>` (after
     `model`), and `exif_summary` copies `info.serial_number`.
  4. **The filter's Camera** (C1-Q4): in `exif_values`, the camera text is made as now; when it is
     not empty and the summary has a serial number that is not empty after `trim()`, the value is
     `camera_with_serial_text(&camera, serial)`; otherwise the camera text alone, as now. A serial
     number with no make and no model gives no Camera value (as now). The new function is
     `pub fn camera_with_serial_text(camera: &str, serial: &str) -> String` in `filter_text.rs`,
     one template: `format!("{camera} ({serial})")` (rule 13).
  5. **The glossary** §4: "Serienummer | Serial Number" with Info's labels ("added by T374",
     ADR 0020 C1), and a note on the filter's Camera value with the number in parentheses.
- **Tests to add:**
  - `inspector_text.rs`: `every_exif_label` gets `(ExifLabel::SerialNumber, "Serial Number")`
    after Camera.
  - `inspector.rs`: `info()` gets `serial_number: Some("1234567".to_owned())`, and
    `every_row_in_order` is extended to ten rows: Camera, Serial Number, Lens, Focal Length,
    Aperture, Exposure Time, ISO, Exposure Compensation, Taken, Image Size (the reader tests that
    compare with `exif_rows(&info())` follow by themselves); `serial_number: None` gives no Serial
    Number row.
  - `filter_text.rs`: `camera_with_serial_text("Canon EOS-1D X Mark II", "043011000327")` is
    `Canon EOS-1D X Mark II (043011000327)`.
  - `filter_values.rs`: `camera_combines_trimmed_make_and_model` is kept as it is; a new test:
    make `FUJIFILM`, model `X-T30`, serial `9BQ04387` gives Camera `FUJIFILM X-T30 (9BQ04387)`;
    a model that begins with the make, with a serial, gives `Canon EOS R5 (123)`; serial `"  "`
    gives the camera alone; a serial with no make or model gives no Camera value; and
    `exif_summary` copies `serial_number` from an `ImageInfo`.
  - `docs/test-inventory.md`: the counts and the descriptions of the tests of `inspector.rs`,
    `inspector_text.rs`, `filter_values.rs` and `filter_text.rs`, by script (`CLAUDE.md` §4).
- **Hand check (the owner, after the commit):** Info in the inspector and in the preview shows
  `Serial Number 9BQ04387` right after Camera on an X-T30 RAF (`_DSF4243.RAF`) and no such row on
  an ILCE-1 ARW; the filter window's Camera list in a folder with both shows
  `FUJIFILM X-T30 (9BQ04387)` and `SONY ILCE-1` (no number), and "contains X-T30" finds the RAF files.
- **Not in this task:** reading the number (T373); the grouping by camera in the Adjust Capture
  Time window (ADR 0020 C4); maker-note serial numbers (C1-Q1); the All Camera Data section
  (it already shows every tag).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (the texts in `inspector_text.rs` and
  `filter_text.rs`). No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0020 C1, C1-Q3, C1-Q4); waits for T373. |
| 2026-11-29 | Blocked | Cold read: doable with the named files; no `ExifSummary` literal or other `ExifLabel` match breaks, no existing test changes result; the hand-check texts match the code. Worked in: `value_counts`' place corrected (`filter_values.rs`, not `tabs.rs`); "is"/"is not" comparing the whole value and the quick search not seeing Camera named. Model Sonnet confirmed. |
| 2026-11-29 | Open | T373 Done; cold read already done, so set Open. |
| 2026-11-29 | Ready for review | Added the Serial Number row in Info and included the body serial in the filter's Camera value. Updated the glossary and test inventory. All `check.ps1` steps passed outside the sandbox with the C locale (3099 passed, 118 ignored by default). Owner hand check pending. |
| 2026-11-29 | Done | Reviewed: matches points 1–5 and every test asked for; the text is made in `filter_text.rs` (rule 13), no panic path. `check.ps1` all OK in the reviewer's own run (3,099 passed, 0 failed, 118 ignored; the 53 "generated 1 warning" lines are only the incremental cache's hard-link notice). Nothing left over. CHANGELOG line added; C1 in `plans/` awaiting the owner's hand check. |
