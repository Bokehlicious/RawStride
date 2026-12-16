# T580. ADR 0028 L3: the Map view measured over a full catalog tab — Done

- **Why:** ADR 0028 L-Q22 and L3-Q15 (owner, 2026-12-14). A catalog tab with its full 10,000 hits opens
  on the map in at most 1 s. The 500,000 positions of All Photos are measured in ADR 0030 K9, when
  the cap is gone. After this task the owner hand-checks L3 against §4.6. Chain: T575 → T576 →
  T577 → T578 → T579 → T580 (this task).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (one ignored test),
  `tools/check.ps1` (the skipped list), `docs/test-inventory.md`.
- **Model:** Opus — a measurement in the shell's test fixture, whose limit the owner decided.
- **What:** (find functions by name; line numbers move)
  1. An `#[ignore]` test `timing_of_the_map_view_with_10000_hits` in `main.rs`, in `mod search` (where
     `SearchWindow` is). 10,000 made-up images in 100 folders on a made-up volume key that is not
     connected (so no file is needed), 9,000 with a position: 50 places spread over latitude 35–70
     and longitude −10–30, each image within 0.02 degrees of one, from a small generator with a fixed
     seed written in the test; 1,000 without. They are written with `SearchWindow::write_changes`,
     in batches of 1,000. The tab is opened with `open_kind` and a `CatalogKind::Folder` of the made-up
     volume with the folder `""`, so the fixture's own three images are not in it. It asserts 10,000
     files, 9,000 pins and 1,000 without. When the fixture gives no window (the temporary drive has
     no volume key) the test fails, so it is never taken as measured.
  2. A **drawn frame** is `draw_frame` and `ctx.tessellate` of its shapes, with the context's
     `pixels_per_point`; the GPU's time is not in it, and the log says so. It measures, with all five
     values and the slowest printed:
     - **opening the map,** in five fresh windows: from `Command::ToggleMap` until a frame has drawn
       clusters whose count texts inside the map's rectangle sum to 9,000, the background build
       included (frames are run one after the other without sleeping). **Limit: 1 s.** Each window
       reads the map data anew;
     - **a click** on the largest cluster with the frame after it, once in each of these windows, before
       anything else is done there (several clicks in one window would be double clicks);
     - in the last window, five frames where nothing changed; and five frames of a pan with the left
       button, each with a move of 50 points, at the fitted zoom and at zoom 10 (`tab.map.view` set to
       the first place); only the frames with a move are timed.
  3. The times are printed, not asserted. `tools/check.ps1` gets the name in `$skippedIgnoredTests`.
  4. Run it by hand with
     `cargo test --workspace --release -- --ignored --nocapture timing_of_the_map_view`, its output
     sent to a file outside the repository (a release test program of the window may print nothing in
     a terminal), and put the printed lines, the CPU, the memory, Windows' version, the profile and
     the made-up images' numbers in the log row (`docs/TESTING.md` §4.6). A drawn frame above 16 ms
     or the opening above 1 s is reported, not corrected in this task: the owner chooses how to go on
     (L-Q22).
- **Not in this task:** any change to the program. `latency.ps1` in a folder tab with the map open in
  another tab is run by the reviewer with the owner before the hand check (L-Q22).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement is in the log, and `git diff --stat`
  shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0028 L3, L3-Q15); waits for T579 |
| 2026-12-14 | Blocked | Cold read: the tab opened on the made-up volume alone, so the fixture's images are not counted; one click per window; what a drawn frame covers; the output sent to a file; how the images are written and the counts read |
| 2026-12-16 | Open | T579 done |
| 2026-12-16 | Ready for review | `timing_of_the_map_view_with_10000_hits` added in `mod search`, named in `$skippedIgnoredTests`; `docs/test-inventory.md` row and totals updated. **Measured** with `cargo test --workspace --release -- --ignored --nocapture timing_of_the_map_view`, output sent to a file outside the repository; one run of the test, release profile; Intel Core i7-9700K (8 cores / 8 threads, 3.6 GHz), 32 GB RAM, Windows 11 Home 10.0.26300, rustc 1.99.1. Made-up images: 10,000 records on volume `t580-made-up-volume` (not connected), 100 folders of 100, 9,000 within 0.02° of 50 places (lat 35–70, lon −10–30, xorshift64 with a fixed seed, 180 per place), 1,000 without; tab `CatalogKind::Folder` with folder `""`; the fixture's window is 1000×700 points, `pixels_per_point` 1. A drawn frame is `draw_frame` and `ctx.tessellate` of its shapes; **the GPU's time is not in it.** The opening is wall clock from `Command::ToggleMap` to the end of the frame whose count texts sum to 9,000 (frames one after the other without sleeping, the background cluster build included). The click is the press frame, the release frame and the frame after; the hover move before it is not timed. Printed lines: `Opening the map until 9,000 in clusters, 5 fresh windows: 33.1 ms, 32.6 ms, 33.0 ms, 32.6 ms, 33.0 ms; slowest 33.1 ms (frames: [2, 2, 2, 2, 2])` · `Click on the largest cluster: press, release and the frame after, 5 windows: 46.7 ms, 47.6 ms, 44.9 ms, 44.9 ms, 45.7 ms; slowest 47.6 ms (largest cluster in the last window: 3780)` · `Click, the press frame: 10.9 ms, 10.7 ms, 10.5 ms, 10.1 ms, 10.6 ms; slowest 10.9 ms` · `Click, the release frame: 22.4 ms, 22.4 ms, 21.4 ms, 21.5 ms, 21.6 ms; slowest 22.4 ms` · `Click, the frame after: 13.5 ms, 14.5 ms, 13.1 ms, 13.3 ms, 13.6 ms; slowest 14.5 ms` · `Frame with nothing changed: 13.9 ms, 12.7 ms, 12.9 ms, 13.7 ms, 13.5 ms; slowest 13.9 ms` · `Pan frame of 50 points at the fitted zoom: 13.2 ms, 13.6 ms, 13.9 ms, 13.5 ms, 13.6 ms; slowest 13.9 ms` · `Pan frame of 50 points at zoom 10: 11.4 ms, 9.7 ms, 10.5 ms, 9.9 ms, 10.0 ms; slowest 11.4 ms`. Three earlier runs while writing the test gave the same picture (release frame 20.0–23.7 ms). **Reported for L-Q22:** the opening is within 1 s; **the release frame of a click on the 3,780-image cluster is above 16 ms (21–22 ms)**; all other drawn frames are below 16 ms. Not corrected here. `.\tools\check.ps1`: all OK (fmt, personal data, commit message hooks, cargo audit, cargo test, clippy with no warnings, cargo doc); 4541 passed, 0 failed, 145 ignored. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD b5c9394f28bd6b1ea6fff8eb2cc518c80c9af909`, `Tested state: files e40cb6de71c5b15b032b9006b35136bbf0b875a04c8bb158083cae77b74877c7`, `Tested state: unchanged during the run`. No ignored run: the new test is a time measurement that `-Ignored` skips |
| 2026-12-16 | Done | Review: the test does every point of What (10,000 made-up records written in batches of 1,000 on a volume that is not connected, the tab opened as `CatalogKind::Folder` with folder `""`, 10,000 files, 9,000 pins and 1,000 without asserted, no window means a failure; a drawn frame is `draw_frame` and the timed tessellation; opening in five fresh windows until the count texts inside the map sum to 9,000; one click per window; idle frames and two pans in the last window, only the moves timed), and only the named files changed. The measurement was not run again: it prints, asserts nothing, and the log holds the run. The reviewer's `.\tools\check.ps1`: all OK, 4541 passed, 0 failed, 145 ignored, no clippy warnings; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD b5c9394`, files `e40cb6de…`, unchanged during the run. **Left:** the release frame of 21–22 ms on a 3,780-image cluster is in `known-limits.md` "The Map view", for the owner's choice (L-Q22) at L3's hand check; `latency.ps1` in a folder tab with the Map view open is run by the reviewer with the owner before that check (the plan's L3 row says so). No `CHANGELOG.md` line (a test only) |
| 2026-12-16 | Hand-checked | L3's hand check by the owner against ADR 0028 §4.6: 17 points (the switch and T; all places at first; clusters, pins and the status line, reading positions; zoom, pan, + − and Show All; both themes; the filmstrip; a click, Ctrl+click and the empty map; double clicks; ratings, arrows and the strip's menu; a click in the strip, its colour and the map following; Enter and Escape; a filter on three stars; "Show only images without a position" and Ctrl+A; back in the contact sheet and after a restart; a position changed in the metadata window; no position at all; a catalog search, an offline disk, an edit and its export as one pin), all passed. A click on a large cluster in All Photos did not feel slow to the owner. **`latency.ps1` (L-Q22),** release build at HEAD b170777, RIGHT 13 times in a folder tab's preview, region 384,240,1152,720, inspector closed: with an All Photos tab of 10,000 hits open in the Map view, first change median 5.2 ms (4.3–9.4); with that tab closed, 5.0 ms (4.1–15.3); a second change about 0.5 s later in 9 of 13 steps in both series, so from the folder's images, not the map: **unchanged, the limit is met.** Raised by the owner outside the check: the filmstrip has no scroll bar in the Map view, nor quite in the preview (see the backlog sort after L3) |
