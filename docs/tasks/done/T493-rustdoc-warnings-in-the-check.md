# T493. `check.ps1` fails on rustdoc warnings — Done

- **Why:** `tools/check.ps1` does not build the documentation, so a new rustdoc warning (a broken
  link in a doc comment, a public doc linking to a private item) is not caught. Issue #6 removed the
  existing 25 warnings (pull request #7, 2026-12-05); a step in the check keeps the count at zero
  (owner, 2026-12-04, at T428's review; `backlog.md` until this task).
- **Crates:** none. **Files:** `tools/check.ps1`, `docs/TESTING.md`, `docs/building.md`,
  `CONTRIBUTING.md`, `README.md`, `AGENTS.md`.
- **Model:** Sonnet — one script step and one sentence in each of five documents, every value
  given; no design choice left.
- **What:**
  1. **`tools/check.ps1`:** a new step `cargo doc --workspace --no-deps`, after the `cargo clippy`
     step and before "Tested state at end", in both modes (ordinary and `-Ignored`), through
     `Invoke-CheckStep` like the other cargo steps, so its lines and exit code are in
     `test-output.txt` and its result is in the Summary.
     - Warnings are made errors with the environment variable `RUSTDOCFLAGS` set to `-D warnings`
       for this step only, not with `--config` on the command line (Windows PowerShell 5.1 drops an
       argument's double quotes, so it would need a TOML literal string; the variable is plainer
       to read). The step must not change
       the variable for the tests (doctests use it) or for the caller: `check.ps1` runs in the
       caller's session, so the value the variable had before the run is kept at the top of the
       script beside `$originalVcpkgInstalledDir`, and restored right after the step and again in
       the `finally` block, as line 346 restores `VCPKG_INSTALLED_DIR`
       (`$env:RUSTDOCFLAGS = $originalRustdocFlags`; with no value before, this removes the variable
       and gives no error when it is already gone).
     - `--no-deps` keeps the step to the workspace's own crates; a build script's
       `warning:` line (for example `raw-decode-bench`'s note on where LibRaw was found) is Cargo's,
       not rustdoc's, and does not fail the step.
     - A short comment above the step says why (no rustdoc warning may come back after issue #6)
       and why the variable is set and restored.
  2. **The lists of the check's steps** get the new step, after clippy, in the same sentence that
     lists the others; nothing else in these files changes:
     - `docs/TESTING.md` §5, the "Ordinary" item: "…, and clippy" becomes "…, clippy, and the
       documentation (`cargo doc`, no rustdoc warnings)". The "Ignored" item stays as it is.
     - `docs/TESTING.md` §11, "a green run means formatting, the personal data check,
       `cargo audit`, the tests that need no camera files, and clippy passed": becomes "…, the
       personal data check, the commit message hooks, `cargo audit`, the tests that need no camera
       files, clippy and the documentation passed".
     - `docs/building.md`, the sentence "It runs `cargo fmt --all --check`, …": add
       `cargo doc --workspace --no-deps` (with rustdoc warnings as errors) after clippy, and the
       commit message hooks step after the personal-data search, which the sentence lacks today
       (T492).
     - `CONTRIBUTING.md`, "(format, personal data, `cargo audit`, tests, clippy)": becomes "(format,
       personal data, commit message hooks, `cargo audit`, tests, clippy, docs)".
     - `README.md`, "(formatting, personal data, `cargo audit`, all tests, clippy without
       warnings)": becomes "(formatting, personal data, `cargo audit`, all tests, clippy and
       documentation without warnings)".
     - `AGENTS.md` §5, "(fmt, personal data, cargo audit, tests, clippy; it writes
       `test-output.txt`)": becomes "(fmt, personal data, commit message hooks, cargo audit, tests,
       clippy, docs; it writes `test-output.txt`)". Nothing else in `AGENTS.md` changes.
- **Tests to add:** no Rust test (the change is in a script). Instead, with the output of each in
  the report:
  1. `.\tools\check.ps1`: all OK, with the new step in the Summary as
     `cargo doc --workspace --no-deps: OK`. Report how long the new step took (the time between its
     `===` line and the next, or a second run of the step on its own with `Measure-Command`).
  2. **The step fails on a warning:** add, by hand, the line ``/// See [`NoSuchItem`].`` directly
     above `pub fn format_bytes` in `crates/rawstride-core/src/lib.rs`, run `.\tools\check.ps1`,
     and report the step's ``unresolved link to `NoSuchItem` `` error line and
     `cargo doc --workspace --no-deps: FAILED` in the Summary. Then remove the line by hand;
     `git diff -- crates/` shows nothing.
  3. **The variable is restored:** in one PowerShell window, `$env:RUSTDOCFLAGS = '--cfg pw_test'`,
     run `.\tools\check.ps1`, then `$env:RUSTDOCFLAGS` prints `--cfg pw_test`; then
     `Remove-Item Env:RUSTDOCFLAGS`, run it again, and `Test-Path Env:RUSTDOCFLAGS` prints `False`.
     A run of only the doc step is enough for this point if a whole run each time is too long: say
     which was done.

  Order: points 2 and 3 first, then point 1 last, so `test-output.txt` is the all-OK run.
- **Not in this task:** `.github/workflows/ci.yml` (it runs `check.ps1` and so gets the step
  without a change); documenting private items (`--document-private-items`); fixing any rustdoc warning in the code. If
  run 1 finds a rustdoc warning that is already in the code, stop and report it instead of fixing
  it.
- **Rules:** `docs/tasks/README.md`. Do not set `RUSTDOCFLAGS`, `CARGO_TARGET_DIR` or any other
  variable for the machine or the user (`setx`, the registry); only for the step, as point 1 says.
- **Done when:** `.\tools\check.ps1` is all OK with the new step, and `git status --short` shows
  only the files above, this task's file, and changes that were there before the task started.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Open | Added. Cold read: the variable restored by assignment as `VCPKG_INSTALLED_DIR` is (a second `Remove-Item` on an absent variable would print an error); `docs/TESTING.md` §11's CI sentence added to point 2; the README's wording given exactly; the hand test's line placed above `format_bytes` and its Markdown fixed; the order of the three runs given. Accepted as they are: a caller's `CARGO_ENCODED_RUSTDOCFLAGS` would override `-D warnings` (not set on the machines in use); `AGENTS.md` §5's list of steps stays out of date (locked). The doc step builds no new build script: clippy has built them in the same profile. |
| 2026-12-09 | Open | `AGENTS.md` §5's list of steps added to point 2 (owner): the edit lock on `AGENTS.md` is dropped, and these files are changed only as much as needed. |
| 2026-12-09 | Ready for review | Added the workspace doc check after clippy and updated the five step lists. The temporary broken link produced ``error: unresolved link to `NoSuchItem` `` and `cargo doc --workspace --no-deps: FAILED`. Removed the temporary line and verified an empty `git diff -- crates/`. Two full runs in one PowerShell session preserved `--cfg pw_test` and then printed `False` for `Test-Path Env:RUSTDOCFLAGS`. Final run: `Mode: ordinary`, `PW_TESTDATA: set`. At start and end: `Tested state: HEAD 53d570eadef3315ca53f85c2deb9bedd40efd5e6`, `Tested state: files 7583c826ba3023c1020a12bd9bb3a7e289b6d1fd405eccf720e64cc6c5c886a9`. `Tested state: unchanged during the run`. All seven steps OK. The doc step took 1.02 s. |
| 2026-12-09 | Done | Review: the diff matches points 1 and 2 (the step through `Invoke-CheckStep` after clippy, in both modes and in the same `dev` profile as clippy; `RUSTDOCFLAGS` kept beside `$originalVcpkgInstalledDir` and restored after the step and in `finally`); the six documents changed only in the named sentences. The reviewer's `.\tools\check.ps1`: all seven steps OK, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state` unchanged during the run, 66 `test result:` lines with 0 failed, no `^warning` lines besides `raw-decode-bench`'s LibRaw note; the doc step finished in 0.88 s; `RUSTDOCFLAGS` absent before and after. The owner's decision (2026-12-04) is written in `docs/TESTING.md` §5 and §11 as a step of the check. Leftover: a caller's `CARGO_ENCODED_RUSTDOCFLAGS` overrides `-D warnings`, in `known-limits.md` under "The check (`tools/check.ps1`)". No `CHANGELOG.md` line (tools only). |
