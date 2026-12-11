# T515. A JPEG encoder, and the catalog's thumbnail made from a file — Done

- **Why:** ADR 0030 K-Q87 and K-Q98 (owner, 2026-12-09 and 2026-12-11). The catalog keeps a
  JPEG thumbnail of about 320 px on the long side, about 10 kB, in sRGB and already turned the
  right way up. RawStride can decode JPEGs (`rawstride-libjpeg`'s `Decoder`) but not encode them.
  libjpeg-turbo, already linked, has the TurboJPEG 3 compression API: no new dependency.
- **Crates:** `rawstride-libjpeg`, `rawstride-thumbcache`. **Files:**
  `crates/rawstride-libjpeg/src/lib.rs`, `crates/rawstride-libjpeg/tests/encode.rs` (new),
  `crates/rawstride-thumbcache/src/extract.rs`, `crates/rawstride-thumbcache/src/lib.rs` (exports
  only), `docs/test-inventory.md` (a row for `tests/encode.rs` and the new tests).
  (`rawstride-thumbcache` already depends on `rawstride-libjpeg` and `rawstride-tiff`.)
- **Model:** Opus — FFI to the TurboJPEG library.
- **What:**
  1. **An encoder (`rawstride-libjpeg/src/lib.rs`).** A new `pub struct Encoder` beside
     `Decoder`, with `Encoder::new() -> Result<Encoder>` (`tj3Init(TJINIT_COMPRESS)`), `Drop`
     with `tj3Destroy`, `unsafe impl Send` with a `// SAFETY:` comment as `Decoder` has (the
     catalog encodes on background threads), and `encode(&mut self, image: &Rgb8, quality: u8)
     -> Result<Vec<u8>>`:
     - **The constants**, from the `turbojpeg.h` of libjpeg-turbo 3.2.0 (the installed one), with
       a comment saying so as the existing ones have: `TJINIT_COMPRESS` = 0, `TJPARAM_QUALITY`
       = 3, `TJPARAM_SUBSAMP` = 4, `TJSAMP_420` = 2; `TJPF_RGB` = 0 exists already.
     - **The call**, declared as in `turbojpeg.h`: `int tj3Compress8(tjhandle handle, const
       unsigned char *srcBuf, int width, int pitch, int height, int pixelFormat, unsigned char
       **jpegBuf, size_t *jpegSize)` (note the order width, pitch, height). Quality (1–100, a
       value outside is an `Error`) and 4:2:0 subsampling are set with `tj3Set` before it.
     - **Checks before the call**, with checked arithmetic: width and height above 0; width,
       height and the pitch `width * 3` each fit in `c_int`; `data.len() == width * height * 3`.
       Otherwise an `Error`, never a call.
     - **The output buffer:** `*jpegBuf` starts as null so TurboJPEG allocates it
       (`TJPARAM_NOREALLOC` left at 0). The returned pointer is put in the existing `TjBuffer`
       guard right after the call, on success and on failure alike, so it is always freed with
       `tj3Free`; exactly `jpegSize` bytes are copied into the `Vec<u8>`. `TjBuffer`'s comment,
       which says its pointer comes from `tj3GetICCProfile`, is widened to name both.
     - **Errors:** any non-zero return is an error with the library's text, as `Decoder` reports
       it (a compress warning is an error too). Every `unsafe` block has a `// SAFETY:` comment.
  2. **The catalog's thumbnail (`rawstride-thumbcache/src/extract.rs`).** A new `pub const
     CATALOG_THUMBNAIL_EDGE: u32 = 320;`, `pub const CATALOG_THUMBNAIL_QUALITY: u8 = 60;` (80 until the review, K-Q105) and
     `pub fn catalog_thumbnail(path: &Path, orientation: Option<u16>, decoder: &mut Decoder,
     encoder: &mut Encoder, cache: &TransformCache) -> Result<Vec<u8>, ThumbError>`:
     - it calls the existing `thumbnail(path, CATALOG_THUMBNAIL_EDGE, orientation, decoder,
       &Profile::srgb(), cache)`, so the source and its colour profile are chosen as for a folder
       tab's thumbnail and the result is sRGB and turned (K-Q98);
     - `thumbnail` decodes a JPEG at the smallest scale whose long edge still reaches 320, so its
       result can be up to about 640 px; it is then reduced with `rawstride_tiff::fit` and
       `downscale` so its long edge is at most 320 (never enlarged). Those take
       `rawstride_tiff::Rgb8`, a different type: it is converted field by field both ways, as
       `tiff_thumbnail` does;
     - the result is encoded with `CATALOG_THUMBNAIL_QUALITY`. A file without a usable preview
       answers `ThumbError::NoPreview`, a failed read or encode `ThumbError::Unreadable`.
  3. **Exports (`rawstride-thumbcache/src/lib.rs`).** `catalog_thumbnail`,
     `CATALOG_THUMBNAIL_EDGE` and `CATALOG_THUMBNAIL_QUALITY`, and
     `pub use rawstride_libjpeg::{Decoder, Encoder, Rgb8};`, so the `rawstride` crate (T517–T519)
     can name them without a new dependency in its `Cargo.toml`.
- **Tests to add:**
  - `rawstride-libjpeg/tests/encode.rs`: an encoded image (for example 64 × 48 with a smooth
    gradient) decodes again with `Decoder` to the same size, with a mean absolute difference per
    channel below 8; a wrong data length, a zero width, a zero height and a quality of 0 or 101
    are errors, not crashes.
  - `extract.rs`, with test JPEGs made by the new `Encoder` (the existing `jpeg_fixture.rs` has
    only a 16 × 8 image) and written to a temporary file as the existing tests do:
    - a 1000 × 600 JPEG gives a JPEG whose decoded size is 320 × 192;
    - a 200 × 100 JPEG keeps its size;
    - with orientation 6 the result of a 1000 × 600 JPEG decodes as 192 × 320;
    - an even grey JPEG comes out within 8 of the same grey (the sRGB path leaves sRGB as it is).
    No `NoPreview` test: no fixture of a file that `inspect` accepts without a preview exists
    in this crate; T517 tests what is done with `NoPreview`.
  - **One ignored test** (`#[ignore = "needs real camera files: set PW_TESTDATA and run with
    --ignored"]`, as the existing ones): `catalog_thumbnail` of every image in `PW_TESTDATA`
    succeeds or answers `NoPreview`, every result's long edge is at most 320, and every result is
    under 40 kB; it prints the mean size, which the report names (K-Q87: about 10 kB). The
    reviewer runs it by name.
- **Not in this task:** storing the thumbnail (T516) or making it while indexing (T517).
- **Rules:** `AGENTS.md`; no new external dependency; nothing changes for folder tabs' thumbnails.
- **Done when:** `.\tools\check.ps1` is all OK, the ignored test above passes with `PW_TESTDATA`
  set, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (ADR 0030 K6b, chain T515 → T516 → T517 → T518 → T519) |
| 2026-12-11 | Blocked | Cold read: the constants and `tj3Compress8`'s signature taken from the installed `turbojpeg.h`; pitch checked; the buffer freed on failure too; `Send`; the two `Rgb8` types; why a second reduction is needed; test JPEGs made with the encoder; no `NoPreview` fixture (left to T517); an ignored test measures the size on real files; the exports `rawstride` needs (T517, T519) |
| 2026-12-11 | Open | Chain review (T515–T519, one fresh agent, approved by the owner): a failed thumbnails batch must not stop the index (T517, T518); a read error not stored as "none possible" (T517); every read checks the stamp against the image row, against stale rows and reused ids (T516); no trigger tying catalog deletes to the thumbnails file, WAL and a busy timeout, no `quick_check` at start (T516); the fill waits for each batch before the next query (T518); no `Reader` held while idle (T519); the size refreshed with the fill (T519); K-Q88's part for disks not connected noted as K6d's in ADR 0030 |
| 2026-12-11 | Ready for review | Both check.ps1 runs: all steps OK. T515's named test passed on Windows (NT 10.0.26300, Intel Core i7-9700K), with the opt-checked profile. Across all 87 supported images in PW_TESTDATA, every thumbnail was at most 320 pixels on its long edge and under 40 kB. No files returned NoPreview. Arithmetic mean: 15043.6 bytes per thumbnail at quality 80.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 62724c06c67bc89e9864eaecf9a1dff12a0e264f`<br>`Tested state: files e4100bcff89050afcaf91dffbfff6d932fcb3cf1ef7cec33f34afbb44546a6cf`<br>`Tested state: unchanged during the run`<br>`Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state: HEAD 62724c06c67bc89e9864eaecf9a1dff12a0e264f`<br>`Tested state: files e4100bcff89050afcaf91dffbfff6d932fcb3cf1ef7cec33f34afbb44546a6cf`<br>`Tested state: unchanged during the run` |
| 2026-12-11 | Done | Review: the diff matches the task; check.ps1 all OK (4003 passed, no clippy warnings); the ignored real-file test passed by name. Owner decision K-Q105 (ADR 0030): `CATALOG_THUMBNAIL_QUALITY` lowered from 80 to 60 by the reviewer, measured on the 87 images in PW_TESTDATA (80: 15.0 kB, 70: 12.1 kB, 60: 10.3 kB mean); check.ps1 and the ignored test run again at 60, all OK. Extra code review (§8.3, one fresh agent, approved by the owner): nothing to fix; its notes: the doc comment names 320 rather than the constant (kept), the encode failure to `Unreadable` is not reached by a test (`known-limits.md`, Thumbnails), settings set on every call and no ICC profile in the output (by design, K-Q98). Next: T516 |
