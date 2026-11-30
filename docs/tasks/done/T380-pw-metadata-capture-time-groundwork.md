# T380. ADR 0020 C3b: IFD0's capture time, shifting a time, and the Xiaomi JPEG warning — Done

- **Why:** ADR 0020 C3-Q1, C3-Q11, C3-Q12 (owner, 2026-11-30, §3.3; ADR 0007 D19). What T381's
  write needs in `pw-metadata`: the capture time read where the file has it, the arithmetic of a
  shift, and the one ExifTool warning that today refuses every Exif write in a Xiaomi JPEG. Second
  task of the chain T379 → T380 → T381 → T382.
- **What the reviewer checked (2026-11-30):**
  - `crates/pw-metadata/src/read.rs`: `IMAGE_TAGS` (about line 78) asks for
    `-ExifIFD:DateTimeOriginal` only, so a Xiaomi 17 Ultra DNG (time in IFD0, no Exif IFD) has no
    capture time for the date variables and Date Created's suggestion. `exif_fields` (about line
    923) reads by `tag()` (about line 860), which takes the **first** key with the name in any group
    but XMP; `serde_json` keeps ExifTool's order (`preserve_order`), which is the order the tags are
    asked for, so `tag()`'s answer would depend on the order of `IMAGE_TAGS`. The test module has
    `object()` (about line 1029) and
    `variables_and_date_created_prefer_readable_primary_xmp_capture_time` (about line 1037).
  - `crates/pw-metadata/src/date.rs`: `IptcDate::from_exif`, `exif_local`, `checked_date` (which
    accepts year 0), `days_in_month`, `offset_text`.
  - `crates/pw-metadata/src/safe_write.rs`: `HARMLESS_WRITE_WARNINGS` (about line 589) and its
    tests (about lines 724–830: D17's and D18's lines, each alone and with others).
  - `crates/pw-metadata/tests/level_c.rs` (about line 1150): D18's real-file test on `PM-jpg.JPG`.
  - On a copy of `level-c/xiaomi_jpg.jpg` an Exif write (Orientation, Copyright or
    DateTimeOriginal alike) is answered `Warning: [minor] Entries in IFD0 were out of sequence.
    Fixed. - <path>`; only the fields written and `IFD1:ThumbnailOffset` changed, `ImageDataHash`
    and the thumbnail's bytes were the same, and the validation went from `0 79 34` to `0 25 17`.
    An XMP-only write gives no warning.
- **Crate:** `pw-metadata`. **Files:** `crates/pw-metadata/src/read.rs`,
  `crates/pw-metadata/src/date.rs`, `crates/pw-metadata/src/safe_write.rs`,
  `crates/pw-metadata/tests/read.rs`, `crates/pw-metadata/tests/level_c.rs`,
  `crates/pw-metadata/tests/safe_write.rs` (point 6),
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — the safe write.
- **What:**
  1. **IFD0's time (C3-Q1)**, `read.rs`: `IMAGE_TAGS` gets `-IFD0:DateTimeOriginal`. In
     `exif_fields`, `ExifIFD:DateTimeOriginal` and `IFD0:DateTimeOriginal` are each read by exact key
     (`object.get`), through `exif_text` and the `iim::is_blank` filter as `field` does (only spaces
     and NULs = missing). `date_time_original` is the Exif IFD's, unless that is missing or holds
     only spaces, zeros, colons and NULs while IFD0's holds something else; then, and without an
     Exif IFD value, it is IFD0's. An Exif IFD value that is invalid but not blank
     (`2026:13:04 10:00:00`) is kept, and its notice with it. SubSecTimeOriginal and
     OffsetTimeOriginal are read as before, and XMP still comes first (C2-Q7). Update the doc comment
     of `read_metadata_with_values` (about line 141). `variables.rs`, `reconcile.rs` and
     `iptc_table.rs` also say "Exif DateTimeOriginal"; they stay as they are.
  2. **Shifting a local time (C3-Q12)**, `date.rs`: `pub fn shift_local(local: &str, seconds: i64)
     -> Option<String>`: `local` in the form `YYYY:MM:DD hh:mm:ss` (read with
     `IptcDate::from_exif(local, None, None)`), the result in the same form; plain calendar
     arithmetic without a zone or summer time, and without a fraction. Spaces or NULs around `local`
     give `None` (the caller trims). `None` too when `local` does not read, when the year of
     `local` or of the result is outside 1–9999, or on overflow (checked arithmetic, no panic for
     any `i64`).
  3. **A zone (C3-Q12)**, `date.rs`: `pub fn zone_text(minutes: i16) -> Option<String>`: the form
     `±hh:mm` (`0` is `+00:00`) for −840…840 minutes (`-14:00`–`+14:00`), `None` outside.
  4. **D19**, `safe_write.rs`: `"Warning: [minor] Entries in IFD0 were out of sequence. Fixed."` is
     added to `HARMLESS_WRITE_WARNINGS`, with a bullet in its doc comment: a JPEG from a Xiaomi 17
     Ultra, whose IFD0 entries are unsorted; ExifTool sorts them on an Exif write; the values, the
     thumbnail and the image data hash are unchanged (D19, 2026-11-30). Like the others it is accepted
     for any file, since `verify_copy` checks the copy. The same warning about `ExifIFD` is **not**
     accepted (changed by point 6). The module comment (lines 19–20) and the first paragraph of the list's doc comment
     name D19 too.
  5. `date.rs`'s module comment (lines 13–15): its "nothing here writes Exif (ADR 0007 §7:
     DateTimeOriginal is never changed)" becomes: these functions compute the values of a correction
     (ADR 0020) and T381's `capture_time.rs` writes them; nothing else changes DateTimeOriginal.
  6. **Added after the review (owner, 2026-11-30; ADR 0007 §9.2 and D19 as amended).** Points 1–3 and
     5 are done and reviewed; only this point is left, and it changes point 4. Without `-a` ExifTool
     prints only the **first** warning of a write, so an accepted one hides every later one.
     - `safe_write.rs`, `write_copy`: `-a` is the first argument of the write call, before
       `plan.options`, with a comment saying why. `WritePlan` and `plan.options` are not changed,
       nor is `template_file.rs` (it refuses every warning, so the first is enough).
     - `HARMLESS_WRITE_WARNINGS`: besides the `IFD0` line, the same line for `ExifIFD`, `GPS` and
       `IFD1` (four whole entries, no pattern); every other IFD's (`SubIFD`, `InteropIFD`) is
       refused. The bullet in the list's doc comment names the four, the module comment says that
       the call has `-a` and why, and nothing says any more that the `IFD0` form alone is accepted.
- **Tests to add:**
  - `src/read.rs`: `metadata_from_objects` with `IFD0:DateTimeOriginal` only (`FileKind::Dng`) gives
    the capture time and the suggested Date Created; with both, **IFD0's key placed first in the
    JSON**, the Exif IFD's; with a blank or zero Exif IFD value and a real IFD0 value, IFD0's; with
    XMP `exif:DateTimeOriginal` besides, the XMP's; an Exif IFD value of only NULs or of only spaces
    and no IFD0 value → no time and no notice; `0000:00:00 00:00:00` in both → no suggestion and no
    notice; an invalid Exif IFD value and a good IFD0 value → the Exif IFD's, with its notice.
  - `tests/read.rs` (Windows, ExifTool): a JPEG with `-IFD0:DateTimeOriginal` only, read through
    `read_metadata` and `read_metadata_many`, gives the suggested Date Created; with both tags at
    different times, the Exif IFD's. This is what shows that the tag is asked for.
  - `date.rs`: `shift_local` by 0, ±1 s, ±3600, over midnight, over a month's end, over 28/29
    February in 2023, 2024, 1900 and 2000, over a year's end, by ±1 262 304 000 s (14 610 days) and
    back to the same text; `0001:01:01 00:00:00` − 1 s and `9999:12:31 23:59:59` + 1 s → `None`; `i64::MAX` and
    `i64::MIN` → `None`; year 0000, `""`, `2026:10:27` and garbage → `None`. `zone_text` of 0,
    120, −330, 840, −840 and of ±841, `i16::MIN`, `i16::MAX`.
  - `safe_write.rs`: D19's line alone counts as written, also together with D17's and D18's; with
    another warning, with no file written or with a failed file it does not; the `ExifIFD` form and
    another case of the letters do not. **Changed by point 6:** the `ExifIFD`, `GPS` and `IFD1`
    forms are each accepted alone and all four together; `SubIFD`'s and `InteropIFD`'s are refused,
    alone and with the four; the four with another warning after them are refused.
  - Point 6, `tests/safe_write.rs` (real ExifTool): the file's small JPEG with an APP1 Exif built in
    the test whose IFD0 is unsorted (Copyright 0x8298 before Make 0x010F; the reviewer measured
    that ExifTool 13.64 answers the IFD0 line for it). `args_plan` with `-IFD0:Orientation#=3` is
    written; the same with `-IPTC:City=` and 60 characters fails in `Stage::WriteCopy`, its reason
    holds both `Entries in IFD0` and `exceeds length limit`, and the original is byte for byte as
    it was. This test must fail without `-a`; try it and say so in the report.
  - Point 6, `level_c.rs`: the Xiaomi JPEG's test also compares the bytes of
    `-b -IFD1:ThumbnailImage` (not empty) before and after, as D19's comment says they are kept.
  - `level_c.rs` (ignored, `PW_TESTDATA`): `orientation_on_a_copy` on `xiaomi_jpg.jpg` with
    orientation 3 (before: IFD0 Orientation 6, no `XMP-tiff:Orientation`): the listings of
    `ExifTool::snapshot` before and after differ, outside `System`, `ExifTool` and `Composite`, only
    in `IFD0:Orientation` and `IFD1:ThumbnailOffset`, and the helper's own checks hold (modelled on
    D18's test). `read_metadata` of `IMG_20261026_084628.dng` (in `PW_TESTDATA` itself;
    `IFD0:DateTimeOriginal`, no Exif IFD, no Date Created) suggests `2026-10-26T08:46:28`. Run
    `.\tools\check.ps1 -Ignored`, report its result, and then the ordinary `.\tools\check.ps1`
    last (`test-output.txt` is from that run).
  - `docs/test-inventory.md`: the counts and descriptions, by script (`CLAUDE.md` §4).
- **Not in this task:** any new write of a capture time (T381); the worker (T382); `pw-raw` (T379);
  ADRs (the reviewer has written D19).
- **For the reviewer at Done:** an independent review of the diff (C3-Q14); `known-limits.md`'s "Variables: the camera's tags in other groups"
  is changed (the DNG's IFD0 time is read); `CHANGELOG.md`: a Xiaomi JPEG can be rotated and its
  Exif fields written; the filter timing test's `PW_FILTER_TIMING_DIR` (both task logs) needs nothing.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked | Added (ADR 0020 C3, C3-Q1–C3-Q14). |
| 2026-11-30 | Blocked | Cold read: doable; the warning, the validation counts and the changed keys confirmed on a copy. Worked in: a test that `IMAGE_TAGS` asks for the tag (`tests/read.rs` added to the files); the exact blank rule, with the notice cases; the reason for the exact keys; the comments that name D17 and D18; D19 is for any file, as the others; the `level_c` tests made exact; line numbers. Model Opus confirmed. |
| 2026-11-30 | Open | T379 is done. |
| 2026-11-30 | Ready for review | Added the IFD0 capture-time fallback, local shifts and offset formatting, and acceptance of the D19 warning. All eight new tests passed. The ordinary check was all OK (3137 passed, 121 ignored). The ignored check had 120 passes and one failure because PW_FILTER_TIMING_DIR was unset. That test passed separately with PW_TESTDATA as its input folder. |
| 2026-11-30 | Open | Reviewed, with an independent review (C3-Q14). Points 1–3 and 5 done as written, no defect found (`shift_local` against a calendar on 400 000 random cases); the reviewer's `check.ps1` all OK (3137 passed, 0 failed, 121 ignored), and the ignored tests of `level_c`, `read` and `safe_write` pass. D19 was wrong as decided: without `-a` ExifTool prints only the first warning, so an accepted one hid the later ones (D17 and D18 too), and the Xiaomi JPEG has the line for ExifIFD, GPS and IFD1 as well. The owner chose `-a` and the four forms. The reviewer measured `-a` on copies of 89 files: the same bytes, and more warnings only for the Xiaomi JPEG. Left: point 6 and its tests. Afterwards a new review of the diff. |
| 2026-11-30 | Ready for review | Point 6 implemented. The regression test failed without `-a` because the write reached Verify. With `-a` it fails at WriteCopy with both warnings and the original bytes intact. The Xiaomi thumbnail bytes match. The ignored check was all OK (121 passed) with the filter timing folder set to PW_TESTDATA. The ordinary check was all OK (3138 passed, 121 ignored). |
| 2026-11-30 | Done | Reviewed again: point 6 done as written, no change by the reviewer. The reviewer's `check.ps1` all OK (3138 passed, 0 failed, 121 ignored) and all 121 ignored tests passed (with `PW_FILTER_TIMING_DIR` set); six mutations of `safe_write.rs`, `read.rs` and `date.rs` were each caught, the removed `-a` by the new test. The independent review was of the first round; point 6 was reviewed by the reviewer alone. `known-limits.md` ("Variables: the camera's tags in other groups") changed, `CHANGELOG.md` has two lines. No other leftovers; no hand check of its own (after C5). |
