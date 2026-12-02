# T406. A tool that measures rawler against LibRaw — Blocked: waits for its cold read

- **Why:** ADR 0033 Y0 (owner, 2026-12-01; step plan order 6b), second task of the chain
  T405 → T406 → T407. T407 measures `rawler` against LibRaw on the owner's files; this task makes
  the tool it measures with. `rawler` may be added to a tool under `tools/`, not to the shipped
  crates (ADR 0033, the owner's decision of 2026-12-01), and only with the crates the owner
  approved from T405's list (`AGENTS.md` §3).
- **Crates:** a new workspace member `tools/raw-engine-bench` (`publish = false`), using `rawler`
  and `pw-libraw`. **Files:** `Cargo.toml` (the repository root: the `members` line only),
  `Cargo.lock`, `tools/raw-engine-bench/Cargo.toml`, `tools/raw-engine-bench/src/main.rs`,
  `tools/raw-engine-bench/src/compare.rs` (the image comparison and its tests),
  `tools/raw-engine-bench/README.md`, `tools/raw-engine-bench/run.ps1`, `tools/README.md` (one
  paragraph), `docs/test-inventory.md` (rule 12) and this task's own file.
- **Also read:** ADR 0033 §2–§4; T405's analysis (`docs/analyses/2026-12-<dd>-rawler-dependencies.md`,
  points 4 and 6) and the reviewer's note in this log of which crates and features the owner
  approved; `tools/raw-decode-bench/README.md` and its `src/main.rs` (the child process per
  configuration, the `single` mode, the peak-memory and CPU-time code for Windows);
  `crates/pw-libraw/src/lib.rs`'s public API (`Session::open`, `render_full_with`, `render_half`,
  `render_region_with`, `Demosaic`, `Rgb8`, `camera_multipliers`); `crates/pw-viewcore/src/native.rs`
  around `render_region_with` (the margin and the demosaic the viewer uses for a region);
  `docs/TESTING.md` §4–§5.
- **Model:** Opus — a new dependency, two RAW engines in one program, and measurements of
  threads and memory.
- **What:**
  1. **The crate:** `tools/raw-engine-bench` with `rawler` (the version and features the owner
     approved), `pw-libraw` (by path) and `png` (already in `Cargo.lock`; only if the owner approved
     it with T405's list, otherwise the images of point 5 are written as uncompressed 16-bit TIFF
     by the tool's own code), `[lints] workspace = true`, the workspace's licence fields as
     `tools/raw-decode-bench/Cargo.toml` has them. No other dependency. Added to the root
     `members`.
  2. **The configurations**, each run in a child process of its own per file, so that peak memory
     is per configuration (as `raw-decode-bench`'s `single`), N times with the median reported:
     - `rawler-unpack`: open the file and decode the RAW data only;
     - `rawler-full`: a full development to an 8-bit sRGB image, with the settings T405 point 6
       proposed to make it comparable to LibRaw's;
     - `rawler-half` and `rawler-region` only if T405 found that `rawler` offers them; otherwise
       they are not made and the README says so;
     - `libraw-full-ahd` and `libraw-full-ppg` (`render_full_with`), `libraw-half`
       (`render_half`) and `libraw-region` (`render_region_with` with the margin and demosaic
       `pw-viewcore`'s `native.rs` uses), through `pw-libraw`'s API. LibRaw's unpack alone is
       measured by `raw-decode-bench`'s `unpack_only`, not here.

     The region is 2560 × 1440 at the image's centre (a 100 % view on a QHD screen, as
     `raw-decode-bench`'s `tiles`). Each row reports the file, the engine, the configuration,
     the threads, wall time, CPU time, peak working set and the result: `ok`, `refused` with the
     engine's error text, `panic` (the `rawler` call is wrapped in `std::panic::catch_unwind`, so a
     panic in `rawler` ends that row, not the run) or `timeout` (a child that has not ended after a
     limit given on the command line, default 120 s, is stopped).
  3. **Threads:** every configuration is run with one thread and with all threads. For `rawler`
     in the way T405 point 6 found; for LibRaw (built with OpenMP, `vcpkg.json`) by
     `OMP_NUM_THREADS=1` in the child's environment. The CPU-to-wall ratio is reported, so a run
     that did not use the threads it was given shows.
  4. **The comparison** (`compare` mode, in `compare.rs`): for one file, the full images of
     `rawler-full` and of `libraw-full-ahd` and `libraw-full-ppg` are brought to the same area:
     the same orientation, and the common area found from both engines' reported sizes and crops,
     or, where they do not say, by trying offsets of up to ±16 pixels each way and keeping the one
     with the smallest difference (the offset is reported). For each pair: per channel the mean
     and largest absolute difference, the share of pixels where any channel differs by more than
     8 levels, the PSNR, and the ratio of the channel means (a colour or white balance shift).
     Beside them: both engines' image sizes, white balance multipliers as shot, and black and
     white levels, where each engine reports them (ADR 0033 Q-R11).
  5. **The images for the owner's look** (`save` mode): writes `rawler-full` and
     `libraw-full-ahd` of one file, and the same 1024 × 1024 crop at the centre of both, into an
     output folder given on the command line, never into the repository.
  6. **Output:** one CSV row per run (the columns of point 2), the comparison as its own CSV,
     written to a folder given on the command line. `run.ps1` builds the tool the way
     `tools/raw-decode-bench/run.ps1` builds its own (`--profile profiling`, in `target`) and runs
     it on a list of files, writing under `D:\PhotoWorkflowData\analysis\` in a folder named with
     the date and time, as the `raw-decode-bench` scripts do.
  7. **README:** what each mode measures, how it is run, what it leaves out (LibRaw's unpack is
     in `raw-decode-bench`), the output's columns, and the `rawler` version. `tools/README.md` gets
     one paragraph naming the tool and ADR 0033 Y0.
  8. **A short trial run** on three files of the test data, one Sony ARW, one Fujifilm X-Trans RAF
     and one DNG, each configuration once with one thread and once with all threads, and `compare`
     on the same three; the rows (or their summary) go into the log row. No full measurement: that
     is T407.
- **Tests to add** (in `compare.rs`, ordinary, no `PW_TESTDATA`): two identical images give a
  difference of zero and an infinite or capped PSNR as the README states; an image shifted by a
  known offset of a few pixels is found at that offset; an image whose red channel is scaled by
  1.1 gives a red mean ratio of about 1.1 and the others about 1.0; images of different sizes
  are compared on their common area without indexing outside either.
- **Not in this task:** any change to `pw-libraw`, `pw-viewcore` or other product code;
  `tools/raw-decode-bench` (used as it is); `THIRD-PARTY-NOTICES.txt` (it lists only `pw-loupe`'s
  packages, `tools/third-party-notices.ps1`); the full measurement and the analysis (T407); a JPEG
  decoder comparison (Y4).
- **Rules:** `docs/tasks/README.md` rules 1–13; `AGENTS.md` §3 (no panic paths in the tool's own
  code: `catch_unwind` around `rawler` is how a panic in it is caught, not a reason to panic
  here), §4 and §5 (build only in `target`). If `rawler` and `pw-libraw` cannot be linked into one
  program, or a crate not on the owner's list is needed, stop and report.
- **Done when:** `.\tools\check.ps1` is all OK, `cargo audit` included, and `git status --short`
  shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Blocked | Added by the reviewer. Waits for T405 and the owner's approval of its crates, then its cold read |
| 2026-12-02 | Blocked | T405 done. **The owner approved, 2026-12-02** (ADR 0033 header): `rawler` 0.8.0 with no features (`default-features = false`; `rawdb` off) and the 54 new crate versions of `docs/analyses/2026-12-02-rawler-dependencies.md`, "Follow-up", point 7, `chrono`'s audit warning included. `png` and a direct `rayon` were not on that list. Waits for its cold read |
