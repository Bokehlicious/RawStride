# T580. ADR 0028 L3: the Map view measured over a full catalog tab — Open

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
