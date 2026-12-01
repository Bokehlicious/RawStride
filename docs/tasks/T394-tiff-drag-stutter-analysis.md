# T394. Why TIFF files stutter when dragged between 50 % and 100 % (an analysis) — Blocked: waits for the owner's observations and its cold read

- **Why:** at T329's hand check (2026-11-25) the owner saw TIFF files in a folder viewed in RAW
  mode stutter badly when dragged between 50 % and 100 %, also after the view had stood still for
  1 s, while RAW files drag smoothly then. Not known whether it was so before T329. Kept in
  `backlog.md` until the owner's backlog decision of 2026-12-01 made it a task. This task finds the
  cause; it changes no code. A fix, if one is needed, is a later task written from its result.
- **The owner's observations first** (in the current build, before the task is set to Open; the
  reviewer writes them into this list):
  1. Does it still happen?
  2. At which zoom levels (for example 51 %, 64 %, 75 %, 90 %)?
  3. The files' size (MB, pixels) and bit depth, if known; one file name from the test data.
  4. In JPEG mode too, or only in RAW mode?
  5. On the first drag after the image became current, after it has stood still for 1 s, or both?
- **What the reviewer checked (2026-12-01, a code read):**
  - `crates/pw-viewcore/src/state.rs`: the plan (about line 1780) asks, between 50 % and 100 %,
    for the pan view (`fn pan_view`, about line 1832) in the 100 % ring's place: a scaled view at
    the shown scale over `PAN_VIEW_SIZE` times the visible region. It is not asked for during a
    drag; after a drag, or once the view has stood still for `Config::pan_view_dwell` (1 s). The
    pan view has no limit on the source's size. Tests at about lines 8335 and 8377.
  - `crates/pw-viewcore/src/native.rs`: a TIFF is decoded whole once under the core's budget
    (`open_tiff`, about line 256; `NativeSession::Tiff`); `render_region` (about line 462) and
    `render_region_stoppable` (about line 519) make a region view of the decoded image.
- **Crates:** `pw-viewcore` (read only). **Files:** `docs/analyses/2026-12-<dd>-pw-viewcore-tiff-drag.md`
  (new, from `docs/analyses/TEMPLATE.md`), and this task's own file (status and log).
- **Model:** Opus — an analysis of the view core's planning and timing, not an implementation.
- **What:**
  1. Follow a drag of a TIFF between 50 % and 100 % through the code: what the plan asks for
     before, during and after the drag; what the native backend does for each request (its size in
     pixels and bytes, whether it decodes, scales or converts the profile again, whether one request
     waits for another); and how that differs from a RAW file at the same scale.
  2. Estimate the cost of each step for a TIFF the size the owner names (pixels, bytes, the number
     of passes over the image), and say which step is the likely cause of the stutter. Each
     conclusion is labelled **inference** or **hypothesis** (the template) with how it could be
     confirmed.
  3. Say whether the cause came with T329 (`git log` and `git show` of T329's commit) or was there
     before.
  4. Propose one or two fixes, each with what it would change (the files, the behaviour the user
     sees) and how a test or `latency.ps1` could show it; the owner decides.
  5. Write it all in the analysis file; no code changes, no new tests, no builds other than the
     `cargo build --workspace` a timing would need.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to `pw-viewcore` or `pw-loupe`; the 51.2 % stall with the
  clipping marks on, and fine details while stepping quickly (both in `known-limits.md`).
- **Rules:** `docs/tasks/README.md` rules 1–13; `AGENTS.md` §4 (no analysis of other programs).
- **Done when:** the analysis file answers points 1–4, and `git diff --stat` shows only the files
  above. `.\tools\check.ps1` is run once (its personal-data step reads the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added by the reviewer from the owner's backlog decision (2026-12-01: the TIFF stutter becomes a task that finds its cause). Waits for the owner's answers to the five observations above, then its cold read |
