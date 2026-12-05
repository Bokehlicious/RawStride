# T449. The clipping marks and the focus point come late with the camera's brightness on — Open

- **Why:** T447's hand check, point 7 (`latency.ps1` at fit with the camera's brightness on,
  2026-12-05, release build at 648236c, the 14 ARW files of `s6/a1`, RIGHT 13 × 2500 ms,
  Clipped highlights and Deep shadows on, the focus point shown; the owner's results folder
  `pm-study/results/run-log-t447.txt`). With the camera's brightness off every step showed one
  change: the image and its marks reached the screen together. With it on, steps 4–11 showed two:
  the image at 8–25 ms, then a second change 337–406 ms after the key, also with 300 ms between
  the presses and in a folder copy opened for the first time. Screens taken 120 ms and 1.6 s
  after the key show what the second change is: the image's brightness is already right at
  120 ms (never first at 0 EV); the red and blue clipping marks and the red square of the
  camera's focus point (Shift+E, W9a; red is its default colour, `clipping.rs`) are missing at
  120 ms and drawn at 1.6 s. On steps 1–3 and 12–13 they came with the image, in both modes. The
  owner does not accept the delay (2026-12-05): with the camera's brightness on, the marks come
  as they do with it off.
- **Crates:** `rawstride-viewcore`, `rawstride`. **Files:** `crates/rawstride-viewcore/src/state.rs`,
  `crates/rawstride-viewcore/src/core.rs` (tests only), `crates/rawstride/src/main.rs` (the focus
  point's request and drawing, about lines 12298 and 12655), `docs/test-inventory.md`, and this
  file's status and log row.
- **Model:** Opus — the cause is not known yet, and the plan and `pick` are a state machine
  (the order of jobs on the workers); two crates.
- **What:**
  1. **Find the cause first**, and write it in a log row before changing code. The measurement is
     the fact to explain: with the mode off the marks and the square come in the same screen
     frame as the image; with it on, on steps 4–11, about 350 ms later. The cold read's reading
     of the code does not by itself explain the Off result: the clipping map and the focus map are
     asked only for the current image, after the dwell (`clipping_job`, `focus_job`; test
     `no_clipping_map_is_asked_for_a_neighbour`), and the focus point is asked for the current
     path after `INSPECTOR_READ_DELAY` (200 ms). So something makes the Off case arrive together
     (for example a held swap, kept answers, or how the shell draws a new image while its marks
     are read): find it first, then what Camera mode changes. Leads, not conclusions:
     `waiting_for_auto(key)` in Camera mode also waits for the image's `CameraJpeg` result and its
     statistics, in Off mode only for its balance; after the dwell, Camera mode plans `CameraJpeg`
     and `Statistics` for +1 and +2 (`plan_wants`), which compete with the current image's
     clipping and focus jobs for the workers; the current image's `CameraJpeg` is planned before
     its `Open` (T446's review, nit 1); sessions may be dropped (`sessions_fit`, `drop_session`).
     Say why steps 1–3 and 12–13 did not show it.
  2. **Fix it** in the files above so that with the camera's brightness on the marks and the
     square reach the screen as they do with it off (the same frame as the image, where Off has
     that today). The image's own first frame must not come later than today, and it must still
     never be shown first at another exposure than the camera's (T446).
  3. If the cause lies outside the files above, or a fix needs a choice (for example making the
     clipping or focus map or the focus point ready ahead for a neighbour, which today's tests
     and comments rule out, changing `INSPECTOR_READ_DELAY`, or showing the marks at a value that
     is not yet the camera's), **stop and ask** with the options and what each costs; do not
     choose, and do not change an existing test.
- **Tests to add:** a test that runs the sequence point 1 finds (stay on an image past the dwell
  with the jobs the plan asks for finished, then step forward one image at a time, finishing the
  jobs the plan asks for as the existing prefetch tests do), once in Off mode and once in Camera
  mode, and asserts that in Camera mode the clipping state (and the focus point, or the focus
  map if focus marking is on) is ready no later, counted in frames or finished jobs after the
  step, than in Off mode. Use the module's helpers (`state`, `past_dwell`, `show_with_statistics`,
  `lend_for_clipping`, `pick_camera_jpeg`, `CameraBackend` and the like). It must fail on today's
  code; say so in the log, with the failing assertion. Where the focus point's part is in the
  shell, test it in `main.rs`'s tests through the drawing, not by calling an inner function. A
  test that the first frame of a step in Camera mode is drawn at the camera's exposure stays green
  (T446's tests; name the one that covers it, or add it).
- **Not in this task:** the hover texts (T447); the exposure rule (T446); the slower first change
  of the same day's runs (about 20 ms against about 6 ms in earlier runs), which also holds with
  the camera's brightness off.
- **Rules:** `README.md`'s rules; `AGENTS.md` §3 (no panic paths, no clippy warnings).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's hand check, with `latency.ps1` run by the reviewer as in T447's log (release
  build, `s6/a1`, at fit, Clipped highlights and Deep shadows on, the focus point shown, RIGHT
  13 × 2500 ms and once at 300 ms), one series with the camera's brightness off and one with it
  on, the same day: with it on, every step shows one change (`changes 1`, so `settled_ms` equals
  `first_ms`), as with it off; the median of `first_ms` with it on is at most 5 ms above the
  median with it off.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added after T447's hand check, point 7 (the owner, 2026-12-05: "make a task"); waits for its cold read |
| 2026-12-05 | Open | Cold read: the first text assumed the marks are made ahead in Off mode, but the code asks for the clipping and focus maps only for the current image after the dwell and for the focus point after 200 ms, so the Off-mode control test could not pass as written; the red square is the focus point (shell, `main.rs`), not `focus_point.rs`; the task file itself was missing from the diff list. Changed: point 1 now starts from the measured Off result and asks what makes it arrive together; `main.rs` named instead of `focus_point.rs`; the test compares Camera with Off instead of asking for a ready first frame; making a map or the focus point ready ahead is a stop-and-ask choice; the task file added to the files. Model: Opus |
