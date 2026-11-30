# T377. ADR 0020 C2c: Info shows the corrected capture time — Done

- **Why:** ADR 0020 §2.6, C-Q8 and C2-Q3–C2-Q5 (answered by the owner, ADR 0020 §3.2). Info's
  Taken row shows the capture time in use: the XMP `exif:DateTimeOriginal` when the image has one,
  with "(corrected)" and the camera's own time in a tooltip when it differs from the embedded
  value. Last task of the chain T375 → T376 → T377: T375 gives `pw_metadata::date::capture_time_corrected`
  (the rule, C2-Q3, C2-Q4), T376 gives `MetadataCache::xmp_capture_time(path)` (the XMP time of an
  absolute image path in the Exif form `YYYY:MM:DD hh:mm:ss`, `None` before the folder read has
  come back or when the image has none).
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-loupe/src/inspector.rs`: `ExifRow { label, value }` (about line 24);
    `exif_rows(info: &ImageInfo)` (about line 31) builds the rows in order, Taken from
    `taken_text(info.date_time_original)` (about line 78; `taken_text` about line 135 gives
    `2026-10-30 14:03:12`, or the stored text when it is not `YYYY:MM:DD HH:MM:SS`).
    `ExifInspector` (about line 255) keeps its image, `result: Option<Result<Vec<ExifRow>,
    String>>`, `needs_read`, `in_flight`; `drain` (about line 340) sets `result` from
    `exif_rows(&info)` when the image's read comes back; `shown(image)` (about line 390) gives
    `ExifShown::Rows(&rows)`. `ImageInfo` derives `Clone`. The tests build rows with `exif_rows`
    and compare `shown` (about lines 430–1000).
  - `crates/pw-loupe/src/inspector_text.rs`: `ExifLabel::Taken` ("Taken"), `ExifValue::Taken {
    year, month, day, time }` written `{year}-{month}-{day} {time}` by `exif_value_text` (about
    line 100); its test `every_text_of_the_inspector` and the label test list every text.
  - `crates/pw-loupe/src/main.rs`: `follow_inspector` (about line 7018) has the inspector's image
    as an absolute path (`inspector_subject`) and calls `self.exif.request(…)` (about line 7033);
    `draw_exif_rows` (about line 15172) draws each row as a weak label and a value label; it is
    called for the inspector's Info (about line 14979) and the preview's Info (about line 7676).
  - `docs/glossary.md` §4 (about line 180): the Info labels, "Taken" among them.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/inspector.rs`,
  `crates/pw-loupe/src/inspector_text.rs`, `crates/pw-loupe/src/main.rs`, `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — the row follows a value that arrives after the Exif read, on either order of
  the two answers; it ends a chain across the worker and the shell.
- **What:**
  1. **The texts** (`inspector_text.rs`, rule 13): two new `ExifValue` variants with the same
     parts as `Taken`: `TakenCorrected { year, month, day, time }` written
     `{year}-{month}-{day} {time} (corrected)`, and `CameraTime { year, month, day, time }` written
     `Camera time: {year}-{month}-{day} {time}` (the tooltip). Each one template (`format!`), no
     pieces joined; added to `every_exif_value_template` (about line 161).
  2. **The row** (`inspector.rs`): `ExifRow` gets `pub tooltip: Option<String>` (`None` for every
     other row). `exif_rows(info: &ImageInfo, xmp_taken: Option<&str>)`: the Taken row is
     - with no `xmp_taken`: as now (`taken_text` of the embedded value), no tooltip;
     - with `xmp_taken` and
       `pw_metadata::date::capture_time_corrected(xmp, info.date_time_original.as_deref())`
       false (equal to the second, or no embedded value, C2-Q3, C2-Q4): the XMP time as `Taken`,
       no tooltip;
     - with it true: the XMP time as `TakenCorrected`, and the tooltip `CameraTime` of the
       embedded value (both written from the `YYYY:MM:DD HH:MM:SS` parts as `taken_text` does;
       a small private helper giving the parts may be added, used by `taken_text` too).
     The row keeps its place in the order (U2-Q2). A file with no other Exif value but an XMP time
     shows the Taken row alone (not `NoExif`). Update the doc comments (ADR 0020 C2).
  3. **The value arrives after the read** (C2-Q5): `ExifInspector` keeps the last `ImageInfo`
     read for its image and `xmp_taken: Option<String>`, and builds `result`'s rows with
     `exif_rows(&info, xmp_taken)`. A new `pub fn set_xmp_taken(&mut self, value: Option<&str>) ->
     bool` stores the value and, when it changed and a read result is there, builds the rows
     again; it returns whether the shown rows changed (`false` when the value changed but the rows
     came out the same, for example an XMP time equal to the embedded one, and `false` when there
     is no read result or the read failed: the `ImageInfo` is kept only from an `Ok` read). The
     new fields are plain fields with defaults, so `empty()` (used by `folder_loaded` and
     `folder_reloaded`) clears them. A new image (in `ask`) forgets the kept
     info and `xmp_taken`, so another image's time is never shown. An Exif read that comes back
     after the XMP value uses it; an XMP value that comes after the read changes the row then (the
     embedded time is shown until the folder read is in, as the orientation in ADR 0024 O1).
     `folder_loaded` and `folder_reloaded` keep doing what they do, also for the kept values.
  4. **`main.rs`**: in `follow_inspector`, after `self.exif.request(…)`, call
     `self.exif.set_xmp_taken(image.as_deref().and_then(|path| self.metadata.xmp_capture_time(path)))`
     and ask for a frame at once when it returns true. `draw_exif_rows` adds the row's tooltip to
     its value label (`on_hover_text`) when it has one; no string literal in the drawing code.
  5. **The glossary** (`docs/glossary.md` §4, after the Serial Number row): a row
     `– | corrected ("2026-10-30 15:03:12 (corrected)": Info's Taken shows a capture time, read from
     XMP, that differs from the camera's own; ADR 0020 C2, added by T377); Camera time (the tooltip
     of a corrected Taken: "Camera time: …")`.
- **Tests to add:**
  - `inspector.rs`: `exif_rows` with no XMP value is as before (the existing tests pass
    `None`); with an XMP value equal to the embedded one to the second, the Taken row is `Taken`
    without tooltip; with a different one, `… (corrected)` and the tooltip `Camera time: …` of the
    embedded time; with an XMP value and no embedded `date_time_original`, the XMP time without
    "(corrected)"; every other row has no tooltip. `ExifInspector`: `set_xmp_taken` before the
    read comes back, then the read → the corrected row; the read first, then `set_xmp_taken` →
    returns true and the row changes; the same value again → false; `None` after a value → the
    embedded row again; a new image forgets the value (its row is not corrected until its own
    value is set).
  - `inspector_text.rs`: the two new texts in `every_exif_value_template`.
  - `docs/test-inventory.md`: the counts and descriptions of `pw-loupe`'s unit tests, by script
    (`CLAUDE.md` §4).
- **Not in this task:** the sort and the filter (T376); a time zone in Info (not shown, as
  before); the metadata window (C2-Q3: no conflict notice); updating the value after RawStride's
  own write (ADR 0020 C5).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's short hand check (C2-Q10): on a copy the reviewer prepares, an ARW whose
  sidecar has another `exif:DateTimeOriginal` shows "(corrected)" with the camera time in the
  tooltip and sorts by the new time; an ARW whose sidecar has the camera's own time with
  sub-seconds and a zone does not show "(corrected)".

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0020 C2, C2-Q1–C2-Q10); waits for T376. |
| 2026-11-29 | Blocked | Cold read: doable with the named files (`ExifRow` built and `exif_rows` called only in `inspector.rs`; the borrow in `follow_inspector` and the frame order fine; the preview's Info uses the same `ExifInspector`). Worked in: the value texts' test is `every_exif_value_template`; `set_xmp_taken` returns `false` when the rows come out the same or there is no `Ok` read; `empty()` clears the new fields; a parts helper may be added; a file with only an XMP time shows the Taken row alone. Model Opus confirmed. |
| 2026-11-30 | Open | T376 is done. |
| 2026-11-30 | Ready for review | Info uses the XMP capture time and shows the camera time in a tooltip when the times differ. Added six tests and extended the text template test. The owner's hand check is pending. |
| 2026-11-30 | Done | Reviewed: done as written. The reviewer added the doc comment of `xmp_taken` (`inspector.rs`), approved by the owner; `check.ps1` after it all OK. No leftovers. The owner's hand check of C2 follows (C2-Q10, and an undone move under an Exif filter, T376). |
