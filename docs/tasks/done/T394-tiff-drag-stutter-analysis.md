# T394. Why TIFF files stutter when dragged between 50 % and 100 % (an analysis) — Done

- **Why:** at T329's hand check (2026-11-25) the owner saw TIFF files in a folder viewed in RAW
  mode stutter badly when dragged between 50 % and 100 %, also after the view had stood still for
  1 s, while RAW files drag smoothly then. Not known whether it was so before T329. Kept in
  `backlog.md` until the owner's backlog decision of 2026-12-01 made it a task. This task finds the
  cause; it changes no code. A fix, if one is needed, is a later task written from its result.
- **The owner's observations first** (in the current build, before the task is set to Open; the
  reviewer writes them into this list):
  1. Does it still happen? **Yes** (owner, 2026-12-01).
  2. At which zoom levels (for example 51 %, 64 %, 75 %, 90 %)? **Mostly anywhere between 50 % and
     100 %** (owner, 2026-12-01).
  3. The files' size (MB, pixels) and bit depth, if known; one file name from the test data.
     **Every TIFF in the test data's `RAW` folder** (owner, 2026-12-01). The reviewer read them
     with ExifTool: all uncompressed, 16 bits per channel, RGB, chunky, one strip per image, no
     tiles; from 3201 × 2134 (41 MB, for example `TN002683.tif`) to 7741 × 5161 (240 MB,
     `TN007718.tif`); `TN006025.tif` is 6654 × 4436 (177 MB).
  4. In JPEG mode too, or only in RAW mode? **Not in JPEG mode; only in RAW mode** (owner,
     2026-12-01).
  5. On the first drag after the image became current, after it has stood still for 1 s, or both?
     **No difference: both** (owner, 2026-12-01).
- **What the reviewer checked (2026-12-01, a code read):**
  - `crates/pw-viewcore/src/state.rs`: the plan (`fn wanted`, line 1722; the pan view's part about
    lines 1782–1809) asks, between 50 % and 100 %,
    for the pan view (`fn pan_view`, about line 1832) in the 100 % ring's place: a scaled view at
    the shown scale over `PAN_VIEW_SIZE` times the visible region. It is not asked for during a
    drag; after a drag, or once the view has stood still for `Config::pan_view_dwell` (1 s). The
    pan view has no limit on the source's size. Tests at about lines 8335 and 8377.
  - `crates/pw-viewcore/src/native.rs`: a TIFF is decoded whole once under the core's budget
    (`open_tiff`, about line 256; `NativeSession::Tiff`); `render_region` (about line 462) and
    `render_region_stoppable` (about line 519) make a region view of the decoded image.
  - **RAW mode and JPEG mode (from the cold read):** a TIFF's key is the same in both modes.
    `is_shown_as_itself` (state.rs line 791) and `Tab::source_in` (line 1022) always give a TIFF
    `Source::Jpeg`, and `NativeBackend::open` (native.rs about line 413) opens a TIFF as a TIFF
    whatever the mode. So the TIFF's own pan view and render do not change with the mode, and the
    owner's "RAW mode only" must come from something else. Candidates to check: the neighbours
    (RAW files decoded by LibRaw in RAW mode) competing for the worker and the budget, `wanted`'s
    `other_mode` and neighbour entries, the `key.1 == Source::Raw` branches (state.rs about lines
    1229–1375 and 3725–3858), and `pw-loupe`'s own work that depends on the mode
    (`last_preview_source`, `crates/pw-loupe/src/main.rs` line 2214; the histogram request,
    `self.histograms.request`, about line 7367, and `crates/pw-loupe/src/histogram.rs`).
- **Crates:** `pw-viewcore` and `pw-loupe` (read only). **Files:** `docs/analyses/2026-12-<dd>-pw-viewcore-tiff-drag.md`
  (new, from `docs/analyses/TEMPLATE.md`), and this task's own file (status and log).
- **Model:** Opus — an analysis of the view core's planning and timing, not an implementation.
- **What:**
  1. Follow a drag of a TIFF between 50 % and 100 % through the code: what the plan asks for
     before, during and after the drag; what the native backend does for each request (its size in
     pixels and bytes, whether it decodes, scales or converts the profile again, whether one request
     waits for another); and how that differs from a RAW file at the same scale. Explain why the
     owner sees it in RAW mode only, not in JPEG mode (see "RAW mode and JPEG mode" above).
  2. Estimate the cost of each step for a TIFF the size the owner names (pixels, bytes, the number
     of passes over the image), and say which step is the likely cause of the stutter. Each
     conclusion is labelled **inference** or **hypothesis** (the template) with how it could be
     confirmed.
  3. Say whether the cause came with T329 (`git show 8ff5624`, "T329 done: the pan view also once
     the view has stood still") or was there before.
  4. Propose one or two fixes, each with what it would change (the files, the behaviour the user
     sees) and how a test or the owner's `latency.ps1` could show it (the owner's own measuring
     tool, kept with the test data in `pm-study\tools\`, not in the repository; ADR 0008 and
     `docs/requirements-image-viewer.md` §Method say what it measures); the owner decides.
  5. Write it all in the analysis file; no code changes, no new tests, no builds other than the
     `cargo build --workspace` a timing would need.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to `pw-viewcore` or `pw-loupe` (both may be read); the 51.2 % stall with the
  clipping marks on, and fine details while stepping quickly (both in `known-limits.md`).
- **Rules:** `docs/tasks/README.md` rules 1–13; `AGENTS.md` §4 (no analysis of other programs).
- **Done when:** the analysis file answers points 1–4, and `git diff --stat` shows only the files
  above. `.\tools\check.ps1` is run once (its personal-data step reads the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added by the reviewer from the owner's backlog decision (2026-12-01: the TIFF stutter becomes a task that finds its cause). Waits for the owner's answers to the five observations above, then its cold read |
| 2026-12-01 | Blocked | The owner's answers written into the list above (still happens; mostly anywhere between 50 % and 100 %; every TIFF in the test data's `RAW` folder, their sizes read by the reviewer; RAW mode only, not JPEG mode; both on the first drag and after standing still). Waits for its cold read |
| 2026-12-01 | Open | Cold read (a fresh agent): doable for `pw-viewcore`, the named symbols and lines right, but the text did not let an agent explain "RAW mode only": a TIFF is keyed `Source::Jpeg` and opened as a TIFF in both modes, so the cause lies elsewhere. Added "RAW mode and JPEG mode" with the places to read (`source_in`, `wanted`'s other-mode and neighbour entries, the `Source::Raw` branches, `pw-loupe`'s mode-dependent work) and point 1 asks for it; `pw-loupe` named read only; the plan named as `fn wanted` (line 1722); T329's commit named (`8ff5624`); `latency.ps1` does not exist, point 4 now asks what a timing would need |
| 2026-12-01 | Open | Corrected by the owner: `latency.ps1` exists, the owner's own tool kept with the test data (`pm-study\tools\`), not in the repository. Point 4 names it again, with where it is and where its method is described |
| 2026-12-02 | Ready for review | `docs/analyses/2026-12-02-pw-viewcore-tiff-drag.md` (new): a code read, nothing built or timed (no drag measuring hook; `latency.ps1` sends keys only). Findings: C1 (inference) the four small TIFFs (3201×2134, 3388×2259) never get a pan view (`pan_view`'s `useful` leaves out a whole-image region), so every drag stands still until it pauses, in both modes; C2 (hypothesis) in RAW mode the neighbours' shown views follow the centre and are re-rendered by LibRaw at every drag step, never stopped; C3 (hypothesis) a ProPhoto TIFF's open plus a second whole-file decode for its statistics hold its session for seconds, and `R` keeps a TIFF's key, so a JPEG-mode test after RAW mode starts warm. Not from T329 (older: T322, T324, T325, T142). Fixes proposed: F1 a whole-image pan view, F2 no centre-following neighbour views during a drag; owner checks listed to tell C2 from C3. `.\tools\check.ps1`: fmt OK, personal data OK, cargo audit OK, cargo test --workspace OK (3282 passed, 122 ignored), clippy OK, no clippy warning. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 256de826578d5804f0be929360c2b9635e866a13, files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855, unchanged during the run |
| 2026-12-02 | Done | Reviewed: the analysis's code claims checked (`pan_view`'s `useful`, `tiff_statistics`' second decode, the neighbours' `req` from the centre, the commits of point 3). One gap filled by the reviewer: the core budget, named in the task, is not a cause (one sentence in §1.6). Approved by the owner. Leftovers: F1 is task T403; C2, C3, the owner's checks and F2 or the statistics change are an item in `backlog.md` ("Large TIFF files that stutter …"). Documents only, no new `check.ps1` (the agent's run above was all OK) |
