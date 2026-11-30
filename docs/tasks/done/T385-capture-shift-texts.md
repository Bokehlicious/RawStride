# T385. ADR 0020 C4b: the capture-time shift's texts and glossary — Done

- **Why:** ADR 0020 C4 (C4-Q2–C4-Q12, answered by the owner 2026-11-30, ADR 0020 §3.4, and §4 "For
  C4 and C5" points 1 and 2): every text the "Adjust Capture Time…" window (C5) will show, made by
  functions in one text module (rule 13), from T384's results and from the write's answer
  (`CaptureTimeReport`, `WriteError`, `WriteNotice`). The texts never name ExifTool and never pass
  on an error's or a notice's own text, so a change of the write engine (ADR 0032) changes nothing
  here. Second task of the chain T384 → T385; nothing is shown before C5.
- **What the reviewer checked (2026-11-30, a code read):**
  - T384's `crates/pw-loupe/src/capture_shift.rs`: `CameraKey`, `SerialPart`, `ShiftParts`,
    `ZoneError`, `KnownTimeBlock`; `pw_metadata::capture_time::CaptureTimeChange` (its
    `zone_minutes`).
  - `pw_metadata::capture_time::{CaptureTimeReport, DateCreatedChange}`
    (`crates/pw-metadata/src/capture_time.rs` about line 44): `Written { old, new, date_created,
    notices }`, `Unchanged`, `NoCaptureTime`, `Changed { found }`, `OutOfRange`; `old`, `new` and
    `found` are local times in the Exif form `YYYY:MM:DD hh:mm:ss`.
  - `pw_metadata::WriteError` (`crates/pw-metadata/src/lib.rs` about line 102): `ReadOnly`,
    `Locked`, `NotWritten(String)`, `NoJournal`, `ExifToolTooOld`, `Other(String)`,
    `NotSafe { stage, original, reason }` with `pw_metadata::safe_write::OriginalState`
    (`safe_write.rs` about line 167; not re-exported at the crate root) `Intact`,
    `AtBackup(PathBuf)`, `Replaced`. A malformed XMP time comes as `Other(text)`.
  - `pw_metadata::write_plan::WriteNotice` (`crates/pw-metadata/src/write_plan.rs` about line
    141): `Truncated { property }`, `IimConvertedToUtf8`, `ConflictKept { property }`,
    `DigestNotWritten`, `QualifiersKept { property }`.
  - `crates/pw-loupe/src/editor.rs`: `write_reason_text` (about line 3684; its ExifTool text is
    why this task has its own) and `notice_text` (about line 3212; the pattern, with
    `property_label(property, Language::En)` from `info_panel.rs` about line 126, reachable as
    `crate::info_panel::{Language, property_label}`). Date Created's label is
    `property_label("photoshop:DateCreated", Language::En)`, as `info_panel.rs` about line 410
    does.
  - `crates/pw-loupe/src/filter_text.rs`: `camera_with_serial_text(camera, serial)` (about line
    138), `{camera} ({serial})`; point 2 writes the same form in its own templates.
  - `crates/pw-loupe/src/import_text.rs` (about line 309): a list's tail is `… and {n} more`.
  - `docs/glossary.md`: a three-column table `| Swedish | English | Note |`, rows without Swedish
    start with `| – |`; §2 has "Sorting by capture time: {i} of {n}" (about line 122) and "RAW+JPEG
    pair" is in §3 (about line 156); §3 "Window, menus and commands" starts about line 124; §4 has
    "corrected" and "Camera time" (about line 183).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/capture_time_text.rs` (new),
  `crates/pw-loupe/src/lib.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12), and this
  task's own file (status and log).
- **Model:** Sonnet — one layer, three code and document files, every function and text given
  below, no design choice left.
- **What:** a new module `capture_time_text.rs` (doc comment: ADR 0020 C4, §3.4, rule 13),
  declared in `lib.rs` as `mod capture_time_text;` with its public functions re-exported by
  `pub use`. Each text is **one whole `format!` template** per case (rule 13): where a point lists
  cases, each case is its own template with the file name and values as placeholders, not a
  reason or a part joined to a common head. `{name}` is a file name the caller gives; every time
  (also `Changed`'s `found`) is shown by point 1. Singular and plural are chosen inside the
  function, and every singular form is written out below. **Punctuation:** a sentence shown in
  the window ends with a full stop; a line of a file list or of the summary (`{name}: …`) and a
  notice have none, as `notice_text`'s. `{date_created}` is Date Created's label from
  `property_label` (rule 13: property names only from `property_label`).
  1. `pub fn shown_time_text(exif_local: &str) -> String`: a text of exactly 19 ASCII characters,
     digits except `:` at 4, 7, 13 and 16 and a space at 10, becomes `YYYY-MM-DD hh:mm:ss`
     (`2026:10:30 15:03:12` → `2026-10-30 15:03:12`); any other text (longer, shorter, with a
     zone or a fraction) is returned as it is.
     `pub fn shown_time_with_zone_text(exif_local: &str, zone_minutes: Option<i16>) -> String`:
     `None` → `shown_time_text`; `Some(m)` → one template `{time} {sign}{hh}:{mm}` with `+` for
     m ≥ 0 and `-` (ASCII, as the zone is typed) for m < 0, hours and minutes from
     `m.unsigned_abs()`, two digits each (` +00:00` for 0; a value beyond ±840 is formatted the
     same way).
  2. **Cameras (C4-Q4):** `pub fn camera_group_text(key: &CameraKey, count: usize) -> String`,
     one template per case: `Any` → `{camera}: {n} images` / `{camera}: 1 image`;
     `Number(serial)` → `{camera} ({serial}): {n} images` / `… : 1 image`; `NoNumber` →
     `{camera} (no serial number): {n} images` / `… : 1 image`; `camera: None` with any serial
     part → `Unknown camera: {n} images` / `Unknown camera: 1 image`. Example:
     `Canon EOS R5 (043011000327): 1 image`.
  3. **Reading (C4-Q3):** `pub fn reading_capture_times_text(read: usize, total: usize) -> String`:
     `Reading capture times: 3 of 10` (the form of "Sorting by capture time: {i} of {n}").
  4. **The shift (C4-Q5):** `pub fn shift_text(parts: &ShiftParts) -> String`: the sign (`+` or
     `−`, U+2212) and the non-zero parts in the order `d`, `h`, `min`, `s`, separated by one
     space: `+1 h 30 min`, `−2 d 5 s`, `+45 s`; all zero: `No shift`. The units are symbols
     without plural, the numbers plain digits without grouping. This is a duration written with
     unit symbols, like a time, not a sentence: each part is `format!("{n} d")` and so on, and
     the parts are joined in this fixed order; the doc comment says so (a language with another
     order of units changes this one function).
  5. **Input errors (C4-Q5–Q7):** `pub fn shift_field_error_text() -> String`: `Use whole numbers
     of 0 or more.`; `pub fn known_time_error_text() -> String`: `Type the time as YYYY-MM-DD
     hh:mm:ss.`; `pub fn zone_error_text(_: &ZoneError) -> String`: `Type the time zone as +hh:mm
     or -hh:mm, from -14:00 to +14:00.`; `pub fn known_time_block_text(block: &KnownTimeBlock) ->
     String`: `NoTime` → `The current image has no capture time.`, `NotShifted` → `The current
     image is not among the images to shift.`.
  6. **The list (C4-Q8):** `pub const SHIFT_LIST_LIMIT: usize = 10;`
     `pub fn shift_row_text(name: &str, old: &str, new: &str, zone_minutes: Option<i16>) ->
     String`: `{name}: {old} → {new}` with `old` by `shown_time_text` and `new` by
     `shown_time_with_zone_text`; `pub fn more_rows_text(more: usize) -> String`: `… and 5 more`
     (also `… and 1 more`).
  7. **The confirmation (C4-Q9–Q11):**
     - `pub fn shift_count_text(images: usize, sidecars: usize, image_files: usize) -> String`,
       one template per case, each count with its own singular: both non-zero →
       `{n} images: {s} sidecars and {f} image files will be changed.` (`12 images: 1 sidecar and
       11 image files will be changed.`, `2 images: 1 sidecar and 1 image file will be
       changed.`); only sidecars → `{n} images: {s} sidecars will be changed.` (`1 image: 1
       sidecar will be changed.`); only image files → `{n} images: {f} image files will be
       changed.` (`1 image: 1 image file will be changed.`); both zero → `No images will be
       changed.`
     - `pub fn image_files_changed_text() -> String`: `JPEG, TIFF and DNG files are changed in the
       file itself; their old capture time is not kept.` (shown by C5 when `image_files > 0`).
     - `pub fn date_created_rule_text() -> String`: `{date_created} and the digitized time move
       with the capture time only where they equal it; the others are left as they are and named
       in the summary.`
     - `pub fn unchosen_partners_text(count: usize) -> String`: `2 images have a RAW+JPEG partner
       that is not chosen.` / `1 image has a RAW+JPEG partner that is not chosen.`
  8. **Left out (C4-Q2):** `pub fn no_time_count_text(n: usize) -> String`: `3 images have no
     capture time and are left out.` / `1 image has no capture time and is left out.`;
     `pub fn unsupported_count_text(n: usize) -> String`: `2 files cannot hold a capture time and
     are left out.` / `1 file cannot hold a capture time and is left out.`;
     `pub fn shared_sidecar_text(name: &str) -> String`: `{name}: left out, another RAW file has
     the same name and shares its sidecar`; `pub fn out_of_range_text(name: &str) -> String`:
     `{name}: left out, the new time would be outside the years 1–9999` (list lines, no full
     stop).
  9. **The answers (C4-Q12, §4 point 1):** `pub fn capture_report_text(name: &str, change:
     &CaptureTimeChange, report: &CaptureTimeReport) -> String` (`change` as it was sent; the
     caller shows a `Written`'s `notices` itself, each by point 10):
     - `Written` with `DateCreatedChange::NotPresent`: `{name}: {old} → {new}`; `Moved`:
       `{name}: {old} → {new}; {date_created} moved too`; `Left`: `{name}: {old} → {new};
       {date_created} was left as it was` (`old` by `shown_time_text`, `new` by
       `shown_time_with_zone_text` with `change.zone_minutes`, so a zone set alone shows as
       `a.jpg: 2026-10-30 15:03:12 → 2026-10-30 15:03:12 +02:00`);
     - `Unchanged`: `{name}: unchanged, there was nothing to change`;
     - `NoCaptureTime`: `{name}: not changed, the file has no capture time that can be changed`;
     - `Changed { found }`: `{name}: not changed, the capture time changed since it was shown (now
       {found}); press F5 and try again`;
     - `OutOfRange`: `{name}: not changed, the new time would be outside the years 1–9999`.
     `pub fn capture_error_text(name: &str, error: &WriteError) -> String`: one whole template
     per kind, matched on the kind only, never using its text: `ReadOnly` → `{name}: not changed,
     the file is read-only`; `Locked` → `{name}: not changed, the file is open in another
     program`; `NotWritten(_)` → `{name}: not changed, the metadata tool could not write the
     file`; `NoJournal` → `{name}: not changed, the write log could not be opened`;
     `ExifToolTooOld` → `{name}: not changed, the metadata tool is too old or its version could
     not be read`; `Other(_)` → `{name}: not changed, the file's metadata could not be changed`;
     `NotSafe` with `Intact` → `{name}: not changed, the metadata could not be written safely;
     the file is unchanged`, with `AtBackup(path)` → `{name}: the metadata could not be written
     safely; the original is now {backup}` (`{backup}` is `path.file_name()` by
     `to_string_lossy`, or the whole path by `display()` when it has none), with `Replaced` →
     `{name}: the file was written but the final check failed; the earlier version is kept as a
     backup`.
  10. **Notices (§4 point 2):** `pub fn capture_notice_text(notice: &WriteNotice) -> String`, one
      text per kind, matched on the kind, with `property_label(property, Language::En)` for a
      property (the same words as `editor.rs`'s `notice_text`, which is not called, so the two
      can differ later): `Truncated` → `{field} was truncated in IIM; XMP has the whole text`;
      `IimConvertedToUtf8` → `The IIM texts were rewritten as UTF-8`; `ConflictKept` → `{field}:
      the conflict is unresolved and was not written`; `DigestNotWritten` → `No new IIM checksum
      was written, because IIM and XMP still differ`; `QualifiersKept` → `{field} was not written:
      it has qualifiers RawStride cannot keep`.
  11. **The glossary** §3, one new row after "RAW+JPEG pair" (about line 156), exactly:
      `| – | Adjust Capture Time…; shift; known time; time zone; Reading capture times: {i} of {n};
      Unknown camera; (no serial number); RAW+JPEG partner; the metadata tool | the Image menu's
      command that corrects the capture time (ADR 0020, C-Q13) and its window's terms: a shift in
      days, hours, minutes and seconds (`+1 h 30 min`), or one computed from a known time of the
      current image; an optional time zone `+hh:mm`; the cameras listed by make and model, with
      the serial number only when one model has several, "(no serial number)" for the images of
      such a model without one, "Unknown camera" without make and model; a RAW+JPEG partner is
      the other file of a RAW+JPEG pair; "the metadata tool" is the word the texts use for the
      program that writes metadata, never its name; added by T385 |` (one table row, on one
      line).
- **Tests to add** (in `capture_time_text.rs`'s own `mod tests`): every function with each of its
  cases above, word for word; singular and plural for each count text; `shift_text` with all
  zero, one part, all four parts and backwards; `shown_time_text` with a malformed text, a text
  with a zone and a short text; `shown_time_with_zone_text` with 0, −570 and `i16::MIN` (no
  panic); `capture_report_text`'s `Written` with a zone set alone; `Changed`'s `found` shown by
  point 1; the Date Created texts contain `property_label`'s label;
  `capture_error_text` with `Other("ExifTool said x")` and `NotWritten("Warning: y")` gives a
  text that contains neither `ExifTool` nor the payload; `ExifToolTooOld`'s text does not contain
  `ExifTool`; `AtBackup` shows only the backup's file name. `docs/test-inventory.md`: the counts
  and a description, by script (`CLAUDE.md` §4).
- **Not in this task:** the logic (T384); drawing the texts, the window's labels and buttons, the
  summary's layout (C5). `editor.rs`'s `write_reason_text` and `notice_text` are not changed.
- **Rules:** `docs/tasks/README.md` rules 1–13; no `.unwrap()`, `.expect()` or unchecked indexing
  outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked | Added (ADR 0020 C4-Q2–C4-Q12, §3.4); waits for T384 |
| 2026-11-30 | Blocked | Cold read: `OriginalState`'s path corrected (`pw_metadata::safe_write`); every case a whole template (the camera texts, the error texts) instead of a head and a reason (rule 13), and the shift's unit symbols explained; Date Created's label from `property_label`; every singular form and the punctuation written out; `… and {n} more` as `import_text.rs`; `shown_time_text`'s form exact; the zone by `unsigned_abs`; a zone set alone shown in the answer (`capture_report_text` takes the change); the `Truncated` notice in `notice_text`'s words; the glossary's row given exactly, and its sections corrected |
| 2026-11-30 | Open | T384 is done; its types have the names and fields used here. |
| 2026-11-30 | Ready for review | Added the capture-time text module and exports, the glossary terms, and 15 exact-text tests with the inventory update. All 15 passed. The ordinary check passed outside the sandbox with process-local C locale settings. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD ef29db2a8f62d47b830315ff676ddf92cefbb978<br>Tested state: files fce28e6c73f3362460d5ae9344dd17c3884b1f6903397bf7ecb080d8345c25da<br>Tested state at end:<br>Tested state: HEAD ef29db2a8f62d47b830315ff676ddf92cefbb978<br>Tested state: files fce28e6c73f3362460d5ae9344dd17c3884b1f6903397bf7ecb080d8345c25da<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-11-30 | Done | Reviewed: every text compared with the task, the glossary's row equal to it; `HEAD` and `files` equalled the row above. Changes by the reviewer, approved by the owner: the module's `#![allow(clippy::useless_format)]` (not named in the row above) removed and the fixed texts made with `to_owned`; `shift_count_text` has whole templates instead of a unit put into them (one image only as one sidecar or one image file, since `ReadyShift`'s images are their sum); `shift_text`'s doc comment as point 4 asks, and doc comments on the other public items; `test-inventory.md`'s total. The reviewer's `.\tools\check.ps1` after them: all OK, 3198 passed, 0 failed, 122 ignored; `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD ef29db2a8f62d47b830315ff676ddf92cefbb978`; `Tested state: files 9b98714e056a1dbfb6bcc6ceb57667eb72c616ffd36afe8172b80fcd3889c939`; `Tested state: unchanged during the run`. No code warnings. No ignored run (none added, the safe write untouched). No leftovers. No `CHANGELOG.md` line and no hand check (nothing a user sees before C5). |
