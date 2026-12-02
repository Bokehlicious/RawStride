# T402. A map of the Windows-specific code (an analysis) — Done

- **Why:** the second half of ADR 0034 Z1 (owner, 2026-12-01; step plan order 6b). A Linux build
  (ADR 0034 Z3) needs a list of what is tied to Windows; the survey of 2026-11-17 in `backlog.md`
  is older than much of the code. This task changes no code.
- **Crates:** every workspace member (read only): `crates/*`, and the tools `tools/rea-probe`,
  `tools/preview-bench` and `tools/raw-decode-bench` (the workspace `Cargo.toml`'s `members`),
  the tools in a section of their own. **Files:** `docs/analyses/2026-12-<dd>-windows-code-map.md`
  (new; `<dd>` the day it is written) and this task's own file (status and log).
- **Also read:** ADR 0034 §2 and §4, `docs/analyses/TEMPLATE.md`, the workspace `Cargo.toml`,
  `rust-toolchain.toml`, `.cargo/config.toml`, the root `vcpkg.json`, `.github/workflows/`,
  `tools/*.ps1` as far as the survey names them; by search for "Windows", not whole:
  `docs/distribution.md`, `docs/TESTING.md`, `docs/building.md` and `README.md`; by search, not
  whole: `docs/tasks/backlog.md`'s "Linux and macOS ports" (search for the heading) and the moves'
  limits on case-sensitive file systems, which are in `docs/tasks/known-limits-accepted.md` (search
  for "Linux"), not in `known-limits.md` as the backlog item says.
- **Model:** Opus — an analysis over every crate.
- **The file's form:** the template's headings, with points 1–2 as `###` headings under "Measured /
  observed", point 3 under "Interpretation" and point 4 under "Follow-up". The title is
  `# 2026-12-<dd> – workspace: Windows-specific code`; `Module:` is "every workspace member";
  `Question:` is "What in the code, build and tools is tied to Windows, and what would a Linux
  build need?". The `Build` line gives only the commit; the `Machine and conditions` and
  `Tool outputs` lines are left out; tables may have other columns than the template's.
- **What:**
  1. **Every place in the crates** (Rust code, `Cargo.toml`, build scripts, the C++ shim): `windows-sys`,
     `cfg(windows)`, `cfg(not(windows))`, `cfg!(windows)`, `target_os`, `windows_subsystem`,
     `std::os::windows`, a Windows path, drive letter or program name, `LOCALAPPDATA`, assumptions
     about path separators and letter case, shortcut modifiers, and tests that run only on Windows.
     For each: the file and function, what it does, and what happens off Windows today (does not
     compile, returns an error, does nothing, or works). The table has a column `Source` that says
     `read from the code` (nothing is built or run off Windows); a guess goes under
     "Interpretation" with its label instead.
  2. **The survey of 2026-11-17:** for each of its points, also those outside `crates/`, whether it still
     holds, has changed or is done; and what has come since. For the survey's `.cmd` scripts, only
     say where they are (`git ls-files '*.cmd'`); their content is not read.
  3. **Proposals, not decisions:** the parts grouped by what a Linux build needs (to compile, to save
     safely, to be usable, to be packaged), each with its size, its risk and whether ADR 0032 or
     ADR 0033 would remove it. Each conclusion is labelled **inference** or **hypothesis** (the
     template). macOS only where it differs at no extra work.
  4. **Corrections:** statements of ADR 0034 §2, of the backlog item and of `README.md`'s
     "runs only on Windows" paragraph that the map shows to be wrong.
- **How:** small search scripts are fine, written outside the repository and not delivered. No
  off-Windows build is tried; no toolchain or target is installed (`AGENTS.md` §3). `prototypes/` is
  left out.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to code, tests or `Cargo.toml`; the map of `pw-loupe` (T401); the
  ADRs and the backlog (the reviewer updates them).
- **Rules:** `docs/tasks/README.md` rules 1–13 (rule 12 does not apply: no tests are added);
  `AGENTS.md` §2 (no personal data in the file: a user folder found in the code is written
  `C:\Users\…` or `%USERPROFILE%`, never with a name after `Users\`, or `check.ps1` refuses it)
  and §4.
- **Done when:** the analysis file answers points 1–4, `git status --short` shows only the files
  above, and `.\tools\check.ps1`, run after the last change, is all OK (its personal-data step reads
  the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added by the reviewer: split off from T401 at its cold read. Waits for T401 to be Done, and for its own cold read |
| 2026-12-02 | Open | T401 Done (a315183). Cold read: all named files exist and the template fits; fixed: the case-sensitive limits are in `known-limits-accepted.md`, not `known-limits.md` (the backlog item is wrong there: a point-4 correction); the `tools/*` workspace members named; `.cmd` scripts (all under `prototypes/`) only located; root `vcpkg.json`, `docs/building.md` and `README.md` added by search; title, `Module:` and `Question:` lines given; a `Source` column for "read from the code"; personal-data note; rule 12 does not apply |
| 2026-12-02 | Ready for review | `docs/analyses/2026-12-02-windows-code-map.md` written (commit `912860b`): 49 rows in the crates, 8 for the tools, 234 Windows-only tests of 3,406; the survey's 22 points (1 wrong when written: the shortcuts already read `ctrl \|\| command`); I-1 to I-6 (four parts stop a Linux build: the toolchain target, `eframe`/`rfd` features, the two vcpkg build scripts, `pwlr.cpp`'s `wchar_t` path; about 3–4 weeks in all, a hypothesis); corrections to ADR 0034 §2 (Open in another program, `FlushFileBuffers`, `LOCALAPPDATA`, missing parts, libjpeg-turbo, egui features) and to the backlog item (shortcuts, `known-limits-accepted.md`, eight test files, `keys.txt` and templates, `.cmd` under `prototypes/`, size); README not wrong. `winit` 0.30.13, `rfd` 0.17.2 and LibRaw's headers read from the local cargo registry and vcpkg install; nothing built off Windows. `.\tools\check.ps1`: `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 912860bc0d5405be4f29acf4c2400182fbea3921`, `files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, `unchanged during the run`; Summary: fmt OK, personal data OK, audit OK (the 3 known unmaintained warnings), test OK, clippy OK (no warnings) |
| 2026-12-02 | Done | Reviewed: points 1–4 answered; spot checks against the code hold (no `modifiers.ctrl` alone, the five `LOCALAPPDATA` reads, `flush` = `sync_all`, eight gated test files, `rfd`'s `xdg-portal = ["pollster"]`); no `^warning` in `test-output.txt`. Documents only, no new `check.ps1` (the agent's run on `912860b` was all OK, nothing but the analysis changed). Leftovers: the corrections in ADR 0034 §2 and the backlog item "Linux and macOS ports"; the open points (a Linux CI job; `is_locked`, the trash and the card on Linux) as ADR 0034 Q-Z12–Q-Z13; Z1's row in `plans/adr-0018-0025-steps.md` |
