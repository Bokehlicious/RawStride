# T442. The LibRaw tests take ORF and CR2 files — Done

- **Why:** (owner, 2026-12-05, from `backlog.md`, "ORF and CR2 in `pw-raw`") LibRaw renders
  `.orf` and `.cr2`, and T441 has the owner move five ORF and three CR2 files into the
  `PW_TESTDATA` folder. The LibRaw tests that run on every RAW in that folder still pick files by an
  extension list without `orf` and `cr2`, so the render and the statistics are not tested on those
  formats (the damaged-file tests take them in T444). Both formats have a Bayer mosaic.
- **Crates:** `rawstride-libraw`. **Files:** `crates/rawstride-libraw/tests/regions.rs`,
  `crates/rawstride-libraw/tests/statistics.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, test files only, lines named, no design choice left.
- **What:**
  1. (Moved to T444, 2026-12-05: `damaged.rs` takes ORF and CR2 there, with the shim's fix.)
  2. `statistics.rs`, `raws`: add `orf` and `cr2` to the extension list. This widens
     `every_test_file_has_statistics_that_add_up` and
     `default_levels_match_the_plain_statistics_and_map_on_every_file`. Their Bayer checks (`check`:
     G = R + B and whole 2×2 cells) assume LibRaw's width and height are even; the
     `docs/test-inventory.md` row already says so for every Bayer test file, and it must now hold
     for the ORF and CR2 files too.
  3. `regions.rs`, `test_file`: add `orf` and `cr2` to the extension list, and add six tests, three
     for the prefix `P7310404` (OM-1 ORF) and three for `TN_180311_2336` (EOS-1D X Mark II CR2),
     each set as the Panasonic file has them: `check_regions_identical` (as
     `panasonic_regions_are_identical_to_full`), `check_ppg_regions_identical` (as
     `panasonic_ppg_regions_are_identical_to_full`) and `check_methods_switch_cleanly` (as
     `panasonic_methods_switch_cleanly`). Names: `om_1_…` and `eos_1d_x_mark_ii_…` with the same
     endings. One ORF is enough here: the two ORF cameras differ only in the maker note, which
     LibRaw's render does not depend on. Both prefixes match exactly one file in the folder.
- **Tests to add:** the six regions tests of point 3; point 2 widens existing tests to the new
  files. `docs/test-inventory.md`: the counts and descriptions of the two files' rows.
- **Not in this task:** production code, the shim (`csrc/pwlr.cpp`); `damaged.rs` (T444); `exposure.rs`, `stop.rs` and `white_balance.rs` (each picks files of one format on
  purpose); the tests of other crates (`rawstride-libjpeg`, `rawstride-viewcore`,
  `rawstride-metadata`).
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §5: never weaken a test. If an ORF or CR2 file
  fails one of the widened or new tests (for example a file that does not open, an odd width or
  height, or a region that differs from the whole render), stop and report the file, the test
  and the values; do not change the test's checks or leave the file out on your own.
- **Done when:** `.\tools\check.ps1` is all OK, and `.\tools\check.ps1 -Ignored` with
  `PW_TESTDATA` set is all OK; both runs' `Mode`, `PW_TESTDATA` and `Tested state` lines go in the
  log row. `git diff --stat` shows only the files above (and this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for T441. Cold read: the damaged-file claim narrowed to complete files (cut cases stay out, noted in Not in this task); the second widened statistics test and the even-size assumption named; the header-comment point dropped (no header lists the formats); the prefixes checked unique |
| 2026-12-05 | Blocked | Waits for T444: the owner's hand check of T441 found every ORF called damaged in RAW mode (the shim counts LibRaw's read past the end of the file). Point 1 (`damaged.rs`) moved to T444, so a complete ORF is tested there with the fix |
| 2026-12-05 | Open | T444 is Done (committed with this change): a complete ORF opens in RAW mode, and `damaged.rs` already takes ORF and CR2 files |
| 2026-12-05 | Ready for review | Added six ORF and CR2 region tests and extended the Bayer statistics coverage. Both checks passed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 0dc7f6f4cab4547fee53ed3f0c6288f8fabbbd99`<br>`Tested state: files f338522ecc469a0442c4e0ff2a48db9cb6b57aab6a1a6dc02efe7534b05a7698`<br>`Tested state: HEAD 0dc7f6f4cab4547fee53ed3f0c6288f8fabbbd99`<br>`Tested state: files f338522ecc469a0442c4e0ff2a48db9cb6b57aab6a1a6dc02efe7534b05a7698`<br>`Tested state: unchanged during the run`<br><br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 0dc7f6f4cab4547fee53ed3f0c6288f8fabbbd99`<br>`Tested state: files f338522ecc469a0442c4e0ff2a48db9cb6b57aab6a1a6dc02efe7534b05a7698`<br>`Tested state: HEAD 0dc7f6f4cab4547fee53ed3f0c6288f8fabbbd99`<br>`Tested state: files f338522ecc469a0442c4e0ff2a48db9cb6b57aab6a1a6dc02efe7534b05a7698`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed: the diff matches points 2 and 3 and the tests to add (six regions tests, the two statistics tests widened to ORF and CR2; the inventory counts 14 → 20 and 12 → 18 ignored for `regions.rs`); nothing sent back, nothing left over. No independent review (tests only, one crate). Reviewer's `.\tools\check.ps1`: all five checks OK, 3495 passed, 0 failed, 132 ignored, no clippy warnings; `Mode: ordinary`, `PW_TESTDATA: set`. Ignored run not repeated (same code as the agent's all-OK ignored run, `Tested state` equal); the eight added or widened ignored tests run by name: 8 passed. No CHANGELOG line (tests only) |
