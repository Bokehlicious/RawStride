# T631. Canon CR3 in RAW mode and All Camera Data: tests on the real files — Done

- **Why:** ADR 0036 (owner, 2026-12-20), step CR1, task 3 of §5. T629 reads CR3 in
  `rawstride-raw` and T630 lists it. RAW mode already sends every file that is not shown as itself
  (`is_shown_as_itself` in `crates/rawstride-viewcore/src/state.rs`: JPEG and TIFF) to LibRaw,
  and All Camera Data reads every file through ExifTool, so CR3 reaches both today. No test shows
  that they work on CR3: the ignored tests that pick RAW files by their own extension lists leave
  `cr3` out. This task adds it, so the R6 Mark II files in `PW_TESTDATA` and the 14 raw.pixls.us
  files plus the lent EOS R50 V file are checked.
- **Crates:** `rawstride-libraw`, `rawstride-viewcore`, `rawstride-metadata` (tests only).
  **Files:** `crates/rawstride-libraw/tests/damaged.rs`, `crates/rawstride-libraw/tests/statistics.rs`,
  `crates/rawstride-libraw/tests/regions.rs`, `crates/rawstride-viewcore/tests/native_files.rs`,
  `crates/rawstride-metadata/tests/camera_data.rs`, `docs/test-inventory.md`.
- **What the user notices:** nothing new. The tests show that RAW mode renders a CR3 with
  RawStride's own rendering and that All Camera Data lists its groups, as ADR 0036 §2 says.
- **What:**
  1. Only tests change. No production code, no `Cargo.toml`.
  2. If a test shows that a CR3 is not opened, rendered or read as the tests below expect, stop
     and report the file, the test and the output; do not change production code or weaken the
     test.
- **Tests to add** (all ignored, `PW_TESTDATA`, like the tests next to them):
  - `damaged.rs`: `cr3` added to the extension list that `complete_files_are_never_called_damaged`
    reads, so the three CR3 files in `PW_TESTDATA` are opened and none is called damaged.
  - `statistics.rs`: `cr3` added to its extension list, so `every_test_file_has_statistics_that_add_up`
    and the other tests that take every file from that list include the three CR3 files.
  - `regions.rs`: `cr3` added to the extension list of its test-file helper, and a new test with
    `check_regions_identical("246A3164")` (EOS R6 Mark II) next to the other cameras' tests.
  - `native_files.rs`: a new test: every CR3 directly in `PW_TESTDATA` opens in RAW mode as a
    LibRaw session (not the embedded JPEG), and its half-size render's width and height are half
    the session's own, within 2 pixels each. It fails when the folder has no CR3 file, as
    `every_cr3_in_folder` in `crates/rawstride-raw/tests/real_files.rs` does.
  - `camera_data.rs`: `cr3` added to the list of `reads_camera_data_from_real_files` and to the
    files that must have `IFD0`, `ExifIFD`, a maker note group before `Composite` and a binary
    tag.
- **Not in this task:** CR3 in the white balance, exposure and stop tests (they pick ARW and RAF
  on purpose); `measure_camera_brightness_from_jpeg` (a measurement); a RAW burst file (CR-Q8);
  the camera's rating (CR-Q3); `known-limits.md`, `CHANGELOG.md` and the README (the reviewer, at
  the end of CR1).
- **What must never happen to the user's files:** the tests only read the files in `PW_TESTDATA`;
  a file cut short is made only as a copy in the test's own temporary folder.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 and §5. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK; `.\tools\check.ps1 -Ignored` with `PW_TESTDATA`
  set is all OK (before the last plain run); the new `native_files.rs` test is also run by name
  with `PW_TESTDATA` set to each of `RAW-models\raw.pixls.us\Canon - EOS 90D`, `… EOS R5`,
  `… EOS R6` and `RAW-models\contributed\Canon - EOS R50 V`, and passes on all four (the log row
  says so, with the number of files); `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added (ADR 0036 §5, task 3), after T630 Done. Names read in the code by the reviewer: `is_shown_as_itself`, `complete_files_are_never_called_damaged`, `every_test_file_has_statistics_that_add_up`, `check_regions_identical`, `reads_camera_data_from_real_files`, `every_cr3_in_folder`, `measure_camera_brightness_from_jpeg`; the four CR3 folders listed on disk |
| 2026-12-20 | Open | Cold read: nothing stops the task, no risk to the user's files, nothing for the owner. Confirmed: the named tests and lists exist; RAW mode opens every non-JPEG, non-TIFF file as a LibRaw session, and the half render and the session's size are both in sensor orientation, so the half-size check compares like with like (`check_regions_identical` checks it exactly); All Camera Data sorts IFD0, ExifIFD and the maker note before Composite, so the group checks can hold for CR3. Text unchanged |
| 2026-12-20 | Ready for review | `check.ps1 -Ignored`: all checks OK, 132 passed, 0 failed, 29 timing and Recycle Bin tests excluded. `Mode: ignored`, `PW_TESTDATA: set`, `Tested state: HEAD 92b4edc84878f599a1fbe3642d2bf9a4162e7565`, `Tested state: files 3d82ca76128078086503877379e8367c0f2af50456c7f738e76e378d0f4da0a6`, `Tested state: unchanged during the run`. `check.ps1`: all checks OK, 4899 passed, 161 ignored, 0 failed. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 92b4edc84878f599a1fbe3642d2bf9a4162e7565`, `Tested state: files 3d82ca76128078086503877379e8367c0f2af50456c7f738e76e378d0f4da0a6`, `Tested state: unchanged during the run`. `every_cr3_in_folder_renders_half_size_in_raw_mode` passed by name in all four camera folders: EOS 90D (2 files), EOS R5 (8), EOS R6 (4), EOS R50 V (1). The ordinary summary is retained in `test-output.txt`. |
| 2026-12-20 | Done | Reviewed: no bugs; the diff matches the task (tests only, the listed files; in `docs/tasks/` only the status and the log row). Same tested state as the agent's ignored run (HEAD 92b4edc8, files 3d82ca76…), so only the ignored tests the task adds or changes were run, by name: `eos_r6_mark_ii_regions_are_identical_to_full`, `complete_files_are_never_called_damaged`, `every_test_file_has_statistics_that_add_up`, `default_levels_match_the_plain_statistics_and_map_on_every_file`, `reads_camera_data_from_real_files` and `every_cr3_in_folder_renders_half_size_in_raw_mode` passed; the last also in the four camera folders (90D 2, R5 8, R6 4, R50 V 1 files). The reviewer's plain `.\tools\check.ps1` all OK (4899 passed, 161 ignored, 0 failed), clippy without warnings. Extra code review (three crates, owner's yes): nothing in this diff; one finding in T629's reader (a CR3 whose larger previews are not JPEG shows the 160 × 120 thumbnail), not seen in any sample file, recorded in `known-limits.md` ("Canon CR3"), with CR-Q8's burst files. No change-log line (tests only). CR1 has no task left: awaiting the owner's hand check; the README's camera line and Planned list follow it (CR-Q1) |
