# T379. ADR 0020 C3a: `pw-raw` reads the capture time in IFD0 — Done

- **Why:** ADR 0020 C3-Q1 (owner, 2026-11-30, §3.3). A Xiaomi 17 Ultra DNG has its DateTimeOriginal
  (0x9003) in IFD0 and no Exif IFD. `pw_raw::inspect` does not read it there and takes the time of
  the embedded preview's Exif, which is one second later in two of the owner's five files. C3 will
  write IFD0's time, so Info, the sort, the filter and the import must read the same one (an
  import of such a DNG may take a time one second other than before, C3-Q1). First task of the
  chain T379 → T380 → T381 → T382.
- **What the reviewer checked (2026-11-30):** `crates/pw-raw/src/tiff.rs`: `DATE_TIME_ORIGINAL` is
  read only in `read_exif_ifd` (about line 244). `inspect_tiff` (about line 345) matches IFD0's
  tags with `if is_ifd0` (as `CAMERA_SERIAL_NUMBER`), reads the Exif IFDs after its loop over the
  IFDs, and later fills what is missing from the largest preview that has an Exif block
  (`fill_from_exif_tiff`, about line 280) when the exposure time or the make is missing (RW2, and
  the Xiaomi DNG). `lib.rs`'s tests (about line 541) have `exif_serial_tiff`, `ascii_entry` and
  `put_ifd`, which build a small TIFF. A Nikon NEF also has the tag in IFD0.
- **Crate:** `pw-raw`. **Files:** `crates/pw-raw/src/tiff.rs`, `crates/pw-raw/src/lib.rs` (the doc
  comment of `date_time_original` and the tests), `crates/pw-raw/tests/real_files.rs`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — C3-Q14 (owner): the order of three sources the sort, the filter and Info share.
- **What:**
  1. `inspect_tiff`: the time is the Exif IFD's, otherwise IFD0's 0x9003, otherwise the embedded
     preview's Exif. "The Exif IFD" is any the code reads today, in today's order, the first time
     that is not blank winning. IFD0 is the first IFD only; a SubIFD's or a later IFD's 0x9003 is
     not read. The preview is read exactly when it is today (the exposure time or the make is
     missing, the largest preview with an Exif block); a missing or blank time alone does not cause
     a preview read.
  2. **Blank:** one helper beside `serial_text`, used wherever the time is taken: after
     `Parser::ascii` every character is a space, `0`, `:` or NUL. A blank value counts as missing in
     every step, so the next source is used. Any other text counts as a time, as stored. When every
     source is blank, the value is the first blank one in the order of point 1, as stored, so Info
     shows what it showed before; no source at all is `None`.
  3. `fill_from_exif_tiff` (a JPEG's Exif, a RAF's, a preview's): the same order inside its own TIFF
     structure, Exif IFD then its IFD0, also when IFD0's 0x9003 comes before the Exif IFD pointer. A
     time `info` already has that is not blank is kept. Its signature and callers stay.
  4. `lib.rs`: the doc comment of `ImageInfo::date_time_original` names the order and says that the
     text is cut at NUL and trimmed.
- **Tests to add:**
  - `lib.rs`, with a helper of its own that can leave out the Exif IFD pointer altogether (the
    Xiaomi case; IFD0 keeps 0x0100 and 0x0101, or `inspect_tiff` finds no image data; `put_ifd` is
    not changed): IFD0 only, without an Exif IFD; Exif IFD only; both, different → the Exif IFD's;
    the Exif IFD's `0000:00:00 00:00:00` or blanks and IFD0's real time → IFD0's; both blank → the
    Exif IFD's as stored; neither → `None`; 0x9003 only in a SubIFD, and only in IFD1 (the test
    patches IFD0's next-IFD field) → `None`.
  - A magic-42 TIFF without an Exif IFD, whose IFD0 has the time and 0x0201/0x0202 pointing at a
    JPEG made with `jpeg_with_exif_tiff`, with an Exif time one second later → IFD0's; the same
    without IFD0's time → the preview's; an RW2 as in
    `embedded_jpeg_body_serial_number_wins_over_ifd0` with the time only in the preview → as before;
    IFD0's time and a preview with a time only in its own IFD0 → the file's IFD0's.
  - A JPEG whose Exif has the time only in IFD0; one with a blank Exif IFD time and a real IFD0
    time; one with IFD0's 0x9003 written before the Exif IFD pointer (an unsorted IFD) and a
    different Exif IFD time → the Exif IFD's.
  - `tests/real_files.rs` (ignored, `PW_TESTDATA`): `IMG_20261026_084628.dng` gives
    `2026:10:26 08:46:28` and `IMG_20261026_091722.dng` gives `2026:10:26 09:17:22` (the previews
    say :29 and :23). Both lie in the folder `PW_TESTDATA` is set to on the owner's machine. Run
    `.\tools\check.ps1 -Ignored`, report its result, and then the ordinary `.\tools\check.ps1`
    last (`test-output.txt` is from that run).
  - `docs/test-inventory.md`: the counts and descriptions, by script (`CLAUDE.md` §4).
- **Not in this task:** `pw-metadata` (T380); writing anything; sub-seconds and zones.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked | Added (ADR 0020 C3, C3-Q1–C3-Q14). |
| 2026-11-30 | Blocked | Cold read: doable with the named files. Worked in: a time blank in every source stays as stored (the point making it `None` would have changed Info, without a decision); which Exif IFD and when the preview is read; one exact "blank" helper; the test helper without an Exif IFD, the SubIFD and IFD1 cases and the unsorted JPEG; how the ignored tests are run; the import. Model Opus confirmed. |
| 2026-11-30 | Open | Chain review (T379–T382): the order is right, each task leaves a working tree, and the written value reads back the same in the folder read, `read.rs` and T381. Worked in: T381 a TIFF sample, `exif_time` by T380's rule, XMP trimmed, what a retry is; T380 the independent review; ADR 0007 §6.3's exception; ADR 0020 §2.3. For C4 and C5 (in their plan rows): the kept embedded times, a fixed `expected`, the embedded reader's order, the waits and the texts. |
| 2026-11-30 | Ready for review | Implemented capture-time precedence with seven unit tests and a real-file test covering both Xiaomi DNGs. The ordinary check was all OK (3131 passed, 119 ignored). The full ignored run passed 118 tests including the Xiaomi test. The filter timing test passed on rerun with `PW_FILTER_TIMING_DIR` set to the configured RAW folder. |
| 2026-11-30 | Done | Reviewed: done as written, no change by the reviewer. `check.ps1` run again by the reviewer: all OK (3131 passed, 0 failed, 119 ignored); the 7 ignored `pw-raw` real-file tests passed; the full ignored run was not repeated. The time `pw-raw` reads equals ExifTool's (the Exif IFD's, otherwise IFD0's) for all 79 files directly in `PW_TESTDATA`; five mutations of `tiff.rs` were each caught by the new tests. The filter timing test needs `PW_FILTER_TIMING_DIR` (`docs/test-inventory.md`), nothing to do with this task. No leftovers; no hand check of its own (after C5). |
