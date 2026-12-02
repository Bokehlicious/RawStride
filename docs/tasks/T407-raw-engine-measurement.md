# T407. The measurement of rawler against LibRaw on the owner's files (an analysis) — Blocked: waits for its cold read

- **Why:** ADR 0033 Y0 (owner, 2026-12-01; step plan order 6b), last task of the chain
  T405 → T406 → T407: the result the owner decides on ADR 0032–0034 from. Speed, memory, the
  picture's quality and which cameras work are measured, not assumed (ADR 0033 §1, §2.1). This
  task changes no code.
- **Crates:** none changed; `tools/raw-engine-bench` (T406) and `tools/raw-decode-bench` are run.
  **Files:** `docs/analyses/2026-12-<dd>-raw-engines.md` (new; `<dd>` the day it is written) and
  this task's own file (status and log). The measurement's raw output and images stay under
  `D:\PhotoWorkflowData\analysis\`, not in the repository.
- **Also read:** ADR 0033 (whole); ADR 0006 "Decisions" §2, §4, §6 and §8 and "Amendments during
  implementation", by heading; `docs/analyses/2026-11-04-m2-libraw-decode.md` by heading (the
  LibRaw baseline); `docs/requirements-image-viewer.md`'s V1–V8 table; T405's analysis
  (`docs/analyses/2026-12-<dd>-rawler-dependencies.md`); `tools/raw-engine-bench/README.md` and
  `tools/raw-decode-bench/README.md`; `docs/analyses/TEMPLATE.md`; the test data's two manifests
  (`D:\PhotoWorkflowData\RAW-models\manifest.csv` and its `raw.pixls.us\manifest.csv`).
- **Model:** Opus — an analysis over two engines that a decision on three ADRs rests on.
- **The file's form:** the template's headings, with points 1–7 as `###` headings under "Measured /
  observed", point 8 under "Interpretation" and point 9 under "Follow-up". The title is
  `# 2026-12-<dd> – RAW engines: rawler against LibRaw`; `Module:` is "pw-libraw, rawler";
  `Question:` is "Is a Rust RAW engine (`rawler`) as fast, as small and as good as LibRaw on the
  owner's cameras, and for which uses?". `Machine and conditions` names the processor, its cores
  and threads, the RAM, the disk and the power plan (no user or machine name); `Tool outputs` names
  the output folders.
- **What:**
  1. **The files:** every file in `D:\PhotoWorkflowData\RAW-models\` (both manifests, the
     `raw.pixls.us` folder included) for the support and the comparison; for the timings, one to
     three files per camera and variant, listed. The DNG 1.7 file whose data is already
     demosaiced and the missing JPEG XL DNG are named and skipped (ADR 0033 Q-R15).
  2. **Support** (Q-R4, Q-R15): per file, each engine's result (`ok`, `refused` with its text,
     `panic`, `timeout`, or an image of the wrong size), summed per maker, model and variant into a
     draft of the support list. A file `rawler` decodes to a wrong picture is marked, not counted
     as supported.
  3. **Speed** (Q-R2, Q-R7): per camera and variant the medians of `rawler-unpack` against
     `raw-decode-bench`'s `unpack_only`, and of `rawler-full` against `libraw-full-ahd` and
     `libraw-full-ppg`, and of half-size and region where both engines have them; each with one
     thread and with all threads, and the CPU-to-wall ratio; set against ADR 0033 Q-R2's baseline
     (unpack about 0.32 s, a tile about 0.06 s) and V3 and V7.
  4. **Memory** (Q-R2): the peak working set per configuration, against the 170–280 MB of ADR 0006
     while a tile or a half-size image is processed.
  5. **The picture** (Q-R3, Q-R5, Q-R11): `compare` on one or two files per camera and variant;
     the differences, the channel mean ratios and the white balance and levels side by side, with
     X-Trans in a table of its own. `save` for 6–10 files chosen to show sharp edges, X-Trans
     colour, high-ISO noise and a phone DNG, with their output paths, for the owner's own look.
     The owner's judgement is recorded by the reviewer, not by this task.
  6. **Stop** (Q-R8): what T405 found about stopping `rawler`, and, if it can be stopped, how long
     a stop takes to take effect on the largest file; otherwise "cannot be stopped without changing
     `rawler`", against the 220–350 ms of LibRaw's stop.
  7. **Robustness seen** (Q-R14): every panic, timeout and peak above 2 GB, with the file and the
     engine. No damaged files are made for this (Q-R6 is Y2's).
  8. **Interpretation:** for each later step of ADR 0033 (Y2 the unpack for the DNG check and the
     damage detection, Y3 the development, Y5 removing LibRaw), whether the figures meet Q-R2's
     rule ("no slower and no larger", or a difference for the owner to accept, with the figures),
     each labelled **inference** or **hypothesis**; and what Y0 cannot say.
  9. **Follow-up:** the draft support list for Q-R15, and every statement of ADR 0033 §1–§5 that
     the measurement shows to be wrong or incomplete, as proposals for the reviewer.
- **How:** with `tools/raw-engine-bench/run.ps1` and `raw-decode-bench`'s `single` mode on the
  same files, as their READMEs say, each file read once before it is timed (a warm file cache, as
  `raw-decode-bench` does), nothing else heavy running. **Before the long runs start**, the agent
  tells the owner roughly how long they will take, from the time of a few files. If a tool must be
  changed to measure something, stop and report (the change is a task of its own); no tool is
  changed here.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to code, tools or `Cargo.toml`; the JPEG decoders (Y4);
  fuzzing and damaged files (Q-R14, Q-R6); ADR 0033, the plan and the support list in the
  documentation (the reviewer updates them after the owner's decision).
- **Rules:** `docs/tasks/README.md` rules 1–13 (rule 12 does not apply); `AGENTS.md` §2 (no
  personal data in the file; the test data's paths under `D:\PhotoWorkflowData\` may be written,
  a source path from a manifest's `source` column is not) and §5.
- **Done when:** the analysis file answers points 1–9, `git status --short` shows only the files
  above, and `.\tools\check.ps1`, run after the last change, is all OK.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Blocked | Added by the reviewer. Waits for T406, then its cold read |
| 2026-12-02 | Blocked | T406's cold read changed what the tool gives (owner's decisions in ADR 0033's header): `rawler`'s half size and region as step-cost rows only, the Markesteijn step's time alone, the comparison also linear, `max_gap_ms` for the stop, LibRaw's levels, crops and matrices `n/a`. Points 5–6 and the matrix comparison (Q-R11) are brought in line at T407's cold read |
| 2026-12-02 | Blocked | T406 done. Waits for its cold read. To take up there: the tool's README (`tools/raw-engine-bench/README.md`) names the columns and configurations to align points 5–6 with; T406's trial run found `rawler-full` about 7 % brighter than LibRaw in all three channels on `TN005701.ARW` after both tone curves were undone (linear mean ratio 1.071–1.072; RAF and DNG within 0.6 %), for the analysis to explain (levels, white point or exposure) |
