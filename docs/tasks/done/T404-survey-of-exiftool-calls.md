# T404. A survey of every ExifTool call (an analysis) — Done

- **Why:** ADR 0032 H0 (owner, 2026-12-01; step plan order 6b). The owner decides on H1–H9 from
  it, and H1's `MetadataBackend` trait is made from its list. This task changes no code.
- **Crates:** every workspace member and the scripts under `tools/` (read only), mostly
  `pw-metadata`, `pw-loupe` (`main.rs` included) and `pw-imagecheck`. **Files:** `docs/analyses/2026-12-<dd>-exiftool-calls.md` (new;
  `<dd>` the day it is written) and this task's own file (status and log).
- **Also read:** ADR 0032 (whole); ADR 0007 §9 with §9.6 and §9.7, ADR 0004 "Decision" points 2–3 and
  "Verification (2026-11-03)", ADR 0002 §2.5 and ADR 0023, each by heading or search, not whole;
  `docs/analyses/TEMPLATE.md`; `docs/TESTING.md` §4–§5 and §11; `.github/workflows/`; `tools/*.ps1`
  by search for "exiftool"; `tools/package-msi.ps1`, `tools/msi/RawStride.wxs`,
  `tools/release-build.ps1` and `.github/workflows/release.yml`, which package ExifTool, some
  without naming it; `third_party/README.md`.
- **Model:** Opus — an analysis over more than one crate.
- **The file's form:** the template's headings, with points 1–5 as `###` headings under "Measured /
  observed", point 6 under "Interpretation" and points 7–8 under "Follow-up". The title is
  `# 2026-12-<dd> – workspace: ExifTool calls`; `Module:` is "every workspace member"; `Question:`
  is "Which calls does RawStride make to ExifTool, who reads each answer, and what must a
  replacement behind one interface offer?". The `Build` line gives only the commit; the `Machine
  and conditions` and `Tool outputs` lines are left out; tables may have other columns than the
  template's. Each call has a short id (`C1`, `C2`, …) that the later points use.
- **What:**
  1. **How the process is run:** every place in product code that starts ExifTool or a pool of it
     (one-shot runs by tests, tools, CI and packaging go under point 5), with the program
     chosen, the start arguments (`-config` included), the version check and the lowest version,
     the thread that owns the process, and what happens on a start error, a broken process, a
     restart and at exit. `exiftool.rs`, `write_pool.rs`, `worker.rs`, `pw-loupe`'s
     `import_worker.rs`, `template_io.rs` and `main.rs` (the number of write processes, the template
     thread's config folder, the first version check) are known users; the list is made by search,
     not taken from this sentence.
  2. **Every command sent in product code** (`ExifTool::execute` and anything that reaches it: the
     `impl ExifTool` methods in the other `pw-metadata` modules, `version()` and `WritePool` jobs;
     what `execute` itself adds before and after the arguments included): one row or block each, with
     - the file and function;
     - its arguments, with the fixed ones written out and the variable ones named (what decides
       them, which formats, sidecar or embedded);
     - what it reads or writes on disk;
     - the answer's form (JSON, text, nothing) and the parts of it that are used, and how an error
       or a warning is recognised;
     - who reads the result: the public function, then the worker request or other caller, then the
       feature the user sees;
     - the ADR 0032 step (H2–H8) that would replace it, or "none" (point 7).
  3. **The way in from the application:** every request of `pw_metadata::worker` and of the import
     and template threads that ends in a command of point 2, with its answer event. Requests of the
     same worker that use no ExifTool are listed by name only.
  4. **ExifTool's own forms outside the calls:** product code that depends on ExifTool's tag or group
     names, value formats, warning texts or config syntax without sending a command (parsers of its
     answers, `template_file.rs`'s `EXIFTOOL_CONFIG`, the places that show a value's text or
     ExifTool's name, version or error text to the user, texts written as literals in `main.rs`
     included; the `--- stderr ---` part of `execute`'s answer; ADR 0032 §6).
  5. **Tests, examples and tools that need ExifTool:** per file under `crates/*/tests/`, per test
     module in `src/` and per file under `crates/*/examples/` and `tools/`: whether it needs a real
     ExifTool, a fake process (name which fake; the fake's own `#[ignore]`d entry is not counted as
     a test), a program missing on purpose, or neither (a file that only names ExifTool as the
     source of a value is "neither"), how it finds the program, whether it is `#[ignore]`d,
     whether it needs `PW_TESTDATA`, and the number of tests that need a real ExifTool. Also what
     the CI and release workflows and the packaging scripts do with ExifTool, and the tools that
     only parse its output (`tools/preview-bench`). Counted from the code;
     no test is run for this.
  6. **For the seam** (proposals, not decisions): the operations a trait at the metadata worker's
     request level would have (ADR 0032 Q-E2), each with the calls of point 2 behind it; every call
     that such a trait would not cover; the seams `pw-loupe` already has (for example in `ratings.rs`,
     `orientations.rs` and `metadata.rs`'s tests); and a split of H1 into tasks by file. Each conclusion is
     labelled **inference** or **hypothesis** (the template).
  7. **What ADR 0032 leaves open:** where the template files (`template_file.rs`, `template_io.rs`)
     belong among H1–H9 or as a step of their own (a proposal, with the reason); and every other
     call that fits no step.
  8. **Corrections:** statements of ADR 0032 §1–§5 that the survey shows to be wrong or
     incomplete, those about which crates call ExifTool included (§1 and Q-E2 name `pw-ingest`: check
     it against its `Cargo.toml`; Q-E8 refers to an "ADR 0004 §3" that has no such number).
- **How:** small search scripts are fine, written outside the repository and not delivered. No
  program is installed and ExifTool is not run on any file for this. `prototypes/` is left out.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to code, tests, tools or `Cargo.toml`; the trait itself, golden
  files or a Rust reader or writer (H1 and later); timing (ADR 0032 §2.2 has it); the ADR and the
  plan (the reviewer updates them).
- **Rules:** `docs/tasks/README.md` rules 1–13 (rule 12 does not apply: no tests are added);
  `AGENTS.md` §2 (no personal data in the file: a user folder found in the code is written
  `C:\Users\…` or `%USERPROFILE%`, never with a name after `Users\`, and no e-mail address is
  copied from a test value, or `check.ps1` refuses it) and §4.
- **Done when:** the analysis file answers points 1–8, `git status --short` shows only the files
  above, and `.\tools\check.ps1`, run after the last change, is all OK (its personal-data step reads
  the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-02 | Blocked | Added by the reviewer. Waits for its cold read |
| 2026-12-02 | Open | Cold read: doable as written, the named code and sections exist except "ADR 0004 §3" (now "Decision" 2–3 and "Verification"); added: ADR 0002 §2.5, the packaging files that do not name ExifTool, `main.rs` as a user and its literal texts, what reaches `execute`, one-shot runs and `tools/preview-bench` under point 5, the two fakes and programs missing on purpose, the existing seams in `pw-loupe`, the `pw-ingest` statements for point 8; the Crates line matches the workspace |
| 2026-12-02 | Ready for review | `docs/analyses/2026-12-02-exiftool-calls.md` written (points 1–8; calls C0–C15; 203 tests need a real ExifTool, 27 of them ignored; 13 corrections to ADR 0032 §1–§5; other findings: the import's single ExifTool process is never replaced when broken, the template thread checks no version, a stale `-overwrite_original` comment in `main.rs`). No code changed. `.\tools\check.ps1`: fmt, personal data, cargo audit, tests, clippy all OK. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD f4bce8f9c0051370c26890d9b0c47f8bf682da3b`, `files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, unchanged during the run |
| 2026-12-02 | Done | Reviewed: the calls, their arguments, the process owners, the test counts' sums and the corrections to ADR 0032 checked against the code (the split of each test module into real, fake and missing was not recounted test by test). One figure corrected by the reviewer: the pw-metadata tests' own `execute` calls are 41, not 80. `.\tools\check.ps1` all OK. Leftovers: `known-limits.md` (Metadata and the safe write); the proposals and ADR corrections wait for the owner (`plans/adr-0018-0025-steps.md`, H0's row). No CHANGELOG line (a document) |
