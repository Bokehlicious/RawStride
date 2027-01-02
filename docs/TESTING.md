# Testing Strategy — Mandatory Requirements

## 1. Purpose

This document defines how RawStride is tested, how test results are evaluated, and how implementation correctness is verified against approved project requirements.

The testing strategy must:
- Verify observable product behavior rather than merely implementation details.
- Connect tests to requirements and ADR decisions.
- Distinguish automated tests from manual verification.
- Distinguish simulated tests from tests using real files and real application components.
- Make skipped and unavailable tests visible.
- Avoid inventing acceptance criteria that have not been approved.

## 2. Source of Truth

Testing must be based on:
- Explicit project-owner decisions.
- Approved product requirements.
- Accepted ADRs and their accepted amendments.
- Approved implementation specifications.

A proposed ADR is not an approved implementation contract.

Prototype measurements and experimental results must not automatically become production acceptance criteria.

When a requirement is unresolved, tests may document the intended verification area, but must not claim that the final acceptance criteria are established.

## 3. Metadata Storage and Integrity

The following storage policy is fixed:

| File format | Metadata storage | Original image modification |
|---|---|---|
| DNG | Embedded in DNG | Allowed and required for metadata writes |
| Other RAW formats, including ARW and RW2 | Adjacent XMP sidecar | Original RAW must not be modified |
| JPEG | Embedded in JPEG | Allowed and required for metadata writes |
| TIFF | Embedded in TIFF | Allowed and required for metadata writes |

Tests must respect these rules.

Full-file hash equality must not be expected after an intentional embedded metadata write to DNG, JPEG, or TIFF.

For RAW formats using sidecars, tests must verify that metadata operations leave the original RAW file unchanged.

Tests should verify:
- Correct metadata storage location.
- Preservation of unrelated metadata.
- Preservation of existing sidecar content where required.
- Correct behavior when sidecars are missing or already exist.
- Correct handling of Unicode and special characters in paths.
- Correct handling of metadata read, write, update, and clear operations.
- Image data integrity where embedded metadata is modified.

Detailed IPTC/XMP behavior must follow the approved metadata ADR and subsequent project-owner decisions.

## 4. Test Categories

### 4.1 Unit Tests

Test individual functions and components in isolation.

Examples:
- Filename and path handling.
- Metadata mapping.
- Filtering and sorting.
- Geometry and coordinate calculations.
- Cache key generation.
- Scheduling and prioritization logic.

### 4.2 Rust Integration Tests

Test interactions between Rust crates and external components.

Examples:
- Ingest planning and execution.
- RAW decoding.
- Metadata operations.
- Rendering engine behavior.
- File integrity and error handling.

### 4.3 UI Regression Tests

The program's interface has no automated UI tests; its behavior is tested in the crates (text modules, state and workers) and checked by hand by the owner (ADR 0017 §7).

### 4.4 Real-File Tests

Use real camera files when behavior depends on actual RAW formats, embedded previews, metadata, orientation, or decoder behavior.

The external test dataset is configured through `PW_TESTDATA`.

Tests that require this dataset must be clearly reported as skipped or unavailable when it is missing.

**A folder's own sidecars** (ADR 0032 Q-E29, Q-E33). Two ignored tests in
`crates/rawstride-metadata/tests/sidecar_writers.rs` go through the folder in `PW_SIDECAR_DIR`, or in
`PW_TESTDATA` when that is not set, with its subfolders: `count_of_the_sidecars_in_a_folder` counts
what there is in the sidecars, and `both_writers_on_the_sidecars_in_a_folder` lets ExifTool and
RawStride write copies of at most 200 of them and compares the results. They only read there; every
copy is in a temporary folder. They print names of programs and properties, numbers and kinds of
reasons, and number the files. With `PW_SIDECAR_VALUES=1` they also print the files' paths inside the
folder, and the comparison the values that differ: that output stays on the computer and is not passed
on. They are run by hand, by name (§5).

### 4.5 External Tool Tests

Tests requiring ExifTool must verify that ExifTool is available.

A test that returns early because ExifTool is unavailable must not be reported as a successful verification.

The configured executable may be selected through `PW_EXIFTOOL_PL` where supported.

### 4.6 Performance Tests

Performance testing must measure observable behavior and use documented test conditions.

Every reported measurement must identify:
- Hardware.
- Operating system.
- Build configuration.
- Test dataset.
- Measurement method.
- Number of runs or sampling method.
- Result and relevant distribution statistics.

Do not convert measurements from a prototype, one machine, or one test run into universal acceptance criteria without explicit approval.

### 4.7 Manual Acceptance Tests

Some requirements require verification in the running desktop application.

Manual tests must document:
- Preconditions.
- Exact test procedure.
- Expected result.
- Actual result.
- Pass/fail status.
- Relevant screenshots, logs, or measurements.

### 4.8 Tests That Follow Threads

A test that waits for a worker thread, a channel or another thread (owner, 2026-12-18, after T591,
T597 and T598):
- **Waits for what the code guarantees:** an answer, a recorded event or a counter. It never relies
  on a sleep, on a time limit being long enough, or on one thread finishing before another unless
  the code makes it so; the time limit only stops a test that would otherwise hang.
- **Says what ran out:** each wait's failure names what it waited for and the state it saw.

## 5. Test Execution Profiles

There are two runs of `.\tools\check.ps1` (`AGENTS.md` §5, `docs/building.md`):

- **Ordinary:** `.\tools\check.ps1`: format, personal data, the commit message hooks (the test
  messages in `tools/git-hooks/test-messages/`), `cargo audit`, the tests that are not ignored,
  clippy, and the documentation (`cargo doc`, no rustdoc warnings).
- **Ignored:** `.\tools\check.ps1 -Ignored`, with `PW_TESTDATA` set for the real-file tests (§4.4).
  It builds with the `opt-checked` profile (`opt-level = 3` with `debug-assertions` and
  `overflow-checks` kept, owner, 2026-12-05) in `target\opt-checked\`, so its first run builds
  the workspace again. It skips time measurements and Recycle Bin tests by name using the list in
  `check.ps1`, and the two tests of a folder's own sidecars (§4.4), since they can take long. A
  skipped test is not a passed test (§6). Run time measurements by hand with
  `cargo test --workspace --release -- --ignored --nocapture <name>` (§4.6). Without `--nocapture`,
  a passing test's numbers are hidden. The `the_filter_read_of_a_real_folder` test also needs
  `PW_FILTER_TIMING_DIR` or `PW_TESTDATA`. Run Recycle Bin tests by hand during review with
  `cargo test --workspace -- --ignored <name>` (ADR 0018 B-Q15). Run the two tests of a folder's own
  sidecars by hand, with `PW_SIDECAR_DIR` or `PW_TESTDATA` set and one at a time, with
  `cargo test --workspace -- --ignored --nocapture <name>`, where the name is
  `count_of_the_sidecars_in_a_folder` or `both_writers_on_the_sidecars_in_a_folder`. Add new ignored
  tests of any of these kinds to the list in the same task.

Performance measurements (§4.6) and manual acceptance checks (§4.7) are done separately.

**`cargo nextest` (measured 2026-12-12, not adopted).** At commit `facd25a`, 4119 tests on the
maintainer's 8-thread Windows PC, three alternating runs each: `cargo test` averaged 67.3 s and
`cargo nextest` 65.9 s, not counting the build. The gain does not justify changing `check.ps1`, CI
and the rules that read the `test result:` lines. Measure again if the test run has grown a lot or
the machine or CI runner has changed.

### 5.1 What check.ps1 records

`Mode` identifies the ordinary or ignored run. `PW_TESTDATA` records whether the variable was set.
At the start and end, `Tested state` records the full `HEAD` commit hash and a SHA-256 fingerprint
of tracked changes and untracked, non-ignored files. The state covers repository files except the
top-level `docs/` directory and `*.md` files at any depth. The comparison reports whether the states
matched, differed or could not be compared. This report does not affect the check's exit code.

The next run overwrites `test-output.txt`. For a run that must be trusted later, paste its `Mode`,
`PW_TESTDATA` and `Tested state` lines into the task's log row. Run `.\tools\test-state.ps1` to get
the current state for comparison.

## 6. Test Result Classification

Every test or test group must be classified as one of:

- **Passed:** The test executed and all assertions succeeded.
- **Failed:** The test executed and one or more assertions failed.
- **Skipped:** The test was intentionally not executed or skipped because a prerequisite was unavailable.
- **Blocked:** The test could not be completed because of an environmental or technical problem.
- **Not run:** The test was not executed.
- **Not applicable:** The test does not apply to the tested configuration.

A skipped test must never be counted as a passed verification.

A test command that exits successfully does not prove that all intended tests actually executed.

## 7. Requirement Traceability

Every important product requirement must be traceable to its verification: a test or a check by
hand.

The existence of a related test does not automatically mean that the complete requirement is verified.

## 8. Performance and Acceptance Criteria

Acceptance thresholds must come from approved requirements.

For image viewer requirements V1–V8 and G1–G4:
- Preserve the exact requirement wording and thresholds.
- Do not replace them with more convenient targets.
- Do not claim compliance based only on simulated tests.
- Identify which requirements need measurements in the actual desktop application.
- Record hardware and test conditions for performance results.

Prototype results from ADR 0008 must remain identified as prototype evidence unless explicitly adopted by the project owner.

## 9. Test Data

Small files that may legally be redistributed may be stored in the repository's fixture directory.

Large RAW datasets must remain outside the repository.

The current external test dataset is documented in `tests/fixtures/README.md` and accessed through `PW_TESTDATA`.

Tests must not silently substitute synthetic files for required real-file verification.

Synthetic fixtures and real camera files serve different purposes and must be reported separately.

The metadata seam's golden files (ADR 0032 Q-E16) are small synthetic inputs in
`crates/rawstride-metadata/tests/golden/`. Generate them with the `make_golden` example.
Use `PW_GOLDEN_UPDATE=1` when running the golden tests to generate their expected answers.
Every change to an expected answer is reviewed as a behavior change. The reference answers
were generated with ExifTool 13.64. If an answer differs only with another ExifTool version,
fix the filter for version-dependent output and keep the reference answers. Never create or
edit the inputs or expected answers by hand.

## 10. Test Integrity

- Do not weaken assertions to make tests pass.
- Do not remove tests merely because they are inconvenient.
- Do not change expected behavior without an approved requirement change.
- Do not report unexecuted tests as successful.
- Do not hide missing external dependencies.
- Do not treat mocked backend tests as full integration tests.
- Do not treat prototype benchmarks as product acceptance results.
- Do not use full-file hashes as an integrity criterion when embedded metadata writes are expected.
- Use disposable copies or temporary files for tests that modify image metadata.

## 11. CI Strategy

CI documentation must describe the actual implemented CI configuration.

Do not claim that tests run on every commit, pull request, branch, or release unless the corresponding workflow exists and has been verified.

Do not create or modify CI workflows as part of a documentation-only task.

The implemented workflow is `.github/workflows/ci.yml` (`docs/building.md` §4): it runs
`.\tools\check.ps1` without `-Ignored` on `windows-latest`, started by hand, by a push to `main` or
`feature/gui-workspace`, or by a pull request to `main`. It has no `PW_TESTDATA`, so the real-file
tests (§4.4) are ignored there: a green run means formatting, the personal data check, the commit
message hooks, `cargo audit`, the tests that need no camera files, clippy and the documentation
passed. It does not mean that one RAW file was decoded or written. Those tests run only on the
maintainer's machine with `-Ignored`, until free test files are in `tests/fixtures/`
(`docs/tasks/plans/public-release.md`, R9).

## 12. Test Documentation Maintenance

When tests are added, removed, or materially changed:
- Update the test inventory (`docs/test-inventory.md`).
- Update requirement traceability where necessary.
- Document new external dependencies.
- Document new environment variables.
- Document new test data requirements.
- Update exact execution commands only after verifying them.

Keep the test strategy aligned with the actual repository.

Do not document planned tests as existing tests.
