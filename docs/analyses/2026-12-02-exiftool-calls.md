# 2026-12-02 – workspace: ExifTool calls

- Module: every workspace member
- Question: Which calls does RawStride make to ExifTool, who reads each answer, and what must a
  replacement behind one interface offer?
- Build: commit `f4bce8f`

ADR 0032 H0 (T404). Nothing was built, no test was run and ExifTool was not run on any file for
this survey; everything below is read from the code. `prototypes/` is left out.

**How the places were found** (small search scripts outside the repository, not delivered; they
can be written again from this description):

- **Searched:** every `.rs` file of the workspace members (`crates/*`, `tools/rea-probe`,
  `tools/preview-bench`, `tools/raw-decode-bench`), `tools/*.ps1`, `tools/msi/`,
  `.github/workflows/` and `third_party/README.md`.
- **Patterns:** `exiftool` in any case; `ExifTool::start`, `start_with(`, `.execute(`, `.version()`,
  `.restart()`, `WritePool::`, `MetadataWorker::start`, `ImportWorker::start`, `TemplateIo::start`,
  `exiftool_program`, `MIN_EXIFTOOL_VERSION`, `Command::new`, `catch_unwind`, `is_broken`,
  `PW_EXIFTOOL_PL`, `PW_TESTDATA`. Each product-code hit was read by hand.
- **Tests:** every `#[test]` function of every file, with its attributes (`#[ignore …]`) and the
  functions of the same file it calls, followed through the file's own helpers. A test counts as
  needing a **real ExifTool** when it, or a helper it calls, starts ExifTool on `PATH`, through
  `PW_EXIFTOOL_PL`, or through a worker that does (`MetadataWorker::start`, a template written
  by the import worker, `TemplateIo::start(None, …)`); as a **fake** when it starts one of the two
  fakes; as **missing on purpose** when the program it names does not exist. The script's
  first count was checked by hand where it was ambiguous: an import test that starts the import
  worker without a template starts no ExifTool (36 of the script's 45 there).

Each call has an id (`C0`–`C15`) that the later points use.

## Measured / observed

### 1. How the process is run

**The process and its protocol** (`pw-metadata/src/exiftool.rs`, one `ExifTool` per process):

| What | In the code |
|---|---|
| **C0, the start** | `Command::new(program)` with `[pre_args…] -stay_open True -@ -`; stdin, stdout and stderr piped; on Windows `CREATE_NO_WINDOW`. A thread `pw-exiftool-stderr` per process collects stderr |
| Program | `exiftool_program()`: `exiftool.exe` in the folder of the running program when it is a file (the shipped copy, ADR 0002 §2.5), else `exiftool` (Windows looks on `PATH`); also `exiftool` when the program's path is unknown or not Unicode |
| Leading arguments | none in the app, except the template thread: `-config <path>` (below). Tests use `perl <script>` (`PW_EXIFTOOL_PL`) or a fake |
| What `execute` adds | before the arguments `-charset` `filename=utf8`; after them `-execute<N>` (`N` counts up per process); reads stdout up to the line `{ready<N>}`, decoding lossily (U+FFFD); waits 2 ms and appends stderr after a line `--- stderr ---`. An argument holding `\n` or `\r` is refused before anything is sent (the instance stays usable) |
| Broken | any I/O error, or stdout ending before `{ready<N>}` ("ExifTool exited unexpectedly"), marks the instance broken; every later command is refused ("ExifTool process is unusable after an earlier failure") |
| `restart()` | starts a new process with the same program and arguments; **not used in product code** (only its own tests and `pw-metadata/examples/digest_and_restart.rs`; ADR 0007 §9.7 Q22) |
| Stop (`Drop`) | writes `-stay_open` `False`, closes stdin, waits up to 2 s, then kills the process |
| **C1, the version** | `version()`: `-ver`; the last non-empty line of stdout before `--- stderr ---` must be `<digits>.<digits>` (`ToolVersion::parse`). `MIN_EXIFTOOL_VERSION` = **13.64** (ADR 0007 §9.7 Q20) |
| Start error text | `could not start <program>: <io error> (ExifTool is looked for in the program folder, then on PATH)` |

**Every place in product code that starts ExifTool or a pool of it:**

| Owner (thread) | Started where, when | Processes | Version check | Start error | Broken process | End |
|---|---|---|---|---|---|---|
| Metadata worker, own process (`pw-metadata`) | `worker.rs` `run` → `write_pool::start_tool`, at once when the worker starts, then again before a request when there is none | 1 | C1 at every start; the first result is kept in a `OnceLock` for `MetadataWorker::exiftool_version`. Older or unreadable: reads work, writes answer `WriteError::ExifToolTooOld` | Kept as the first "version" (`Err(text)`); each request tries a new start and, failing, answers with the start error | Dropped after the request that broke it (`OwnProcess::handle`); the next request starts a new one | `MetadataWorker::drop` sets `stopped`, closes the queue and does not join; the thread ends and drops the process |
| Metadata worker's write pool (`pw-metadata-write-1`…`4`) | `worker.rs` `run_pooled` → `WritePool::start_with(program, pre_args, 4)` at the first write; each thread starts its process at its first job | 4 (`WRITE_PROCESSES`, `main.rs`; clamped 2..=4) | C1 at each process start (`start_tool`); too old: the job answers `TooOld` → `WriteError::ExifToolTooOld` | `JobAnswer::StartFailed` → `WriteError::Other(text)`; the thread's next job tries again. A pool that cannot spawn its threads answers the write `Other` and is tried again with the next write | Dropped after the job (or after a panic in it, `catch_unwind`: `JobAnswer::Lost`); the next job starts a new one | The pool is dropped when the worker loop ends: started jobs finish, the rest are discarded, threads joined |
| Import worker, one process (`pw-import`, `pw-loupe`) | `import_worker.rs` `ShotWriter::write_template` → `ExifTool::start()` (or `start_with` in tests) at the first template write, kept across imports | 1 (only when `write_processes` is 1: tests; the app passes 4) | C1 after the start; older or unreadable: one line, no template for the rest of this import, the process not kept | One line `"{file}: {error}"`, no template for the rest of this import; the next import tries again | **Never replaced:** `IptcRuntime::exiftool` is only filled when `None`; nothing checks `is_broken`, so every later write of this and later imports fails with "unusable" until the import worker ends | `ImportWorker::drop` sets cancel, closes the queue, does not join |
| Import worker's write pool | `ShotWriter::submit_template` → `WritePool::start(4)` (app) at the first template write of an import; dropped with the `ShotWriter` at the end of that import | 4 | As the worker's pool; `TooOld` → one line, pending writes discarded, no template for the later shots | `StartFailed` → one line, writes stopped for this import | As the worker's pool | The pool is dropped at the end of the import (joins its threads) |
| Template thread (`pw-template-io`, `pw-loupe`) | `template_io.rs` `Session::exiftool` → `ExifTool::start_with(program, ["-config", <arg>])` at the first request, and again after a broken one was dropped | 1 | **None** (a template is saved and read with any version that starts) | The request's answer is `TemplateFileError::ExifTool(text)`; the next request tries again | Dropped at the next request (`is_broken`), then started again | `TemplateIo::drop` closes the queue, does not join |

- **`main.rs`:** `WRITE_PROCESSES = 4` (owner, 2026-11-22) for both the metadata worker
  (`WriteSetup::write_processes`) and `ImportWorker::start_with_processes`; the template thread
  is `TemplateIo::start(None, raw_stride_folder())` with the config folder
  `%LOCALAPPDATA%\RawStride` (none without `LOCALAPPDATA`: loads work, every save answers
  `SaveError::NoConfig`). **The first version check** is `Loupe::check_exiftool`, run every frame
  until `MetadataWorker::exiftool_version()` is known (a repaint every 200 ms); a start error or a
  version below 13.64 shows one warning window from its own thread (`pw-exiftool-message`, texts
  in `shell_text::exiftool_message`).
- **The config:** `template_file::write_exiftool_config` writes `EXIFTOOL_CONFIG` (Perl) as
  `rawstride-exiftool.config` when missing or different. Its path is passed as is when it is
  ASCII, else as its 8.3 short form when that is ASCII (`GetShortPathNameW`; ExifTool's command
  line carries only the system code page), else not at all (`NoConfig::NotAscii`).
- **At most at once:** 1 + 4 (metadata worker) + 4 (an import with a template) + 1 (template
  thread) = **10** ExifTool processes.
- **At the program's exit** the three threads are not joined. Whether their processes get
  `-stay_open False` from `Drop` or end because their input pipe closes with RawStride is not
  shown by the code and was not observed.

### 2. Every command sent in product code

The fixed options of the JSON reads (`read.rs` `JSON_OPTIONS`): `-j -n -b -struct -api
structformat=jsonq -G1 -XMP:all`. The image tags of a read (`IMAGE_TAGS`): `-IPTC
-Photoshop:IPTCDigest -CurrentIPTCDigest -IFD0:ImageDescription -IFD0:Artist -IFD0:Copyright
-IFD0:Make -IFD0:Model -ExifIFD:Photographer -ExifIFD:ImageEditor -IFD0:Rating -IFD0:RatingPercent
-ExifIFD:ImageUniqueID -ExifIFD:DateTimeOriginal -IFD0:DateTimeOriginal -ExifIFD:SubSecTimeOriginal
-ExifIFD:OffsetTimeOriginal -GPS:GPSLatitudeRef -GPS:GPSLatitude -GPS:GPSLongitudeRef
-GPS:GPSLongitude -GPS:GPSAltitudeRef -GPS:GPSAltitude`. "No stdout" below means: an empty
standard output is an error holding ExifTool's stderr text (or "no answer for <file>").

| Id | File, function | Arguments (fixed; *variable*) | On disk | Answer, parts used, errors | Who reads it | Step |
|---|---|---|---|---|---|---|
| C0 | `exiftool.rs` `start_with` | `[-config <path>]` `-stay_open True -@ -` | — | — | every owner of point 1 | none (H9) |
| C1 | `exiftool.rs` `version` | `-ver` | — | text; last non-empty stdout line; unreadable → `Error::ExifTool` | `write_pool::start_tool` (worker, both pools), import's `write_template`; → `exiftool_version` → `check_exiftool` (warning window), and the write refusals of D9 | none (H9) |
| C2 | `read.rs` `read_metadata_objects` via `read_json` | [`-fast` for a CR3 that ends with its image data: `cr3_layout.rs`, T713] `JSON_OPTIONS` `IMAGE_TAGS` [*extra tags*: `-ExifIFD:CreateDate -ExifIFD:OffsetTimeDigitized -ExifIFD:ExifVersion` for a capture-time write] *image* | reads the image (RAW, DNG, JPEG, TIFF) | JSON, one object: XMP by the property table's `et_xmp`/`et_tag` (`XMP-…` keys), the IIM block (`IPTC`, `base64:` with `-b`) parsed by `iim_read.rs`, `IPTCDigest` and `CurrentIPTCDigest`, the Exif fields, `XMP-lr:HierarchicalSubject`, `XMP-xmp:RatingPercent`, `XMP-exif:DateTimeOriginal`. No stdout → error; warnings not looked at | `read_metadata`, `read_metadata_with_values`, `read_metadata_objects` → `ReadMetadata` (info panel, metadata window), and the read before every write: `write_rating_safely`, `write_edits_safely`, `apply_template_file_safely`, `write_capture_time_safely` (with the extra tags) | H3 (embedded XMP and IIM: see point 7) |
| C3 | `read.rs` `read_metadata_objects` via `read_json` | `JSON_OPTIONS` *sidecar* (the RAW's `<basename>.xmp`, found without regard to case) | reads the sidecar | as C2, XMP only | as C2, for a manufacturer RAW with a sidecar | H3 |
| C4 | `read.rs` `read_batch` (from `read_metadata_many`) | [`-fast`] `JSON_OPTIONS` `IMAGE_TAGS` *images* (each once, key = path with `/`, lower case on Windows). Since T713 the CR3 that end with their image data are read with `-fast` in a call of their own, after the call for the other images; a batch of one kind is one call, and when one call fails the whole answer does | reads the images | JSON array, objects matched by `SourceFile`; a missing object gets the stderr lines ending in ` - <path>` as its error | `read_metadata_many` → `ReadFilterValues` → `FilterValuesRead` (the filter's IPTC values, ADR 0022) | H3 |
| C5 | `read.rs` `read_batch` | `JSON_OPTIONS` *sidecars* | reads the sidecars | as C4 | as C4 | H3 |
| C6 | `lib.rs` `read_folder_values` | `-T -f -FileName -XMP-xmp:Rating -XMP-xmp:Label -XMP-tiff:Orientation# -XMP-exif:DateTimeOriginal` *rating files* (the image for DNG, JPEG, TIFF; `<stem>.xmp` for a RAW; only those that exist) | reads them | tab text, one line per file: `FileName` (lower case) → image; rating `-1..5` (0 = none), label (`-` = none), orientation 1–8, the date in ExifTool's form. Lines with fewer than 3 columns (stderr) are skipped; no error unless `execute` fails | `read_ratings`, `read_folder_values` → `Read` → `RatingsRead` (stars, labels, XMP turns and capture times of a folder) | H3 (and embedded XMP, point 7) |
| C7 | `focus_point.rs` `read_focus_point` | `-j -G1 -Sony:FocusLocation# -Sony:FocusFrameSize# -Sony:FlexibleSpotPosition# -Sony:FocusMode# -Sony:AFAreaModeSetting` *image* (only `.arw`, `.jpg`, `.jpeg`; other files send nothing) | reads the image | JSON via `read_json`: the four numbers, the frame, `FocusMode` 0, the text "Flexible Spot" | `ReadFocusPoint` → `FocusPointRead` (the focus point drawn on the image, ADR 0027 W9a) | H4 |
| C8 | `camera_data.rs` `read_camera_data` | [`-fast` as in C2, T713] `-j -a -G0:1:4` *image* | reads the image | JSON via `read_json`, print-converted: keys `<family0>:<group1>[:Copy<n>]:<name>`, values as text, lists, `base64:…` or `(Binary data <n> bytes, use -b option to extract)`; `ExifTool:ExifToolVersion` dropped, `ExifTool:Error`/`Warning` shown as rows | `ReadCameraData` → `CameraDataRead` (All Camera Data, ADR 0023) | H5 |
| C9 | `edit.rs` `read_orientations` | `-j -n -G1 -IFD0:Orientation -XMP-tiff:Orientation` *file* (the image, or the RAW's sidecar; a RAW without one sends nothing) | reads it | JSON: both values, 1–8 else none; no stdout → error | `write_orientation_safely` → `WriteOrientation` (rotation, ADR 0024) | H3 |
| C10 | (no own command) | the capture-time write's read is C2 with the extra tags + C3 | | | `write_capture_time_safely` (ADR 0020 C3) | H3 |
| C11 | `verify.rs` `snapshot` | `-j -a -G1 -n -struct -api structformat=jsonq -api ImageHashType=SHA256 -all -ImageDataHash -validate -warning` *file* | reads the file; size and modified time from the file system | JSON: `File:FileType` (required), `File:ImageDataHash`, `ExifTool:Validate` (`"e w m"`), every other key as text (`SourceFile`, `ExifTool:Warning`, `ExifTool:Validate` left out); no stdout → error | `write_safely` (the original before, the copy after) → `check_file_type`, `verify_copy`, `verify_new_sidecar`; every write of point 3 | H8 (a sidecar's: point 7) |
| C12 | `safe_write.rs` `write_copy` | `-a` [*`-ec`*] *plan arguments* `-o` *copy* [*target*] (no target for a new sidecar). The copy is `<name>.pwtmp-<hex>.<ext>` next to the target (the RAW's sidecar, or the image) | writes the copy; reads the target | text: `write_succeeded` (the `image files created/updated/unchanged` and `files weren't … due to errors` counts), exactly one `image files created`, no line starting `Warning` except `HARMLESS_WRITE_WARNINGS` (D17–D19), and the copy exists; else `ExifTool did not write the copy: <answer>` | `write_safely` → every write: rating, orientation, capture time, edits, template (worker and import) | H2 (sidecar), H6 (JPEG), H7 (TIFF, DNG) |
| C13 | `verify.rs` `image_data_hash` | `-j -G1 -api ImageHashType=SHA256 -ImageDataHash -Error` *file* | reads the replaced file | JSON: `File:ImageDataHash` or none; `ExifTool:Error` → error | `write_safely` `final_check` (§9.4, Q17) | H8 |
| C14 | `template_file.rs` `write_template_file` | [*`-ec`*] *plan arguments* (XMP only) `-XMP-rawstride:AddTo=<xmp id>`… `-o` *`.saving/<pid>-<n>.xmp`* (no source file, no `-a`); the process must have `-config` | writes the new file; RawStride then renames it over the template | text: as C12 but any `Warning` or `Error` line fails | `TemplateIo` `Save` → `TemplateEvent::Saved` (the template window's Save, ADR 0017 U13c) | none (point 7) |
| C15 | `template_file.rs` `read_template_file` via `read_json` | `JSON_OPTIONS` `-ExifTool:Error -File:FileType` *path* | reads the file | JSON: `ExifTool:Error` → `Unreadable`; `File:FileType` must be `XMP`; XMP by `xmp_values`; `XMP-rawstride:AddTo` | `TemplateIo` `Load` → `Loaded` (template window's Load, U13c); and C14's read-back | none (point 7) |

**The plan arguments of C12 and C14** (`write_plan.rs`, `capture_time.rs`, `edit.rs`):

- XMP (sidecar and embedded): `-<et_xmp>=<value>`; a Lang Alt only `-<et_xmp>-x-default=`; a list
  whole; a structure in ExifTool's structure syntax; clearing `-<et_xmp>=`; existing
  `XMP-xmp:RatingPercent` and a flat `XMP-lr:HierarchicalSubject` follow (§6.3, §8).
- IIM (JPEG, TIFF, DNG only; never a RAW): `-IPTC:<name>=<value>` (cut to the byte limit),
  `-IPTC:CodedCharacterSet=UTF8`, `-IPTCDigest=new`.
- Exif (JPEG, TIFF, DNG only): the "both ways" fields that exist (`-IFD0:ImageDescription`,
  `-IFD0:Copyright`, `-IFD0:Artist`, `-ExifIFD:Photographer`, `-ExifIFD:ImageEditor`,
  `-IFD0:Rating`, `-IFD0:RatingPercent`).
- Orientation: `-IFD0:Orientation#=<n>` (embedded) and `-XMP-tiff:Orientation#=<n>`.
- Capture time: `-ExifIFD:DateTimeOriginal=`, `-IFD0:DateTimeOriginal=`,
  `-ExifIFD:OffsetTimeOriginal=`, `-ExifIFD:CreateDate=`, `-ExifIFD:OffsetTimeDigitized=`,
  `-XMP-exif:DateTimeOriginal=`, `-XMP-exif:DateTimeDigitized=`, `-XMP-xmp:CreateDate=`, plus the
  plan's Date Created.
- `-ec` when a value holds a line break (`\n`, `\r`, `\\` escaped in every argument).

**ExifTool calls per user action** (from the code; C1 only when a process starts):

| Action | Calls |
|---|---|
| A write to a JPEG, TIFF or DNG (rating, edit, template, capture time) | C2, C11, C12, C11, C13 = 5 |
| The same to a RAW with a sidecar | C2, C3, C11, C12, C11, C13 = 6 |
| A RAW without a sidecar (a new one) | C2, C12, C11, C13 = 4 |
| A rotation | C9 (none for a RAW without a sidecar), then the write's 3–4 |
| A template saved / loaded | C14 + C15 / C15 |

### 3. The way in from the application

| Request (`pw_metadata::worker`) | Calls | Answer event | Process |
|---|---|---|---|
| worker start | C0, C1 | (`exiftool_version`) | own |
| `read_filter_values` | C4, C5 | `FilterValuesRead` | own |
| `read_ratings` (request `Read`) | C6 | `RatingsRead` (with orientations and capture times) | own |
| `write_rating` (`Write`) | C2, [C3], write | `RatingWritten` | pool (own with 1 process) |
| `write_orientation` | [C9], write | `OrientationWritten` | pool |
| `write_capture_time` | C2+extra, [C3], write | `CaptureTimeWritten` | pool |
| `read_metadata` | C2, [C3] | `MetadataRead` | own |
| `read_focus_point` | [C7] | `FocusPointRead` | own |
| `read_camera_data` | C8 | `CameraDataRead` | own |
| `write_edits` | C2, [C3], write | `EditsWritten` | pool |
| `apply_template` | C2, [C3], write | `EditsWritten` | pool |

"Write" is `write_safely`: [C11], C12, C11, C13. Without ExifTool: `move_image`, `move_back`,
`prepare_delete`, `delete_image` (events `Moved`, `MovedBack`, `DeletePrepared`, `Deleted`) and
`set_options` (no event).

**The import thread** (`pw-loupe` `import_worker.rs`): the request `Run` with a template whose
fields are not empty → per copied target, after its copy is verified: C0 + C1 (first),
`apply_template_file_safely` (C2, [C3], write) → `ImportEvent::Placed` and
`ImportDone::{iptc_errors, template_notices}`. `Preview` and `Cards` use no ExifTool; a run
without a template starts none.

**The template thread** (`template_io.rs`): `Load` → C0 (first) + C15 → `TemplateEvent::Loaded`;
`Save` → C0 (first) + C14 + C15 → `TemplateEvent::Saved`.

**`pw-loupe`'s callers** go through `MetadataSubmit` (`metadata.rs`), `RatingWriter`
(`ratings.rs`) and `OrientationWriter` (`orientations.rs`), all implemented by `MetadataWorker`;
`main.rs` also calls `exiftool_version` and `set_options` on the worker directly.

### 4. ExifTool's own forms outside the calls

| Form | Where |
|---|---|
| The protocol: `-stay_open`, `-@ -`, `-charset filename=utf8`, `-execute<N>`, `{ready<N>}`, `-stay_open False`; the `--- stderr ---` line `execute` makes and every reader splits on (`read.rs`, `verify.rs`, `edit.rs`) | `exiftool.rs` |
| `-ver`'s form and `MIN_EXIFTOOL_VERSION` | `exiftool.rs`; shown in `pw-loupe` |
| Group and tag names: `et_xmp`, `et_iim`, `et_exif`, `et_tag` of the property table (from IPTC's published ExifTool names); `IMAGE_TAGS`; the keys of `verify.rs` (`ALLOWED_GROUPS` `System`, `ExifTool`, `Composite`; `ALLOWED_KEYS`; `EXIF_BLOCK_KEYS`; `POINTER_ENDINGS` `Offset`, `Offsets`, `Start`; `File:FileType` values `JPEG`, `TIFF`, `DNG`, `XMP`; `File:CurrentIPTCDigest`); `safe_write.rs` `NEW_SIDECAR_GROUPS`; Sony tag names (`focus_point.rs`); capture-time tags (`capture_time.rs`); `camera_data.rs` group ranks | `properties.rs`, `iptc_table.rs`, `read.rs`, `verify.rs`, `safe_write.rs`, `focus_point.rs`, `capture_time.rs`, `camera_data.rs` |
| The argument syntax: `-TAG=value`, `#` for a number, `-<tag>-x-default=`, `-ec` escapes, structure syntax, `-IPTCDigest=new` | `write_plan.rs`, `capture_time.rs`, `edit.rs` |
| Value forms: JSON with `-n` and `structformat=jsonq` (quoted values); `base64:` for binary and non-UTF-8 text; dates `YYYY:MM:DD hh:mm:ss[.ss][±hh:mm]` (`IptcDate::parse_exiftool`, `XmpCaptureTime::parse`); `True`/`False`; a Lang Alt as `<key>-<lang>`; the PLUS vocabulary codes **without** their URI prefix, which ExifTool removes on read and adds on write (`vocabulary.rs`); the IIM block as written by ExifTool (`iim_read.rs` test `EXIFTOOL_BLOCK`) | `read.rs`, `date.rs`, `vocabulary.rs`, `validate.rs`, `properties.rs` |
| `-validate`'s `"e w m"`; `-T -f`'s tab text and `-`; `-G0:1:4` keys with `Copy<n>`; `(Binary data <n> bytes, use -b option to extract)` | `verify.rs`, `lib.rs`, `camera_data.rs` |
| Answer texts: `image files created/updated/unchanged`, `files weren't … due to errors` (`write_succeeded`), `Warning` / `Error` line starts, the six `HARMLESS_WRITE_WARNINGS`, ` - <path>` at the end of a diagnostic (`batch_object`) | `lib.rs`, `safe_write.rs`, `template_file.rs`, `read.rs` |
| The config's Perl syntax `EXIFTOOL_CONFIG`; `-o`'s `%` format codes (`TemplateFileError::PercentInFolder`, digits-only file names); the code-page limit of the command line (8.3 short path, `NoConfig::NotAscii`) | `template_file.rs`, `template_io.rs` |
| `exiftool.exe`, `exiftool_files` and `PATH` (the program chosen) | `exiftool.rs` |

**What the user sees of ExifTool:**

- Its **name, version and our texts:** `shell_text::exiftool_message` (window titles "ExifTool is
  missing", "ExifTool is too old" and their texts with the version and 13.64),
  `editor::write_reason_text` (`ExifToolTooOld`), `import_text::exiftool_too_old_text` and
  `exiftool_unavailable_text`, `template_form.rs` ("Not saved: ExifTool cannot use its settings
  file for templates (…)"); `pw-metadata` texts that reach the user: `Error` (`ExifTool: …`,
  `ExifTool did not write the file: …`), `EXIFTOOL_TOO_OLD`, `TemplateFileError` (`ExifTool: …`,
  `… is not an XMP file (<ExifTool's file type>)`).
- **ExifTool's own text, passed on unchanged:** a read error in the info panel and the metadata
  window (`PanelText::ReadError`), in All Camera Data (`CameraDataText::ReadError`), a write's
  `WriteError::Other` (`metadata.rs` `write_error_text` returns it as is, for example the start
  error), the import summary's `iptc_errors` (`EditError`'s whole text, which for a failed safe
  write holds `VerifyError` with ExifTool's key names, or `ExifTool did not write the copy:
  <answer>`), and the template window's load and save errors.
- **ExifTool's values and names as shown:** All Camera Data shows ExifTool's group names, English
  tag names and print-converted values (`camera_data_text.rs` adds only the binary text and the
  group count). The metadata window shows values read through C2/C3 after RawStride's own
  conversion, but their form is ExifTool's (dates, vocabulary codes, numbers).
- **`main.rs` literals:** only the `eprintln!` "the ExifTool message could not be shown" and two
  test strings; its doc comment at `disk_listing_held` says the import's template is written
  "with ExifTool's `-overwrite_original`", which is no longer so (the safe write writes a copy
  with `-o` and replaces the file).

### 5. Tests, examples and tools that need ExifTool

Counted from the code; no test was run. "Real" finds ExifTool as named; *P* = `PW_EXIFTOOL_PL`
through `perl`, else `ExifTool::start()` (the test program's folder holds no `exiftool.exe`, so
`PATH`); *PATH* = `exiftool` on `PATH` only. Ign = `#[ignore]`d; TD = needs `PW_TESTDATA`.

**Integration tests (`crates/*/tests/`):**

| File | Tests | Real ExifTool | Of them ign | Of them TD | Finds it | Others |
|---|---|---|---|---|---|---|
| `pw-metadata/tests/camera_data.rs` | 1 | 1 | 1 | 1 | P | — |
| `pw-metadata/tests/capture_time.rs` | 9 | 9 | 0 | 0 | P | — |
| `pw-metadata/tests/edit.rs` | 22 | 22 | 1 | 1 | P | — |
| `pw-metadata/tests/edits.rs` | 27 | 27 | 0 | 0 | P | — |
| `pw-metadata/tests/focus_point.rs` | 1 | 1 | 1 | 1 | P | — |
| `pw-metadata/tests/level_c.rs` | 17 | 15 | 15 | 15 | P; also a one-shot `exiftool -b -IFD1:ThumbnailImage` (`Command`, P) | 1 ign TD neither; 1 neither |
| `pw-metadata/tests/read.rs` | 23 | 23 | 3 | 1 | P | 2 ign timing tests (`PW_FILTER_TIMING_DIR`; 20 000 files) |
| `pw-metadata/tests/safe_write.rs` | 18 | 18 | 2 | 2 | P | — |
| `pw-metadata/tests/sidecar.rs` | 9 | 8 | 0 | 0 | P | 1 neither |
| `pw-metadata/tests/template.rs` | 15 | 15 | 0 | 0 | P, with `-config` | — |
| `pw-metadata/tests/template_file.rs` | 13 | 12 | 0 | 0 | P, with `-config` | 1 neither |
| `pw-metadata/tests/verify.rs` | 6 | 6 | 2 | 2 | P | — |
| `pw-metadata/tests/write_plan.rs` | 8 | 8 | 0 | 0 | P | — |
| `pw-imagecheck/tests/real_files.rs` | 5 | 2 | 2 | 2 | P | 3 ign TD neither |
| `pw-libraw/tests/exposure.rs` | 7 | 0 | — | — | — | neither (names ExifTool as the source of values); 7 ign, 3 TD |
| `pw-raw/tests/real_files.rs` | 7 | 0 | — | — | — | neither (names ExifTool); 7 ign TD |
| every other file under `crates/*/tests/` | — | 0 | — | — | — | neither |

The pw-metadata tests also send ExifTool commands of their own (41 `execute(&[…])` calls) to
make and check their fixtures.

**Test modules in `src/`:**

| File | Tests | Real | Fake | Missing on purpose | Neither |
|---|---|---|---|---|---|
| `pw-metadata/src/exiftool.rs` | 20 | 0 | 9 (one also restarts a missing program) | 1 | 10 |
| `pw-metadata/src/safe_write.rs` | 11 | 0 | 1 (refused before any command) | 0 | 10 |
| `pw-metadata/src/worker.rs` | 67 | 24 (`exiftool` on PATH or P, through `start_with`) | 24 | 19 (one ign: the real Recycle Bin, by hand) | 0 |
| `pw-metadata/src/write_pool.rs` | 13 | 0 | 10 | 1 | 2 |
| `pw-metadata/src/test_support.rs` | 1 ign (the fake's entry, not counted) | — | — | — | — |
| `pw-loupe/src/import_worker.rs` | 49 (one ign: the fake's entry, not counted) | 9 (PATH) | 7 (its own fake; one only configures it) | 7 | 25 |
| `pw-loupe/src/template_io.rs` | 8 | 3 (PATH) | 0 | 2 | 3 |
| `pw-loupe/src/metadata.rs` | 144 | 0 | 0 | 5 (`MetadataWorker::start_with` a missing program) | 139 (`FakeSubmit`, a fake worker) |
| every other `src/` test module | — | 0 | 0 | 0 | all |

- **The two fakes:** `pw-metadata/src/test_support.rs` (the test program re-run with `--ignored
  --exact … test_support::fake_exiftool_entry fake-exiftool-mode=<mode>`; modes `normal`,
  `invalid-utf8`, `exit-after-first`, `hang`, `version=<text>`, `exit-after-first-request`,
  `slow`), and `pw-loupe/src/import_worker.rs`'s own (`fake-exiftool-version=`, a log and a hold
  file).
- **"Neither" files that depend on ExifTool's form:** the parser tests in `pw-metadata/src`
  (`read.rs`, `camera_data.rs`, `focus_point.rs`, `verify.rs`, `date.rs`, `iim_read.rs`,
  `lib.rs`, `safe_write.rs`, `template_file.rs`) feed JSON or text in ExifTool's form.
- **Total:** **203** tests need a real ExifTool (165 in `pw-metadata/tests`, 24 in
  `pw-metadata/src/worker.rs`, 9 + 3 in `pw-loupe`, 2 in `pw-imagecheck`); **27** of them are
  ignored (25 of those need `PW_TESTDATA`, 2 are `read.rs`'s timing tests), so **176** run in every ordinary
  `.\tools\check.ps1` and in CI. 51 use a fake, 35 more a missing program.
- **`PW_EXIFTOOL_PL`** (`docs/TESTING.md` §4.5, "where supported") is supported by the
  `pw-metadata` and `pw-imagecheck` tests and examples and `worker.rs`'s real tests; not by the
  `pw-loupe` tests (`PATH` only).

**Examples** (none is a test; each is run by hand with files given on its command line):

| File | ExifTool | Finds it |
|---|---|---|
| `pw-imagecheck/examples/batch_timing.rs` | real, through `MetadataWorker` (1, 2, 4 processes) | P (`MetadataWorker::start_with("perl", …)`), else `MetadataWorker::start` (program folder, `PATH`) |
| `pw-imagecheck/examples/check_timing.rs` | real (image data hash) | P |
| `pw-imagecheck/examples/dng_damage.rs` | real (snapshot, safe write); re-runs itself as a child, not ExifTool | `ExifTool::start` (program folder, `PATH`); prints which |
| `pw-imagecheck/examples/write_timing.rs` | real | P |
| `pw-metadata/examples/digest_and_restart.rs` | real; `-overwrite_original` and `restart()` (T265) | P |
| `pw-ingest/examples/ingest.rs`, `pw-raw/examples/inspect.rs` | neither | — |

**Tools, CI and packaging:**

| File | What it does with ExifTool |
|---|---|
| `tools/raw-preview-survey.ps1` | one-shot `exiftool` on `PATH`: `-csv -a -G1` of RAW files, `-b -Preview:all -W …` extraction, a `-csv` of the previews |
| `tools/preview-bench` | parses `metadata.csv` of the survey (ExifTool's `-csv`, `IFD0:Model` columns); 4 tests, neither |
| `tools/rea-probe`, `tools/raw-decode-bench`, `tools/egui-demo` | nothing |
| `tools/check.ps1`, `tools/test-state.ps1`, `tools/iptc-table.ps1` | do not name it; `check.ps1` runs the 176 tests above |
| `.github/workflows/ci.yml` | downloads `exiftool-13.64_64.zip` (SourceForge, SHA-256 pinned), renames `exiftool(-k).exe` to `exiftool.exe`, checks `exiftool_files`, puts it on `PATH`, runs `exiftool -ver`, then `check.ps1` without `-Ignored` and without `PW_TESTDATA` |
| `tools/package-dist.ps1` | downloads the same zip (or `-ExifToolZip`), checks the SHA-256, copies `exiftool(-k).exe` as `exiftool.exe` and `exiftool_files` into the program folder, runs `exiftool.exe -ver` once and requires 13.64, lists both in the expected top level, writes the README's "ExifTool … included" |
| `tools/package-msi.ps1`, `tools/msi/RawStride.wxs` | take the program folder whole (one component per folder); ExifTool is installed without being named |
| `tools/release-build.ps1`, `.github/workflows/release.yml` | run `package-dist.ps1 -NoBuild` and `package-msi.ps1`; no ExifTool step and no test run of their own |
| `tools/third-party-notices.ps1` | `$exifToolVersion = '13.64'`; writes ExifTool's notice (Perl terms, `exiftool_files\LICENSE`) into `THIRD-PARTY-NOTICES.txt` |
| `third_party/README.md` | lists ExifTool 13.64 (tested), shipped unmodified |

## Interpretation

### 6. For the seam

**Operations of a trait at the worker's request level** (ADR 0032 Q-E2). The worker, its pool
and the import call one `ExifTool` per process, so the trait is most naturally the set of
today's public `impl ExifTool` methods that these callers use, one instance per process, plus a
way to start one:

| Operation | Calls behind it | Callers |
|---|---|---|
| `start` (a factory) and `ready_to_write` (today `version` ≥ 13.64) | C0, C1 | worker, both pools, import |
| `read_folder_values(images)` | C6 | `Read` |
| `read_metadata(image, fallback)` | C2, C3 | `ReadMetadata` |
| `read_metadata_many(images, fallback)` | C4, C5 | `ReadFilterValues` |
| `read_focus_point(image)` | C7 | `ReadFocusPoint` |
| `read_camera_data(image)` | C8 | `ReadCameraData` |
| `write_rating_safely` | C2, C3, C11, C12, C13 | `Write` |
| `write_orientation_safely` | C9, C11, C12, C13 | `WriteOrientation` |
| `write_capture_time_safely` | C2 (extra tags), C3, C11, C12, C13 | `WriteCaptureTime` |
| `write_edits_safely` | C2, C3, C11, C12, C13 | `WriteEdits` |
| `apply_template_file_safely` | C2, C3, C11, C12, C13 | `ApplyTemplate`, the import |

- **inference:** a trait over the worker's requests themselves (`MetadataWorker`'s methods)
  exists already as `MetadataSubmit` in `pw-loupe`; it fakes the whole worker, so it cannot put
  two backends behind one worker. The seam ADR 0032 wants (both backends run against the same
  tests, Q-E3, and side by side, Q-E11) is one level lower, the table above. Confirm by writing
  H1's trait and seeing that `worker.rs` and `write_pool.rs` need no ExifTool type besides it.
- **inference:** `write_pool::Job<T>` is `FnOnce(&mut ExifTool) -> T` and `JobAnswer::TooOld`
  carries a `ToolVersion`; both name ExifTool and must take the trait (or a generic) in H1.
- **hypothesis:** inside the writes, the three steps `snapshot` (C11), the copy's write (C12) and
  `image_data_hash` (C13) are better as a second, inner seam of `write_safely` (a "writer" and a
  "verifier"), since H2, H6 and H7 replace C12 per format while H8 replaces C11 and C13, and
  Q-E11's trial (the new code writes, ExifTool checks) needs exactly that split. Confirm when H2
  is written: if the sidecar write must keep ExifTool's verification, the split is needed.
- **Not covered** by such a trait: C14 and C15 (the template thread, point 7); the version as a
  number shown to the user (`exiftool_version` → `exiftool_message`, `MIN_EXIFTOOL_VERSION` in
  three `pw-loupe` texts); `exiftool_program()` and `-config`; `restart()` (unused); the tests'
  own `execute` calls (point 5); the tools and packaging of point 5.

**Seams `pw-loupe` already has:** `RatingWriter` (`ratings.rs`), `OrientationWriter`
(`orientations.rs`) and `MetadataSubmit` (`metadata.rs`, with `FakeSubmit` in its tests and
`FakeWriter` in the other two), all over `MetadataWorker`'s request methods; `main.rs` calls
`exiftool_version` and `set_options` outside them. In `pw-metadata`, `safe_write::ImageCheck`
is the seam for the image checks (`NoImageCheck`, `pw-imagecheck`'s real one). `ImportWorker` and
`TemplateIo` take a program name and arguments (`start_with_exiftool_args…`, `TemplateIo::start`),
which is how their tests put in a fake; neither has a trait.

**A split of H1 into tasks by file (proposal; each one layer):**

1. **H1a, golden files:** a script that makes the synthetic files (Q-E3) and a test file in
   `pw-metadata/tests/` that reads and writes them through today's methods and compares by
   content. No product code.
2. **H1b, the trait:** a new `pw-metadata/src/backend.rs` with the trait and its implementation
   for `ExifTool` (delegating to the methods that exist), `lib.rs` exports. No caller changes.
3. **H1c, the pool:** `write_pool.rs` (`Job<T>`, `Running`, `start_tool`, `JobAnswer::TooOld`)
   over the trait and a factory; its tests with the fake.
4. **H1d, the worker:** `worker.rs` (`OwnProcess`, `run`, `handle`, `Write::run`) over the trait;
   `MetadataWorker::start_with` keeps its program arguments for the ExifTool factory.
5. **H1e, the import:** `pw-loupe/src/import_worker.rs` (`IptcRuntime::exiftool`,
   `write_template`, `submit_template`) over the factory; the broken process of point 1 found
   on the way.
6. **H1f, the shell:** `main.rs` (`check_exiftool`, the worker and import starts) and
   `shell_text.rs` if the "missing / too old" message becomes the backend's.

- **inference:** `worker.rs` (4 089 lines, half of it tests) is the largest file; H1d alone may
  exceed the eight-file rule only in its tests. The template thread is not in this list (point
  7).

### 7. What ADR 0032 leaves open

- **The template files** (C14, C15; `template_file.rs`, `template_io.rs`). **Proposal:** a step
  of their own, **after H2 and H3**, using their XMP engine. **inference:** a template file is a
  plain XMP file written by the same write plan with `FileState` of a RAW (XMP only) and read by
  the same `xmp_values` as a sidecar; the only additions are `rawstride:AddTo` and the rename
  from `.saving`. With a Rust XMP writer the Perl config, `-config`, the 8.3 short path,
  `NoConfig`, `PercentInFolder` and the separate ExifTool process all go; the template thread
  stays (file work off the window's thread). It needs both read and write, so it cannot come
  before H3; it touches no original, so it could be the first user of the engine. Confirm by
  writing H2's task and checking that C14's arguments are a subset of a sidecar's.
- **Embedded XMP and the IIM block when reading:** C2 and C6 read the XMP packet and the IIM
  block (with `CurrentIPTCDigest`, an MD5 over the block) **inside** JPEG, TIFF and DNG. H3 names
  "XMP sidecar and standard-tag read"; neither the embedded XMP nor the IIM block's location and
  checksum is named in any step. **Proposal:** H3 names them, or H6 and H7 each start with the
  reader of their format.
- **The orientation read (C9)** and **the folder values (C6)**: reads, so H3; ADR 0032 does not
  list them.
- **The verification of a sidecar:** C11 on an XMP file (`check_file_type` = `XMP`,
  `verify_copy`, `verify_new_sidecar`) is the safe write's check for H2's sidecars, but H8 is
  worded for the image data hash. **Proposal:** H2 says whether a Rust-written sidecar is checked
  by ExifTool (Q-E11's trial) or by the Rust reader of H3.
- **The process lifecycle and version (C0, C1):** they fit no step before H9; the "ExifTool is
  missing / too old" window and the D9 refusal need a decision on what the user is told when
  only part of the work still needs ExifTool (for example only All Camera Data, Q-E6 (a)).
- **Value forms (point 4):** the dates, `True`/`False`, the PLUS vocabulary codes without their
  URI prefix and the Lang Alt keys are ExifTool's forms that `read.rs`, `vocabulary.rs` and
  `validate.rs` expect. A Rust reader either gives the same forms or those modules change; no
  step says which.
- **`tools/raw-preview-survey.ps1`** and `tools/preview-bench`: a developer tool; it stays with
  ExifTool in the test suite and fits no step.

## Follow-up

### 8. Corrections to ADR 0032 §1–§5

1. **§1 and Q-E2 name `pw-ingest`:** "`pw-metadata`, `pw-ingest` and `pw-loupe` call it", and
   "`pw-ingest` and `pw-loupe` also start ExifTool themselves (`import_worker`, `template_io`)".
   `pw-ingest` does not: its `Cargo.toml` depends only on `pw-raw` (with the comment that
   `pw-metadata` is added when the templates are wired in), and its one mention of ExifTool is a
   doc comment (`exiftool -P`). `import_worker.rs` and `template_io.rs` are `pw-loupe`'s. (The
   "Related" list's "`pw-ingest`: … the template is written with it" is the same.)
2. **§1 "four processes for writes since T268":** incomplete. The worker keeps its own process
   for reads besides its pool of four; an import with a template has a pool of four of its own;
   the template thread has one: up to **10** at once (point 1).
3. **§1's list of uses** lacks the focus point read (C7), the folder values (C6: ratings, labels,
   XMP orientation and capture time of a folder), the filter's batch read (C4, C5), the
   orientation read before a rotation (C9), the capture-time correction (ADR 0020 C3), the
   template files (C14, C15, with `-config`) and the version check (C1).
4. **§1 "`pw-imagecheck`'s tests too":** also `pw-imagecheck`'s four examples and
   `pw-metadata`'s example, `pw-metadata/src/worker.rs`'s 24 and `pw-loupe`'s 12 tests (point 5).
5. **§1 "`pw-metadata` has its own IIM reader (`iim.rs`)":** the reader is `iim_read.rs`
   (`parse_block`, `iim_values`), with `iim.rs` for the encodings; the block itself and its
   current checksum still come from ExifTool (`-b -IPTC`, `CurrentIPTCDigest`).
6. **§2.1 "The safe write's checks (`ImageDataHash`, a full listing before and after)":**
   incomplete. The checks also use `File:FileType` by content (§9.1 point 1), `-validate`'s
   counts (the structure), `ExifTool:Error`, the copy's `CurrentIPTCDigest` (Q21) and the write's
   summary and warning lines (`HARMLESS_WRITE_WARNINGS`); and a sidecar's write is checked by the
   same listing.
7. **§2.2 "three readings with a SHA-256":** right for an existing image file, but every write
   also starts with a read (C2, and C3 for a RAW, or C9): an embedded write is 5 ExifTool calls,
   a RAW's sidecar write 6 (point 2).
8. **§3 point 5** names "the installer": `package-msi.ps1` and `RawStride.wxs` do not name
   ExifTool and need no change of their own. The list lacks `exiftool_program()` (the program
   folder's `exiftool.exe`), `tools/third-party-notices.ps1` (`$exifToolVersion`),
   `THIRD-PARTY-NOTICES.txt` and `package-dist.ps1`'s expected top level; `ci.yml`'s pinned
   ExifTool stays while the tests use it. `third_party/` holds only its `README.md` row.
9. **§4, "H1 touches `worker.rs` and `import_worker.rs`, the largest users":** `import_worker.rs`
   sends no command itself; it starts processes and pools and calls
   `apply_template_file_safely`. The commands are in `read.rs`, `lib.rs`, `edit.rs`,
   `safe_write.rs`, `verify.rs`, `camera_data.rs`, `focus_point.rs` and `template_file.rs`; H1
   also touches `write_pool.rs`, `template_io.rs` (if the templates move behind it) and `main.rs`.
10. **Q-E4, "an atomic write (`.xmp.tmp` then rename)":** a sidecar is written today by the whole
    safe write (journal entry, `<name>.pwtmp-<hex>.xmp`, `ReplaceFileW` with a `.pwbak-` backup,
    a final check); a `.xmp.tmp` and a rename would be a weaker path and a name the journal's
    recovery does not know.
11. **Q-E8 "ADR 0004 §3":** ADR 0004 has no numbered sections; the measurement (a DNG's preview
    offset moved from 6 484 588 to 9 126) is in "Decision", point 3.
12. **Q-E12 "The same ones and no new ones":** RawStride also writes template files (plain XMP,
    C14), a fifth kind of file.
13. **Q-E15 "a crash there does not stop RawStride"** holds for the worker, the pools and the
    template thread, which drop a broken process and start a new one. It does not hold for the
    import's single process (point 1), which the app does not use today (4 processes).
    **"A panic is caught where the reader is called (as `write_pool.rs` does today)":** only the
    pool's jobs (the writes) are under `catch_unwind`; the reads on the worker's own process are
    not, so a panic in a reader would end the worker thread.

**Other findings for the reviewer** (outside ADR 0032; no change made):

- The import worker's single ExifTool process is never replaced once broken (point 1); only
  tests and a `write_processes` of 1 use that path.
- The template thread checks no version, so a template is saved with an ExifTool older than 13.64.
- `main.rs`'s doc comment at `disk_listing_held` names `-overwrite_original` (point 4).
- ADR 0007 §9.1 point 3 gives the listing as `-a -G1 -s`; the snapshot is C11's arguments.
- `docs/TESTING.md` §4.5's `PW_EXIFTOOL_PL` is not supported by the `pw-loupe` tests (point 5).
