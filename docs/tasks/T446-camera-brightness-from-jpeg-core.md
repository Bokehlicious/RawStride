# T446. The camera's brightness worked out from the embedded JPEG: the view core — Open

- **Why:** ADR 0027 W11 (§3.4, §4.10, W11-Q1–W11-Q7, owner 2026-12-05). The camera's brightness
  (Shift+B) today uses only the file's own value (DNG `BaselineExposure`, the Fujifilm value),
  which ARW and RW2 do not carry and which matches the camera's JPEG only roughly. The value is
  now worked out by comparing the embedded JPEG with the RAW statistics, for every RAW format
  with a usable embedded JPEG; the file's value is the fallback. This task is the view core; T447
  makes the shell's hover texts.
- **Crates:** `rawstride-viewcore` (and two shell files, only to keep them compiling, point 7).
- **Files:** `crates/rawstride-viewcore/src/exposure.rs`, `backend.rs`, `native.rs`, `state.rs`,
  `core.rs`, `lib.rs` (exports only); `crates/rawstride-viewcore/tests/native_files.rs`;
  `crates/rawstride/src/preview_text.rs` and `crates/rawstride/src/loupe_text.rs` (point 7 only);
  `docs/test-inventory.md`.
- **Model:** Opus — more than one crate and about nine files, a new job in the view core's
  scheduler (a state machine), and a measurement whose result decides the next task.
- **What:**
  1. **The rule** in `exposure.rs`, plain functions with no I/O:
     - `pub enum JpegUnusable { NoJpeg, Unreadable, NoStatistics, TooDarkOrBright }`: why the
       embedded JPEG gives no value (W11-Q4). `NoJpeg` covers a file without an embedded JPEG and
       one whose largest embedded JPEG is shorter than 640 px on its long side.
     - `pub enum CameraOrigin { Jpeg, File(JpegUnusable), None(JpegUnusable) }`: where the current
       image's camera brightness came from: worked out from the JPEG; the file's value, because
       the JPEG gave none; or no value at all.
     - Both derive `Clone, Copy, Debug, PartialEq, Eq` (`ExposureState` is `Copy` and
       `PartialEq`).
     - `fn median_bin(bins: &[u64; 256]) -> Option<usize>`: the smallest bin `b` whose running sum
       `s` satisfies `2 * s >= total`, in integers as `percentile_999`; `None` for no pixels.
     - `pub fn camera_from_jpeg(raw: &Statistics, jpeg_green: &[u64; 256]) -> Result<f64, JpegUnusable>`:
       - `raw.origin` not `StatisticsOrigin::RawData`, or no pixels in `raw.histogram[1]`:
         `Err(NoStatistics)`; no pixels in `jpeg_green`: `Err(Unreadable)`;
       - `r` = the median bin of `raw.histogram[1]` (the green channel), `j` = the median bin of
         `jpeg_green`; if either is **below 8 or above 247**: `Err(TooDarkOrBright)`;
       - `lr = srgb_to_linear((r + 0.5) / 256)` (the RAW histogram's bins span 0–1 on the
         sRGB-like curve, U7-Q3), `lj = srgb_to_linear(j / 255)` (the JPEG's bins are its 8-bit
         values); `Ok(log2(lj / lr))`, **not rounded and not limited** (the render limits it
         through `Ev::from_ev`, and the hover text shows the unlimited value, W5-Q5).
  2. **The backend:** a new method on `Backend` in `backend.rs`,
     `fn embedded_green_histogram(&self, path: &Path) -> Result<[u64; 256], JpegUnusable>`, with a
     default body returning `Err(JpegUnusable::NoJpeg)` (the test backends keep working; the
     state tests give their own). It needs no session. In `native.rs`:
     - a TIFF file (`rawstride_raw::is_tiff_file`) or a file `rawstride_raw::inspect` cannot read:
       `Err(NoJpeg)`; no `PreviewSize::Large` preview: `Err(NoJpeg)`;
     - `read_preview` or the decoder's `header` fails: `Err(Unreadable)`; the header's long side
       below 640: `Err(NoJpeg)`;
     - decode at the **smallest** `rawstride_libjpeg::Scale` (`Eighth`, `Quarter`, `Half`,
       `Full`, in that order) whose scaled long side is at least 640 (the scaled size from
       `Scale::size`, which rounds up); a failed decode: `Err(Unreadable)`. A new `Decoder` per
       call (it is not `Sync`);
     - count the green byte of every whole pixel into 256 bins, **before** any colour
       conversion (as `jpeg_statistics`, U7-Q5); every pixel is counted, borders included.
  3. **The job:** a new `Job::CameraJpeg(Key)` and `Task::CameraJpeg { generation, key, path }` in
     `state.rs`, run in `core.rs` by calling `embedded_green_histogram(&path)` and handing the
     result to a new `State::finish_camera_jpeg(generation, key, result)` (its time is not
     recorded in `Stats`). It lends no session and is booked in `running` as `Open` is; a result
     of an older generation is dropped.
     - **The metadata write** (`State::release`): the job reads the file. `pick` skips a
       `CameraJpeg` whose path is releasing, as it skips `Open` (the `releasing` check in
       `pick`). The path of each running `CameraJpeg` is booked in a new
       `reading: HashMap<(u64, Key), PathBuf>`: filled in `pick` when the task is handed out,
       removed in `finish_camera_jpeg` whatever the generation. `release`'s `none_left` also
       requires `!self.reading.values().any(|p| p == path)`, so the write waits for a running
       read of its file.
     - **Beside `Open`:** `pick` today skips `Open(key)` while any job of that key runs. That
       check ignores a running `CameraJpeg`, so the JPEG read and the open of the same image run
       on two workers at once. A `CameraJpeg` for an image no longer wanted is not stopped
       (`stop_unwanted` handles only renders): accepted, its cost is under point 8's limit.
     - The results are kept in a map `camera_jpeg: HashMap<Key, Result<[u64; 256], JpegUnusable>>`
       beside `camera_ev`, cleared and carried over in the same places (`camera_ev.clear()`, the
       `camera_ev = self.camera_ev…` carry-over when the file list changes); add
       `self.camera_jpeg.keys()` to the chain of keys in `holds_state_for`, since an entry can
       exist without a session. An `Err(Unreadable)` (a read error, a file in use or removed) is
       kept and **not retried** until a new folder or a reload, as `failed` is.
  4. **When it is made** (W11-Q5): only while `exposure_mode == ExposureMode::Camera`, only for a
     `Source::Raw` key, for the current image and the prefetched neighbours, exactly where auto
     exposure's statistics are made today:
     - `waiting_for_auto_exposure` is renamed `waiting_for_exposure` and in Camera mode is true
       while the key's statistics **or** its `camera_jpeg` entry is missing; `waiting_for_auto`
       uses it.
     - In `plan_wants`, the prerequisites of a waiting key are **independent**, not one
       `else if` chain: push `Job::CameraJpeg(key)` if its `camera_jpeg` entry is missing (in
       both branches, with and without a session; it holds no session); push `Statistics` (or
       `Open` without a session) only if `!self.statistics.contains_key(&key)`; push `Balance`
       if `wb_of(key)` is `None`, as today; `continue` if any of them is pending. So statistics
       that exist (for example after Auto → Camera) are never made again, auto white balance is
       not held back by the JPEG, and a key whose statistics and JPEG entry are both there opens
       no session for them.
     - A jump or a new folder therefore **waits for the value** before the first view (W5-Q4's
       rule, V2). Auto mode is unchanged; Off mode makes neither.
  5. **The base and the origin:** a new function `fn camera_base(&self, key) -> (ExposureBase,
     Option<CameraOrigin>)` used by `exposure_base` (which returns its first part) and by the
     frame (point 6). Camera mode:
     - a key that is not `Source::Raw`: `(CameraNone, None)` (as today, no origin);
     - statistics or `camera_jpeg` entry missing: `(CameraWaiting, None)`;
     - the **reason**, in this order: the `camera_jpeg` entry is `Err(r)`: `r`; else statistics
       `Unavailable`: `NoStatistics`; else `camera_from_jpeg(stats, hist)`;
     - `Ok(ev)`: `(Camera(ev), Some(Jpeg))`;
     - a reason and the file's value `Some(v)` in `camera_ev`: `(Camera(v), Some(File(reason)))`;
       a reason and no file value: `(CameraNone, Some(None(reason)))`.

     `ExposureBase` itself is **not** changed; `CameraWaiting`'s doc comment becomes "the file's
     statistics or its embedded JPEG are not read yet". **`exposure_of` gives `None` for
     `CameraWaiting`**, as for `AutoWaiting`, so no view is rendered at a value that is about to
     change. `adjust_state` treats `CameraWaiting` as it treats `AutoWaiting` (never `Shown`
     while waiting, even when a 0 EV view of the image is resident), and `ExposureState::total`'s
     doc comment becomes "zero while auto exposure or the camera's brightness waits".
     `step_exposure`'s limits and the compare's second core (its own `ViewCore`, which
     schedules its own `CameraJpeg`) follow from the base (W5-Q3: each side its own value).
  6. **What the shell reads:** `ExposureState` gains `pub camera: Option<CameraOrigin>`: the
     second part of `camera_base` for the current image while the mode is Camera, else `None`.
     `CameraOrigin` and `JpegUnusable` are exported from `lib.rs`.
  7. **The shell keeps compiling:** in `preview_text.rs` and `loupe_text.rs`, add `camera: None`
     to every `ExposureState { … }` literal (tests and constants). Nothing else in the shell
     changes; the hover texts are T447's.
  8. **The measurement** (W11-Q2, W11-Q4, W11-Q5), an ignored test in `native_files.rs` that
     prints one line per RAW file in `PW_TESTDATA` (every ARW, RW2, RAF and DNG): the file name;
     the embedded JPEG's size and the scale decoded; the value from `camera_from_jpeg` (or its
     reason); the same value worked out with a **half-size render at 0 EV** in place of the RAW
     statistics (`backend.render_half(&mut session)`, whose pixels are before the conversion to
     the display); the render's green median bin `g` taken as `g / 255` and back to linear with
     LibRaw's default curve, since `pwlr.cpp` does not set `gamm`: BT.709 (`gamm` 0.45 and 4.5),
     `L = V / 4.5` for `V < 0.081`, else `((V + 0.099) / 1.099)^(1 / 0.45)`; check that default in
     LibRaw 0.22's source if it is at hand and say in the log whether you did; the 8/247 limits
     are not applied to the render's side); the difference of the two; the file's own value; the
     time of `embedded_green_histogram` in ms (median of 5 calls); and, per side of the decoded
     JPEG (top, bottom, left, right), the number of rows or columns counted from the edge inward
     in which every pixel has all three channels at most 2 (black borders). The test decodes the
     JPEG itself again for the size, scale and borders (`rawstride_raw`, `rawstride_libjpeg`). It
     asserts only that every file gives a line and that at least one ARW gives `Ok`.
- **Tests to add:**
  - `exposure.rs`: `median_bin` (one bin, two halves, the exact half goes to the lower bin, no
    pixels); `camera_from_jpeg`: RAW bin 127 and JPEG value 127 give about 0.0, RAW bin 127 and
    JPEG value 174 give about +1.0 (0.996), each within **0.02**; a darker JPEG gives a negative
    value; a
    median at bin 7 or 248 on either side gives `TooDarkOrBright`, bins 8 and 247 do not; not
    `RawData` or empty RAW green gives `NoStatistics`; empty JPEG gives `Unreadable`.
  - `state.rs`, with a test backend: in Camera mode the first view of a jump waits for both the
    statistics and `CameraJpeg` (the render job comes after both); `Ok` gives `Camera(ev)` and
    origin `Jpeg`; `Err` with a file value gives `Camera(file)` and `File(reason)`; `Err` without
    one gives `CameraNone` and `None(reason)`; statistics `Unavailable` gives the reason
    `NoStatistics`; Off and Auto mode never schedule `CameraJpeg`; a JPEG-mode key never does; a
    result of an older generation is dropped; a new folder clears the map; a JPEG `Err` wins over
    unusable statistics as the reason; `exposure_of` is `None` while `CameraWaiting`; a key
    with statistics and its JPEG entry opens no session for them; `CameraJpeg` is not picked
    while its path is releasing, and `release` waits while one of its path runs (`reading`);
    Camera mode with the statistics already there plans `CameraJpeg` but no `Statistics`, and
    a missing auto white balance is planned beside a missing JPEG entry; with a 0 EV view
    resident, Camera mode is `AdjustState::Waiting` until both results are in; statistics made
    again at other `levels` still give `Camera(ev)`; an `Open` of a key is picked while its
    `CameraJpeg` runs.
  - **Existing tests:** `camera_exposure_preserves_the_file_value_and_limits_the_render` and
    `disabling_adjustments_waits_for_the_plain_picture` (`state.rs`) set Camera mode and expect
    the file's value right after the open. Extend them, without changing what they assert: after
    the open, finish the image's statistics and its `CameraJpeg` with `Err(JpegUnusable::NoJpeg)`,
    so the file's value is used as before. If another existing test needs more than that, stop
    and report.
  - `native_files.rs` (ignored, real files): point 8's measurement; and
    `embedded_green_histogram` gives `Ok` with pixels for an ARW and `Err(NoJpeg)` for a TIFF.
- **Not in this task:** the hover texts and the glossary (T447); any change to the mark's text;
  excluding black borders (only measured; if a border is found, the owner decides, W11-Q4);
  auto exposure's rule. Until T447 the hover says "from the camera" for both sources (true of
  both); accepted.
- **Rules:** `README.md`'s rules; no new dependencies. **Stop and report before going on** if
  point 8 shows, on any file where both values exist, a difference of more than **1/6 EV**
  (compared exactly as `diff.abs() > 1.0 / 6.0`) between the statistics' value and the render's,
  or a median time of `embedded_green_histogram` above **50 ms** (`> 50.0`) (W11-Q2, W11-Q5): the
  owner decides. The tests may
  pass while you stop; say so in the log.
- **Done when:** `.\tools\check.ps1` is all OK; the ignored tests of `rawstride-viewcore`'s
  `native_files.rs` pass with `PW_TESTDATA` set (`.\tools\check.ps1 -Ignored`, or the crate's
  ignored tests by name if the reviewer says so), with point 8's lines pasted into the log; and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added (ADR 0027 W11, §4.10); waits for its cold read and the chain review |
| 2026-12-05 | Blocked | Cold read: two existing Camera-mode tests would break (now extended with the statistics and a `NoJpeg` result, assertions kept); `CameraJpeg` now skipped while its path is releasing and waited for by `release` as `Open` is; a non-RAW key has no origin; the reason's order fixed and `camera_base` named; `exposure_of` is `None` while `CameraWaiting`; `CameraJpeg` planned before `Open` in both branches; derives, `holds_state_for`, no time in `Stats`, `Scale::size`, a `Decoder` per call; point 8 names `render_half`, the BT.709 inverse, the render's bins, the borders per side; the unit test's bins named; limits as exact comparisons |
| 2026-12-05 | Open | Chain review (T446, T447): `release` does not wait for a running `Open` today, so the "stop if not" was replaced by a `reading` map for `CameraJpeg` (the `Open` gap itself is not this task's; given a home at this commit); the prerequisites in `plan_wants` made independent (no statistics made again, auto white balance not held back); `adjust_state` waits on `CameraWaiting`; `camera_jpeg` added to `holds_state_for`; `Open` no longer waits for a running `CameraJpeg` of its key; read errors not retried; the hover until T447 accepted; tests added for each. Set Open |
