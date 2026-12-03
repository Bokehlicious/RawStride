# T408. `run.ps1` takes its files from a list file, so a path may hold a comma — Done

- **Why:** T407 found (2026-12-03) that `tools/raw-engine-bench/run.ps1` splits `-Files` on
  commas, so a file whose folder or name holds a comma cannot be timed through it (the test data
  has three such folders, for example `ARW lossless compressed (APS-C, M)`); T407 had to copy the
  files to another folder. The owner asked for this task (2026-12-03). ADR 0033 Y0's tool.
- **Crates:** none (a PowerShell script). **Files:** `tools/raw-engine-bench/run.ps1`,
  `tools/raw-engine-bench/README.md` ("Running it").
- **Model:** Sonnet — one layer, two files, the change and its check are given, no design choice
  left.
- **What:**
  1. `run.ps1` gets a new parameter `-ListFile <path>`: a text file with one file path per line,
     read with `Get-Content -LiteralPath $ListFile -Encoding UTF8` (with or without a BOM). Each
     line is trimmed; empty lines and lines starting with `#` are skipped; a line is never split,
     so a comma in a path is kept. Quotes on a line are kept as they are (not removed).
  2. `-Files` stays a comma-separated list, split as today, but `Mandatory` is removed from it.
     No parameter sets. Right after `$ErrorActionPreference = 'Stop'`, the script checks
     `$PSBoundParameters.ContainsKey('Files')` and `$PSBoundParameters.ContainsKey('ListFile')`:
     neither or both ends the script with `throw` and a clear text naming the two parameters (exit
     code 1). A `-ListFile` that does not exist, or that gives no file, ends it the same way.
  3. Every file from either parameter is checked with `Test-Path -LiteralPath $f -PathType Leaf`;
     the script ends with one `throw` naming each missing file. Each file is then made a full path
     with `(Resolve-Path -LiteralPath $f).ProviderPath` (the `-ListFile` itself is resolved the same
     way before it is read), so a relative path still works after the script's `Set-Location`.
  4. **All the checks of points 2–3 run before the output folder is created, before
     `Set-Location` and before `cargo build`**, so an error run creates no `raw-engine-*` folder
     and builds nothing. Everything after them (`measure`, `compare`, `-Save`) is unchanged and gets
     the full paths.
  5. The comment at the top of `run.ps1` and `README.md`'s "Running it" show both ways, and say
     that `-Files` splits on commas and `-ListFile` must be used for a path that holds one.
- **How (the check):** after `.\tools\check.ps1`:
  - write, with the Write tool (`CLAUDE.md` §3), a list file outside the repository,
    `D:\PhotoWorkflowData\analysis\t408-list.txt`, with a comment line and the line
    `D:\PhotoWorkflowData\RAW-models\Sony ILCE-1\ARW lossless compressed (APS-C, M)\_TN06645.ARW`;
    run
    `powershell -NoProfile -ExecutionPolicy Bypass -File tools\raw-engine-bench\run.ps1 -ListFile D:\PhotoWorkflowData\analysis\t408-list.txt -Reps 1`,
    and report the output folder and that its `summary.csv` has rows for `_TN06645.ARW` (the
    tool writes the file name, not the path) with `result` `ok`;
  - run it three more times and report each error text: with neither parameter; with both
    (`-Files` and `-ListFile`); and with `-Files D:\PhotoWorkflowData\analysis\t408-missing.ARW`
    (a file that does not exist). Report that these three runs created no new `raw-engine-*`
    folder under `D:\PhotoWorkflowData\analysis\`.
- **Tests to add:** none (`check.ps1` does not test the tools' scripts; the check above is the
  proof).
- **Not in this task:** any change to `raw-engine-bench`'s Rust code, to `raw-decode-bench` or to
  `Cargo.toml`; changing where the output folder goes.
- **Rules:** `docs/tasks/README.md` rules 1–13 (rules 5 and 12 do not apply); `AGENTS.md` §2 (no
  personal data) and §5. Runs only after T407 is Done (one agent at a time; T407 uses `run.ps1`).
- **Done when:** `.\tools\check.ps1` is all OK, the check under "How" is reported, and
  `git diff --stat` shows only the two files above and this task's own file (status and log).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added by the reviewer at the owner's request (T407's finding). Waits for its cold read, and for T407 to be Done |
| 2026-12-03 | Blocked | Cold read: by a fresh agent. Changed: no `Mandatory` and no parameter sets, the "exactly one" check with `$PSBoundParameters` and `throw` (a missing mandatory parameter would prompt and hang under `-File`); all checks before the output folder, `Set-Location` and the build; files resolved to full paths before `Set-Location`; `-PathType Leaf`; the list read as UTF-8, quotes kept; the check's list file written with the Write tool, a run with both parameters added, no folder left by the error runs, `summary.csv` holds the file name only (checked by the reviewer); "Done when" counts this task's own file. Waits for T407 to be Done |
| 2026-12-03 | Open | T407 Done; the cold read is done (row above) |
| 2026-12-03 | Ready for review | Added and documented UTF-8 list input and pre-build validation. `-ListFile` with `-Reps 1` wrote `D:\PhotoWorkflowData\analysis\raw-engine-20261203-063513`. Its `summary.csv` has 16 `ok` rows for `_TN06645.ARW` and two X-Trans-only rows skipped for the Bayer sensor. Neither parameter and both parameters each returned exit 1 with `Specify exactly one of -Files and -ListFile.` The missing input returned exit 1 with `Input files not found:` followed by `D:\PhotoWorkflowData\analysis\t408-missing.ARW`. The three error runs created zero output folders. `check.ps1` passed outside the sandbox with all five steps OK and process-local C locale settings. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 85ccaa32bcfce4c4c0ef3d202408b4ab4333259a`<br>`Tested state: files 84460643a782472e4d65f6f8b19a59f28a1ff983bc237cff3446a5b18a0a521c`<br>`Tested state at end:`<br>`Tested state: HEAD 85ccaa32bcfce4c4c0ef3d202408b4ab4333259a`<br>`Tested state: files 84460643a782472e4d65f6f8b19a59f28a1ff983bc237cff3446a5b18a0a521c`<br>`Tested state: unchanged during the run` |
| 2026-12-03 | Done | Reviewed: points 1–5 as written; the diff holds only `run.ps1`, `README.md` and this file. The reviewer ran the error cases again (neither parameter, both, a missing file, a missing list file): each exit 1 with its text, no new `raw-engine-*` folder; the agent's `-ListFile` run's `summary.csv` checked (16 `ok` rows for `_TN06645.ARW`, the two X-Trans steps skipped). The reviewer's `.\tools\check.ps1`: all five steps OK, no clippy warnings; same tested state as the row above (HEAD 85ccaa3, files 8446064…), unchanged during the run. Owner approved. No leftovers; no change-log line (a tool only) |
