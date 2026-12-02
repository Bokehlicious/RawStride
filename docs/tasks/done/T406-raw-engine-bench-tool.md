# T406. A tool that measures rawler against LibRaw — Done

- **Why:** ADR 0033 Y0 (owner, 2026-12-01; step plan order 6b), second task of the chain
  T405 → T406 → T407. T407 measures `rawler` against LibRaw on the owner's files; this task makes
  the tool it measures with. `rawler` may be added to a tool under `tools/`, not to the shipped
  crates (ADR 0033, the owner's decision of 2026-12-01), and only with the crates the owner
  approved from T405's list (`AGENTS.md` §3). What the tool measures was decided by the owner on
  2026-12-02 (ADR 0033's header, "Y0's measurement"): points 2 and 4 below.
- **Crates:** a new workspace member `tools/raw-engine-bench` (`publish = false`), using `rawler`
  and `pw-libraw`. **Files:** `Cargo.toml` (the repository root: the `members` line only),
  `Cargo.lock`, `tools/raw-engine-bench/Cargo.toml`, `tools/raw-engine-bench/src/main.rs`,
  `tools/raw-engine-bench/src/compare.rs` (the image comparison and its tests),
  `tools/raw-engine-bench/src/tiff_out.rs` (the TIFF writer of point 5 and its test),
  `tools/raw-engine-bench/README.md`, `tools/raw-engine-bench/run.ps1`, `tools/README.md` (one
  paragraph), `docs/test-inventory.md` (rule 12) and this task's own file.
- **Also read:** ADR 0033 §2–§4 and its header; T405's analysis
  (`docs/analyses/2026-12-02-rawler-dependencies.md`, "Measured / observed" point 4 and
  "Interpretation" point 6); `tools/raw-decode-bench/README.md` and its `src/main.rs` (the child
  process per configuration, the `single` mode, the peak-memory and CPU-time code for Windows; its
  argument parsing indexes `args[i]` unchecked and is not a model under `AGENTS.md` §3);
  `crates/pw-libraw/src/lib.rs`'s public API (`Session::open`, `render_full_with`, `render_half`,
  `render_region_with`, `Demosaic`, `Rgb8`, `width`, `height`, `camera_multipliers`,
  `white_balance_diagnostics`); `docs/TESTING.md` §4–§5.
- **Model:** Opus — a new dependency, two RAW engines in one program, and measurements of
  threads and memory.
- **What:**
  1. **The crate:** `tools/raw-engine-bench` with `rawler = { version = "=0.8.0",
     default-features = false }` and `pw-libraw` (by path), both in the tool's own `Cargo.toml`
     (not in the root's `[workspace.dependencies]`), `[lints] workspace = true`, and the
     workspace's package fields as `tools/raw-decode-bench/Cargo.toml` has them. **No other
     dependency:** not `png`, not a direct `rayon` (the owner approved neither as a dependency;
     `rayon` comes only through `rawler`). Added to the root `members`. `pw-libraw`'s own
     `build.rs` builds and links LibRaw; the tool needs no `build.rs`.
  2. **The configurations.** Each run is a child process of its own (the program starting
     itself, as `raw-decode-bench`'s `single`), **one child per run**, so that peak memory is that
     of one run; N runs per file and configuration (`--reps`, default 3), the median reported.
     Before a file's runs the parent reads the file once, unmeasured, to warm the file cache.
     - `rawler-unpack`: read the file into memory (`std::fs::read`), then
       `RawSource::new_from_shared_vec` and `rawler::decode` (not the memory-mapped
       `RawSource::new`: a map can end the process, T405 point 4);
     - `rawler-full`: the same, then `RawDevelop::new_with` with `RawDevelop::default()`'s steps
       **without `CropDefault`** and `develop_intermediate`, converted by the tool to 8-bit sRGB
       (the `f32` values × 255, rounded and clamped to 0–255). For X-Trans this is `rawler`'s own
       bilinear demosaic;
     - `rawler-half-step` and `rawler-region-step` (Bayer only; **the demosaic step's cost only**,
       marked so in the README and the CSV, since `RawDevelop` has neither and the colour step
       would be RawStride's own code): on the unpacked image, `Superpixel3Channel` for the half
       size, and the PPG demosaic with a `roi` of the region of `libraw-region` below for the
       region;
     - `rawler-xtrans-markesteijn-step` (X-Trans only; the demosaic step's cost only, no image):
       `XTransMarkesteijnDemosaic` on the whole unpacked image, once with `new_pass_1` and once with
       `new_pass_3` (two configurations);
     - `libraw-full-ahd` and `libraw-full-ppg` (`render_full_with`), `libraw-half`
       (`render_half`) and `libraw-region` (`render_region_with` with margin 16 and
       `Demosaic::Ppg`, as `crates/pw-viewcore/src/native.rs` uses), through `pw-libraw`'s API.
       LibRaw's unpack alone is measured by `raw-decode-bench`'s `unpack_only`, not here.

     A configuration that does not apply to the file's sensor (a Bayer-only step on X-Trans, the
     Markesteijn step on Bayer) is one row with the result `skipped`. The region is 2560 × 1440 at
     the image's centre (a 100 % view on a QHD screen, as `raw-decode-bench`'s `tiles`); an image
     smaller than that gets `refused` with the tool's own text, and no crop or index is made
     without the tool's own bounds check (`pw_libraw::Rgb8::crop` asserts; do not call it with
     unchecked values).

     **The timed spans:** `read_ms` (the read into memory; `rawler` only, LibRaw reads the file in
     `Session::open`), `unpack_ms` (`rawler::decode`; LibRaw: `Session::open`, which opens and
     unpacks), `develop_ms` (the rest: the development, the render or the step), and `wall_ms` (all
     of them). **The stop (ADR 0033 Q-R8):** for `rawler-full`, also the time from the unpack's end
     to the demosaic's end and from there to the colour step's end, where `rawler`'s public API
     lets the steps be run one after the other (for example `RawDevelop::new_with` with a growing
     list of steps, timed as differences, or the steps' own public calls); `max_gap_ms` is the
     longest of the read, the unpack and these. If the API does not allow it, the README says so
     and `max_gap_ms` is the longest of the read, the unpack and the whole development.

     Each row reports: the file, the engine, the configuration, the threads, `read_ms`,
     `unpack_ms`, `develop_ms`, `wall_ms`, `max_gap_ms` (empty where not measured), CPU time, the
     CPU-to-wall ratio, peak working set, and the result: `ok`; `refused` with the engine's (or the
     tool's) error text (`rawler::decode`'s "Caught a panic while decoding." counts as `panic`,
     with that text); `panic` (every other `rawler` call, `RawDevelop` and the demosaic steps
     included, is wrapped in `std::panic::catch_unwind` in the child, since `rawler` catches panics
     only inside `rawler::decode`); `crash` (the child ended without a result line, or with an
     exit code other than 0, for example an access violation or an aborted allocation); or
     `timeout`. **The timeout** is new code (`raw-decode-bench` has none): the parent spawns the
     child, reads its output on a thread of its own so the child never blocks on a full pipe, polls
     `try_wait`, and kills the child after the limit given on the command line (`--timeout-secs`,
     default 120).
  3. **Threads:** every configuration is run with one thread and with all threads. `rawler`: the
     child gets `RAYON_NUM_THREADS=1` for one thread and has it removed for all threads. LibRaw
     (built with OpenMP, `vcpkg.json`; the shim sets no thread count): `OMP_NUM_THREADS=1` in the
     child's environment, removed for all threads. The `threads` column is 1 or
     `std::thread::available_parallelism()`. The CPU-to-wall ratio shows a run that did not use the
     threads it was given.
  4. **The comparison** (`compare` mode, in `compare.rs`): for one file, the full images of
     `rawler-full` and of `libraw-full-ahd` and `libraw-full-ppg`. Neither engine rotates
     (`pw-libraw` sets `user_flip = 0`; `rawler` only reports the orientation), so both are
     compared in the sensor's orientation. The common area is found by trying offsets of up to ±16
     pixels each way and keeping the one with the smallest difference; the offset is reported, and
     a flag column says when the best offset is at the edge of the search (the true offset may
     then be larger). `rawler`'s crop is reported; LibRaw's black and white levels and crops are
     not offered by `pw-libraw`'s API and are written `n/a` (no change to `pw-libraw`).

     For each pair, **twice**: once on the 8-bit images as they come, and once **linear**, after
     each image's tone curve is undone (`rawler`: the inverse of the sRGB curve, 2.4 / 12.92 /
     0.0031308; LibRaw as `pw-libraw` sets it: the inverse of LibRaw's default output curve, power
     0.45 with a linear toe of slope 4.5, BT.709-like; `pwlr.cpp` sets no `gamm`). The README says
     which curve each side has, so a curve difference is told apart from colour and levels (ADR
     0033 Q-R11). Per comparison: per channel the mean and largest absolute difference, the share
     of pixels where any channel differs by more than 8 levels (linear: by more than 8/255), the
     PSNR (identical images give the cap the README states), and the ratio of the channel means (a
     colour or white balance shift). Beside them: both engines' image sizes, the white balance
     multipliers as shot (each engine's raw values and the values normalised to green = 1; `rawler`'s
     `wb_coeffs`, LibRaw's `camera_multipliers`), and `rawler`'s black and white levels. The camera
     matrices are not compared in T406: `pw-libraw` does not offer LibRaw's (T407 notes it for
     Q-R11).
  5. **The images for the owner's look** (`save` mode): writes `rawler-full` and
     `libraw-full-ahd` of one file, and the same 1024 × 1024 crop at the centre of the aligned
     common area of point 4 from both (a smaller common area gives a smaller crop), as uncompressed
     8-bit RGB TIFF written by the tool's own code (`tiff_out.rs`), into an output folder given on
     the command line, never into the repository.
  6. **Output:** one CSV row per run (the columns of point 2), the comparison as its own CSV,
     written to a folder given on the command line. `run.ps1` builds the tool the way
     `tools/raw-decode-bench/run.ps1` builds its own (`cargo build -p raw-engine-bench --profile
     profiling`, in `target`), takes the files as a `-Files` list (plus `-Reps` and
     `-TimeoutSecs`), and writes under `D:\PhotoWorkflowData\analysis\` in a folder named
     `raw-engine-<yyyyMMdd-HHmmss>`, as the `raw-decode-bench` scripts do.
  7. **README:** what each mode and configuration measures (the step-cost rows marked as such),
     the timed spans, how it is run, what it leaves out (LibRaw's unpack is in `raw-decode-bench`;
     a full Markesteijn development; the camera matrices), the two tone curves, the output's
     columns, and the `rawler` version. `tools/README.md` gets one paragraph naming the tool and
     ADR 0033 Y0.
  8. **A short trial run** on three files of `D:\PhotoWorkflowData\RAW` (the `PW_TESTDATA` set):
     `TN005701.ARW` (Sony ILCE-1, compressed), `_DSF4243.RAF` (Fujifilm X-T30, X-Trans) and
     `TN002512.DNG` (Ricoh GR III, a DNG from the camera); each configuration once (`-Reps 1`) with
     one thread and once with all threads, and `compare` on the same three; the rows (or their
     summary) go into the log row. Also run `cargo tree -e features -p pw-loupe` before adding the
     crate and after, and report any difference in the log row (T405's Interpretation point 3:
     the workspace's feature unification may give `image` the `jpeg` feature). No full
     measurement: that is T407.
- **Tests to add** (ordinary, no `PW_TESTDATA`): in `compare.rs`: two identical images give a
  difference of zero and the PSNR cap the README states; an image shifted by a known offset of a
  few pixels is found at that offset; an image whose red channel is scaled by 1.1 gives a red mean
  ratio of about 1.1 and the others about 1.0; images of different sizes are compared on their
  common area without indexing outside either; each inverse tone curve undoes its forward curve
  (sRGB and LibRaw's 0.45 / 4.5) within one level on all 256 values. In `tiff_out.rs`: a small
  image written gives the expected header, tags (width, height, 3 samples of 8 bits, no
  compression) and pixel bytes.
- **Not in this task:** any change to `pw-libraw`, `pw-viewcore` or other product code;
  `tools/raw-decode-bench` (used as it is); `THIRD-PARTY-NOTICES.txt` (it lists only `pw-loupe`'s
  packages, `tools/third-party-notices.ps1`); a full Markesteijn development with the tool's own
  colour step (T407 or Y3, ADR 0033 header); the full measurement and the analysis (T407); a JPEG
  decoder comparison (Y4).
- **Rules:** `docs/tasks/README.md` rules 1–13; `AGENTS.md` §3 (no panic paths in the tool's own
  code: `catch_unwind` around `rawler` is how a panic in it is caught, not a reason to panic
  here), §4 and §5 (build only in `target`). If `rawler` and `pw-libraw` cannot be linked into one
  program, or a crate not on the owner's list is needed, stop and report. `docs/test-inventory.md`
  gets a new row for `raw-engine-bench` (as `preview-bench` has one) and the new total; its lines
  are long, so change it by a script (`CLAUDE.md` §3–§4), not by reading it whole.
- **Done when:** `.\tools\check.ps1` is all OK, `cargo audit` included (`chrono`'s
  RUSTSEC-2026-0543 "unmaintained" warning is expected and approved; it does not fail the step),
  and `git status --short` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Blocked | Added by the reviewer. Waits for T405 and the owner's approval of its crates, then its cold read |
| 2026-12-02 | Blocked | T405 done. **The owner approved, 2026-12-02** (ADR 0033 header): `rawler` 0.8.0 with no features (`default-features = false`; `rawdb` off) and the 54 new crate versions of `docs/analyses/2026-12-02-rawler-dependencies.md`, "Follow-up", point 7, `chrono`'s audit warning included. `png` and a direct `rayon` were not on that list. Waits for its cold read |
| 2026-12-02 | Open | Cold read (a fresh agent): doable with the named files; four gaps that needed a choice and about twenty smaller ones. **The owner decided, 2026-12-02** (recorded in ADR 0033's header): `rawler`'s half size and region as the demosaic step's cost only (Bayer); X-Trans with `rawler`'s bilinear plus the Markesteijn step's time alone; the comparison also linear, after both tone curves are undone; the stop measured as the time between possible stop points. Changed: threads by `RAYON_NUM_THREADS` (no direct `rayon`, no `png`; 8-bit TIFF by the tool's own `tiff_out.rs`, a new file); the timed spans and `max_gap_ms` defined; one child per run, `--reps` default 3, warm-up read; `crash` and `skipped` results, the timeout's code named; `catch_unwind` around every `rawler` call but `decode`; region margin 16 and PPG written in; LibRaw's levels, crops and matrices `n/a` (not offered by `pw-libraw`); orientation (both unrotated), `CropDefault` dropped, offset-edge flag, white balance raw and normalised; the trial files named; `cargo tree` before and after; `rawler` pinned in the tool's `Cargo.toml`; the analysis file's name; the test-inventory row by script; the expected `chrono` warning |
| 2026-12-02 | Ready for review | Done by the task agent (Opus). **Files:** root `Cargo.toml` (`members` only), `Cargo.lock`, new `tools/raw-engine-bench/` (`Cargo.toml`: `rawler = "=0.8.0"` no features and `pw-libraw` by path, nothing else; `src/main.rs`, `src/compare.rs`, `src/tiff_out.rs`, `README.md`, `run.ps1`), `tools/README.md` (one paragraph), `docs/test-inventory.md` (new row, 12 tests; total 3296 passed, 122 ignored; run date 2026-12-02). `rawler` and `pw-libraw` link into one program. **For the owner — `Cargo.lock`:** besides the 54 approved crate versions, cargo adds **6 not on the list**, built on no Windows target (only in the lock for other platforms, `cargo tree --target all`): `addr2line` 0.27.1, `gimli` 0.34.0, `object` 0.40.0 (through `backtrace`), `iana-time-zone` 0.1.65, `iana-time-zone-haiku` 0.1.2, `android_system_properties` 0.1.6 (through `chrono`); all MIT OR Apache-2.0. And it **removes** `libloading` 0.7.4 and `winapi` 0.3.9 (+ its two `-gnu` crates): `dlib` 0.5.3 (Linux, through eframe; requires `>=0.7, <0.9`) is re-resolved to the `libloading` 0.8.9 already locked; the same with `cargo update --workspace`. Needs the owner's approval, or a separate workspace for the tool. `cargo tree -e features -p pw-loupe` before and after: **identical** (no `jpeg` on `image` for Windows). **Choices beyond the text:** the two Markesteijn rows are `rawler-xtrans-markesteijn-step-pass1`/`-pass3`; extra columns `step_only`, `run`, `stop_demosaic_ms`, `stop_colour_ms`, `out_w`, `out_h`; `summary.csv` with the medians beside `runs.csv`; the sensor read once per file by a probe child; the stop spans by a second `new_with` run up to `CropActiveArea`, after the timed spans; `compare` in a child per file and also the pair `libraw-full-ppg/libraw-full-ahd` as the demosaic reference; an output folder inside a git repository is refused; `run.ps1 -Save` writes the TIFFs; 3 extra tests in `main.rs` (CSV columns, result line, sensor/region). **Trial run** (`-Reps 1`, one and all 8 threads, `D:\PhotoWorkflowData\analysis\raw-engine-20261202-202011`): every row `ok` or `skipped` as expected. Wall ms 1/8 threads: TN005701.ARW rawler-unpack 243/94, rawler-full 4015/1167 (max gap 1716/349), libraw-full-ahd 5288/1760, libraw-full-ppg 1860/1099, libraw-half 650/474, libraw-region 386/336, half step 136/79 and region step 117/20 (step only); peak WS rawler-full 1448 MB, libraw-full 628 MB. _DSF4243.RAF rawler-unpack 909/223, rawler-full 3496/881, Markesteijn pass 1 6099/1038 and pass 3 16504/2568 ms (step only), libraw-full-ahd 14899/3148, libraw-region 3235/825. TN002512.DNG rawler-unpack 259/259 (one thread both), rawler-full 2026/767, libraw-full-ahd 2938/1173. **Compare** (offset, 8bit PSNR → linear PSNR, linear mean ratio R G B, rawler vs AHD): ARW (0, 1) 23.2 → 36.3 dB, 1.071 1.072 1.072; RAF (0, −2) 25.0 → 43.9 dB, 1.004 1.001 1.002; DNG (0, 0) 25.0 → 39.7 dB, 1.006 1.000 1.000; no offset at the edge; PPG vs AHD in LibRaw 41.8 / 53.5 / 42.5 dB (8bit). `save` wrote 4 TIFFs per file. Not measured here: full measurement (T407). `.\tools\check.ps1`: fmt OK, personal data OK, cargo audit OK (the approved `chrono` RUSTSEC-2026-0543, and the earlier zvariant, zvariant_derive, pin-project-lite warnings), cargo test --workspace OK, clippy OK with no warnings. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 535d6a0a776f93b8d77138b5f8b3cba46e9ca94b, files 778cc6eda7c3b96f56d3c8fcc16edd29cdd832b41c84abf98167cf571bf10a05, unchanged during the run |
| 2026-12-02 | Done | Reviewed by the reviewer: every point of What done as written; the trial run's CSVs checked against the log row. **The owner decided, 2026-12-02** (ADR 0033 header): the six extra crate versions in `Cargo.lock` and the dropped `libloading` 0.7.4 / `winapi` approved, no separate workspace. **Extra code review** (one fresh agent, owner's yes; > 8 files and a new dependency): no bug and no gap against the task; four nits and one doc point, accepted as they are by the reviewer (a tool, not product code): `compare` writes no row in the case `overlap` gives none after `find_offset` (cannot happen), drops the rows a compare child printed before a crash, the step rows' peak working set includes the untimed scaling, a probe crash or timeout gives `skipped` step rows (with the probe's text), and `--reps`/`--timeout-secs` are silently accepted by `save` and an unknown `--` option is taken as a file. Reviewer's own `.\tools\check.ps1`: fmt OK, personal data OK, cargo audit OK (the approved `chrono` warning), cargo test --workspace OK (3296 passed, 122 ignored, as in `docs/test-inventory.md`), clippy OK, no `^warning` beyond the LibRaw build lines. Mode: ordinary; Tested state: HEAD 535d6a0, files 778cc6ed…, unchanged during the run. No change log line (a tool). **Leftovers:** the ARW level difference of the trial run → T407's log; nothing else left |
