# T383. `check.ps1` records which code the tests ran on — Done

- **Why:** the full ignored run (`.\tools\check.ps1 -Ignored`, the real files in `PW_TESTDATA`) takes
  about 30 minutes. The agent runs it, and the reviewer runs it again, because nothing in
  `test-output.txt` says which code the agent's run was made on. The log can only say "all OK", and
  a small change made after the run would go unseen. README rule 6 ("it must be newer than your last
  change") is the same idea, checked by eye. With a recorded state the reviewer can see that the
  code is the one that was tested, and run only the ignored tests that are new or changed.
- **Crates:** none. **Files:** `tools/test-state.ps1` (new), `tools/check.ps1`, `docs/TESTING.md`.
- **Model:** Sonnet — one script and a call to it, three files, and no design choice left (the hash
  layout below is exact). If `check.ps1` fails twice on the same thing, or the agent finds that the
  layout cannot be followed, the task goes to Opus (README, Model rule).
- **What:**
  1. **`tools/test-state.ps1`** prints exactly two lines to standard output and ends with `exit 0`
     on every path (use try/catch; nothing from `git`'s standard error may reach the console):
     ```
     Tested state: HEAD <full 40-character commit hash>
     Tested state: files <sha256, 64 lower-case hex characters>
     ```
     If anything below fails (`git` is not found, the folder is not a repository, `git rev-parse
     HEAD` fails because there is no commit, any `git` exit code other than 0, or an untracked file
     cannot be read), it prints the single line `Tested state: unknown` instead, and still exits 0.
     It does not call `Set-Location`: it finds the repository root as `$PSScriptRoot\..` and gives
     that folder to every `git` call (`-C <root>` or `WorkingDirectory`), so it gives the same
     result from any folder. PowerShell 5.1 only.
  2. **The `files` value** is one SHA-256 computed over this byte sequence, in this order:
     - (a) the bytes `git diff HEAD --binary -- . ':(exclude)docs' ':(exclude)*.md'` writes to
       standard output, exactly as written (this holds staged and unstaged changes of tracked files
       together, and a staged new file; staging does not change the value for a file that is already
       tracked, but `git add` of an untracked file moves it from (a) to (b) below, which changes the
       value; that is accepted);
     - (b) for each untracked file that is not ignored, in the order of
       `[string]::CompareOrdinal` on the paths: the UTF-8 bytes of
       `<path>` + LF + `<64 lower-case hex characters of the SHA-256 of the file's raw bytes>` + LF.
       The path is repository-relative with `/` separators. The file's bytes are the working-tree
       bytes with no line-ending conversion, hashed as a stream
       (`SHA256.ComputeHash(FileStream)`), never read whole into memory. A path that is not a
       regular file (a symbolic link, a directory) is skipped, not followed. A regular file that
       cannot be opened makes the whole result `Tested state: unknown`.
     - The line feed is the single byte 0x0A everywhere, never `[Environment]::NewLine`. With no
       diff and no untracked file the value is the SHA-256 of zero bytes
       (`e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`).
  3. **How `git` is run and read.** The list of untracked files is
     `git -c core.quotePath=false ls-files --others --exclude-standard -z -- . ':(exclude)docs'
     ':(exclude)*.md'`, split on NUL. Both `git` calls run through
     `System.Diagnostics.Process` (`UseShellExecute = $false`, standard output and standard error
     redirected, standard error read and thrown away) and the standard output is read as raw bytes
     from `StandardOutput.BaseStream`. Do not put `git`'s output in a PowerShell variable or a
     pipeline: that decodes and re-splits it and changes the bytes.
  4. **What the exclusions are.** `docs` (the top-level folder only) and `*.md` (a file ending in
     `.md` at any depth: `AGENTS.md`, `CHANGELOG.md`, `crates/<x>/README.md`, `.github/*.md`) are left
     out, because the agent's log row, the task file, the reviewer's inventory update and the
     changelog change after the run and must not make the state differ. The cold read searched the
     Rust sources: the only `include_str!` / `include_bytes!` are an image in `assets/`, a font, and
     `main.rs` itself; no test reads a `.md` file or anything under `docs/`, so the exclusion is
     safe. `test-output.txt`, `/target/` and `/vcpkg_installed/` are in `.gitignore`, which is why
     `check.ps1` writing its own log does not change the state.
  5. **`tools/check.ps1`** runs the script as `& powershell -NoProfile -File
     (Join-Path $PSScriptRoot 'test-state.ps1')` (a child process, so its `exit` cannot end
     `check.ps1`) and writes its lines with `Write-ReportLine`:
     - once right after the `Using VCPKG_INSTALLED_DIR` line, before the first step: a line `Mode:
       ordinary` or `Mode: ignored` (from `-Ignored`), a line `PW_TESTDATA: set` or `PW_TESTDATA: not
       set` (set means `[string]::IsNullOrWhiteSpace($env:PW_TESTDATA)` is false; the folder's path is
       never written, `AGENTS.md` §2), then `Tested state at start:` followed by the script's lines;
     - once right before `Summary:`: `Tested state at end:` followed by the script's lines, then
       one line: `Tested state: unchanged during the run` when both states are equal and neither is
       `unknown`, `Tested state: CHANGED during the run` when they differ, and `Tested state:
       unknown (not compared)` when either is `unknown`.
     Output that is not exactly the two lines of point 1 (none at all, or PowerShell's own message
     when the script is missing or blocked) counts as `Tested state: unknown`, in the report too
     (review, 2026-11-30).
     A changed or unknown state does not fail the check; the line is the signal. The comparison is
     a small function, so it can be tried on its own (see the tests).
  6. **`docs/TESTING.md`:** add a new subsection `### 5.1 What check.ps1 records` at the end of §5
     (after "Full Verification"; the existing text stays as it is), about ten lines: what the lines
     mean; that the state covers every file except the top-level `docs/` and every `*.md`; that
     `test-output.txt` is overwritten by the next run, so a run that must be trusted later has its
     `Mode`, `PW_TESTDATA` and `Tested state` lines pasted into the task's log row; and that
     `.\tools\test-state.ps1` shows the current state to compare with.
- **Tests to add:** none that `cargo` runs, because the change is two PowerShell scripts; this is
  this task's one exception to README rule 5 (the repository has no test runner for scripts and
  adding one is not this task). `docs/test-inventory.md` is not changed (rule 12: no cargo test is
  added). Run these by hand, in this order, and paste each result into the log row. Before them,
  `git status --short` shows which files the owner has changed; the `.rs` file used below must be a
  small one with no owner changes, and `cargo` is not run while it is edited.
  - `.\tools\test-state.ps1` twice in a row: identical output; `(.\tools\test-state.ps1 |
    Measure-Object -Line).Lines` is 2; `$LASTEXITCODE` is 0.
  - From another folder (`Set-Location $env:TEMP`): the same two lines.
  - Append a space to that `.rs` file, run it: `files` differs; remove exactly that space, run it:
    `files` is the first value again.
  - Create an untracked `tools/zz-state-probe.txt`, run it: `files` differs. Create an untracked
    `tools/zz-state-probe.md` too: `files` is unchanged by it. Delete both: back to the first value.
  - No git: `& powershell -NoProfile -Command "$env:PATH = ''; .\tools\test-state.ps1"` prints only
    `Tested state: unknown`, exit code 0.
  - The comparison function of point 5, in a one-off PowerShell session, with two equal states, two
    different ones, and one `unknown`: the three lines of point 5.
  - Last, run `.\tools\check.ps1` (ordinary): `test-output.txt` has `Mode: ordinary`, the
    `PW_TESTDATA` line, both `Tested state at …` blocks and `unchanged during the run`.
  - After that: `git status --short` and `git diff --stat` show only the three files above, this
    task's file (status and the one Log row) and `docs/tasks/README.md` (the reviewer's index row,
    already there); both probe files are gone; the `.rs` file is as it was.
  - The ignored run is not started for this task (30 minutes, and nothing in it changes): `-Ignored`
    only sets the `Mode` line, which the same code path shows.
- **Not in this task:**
  - The reviewer's rule (compare the log's `Tested state` lines with `.\tools\test-state.ps1`; equal
    and `Mode: ignored` and all OK means the full ignored run is not repeated, only the ignored tests
    the task adds or changes, by name; different means the changed parts are rerun, and the whole
    suite when the safe write in `pw-metadata` is touched). The reviewer writes it into
    `docs/tasks/README.md` (rule 6 and the review part) at Done; an agent never edits that file. Until
    then the new lines are information only.
  - Saving the ignored run's log in a file of its own, a hash of `target/` or of the test data, a
    changed CI workflow (the CI run on `windows-latest` runs the new `git` calls too, and the
    `unknown` path keeps it from failing), and any change to what `-Ignored` runs.
- **Rules:** README "How to work on a task" rules 1–12 apply; every file outside the list above
  stays as it is (rule 11). No new dependency. PowerShell 5.1 only (no `&&`, no `??`), with
  `$ErrorActionPreference` as `check.ps1` has it. Comments in English; no user name or path in any
  line the scripts print or the documents hold (the probe files hold no path or e-mail address,
  since `check.ps1`'s personal-data step reads untracked files).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status --short` show
  only the files named in the last test step.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-30 | Blocked: waits for the cold read | Written by the reviewer from the owner's question why the ignored tests run twice (about 30 minutes each). |
| 2026-11-30 | Open | Cold read: two blocking and several should-fix points. Fixed in the text: the TESTING.md place (new §5.1), test step 4 that broke rule 11, the exact hash layout (raw bytes, LF, hex, ordinal order, zero-byte value), raw-byte reading of `git` output in PowerShell 5.1, NUL-split file list, `unknown` handling and "not compared", the child-process call, three more tests (nested `.md`, no git, the comparison), cleanup and the Done-when diff. Search for `.md` or `docs/` read at test time: none. Model kept: Sonnet. |
| 2026-11-30 | Ready for review | Windows PowerShell 5.1 probes: repeated runs produced identical output, two lines, exit 0. The result from the temporary directory matched. One appended space in `tools/preview-bench/build.rs` changed the files hash and restoring the file restored the hash. The untracked `.txt` changed the hash, the nested `.md` left it unchanged, and deleting both restored the original hash. With Git absent: `Tested state: unknown`, exit 0. Comparison: `Tested state: unchanged during the run`, `Tested state: CHANGED during the run`, and `Tested state: unknown (not compared)`. Both probes were removed and the `.rs` file was restored byte for byte. Check output: `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD a91a6b9f0a0e235d6f02d4682d30727f20e85c4e`<br>`Tested state: files adac9d6cc0ba587f7b3cbc8a95ac37d6dfb636c8c3cae9fcb86f49866c07a859`<br>`Tested state at end:`<br>`Tested state: HEAD a91a6b9f0a0e235d6f02d4682d30727f20e85c4e`<br>`Tested state: files adac9d6cc0ba587f7b3cbc8a95ac37d6dfb636c8c3cae9fcb86f49866c07a859`<br>`Tested state: unchanged during the run`<br>All five checks returned OK. Cargo audit reported three allowed unmaintained-dependency warnings. The build reported a fallback from hard links to copies in the incremental cache. The ignored run was not started. |
| 2026-11-30 | Ready for review | Review: the hash matches an independent computation in the repository and in a scratch repository (staged, binary, non-ASCII names, nested repository, locked file, no commit, no repository, no git). One finding, a gap in point 5: with no output, or with a missing script, the comparison said `unchanged`, and the report held the script's path. Fixed by the reviewer (the owner's choice): `Get-TestedState` in `check.ps1` takes only the two expected lines, anything else is `unknown`; point 5 says so. Tried with empty, malformed, throwing and missing scripts and with no `powershell` on the path: all `unknown (not compared)`. `check.ps1` after the fix (ordinary, `PW_TESTDATA: set`): all OK, 3138 passed, 0 failed, 121 ignored, `unchanged during the run`, files `05a72637fcfd432a457884e64ae534a3871feda48fe70ae29902f09c2c6e4cdd`. For the reviewer's rule at Done: a commit of only documents changes the `HEAD` line, so the rule must say how two commits are compared; a change of only line endings in a tracked file is not seen. |
| 2026-11-30 | Done | Approved by the owner, with the rule for a changed `HEAD`. The reviewer's rule is in `docs/tasks/README.md` (rule 9 and "The ignored tests are not run twice on the same code"); the line-ending limit is in `known-limits.md` ("The tested state"). No `CHANGELOG.md` line (tools only), no hand check. |
