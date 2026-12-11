# ADR 0033: Replacing LibRaw (and libjpeg-turbo) with Rust code

- Status: **Y0 done; Y1–Y5 parked by the owner, 2026-12-03** (below); before that **proposed**
  (the owner's idea, 2026-11-30). Nothing is built or installed by
  this ADR. Its first step is a **measurement** (Y0); the rest waits for its result. Only Y0 is
  placed in the plan (§6).
- **Decided by the owner, 2026-12-01** (the rest stays proposed): **Y0 (the measurement) comes**
  after ADR 0032 H0 and before ADR 0029 P1 (step plan, order 6b). `rawler` may be added to a tool
  under `tools/` for Y0, **if** its licence and those of every crate it brings are checked and
  compatible (Q-R10); not to the shipped crates.
- **Added at the owner's request, 2026-12-02** (proposals, not decided): security as a reason
  (§1), Q-R14 (limits, panics and fuzzing) and Q-R15 (which cameras RawStride promises).
- **Corrected by the reviewer, 2026-12-02, at the owner's request:** Q-R10's licence check comes
  before Y0's tool, as the owner's decision of 2026-12-01 says (it said "before Y1"); the reference
  to ADR 0002 for LibRaw's licence is §2 point 2 (it said "§2.4").
- **Decided by the owner, 2026-12-02 (Q-R10, after T405):** `rawler` 0.8.0 (LGPL-2.1-only), with
  no features, and the crates it brings may be added to Y0's tool under `tools/`: the 54 new crate
  versions listed in `docs/analyses/2026-12-02-rawler-dependencies.md` ("Follow-up", point 7),
  `chrono`'s "unmaintained" warning (RUSTSEC-2026-0543) and the five new build scripts included.
  Not to the shipped crates; that is decided again at Y1.
- **Decided by the owner, 2026-12-02 (Y0's measurement, at T406's cold read):** (1) half size and
  region in `rawler` are measured as the cost of the demosaic step only (the 2×2 superpixel and
  PPG on a region, Bayer), marked as such, since `RawDevelop` offers neither and the colour step
  would be RawStride's own code; (2) X-Trans: the full development with `rawler`'s own bilinear
  demosaic, plus the time of the Markesteijn demosaic step alone (no image); a full Markesteijn
  development is left to T407 or Y3 (Q-R5); (3) the comparison is made both on the images as they
  come and after both tone curves are undone (linear), so a curve difference is told apart from
  colour and levels (Q-R11); (4) the stop is measured in Y0 as the time between the points where
  a stop could be checked (after the read, the unpack, the demosaic, the colour step) (Q-R8).
- **Decided by the owner, 2026-12-02 (at T406's review):** `Cargo.lock` may also hold the six
  crate versions cargo adds beyond Q-R10's list, none of them built on Windows (MIT OR
  Apache-2.0): `addr2line` 0.27.1, `gimli` 0.34.0 and `object` 0.40.0 (through `backtrace`),
  `iana-time-zone` 0.1.65, `iana-time-zone-haiku` 0.1.2 and `android_system_properties` 0.1.6
  (through `chrono`); and the lock's new resolution drops `libloading` 0.7.4 and `winapi` 0.3.9
  with its two `-gnu` crates (Linux only: `dlib` now uses the `libloading` 0.8.9 already locked).
  No separate workspace for the tool.
- **Decided by the owner, 2026-12-02 (at T407's cold read):** the camera matrices (Q-R11) are not
  measured in Y0 (neither tool gives them); they are a gap for Y3, with a full Markesteijn
  development (Q-R5).
- **Decided by the owner, 2026-12-03 (at T407's review):** the owner's current cameras, the
  ones Y0 times with three files each, are the Sony A1 (ILCE-1), the Xiaomi 17 Ultra and the
  Panasonic DMC-GM1. The Sony A7R IVA (ILCE-7RM4A) is not one of them; its file `TN100423.ARW`
  stays in Y0 as Q-R2's baseline (ADR 0006).
- **The owner's look at Y0's images, 2026-12-03 (Q-R3, at T407's review):** of the 15
  side-by-side crops (`rawler` left, LibRaw right; T407, `images\png\`), three look wrong on
  `rawler`'s side: the X-T30 RAF `_DSF4243` is blurred (`rawler`'s bilinear X-Trans demosaic),
  and the converted Canon DNGs `TN_081221_6249` (EOS 30D) and `TN_090805_0298` (EOS-1Ds Mark III)
  have a pink haze (the colour cast T407 measured). The other twelve, the brighter CR3 and the
  files marked by the PSNR rule alone among them, show no fault to the owner's eye.
- **Added by the reviewer, 2026-12-03, at the owner's request:** Y0's findings
  (`docs/analyses/2026-12-03-raw-engines.md`, T407, "Follow-up" point 2) in §1, §2 and Q-R2,
  Q-R4, Q-R5, Q-R7, Q-R8, Q-R11, Q-R14 and Q-R15, each marked "Y0 found (2026-12-03)". They are
  measurements, not decisions.
- **Decided by the owner, 2026-12-03 (after Y0): Y1–Y5 are parked; LibRaw and libjpeg-turbo
  stay.** Y0 is done and its analysis kept. Removing LibRaw (Y5) is not reachable on Y0's figures
  (30 of 114 camera variants pass; X-Trans blurred, wrong pictures without a refusal, about twice
  the memory, the matrices not measured), and a Linux build does not need it (LibRaw builds there).
  Y1 and Y2 alone are not done: the gain is small, the Rust unpack does not find the short D850
  file, and Y2 would come after ADR 0032 H8 anyway (§5). Y4 (the JPEG decoder, Q-R9) and Q-R3's
  wrong-picture rule are parked with them; Q-R15's support list is not needed while LibRaw stays
  (T407's draft is kept in its analysis). The backlog item on LibRaw's levels in
  `tools/raw-engine-bench` stays for Y3. **Opened again** if a Linux build with LibRaw proves hard,
  if `rawler` improves (levels, X-Trans, limits on a file's sizes), or if LibRaw has a serious
  security fault. The check of LibRaw and libjpeg-turbo for security fixes before each release
  (`distribution.md`) stays.
- Date: 2026-11-30
- Related:
  - ADR 0001 (technology stack: LibRaw through vcpkg) and ADR 0002 §2 point 2 (LibRaw under LGPL-2.1,
    linked statically): both would change in part;
  - ADR 0006 (the RAW rendering pipeline): the decode, the region render, the stop, the memory
    figures; `docs/analyses/2026-11-04-m2-libraw-decode.md`;
  - ADR 0008 (image presentation): the JPEG decoders, zune-jpeg against libjpeg-turbo (§P0 and
    the matrix of 2026-11-05);
  - ADR 0016 (colour management) and ADR 0027 (display adjustments): they use what the decoder
    delivers (white balance, statistics, exposure);
  - `pw-imagecheck` (ADR 0007 §9.3 point 4): the DNG image check unpacks the RAW data with LibRaw;
  - `docs/libraw-build.md` (the build: vcpkg, OpenMP, `vcomp140.dll`);
  - ADR 0032 (replacing ExifTool) and ADR 0034 (platforms and the interface): the reasons beyond
    this ADR, Linux (an Android version is a backlog item);
  - `requirements-image-viewer.md` (V1–V8): the speed and memory targets any new decoder must keep.

## 1. Context

- `pw-libraw` (a C++ shim and a safe Rust API) decodes RAW files for the full-size preview, the
  region render (a zoomed part), the half-size render, statistics and white balance. LibRaw is
  built through vcpkg with OpenMP, and linked statically (LGPL-2.1, ADR 0002).
- `pw-libjpeg` wraps libjpeg-turbo for JPEG; zune-jpeg was measured to be 15–20 % slower and
  single-threaded (ADR 0008).
- `pw-imagecheck` uses LibRaw to prove that a DNG written by the safe write still unpacks (96–99 %
  of that check's time, ADR 0007 §9.7).
- **The owner's reasons (2026-11-30):** a pure Rust program is easier to build for Windows, Linux
  and a possible Android version (no vcpkg, MSVC runtime DLLs or C++ shim), and a Rust decoder might be faster. Both
  must be **measured**, not assumed: LibRaw is highly optimised C++ and uses all cores through
  OpenMP.
- **Security (added 2026-12-02, at the owner's request):** RawStride opens files from memory cards
  and folders, which it cannot trust (`.github/SECURITY.md`). LibRaw (C++) and libjpeg-turbo (C)
  parse those files inside RawStride's own process, and LibRaw has had many published
  vulnerabilities. A decoder in safe Rust removes that class of fault (memory errors); it does not
  by itself remove hangs, panics or a file that asks for too much memory (Q-R14).
- **What LibRaw does that a decoder crate may not:** besides unpacking the RAW data it
  **demosaics** (PPG; X-Trans needs its own algorithm), applies the white balance and the camera
  matrices, and reports damaged files. **Y0 found (2026-12-03):** on X-Trans LibRaw runs its own
  algorithm, Markesteijn's demosaic, with 1 pass under RawStride's PPG setting (the view) and
  3 passes under AHD (the export); from LibRaw 0.22.3's source, its documentation does not say.
  A Rust "raw decoder" such as `rawler` (LGPL-2.1, from the
  DNGLab project) is first of all a decoder of the RAW data and its metadata; its demosaic and
  development steps, if any, are less proven. RawStride's own demosaic would be new code.
- **Where the culling work happens:** import and culling use the **embedded JPEG** of the RAW
  file, not LibRaw (ADR 0003). A possible Android version (backlog) would also need only that.
  LibRaw matters for the full-size preview, the zoom, the histogram and the marks, and
  for the DNG check.

## 2. The proposal

1. **Measure first (Y0).** Compare the decoders on the owner's files, with the build that exists
   (`tools/raw-decode-bench`): time per image on one thread and on all threads, peak memory, the
   quality of the result (a pixel difference against LibRaw's, and the owner's eye), and which of
   the owner's cameras are supported at all. Nothing else is decided before this result.
   (Y0 used `tools/raw-engine-bench`, T406, and `raw-decode-bench` only for LibRaw's unpack
   baseline.)
2. **A seam.** The RAW engine behind one trait (decode, region, half-size, statistics, stop,
   damage), so that LibRaw and a Rust engine can run side by side and be compared by tests.
3. **Replace by use:** the DNG check and the damage detection first (they need unpacking, not
   demosaicing), then the previews if Y0 shows the result is as good.
4. **Remove LibRaw** from `vcpkg.json`, the packages and the notices when the Rust engine has been
   hand-checked on every camera of the owner, and one release has run with both.

## 3. Steps (proposed)

| # | Step | Result |
|---|---|---|
| Y0 | The measurement on the owner's files (§2.1) | An analysis document; no decision |
| Y1 | A trait around the RAW engine and the check | Same behaviour |
| Y2 | The DNG image check and the damage detection with the Rust unpack | `pw-imagecheck` without LibRaw's unpack |
| Y3 | Demosaic, white balance and matrices in Rust, per sensor type (Bayer, X-Trans) | Only if Y0 allows |
| Y4 | The JPEG decoder: the same measurement for zune-jpeg against libjpeg-turbo. **Also the encoder (owner, 2026-12-11):** since T515 (ADR 0030 K6b) libjpeg-turbo also encodes the catalog's thumbnails (`Encoder` in `rawstride-libjpeg`, used only by `catalog_thumbnail`); zune-jpeg only decodes, so removing libjpeg-turbo needs a replacement for the encoder too. The stored thumbnails are ordinary JPEGs and are kept | One decision |
| Y5 | A period with both, then LibRaw (and libjpeg-turbo, if chosen) removed | No vcpkg, no OpenMP DLL |

## 4. Questions

| # | Question | Proposal |
|---|---|---|
| Q-R1 | **What is the goal?** Speed, a simpler build, Linux, or all three? | The owner's list (§1); the measurement tells which is reachable. A simpler build is worth some loss only if V1–V8 still hold |
| Q-R2 | **The acceptance of Y0:** which numbers decide? | The targets of `requirements-image-viewer.md` (V1–V8) and the measured baseline of LibRaw (ADR 0006: unpack about 0.32 s, a tile about 0.06 s, 170–280 MB while a tile or a half-size image is processed); a Rust engine must be **no slower and no larger**, or the owner accepts the difference with the figures in front of them. **Y0 found (2026-12-03):** LibRaw's unpack is now about 0.28 s (A7R IVA) and 0.23 s (A1); the 170–280 MB are LibRaw's working memory above a kept session, while Y0's tool measures whole processes, so a comparison names which of the two it uses |
| Q-R3 | **Quality:** how is "the same picture" judged? | A numeric difference of the demosaiced image against LibRaw's per camera, then the owner's own look at a few files (sharp edges, X-Trans colour, noise); the owner's judgement decides. **Y0 found (2026-12-03):** T407's rule for a wrong picture (a `mean_ratio_*` outside 0.85–1.15, or PSNR more than 10 dB below LibRaw's PPG/AHD pair) marks 105 of 361 files on PSNR alone, with level and colour ratios no different from the files judged ok and no fault to the owner's eye; the PPG/AHD pair measures only a demosaic difference. **Open, for Y3's acceptance:** T407 proposes judging the picture after matching the levels (or against `rawler`'s own PPG pair, `rawler-full/libraw-full-ppg`) and keeping the ratio band for colour (analysis, "Follow-up" point 3); not decided |
| Q-R4 | **Cameras:** which must work? | Every camera in the owner's test data (Sony, Panasonic, Fujifilm incl. X-Trans, Ricoh DNG, Olympus/OM, Canon, Xiaomi DNG as in ADR 0008). A camera a crate does not know is a refusal with a clear text, never a wrong picture; a fallback to LibRaw during the trial period. **Y0 found (2026-12-03):** `rawler` gives wrong pictures **without refusing** (the old Canon converted DNGs a colour cast, the Sony lossless M and S files a wrong size, CR3 and others brighter), so the refusal must be RawStride's own, from the support list checked before decoding (Q-R15), not `rawler`'s |
| Q-R5 | **Whose demosaic?** | Y0 says what `rawler` offers. If it is not enough, a demosaic of our own is a separate ADR with its own measurement; **X-Trans** is the hard case (the owner's Fujifilm files). **T405 found (2026-12-02):** `rawler`'s development has PPG for Bayer (no AHD) and bilinear for X-Trans; a Markesteijn demosaic exists but the development does not call it. **Y0 found (2026-12-03):** the bilinear X-Trans image is visibly blurred (the owner's look, header); the Markesteijn step alone with 3 passes takes about as long as LibRaw's whole 3-pass development (X-T30, all threads: 2.6 s against 3.1 s), a full development is not measured (Y3) |
| Q-R6 | **Damage detection** (ADR 0006 §"damaged files": cut data, corrupt data) | The same tests (`pw-imagecheck`'s damaged copies) must pass with the Rust unpack before it replaces LibRaw's. Edge: other kinds of damage (a wrong tile offset) that the earlier measurement did not cover (ADR 0007 §9.7) |
| Q-R7 | **Threads:** OpenMP is replaced by what? | `rayon` or own threads; measured in Y0 (ADR 0006's four-decoders finding must still hold). **T405 found (2026-12-02):** `rawler` uses `rayon`'s global pool and sets no thread count; the caller sets it (`RAYON_NUM_THREADS` or its own pool). **Y0 found (2026-12-03):** `rawler`'s unpack is multithreaded for many formats (CPU-to-wall up to 5.6), LibRaw's single-threaded except for CR3, Fujifilm compressed and newer RW2; a `rawler` development uses 2.6–4.5 of 8 cores. Several decodes at once were not measured |
| Q-R8 | **Stop:** the RAW call that can be stopped (ADR 0027 W5, T327) | A Rust engine can be stopped between rows or tiles; checked in Y0 against the 220–350 ms of LibRaw's stop. **T405 found (2026-12-02):** `rawler` 0.8.0 has no stop; a call runs to its end, so a stop is possible only between its calls or in changed code. **Y0 found (2026-12-03):** the longest time between two such points in a full development, with all threads, is 90 ms (Xiaomi 17 Ultra), 117–122 ms (Panasonic DMC-GM1) and 350 ms (Sony A1) on the owner's current cameras, 423 ms on the A7R IVA baseline file, 453 ms on the Fujifilm X-H2 and 678 ms on a 100 Mpix file; with one thread 0.42–0.55 s (Xiaomi, GM1), 1.6–2.0 s (A1, A7R IVA) and 3.2 s (100 Mpix). A stop between calls meets LibRaw's 220–350 ms with all threads on the Xiaomi and the GM1, at its upper end on the A1, and for the unpack alone (57–82 ms) on all three and the A7R IVA |
| Q-R9 | **The JPEG decoder (Y4):** libjpeg-turbo (C, vcpkg, 15–20 % faster, multithreaded) or zune-jpeg (pure Rust, single-threaded)? | Measured again; for Linux (and a possible Android) the pure Rust one removes a native build, for Windows the speed may decide. The two can differ per platform only if the owner accepts that |
| Q-R10 | **Licences:** `rawler` is LGPL-2.1, as LibRaw; is that compatible with `GPL-3.0-or-later` (AGENTS §8)? | Checked before `rawler` is added to Y0's tool (the owner's decision of 2026-12-01; T405), for the crate and every crate it brings, with the owner's approval of each new dependency (AGENTS §3) |
| Q-R11 | **Colour:** ADR 0016's chain starts from LibRaw's output | The camera matrices and white balance of the Rust engine are compared with LibRaw's in Y0; a difference is a colour regression and is shown to the owner. **Y0 found (2026-12-03):** the white balance agrees on every file except the Sony lossless M and S files (`rawler` none); the levels do not: `rawler` is 6–27 % brighter on Sony ARW, Nikon NEF and Canon CR3 (**hypothesis:** LibRaw scales to the format's full scale, `rawler` to the camera's white level). The matrices are not measured (a gap for Y3, header) |
| Q-R12 | **The trial period** (Y5) | One release with both and a switch, as in ADR 0032 Q-E11; its length is the owner's |
| Q-R13 | **Documents:** ADR 0001, ADR 0002 §2 point 2, ADR 0006, `docs/libraw-build.md` and the notices change at each step's Done | Yes, by the reviewer |
| Q-R14 | **A damaged or hostile file** (added 2026-12-02): how does the Rust engine stay robust? | (1) **Limits** checked before any allocation: image width and height, the number of tiles and strips, and the size of a buffer the file asks for, each with a ceiling taken from the largest real file plus a margin; a file over a limit is refused with a clear text. (2) **A panic is caught** where the engine is called (as `pw-libraw`'s stop does today), so one file cannot stop the program, although AGENTS §3 still forbids panic paths. (3) **Fuzzing** (ADR 0032 Q-E10) is decided before Y2, not after it; until then property tests and `pw-imagecheck`'s damaged copies. **T405 found (2026-12-02):** `rawler`'s size check before allocating is commented out (no limit on width × height); a panic is caught only through `rawler::decode`, not in `Decoder::raw_image` or the development; the file is memory-mapped unless the caller reads it into memory first; many panic paths on the file's values. **Y0 found (2026-12-03):** no panic or crash in either engine on 361 files; `rawler`'s full development peaks at 2.8–2.9 GiB on 96–100 Mpix files (LibRaw's AHD 1.2 GiB); one LibRaw timeout (X-Trans AHD, one thread), not reproduced |
| Q-R15 | **Which cameras does RawStride promise?** (added 2026-12-02) With LibRaw almost every camera works untested; with a Rust engine in practice only the tested ones do | A **support list** in the documentation (maker, model, file variant), made from Y0's result; a camera that is not on it is refused with a clear text (Q-R4). The test data before Y0: the owner's files from earlier cameras in `PW_TESTDATA`, a series from the Sony A1 in every RAW compression (uncompressed, lossless L/M/S, compressed) and in APS-C mode, and freely licensed sample files from raw.pixls.us for the formats the owner has none of (Canon CR3, Nikon NEF, compressed RAF, DNG 1.7); none of them in the repository (ADR 0032 Q-E3). **Gathered 2026-12-02** in the folder `RAW-models` of the test data, with a manifest of each file's source: 11 makers, among them Panasonic RW2 version 5 and Pentax PEF and DNG. **A known gap (the owner, 2026-12-02):** no DNG whose RAW data is compressed with JPEG XL (DNG 1.7); the one DNG 1.7 file is a demosaiced Lightroom result. It is skipped for Y0: LibRaw as RawStride builds it is not known to decode such data (unchecked), import and culling use the embedded preview, and a JPEG XL decoder in Rust would be a new dependency. The support list names the gap, and a test file is made when such files are wanted. **Y0 found (2026-12-03):** `rawler` decodes two files LibRaw refuses (a lossy converted DNG; a Nikon D850 NEF one byte short, which `pw-libraw` calls damaged), and both engines refuse the Topaz DeNoise DNGs and Nikon's High Efficiency NEF; the draft support list is in T407's analysis, "Follow-up" point 1 |

## 5. Risks

- **A worse picture or a slower preview** are the risks the owner feels directly; that is why
  Y0 comes first and the old engine stays during the trial.
- **A new camera** is supported by a crate only when its maintainers add it; LibRaw is updated
  often. Y0 notes how active each project is.
- **Memory** of a Rust demosaic must be kept near LibRaw's tile approach (ADR 0006).

- **Two replacements at once** (the reviewer, 2026-12-01; a proposal, not decided): LibRaw's unpack
  in the DNG image check is an independent proof of what the safe write wrote. While ADR 0032
  H6–H8 replace the writer it should stay as it is, so Y2 comes after H8.

## 6. Not decided

**Parked by the owner, 2026-12-03** (header): LibRaw stays; Y1–Y5 are not placed. The points
below apply when the ADR is opened again.

- Whether LibRaw is replaced at all: only Y0 can say. The ADR is useful as a plan even if the
  answer is "only the DNG check", or "not on Windows".
- **Where Y1–Y5 go in the plan:** the owner's decision. Y0 is placed (order 6b) and changes no
  product code; Y1 onward belongs after ADR 0032's H1 or independent of it.
