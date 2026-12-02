# T405. rawler: its licence, its dependencies and what it offers (an analysis) — Done

- **Why:** ADR 0033 Y0 (owner, 2026-12-01; step plan order 6b), first task of the chain
  T405 → T406 → T407. The owner allowed `rawler` in a tool under `tools/` only **if** its licence
  and those of every crate it brings are checked and compatible (ADR 0033 Q-R10), and every new
  dependency needs the owner's approval (`AGENTS.md` §3). This task gives the owner that list to
  approve, and tells T406 what `rawler` offers to measure. It changes no code.
- **Crates:** none in the repository (`rawler`'s sources are read outside it). **Files:**
  `docs/analyses/2026-12-<dd>-rawler-dependencies.md` (new; `<dd>` the day it is written) and this
  task's own file (status and log).
- **Also read:** ADR 0033 (whole); ADR 0002 §2 by heading (the licences of the native and Rust
  dependencies); `AGENTS.md` §3 and §8; `about.toml` (the licences accepted for the shipped
  crates); `Cargo.lock` by search (which crates are already in it, at which version);
  `docs/analyses/TEMPLATE.md`; `docs/libraw-build.md` by heading (LibRaw's settings);
  `crates/pw-libraw/src/lib.rs`'s public API by search (`Session`, `Demosaic`, `Rgb8`, the
  `render_*` functions, `camera_multipliers`, `white_balance_presets`, and the two stoppable
  variants `render_half_stoppable` and `render_region_stoppable`; there is no full one), as the
  list of what Y0 compares; the test data's two manifests:
  - `D:\PhotoWorkflowData\RAW-models\manifest.csv` has `make`, `model`, `type` and `variant`
    columns. Its rows with `?` as maker are third-party DNGs, one row "Unknown make (third-party
    DNG)" (the folder's name) in the table of point 4; DNGs converted from another format (variant "converted; …")
    are one row per original camera, marked "converted DNG". Some fields are quoted and contain
    commas: read it as CSV, not by splitting on commas;
  - `D:\PhotoWorkflowData\RAW-models\raw.pixls.us\manifest.csv` has only `file,source,licence,bytes`:
    the maker and model come from the folder name (`<Maker> - <Model>`; the folder "Adobe DNG
    Converter - Canon EOS 5D Mark III" is a converted DNG), the variant from the file name.

  The `source` column of both is not copied into the analysis (it holds the owner's own paths).
- **Model:** Opus — a licence judgement and an analysis that a new dependency is decided from.
- **The file's form:** the template's headings, with points 1–5 as `###` headings under "Measured /
  observed", point 6 under "Interpretation" and point 7 under "Follow-up". The title is
  `# 2026-12-<dd> – rawler: licence, dependencies and what it offers`; `Module:` is "rawler (not in
  the workspace)"; `Question:` is "May `rawler` be added to a tool under `tools/`, which crates
  would come with it, and what can Y0 measure with it?". The `Build` line gives only the commit and
  the `rawler` version (no profile or binary hash: nothing is built); `Machine and conditions` and
  `Tool outputs` are left out; the `###` sections may use tables with their own columns instead of
  the template's `Metric | Value | Method`.
- **What:**
  1. **The version:** the newest `rawler` release on crates.io and its date, its `rust-version`
     against the workspace's (`Cargo.toml`, 1.99), its features (default and optional) and the
     features a measurement needs (the fewest that give unpacking and a full development).
  2. **The licence:** `rawler`'s declared licence (the SPDX expression in its `Cargo.toml` and the
     licence file in the package; "only" or "or later"), and whether it is compatible with
     `GPL-3.0-or-later` (a) in a tool that is not shipped and (b) in a shipped crate later (Y1
     onward). The reasoning is labelled **inference**; the owner decides.
  3. **Every crate it brings** with the features of point 1 (normal and build dependencies, not
     dev dependencies): name, version, licence, whether it is already in `Cargo.lock` (same
     version, another version, or new), whether it has a build script or native code (C, assembly,
     a `-sys` crate), and what `cargo audit` reports for it. A licence not in `about.toml`'s
     `accepted` list is marked; that list is only a marker (it holds the licences of today's
     shipped crates and has no LGPL or MPL), not the compatibility test, which is ADR 0002 §2 and
     point 2's reasoning. The number of new crates is given.
  4. **What `rawler` offers for Y0** (from its sources and documentation, at the version of
     point 1; each statement with the file and function in `rawler`):
     - the formats and decoders per maker, and a table of every maker and model of the two
       manifests against `rawler`'s camera list (listed, not listed, or partly: for example a
       variant such as Sony's lossless compressed ARW, Panasonic RW2 version 5, Pentax PEF,
       Canon CR3, compressed RAF), and what it does with a camera it does not know;
     - its development steps: the demosaic methods for Bayer and for X-Trans, the white balance
       from the file, the camera matrices, the black and white levels, the crop, and the output
       (size, bit depth, colour space, gamma, orientation);
     - whether it offers a half-size result or the development of a region only;
     - its threads (which crate, how the number of threads is set) and whether a decode or a
       development can be stopped before it ends (ADR 0033 Q-R7, Q-R8);
     - its handling of a bad file: whether its decoders return errors or can panic
       (`unwrap`/`expect`/indexing on the file's values; a rough count per decoder, with examples),
       and any limit on image size or buffer size it checks before allocating (Q-R14).
  5. **How active the project is** (ADR 0033 §5): the releases of the last two years, the dates of
     the last release and the last commit, the number of people who committed in the last year,
     the open issues about crashes or wrong pictures (a count and a few examples), and how a new
     camera is added.
  6. **Proposals for T406** (not decisions): the `rawler` calls a measurement tool would make for
     (a) unpacking only, (b) a full development comparable to `pw-libraw`'s `render_full_with`
     (AHD and PPG): which settings make the two outputs comparable (the white balance as shot,
     sRGB, 8 bits, the same crop and orientation) and what cannot be made the same, and (c) a
     half-size or region result if offered; the features to enable; how to run with one thread and
     with all threads.
  7. **The owner's list:** each new crate of point 3 as one line the owner can approve (name,
     version, licence), first `rawler` itself; and every crate whose licence, native code or audit
     finding is a problem, with what would avoid it (a feature turned off, another version).
- **How:** a scratch Cargo project **outside the repository** (for example in `%TEMP%`), with
  `rawler` as its only dependency and `rust-version = "1.99"` in its `Cargo.toml`, is resolved with
  the repository's toolchain (`cargo +1.99.1`, already installed) as
  `cargo +1.99.1 tree --target x86_64-pc-windows-msvc -e normal,build` and `cargo +1.99.1 metadata`,
  which fetch the crates' sources into cargo's registry over the network. Nothing is built there:
  no `cargo build`, `check`, `test` or `run` (`AGENTS.md` §5), so no build script runs.
  `cargo audit --file <its Cargo.lock>` (cargo-audit is installed; it fetches its advisory
  database) reads its lock file; if it cannot run, say so in point 3 and do not install anything.
  `rawler`'s sources are read in the registry. Public project pages (crates.io, the project's
  repository and issue list) may be read. Nothing is installed, and nothing from the scratch
  project is delivered.
- **Tests to add:** none (an analysis).
- **Not in this task:** adding `rawler` (or anything) to a `Cargo.toml` or `Cargo.lock` of the
  repository; building or running `rawler`; any measurement (T406, T407); ADR 0033 and the plan
  (the reviewer updates them).
- **Rules:** `docs/tasks/README.md` rules 1–13 (rule 12 does not apply: no tests are added);
  `AGENTS.md` §2 (no personal data in the file: cargo's registry is written
  `%USERPROFILE%\.cargo\registry\…`, the scratch project's path is not written, and no e-mail
  address is copied from a crate's authors), §3, §4 and §8.
- **Done when:** the analysis file answers points 1–7, `git status --short` shows only the files
  above, and `.\tools\check.ps1`, run after the last change, is all OK (its personal-data step reads
  the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Blocked | Added by the reviewer. Waits for its cold read |
| 2026-12-02 | Open | Cold read: doable as written, the named files, sections and API names exist. Added: how the two manifests' columns differ (the raw.pixls.us one has no maker or model columns; unknown makers and converted DNGs; quoted fields; the `source` column not copied), the Build line and the tables' form, `about.toml`'s list as a marker only, the scratch resolution's target and toolchain (`+1.99.1`, `--target x86_64-pc-windows-msvc`), network and cargo-audit stated, the two stoppable variants named. Noted for the reviewer, not the task: ADR 0033 Q-R10 says "before Y1" while the owner's decision needs the check before Y0's tool; ADR 0033 cites "ADR 0002 §2.4" for LibRaw, which is point 2 of ADR 0002 §2 |
| 2026-12-02 | Ready for review | `docs/analyses/2026-12-02-rawler-dependencies.md` written (points 1–7). `rawler` 0.8.0 (2026-08-30), no features needed; LGPL-2.1-only, compatible by LGPL-2.1 §3/§6 (inference, the owner decides); 105 crate versions, 49 new + 5 second versions, no native code; `cargo audit`: no vulnerability, `chrono` unmaintained (RUSTSEC-2026-0543). Findings for ADR 0033: no stop (Q-R8), the size check commented out and a memory-mapped file (Q-R14), X-Trans bilinear in the ready-made development (Q-R5), Nikon HE/HE★ and the G9's 1:1 file refused. No tests added (an analysis). `.\tools\check.ps1`: fmt, personal data, cargo audit, tests, clippy all OK; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 5d6359cd3544ea074dc5d145587d85b073f9951c`, `files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, unchanged during the run |
| 2026-12-02 | Done | Reviewed: the task file's diff holds only the status and the log row; the analysis has the template's headings and answers points 1–7; spot checks against `rawler-0.8.0`'s sources (licence, `rust-version`, features, `RawDevelop::default`'s steps and demosaics, the commented-out size check in `pixarray.rs`, `catch_unwind` only in `RawLoader::decode`, `RawDecodeParams`, the NEF High Efficiency refusal, `panasonic/g9.toml`'s one mode), against `Cargo.lock` (39/12/5/49 add up to 105), `pwlr.cpp` (`use_camera_wb`, `user_flip`, no `gamm`), ADR 0002 §2 point 2 and the manifests (233 + 66 rows) all agree; no personal data; `test-output.txt` newer than the last change, all OK, no `^warning`. No `check.ps1` again: documents only. **The owner approved the list (Q-R10), 2026-12-02**, written into ADR 0033's header. Leftovers: the findings on Q-R5, Q-R7, Q-R8 and Q-R14 are in ADR 0033's §4 rows; point 6's proposals are read by T406 (its "Also read") and its cold read; point 4's expected refusals and unsure variants are confirmed by T407, which reads the analysis; the approval is noted in T406's log as that task asks |
