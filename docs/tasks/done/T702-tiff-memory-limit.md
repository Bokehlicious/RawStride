# T702. The memory limit of a TIFF counts the whole decode — Done

- **Why:** a small, specially made TIFF can close the whole program. The limit of a decode (4 GB, ADR 0015 Q4) is
  given to the `tiff` crate only, so it counts the crate's own buffer. What `rawstride-tiff` makes of it afterwards is
  not counted: 8-bit gray becomes three times as much RGB beside the buffer. Measured on Linux, 2026-12-25: a file of
  a few kB that says 65,000 × 65,000 gray passes the limit with 4.2 GB, then asks for 12.7 GB more, and the program is
  ended when the memory is not there. ADR 0015 §4.4 wants an error message instead. The thumbnails and the preview use
  the same decode. A second way to the same end: a strip or tile with JPEG compression is decoded whole, at the size its
  own JPEG header says, which nothing compares with the TIFF or the limit. A file of 342 bytes, 8 × 8, whose JPEG says
  65,500 × 65,500, ends the program with 9 GB allowed. Found by reading damaged and made-up files (the owner's yes to the correction, 2026-12-25).
- **Crate:** `rawstride-tiff`. **Files:** `crates/rawstride-tiff/src/lib.rs`, `convert.rs` and `tests.rs`,
  `docs/test-inventory.md` (the crate's row and the total).
- **What:**
  1. With a limit, a decode is refused as `TooLarge` when the buffers that hold the whole image at the same time would
     together be larger than the limit, at the worst moment of the decode: the crate's buffer, the reduction to 8 bits,
     the RGB. Exactly the limit is allowed. This holds for `decode_rgb8` and `decode_rgb8_for_display`, each for the
     buffers it really makes. Buffers of a strip, a tile, a row or a profile are not counted, but for points 6 and 7.
  2. It is refused before the first of these buffers is made, from the size, the colour type and the samples that the
     file states. The sums cannot overflow, whatever the file states.
  3. The other answers stay: a colour type or a sample format that is not supported is still `Unsupported`, also when the
     image is too large; without a limit (`None`) nothing is refused for its size; the texts are unchanged.
  4. Every file that is decoded gives the same pixels as before.
  5. 8-bit RGB, RGBA and CMYK are made without a second buffer of the whole image, so 8-bit RGB needs 3 bytes per pixel
     and the other two 4, as today. The image that is given back does not keep memory it does not use. The signature of
     `to_rgb8` stays, since existing tests call it.
  6. JPEG inside a TIFF (compression 7): before anything of the image is decoded, the header of each strip or tile is
     read as the `tiff` crate's JPEG decoder will meet it, the shared `JPEGTables` first. A JPEG wider or higher than its
     strip or tile, or with another number of components than the TIFF states, is refused as `Decode` with a text that
     says so, with or without a limit. With a limit, what the JPEG decoder needs for the largest of them is counted with
     the crate's buffer. Measured: twice the decoded samples, and four times for a progressive one. A header that cannot
     be read is left to the decoder only if the decoder is then sure to refuse it too, before it makes a large buffer.
     Real JPEG TIFFs open as before: shared tables, tiles padded at the edges, a last strip lower than the others.
     No new dependency.
  7. The floating-point predictor (32-bit float): the `tiff` crate copies one row, as wide as the strip or tile says it
     is, which nothing compares with the image. A file of 4 kB with a tile 4,000,000,000 wide asks for 48 GB. With a
     limit, that row is counted with the crate's buffer. Without that predictor the need stays as it is.
- **Tests to add** (each with a small image and a small limit; no test makes a large buffer):
  - for each layout (gray, RGB, RGBA and CMYK) in 8 bits, for gray and RGB in 16 bits and for RGB in 32-bit float, and
    for both decodes: the exact need decodes, and one byte less is `TooLarge`. The need is written out as a number in
    the test, not worked out with the code's own function;
  - a made-up file of a few hundred bytes that says 65,000 × 65,000 8-bit gray, with a limit of 4 GB: `TooLarge` from both
    decodes. It fails before the correction (without making the large buffer: say in the log how that was seen);
  - a width and height of `u32::MAX`, with a limit: an error, no panic;
  - a palette TIFF and an unsupported sample format (32-bit unsigned, signed, 64-bit float), over the limit: still
    `Unsupported`. Today the last three are `TooLarge` over the limit;
  - JPEG strips built by hand: a right one opens, with and without shared tables; a JPEG that says a larger size, in
    the strip and in the shared tables, in the first strip and in a later one, baseline and progressive, is refused
    by both decodes, with a limit and without; a JPEG that needs more than the limit is `TooLarge`.
- **Traps the cold read found:** with a small limit set, the crate refuses to read a tag with several values (the sample
  format), so such tags are read before the limit is set. The 65,000 × 65,000 file cannot show the fault before the
  correction without its 4.2 GB buffer: a small image and a small limit show it.
- **Not in this task:** another limit than 4 GB; an error in place of the end of the program when the PC has less
  memory left than the limit allows; JPEG files and RAW files; the callers in other crates.
- **Rules:** `README.md`'s, with these differences for this session: work on the branch `fix/tiff-memory`; the machine is Linux, so
  `check.ps1` is not run by the agent. Run `cargo fmt --all --check`, and `cargo test` and `cargo clippy --all-targets`
  for this crate alone, in the project's own `target` folder. The reviewer runs `check.ps1` on GitHub.
- **Done when:** `tools/check.ps1` is all OK and `git diff --stat` shows only the files above and this one.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Open | Added. The number: T677–T701 are on other branches |
| 2026-12-25 | Open | Cold read: JPEG strips are a second way to the same end (reproduced; point 6 added), and very large images are refused that open today when the PC has the memory: 16-bit RGB over 477 megapixels instead of 715, 8-bit gray over 1,073 instead of 4,294, and for the held image in the compare (a quarter of the budget) 16-bit RGB over 119 instead of 178. The owner accepted these limits and wanted both ways corrected (2026-12-25). Point 5 made a requirement, so that 8-bit RGB loses nothing |
| 2026-12-25 | Ready for review | Points 1–7 done, 12 tests added. Linux: `cargo test -p rawstride-tiff` 42 passed, 0 failed, 1 ignored (`PW_TESTDATA` not set, so no camera TIFF was decoded); `cargo clippy -p rawstride-tiff --all-targets -- -D warnings` without warnings; `cargo fmt --all --check` cannot run on Linux (it does not find `jpeg_fixture.rs` through `src/tests/../..` of three other crates), `cargo fmt -p rawstride-tiff --check` is clean. `check.ps1` was not run. With the old `lib.rs` and `convert.rs` 8 of the first 10 new tests fail: the exact need (one byte less decodes), the huge file (run with `ulimit -v` 3 GB: "memory allocation of 4225000000 bytes failed", so the file passed the limit of 4 GB and no buffer was made), unsupported samples (`TooLarge`), and five for JPEG (four decode what must be refused; the fifth, long shared headers, gets another error text). The two that pass before and after guard what must not change: right JPEG strips and tiles open, and headers the decoder refuses are left to it. The two tests of point 7 were run on the code before that point (`ulimit -v` 3 GB) and both fail: one byte less than the need decodes, and the 4,000,000,000 wide tile ends with "memory allocation of 48000000000 bytes failed". By hand: the peak measured with a counting allocator is the counted need for each layout, plus about 1.5 MB for the file's read buffer and the colour conversion; 64 real files (60 written by libtiff, 48 of them JPEG strips with shared tables; JPEG tiles were tried only as hand-built files) give the same pixels from old and new code; of 4,812 damaged ones only those with a wrong JPEG size or components changed their answer. For the reviewer: lossless JPEG is counted as 8 bytes per sample; rows that wait when the JPEG decoder's threads fall behind are not counted (seen once as 0.2 bytes per pixel, in theory up to 2 more per sample); a truncated file with unsupported samples is now `Unsupported` where it was `Decode`; a strip that states more rows than the image has may hold a JPEG up to the next 32 rows |
| 2026-12-25 | Ready for review | Reviewed: the diff read whole, nothing to correct after point 7, which the review added. Tried on Linux in a copy: the three made-up files (gray, JPEG, wide tile) are refused at once with 3 GB allowed; 3000 × 3000 files of each layout, 8, 16 and 32 bits, with and without the float predictor, and one JPEG strip, by both decodes: the lowest limit that is accepted is the memory really used less about 1 MB of small buffers (up to 9.6 MB for progressive gray); about 75,000 damaged files: no crash, and no image over its limit; 2,213 files by the old and the new code: the 450 that open give the same pixels, and one opened before and is refused now, with a JPEG larger than its strip. **Noted, not changed:** a color profile that says a false length reserves memory up to the limit, before the image has any; a number of strips over 32 bits stops a build with overflow checks in the `tiff` crate, and is an ordinary error in a release build (tried). Outside the file list: `CHANGELOG.md`, ADR 0015 §4.4 and `known-limits-accepted.md`, by the reviewer |
| 2026-12-25 | Done | `check.ps1` on GitHub (Windows, run 51764493157) all OK: 5359 passed, 0 failed, 170 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD bdba8f48b8cad4f641e8f7d3308482b93a3f5c44<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Not tried: a camera's or a scanner's TIFF, and the program on a screen. No hand check of its own. The branch is merged after the hand checks of K10a1 and L7, on the owner's yes |
