# T407. The measurement of rawler against LibRaw on the owner's files (an analysis) — Done

- **Why:** ADR 0033 Y0 (owner, 2026-12-01; step plan order 6b), last task of the chain
  T405 → T406 → T407: the result the owner decides on ADR 0032–0034 from. Speed, memory, the
  picture's quality and which cameras work are measured, not assumed (ADR 0033 §1, §2.1). This
  task changes no code.
- **Crates:** none changed; `tools/raw-engine-bench` (T406) and `tools/raw-decode-bench` are run.
  **Files:** `docs/analyses/2026-12-<dd>-raw-engines.md` (new; `<dd>` the day it is written) and
  this task's own file (status and log). The measurement's raw output and images stay under
  `D:\PhotoWorkflowData\analysis\`, not in the repository.
- **Also read:** ADR 0033 (whole, its header's decisions of 2026-12-02 included); ADR 0006
  "Decisions" §2, §4, §5, §6 and §8 and "Amendments during implementation", by heading;
  `docs/analyses/2026-11-04-m2-libraw-decode.md` by heading (the LibRaw baseline);
  `docs/requirements-image-viewer.md`'s V1–V8 table; T405's analysis
  (`docs/analyses/2026-12-02-rawler-dependencies.md`, its point 4 on stopping);
  `tools/raw-engine-bench/README.md` (the configurations, columns and results named below are
  its) and `tools/raw-decode-bench/README.md` with its `src/main.rs` usage lines;
  `docs/analyses/TEMPLATE.md`; the test data's two manifests
  (`D:\PhotoWorkflowData\RAW-models\manifest.csv` and its `raw.pixls.us\manifest.csv`; the
  second has no make, model or variant columns: they come from its folder and file names).
- **Model:** Opus — an analysis over two engines that a decision on three ADRs rests on; the cold
  read found contradictions with the tools.
- **The file's form:** the template's headings, with points 1–7 as `###` headings under "Measured /
  observed", point 8 under "Interpretation" and point 9 under "Follow-up". The title is
  `# 2026-12-<dd> – RAW engines: rawler against LibRaw`; `Module:` is "pw-libraw, rawler";
  `Question:` is "Is a Rust RAW engine (`rawler`) as fast, as small and as good as LibRaw on the
  owner's cameras, and for which uses?". `Build:` names the commit and the profile (`profiling`)
  of both tools. `Machine and conditions` names the processor, its cores and threads, the RAM, the
  disk and the power plan (no user or machine name: the template's example machine name is not
  copied). `Tool outputs` names the output folders, without the template's "REA evidence IDs".
- **What:**
  1. **The files:** every file in `D:\PhotoWorkflowData\RAW-models\` (both manifests, the
     `raw.pixls.us` folder included) and every RAW and DNG file (`.ARW`, `.RAF`, `.RW2`, `.DNG`,
     `.dng`) directly in `D:\PhotoWorkflowData\RAW\` (the owner's files in `PW_TESTDATA`, ADR 0033
     Q-R15), for the support (point 2) and the comparison (point 5). For the timings, one file per
     camera and variant, three for the owner's own current cameras, listed; among them always
     `RAW\TN100423.ARW` (A7R IVA) and `RAW\TN005956.ARW` (A1), the files of Q-R2's baseline, and
     `RAW\TN005701.ARW` (point 5's brightness question). Skipped and named: the DNG 1.7 file whose
     data is already demosaiced
     (`RAW-models\Sony ILCE-7RM4A\DNG converted (JPEG XL)\TN008613-Enhanced-NR.dng`); named as
     gaps with no file: the JPEG XL raw DNG (Q-R15) and Olympus/OM (Q-R4: no file in either
     folder). Linear DNGs (sensor `other`, for example the Topaz DNGs and a phone's ProRAW) are
     measured and their `skipped` step rows noted as such.
  2. **Support** (Q-R4, Q-R15): per file, each engine's result as the tool gives it (`ok`,
     `refused` with its text, `panic`, `crash`, `timeout`, `skipped`, `mixed`), and an image of the
     wrong size or a wrong picture by the rule below, summed per maker, model and variant into a
     draft of the support list. **Wrong size:** `rawler-full`'s and LibRaw's sizes differ by more
     than 32 pixels in either direction, or `compare` gives `offset_at_edge` = `yes`. **Wrong
     picture:** in `compare`'s `linear` mode against `libraw-full-ahd`, any `mean_ratio_*` outside
     0.85–1.15, or `psnr_db` more than 10 dB below the same file's `libraw-full-ppg/libraw-full-ahd`
     row; such a file is looked at (its `save` images) and the finding labelled **inference**. A
     file `rawler` decodes to a wrong size or picture is marked, not counted as supported.
  3. **Speed** (Q-R2, Q-R7): per camera and variant the median of the files' medians (say so), each
     with one thread and with all threads and the CPU-to-wall ratio (`cpu_wall_ratio`; for
     `raw-decode-bench`, `cpu_ms / total_ms`):
     - unpack: `rawler-unpack`'s `wall_ms` against `raw-decode-bench`'s `unpack_only` `total_ms`
       (the baseline); `raw-engine-bench`'s LibRaw `unpack_ms` (`Session::open`) is given beside
       it as the product's own figure;
     - full image: `rawler-full` against `libraw-full-ahd` and `libraw-full-ppg`. X-Trans in rows
       of its own: `rawler-full` is `rawler`'s bilinear demosaic there; the
       `rawler-xtrans-markesteijn-step-pass1` and `-pass3` rows give the Markesteijn step's time
       alone; whether LibRaw runs AHD, PPG or its X-Trans demosaic on a RAF is checked in LibRaw's
       documentation and said;
     - half size and region: `develop_ms` of `rawler-half-step` and `rawler-region-step` against
       `develop_ms` of `libraw-half` and `libraw-region`, labelled "demosaic only, no colour step"
       (ADR 0033 header, the owner's decision (1));
     - set against Q-R2's baseline (unpack about 0.32 s; a tile about 0.06 s, which is a 1024 × 1024
       AHD tile after one unpack, ADR 0006 §4, while the tool's region is 2560 × 1440 with PPG:
       the difference of size and demosaic is stated, not hidden) and V3 and V7.
  4. **Memory** (Q-R2): `peak_ws_mb` (MiB, the whole child process: the unpacked data, the working
     memory and the image) per configuration and thread count. ADR 0006's 170–280 MB is LibRaw's
     working memory on top of a kept session while a tile or a half-size image is processed, not
     a whole process: the two are set side by side for `libraw-half`, `libraw-region` and the two
     `rawler` step rows, with that difference stated.
  5. **The picture** (Q-R3, Q-R5, Q-R11): `compare` on one or two files per camera and variant
     (the files of point 1's timings), both modes (`8bit` and `linear`, the owner's decision (3)),
     the three pairs; per file `mean_abs_*`, `share_over_8`, `psnr_db` and `mean_ratio_*`, and
     beside them `rawler_wb` / `libraw_wb` (normalised) and `rawler`'s black and white levels,
     crop and active area (LibRaw's levels and crop are `n/a` in the tool), with X-Trans in a
     table of its own. **The camera matrices** (Q-R11): `n/a` in Y0, neither tool gives them;
     named as a gap for Y3. **The brightness on `TN005701.ARW`** (T406 found `rawler-full` about
     7 % brighter in all three channels, linear): explained as far as the columns allow (levels,
     white point, exposure), labelled **hypothesis**, since LibRaw's levels are not available.
     `save` (`raw-engine-bench.exe save <file> --out D:\PhotoWorkflowData\analysis\<run>\images`,
     called directly, not `run.ps1 -Save`) for 6–10 files chosen to show sharp edges, X-Trans
     colour, high-ISO noise and a phone DNG, with their output paths, for the owner's own look. The
     owner's judgement is recorded by the reviewer, not by this task.
  6. **Stop** (Q-R8; ADR 0033 header, the owner's decision (4)): `rawler` 0.8.0 has no stop (T405
     point 4); a stop is possible only between its calls. Given: `max_gap_ms`, `stop_demosaic_ms`
     and `stop_colour_ms` of `rawler-full`, and `max_gap_ms` of `rawler-unpack`, with one thread and
     all threads, on the largest supported Bayer file and the largest X-Trans file by pixel count,
     against the 220–350 ms of LibRaw's stop.
  7. **Robustness seen** (Q-R14): every `panic`, `crash`, `timeout` and `peak_ws_mb` above 2048 MiB,
     with the file, the engine and the configuration. No damaged files are made for this (Q-R6 is
     Y2's).
  8. **Interpretation:** for each later step of ADR 0033 (Y2 the unpack for the DNG check and the
     damage detection, Y3 the development, Y5 removing LibRaw), whether the figures meet Q-R2's
     rule ("no slower and no larger", or a difference for the owner to accept, with the figures),
     each labelled **inference** or **hypothesis**; and what Y0 cannot say (at least: the
     matrices, LibRaw's levels and crop, a full Markesteijn development, a colour step after the
     half size and region).
  9. **Follow-up:** the draft support list for Q-R15, and every statement of ADR 0033 §1–§5 that
     the measurement shows to be wrong or incomplete, as proposals for the reviewer.
- **How:**
  - **Builds:** the two tools' profiling builds are allowed:
    `cargo build -p raw-engine-bench --profile profiling` (as `run.ps1` does) and
    `cargo build -p raw-decode-bench --profile profiling`, into the project's own `target`
    (`AGENTS.md` §5's ban on single-crate runs is for `cargo test` and `cargo clippy`).
  - **Support:** `target\profiling\raw-engine-bench.exe measure <files> --out <folder> --reps 1`
    and `compare <files> --out <folder>` on every file of point 1, called directly, output under
    `D:\PhotoWorkflowData\analysis\`. `--timeout-secs 300` for files over 150 MB (the Topaz
    DNGs), so a slow file is not counted as a `timeout`; a timeout at 300 s is a finding.
  - **Timings:** `tools\raw-engine-bench\run.ps1 -Reps 3` on point 1's timing files.
  - **LibRaw's unpack baseline:** `target\profiling\raw-decode-bench.exe single <file> --reps 3
    --out D:\PhotoWorkflowData\analysis\<run>\decode-<name>-<threads>.csv` (never the default
    `--out`, which writes into the repository root), **one file per call** (a file LibRaw refuses
    ends the whole call, and the tool has no timeout), only on files `raw-engine-bench`'s LibRaw
    rows show as `ok`; once with `$env:OMP_NUM_THREADS = "1"` set in the shell and once with it
    removed (the tool has no thread switch; its child inherits the variable). It always runs its
    five configurations; only `unpack_only` is used.
  - Each file is read once before it is timed (a warm file cache; both tools do it), nothing else
    heavy running. **Before the long runs start**, the agent times a few files and tells the owner
    roughly how long the runs will take (the cold read's guess: 3–8 hours for the timings, more
    for the support run). If a tool must be changed to measure something, stop and report (the
    change is a task of its own); no tool is changed here.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to code, tools or `Cargo.toml`; the camera matrices and a full
  Markesteijn development (Y3); the JPEG decoders (Y4); fuzzing and damaged files (Q-R14, Q-R6);
  ADR 0033, the plan and the support list in the documentation (the reviewer updates them after
  the owner's decision).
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
| 2026-12-02 | Blocked | Cold read: by a fresh agent. Changed: point 1 adds `D:\PhotoWorkflowData\RAW\` (Q-R2's baseline files and `TN005701.ARW` are only there; Q-R15), names the DNG 1.7 file, Olympus/OM and JPEG XL as gaps; point 2 the tool's results (`crash`, `skipped`, `mixed`) and a rule for a wrong size or picture; points 3–7 use the tool's configurations and columns (step rows "demosaic only", Q-R2's tile is 1024² AHD, `peak_ws_mb` is the whole process, both compare modes, `save` called directly, the stop as `max_gap_ms`); "How" gives the builds, the support run with `--reps 1`, the timeout for large DNGs and how `raw-decode-bench single` is run (one file per call, `--out` on D:, `OMP_NUM_THREADS`); the template's machine name and REA line are not copied; the matrices and a full Markesteijn development go to Y3. Waits for the owner: the matrices `n/a` in Y0 (a gap for Y3) or a tool task first |
| 2026-12-02 | Open | The owner decided the matrices are `n/a` in Y0, a gap for Y3 (ADR 0033 header). The cold read's other changes, the rules for a wrong size and a wrong picture included, stand as written |
| 2026-12-03 | Ready for review | Done by the task agent: `docs/analyses/2026-12-03-raw-engines.md` (new) answers points 1–9; no code, tool or `Cargo.toml` changed. Runs 2026-12-02 21:06 – 2026-12-03 03:05 (estimate told to the owner beforehand: 10–11 h; took about 6 h), outputs under `D:\PhotoWorkflowData\analysis\t407-20261202\` and `raw-engine-20261202-235412` … `raw-engine-20261203-025502`. 361 files measured, 122 timed. Found: no panic or crash; 202 files within the rule, 132 wrong picture (105 by the PSNR rule alone), 21 wrong size, 4 refused by `rawler`; 32 of 119 variants supported; the linear brightness difference matches LibRaw's full-scale white level against `rawler`'s camera white level (hypothesis); LibRaw runs Markesteijn on X-Trans (1 pass under PPG, 3 under AHD; from LibRaw 0.22.3's source, its documentation is silent). For the reviewer: `run.ps1` splits `-Files` on commas, so three timing files were copied to a folder without a comma and timed from there; the wrong-picture rule's PSNR part marks files that look right (analysis, Interpretation 5 and Follow-up 3); the "current cameras" (A7R IVA, A1, Xiaomi 17 Ultra) are the agent's reading. `.\tools\check.ps1` all OK (fmt, personal data, cargo audit, tests, clippy; no clippy warnings). `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 414ea298559833c471f6bf2dc09d83730d4454ba`, `files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, `unchanged during the run` |
| 2026-12-03 | Open | Sent back by the reviewer (owner, 2026-12-03). Checked and right: the task file's diff, no personal data, points 1–9 answered, the X-Trans Markesteijn choice (LibRaw 0.22.3 `dcraw_process.cpp`) and `adjust_maximum_thr = 0` (`pwlr.cpp`). Left, no new runs needed: (1) the support groups split one variant by how the make and variant are written (`SONY`/`Sony`, `ARW: ARW compressed`/`ARW compressed`): ILCE-1 ARW compressed is in three rows (14/19, 1/1, 0/1; one variant, 15/21), ILCE-1 lossless (L) and uncompressed 14-bit in two each; normalise make, model and variant (the manifest's `<format>: ` prefix removed), regroup, and recount every figure built on the groups (119 variants, 32 / 25 / 62, Interpretation 3's "32 of 119" and "14 of 19", the speed and memory tables' duplicate ILCE-1 rows); (2) Xiaomi 17 Ultra "DNG from the phone (wide)" (`RAW\`) and "rear wide" (`RAW-models`): check whether they are the same camera (ExifTool) and merge them if so; (3) one spelling per maker in the support list (FUJIFILM/Fujifilm, NIKON CORPORATION/Nikon, the three RICOH names); (4) the refusal texts in the support list in full, not cut ("…compressio", "…HighEfficen"). Then `.\tools\check.ps1` again and Ready for review |
| 2026-12-03 | Open | The owner decided the current cameras (ADR 0033 header, 2026-12-03): Sony A1, Xiaomi 17 Ultra and Panasonic DMC-GM1, not the A7R IVA. Also left: (5) time two more GM1 files from `RAW\` (three in all; `P1240233.RW2`, the file with red at 1.24, not among them unless no other is left) as point 1 and "How" say (`run.ps1 -Reps 3`, `raw-decode-bench single` with and without `OMP_NUM_THREADS=1`, `compare`), and put them in the tables; (6) the analysis names the owner's current cameras as decided, not as the agent's reading; the A7R IVA's three timed files stay, `TN100423.ARW` as Q-R2's baseline, the other two named as extra; Interpretation 3 and every other statement about "the owner's own cameras" covers A1, Xiaomi and GM1 |
| 2026-12-03 | Ready for review | Points (1)–(6) done by the task agent in `docs/analyses/2026-12-03-raw-engines.md`, regenerated from the run folder's scripts (first checked to give the committed version byte for byte). (1)+(3) `normalise_groups.py` (new, in `D:\PhotoWorkflowData\analysis\t407-20261202\`) writes `files-groups.csv`: one spelling per maker (Sony, Fujifilm, Nikon, Ricoh), the maker not repeated in the model (`Canon EOS 30D` → `EOS 30D`, `NIKON D700` → `D700`), the `<format>: ` prefix removed and the technical descriptions written as short names; `aggregate.py` and `compare_table.py` read it. Recounted: 114 variants (was 119): 30 supported / 25 partly / 59 not supported (was 32 / 25 / 62); A1 ARW compressed one row, 15 / 21, PSNR only 6; ILCE-1 lossless (L) 0 / 2, uncompressed 14-bit 8 / 10; the speed tables 102 Bayer/linear variants with both figures (was 104): faster on 52, within ±15 % on 26, slower on 24, "78 of 102" in Interpretation 2; every range stated in the text checked again with `check_claims.py` (`claims-v1.txt` / `claims-v2.txt`), the A1 medians moved by 1–2 ms / 1 MiB. (2) ExifTool: same camera (model `2512BPNDAG`, 8.7 mm / 23 mm equivalent, 4096 × 3072, same CFA, DNG 1.4.0.0), merged into "rear wide" (20 / 20, supported); the 8192 × 6144 mode stays its own variant. (4) The refusal texts are in full (`fill_doc.py`'s 80-character cut and `aggregate.py`'s 400 removed). (5) `P1240240.RW2` (ISO 800) and `P1240260.RW2` (ISO 1600) timed 2026-12-03 06:19–06:21 with `add_gm1.py`: `run.ps1 -Reps 3 -TimeoutSecs 300` (`raw-engine-20261203-061859`, build a no-op, every row `ok`) and `raw-decode-bench single --reps 3` per file with and without `OMP_NUM_THREADS=1`; in every table (GM1 now 3 files; `libraw-region` range 122–149 / 68–90 ms, 124 timing files, 119 compared and decoded). (6) Point 1 names the owner's current cameras as decided (ADR 0033 header); the A7R IVA's `TN100423.ARW` as Q-R2's baseline and its other two files as extra; the memory paragraph, the stop table (Xiaomi and GM1 rows added) and its text, Interpretation 1–3 and Follow-up Q-R8 cover A1, Xiaomi and GM1. The first version's tables and scripts are kept as `report-v1\` and `*-v1.py`. Not touched: `docs/adr/0033-replacing-libraw.md` (the reviewer's uncommitted change). `.\tools\check.ps1` all OK (fmt, personal data, cargo audit, tests, clippy; no clippy warnings). `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 414ea298559833c471f6bf2dc09d83730d4454ba`, `files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, `unchanged during the run` |
| 2026-12-03 | Done | Reviewed again by the reviewer, approved by the owner. Checked and right: points 1–6 (`files-groups.csv`: 114 variants, no group left that differs only in spelling or a `<format>: ` prefix; the support list's 114 rows, 30 / 25 / 59; Xiaomi rear wide 20 / 20; the refusal texts in full; GM1's three files in every table, `OMP_NUM_THREADS` runs in `add_gm1.py`; the current cameras as the owner decided). `check.ps1` ran on `414ea29`; `e937692` changed documents only, so the code is the same and it was not run again. The reviewer updated ADR 0033 Q-R8's Y0 finding with the GM1 and Xiaomi gaps. Leftovers: the rule for a wrong picture (Follow-up 3) → ADR 0033 Q-R3, open for Y3's acceptance; `run.ps1`'s comma split → T408 (set Open); LibRaw's black and white levels and crop in the tool (Follow-up 4) → `backlog.md`, "Technical work"; the support list itself → Q-R15 (draft in the analysis, Follow-up 1) |
