# T381. ADR 0020 C3c: `pw-metadata` writes the corrected capture time — Done

- **Why:** ADR 0020 §2.3–§2.5, §2.7 and C3-Q2–C3-Q10, C3-Q12, C3-Q13, C3-Q18–C3-Q23 (owner, 2026-11-30, §3.3). One
  image's capture time is shifted, its zone set, and the fields that follow it written, in one safe
  write. Third task of the chain T379 → T380 → T381 → T382; T382 gives it to the worker.
- **What the reviewer checked (2026-11-30):**
  - `crates/pw-metadata/src/edit.rs`: `write_orientation_safely` (about line 597) is the model of a
    write outside the property table: it builds a `write_plan::WritePlan { options, args, notices }`
    and calls `self.write_safely(image, &plan, checks, journal)`. `write_edits_safely` (about line
    480) is the model of one through the plan: `read_metadata_with_values`, changes on
    `read.reconciled.metadata`, `write_plan::plan(&metadata, &read.state, options.settings)`.
    `has_open_conflict` is private there. `set_if_changed` compares with `reconcile::same_value`,
    which compares dates by `to_iim` and so ignores the time of a date without a zone: not used here.
  - `crates/pw-metadata/src/read.rs`: `read_metadata_with_values` (about line 143) reads the image
    (`image_args`) and a manufacturer RAW's sidecar (`sidecar_args`, all XMP) as JSON objects with
    exact keys (`ExifIFD:DateTimeOriginal`, `XMP-exif:DateTimeOriginal`), then
    `metadata_from_objects`. `raw_sidecar`, `find_sidecars`, `exif_text` are there.
  - `crates/pw-metadata/src/verify.rs`: `Allowed::from_plan` (about line 560) allows exactly the
    keys the plan's arguments name (`-GROUP:TAG=value`), so `-IFD0:DateTimeOriginal=`,
    `-ExifIFD:CreateDate=` and `-XMP-exif:DateTimeOriginal=` need no change there. One more
    validation warning refuses the copy, and so does a key the plan does not name.
  - `date.rs`: `XmpCaptureTime`, `IptcDate::parse_exiftool`, `from_exif`, and T380's `shift_local`
    and `zone_text`. ExifTool takes `YYYY:MM:DD hh:mm:ss[.fraction][zone]` for an XMP date and
    writes `2026-10-27T15:28:37.252+02:00`.
  - Measured on copies (ExifTool 13.64): writing these fields changes only them, offsets and
    allowed keys in a Ricoh DNG, a Xiaomi DNG (IFD0), a TIFF, a Sony JPEG (D18's warning), a DxO
    JPEG (D17's) and a Xiaomi JPEG (D19's). **A new OffsetTimeOriginal** in a file with ExifVersion
    0221 adds a validation warning, and in a Xiaomi DNG makes ExifTool add an Exif IFD with
    ExifVersion, ComponentsConfiguration and ColorSpace; both would be refused.
- **Crates:** `pw-metadata`, and a test in `pw-imagecheck`. **Files:**
  `crates/pw-metadata/src/capture_time.rs` (new), `crates/pw-metadata/src/lib.rs`
  (`pub mod capture_time;` and `pub use` of point 1's three types), `crates/pw-metadata/src/read.rs`,
  `crates/pw-metadata/src/edit.rs` (`has_open_conflict` becomes `pub(crate)`),
  `crates/pw-metadata/src/date.rs` (the visibility of `exif_local`, `parse_offset` and, as needed,
  `offset_text`, and the module comment), `crates/pw-metadata/src/write_plan.rs` (doc comments only,
  about lines 28 and 688: DateTimeOriginal is never written "except by `capture_time.rs`"),
  `crates/pw-metadata/tests/capture_time.rs` (new), `crates/pw-imagecheck/tests/real_files.rs`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log). More files than the
  guideline of about eight, but four of them change by a line or a comment.
- **Model:** Opus — the safe write.
- **What:**
  1. **Types** (`capture_time.rs`, exported from `lib.rs`):
     - `CaptureTimeChange { expected: String, shift_seconds: i64, zone_minutes: Option<i16> }`
       (deriving `Clone, Debug, PartialEq, Eq`): `expected` is the local time the user was shown,
       `YYYY:MM:DD hh:mm:ss` (C3-Q2).
     - `DateCreatedChange { Moved, Left, NotPresent }`.
     - `CaptureTimeReport`, deriving `Clone, Debug, PartialEq, Eq`:
       `Written { old: String, new: String, date_created: DateCreatedChange, notices:
       Vec<WriteNotice> }`, `Unchanged`, `NoCaptureTime`, `Changed { found: String }`,
       `OutOfRange`. Only `Written` has written anything; the shell makes the texts (C4).
  2. **`ExifTool::write_capture_time_safely(&mut self, image, change: &CaptureTimeChange, options:
     &EditOptions, checks: &dyn ImageCheck, journal: &Journal) -> Result<CaptureTimeReport,
     EditError>`**. `!supports_rating(image)` is `EditError::Unsupported("the capture time cannot
     be written to …")`; a `zone_minutes` that `zone_text` refuses is `EditError::Unsupported`;
     neither reads the file.
  3. **The read:** once, the objects `read_metadata_with_values` reads, plus, for the image,
     `-ExifIFD:CreateDate`, `-ExifIFD:OffsetTimeDigitized` and `-ExifIFD:ExifVersion` (only in this
     read, so other reads stay as they are). Split `read_metadata_with_values` so both use the same
     code; no second ExifTool call per file. The shared part is a `pub(crate)` function that takes the
     extra image arguments and gives the kind, the file's object, the sidecar's object (if any) and
     `(MetadataRead, VariableValues)`; `exif_text` becomes `pub(crate)`. The **primary XMP** is a RAW's sidecar (none: no XMP)
     and the file's own XMP otherwise; the camera XMP inside a RAW is never used here. Exif keys
     are read exactly, with surrounding spaces and NULs trimmed; a missing, blank or zero value
     counts as no time.
     - `exif_time`: the Exif IFD's value, or IFD0's when that is missing or blank (T380's rule: an
       invalid, non-blank Exif IFD value is kept and gives no time), read with `from_exif`.
     - `old`: the primary XMP `exif:DateTimeOriginal`'s local time when it reads, otherwise
       `exif_time` (C3-Q3). When neither reads: `NoCaptureTime`.
     - `old != expected` (also an `expected` in another form): `Changed { found: old }` (C3-Q2). So
       a retry **with the same `expected`** never shifts twice (C3-Q13).
     - **A malformed XMP date** (C3-Q18, C3-Q19): a value that is not a JSON string, or any key in
       the same object that is the tag's key with more text after it that does not begin with `-`
       (a qualifier: `XMP-exif:DateTimeOriginalNote`, `…Original_x`), beside a value or without one
       (C3-Q19 as extended in the review). It
       gives no time; ExifTool would keep the old time beside the new one, without a warning.
     - A shift of 0 without a zone: `Unchanged` (C3-Q12), whatever the forms hold.
     - Then `new = shift_local(old, shift_seconds)`; `None`: `OutOfRange` (C3-Q12).
     - XMP dates are read with `IptcDate::parse_exiftool`, trimmed of spaces and NULs as
       `XmpCaptureTime::parse` does, and keep their own `Zone`: `Z` stays `Z`
       in every XMP value written (`XmpCaptureTime` would make it `+00:00`). `Z` and `+00:00` are the
       same zone in every comparison of zones or values below (C3-Q20): a given `+00:00` leaves a
       `Z` as it is. SubSecTimeOriginal and
       OffsetTimeOriginal are read one by one: a bad one counts as missing and is no error.
  4. **What is written.** "Already there" compares parsed values (for XMP), or trimmed texts (Exif);
     a value without seconds equals one with `:00`. An argument whose value is already there is left
     out; when nothing is left the report is `Unchanged` and nothing is written. The zone below is
     `zone_text(zone_minutes)`.
     - **Exif** (JPEG, TIFF, DNG; never a RAW): `ExifIFD:DateTimeOriginal` and
       `IFD0:DateTimeOriginal`, each when its key exists, also with a blank or different value,
       become `new`; a missing one is not created (C3-Q5).
     - **XMP `exif:DateTimeOriginal`**, as `YYYY-MM-DDThh:mm:ss[.fraction][zone]`
       (`IptcDate::to_xmp`, like every XMP value here; measured: ExifTool 13.64 stores it as it stores
       its own form). A RAW's sidecar
       gets it (made when missing, C3-Q4) when `new` differs from `old`, or a zone is given that is
       not the one in use (the XMP value's, otherwise a valid Exif OffsetTimeOriginal); otherwise
       nothing, so a RAW without anything to change gets no sidecar (C3-Q12). Another file gets it
       when its key exists in the XMP (C3-Q5), or when the zone has nowhere else to go (below). The
       fraction and the zone are the XMP value's own when it was readable; for a RAW a missing one
       comes from Exif SubSecTimeOriginal and OffsetTimeOriginal, and so they do for a value that is
       created or was not readable. A given zone replaces the zone.
     - **Malformed:** when the primary XMP's `exif:DateTimeOriginal` is malformed (point 3: an
       rdf:Seq, a qualifier), ExifTool cannot write it without a warning the safe write refuses, or
       writes a second element silently: the call is `EditError::Unsupported` (the XMP capture time is malformed),
       after the `Changed` and `OutOfRange` checks, and nothing is written.
     - **OffsetTimeOriginal** (JPEG, TIFF, DNG, only with a zone given, C3-Q8): written when
       `ExifIFD:OffsetTimeOriginal` exists, or when the file has a DateTimeOriginal key in the Exif
       IFD or IFD0 and `ExifIFD:ExifVersion` is four digits ≥ 0231. Otherwise XMP
       `exif:DateTimeOriginal` is created if missing and carries the zone. ExifVersion and
       OffsetTime are never written.
     - **Digitized** (C3-Q6): `ExifIFD:CreateDate` (not in a RAW), and in the primary XMP
       `exif:DateTimeDigitized` and `xmp:CreateDate`. Each **follows** when it exists and its date
       and local time, to the second, equal `old` or `exif_time`, also when its own argument is left
       out because the time is already there; otherwise it is untouched. An XMP value without
       seconds, without a time or malformed is not equal. It becomes `new` with its own fraction
       and zone. With a zone given: a following XMP value that has a zone gets the given one, and
       `ExifIFD:OffsetTimeDigitized`, when it exists and is not blank and CreateDate follows, too.
       None is ever created.
     - **Date Created** (C3-Q9), `photoshop:DateCreated` in `read.reconciled.metadata`, also a value
       that comes from IIM or from a RAW's camera XMP (it is then written to the sidecar): no value
       → `NotPresent`, but `Left` when the reconciliation has a `Notice::Unreadable` or `Notice::Refused` for it from
       the primary XMP, or when it has a qualifier there (point 3), also when IIM or a RAW's camera XMP
       gave a value (C3-Q18, C3-Q19). A value with an `Open` conflict, without seconds,
       without a time, or whose date and local time differ from `old` → `Left` (untouched).
       Otherwise `Moved`: it becomes `new` with its own fraction, and the given zone when one is
       given (also when it has none), otherwise its own. It is compared with the old `IptcDate` by
       `==` and set with `Metadata::set`, so that `write_plan::plan` writes it (XMP, IIM, checksum).
       A value that would stay the same is not set (a shift of 0 and the zone it has); it is still
       `Moved`. A **suggested** Date Created is not a value. Setting it makes the plan do what it does
       for any edit: bring other properties' XMP and IIM in line, the settings (`create_iim`), and
       an IIM Time Created without a zone is removed (ADR 0007 §7, Q3; shifting back does not
       restore it). This is intended; when Date Created is not set, none of it happens.
     - Never written: IIM Digital Creation Date (2:62, 2:63; C3-Q10), ModifyDate, SubSecTime*,
       OffsetTime, GPS, maker notes, the RAW file.
     Then **one** `WritePlan`: `write_plan::plan(…)`'s options, args and notices (an empty plan when
     Date Created is not set), with the arguments above appended, and one `write_safely` call.
  5. The choice of what to write is a plain function of the read fields and the change, without
     ExifTool, so it is unit-tested. It is kept apart from ExifTool's wording, so that ADR 0032
     (replacing ExifTool; its trial period Q-E11 runs both backends) can swap the two ends without
     touching the rules:
     - **In:** a small struct of the read fields (for example `CaptureFields`): whether the file is a
       RAW; the Exif IFD's and IFD0's DateTimeOriginal, CreateDate, the sub-seconds and offsets and
       ExifVersion, each `Option<String>` (trimmed; `Some("")` is a key that exists and is blank);
       the primary XMP's three dates, each missing, a text or malformed (an enum); Date Created's
       `Option<IptcDate>`, whether it has an `Open` conflict, and whether it must be left (point 4).
       One small function fills it from ExifTool's JSON objects and the `MetadataRead`. The rules
       never see a JSON key.
     - **Out:** an enum: a stop with its report (`NoCaptureTime`, `Changed`, `Unchanged`,
       `OutOfRange`); malformed (the caller makes the `EditError`); or a write with `old`, `new`,
       `edits: Vec<FieldEdit>`, the `DateCreatedChange`, and the `Option<IptcDate>` to set. It is
       `Unchanged` when `edits` is empty and there is no date to set. **Date Created is never a
       `FieldEdit`:** the caller sets it and calls `write_plan::plan`, or IIM and the checksum would
       be missed. `FieldEdit { group, tag, value }` has the group and tag as the writer names them,
       such as `ExifIFD` / `DateTimeOriginal`, and a non-empty value (nothing is ever removed): the
       stored text for Exif, `to_xmp` for XMP. It is not a finished `-GROUP:TAG=value` string; one
       small function makes those, with no `#`, quoting or escaping (the values hold no backslash or
       line break), appended to the `WritePlan`'s args. The unit tests of point 4's bullets assert
       on this result.
     - `verify.rs` is not changed (see "Not in this task"); its allowed keys keep coming from the
       arguments. Changing that is a step of ADR 0032's writing.

     The module comment describes points 2–4 with the question numbers; `date.rs`'s module comment:
     T380 named the writer in lines 13–15; line 16's "There is no writer." is corrected. `WriteReport::Written` gives `Written` with the plan's notices,
     `Unchanged` gives `Unchanged`.
- **Tests to add:**
  - `capture_time.rs` (unit, no ExifTool): each bullet of point 4, the cases named in it, and:
    XMP and Exif times that differ in a JPEG (both become XMP's time + shift); a CreateDate equal
    to `exif_time` but not to a corrected `old`; a scanned film (CreateDate years later) left; the
    zone alone (shift 0); a zone that is there already → nothing; a blank DateTimeOriginal in Exif
    with a readable XMP time; XMP `exif:DateTimeOriginal` a date alone; XMP as a list (Exif used for
    `old`; `Unsupported`), and a Digitized list (untouched); `Z` kept; a bad SubSec or Offset beside a good time; a zone-less
    Date Created moved within the day without a zone given, and with one; Date Created unreadable in
    XMP; one from a RAW's camera XMP; a RAW with shift 0, without a zone, with the zone in use and
    with another; ExifVersion `0230`, `0231`, `0232`, missing, not digits; `Changed`,
    `NoCaptureTime` (also an invalid Exif IFD time beside a good IFD0 one), `OutOfRange`; a `Z` with
    `+00:00` given (shift 0: nothing; a shift: `Z` kept), in XMP and in Date Created; a qualifier at each of
    the three XMP dates and at Date Created; a Date Created list in the primary XMP, with a value from IIM,
    from camera XMP and with neither → `Left`, the other edits made.
  - `capture_time.rs` (unit): JSON objects → the struct (a missing key and a blank one, NULs and
    spaces, a list, a qualifier, a RAW with and without a sidecar, camera XMP not used); the list →
    the exact arguments.
  - `tests/capture_time.rs` (Windows, ExifTool; files made as `tests/edits.rs` and
    `tests/sidecar.rs` make theirs): a JPEG with Exif and XMP times, IPTC IIM and Date Created
    shifted over midnight (all forms read back with ExifTool, the IIM checksum current, sub-seconds
    kept, ModifyDate, SubSecTime, OffsetTime and GPS unchanged); shifting back (`expected` = the first
    `new`) gives every date as before (for this file, whose forms agree); a zone-less Date Created +1 h within the day is written in
    XMP, and an IIM 2:60 without a zone is removed; a second call with the same `expected` is
    `Changed` and leaves the bytes as they are; a JPEG with ExifVersion 0221 and a zone (zone in XMP,
    Exif without OffsetTimeOriginal); a RAW without a sidecar (the small JPEG with Exif, sub-seconds
    and zone, renamed `.ARW`; the sidecar is created with both in the value, **the RAW's bytes and
    modification time unchanged**), and one with a sidecar (other content kept, `xmp:CreateDate`
    follows); `read_folder_values` gives the new time for the files with an XMP time, and
    `read_metadata`'s suggested Date Created the new time for a file without Date Created; a sidecar
    with the time as an rdf:Seq, and one with it qualified (`rdf:value` and a field of another
    namespace), are `Unsupported` and unchanged; a JPEG with Date Created as an rdf:Seq in XMP and a value in
    IIM is `Written` with `Left`, Date Created's XMP and IIM unchanged; `create_iim` with a moved Date
    Created makes its IIM form; `zone_minutes` of ±841 and a file kind that is not supported are
    `Unsupported` and unchanged; `NoCaptureTime`, `OutOfRange` and
    `Unchanged` leave no sidecar and the bytes unchanged; a read-only JPEG, and a RAW's read-only
    sidecar, are `EditError::Write` at `Stage::Precheck` (as `a_read_only_jpeg_fails_in_precheck`)
    and unchanged.
  - `pw-imagecheck/tests/real_files.rs` (ignored, `PW_TESTDATA`), with the real check on copies of
    `level-c/xiaomi_dng.dng`, `level-c/TN002363.DNG`, `level-c/PM-jpg.JPG`,
    `level-c/xiaomi_jpg.jpg`, `handtest/TN005701_DxO.jpg` and `TN002683.tif` (the samples are read-only: clear it on
    the copies): a shift of 1 h and a zone of +02:00 gives `Written` for every file, the same
    `ImageDataHash`, PM-jpg's handwritten Date Created `Left`,
    the TIFF's `Moved` (its `xmp:CreateDate` keeps its fraction and OffsetTimeDigitized follows), and `pw_raw::inspect` gives the new
    time. Back (`expected` = the first `new`, −3600 s, no zone): every local time is the original
    one; a zone or an XMP time that was added stays. Run `.\tools\check.ps1 -Ignored`, report its
    result, and then the ordinary `.\tools\check.ps1` last; a file that is refused is reported, not
    skipped.
  - `docs/test-inventory.md`: the counts and descriptions, by script (`CLAUDE.md` §4).
- **Not in this task:** the worker, the shell (T382); the window, the texts and the preview list
  (C4, C5); a new write warning or a change in `verify.rs` (if one is needed, stop and report).
- **For the reviewer at Done:** an independent review of the diff (`docs/tasks/README.md`); leftover:
  a DNG whose only time is in its preview's Exif shows a time but is `NoCaptureTime`,
  as is a malformed Exif time, and a capture time written as a list or with a qualifier is refused (as `Changed` or as
  unsupported); an ordinary edit of a qualified Date Created is not looked at here; C3-Q21, C3-Q22 and C3-Q23
  (`known-limits.md`, all of these); no
  `CHANGELOG.md` line (nothing uses it until C5).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked | Added (ADR 0020 C3, C3-Q1–C3-Q14). |
| 2026-11-30 | Blocked | Cold read, with writes on copies (ExifTool 13.64): doable. Worked in: Date Created compared by `==`, not `same_value` (a zone-less one would not have been written); a time written as a list is `Unsupported`; when a RAW is `Unchanged`; `Z` kept; the zone of a Date Created without one (C3-Q9); the plan's own effects and 2:60 (ADR 0007 Q3) named; unreadable and camera-XMP Date Created; "follows" defined once; bad sub-seconds or zone; the tests' fixtures, read-only samples and "back"; visibility and comments. Size accepted. Model Opus confirmed. |
| 2026-11-30 | Blocked | Owner asked (ADR 0032 is expected to be accepted): point 5 now keeps the rules apart from ExifTool: a struct of read fields in, a neutral `FieldEdit` list out, one converter to `-GROUP:TAG=value`. `verify.rs` unchanged. |
| 2026-11-30 | Open | T380 is done. |
| 2026-11-30 | Open | Second cold read, of point 5 as rewritten (it should have come before Open), with writes on copies: doable with the named files; T380's `-a` breaks none of the six samples (hand-built writes; only accepted warnings, no more validation warnings). Worked in: point 5's result (an enum; Date Created never a `FieldEdit`) and input; ISO XMP values; three types; visibility; `date.rs` line 16; the missing tests. The owner's decisions C3-Q18 (a Date Created list), C3-Q19 (a qualified XMP date) and C3-Q20 (`Z` and `+00:00`). One task kept; Model Opus confirmed. |
| 2026-11-30 | Ready for review | Added the safe capture-time write, its Exif/XMP field rules, and the Date Created edit through the ordinary IPTC plan. The six camera-file round trips preserved the image data hash. Both checks ran with the C locale and incremental compilation disabled for the process. The initial ignored check needed `PW_FILTER_TIMING_DIR`, set to `PW_TESTDATA` for the passing rerun.<br>Ignored check, 122 passed, 0 failed.<br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files bfdc4f83218f7d32919efd7ad740b7b819288ce69e02ccd5e1051e16a7a17c31`<br>`Tested state at end:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files bfdc4f83218f7d32919efd7ad740b7b819288ce69e02ccd5e1051e16a7a17c31`<br>`Tested state: unchanged during the run`<br>Ordinary check, 3159 passed, 122 ignored, 0 failed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files bfdc4f83218f7d32919efd7ad740b7b819288ce69e02ccd5e1051e16a7a17c31`<br>`Tested state at end:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files bfdc4f83218f7d32919efd7ad740b7b819288ce69e02ccd5e1051e16a7a17c31`<br>`Tested state: unchanged during the run`<br>Both checks returned the same summary.<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-11-30 | Open | Review: sent back. `files` and `HEAD` of `.\tools\test-state.ps1` equal the row above, so the ignored run was not repeated, only the new ignored test by name: OK. The reviewer's `.\tools\check.ps1` (ordinary): all OK, 3159 passed, 122 ignored, 0 failed. Independent review (`/code-review`) done: 8 findings, the first three measured with ExifTool 13.64 (two capture times after the write, no warning, for an `rdf:value` alone and for a `_x` qualifier). **Left to do:** (1) `OffsetTimeDigitized` in the blank form `"   :  "` is trimmed to `:` and gets the given zone: blank is only spaces, colons and NULs, as in `from_exif`; with a test. (2) C3-Q19 as extended (owner, 2026-11-30; point 3 changed): also a qualifier without the tag's own value, for all four dates; `xmp_present` in `read.rs` keeps its own rule. Unit tests of both forms at each of the four dates, and one test of each with ExifTool (a sidecar, `Unsupported` and unchanged). (3) Tests of Date Created's protection through `capture_fields` (the present one calls `xmp_date`, which Date Created does not use): a qualifier, `Notice::Refused`, each → `Left`. (4) `real_files.rs`, back: also `ExifIFD:CreateDate`, `exif:DateTimeDigitized`, `xmp:CreateDate` and Date Created have their original local times, in every file that has them. (5) Unit tests: an Exif value without seconds equals `:00`; a RAW whose zone in use comes from the XMP and differs from Exif's. (6) `write_plan.rs`, both comments: `capture_time.rs` also writes ExifIFD CreateDate and OffsetTimeDigitized. Then the whole ignored run and the ordinary check again. Decided as known limits: C3-Q21, C3-Q22, C3-Q23. Not required: an `assert!` in the real-file test stops the remaining files. |
| 2026-11-30 | Ready for review | Addressed all six review items. Blank digitized offsets are kept. Qualified XMP dates with and without a base value are protected under C3-Q19, including Date Created with a qualifier or a refusal notice. The real-file test checks that the original local times return in the digitized and Date Created fields on all six copies. Added the Exif seconds and RAW zone cases and updated the write-plan comments. Both checks used the C locale, `PW_FILTER_TIMING_DIR` set to `PW_TESTDATA`, and incremental compilation disabled for the process.<br>Ignored check, 122 passed, 0 failed.<br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files b9603d096604f0f5e0ca38456fb227a01e9950c1125b61336cb1c18490d6a335`<br>`Tested state at end:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files b9603d096604f0f5e0ca38456fb227a01e9950c1125b61336cb1c18490d6a335`<br>`Tested state: unchanged during the run`<br>Ordinary check, 3159 passed, 122 ignored, 0 failed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files b9603d096604f0f5e0ca38456fb227a01e9950c1125b61336cb1c18490d6a335`<br>`Tested state at end:`<br>`Tested state: HEAD 00d90c0d01ff749173ea0b6843c2e1ba286c9dfd`<br>`Tested state: files b9603d096604f0f5e0ca38456fb227a01e9950c1125b61336cb1c18490d6a335`<br>`Tested state: unchanged during the run`<br>Both checks returned the same summary.<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-11-30 | Done | Reviewed again: all six points done as written, no change by the reviewer. `HEAD` and `files` equal the row above, so the whole ignored run (122 passed) was not repeated; the new ignored test by name: OK. The reviewer's ordinary `.\tools\check.ps1`: all OK, 3159 passed, 0 failed, 122 ignored, unchanged during the run. A second independent review (`/code-review`), five findings. Owner, 2026-11-30: C3-Q21 extended (qualifiers ExifTool gives no key of their own; measured by the reviewer) and C3-Q22 extended (a RAW's sub-seconds; from the code); two test gaps accepted (in `test-inventory.md`), and the `-<language>` test uses a key the review did not see ExifTool 13.64 give for these dates (accepted). Leftovers: five items in `known-limits.md` ("Correcting the capture time"). No `CHANGELOG.md` line (nothing uses it until C5); no hand check of its own (after C5). |
