# T447. The camera's brightness worked out from the embedded JPEG: the hover texts — Done

- **Why:** ADR 0027 W11 (§3.4, §4.10, W11-Q3, W11-Q4). T446 works the camera's brightness out
  from the embedded JPEG and gives the shell `ExposureState::camera: Option<CameraOrigin>`. The
  mark stays as it is ("+0.7 EV camera", "Camera EV: none"); the hover text names where the
  value came from, and when the JPEG gave none, says why in one sentence.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/preview_text.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, three files, the functions and every text named below, the tests
  specified, no design choice left.
- **What:**
  1. In `exposure_hover` and `camera_hover` (`preview_text.rs`), the hover text follows
     `exposure.camera` (T446's `CameraOrigin`). `camera_hover` gains a parameter
     `origin: Option<CameraOrigin>` (passed from `exposure_hover`'s `Camera(v)` arm as
     `exposure.camera`); the `CameraNone` arm stays in `exposure_hover` and reads
     `exposure.camera` there. `{value}` is formatted as today (`camera_hover`: sign and two
     decimals); `{limit}` and `{steps}` as today.
     - **The forms:** each text below exists with and without the key (`({key})` after "Camera
       brightness") and with and without `, plus {steps} EV by hand` before the first full stop,
       that is four forms. The `Camera(v)` texts (`Jpeg` and `File`) also have the four forms
       with `, limited to {limit} EV` before that, as today: eight forms each. In all: 8 for
       `Jpeg`, 8 for `File`, 4 for `None` (`CameraNone`), 2 for waiting (with and without the key).
     - `Some(CameraOrigin::Jpeg)` and base `Camera(v)`:
       "Camera brightness ({key}): {value} EV worked out from the embedded JPEG."
     - `Some(CameraOrigin::File(reason))` and base `Camera(v)`:
       "Camera brightness ({key}): {value} EV from the file's value. {reason}"
     - `Some(CameraOrigin::None(reason))` and base `CameraNone`:
       "Camera brightness ({key}): neither the embedded JPEG nor the file gives a value, so 0 EV
       is used. {reason}"
     - `{reason}` is a placeholder **inside each template** (one `format!` per form), filled with
       point 2's sentence; no text is made by joining a finished sentence to another afterwards
       (`README.md` rule 13).
     - Every other combination (`None` origin with base `Camera(v)` or `CameraNone`; `Jpeg` with
       `CameraNone`; `File` or `None` with the other base): today's texts, unchanged.
     - `CameraWaiting`: "Camera brightness ({key}): the file and its embedded JPEG are being
       read." (and without the key), replacing today's "…: the file is being read." **The test
       `the_exposure_mark_reports_when_waiting_and_dims_when_paused`** (`preview_text.rs`, about
       lines 1577–1581) asserts the old waiting text: change only that expected text to the new
       one (this task's change of the text, not a weakened test).
  2. A new function `camera_reason_text(reason: JpegUnusable) -> &'static str`, one whole sentence
     each:
     - `NoJpeg`: "The file has no embedded JPEG large enough to compare with."
     - `Unreadable`: "The embedded JPEG could not be read."
     - `NoStatistics`: "The file has no usable RAW statistics."
     - `TooDarkOrBright`: "The image is too dark or too bright to compare with its embedded JPEG."
  3. `docs/glossary.md`, the row "Camera brightness, Camera Brightness": the value is worked out
     from the embedded JPEG (the green channel's median in the RAW data and in the JPEG, ADR 0027
     W11, §4.10), for every RAW format with an embedded JPEG at least 640 px on its long side; the
     file's own value (DNG `BaselineExposure`, the Fujifilm value) only when the JPEG gives none,
     and only **that** value is applied with its sign turned (T338); the hover text names the
     source. Keep the row's other content.
- **Tests to add** (`preview_text.rs`): each origin's text with and without the key and with and
  without manual steps; the limited forms for `Jpeg` and `File` (a value of −2.51 and +3.10, as
  today's tests); each of the four reasons once after `File` and once after `None`; the waiting
  text; `None` origin keeps today's text (one case). Today's tests that assert "from the camera"
  for a `Camera(v)` base with `camera: None` stay as they are.
- **Notes:** do not write `use CameraOrigin::*`: its variant `None` would shadow `Option::None`;
  match on `CameraOrigin::None(reason)`. After T446 `camera` is `Some` for every RAW image in
  Camera mode, so today's "from the camera" texts are reached only by the `None` cases (tests).
- **Not in this task:** the mark's text; the view core (T446); the menu, keys and the Settings
  page (unchanged).
- **Rules:** `README.md`'s rules, rule 13 above all (English; whole sentences; no strings in
  drawing code).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's hand check (W11-Q6, W11-Q7), with Shift+B on:
  - switch between RAW and JPEG mode on ARW, RW2, RAF and DNG files: the middle tones should look
    alike; the hover text names the source;
  - one file for a reason where it can be found (a very dark frame; a file without a usable
    embedded JPEG, if the owner has one): the hover says why;
  - quick stepping and a jump to an image not prefetched: the first view comes at the camera's
    value, never first at 0 EV;
  - a rating or keyword written on an ARW while stepping: no write error;
  - the compare: each side its own value, the manual steps on both;
  - Camera → Auto (B) → Camera (Shift+B) on one image: back at once;
  - `latency.ps1` at fit with the camera's brightness on.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added (ADR 0027 W11, §4.10); waits for T446 |
| 2026-12-05 | Blocked | Cold read: `camera_hover` could not see the origin (parameter named); the forms counted (22); undefined combinations keep today's texts; the waiting test's expected text named as changed; the reason is a `{reason}` placeholder inside each template instead of two joined sentences (rule 13); the glossary keeps "sign turned" for the file's value only. Sonnet kept: the gaps are fixed in the text |
| 2026-12-05 | Blocked | Chain review (see T446's log): a note on `CameraOrigin::None` shadowing `Option::None` and on which texts stay reachable; the hand check gains a reason case, quick stepping and a jump, a write while stepping, the compare, and Camera → Auto → Camera |
| 2026-12-05 | Open | T446 done; set Open |
| 2026-12-05 | Ready for review | Added source, fallback and waiting hover texts, glossary wording and coverage for the text forms. All five checks OK (3518 passed, 134 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 8005e232f03e3d21aaafb2ed139d9e2ba40c291d`<br>`Tested state: files bfc8cdadb5ea7d7ab2b52924905df9137fb64d39ccc9e6d31ce8224da0d2d119`<br>`Tested state at end:`<br>`Tested state: HEAD 8005e232f03e3d21aaafb2ed139d9e2ba40c291d`<br>`Tested state: files bfc8cdadb5ea7d7ab2b52924905df9137fb64d39ccc9e6d31ce8224da0d2d119`<br>`Tested state: unchanged during the run`. Owner hand check pending. |
| 2026-12-05 | Done | Reviewed all 22 hover forms, fallback reasons, unchanged mark and legacy texts, glossary and test inventory. Reviewer's ordinary run outside the sandbox with LC_ALL, LC_CTYPE and LANG set to C: fmt, personal data, audit (four allowed warnings), tests (3518 passed, 134 ignored, 0 failed) and clippy OK; no code warnings. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 8005e232f03e3d21aaafb2ed139d9e2ba40c291d`<br>`Tested state: files bfc8cdadb5ea7d7ab2b52924905df9137fb64d39ccc9e6d31ce8224da0d2d119`<br>`Tested state: unchanged during the run`. Test inventory counts verified and changelog updated. The owner's hand check and latency measurement remain in plan row 10d. |
| 2026-12-05 | Done | **Hand check point 7 (`latency.ps1`), run by the reviewer at the owner's request:** release build at 648236c, Windows 11, 1920×1200, the 14 ARW files of `s6/a1`, at fit, Clipped highlights and Deep shadows on (the owner's settings), restart per series, RIGHT 13 ×; `pm-study/results/run-log-t447.txt` and `latency-t447.csv`. Median first change: off 21.6 ms (every step one change); on 19.9 ms; on with 300 ms between presses 24.8 ms; on in a new folder copy 21.0 ms (the OS file cache warm from the copy). With the camera's brightness on, steps 4–11 showed a second change at 337–406 ms: screens at 120 ms and 1.6 s show the brightness already right at 120 ms (never first at 0 EV, point 3 as far as measured) and the clipping marks and a red square drawn only later. The owner does not accept the delay (2026-12-05): T449. Points 1–6 not yet checked by the owner. The day's first changes (about 20 ms against about 6 ms earlier) hold with the mode off too, so they are not T447's. |
| 2026-12-05 | Done | **The owner's hand check, points 1–6:** 1 (RAW and JPEG alike, the hover names the source), 3 (stepping and a jump), 5 (the compare) and 6 (Camera → Auto → Camera) OK. 2 not checked: the owner has no file without a usable embedded JPEG. 4: a rating or label written while stepping fast through `Desktop\RAW` failed on the DNGs only ("Could not save the rating for … .dng: the file is open in another program"); the same with the camera's brightness off, so the fault is older than W11 and not T447's: the safe write's precheck counts RawStride's own read of the file as another program; nothing was written. Its home: `backlog.md`, waiting for the owner's choice. Point 7: T449. |
| 2026-12-05 | Done | **Correction to point 7's row (T449):** "with the camera's brightness off every step showed one change" did not mean the marks came with the image. Frames read by T449's agent show the clipping marks about 480–640 ms and the focus point about 300 ms after the key with the mode off; `latency.ps1` stopped after 400 ms of quiet and counted too few changed samples for the focus point. With the mode on the clipping marks come sooner (330–345 ms), inside its window, hence the second change. The owner accepted it as decided (2026-12-05, ADR 0017 U7b-Q8); T449 done without a code change. Point 7 is settled |
| 2026-12-05 | Done | **The owner's hand check finished:** point 2 counted as done without a file (the owner, 2026-12-05: "Ja, räkna den klar"); points 1, 3, 5, 6 OK, point 4 is T450, point 7 settled by T449. W11 done (`plans/` row 10d); the README's Planned item moved to "What it does" |
