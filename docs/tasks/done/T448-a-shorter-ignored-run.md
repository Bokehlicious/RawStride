# T448. A shorter ignored run: no timings, no Recycle Bin, an optimised test profile — Done

- **Why:** `.\tools\check.ps1 -Ignored` takes about 36 minutes (owner, 2026-12-05), of which
  `crates/rawstride-libraw/tests/white_balance.rs` takes about 13 and
  `crates/rawstride-libraw/tests/exposure.rs` about 10.5. Two kinds of ignored test do not belong
  in that run:
  - **time measurements:** their numbers are meant for a run by hand (most `#[ignore]` reasons say
    `--release`, the two in `read.rs` say `--nocapture`), so the numbers of this run are not used;
    `timing_of_white_balance` and `timing_of_exposure` open and render every ARW and RAF file five
    times over;
  - **the Recycle Bin tests:** ADR 0018 B-Q15 (owner, 2026-11-17) says they are run by hand in the
    review and that `check.ps1` puts nothing in the user's Recycle Bin, but `-Ignored` runs them
    today.

  The rest of the run decodes real files in a build where the workspace's own crates (among them
  `rawstride-libraw` and its C++ shim `csrc/pwlr.cpp`) have `opt-level = 1`. LibRaw itself is a
  prebuilt vcpkg library and is not affected, so the gain is in the Rust code and the shim. The owner's decision (2026-12-05): the
  ignored run uses a test profile with `opt-level = 3` that keeps `debug-assertions` and
  `overflow-checks`, so it still finds what a debug build finds.
- **Crates:** none (no Rust source changes). **Files:** `Cargo.toml`, `tools/check.ps1`,
  `docs/TESTING.md`, `docs/dev-setup.md`.
- **Model:** Sonnet — tools only, four files, the profile, the names and every text given below, no
  design choice left.
- **What:**
  1. **`Cargo.toml`:** after `[profile.dev.build-override]`, before `[profile.release]`, add a profile
     `opt-checked`, exactly:
     ```toml
     [profile.opt-checked]
     # The ignored run of tools/check.ps1 (docs/TESTING.md §5): optimised, but with the checks of a
     # debug build kept (owner, 2026-12-05).
     inherits = "dev"
     opt-level = 3
     debug-assertions = true
     overflow-checks = true

     [profile.opt-checked.build-override]
     # As in [profile.dev.build-override]: build scripts without debug info.
     debug = false
     ```
     `debug-assertions`, `overflow-checks` and the build-override table repeat what `dev` already
     gives (it is inherited, with `[profile.dev.package."*"]`); they are written out on purpose, so
     the profile says what it keeps. Nothing else in `Cargo.toml` changes (no `[dependencies]`, no
     other profile). Cargo builds this profile in `target\opt-checked\`, inside the project's own
     `target` folder (`AGENTS.md` §5); it is a second build tree of about the size of
     `target\debug\`.
  2. **`tools/check.ps1`, the test step:** with `-Ignored`, the test arguments become
     `test --workspace --no-fail-fast --profile opt-checked -- --ignored` followed, for each name in
     a list `$skippedIgnoredTests` in the list's order, by two array elements: `'--skip'` and the
     name (never one string `'--skip name'`).
     Without `-Ignored` the arguments stay exactly `test --workspace --no-fail-fast` (the ordinary
     run keeps the dev profile). `--skip` is libtest's substring filter; do not add `--exact`.
     The clippy step does not change.
  3. **The list**, declared next to the test step, with a comment that says what it is and why
     (time measurements are run by hand with `--release`; the Recycle Bin tests are run by hand in
     the review, ADR 0018 B-Q15). In this order:
     - time measurements: `timing_of_white_balance`, `timing_of_exposure`, `timing_of_a_stop`,
       `timing_of_a_fine_view`, `timing_of_channel_view`, `timing_of_sharpening`,
       `timing_of_a_61_mpix_half_size_render_reduced_to_fit`, `a_read_in_a_large_folder`,
       `the_filter_read_of_a_real_folder`;
     - the Recycle Bin: `delete_group_puts_the_three_files_in_the_recycle_bin`,
       `a_held_file_stops_the_windows_call_and_left_holds_what_still_exists`,
       `delete_to_recycle_bin_sends_the_image_and_its_dop_and_releases_the_image`.

     `Invoke-CheckStep` already writes the whole `cargo` command line into `test-output.txt`, so the
     profile and every skipped name are in the log; no other line is added.
  4. **`docs/TESTING.md` §5**, the **Ignored** bullet: keep its first line, and add in a few lines:
     that it builds with the `opt-checked` profile (`opt-level = 3`, `debug-assertions` and
     `overflow-checks` kept; owner, 2026-12-05) in `target\opt-checked\`, so its first run builds the
     workspace again; that it skips the time measurements and the Recycle Bin tests by name (the list
     in `check.ps1`; a skipped test is not a passed one, §6); and how they are run by hand:
     `cargo test --workspace --release -- --ignored --nocapture <name>` for a time measurement
     (§4.6; without `--nocapture` a passing test's numbers are not shown;
     `the_filter_read_of_a_real_folder` also needs `PW_FILTER_TIMING_DIR` or `PW_TESTDATA`), and
     `cargo test --workspace -- --ignored <name>` for a Recycle Bin test, in the review
     (ADR 0018 B-Q15). A new ignored test of either kind is added to the list in the same task.
     §5.1 does not change.
  5. **`docs/dev-setup.md`**, the sentence "The `-Ignored` switch passes `-- --ignored` to the
     workspace test run.": replace it with one sentence saying that `-Ignored` runs the ignored
     tests in the `opt-checked` profile, without the time measurements and the Recycle Bin tests
     (`docs/TESTING.md` §5). Only that sentence is replaced: the next sentence, "To run the regular
     formatting, …", starts on the same line and stays as it is. Nothing else in that file changes.
- **Tests to add:** none that `cargo` runs: the change is a profile and a script (as T383, the
  repository has no test runner for scripts). `docs/test-inventory.md` is not changed. Run these by
  hand and paste each result into the log row:
  - **Each name matches exactly one test.** `cargo test --workspace --profile opt-checked --
    --ignored --list` (it builds the profile once). For each of the twelve names, the number of
    lines of its standard output that contain the name as a substring is 1. Paste the twelve
    counts. A count other than 1 is a stop: report it, do not change the name or the test.
  - **The list is complete.** List every `#[ignore = "…"]` under `crates/` and `tools/` whose reason
    contains `time measurement`, `timing` or `Recycle Bin` (Grep tool, case-insensitive), with the
    function that follows it. The functions are exactly the twelve names. Paste the list; a
    function that is not one of the twelve, or one of the twelve that is missing, is a stop.
  - **The ignored run:** with `PW_TESTDATA` set, first count the items in the Recycle Bin:
    `(New-Object -ComObject Shell.Application).Namespace(10).Items().Count`. Then
    `Measure-Command { .\tools\check.ps1 -Ignored }`, and report the time in minutes. If
    `test-output.txt` has `Compiling rawstride` lines, the build was in the time: run it once more
    and report both times. `test-output.txt` is all OK; its `> cargo test` line has
    `--profile opt-checked` and the twelve `--skip` pairs; no `test result:` line has a failure.
    Paste the `Mode`, `PW_TESTDATA` and `Tested state` lines (`docs/TESTING.md` §5.1), the
    summary, and the total `passed` and `filtered out` counts summed over the `^test result:`
    lines (under `--ignored` the `ignored` count is 0 and `filtered out` holds both the ordinary
    tests and the skipped ones; that is expected). Count the Recycle Bin again and paste both
    numbers; if they differ, look for new items from a `delete-real` temporary folder (the tests'
    folders) and say whether there are any.
  - **The ordinary run:** last, `.\tools\check.ps1`: all OK, its `> cargo test` line is
    `cargo test --workspace --no-fail-fast` exactly.
  - After that, `git status --short` and `git diff --stat` show only the four files above and this
    task's file (status and the one Log row).
- **Not in this task:**
  - The ordinary run's profile, the clippy step, CI, and `tools/release-build.ps1`.
  - Making the timing tests faster or changing any test, test name or `#[ignore]` reason. The
    ignored `measure_camera_brightness_from_jpeg` and `embedded_green_histogram_reads_an_arw_and_rejects_tiff`
    (`native_files.rs`) measure brightness, not time, and stay in the run; so do the two
    `helper process` entries.
  - A switch to run the skipped tests through `check.ps1`, and a duration line in `test-output.txt`.
- **Rules:** README "How to work on a task" rules 1–12 apply; every file outside the list above
  stays as it is (rule 11). No new dependency, and no `[dependencies]` change. PowerShell 5.1 only
  (no `&&`, no `??`), with `$ErrorActionPreference` as `check.ps1` has it. Comments in English. If a
  real-file test fails only in the `opt-checked` profile (it passes in the dev profile on the same
  code), stop and report the test and its output: do not change the test or the profile.
- **Done when:** `.\tools\check.ps1 -Ignored` with `PW_TESTDATA` set and `.\tools\check.ps1` are
  both all OK, and `git diff --stat` and `git status --short` show only the files named in the last
  test step.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked: waits for the cold read | Written by the reviewer from the owner's request: skip the time measurements and the Recycle Bin tests in `-Ignored`, and add a test profile with `opt-level = 3` that keeps `debug-assertions` and `overflow-checks`. The twelve names come from `grep '#\[ignore'` over `crates/`: every reason with "time measurement", "timing" or "Recycle Bin". |
| 2026-12-05 | Open | Cold read: nothing blocking; the profile is valid, the twelve names are complete and unique, and nothing depends on the profile name or a `target\debug` path (helpers use `current_exe()`). Fixed in the text: `--nocapture` and `PW_FILTER_TIMING_DIR` in the hand command (point 4); the completeness check by `#[ignore]` reason instead of by name; an exact Recycle Bin count; how to tell whether the build was in the timed run; `ignored` is 0 under `--ignored`; `--skip` as two array elements; the `dev-setup.md` sentence that shares its line; LibRaw is prebuilt, only the shim gets `opt-level = 3`; not every reason says `--release`; the explicit profile lines repeat `dev` on purpose. Model kept: Sonnet. |
| 2026-12-05 | Ready for review | **Name counts and source inventory.** `cargo test --workspace --profile opt-checked -- --ignored --list` matched each substring once. The case-insensitive search under `crates/` and `tools/` found exactly these twelve reasons and functions.<br>`crates/rawstride-libraw/tests/exposure.rs:329` `#[ignore = "a time measurement on real files; run with --release (ADR 0027 W5-Q4)"]` → `timing_of_exposure` = 1<br>`crates/rawstride-libraw/tests/stop.rs:341` `#[ignore = "a time measurement on real files; run with --release (ADR 0027 W5-Q1)"]` → `timing_of_a_stop` = 1<br>`crates/rawstride-libraw/tests/white_balance.rs:551` `#[ignore = "needs real camera files: set PW_TESTDATA and run with --ignored (use --release for timing)"]` → `timing_of_white_balance` = 1<br>`crates/rawstride-metadata/src/recycle.rs:1279` `#[ignore = "puts three small files in the real Recycle Bin (B-Q15); run by hand"]` → `delete_group_puts_the_three_files_in_the_recycle_bin` = 1<br>`crates/rawstride-metadata/src/recycle.rs:1302` `#[ignore = "puts small files in the real Recycle Bin (B-Q15); run by hand"]` → `a_held_file_stops_the_windows_call_and_left_holds_what_still_exists` = 1<br>`crates/rawstride-metadata/src/worker.rs:3012` `#[ignore = "puts two small files in the real Recycle Bin (B-Q15); run by hand"]` → `delete_to_recycle_bin_sends_the_image_and_its_dop_and_releases_the_image` = 1<br>`crates/rawstride-metadata/tests/read.rs:790` `#[ignore = "timing: set PW_FILTER_TIMING_DIR or PW_TESTDATA; run with --ignored --nocapture"]` → `the_filter_read_of_a_real_folder` = 1<br>`crates/rawstride-metadata/tests/read.rs:1170` `#[ignore = "timing: writes 20 000 files; run with --ignored --nocapture"]` → `a_read_in_a_large_folder` = 1<br>`crates/rawstride-resample/src/tests.rs:394` `#[ignore = "a time measurement; run with --release (ADR 0027 W1-Q2)"]` → `timing_of_a_61_mpix_half_size_render_reduced_to_fit` = 1<br>`crates/rawstride-viewcore/src/channel.rs:222` `#[ignore = "a time measurement; run with --release (ADR 0027 W4-Q7)"]` → `timing_of_channel_view` = 1<br>`crates/rawstride-viewcore/src/sharpen.rs:603` `#[ignore = "a time measurement; run with --release (ADR 0027 W3-Q3)"]` → `timing_of_sharpening` = 1<br>`crates/rawstride-viewcore/tests/native_files.rs:1296` `#[ignore = "a time measurement on real files; run with --release (ADR 0027 W2-Q1)"]` → `timing_of_a_fine_view` = 1<br><br>**Ignored run 1.** 7.33 minutes, including compilation of RawStride crates in the clippy step. Recycle Bin before 132, after 132. Libtest reported 122 passed, 0 failed, 0 ignored, 3527 filtered out. The logged test command contained `--profile opt-checked` and all twelve `--skip` pairs in order.<br>Mode: ignored<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state at end:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br><br>**Ignored run 2.** 7.18 minutes without RawStride compilation. Recycle Bin before 132, after 132. Libtest reported 122 passed, 0 failed, 0 ignored, 3527 filtered out. The logged test command matched run 1.<br>Mode: ignored<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state at end:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br><br>**Ordinary run.** The logged command was exactly `> cargo test --workspace --no-fail-fast`. Libtest reported 3515 passed, 0 failed. `test-output.txt` holds this run.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state at end:<br>Tested state: HEAD c6e203bcd92e0aff10f7fbb4d5e66ce2d98206f3<br>Tested state: files 1ac905787ee7b82f45c2b49405c3ce7828d0c3473dcd6b323c642a719d211af9<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-05 | Done | Reviewed: the diff follows points 1–5; the twelve names, the `#[ignore]` reasons and the counts agree (122 run + 12 skipped = 134 ignored). The ignored run went from about 36 to 7.2 minutes, the Recycle Bin count stayed 132. The reviewer wrapped the long new line in `docs/dev-setup.md` (docs only). No ignored rerun: `Tested state` equal to the agent's ignored run (HEAD c6e203b, files 1ac90578…), which was `Mode: ignored`, `PW_TESTDATA: set`, all OK, unchanged. Reviewer's `.\tools\check.ps1`: all five OK, 3515 passed, 0 failed, 134 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, unchanged during the run. The owner's decision on the profile is in `docs/TESTING.md` §5. No leftovers, no CHANGELOG line (tools only), no hand check. |
