# T441. ORF and CR2 previews in `rawstride-raw` — Done

- **Why:** (owner, 2026-12-05: before the catalog, from `backlog.md`, "ORF and CR2 in `pw-raw`")
  `.orf` and `.cr2` are in `SUPPORTED_EXTENSIONS` and LibRaw renders both, but `inspect` falls
  short. Checked on the owner's sample files on 2026-12-05:
  - **ORF is refused.** `inspect_tiff` accepts only the TIFF magic 42 and 0x55; an ORF has 0x4F52
    (`IIRO`). IFD0 is the uncompressed raw data (Compression 1, PhotometricInterpretation 1) and
    there is no IFD1. The only large preview sits in the Olympus maker note: ExifIFD → MakerNote
    (0x927C, type UNDEFINED; its value offset is the maker note's start) → CameraSettings (0x2020,
    type IFD or LONG) → PreviewImageStart (0x0101) and PreviewImageLength (0x0102). All offsets
    inside the maker note count from the maker note's start. The maker note begins with one of two
    headers, followed by its IFD:
    - `OLYMPUS\0` + byte order (`II` or `MM`) + 2 bytes: the IFD is at maker-note offset 12
      (E-M1 Mark II);
    - `OM SYSTEM\0\0\0` + byte order + 2 bytes: the IFD is at maker-note offset 16 (OM-1).

    In both sample files the preview is a baseline JPEG of 3200 × 2400.
  - **CR2 shows only the 160 px thumbnail.** IFD0 holds the full-size JPEG (5472 × 3648) as one
    strip with Compression 6 but no PhotometricInterpretation tag, and `inspect_tiff` takes a strip
    as a candidate only with PhotometricInterpretation 6 (YCbCr). The raw data in IFD3 is also a
    Compression 6 strip without the tag, but it is a lossless JPEG (SOF3), which
    `jpeg::dimensions` already refuses, so it never becomes a preview.
- **Crates:** `rawstride-raw`. **Files:** `crates/rawstride-raw/src/tiff.rs`,
  `crates/rawstride-raw/src/lib.rs`, `crates/rawstride-raw/tests/real_files.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, four files, functions and tests named, no design choice left.
- **What:**
  1. `lib.rs`: add `Format::Olympus` to `Format`, documented as "Olympus and OM System ORF: a TIFF
     variant with magic 0x4F52 and the preview in the maker note."
  2. `tiff.rs`, `inspect_tiff`: the magic 0x4F52 gives `Format::Olympus`. Any other magic than 42,
     0x55 and 0x4F52 is still refused with the same error.
  3. `tiff.rs`: a new function `olympus_preview` that, given the parser and the offset of an Exif
     IFD, returns the absolute offset and length of the maker note's preview, or `None`:
     - read the Exif IFD and find MakerNote (0x927C); its value position (`Entry::pos`) is the
       maker note's start. Its count is used only to require at least 16 bytes (else `None`);
       further reads are bounded by the file, as everywhere in the parser;
     - read the header at the start: `OLYMPUS\0` gives the IFD at offset 12 and the byte order at
       offset 8; `OM SYSTEM\0\0\0` gives the IFD at offset 16 and the byte order at offset 12. Any
       other header (older Olympus maker notes among them), or byte-order bytes that are neither
       `II` nor `MM`, give `None`;
     - read the maker note's IFD with a `Parser` whose `base` is the maker note's start and whose
       byte order is the maker note's own (it may differ from the file's). `Parser::new` does not
       fit (it expects a TIFF header at `base`): build the struct directly,
       `Parser { src: &mut *p.src, base, le }`, and do not use `p` while it lives; find CameraSettings
       (0x2020, read with `uint`, so type IFD and LONG both work) and read that IFD with the same
       parser; take PreviewImageStart (0x0101) and PreviewImageLength (0x0102) with `uint`;
     - the absolute offset is the maker note's start plus PreviewImageStart, with `checked_add`;
       a missing tag, an IFD that cannot be read or an overflow gives `None`. No panic path
       (`AGENTS.md` §3).
  4. `tiff.rs`, `inspect_tiff`: when the format is `Format::Olympus`, call `olympus_preview` for
     each offset in `exif_offsets` (iterate `&exif_offsets`, or call it before the loop that
     consumes them; the first that gives a preview is enough) and push the result to
     `candidates` with the source label `"MakerNote/PreviewImage"`, before the candidates are
     validated. It goes through the same validation as every candidate (inside the file, a JPEG
     `jpeg::dimensions` accepts, not a duplicate). An ORF without a usable preview is not an
     error: `inspect` returns its EXIF and IFD0's size, with no preview, as for a plain TIFF.
  5. `tiff.rs`, `inspect_tiff`: a strip with Compression 6 or 7 becomes a candidate when its
     PhotometricInterpretation is 6 (YCbCr) **or missing**. Any other PhotometricInterpretation
     stays excluded, as today.
  6. The image size is unchanged in how it is found: for an ORF it is IFD0's size (5220 × 3912 for
     the OM-1 file below, which includes the sensor's margins, as the ARW sizes do); for a CR2 it is
     IFD0's size (5472 × 3648). No new size logic.
- **Tests to add:**
  - In `lib.rs`'s `mod tests`, on generated little-endian files built with `put_ifd` and
    `tiny_jpeg`:
    - an ORF (`IIRO`, IFD0 with width, height, Compression 1, PhotometricInterpretation 1, Make and
      an Exif IFD) whose maker note has the `OLYMPUS\0II\x03\0` header: `format` is
      `Some(Format::Olympus)`, one preview with the JPEG's size, its `offset` the maker note's start
      plus PreviewImageStart, and `source` `"MakerNote/PreviewImage"`. Build it so that
      PreviewImageStart read as an offset from the file's start would not point at the JPEG, so the
      test shows the offset counts from the maker note;
    - the same with the `OM SYSTEM\0\0\0II\x04\0` header (IFD at 16);
    - the `OLYMPUS\0` case with a big-endian maker note (`MM`, its IFDs and values written
      big-endian by a small test helper) inside the little-endian file: the same preview;
    - a maker note whose byte-order bytes are neither `II` nor `MM`: `Ok`, no preview;
    - an ORF whose maker note has another header: `inspect` is `Ok`, no preview, IFD0's size;
    - an ORF whose PreviewImageStart plus length lies past the end of the file: `Ok`, no preview;
    - a TIFF (magic 42) whose IFD0 has a Compression 6 strip that is a `tiny_jpeg` and no
      PhotometricInterpretation: the strip is a preview, source `"IFD0/StripOffsets"`;
    - the same strip but holding a JPEG whose frame header is SOF3 (lossless): `tiny_jpeg(w, h,
      None)` with its SOF0 marker byte (index 3, `C0`) set to `C3`: no preview;
    - the magic 0x5352 is still refused (`inspect_source` is `Err`).
  - In `tests/real_files.rs`, three ignored tests in the style of `sony_a1`, on files the owner
    moves from the test-data folder's `RAW-ny` subfolder into the `PW_TESTDATA` folder before this
    task starts:
    - `olympus_om_1_orf`: `P7310404.ORF`; format `Olympus`, make `OM Digital Solutions`, model
      `OM-1`, size 5220 × 3912, `widths` `[3200]`, the large preview at offset 52 224 with length
      1 251 338, orientation 1, `read_preview` starts with `FF D8`;
    - `olympus_e_m1_mark_ii_orf`: `_6TN1202.ORF`; format `Olympus`, make `OLYMPUS CORPORATION`,
      model `E-M1MarkII`, size 5240 × 3912, `widths` `[3200]`, the large preview at offset 52 224
      with length 1 132 254, orientation 1;
    - `canon_1d_x_mark_ii_cr2`: `TN_180311_2336.CR2`; format `Tiff`, make `Canon`, model
      `Canon EOS-1D X Mark II`, size 5472 × 3648, `widths` `[160, 5472]`, the large preview at
      offset 67 272 with length 1 306 960, orientation 8, `read_preview` starts with `FF D8`.

    The values were read from the files on 2026-12-05. If `inspect` gives another value, stop and
    report it with the value found; do not change the expected value on your own.
  - `docs/test-inventory.md`: the counts and the descriptions of `rawstride-raw`'s two rows.
- **Not in this task:** the LibRaw tests' extension filters (T442); the ORF maker note's small
  thumbnail (0x0100); older ORF files (magic 0x5352, or a maker note with the `OLYMP\0` header,
  whose offsets count from the TIFF header), for which there are no sample files; CR3 and other
  formats; the maker notes' EXIF (lens, serial number) beyond what `inspect` reads today; anything
  in the `rawstride` shell or `rawstride-thumbcache`.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 (no panic paths: every offset and length read
  from the file is checked, with `checked_add` where it is added). Do not change how existing
  formats are read beyond point 5.
- **Done when:** `.\tools\check.ps1` is all OK, and `.\tools\check.ps1 -Ignored` with
  `PW_TESTDATA` set is all OK and ran the three new tests in `real_files.rs` (the whole ignored
  run, because every crate that shows images reads through `inspect`). If a failure there seems
  unrelated to this task, stop and report it instead of changing another file. Both runs' `Mode`,
  `PW_TESTDATA` and `Tested state` lines go in the log row. `git diff --stat` shows only the files
  above (and this file's status and log row).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added. Cold read: no contradiction with the code, no other file; added how to build the maker note's `Parser` (not `Parser::new`), `None` for a byte order other than `II`/`MM`, the use of the maker note's count, where `exif_offsets` is consumed, how to make the SOF3 JPEG, and tests for a big-endian maker note and a bad byte order. Sonnet kept with those fixed |
| 2026-12-05 | Done | Reviewed; the code and tests follow the task, nothing sent back. The agent stopped without a log row: its ignored run (`Mode: ignored`, `PW_TESTDATA: set`) failed only in `the_filter_read_of_a_real_folder` (`PW_FILTER_TIMING_DIR` unset, unrelated) and was `CHANGED during the run` by the docs commit 294edaa. Reviewer's runs, both HEAD 294edaa, files 2511be4d5cf8bf915a82ca20ae4ae643d5b85dffda05ab31f6ea06941ca457f1, unchanged during the run: `Mode: ordinary`, `PW_TESTDATA: set`, all OK, 3495 passed, 126 ignored; `Mode: ignored`, `PW_TESTDATA: set`, `PW_FILTER_TIMING_DIR` set to the same folder, all OK, 126 passed, the three new real-file tests among them. Leftovers (older ORF files, the thumbnail, the maker notes' EXIF): `backlog.md`, "More RAW formats". The timing test: T443 |
