# T702. The memory limit of a TIFF counts the whole decode — Open

- **Why:** a small, specially made TIFF can close the whole program. The limit of a decode (4 GB, ADR 0015 Q4) is
  given to the `tiff` crate only, so it counts the crate's own buffer. What `rawstride-tiff` makes of it afterwards is
  not counted: 8-bit gray becomes three times as much RGB beside the buffer. Measured on Linux, 2026-12-25: a file of
  a few kB that says 65,000 × 65,000 gray passes the limit with 4.2 GB, then asks for 12.7 GB more, and the program is
  ended when the memory is not there. ADR 0015 §4.4 wants an error message instead. The thumbnails and the preview use
  the same decode. Found by reading damaged and made-up files (the owner's yes to the correction, 2026-12-25).
- **Crate:** `rawstride-tiff`. **Files:** `crates/rawstride-tiff/src/lib.rs`, `convert.rs` and `tests.rs`,
  `docs/test-inventory.md` (the crate's row and the total).
- **What:**
  1. With a limit, a decode is refused as `TooLarge` when the buffers that hold the whole image at the same time would
     together be larger than the limit, at the worst moment of the decode: the crate's buffer, the reduction to 8 bits,
     the RGB. Exactly the limit is allowed. This holds for `decode_rgb8` and `decode_rgb8_for_display`, each for the
     buffers it really makes. Buffers of a strip, a tile, a row or a profile are not counted.
  2. It is refused before the first of these buffers is made, from the size, the colour type and the samples that the
     file states. The sums cannot overflow, whatever the file states.
  3. The other answers stay: a colour type or a sample format that is not supported is still `Unsupported`, also when the
     image is too large; without a limit (`None`) nothing is refused for its size; the texts are unchanged.
  4. Every file that is decoded gives the same pixels as before.
  5. A buffer that is not needed may be left out or let go of earlier, when that is simple and point 4 holds: the fewer
     buffers, the larger the images that still open.
- **Tests to add** (each with a small image and a small limit; no test makes a large buffer):
  - for each layout (gray, RGB, RGBA and CMYK) in 8 bits, for gray and RGB in 16 bits and for RGB in 32-bit float, and
    for both decodes: the exact need decodes, and one byte less is `TooLarge`. The need is written out as a number in
    the test, not worked out with the code's own function;
  - a made-up file of a few hundred bytes that says 65,000 × 65,000 8-bit gray, with a limit of 4 GB: `TooLarge` from both
    decodes. It fails before the correction (without making the large buffer: say in the log how that was seen);
  - a width and height of `u32::MAX`, with a limit: an error, no panic;
  - a palette TIFF and an unsupported sample format, over the limit: still `Unsupported`.
- **Not in this task:** another limit than 4 GB; an error in place of the end of the program when the PC has less
  memory left than the limit allows; JPEG and RAW files; the callers in other crates.
- **Rules:** `README.md`'s, with these differences for this session: work on the branch `fix/tiff-memory`; the machine is Linux, so
  `check.ps1` is not run by the agent. Run `cargo fmt --all --check`, and `cargo test` and `cargo clippy --all-targets`
  for this crate alone, in the project's own `target` folder. The reviewer runs `check.ps1` on GitHub.
- **Done when:** `tools/check.ps1` is all OK and `git diff --stat` shows only the files above and this one.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-25 | Open | Added. The number: T677–T701 are on other branches |
