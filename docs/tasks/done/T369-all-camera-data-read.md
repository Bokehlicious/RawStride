# T369. ADR 0023 A1: every tag of one file read on the metadata worker — Done

- **Why:** ADR 0023 §2.2, §2.3 and A1-Q1–A1-Q4, A2-Q1 (answered by the owner 2026-11-29, ADR
  0023 §3.1). The inspector and the preview are to show a section "All Camera Data" with every
  tag ExifTool reads in the image file. This task makes the read, the grouping and the worker
  request; nothing is shown yet. The first task of A1–A2's chain **T369** → T370 → T371 (A3 is
  T372, after them).
- **What the reviewer checked (2026-11-29, ExifTool 13.64 on the owner's files and a code read):**
  - **The arguments** `-j -a -G0:1:4 <file>` give one JSON object per file with keys of four
    shapes: `Family0:Name` (when group 0 and group 1 are the same, for example
    `Composite:ImageSize`, `ExifTool:ExifToolVersion`, `PrintIM:PrintIMVersion`, `RAF:…`),
    `Family0:Group1:Name` (`MakerNotes:Sony:FocusMode`, `File:System:FileName`,
    `XMP:XMP-xmpMM:HistoryAction`), `Family0:Group1:CopyN:Name` (a tag repeated within one
    group, `EXIF:IFD0:Copy1:SubfileType`, `MakerNotes:Sony:Copy1:Rating`) and `Family0:CopyN:Name`
    (`File:Copy1:…`), plus `SourceFile` without a colon. **Without the family 4 (`:4`) ExifTool
    gives each repeated tag only once**: the ILCE-1 ARW has 303 keys with `-G1` and 316 with
    `-G0:1:4` (70 `CopyN` keys in it); the Sony JPEG 232 and 245. Group names hold letters,
    digits, `-` and `_` (`XMP-xmpMM`, `ICC_Profile`, `ICC-header`, `SR2DataIFD3`), never a colon.
  - **The values:** JSON strings, JSON numbers (`"Sony:…": 3`, `"ExifTool:ExifToolVersion":
    13.64`, `"ExifIFD:…": 350`) and JSON arrays of strings and numbers (the image editor's TIFF:
    `"XMP:XMP-xmpMM:HistoryAction": ["derived", "saved", "saved"]`). No object (no `-struct`),
    no `null` and no `true`/`false` were seen. Binary data is the string
    `(Binary data 578292 bytes, use -b option to extract)` (`IFD0:PreviewImage`,
    `IFD2:JpgFromRaw`, `IFD1:ThumbnailImage`). Values up to about 400 characters.
  - **Errors:** a missing file gives no JSON and `Error: File not found - …` on stderr (`read_json`
    then returns `Err`, as for the focus point). A file of random bytes named `.arw` gives only
    `SourceFile`, `ExifTool:ExifToolVersion`, `ExifTool:Error: "File format error"` and the
    `File:System:…` tags; a text file named `.arw` gives `File:FileType "TXT"` and a few `File`
    tags. A truncated ARW (the first 200 kB) gives the tags it could read, without an error.
  - **The groups of the owner's formats** (group 0 → group 1, in the file's order): ARW
    `ExifTool, File:System, File, EXIF:IFD0, EXIF:SubIFD, XMP:XMP-xmp, XMP:XMP-xmpMM,
    EXIF:ExifIFD, MakerNotes:Sony, EXIF:InteropIFD, PrintIM, MakerNotes:SR2,
    MakerNotes:SR2SubIFD, MakerNotes:SR2DataIFD, MakerNotes:SR2DataIFD1–9, EXIF:IFD1, EXIF:IFD2,
    Composite`; RAF `…, File, RAF, EXIF:IFD0, EXIF:ExifIFD, MakerNotes:FujiFilm, …,
    MakerNotes:RAF, RAF:FujiIFD, Composite` (**the group-1 name `RAF` comes with group 0 `RAF`
    and with group 0 `MakerNotes`**); RW2 `…, EXIF:IFD0, PanasonicRaw, EXIF:ExifIFD,
    MakerNotes:Panasonic, …`; DNG (phone) `…, EXIF:IFD0, EXIF:SubIFD, Composite`.
  - `crates/pw-metadata/src/read.rs`: `ExifTool::read_json(&mut self, args: &[String], file:
    &Path) -> Result<Map<String, Json>>` (about line 260, `pub(crate)`): the first JSON object of
    the answer, or `Error::ExifTool` with ExifTool's message when there is no answer. The path
    must be the last element of `args`; `file` is only used in messages. `serde_json` has the
    feature `preserve_order`, so the `Map` keeps ExifTool's order; with `:4` every key is unique,
    so nothing is lost in the `Map`.
  - `crates/pw-metadata/src/focus_point.rs` (T365) is the model: `impl ExifTool { pub fn
    read_focus_point … }` with `read_json`, and a pure function on the answer's object, tested
    with `serde_json::json!`.
  - `crates/pw-metadata/src/worker.rs`: `Event` (about line 162; `FocusPointRead` about line
    196), `Request` (about line 245; `ReadFocusPoint` about line 268),
    `MetadataWorker::read_focus_point` (about line 433), its arm in `handle` (about line 1087), the
    module comment's list (about line 28). `Write::from_request`'s `other => Err(other)` (about
    line 914) already sends every request that is not a write to the worker's own process, after
    every earlier write. **Two exhaustive matches on `Event` in the file's own tests:** the
    or-pattern `other @ (Event::MetadataRead { .. } | Event::FocusPointRead { .. } | …)` (about
    line 1601) and `id_of` (about line 2647). `mod real_exiftool` (about line 2906) has `start`
    (about line 2943), `jpeg` (about line 2950), `TempDir`, and T365's
    `focus_point_result` (about line 3171) and its three tests, the model for this task's.
  - `crates/pw-metadata/src/lib.rs`: the module doc list (lines 1–17), the module list (about
    lines 19–45) and `pub use focus_point::{FocusPoint, reads_focus_point};` (about line 54).
  - `crates/pw-loupe/src/metadata.rs`: `MetadataCache::apply`'s `match` on `WorkerEvent` is
    exhaustive (the arm `WorkerEvent::FocusPointRead { id, result, .. }` about line 1671), so a
    new event needs an arm there or the workspace does not build. (Its tests only build
    `FocusPointRead` events for `cache.apply`, about line 2058; no other match needs the new
    event. `crates/pw-imagecheck/examples/batch_timing.rs` has a fallback arm.)
  - `crates/pw-metadata/tests/focus_point.rs` (T365) and `tests/edit.rs`'s `exiftool()` (about
    lines 75–94): the model of a test on the files in `PW_TESTDATA`, ignored by default.
- **Crates:** `pw-metadata`, `pw-loupe` (one arm). **Files:** `crates/pw-metadata/src/camera_data.rs`
  (new), `crates/pw-metadata/src/lib.rs`, `crates/pw-metadata/src/worker.rs`,
  `crates/pw-metadata/tests/camera_data.rs` (new), `crates/pw-loupe/src/metadata.rs` (only the
  arm of point 5), `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — two crates and the metadata worker (README, "Model").
- **What:**
  1. **The value** (new module `camera_data.rs`; `pub mod camera_data;` in `lib.rs` with a line
     in `lib.rs`'s module doc list, and `pub use camera_data::{CameraData, CameraGroup,
     CameraTag, CameraValue};`):
     ```rust
     /// Every tag ExifTool reads in one image file, grouped (ADR 0023 §2.2, §2.3, A1-Q1–A2-Q1).
     #[derive(Clone, Debug, Default, PartialEq)]
     pub struct CameraData {
         /// The groups in the order of ADR 0023 A2-Q1.
         pub groups: Vec<CameraGroup>,
     }

     /// One group: ExifTool's group 1 name and its tags in ExifTool's order.
     #[derive(Clone, Debug, PartialEq)]
     pub struct CameraGroup {
         pub name: String,
         pub tags: Vec<CameraTag>,
     }

     /// One tag: ExifTool's English tag name and its value.
     #[derive(Clone, Debug, PartialEq)]
     pub struct CameraTag {
         pub name: String,
         pub value: CameraValue,
     }

     /// A value as ExifTool gives it with print conversion (A1-Q3). The shown text is made in
     /// `pw-loupe` (T370), so another language can change it.
     #[derive(Clone, Debug, PartialEq)]
     pub enum CameraValue {
         /// A text, or a number in `serde_json`'s own form.
         Text(String),
         /// A list (a JSON array), each part as `Text` would hold it.
         List(Vec<String>),
         /// Binary data ExifTool did not extract: its size in bytes (A-Q6).
         Binary(u64),
     }
     ```
  2. **The rules**, in a pure function `fn camera_data_from(object: &Map<String, Json>) ->
     CameraData` (the answer's object, in its order):
     - **A key** is split on `:`. A key without a colon (`SourceFile`) is skipped. The last part
       is the tag name, the first is group 0. A middle part that is `Copy` followed by one or
       more ASCII digits is the copy number and is dropped (the tag is a row of its own, A1-Q3).
       Group 1 is the other middle part; when there is none (`Composite:ImageSize`,
       `File:Copy1:FileSize`), group 1 is group 0. A key with an empty part, with more than
       one middle part besides the copy number, or with two copy numbers, is skipped.
     - **Dropped** (A1-Q1 as changed by the owner on 2026-11-29): only the tag with group 0
       `ExifTool`, group 1 `ExifTool` and name `ExifToolVersion`. Every other tag of group
       `ExifTool` is kept (ExifTool's `Error` and `Warning` are about the file, for example
       "File format error"), in a group named `ExifTool`.
     - **Values:** a JSON string is `Binary(n)` when it is exactly `(Binary data {n} bytes, use
       -b option to extract)` with `{n}` ASCII digits that fit a `u64`; a JSON string that starts
       with `base64:` (ExifTool's JSON form of a value that is not valid UTF-8; none in the owner's
       files on 2026-11-29) is `Binary(n)` with `n` the decoded length, `len * 3 / 4` of the text
       after the prefix less one per trailing `=` (no decoding); otherwise `Text` as it is;
       a JSON number is `Text(number.to_string())`; a JSON array is `List` with each element as
       a string's or a number's text (an element of another kind as its `to_string()`); `true`
       and `false` are `Text("true")`/`Text("false")`; `null` is `Text("")`; an object is
       `Text(object.to_string())`. (A number is shown in `serde_json`'s form: `1.10` from ExifTool
       becomes `1.1`; accepted, noted in the module's doc comment.)
     - **Groups** (A2-Q1): the tags are gathered by **group 1 name**, each group's tags in the
       answer's order; a group-1 name that comes with two group-0 names (the RAF's `RAF` and
       `MakerNotes:RAF`) is one group. A group's place is decided **first by its name**
       (`System`, `File`, `IFD0`, `ExifIFD`, `Composite` take their places below whatever
       their group 0), then by the group 0 of its first tag. The order: `ExifTool` (only when it
       holds ExifTool's `Error` or `Warning` about the file: first, so a damaged file says so at
       the top), then `System`, then `File`,
       then `IFD0`, then `ExifIFD` (each only when
       present); then every group whose first tag has group 0 `MakerNotes`, in the order their
       first tags come; then `Composite`; then every other group in the order its first tag
       comes (`SubIFD`, `XMP-…`, `IPTC`, `ICC_Profile`, `IFD1`, `PrintIM`, …). A
       group without tags does not exist. An object with no kept tag gives `CameraData` with no
       groups.
  3. **The read:** `impl ExifTool { pub fn read_camera_data(&mut self, image: &Path) ->
     Result<CameraData> }` in `camera_data.rs`: one `read_json(&args, image)` with `args`
     exactly `-j`, `-a`, `-G0:1:4` and then `image.to_string_lossy()` as the last element (no
     `-n`, no `-u`, no `-b`, no `-struct`), and `Ok(camera_data_from(&object))`. Every file is
     read, whatever its extension (A1-Q2). ExifTool's error (a missing file, no answer) is the
     `Err`. Nothing is written to the file.
  4. **The worker request:** `Request::ReadCameraData { id, path }`, `pub fn
     read_camera_data(&mut self, path: PathBuf) -> std::result::Result<RequestId, SubmitError>`
     on `MetadataWorker` (doc comment: queued without blocking, answered with
     `Event::CameraDataRead`, run with the worker's own process after every earlier write, ADR
     0023 A-Q2), and the event
     ```rust
     /// The answer to [`MetadataWorker::read_camera_data`] (ADR 0023 A1, T369): every tag of the
     /// file, or the error as text.
     CameraDataRead {
         id: RequestId,
         path: PathBuf,
         result: std::result::Result<CameraData, String>,
     },
     ```
     placed after `FocusPointRead` in `Event` (and the request after `ReadFocusPoint`), handled
     in `handle` as `Request::ReadFocusPoint` is (without a running ExifTool the
     `unavailable()` text is the error). The module comment of `worker.rs` gets one line for it.
     The two test matches on `Event` (the or-pattern and `id_of`) get `Event::CameraDataRead`.
  5. **In `crates/pw-loupe/src/metadata.rs`** only one arm is added to `apply`'s match,
     `WorkerEvent::CameraDataRead { .. } => {}`, with the comment "The All Camera Data reads (ADR
     0023 A2): taken by T370; none is sent before it." (and the tests' match only if the build
     needs it). Nothing else in `pw-loupe` changes.
- **Tests to add:**
  - `camera_data.rs` (unit tests on `camera_data_from` with objects built with
    `serde_json::json!`): `SourceFile` and `ExifTool:ExifToolVersion` give no row, while
    `ExifTool:Error` is a row in group `ExifTool`; `EXIF:IFD0:Make` and `EXIF:IFD0:Copy1:Make`
    are two rows `Make` in one group `IFD0`, in that order; `Composite:ImageSize` is in group
    `Composite`; `File:Copy1:FileSize` is in group `File`; a key `A::B`, `A:B:C:D` (two middle
    parts) and `:B` are skipped; the binary text gives `Binary(578292)`, a text that only starts
    like it (`(Binary data many bytes, …)`) stays `Text`; a number `350` gives `Text("350")` and
    `13.64` `Text("13.64")`; `["derived", "saved", 3]` gives `List(["derived", "saved", "3"])`;
    **the order:** an object whose keys come as `ExifTool:Error`, `EXIF:SubIFD:…`,
    `File:System:FileName`, `XMP:XMP-xmp:…`, `MakerNotes:Sony:…`, `EXIF:ExifIFD:…`,
    `Composite:…`, `File:FileType`, `MakerNotes:SR2:…`, `EXIF:IFD0:…`, `RAF:RawImageFullSize`,
    `MakerNotes:RAF:RawImageWidth` gives the groups `ExifTool, System, File, IFD0, ExifIFD, Sony,
    SR2, Composite, SubIFD, XMP-xmp, RAF` with `RAF` holding both its rows (its first tag
    has group 0 `RAF`, so it is among the others); an object with only `SourceFile` gives no
    groups.
  - `worker.rs`, in `mod real_exiftool` with its `start` and `TempDir`, and a helper
    `camera_data_result` modelled on `focus_point_result` (it waits for the `CameraDataRead` and
    checks its path): the JPEG fixture (`jpeg(folder)`) answers `Ok` with groups that include
    `System` and `File`, `System` first; a missing `saknas.jpg` answers `Err`.
  - `crates/pw-metadata/tests/camera_data.rs` (`#![cfg(windows)]`, ExifTool started as
    `tests/edit.rs`'s `exiftool()` does; ignored by default, `#[ignore = "needs real camera
    files: set PW_TESTDATA and run with --ignored"]`): every file directly in `PW_TESTDATA` with
    the extension `arw`, `rw2`, `raf`, `dng`, `jpg`, `jpeg`, `tif` or `tiff` (any case) is read
    with `read_camera_data`; the test fails when `PW_TESTDATA` is not set or holds none of them;
    every file gives `Ok`, its first group is `System` (or `ExifTool` followed by `System`), it
    has a group `File`, and a group `ExifTool` holds only `Error` or `Warning` tags; every RAW (`arw`, `rw2`, `raf`)
    has a group `IFD0`, at least one group between `ExifIFD` and `Composite` (its maker note) and
    a `Binary` value somewhere (the owner's RAF has two); **every ARW has a group with two tags of
    the same name** (a repeated tag kept, A1-Q3; the ILCE-1 ARW's `IFD0` holds `SubfileType`
    twice with `-G0:1:4`) and more than 300 tags; it prints one line per file
    (name, number of groups, number of tags, the groups' names) for the report. The agent runs it
    with
    `$env:PW_TESTDATA = "D:\PhotoWorkflowData\RAW"; cargo test --workspace --test camera_data -- --ignored --nocapture`
    and pastes the result's summary line and the lines of one ARW, one RAF and the TIFF into the
    report (on 2026-11-29 the ILCE-1 ARW `TN005701.ARW` had 316 keys with `-G0:1:4`, so about 314
    tags).
- **Not in this task:** asking for the read, the cache and the texts (T370); the section,
  search and Copy (T371); Info's rows (T372); reading the sidecar (A-Q3: the sidecar's XMP stays in
  the Metadata section).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency (`serde_json` is
  already one of `pw-metadata`'s). No user-visible text in this task (the group and tag names are
  ExifTool's, A-Q5).
- **Done when:** `.\tools\check.ps1` is all OK, the ignored real-file test above has passed, and
  `git diff --stat` and `git status` show only the files above (the two new files untracked).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Open | Added (ADR 0023 A1, A1-Q1–A1-Q4, A2-Q1). |
| 2026-11-29 | Open | Cold read: doable with the named files; every name and line checked. Worked in: no second match in `pw-loupe`'s tests needs the event; a group's place by its name first; two copy numbers skipped; `ExifToolVersion` dropped by group and name; the event's place in `Event`; `base64:` values as `Binary` (ExifTool's JSON for non-UTF-8, none in the owner's files); the real-file test made stronger (a repeated tag kept in every ARW, more than 300 tags, `tif`/`tiff`/`jpeg`). Checked on the owner's files: RW2's `PanasonicRaw:…` keys have no group 1 of their own, the RAF has two binary values. Noted and accepted: a JSON number is shown in `serde_json`'s form (`1.10` → `1.1`); the RAF's `RAF` group, also holding `MakerNotes:RAF` rows, sits among the others after Composite; the ARW's ten small `SR2…` groups are listed one by one. |
| 2026-11-29 | Open | Chain review (T369–T372): the names, derives and signatures carry over to T370–T371. Worked in here: the group `ExifTool` (only ExifTool's `Error`/`Warning` once its version is dropped) placed first, so a damaged file says so at the top (the reviewer's proposal, approved with the tasks); `System` is a group of its own before `File` (A2-Q1's "System and File"). Other findings are in T370, T371 and T372 (a changed or deleted file's rows never shown for another file, tests of the wiring, hand-check points). |
| 2026-11-29 | Ready for review | Added the grouped ExifTool read and worker event with four parser tests and two worker tests. The ignored real-file test passed on all 79 images, including 24 ARW files with repeated tags. |
| 2026-11-29 | Done | Reviewed: matches points 1–5 and every test listed. `check.ps1` all OK (3059 passed, 0 failed, 118 ignored; no clippy warnings); the `PW_TESTDATA` test passed on 79 files (`TN005701.ARW` 25 groups, 314 tags; `_DSF4243.RAF` 11 groups). Extra review by one agent: nits only, accepted without change (a group `ExifTool` is ranked first whatever it holds, and an `ExifTool:CopyN:ExifToolVersion` would also be dropped; ExifTool gives neither with these arguments). The reviewer updated `docs/test-inventory.md` (pw-metadata 589 unit tests, the new real-file row). No leftovers. |
