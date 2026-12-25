# T702. The memory limit of a TIFF counts the whole decode — Open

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
     buffers it really makes. Buffers of a strip, a tile, a row or a profile are not counted, but for point 6.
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
