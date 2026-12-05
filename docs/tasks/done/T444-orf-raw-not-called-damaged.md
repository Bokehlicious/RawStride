# T444. A complete ORF is not called damaged — Done

- **Why:** (owner's hand check of T441, 2026-12-05) every ORF in the test-data folder's `RAW`
  subfolder shows "RAW data is missing or damaged" in the loupe's RAW mode; JPEG mode (R) shows the
  preview. The cause is in the code:
  - LibRaw's Olympus decoder (`olympus_load_raw`, `src/decoders/olympus14.cpp` in LibRaw 0.22.3)
    reads the RAW data through `buffered_bitpump_t`, whose `refill` always asks for 65 536 bytes
    (`input->read(bufp, 1, buffer.size())`).
  - In all five ORF files the RAW strip (IFD0's StripOffsets plus StripByteCounts) ends at the
    file's last byte, so the last refill asks for bytes past the end of the file.
  - The shim's `PwStream::read` (`csrc/pwlr.cpp`) counts every byte asked for but not got while
    unpacking as `missing`, and `pwlr_open` refuses a file with `missing > PWLR_SHORT_TOLERANCE`
    (0) as damaged. A read ahead past the end of a complete file therefore makes it "damaged".

  ADR 0006 "Error handling" refuses a file "whose RAW data is shorter than declared". The read ahead
  is past the declared RAW data, so it must not count. (The Nikon D850 NEF that
  `docs/analyses/2026-12-03-raw-engines.md` saw refused with "1 bytes missing" may be the same
  case; there is no such file in `PW_TESTDATA`.)
- **Crates:** `rawstride-libraw`. **Files:** `crates/rawstride-libraw/csrc/pwlr.cpp`,
  `crates/rawstride-libraw/tests/damaged.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the C++ shim.
- **What:**
  1. `pwlr.cpp`, `pwlr_open`: after `open_datastream` succeeds and before `unpack`, decide whether
     the read ahead may be ignored. It may only when **both** hold:
     - the decoder is LibRaw's Olympus one: `lr->get_decoder_info(&d)` returns `LIBRAW_SUCCESS`
       and `d.decoder_name` is `"olympus_load_raw()"` (compared with `strcmp`, after checking it
       is not NULL);
     - the declared RAW data is **complete in the file**: from
       `lr->get_internal_data_pointer()->unpacker_data`, `data_size > 0`, `data_offset >= 0` and
       `data_offset + data_size <= info->file_size` (check the sum for overflow before adding).
       For this decoder LibRaw takes `data_offset` and `data_size` from IFD0's single strip
       (`src/metadata/tiff.cpp`, `apply_tiff`).

     The rule is limited to that decoder on purpose (cold read, 2026-12-05): for tiled DNGs
     LibRaw's `data_offset`/`data_size` are the positions of the tile tables, not of the data, and
     for files with more than one strip `data_size` is only the first strip's count, so a general
     rule would let a cut DNG (the `IMG_` case, and `rawstride-imagecheck`'s
     `a_dng_copy_cut_inside_its_raw_data_is_refused_as_damaged`) open.
  2. `pwlr.cpp`, `pwlr_open`: when point 1 holds, a short read cannot be a missing part of the RAW
     data (a read inside the file returns every byte it asks for), so where
     `info->missing` is taken from the stream after `unpack` (before the `rc` check, so both the
     failed-unpack branch and the later checks see it) it is set to 0 instead. `info->short_reads` keeps the stream's count, as a diagnostic.
     Otherwise (another decoder, or Olympus RAW data not complete in the file) the count is used
     as today. `info->data_errors` and every other check are unchanged.
  3. `pwlr.cpp`: update the file's header comment (the paragraph "Damaged files") and the comment
     of `PWLR_SHORT_TOLERANCE` to say that for the Olympus decoder a short read is ignored when its
     declared RAW data lies wholly in the file, and why (it reads in 64 KiB blocks and so reads past
     the end of a complete file whose RAW data ends there; the rule is not general because of tiled
     and multi-strip files). The tolerance stays 0.
  4. No change to the `pwlr_info` struct, its Rust side or `Diagnostics`.
- **Tests to add:** in `tests/damaged.rs` (all ignored, `PW_TESTDATA`):
  - `raws`: add `orf` and `cr2` to the extension list (`arw`, `rw2`, `dng`). This widens
    `complete_files_are_never_called_damaged` to the five ORF and three CR2 files.
  - `truncated_files_are_damaged`: add two cases to `cases` (the array's length goes from 4 to 6):
    `("P7310404", &[0.10, 0.50, 0.90, 0.99])` with the comment `// OM-1 ORF`, and
    `("_6TN1202", &[0.50, 0.99])` with the comment `// E-M1 Mark II ORF`. The loop's end cuts
    (1 KiB to 1 MiB before the end) then run on them too and must all be refused, as for every
    prefix but `IMG_`. Both prefixes match exactly one file in the folder.
  - `docs/test-inventory.md`: the description of `damaged.rs`'s row (ORF and CR2 among the complete
    files, ORF cut cases).
- **Not in this task:** CR2 cut cases; the regions and statistics tests (T442); the Nikon NEF case
  and a general rule for other decoders that read ahead (no file shows it in `PW_TESTDATA`); any
  change to the loupe's texts or `rawstride-viewcore`.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 and §5. Never weaken a test: if an existing
  case of `truncated_files_are_damaged` (ARW, RW2, DNG) or of `rawstride-imagecheck`'s cut-file
  tests opens after the change, an ORF cut case fails with `open:` instead of `damaged:`, or a
  complete file
  of any format is still called damaged, stop and report the file and the assertion's message from
  `test-output.txt`; do not change the rule or the expected results on your own.
- **Done when:** `.\tools\check.ps1` is all OK, and `.\tools\check.ps1 -Ignored` with
  `PW_TESTDATA` set is all OK (the whole ignored run: every crate that shows a RAW opens it
  through the shim); both runs' `Mode`, `PW_TESTDATA` and `Tested state` lines go in the log row.
  `git diff --stat` shows only the files above (and this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added after the owner's hand check of T441 (ORF in RAW mode: "RAW data is missing or damaged"); cause read in LibRaw 0.22.3's `olympus14.cpp` and the shim, and the RAW strip's end measured in the five ORF files. Takes over T442's point 1 (`damaged.rs`); T442 Blocked until this is Done. Cold read: the API (`get_internal_data_pointer`, `unpacker_data`) is public and set for ORF from IFD0's strip; the prefixes match one file each and collide with none; but a general "RAW data complete in the file" rule would let cut tiled DNGs open (LibRaw's `data_offset`/`data_size` are the tile tables' positions there) and understates multi-strip data, so the rule was limited to `olympus_load_raw()` (point 1); `rawstride-imagecheck`'s cut-DNG test and an `open:` failure of the 10 % ORF cut (before `data_offset`) added to the stop rule. Opus kept |
| 2026-12-05 | Ready for review | Limited the short-read exception to the Olympus decoder when its declared RAW strip fits in the file. The complete ORF and CR2 files opened, and the ORF and DNG cut-file tests passed. Both runs reported all five checks OK.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 3a2a8b076e5592bdb9e57725b2852031599c194e`<br>`Tested state: files 9cdaaa82d68f9a6c9c8bb46431326d247e0d53214d640c84137ae700797f0784`<br>`Tested state at end:`<br>`Tested state: HEAD 3a2a8b076e5592bdb9e57725b2852031599c194e`<br>`Tested state: files 9cdaaa82d68f9a6c9c8bb46431326d247e0d53214d640c84137ae700797f0784`<br>`Tested state: unchanged during the run`<br><br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 3a2a8b076e5592bdb9e57725b2852031599c194e`<br>`Tested state: files 9cdaaa82d68f9a6c9c8bb46431326d247e0d53214d640c84137ae700797f0784`<br>`Tested state at end:`<br>`Tested state: HEAD 3a2a8b076e5592bdb9e57725b2852031599c194e`<br>`Tested state: files 9cdaaa82d68f9a6c9c8bb46431326d247e0d53214d640c84137ae700797f0784`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed: the diff matches every point of What and Tests to add. Independent review (one agent): nothing blocking; a cut ORF with more than one strip or an understated StripByteCounts could open (no such file known), and the old reason for the tolerance 0 was gone from the comment. The reviewer put that reason back in `PWLR_SHORT_TOLERANCE`'s comment (one sentence, comment only). Reviewer's `.\tools\check.ps1` after it: all five checks OK, 3495 passed, 0 failed, 126 ignored, no clippy warnings; `Mode: ordinary`, `PW_TESTDATA: set`. Ignored run not repeated (same code as the task agent's all-OK ignored run, `Tested state` equal); the two `damaged.rs` ignored tests run by name: 2 passed. Leftovers in `known-limits.md`, LibRaw: the understated strip and its possible hardening, the NEF and other read-ahead decoders, no cut CR2 tested. CHANGELOG: Fixed. T442 set Open |
| 2026-12-05 | Hand-checked | The owner's hand check passed: the ORF files of the test-data folder's `RAW` subfolder show the image in RAW mode, not "RAW data is missing or damaged" |
