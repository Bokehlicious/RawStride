# T375. ADR 0020 C2a: `pw-metadata` reads the XMP capture time — Done

- **Why:** ADR 0020 §2.6, C-Q8 and C2-Q1–C2-Q4, C2-Q7 (answered by the owner, ADR 0020 §3.2). A
  corrected capture time lives in XMP `exif:DateTimeOriginal` (a RAW's sidecar, or the XMP inside
  a JPEG, TIFF or DNG) and is used before the embedded Exif value. This task reads it in the
  folder's batch read and gives it to the shell, decides when it counts as "corrected", and makes
  the date variables and the Date Created suggestion take it. First task of the chain T375 → T376
  → T377; T376 (the sort and the filter) and T377 (Info) use what this task adds.
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-metadata/src/lib.rs`: `FolderValues` (about line 223) holds `ratings` and
    `orientations`; `ExifTool::read_folder_values` (about line 312) runs one ExifTool call with
    `-T -f -FileName -XMP-xmp:Rating -XMP-xmp:Label -XMP-tiff:Orientation#` on each image's
    `rating_file` (the sidecar of a RAW, the file itself for DNG, JPEG and TIFF) that exists, and
    reads the tab-separated columns; `-f` prints `-` for a missing tag.
  - `crates/pw-metadata/src/worker.rs`: `Event::RatingsRead { id, result, orientations }` (about
    line 169) is built in `Request::Read` (about line 1060), with `orientations` empty when the
    read fails. In `pw-loupe`, `src/metadata.rs` matches it in two arms of `MetadataCache::apply`
    (about lines 1572 and 1600, fields named without `..`), ignores it in a third (about line
    1660, `{ .. }`), and builds it in its tests (about ten `worker.events.push_back(
    WorkerEvent::RatingsRead { … })`).
  - `crates/pw-metadata/src/date.rs`: `IptcDate::parse_exiftool` (about line 122) reads ExifTool's
    print form of an XMP date (`2026:10:27 14:28:37.252+02:00`, also `2026:10:27 14:28`,
    `2026:10:27`, with or without `Z` or `±hh:mm`) into an `IptcDate` whose `time` has `second`,
    `fraction` and `zone` only when given; `IptcDate::from_exif` (about line 247) reads an Exif
    DateTimeOriginal `YYYY:MM:DD hh:mm:ss`, `Err(DateError::Empty)` for zeros or blanks.
  - `crates/pw-metadata/src/read.rs`: both ExifTool calls use `-XMP:all` (`JSON_OPTIONS`, about
    line 66) and `-n`, so the JSON object of the sidecar (RAW) or of the file (DNG, JPEG, TIFF)
    already holds `"XMP-exif:DateTimeOriginal"` when the XMP has it; `tag()` (about line 846)
    skips every `XMP*` group, so `exif_fields` (about line 909) reads only the embedded Exif.
    `metadata_from_objects` (about line 335) picks the primary XMP object by kind (the sidecar for
    `FileKind::Raw`, the file otherwise), builds `VariableValues::of(image,
    exif.date_time_original, make, model)` (about line 410) and calls `reconcile(Readings { …,
    exif })`, whose `suggest_date_created` (`reconcile.rs` about line 731) reads
    `exif.date_time_original`, `sub_sec_time_original` and `offset_time_original`.
  - `crates/pw-metadata/src/variables.rs`: `VariableValues::of` (about line 45) reads its
    `date_time_original` with `IptcDate::from_exif(text, None, None)`.
  - `crates/pw-metadata/tests/sidecar.rs`: `image_with_sidecar` (about line 75) writes a fake
    image and a sidecar whose `rdf:Description` holds the given attributes, with only the `xmp`
    and `tiff` namespaces declared; the T230 tests (about lines 96–180) read it with
    `read_folder_values` (Windows only, ExifTool needed).
- **Crates:** `pw-metadata` (and, only so the workspace builds, `pw-loupe`'s `src/metadata.rs`).
  **Files:** `crates/pw-metadata/src/date.rs`, `crates/pw-metadata/src/lib.rs`,
  `crates/pw-metadata/src/worker.rs`, `crates/pw-metadata/src/read.rs`,
  `crates/pw-metadata/src/variables.rs` (doc comments only: the module comment, about line 22, and
  `VariableValues::of`'s, about line 42, say the capture time is the XMP one when there is one),
  `crates/pw-metadata/tests/sidecar.rs`, `crates/pw-loupe/src/metadata.rs` (point 4 only),
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — more than one crate (the worker's event is matched in `pw-loupe`), the
  folder read the shell's sort, filter and Info depend on.
- **What:**
  1. **The value (C2-Q2)**, in `date.rs`: a public type
     `XmpCaptureTime { pub local: String, pub fraction: Option<String>, pub offset: Option<String> }`
     (deriving `Clone, Debug, PartialEq, Eq`) with
     `pub fn parse(exiftool_text: &str) -> Option<XmpCaptureTime>`:
     - read with `IptcDate::parse_exiftool` (surrounding spaces and NUL trimmed first);
     - `None` when it fails (malformed, empty, zeros), when it has no day or no time (`2026:10:27`
       alone, C2-Q2), so the embedded time is used;
     - `local` is the Exif form `YYYY:MM:DD hh:mm:ss` of the date and local time, with seconds
       `00` when the value has none; the zone is never applied to the time;
     - `fraction` is the time's `fraction` as read; `offset` the zone as Exif writes
       OffsetTimeOriginal: `±hh:mm`, and `+00:00` for `Z`.
     Add a line to the module comment: this type reads the XMP form of DateTimeOriginal (ADR 0020
     C2); nothing here writes it.
  2. **"Corrected" (C2-Q3, C2-Q4)**, in `date.rs`: `pub fn capture_time_corrected(xmp_local: &str,
     embedded: Option<&str>) -> bool`: `true` only when `embedded` (spaces and NUL trimmed at both
     ends) reads with `IptcDate::from_exif(embedded, None, None)` and its date and time, written
     as `YYYY:MM:DD hh:mm:ss`, differ from `xmp_local`. A missing, empty, zero or malformed
     embedded value gives `false` (C2-Q4: nothing to compare with). Sub-seconds and zone never
     count (they are not in `local`). The shell (T377) calls this function; the rule lives only
     here.
  3. **The batch read (C2-Q1)**, in `lib.rs`: `FolderValues` gets
     `pub capture_times: HashMap<PathBuf, String>` with a doc comment: the `local` form of the
     XMP `exif:DateTimeOriginal` of the images whose rating file holds a readable one (point 1);
     others absent. `read_folder_values` adds `-XMP-exif:DateTimeOriginal` as the fifth column
     (after the orientation; without `#`, so ExifTool prints its date form) and fills
     `capture_times` with `XmpCaptureTime::parse(col).map(|t| t.local)`; `-` and unreadable values
     are left out. Nothing else in the read changes (the same files, one call). Update the doc
     comments of `FolderValues` and `read_folder_values` (ADR 0020 C2).
  4. **The worker** (`worker.rs`): `Event::RatingsRead` gets
     `capture_times: HashMap<PathBuf, String>` after `orientations`, with a doc comment like
     `orientations`'s (read in the same call, ADR 0020 C2; empty when the read failed), filled from
     `values.capture_times`, empty in the `Err` arm. In `pw-loupe/src/metadata.rs`, **only so the
     workspace builds:** the two `apply` arms name the new field as `capture_times: _` (T376 uses
     it), and every test that builds `WorkerEvent::RatingsRead` gets
     `capture_times: HashMap::new()` (nine `worker.events.push_back(…)` and two direct
     `cache.apply(WorkerEvent::RatingsRead { … })`, about lines 2614 and 2701). No other change in `pw-loupe`.
  5. **The variables and the Date Created suggestion (C2-Q7)**, in `read.rs`'s
     `metadata_from_objects`: read `XMP-exif:DateTimeOriginal` from the **primary XMP object only**
     (the sidecar for a RAW, `None` for a RAW without one; the file object for DNG, JPEG and TIFF;
     never the camera XMP inside a RAW), as a JSON string, with `XmpCaptureTime::parse`. `tag()`
     skips `XMP*` groups, so read it with a direct `object.get("XMP-exif:DateTimeOriginal")`. A
     value that cannot be read gives no notice (C2-Q2). When it gives a value:
     - `VariableValues::of` gets its `local` instead of the Exif `date_time_original`;
     - the `ExifFields` given to `reconcile` (not the one given to `file_state`) has
       `date_time_original` = `local`, `sub_sec_time_original` = its `fraction` or, when it has
       none, the Exif value, and `offset_time_original` = its `offset` or, when it has none, the
       Exif value (C2-Q7).
     Without a readable XMP value everything is as before. Update the doc comment of
     `read_metadata_with_values` (the capture time is the XMP one when there is one).
- **Tests to add:**
  - `date.rs` (unit): `XmpCaptureTime::parse` of `2026:10:27 14:28:37.252+02:00` gives local
    `2026:10:27 14:28:37`, fraction `252`, offset `+02:00`; `2026:10:27 14:28:37` gives no fraction
    and no offset; `2026:10:27 14:28` gives local `…14:28:00`; `2026:10:27 14:28:37Z` gives offset
    `+00:00`; `2026:10:27 14:28:37-05:30` keeps `-05:30`; `2026:10:27`, `2026:10`, `""`, `"  "`,
    `0000:00:00 00:00:00`, `2026:13:27 14:28:37`, `2026-10-27T14:28:37` and `garbage` give `None`.
    `capture_time_corrected`: equal to the second → `false` (also when the XMP had sub-seconds and
    a zone, the DxO case of ADR 0020 §2.6); one second apart → `true`; another day, same time →
    `true`; embedded `None`, `""`, `"    :  :     :  :  "`, `0000:00:00 00:00:00` → `false`;
    embedded with trailing NUL or spaces and equal → `false`.
  - `tests/sidecar.rs` (Windows, ExifTool): `image_with_sidecar` declares
    `xmlns:exif='http://ns.adobe.com/exif/1.0/'` as well. A new test: three sidecars with
    `exif:DateTimeOriginal='2026-10-27T14:28:37.252+02:00'`, `'2026-10-27T14:28'` and
    `'2026-10-27'`, and one without, give `capture_times` with the first two (`2026:10:27
    14:28:37` and `2026:10:27 14:28:00`) and not the others; and a sidecar with both a rating and
    a time is in both maps.
  - `worker.rs`: the existing T230 test that a failed read gives no orientations (about line
    1658) also asserts `capture_times.is_empty()`.
  - `read.rs` (unit, JSON objects built with `object()`, about line 1015, and
    `Sidecars::default()`; no existing test calls `metadata_from_objects` yet): `metadata_from_objects` for a
    `FileKind::Raw` whose sidecar object has `"XMP-exif:DateTimeOriginal": "2026:10:27
    15:28:37+02:00"` and whose file object has `"ExifIFD:DateTimeOriginal": "2026:10:27
    14:28:37"`, `"ExifIFD:SubSecTimeOriginal": "252"`, `"ExifIFD:OffsetTimeOriginal": "+01:00"`
    gives `VariableValues.capture_time` of 15:28:37 and a `suggested_date_created` of
    `2026-10-27T15:28:37.252+02:00` (the XMP zone, the Exif sub-seconds); without the sidecar
    object both are 14:28:37 as before (`+01:00`); a JPEG whose own object has both gives the XMP
    one; a RAW whose **file** object has `XMP-exif:DateTimeOriginal` (camera XMP) and no sidecar
    keeps the Exif time; an XMP value `2026:10:27` (a date alone) keeps the Exif time.
  - `docs/test-inventory.md`: the counts and descriptions of `pw-metadata`'s unit tests and
    `tests/sidecar.rs`, by script (`CLAUDE.md` §4: the file is never read whole).
- **Not in this task:** keeping the times in the shell, the sort, the filter (T376); Info and its
  texts (T377); writing a corrected time (ADR 0020 C3); the import's folder and file name
  templates in `pw-ingest` (C2-Q8: they keep the embedded time); a conflict notice (C2-Q3: none).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Open | Added (ADR 0020 C2, C2-Q1–C2-Q10). |
| 2026-11-29 | Open | Cold read: doable; line numbers and signatures match; ExifTool prints the XMP date in the same form with and without `-n` (no `-d`), and the JSON value is a string. Worked in: `variables.rs` added for its two doc comments; the eleven `RatingsRead` builds in `pw-loupe`'s tests named; the XMP value read with `object.get` (`tag()` skips XMP); no notice for an unreadable value; the `read.rs` test helpers named. Model Opus confirmed. |
| 2026-11-29 | Open | Chain review (T375–T377): each task builds on its own; T376 and T377 use T375's interface as defined. Worked in: T377 names `pw_metadata::date::capture_time_corrected` (`date` is not re-exported) with `.as_deref()`; T376: `CaptureTime::as_str`, a second XMP read updates the filter's Capture Date at once, `begin` keeps the kept values (only Reload Folder empties them, so Info does not flicker on a switch to the preview), a failed read removes the value, `forget_deleted` drops it, a failing `add_files` or `resolve_paths` in `follow_relisted_active` gives `None`, and `record_xmp_capture` also matches a path as given. Checked and not a gap: every extension RawStride lists (`pw_raw::SUPPORTED_EXTENSIONS`) is in `supports_rating`, so no listed RAW misses the folder read. For C5 (in its plan row): the update reaches the cache, `tab.capture`, `TabValues` and Info, and a sorted tab needs an explicit re-sort (U14-Q5). For C3: write the same `local`/`fraction`/`offset` form so a re-read gives it back. |
| 2026-11-30 | Ready for review | Added primary-XMP capture time to the folder read, worker event, date variables and Date Created suggestion. Covered Exif fallback and correction comparison with tests. |
| 2026-11-30 | Done | Reviewed, with an independent review of the diff (more than one crate): no must-fix. Owner approved 2026-11-30: the reviewer added a test case showing that `capture_time_corrected` trims the embedded value (the task's listed padded cases passed without the trim) and updated `reconcile.rs`'s doc comments (a file the task's list lacked). Left, in `known-limits.md` (Correcting the capture time): the notice that mixes XMP and Exif when the Exif sub-seconds or offset is malformed; a time written as a list, read by the folder read only. `CHANGELOG.md` has a line. The hand check follows T377 (C2-Q10). `check.ps1` all OK. |
