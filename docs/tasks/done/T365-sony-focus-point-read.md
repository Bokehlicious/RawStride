# T365. ADR 0027 W9a: the Sony focus point read on the metadata worker — Done

- **Why:** ADR 0027 §3.9 and W9-Q1, W9-Q2, W9-Q4, W9-Q5, W9-Q6, W9-Q10 (answered by the owner
  2026-11-29, ADR 0027 §4.8). The preview is to draw the camera's focus point of a Sony ARW. The
  values come from **ExifTool on the metadata worker** (W9-Q2: RawStride decodes no maker note
  itself, ADR 0023 §6; LibRaw lacks `FocusFrameSize`), once per image and only while the focus
  point is on. This task makes the read and the worker request; nothing is drawn yet. The first
  task of W9a's chain **T365** → T366 → T367 → T368.
- **What the reviewer checked (2026-11-29, ExifTool 13.64 on the owner's files and a code read):**
  - The owner's ARW files (ADR 0027 §4.8): every file has `Sony:FocusLocation` as four numbers,
    the image's width and height and the point's x and y from the top left, for example
    `8640 5760 4698 2460` (ILCE-1) and `9504 6336 5197 3168` (ILCE-7RM4A, turned 270°, sensor
    orientation). `Sony:FocusFrameSize` is three numbers, width, height and a flag: valid with flag
    257 (`513 516 257`), not valid with flag 0 (`1323 996 0`, Flexible Spot; ExifTool prints "n/a"
    then); the ILCE-7RM4A files have no `FocusFrameSize` at all. These arguments were tried on the
    owner's files:
    `-j -G1 -Sony:FocusLocation# -Sony:FocusFrameSize# -Sony:FlexibleSpotPosition# -Sony:FocusMode# -Sony:AFAreaModeSetting <file>`
    and answer (one object per file; `#` gives the number, the key has no `#`):
    ```json
    {"SourceFile": "…/TN005701.ARW", "Sony:FocusLocation": "8640 5760 4698 2460",
     "Sony:FocusFrameSize": "513 516 257", "Sony:FlexibleSpotPosition": "0 0",
     "Sony:FocusMode": 3, "Sony:AFAreaModeSetting": "Wide"}
    {"SourceFile": "…/TN006331.ARW", "Sony:FocusLocation": "8640 5760 4725 2400",
     "Sony:FocusFrameSize": "1323 996 0", "Sony:FlexibleSpotPosition": "350 200",
     "Sony:FocusMode": 3, "Sony:AFAreaModeSetting": "Flexible Spot"}
    {"SourceFile": "…/TN100423.ARW", "Sony:FocusLocation": "9504 6336 5197 3168",
     "Sony:FlexibleSpotPosition": "350 240", "Sony:FocusMode": 3,
     "Sony:AFAreaModeSetting": "Expanded Flexible Spot"}
    ```
    `AFAreaModeSetting` is read as ExifTool's text (no `#`), because its numbers differ between
    camera families; `FocusMode` 0 is "Manual" (ExifTool's Sony table). A file of another maker
    answers with only `SourceFile`.
  - `crates/pw-metadata/src/read.rs`: `ExifTool::read_json(&mut self, args: &[String], file:
    &Path) -> Result<Map<String, Json>>` (about line 260, `pub(crate)`): the first JSON object,
    or `Error::ExifTool` with ExifTool's message when there is no answer (a missing file gives
    none). It does not add the file: the path must be the last element of `args` (as
    `image_args`, about line 500); `file` is used only in messages. `ExifTool::execute`
    (`exiftool.rs` about line 233) adds `-charset filename=utf8` itself.
  - `crates/pw-metadata/src/worker.rs`: `Request` (about line 237) and `Event` (about line 161);
    `MetadataWorker::read_metadata` (about line 415) and its arm in `handle` (about line 1054,
    `Request::ReadMetadata`; `unavailable` is a closure there), the model for the new request;
    `Write::from_request` (about line 865) gives every request that is not a write back with
    `other => Err(other)`, so a read runs with the worker's own process, after every earlier
    write, in `run_pooled` too. **Two exhaustive matches on `Event` in the file's own tests** need
    the new event too: the or-pattern `other @ (Event::MetadataRead { .. } | … )` of the
    start-failure test (about line 1568) and `id_of` (about line 2614). `metadata_result` (about
    line 1406, in the outer `tests` module) waits for a `MetadataRead`; the tests with a real
    ExifTool are in `#[cfg(windows)] mod real_exiftool` (about line 2870), with the helpers
    `start(checks, journal)` (about line 2908) and `jpeg(folder)` (about line 2915) and the tests
    `read_metadata_gives_the_headline_of_a_jpeg` (about line 3113) and
    `read_metadata_of_a_missing_file_is_an_error` (about line 3126, with `TempDir` and
    `start(Arc::new(NoImageCheck), journal.path())`).
  - `crates/pw-metadata/src/lib.rs`: the module list (about lines 18–44) and `pub use worker::{…
    Event as WorkerEvent …}` (about line 54). `serde_json` (with `preserve_order`) is a normal
    dependency; `json!` is used in `journal.rs`'s tests.
  - `crates/pw-loupe/src/metadata.rs`: `MetadataCache::apply`'s `match` on `WorkerEvent` (about
    line 1518, arms to about 1700; called from `poll`) is **exhaustive**, so a new event needs an
    arm there or the workspace does not build. `crates/pw-imagecheck/examples/batch_timing.rs` matches only `EditsWritten` with a
    fallback and needs no change.
  - `crates/pw-metadata/tests/edit.rs` (about line 931): the model of a test on the files in
    `PW_TESTDATA`, ignored by default; the file is `#![cfg(windows)]` and starts ExifTool with
    its `exiftool()` helper (about lines 75–95: `PW_EXIFTOOL_PL` or `ExifTool::start()`, `-ver`
    checked).
- **Crates:** `pw-metadata`, `pw-loupe` (one arm). **Files:** `crates/pw-metadata/src/focus_point.rs`
  (new), `crates/pw-metadata/src/lib.rs`, `crates/pw-metadata/src/worker.rs`,
  `crates/pw-metadata/tests/focus_point.rs` (new), `crates/pw-loupe/src/metadata.rs` (only the
  arm of point 4), `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — two crates and the metadata worker (README, "Model").
- **What:**
  1. **The value** (new module `focus_point.rs`, `pub mod focus_point;` in `lib.rs` with a line
     for it in `lib.rs`'s module doc list (about lines 1–16), and
     `pub use focus_point::{FocusPoint, reads_focus_point};`):
     ```rust
     /// The camera's focus point of one image (ADR 0027 §3.9, W9).
     #[derive(Clone, Copy, Debug, PartialEq, Eq)]
     pub struct FocusPoint {
         /// The width and height of the image the point is given in, in the sensor's
         /// orientation (Sony: `FocusLocation`'s first two values).
         pub image: [u32; 2],
         /// The point, x and y from the image's top left, in the same pixels.
         pub at: [u32; 2],
         /// The camera's frame, width and height, centred on `at`, when the file gives a valid
         /// one; `None` for a point without a size (W9-Q4: a cross is drawn).
         pub size: Option<[u32; 2]>,
     }
     ```
     and `pub fn reads_focus_point(path: &Path) -> bool`: true exactly for the extension `arw`
     in any case (W9-Q1: only Sony in W9a; W9b–W9f add their makers here).
  2. **The rules** (W9-Q4, W9-Q5, W9-Q6, W9-Q10), in a pure function
     `fn focus_point_from(object: &Map<String, Json>) -> Option<FocusPoint>` (the object of the
     answer above), in this order; `None` means "no focus point in this file". **A list of
     numbers** below is a JSON string split on ASCII whitespace, each part ASCII digits only
     (no sign) that fits a `u32`; anything else (a JSON number, `+5`, a fraction) is not one:
     - `Sony:FocusLocation` missing, not a list of exactly four numbers, or with width or
       height 0 (also `0 0 0 0`, panoramas) → `None`; a point with x greater than the width or y
       greater than the height → `None` (x equal to the width is kept: `x ≤ width`,
       `y ≤ height`);
     - `Sony:FocusMode` the JSON number 0, or the JSON string `"0"` (manual focus) → `None`; a
       missing or other `FocusMode` does not stop the point;
     - `size`: `Sony:FocusFrameSize` a list of exactly three numbers with the third (the flag)
       not 0 and width and height both above 0 → `Some([w, h])`; missing, flag 0 or anything
       else → `None`;
     - **the centre** (W9-Q5, ExifTool: "If the focus location information cannot be obtained,
       the centre of the image will be used"): when `size` is `None` and `2 · x == width` and
       `2 · y == height` (compared in `u64`, so a large value cannot overflow), the point is kept
       only when `Sony:AFAreaModeSetting` is a JSON string that contains `Flexible Spot` (case
       as written; also "Expanded Flexible Spot") **and** `Sony:FlexibleSpotPosition` is the list
       of the two numbers 320 and 240 (the centre of the camera's 640 × 480 grid); otherwise
       `None`. A centred point **with** a valid size is kept.
     The aspect-ratio check against the shown image (W9-Q6) is not done here; the drawing
     (T368) does it, since only the view core knows the shown image's size.
  3. **The read:** `impl ExifTool { pub fn read_focus_point(&mut self, image: &Path) ->
     Result<Option<FocusPoint>> }` in `focus_point.rs`: for a path where `reads_focus_point` is
     false, `Ok(None)` **without calling ExifTool**; otherwise one `read_json(&args, image)`
     with `args` exactly the seven arguments above (`-j`, `-G1` and the five tags, no `-n`) and
     then `image.to_string_lossy()` as the last element, and `Ok(focus_point_from(&object))`
     (the module imports `serde_json::{Map, Value as Json}` as `read.rs` does). ExifTool's error (a missing file,
     no answer) is the `Err`. Nothing is written to the file (W9-Q10).
  4. **The worker request:** `Request::ReadFocusPoint { id, path }`, `pub fn
     read_focus_point(&mut self, path: PathBuf) -> std::result::Result<RequestId, SubmitError>`
     on `MetadataWorker` (doc comment: queued without blocking, answered with
     `Event::FocusPointRead`, run with the worker's own process after every earlier write, ADR
     0027 W9-Q2), and the event
     ```rust
     /// The answer to [`MetadataWorker::read_focus_point`] (ADR 0027 W9, T365): the point, `None`
     /// when the file has none, or the error as text.
     FocusPointRead {
         id: RequestId,
         path: PathBuf,
         result: std::result::Result<Option<FocusPoint>, String>,
     },
     ```
     handled in `handle` as `Request::ReadMetadata` is (without a running ExifTool the
     `unavailable()` text is the error). The module comment of `worker.rs` gets one line for it.
     The two test matches on `Event` (about lines 1568 and 2614, `id_of`) get
     `Event::FocusPointRead` (in the or-pattern; `id_of` gives its `id`).
     **In `crates/pw-loupe/src/metadata.rs`** only one arm is added to `apply`'s match,
     `WorkerEvent::FocusPointRead { .. } => {}`, with the comment "The focus point's reads (ADR
     0027 W9): taken by T368; none is sent before it." Nothing else in `pw-loupe` changes.
- **Tests to add:**
  - `focus_point.rs` (unit tests on `focus_point_from` with objects built with `serde_json::json!`
    from the three answers above): the ILCE-1 Wide answer gives at (4698, 2460), image (8640,
    5760) and size (513, 516); the Flexible Spot answer (flag 0) gives the point without a size;
    the ILCE-7RM4A answer (no `FocusFrameSize`) gives the point without a size; `FocusMode` 0
    gives `None`; `0 0 0 0` gives `None`; no `FocusLocation` (only `SourceFile`) gives `None`; a
    `FocusLocation` of three numbers, of text, or with x above the width gives `None`; the centre
    `8640 5760 4320 2880` without a valid size gives `None` with `AFAreaModeSetting` "Wide", with
    "Flexible Spot" and `FlexibleSpotPosition` "350 200", and gives the point with "Flexible Spot"
    and "320 240", and with "Expanded Flexible Spot" and "320 240"; the centre with a valid size
    (flag 257) gives the point with that size; `reads_focus_point` is true for `a.ARW` and
    `a.arw`, false for `a.jpg`, `a.RW2`, `a.arw.xmp` and a path without an extension.
  - `worker.rs`, in `mod real_exiftool` with its `start` and `TempDir`, and a helper
    `focus_point_result` modelled on `metadata_result` (it waits for the `FocusPointRead` and
    checks its path): the JPEG fixture as `bild.jpg` answers `Ok(None)` without a call to ExifTool;
    **the same fixture written as `bild.arw`** goes through ExifTool (which reads it by its
    content and answers with only `SourceFile`) and answers `Ok(None)`; a missing `saknas.arw`
    answers `Err`.
  - `crates/pw-metadata/tests/focus_point.rs` (`#![cfg(windows)]` and ExifTool started as
    `tests/edit.rs`'s `exiftool()` does; ignored by default, `#[ignore = "needs real camera
    files: set PW_TESTDATA and run with --ignored"]`): every `.arw` (any case) directly in
    `PW_TESTDATA` is read with `read_focus_point`; the test fails when `PW_TESTDATA` is not set
    or holds no ARW; every file gives `Ok(Some(point))`, the point lies in the image (`x ≤
    width`, `y ≤ height`), `image` has the ratio 3:2 within 1 % (the owner's two Sony models), and
    a `size`, where there is one, has `w ≤ image width` and `h ≤ image height`; it prints one line
    per file (name, image, point, size) for the report. The agent runs it with
    `$env:PW_TESTDATA = "D:\PhotoWorkflowData\RAW"; cargo test --workspace --test focus_point -- --ignored --nocapture`
    and pastes the result's summary line into the report (the owner's files: 19 ILCE-1 files, 14
    with a size, and 5 ILCE-7RM4A files without one, on 2026-11-29).
- **Not in this task:** the shown image's size and the aspect-ratio check (T366, T368); the key,
  the menu and the setting (T367); asking for the read, keeping the answers and drawing (T368);
  Sony's phase-detect points `FocalPlaneAFPointLocation` (W9-Q11, `backlog.md`); other makers
  (W9b–W9f).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency (`serde_json` is
  already one of `pw-metadata`'s). No user-visible text in this task.
- **Done when:** `.\tools\check.ps1` is all OK, the ignored real-file test above has passed, and
  `git diff --stat` and `git status` show only the files above (the two new files untracked).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (W9a's chain T365 → T366 → T367 → T368); waits for the cold read, the chain review and the owner's approval |
| 2026-11-29 | Blocked | Cold read: the two test matches on `Event` in `worker.rs` named (about lines 1568 and 2614); the pw-loupe arm is in `apply`, not `poll`; the real-ExifTool tests' module, helpers and lines corrected, a `bild.arw` test added so the read reaches ExifTool; `--nocapture`; the real-file test starts ExifTool as `tests/edit.rs`; the number parsing, `FocusMode` "0", the edge, `u64` for the centre, `FlexibleSpotPosition` as numbers and the size check made exact; `read_json`'s arguments; `git status` in Done when |
| 2026-11-29 | Blocked | Chain review (T365–T368), as a whole: each task builds on its own and the names agree; T368 got the most changes (browsing queues nothing, at most two reads in flight, a failed read tried again, a shown image's answer kept), T366 one (`focus_none` first), T365 the module doc line, T367 the glossary's Settings place; the reviewer corrected ADR 0027 W9-Q9's page name (Marks and Histogram) |
| 2026-11-29 | Open | The chain T365–T368 approved by the owner; set to Open by the reviewer |
| 2026-11-29 | Ready for review | Added the Sony ARW focus point reader and metadata worker request. The workspace check passed all steps (3024 passed, 117 ignored), and the separate ExifTool test read all 24 Sony ARWs, 14 with a valid frame size. |
| 2026-11-29 | Done | Review: the code follows the task; the reviewer's `check.ps1` all OK (3024 passed, 0 failed, 117 ignored; no clippy warnings, only the incremental hard-link warnings), the ignored real-file test 1 passed on all 24 ARW files (19 ILCE-1, 14 with a frame; 5 ILCE-7RM4A without). Independent review (one fresh agent): no bugs; nits only (`FocusMode` as `0.0` also manual, a relative path starting with `-`, the plain `expect` on `PW_TESTDATA`, the JPEG test proving no ExifTool call by a deleted file), none changed. The test with "Flexible Spot" uses `320\t240` instead of `320 240` (covered by "Expanded Flexible Spot"), accepted. Leftovers: none. No CHANGELOG line (nothing a user sees yet). T366 set to Open |
