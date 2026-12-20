# T629. Canon CR3 in rawstride-raw: previews and Exif — Done

- **Why:** ADR 0036 (owner, 2026-12-20), step CR1, task 1 of §5. CR3 files are not shown today.
  This task teaches `rawstride-raw` to read a CR3 file; the next task lists `cr3` in the viewer,
  the import and the sidecar rules. LibRaw already renders CR3.
- **The format** (ISO BMFF, public descriptions; checked by the reviewer on the 17 test files of
  ADR 0036 §1; all big-endian boxes of `u32` size and four-letter type, size 1 meaning a `u64`
  size follows, size 0 meaning "to the end of the parent box or file"; a `uuid` box's 16-byte UUID
  follows its header):
  - the file starts with an `ftyp` box whose major brand is `crx `;
  - `moov` holds a `uuid` box with the UUID `85c0b687-820f-11e0-8111-f4ce462b6a48` (Canon's). Its
    children `CMT1`–`CMT4` are each a plain TIFF (`II*\0`): `CMT1` is IFD0 (Make, Model,
    Orientation, ImageWidth 6000, ImageLength 4000 on the R6 Mark II), `CMT2` is the Exif IFD
    (DateTimeOriginal, exposure, ISO, LensModel, FocalLength, BodySerialNumber, ColorSpace) as the
    TIFF's first IFD, `CMT3` the maker note, `CMT4` GPS. Its child `THMB` (version 0): `u8`
    version, 3 bytes of flags, `u16` width, `u16` height, `u32` JPEG length, 4 bytes, then the
    160 × 120 JPEG (on `246A3164.CR3` at 41 840, length 18 398);
  - a top-level `uuid` box with the UUID `eaf42b5e-1c98-4b88-b9fb-b7dc406e4d16` (not the first
    top-level `uuid`: an XMP one comes before it; match the UUID) holds 8 bytes, then a `PRVW` box:
    4 bytes, `u16` 1, `u16` width, `u16` height, `u16` 1, `u32` JPEG length, then the 1620 × 1080
    JPEG (on `246A3164.CR3` at 128 120, length 326 717);
  - `moov`'s first `trak` is the full-size JPEG (6000 × 4000 on the R6 Mark II, the sensor's full
    resolution): its offset is the first entry of the track's `co64`; its length is the track's
    `stsz` sample size when that is not 0, otherwise the first entry of `stsz`'s size table (it is 0
    with one table entry in all 17 files). On `246A3164.CR3`: offset 455 168, length 2 285 390. A
    RAW burst file has more than one sample; the first is used (ADR 0036 CR-Q8).
  - In each JPEG above the byte length comes from the box, the width and height from the JPEG.
- **Crates:** `rawstride-raw`. **Files:** `crates/rawstride-raw/src/cr3.rs` (new),
  `crates/rawstride-raw/src/lib.rs`, `crates/rawstride-raw/src/tiff.rs`,
  `crates/rawstride-raw/tests/real_files.rs`, `docs/test-inventory.md`.
- **What:** (the design is the agent's)
  1. A file with that `ftyp` is recognised by its content and reported with a format of its own
     for CR3. Every other file goes on to today's checks, in today's order, with today's results.
  2. Previews: the three JPEGs above, each only when it lies inside the file and its size can be
     read from the JPEG itself; sorted as the other formats sort them. `read_preview` reads them
     unchanged.
  3. Fields: from `CMT1` and `CMT2`, the same fields and the same rules as for a TIFF RAW
     (orientation from IFD0, capture time, serial number, colour space included); width and height
     from `CMT1`'s ImageWidth and ImageLength, `None` without them. No position (the map reads
     positions through ExifTool). Each `CMT` is read within its own box (its TIFF offsets are
     relative to its own start), so a broken one cannot reach outside it.
  4. Never a panic: every size, offset and count comes from the file and is checked against the
     file's length and its parent box; the box walk has a limit on depth and on the number of boxes
     (ADR 0036 CR-Q9). A CR3 with no readable preview is an error whose text starts with `"CR3: "`;
     a missing or broken `CMT` block or `THMB` is not an error (fewer fields or previews).
  5. The crate's doc comment ("Supported containers") names CR3. `SUPPORTED_EXTENSIONS` is
     **not** changed here.
- **Tests to add:**
  - Unit, on CR3 files built in the test: format, fields, orientation 8 and three previews with
    the right offsets; without `CMT2` (no exposure fields, previews still there); a box whose size
    runs past its parent, a size of 0 and of 1, a `co64` offset past the end, a file of only an
    `ftyp`: an error starting `"CR3: "` or fewer previews, never a panic; an ISO BMFF file with
    another brand is not read as CR3.
  - Real files (`tests/real_files.rs`, ignored, `PW_TESTDATA`):
    - `246A3164.CR3`: make `Canon`; model `Canon EOS R6m2`; lens `RF70-200mm F2.8 L IS USM`;
      date `2026:03:29 08:48:04`; `"1/1600 s"`; f/2.8 and 79 mm (within 0.01); ISO 8000;
      orientation 8; serial `212021000766`; size 6000 × 4000; widths `[160, 1620, 6000]`; the
      largest at the offset and length above; `read_preview` of each starts with `FF D8`;
    - `246A3245.CR3`: date `2026:03:29 08:57:03`, `"1/2000 s"`, 89 mm, orientation 1;
    - every `.CR3` in the folder: the CR3 format, three previews, the largest as wide as the image.
      The reviewer runs this one by name also with `PW_TESTDATA` set to each raw.pixls.us Canon
      folder (the other real-file tests need files those folders lack).
- **Not in this task:** listing `cr3` anywhere; any change in `rawstride-libraw`, the thumbnail
  cache or the shell; the camera's rating in the XMP box (CR-Q3).
- **What must never happen to the user's files:** nothing is written; the reader only reads.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3, §4 (the format from the facts above and
  public descriptions, not from another program's code) and §5. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the ignored `rawstride-raw` real-file tests pass
  with `PW_TESTDATA` set (`.\tools\check.ps1 -Ignored`, run before the last plain run), and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added (ADR 0036 §5, task 1). Values checked by the reviewer with ExifTool 13.68 and a box walk; CR-Q5: positions come from ExifTool (`rawstride-metadata`), not this reader |
| 2026-12-20 | Open | Cold read: the PRVW uuid's 8 bytes before the `PRVW` box, the JPEG's place in `THMB` and `PRVW`, and `stsz`'s size table (sample size 0 in all 17 files) added to the format; length from the box, size from the JPEG; each `CMT` read within its box; the PRVW uuid matched by UUID; the every-CR3 test run by name on the raw.pixls.us folders. All stated values confirmed on the files |
| 2026-12-20 | Ready for review | Added CR3 detection, bounded preview and Exif reads, eight unit tests and three real-file tests. Both checks all OK. Ignored run passed 129 tests including all 13 rawstride-raw real-file tests. The folder test also passed separately on the 90D, R5 and R6 folders (17 CR3 files including the three in the main folder). Ordinary run passed 4896 with 158 ignored. No Clippy warnings.<br>Mode: ignored<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD c234a675b8095b6f9ef3ce07d56fb38d2e0211fd<br>Tested state: files 3427cde895e3e235fd8639f8144ce06ffff47050289896b5cfc5eb0532816424<br>Tested state at end:<br>Tested state: HEAD c234a675b8095b6f9ef3ce07d56fb38d2e0211fd<br>Tested state: files 3427cde895e3e235fd8639f8144ce06ffff47050289896b5cfc5eb0532816424<br>Tested state: unchanged during the run<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD c234a675b8095b6f9ef3ce07d56fb38d2e0211fd<br>Tested state: files 3427cde895e3e235fd8639f8144ce06ffff47050289896b5cfc5eb0532816424<br>Tested state at end:<br>Tested state: HEAD c234a675b8095b6f9ef3ce07d56fb38d2e0211fd<br>Tested state: files 3427cde895e3e235fd8639f8144ce06ffff47050289896b5cfc5eb0532816424<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Reviewed: no bugs; no extra code review needed (one crate, five files). The reviewer's plain `.\tools\check.ps1` all OK (4896 passed, 158 ignored, 0 failed), clippy without warnings. Same tested state as the agent's ignored run (HEAD c234a675, files 3427cde8…), so only the new ignored tests were run, by name: the three in `RAW` passed, and `every_cr3_in_folder` passed on the raw.pixls.us folders EOS 90D, R5 and R6. Left in this log (theoretical, not a limit): `Window::len` subtracts without a check, safe because every region is made by bounded steps; the previews' diagnostic sources are `THMB`, `PRVW` and `trak` without a `CR3/` prefix. CR-Q5 recorded in ADR 0036: no position in this reader. No change-log line: CR3 is listed for users in the next task |
