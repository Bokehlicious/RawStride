# 2026-12-03 – RAW engines: rawler against LibRaw

- Module: pw-libraw, rawler
- Question: Is a Rust RAW engine (`rawler`) as fast, as small and as good as LibRaw on the owner's
  cameras, and for which uses?
- Build: commit `414ea29`, profile `profiling`, both tools built from that commit into the
  project's own `target`: `tools/raw-engine-bench` (binary SHA-256
  `465ce5dc47998bc77c32a7b4ff98be8dcb2bb22ee8380f28b0e133be26b15b23`; `rawler` 0.8.0 with no
  features, LibRaw 0.22.3 through `pw-libraw`) and `tools/raw-decode-bench` (binary SHA-256
  `4969d72674814bebb26fab7282b927bf33069c5ddec8e1eebf9c6e65322fd86f`). Both link the same LibRaw
  0.22.3 from vcpkg, triplet `x64-windows-static-md`, with the `openmp` feature (`vcpkg.json`);
  `rustc` 1.99.1.
- Machine and conditions: Intel Core i7-9700K (8 cores, 8 threads), 32 GB RAM, Windows 11 Home
  (build 26300), power plan "Balanced"; the test data on a SATA SSD (Samsung 850 PRO 512 GB, drive
  D:). Warm file cache (both tools read each file once before it is timed). The agent started
  nothing else heavy during the runs (2026-12-02 21:06 to 2026-12-03 03:05, about 6 hours; the
  agent's estimate beforehand was 10–11 hours). "All threads" is 8.

ADR 0033 Y0, last task of the chain T405 → T406 → T407. Nothing in the repository was changed
except this file and the task's own file. The files, the scripts that drove the runs and made the
tables, and every raw output are under `D:\PhotoWorkflowData\analysis\` (below). Figures in this
document are medians unless said otherwise; ms and MiB.

## Measured / observed

### 1. The files

| Set | Files | Where | Used for |
|---|---|---|---|
| `RAW-models` (first manifest) | 233 | `D:\PhotoWorkflowData\RAW-models\<camera>\…` | support and comparison (point 2); one file per camera and variant timed |
| `RAW-models\raw.pixls.us` (second manifest) | 66 | `D:\PhotoWorkflowData\RAW-models\raw.pixls.us\<maker> - <model>\…`; make, model and variant from the folder and file names | the same; the three Sony ILCE-1 files of this set are not timed (the owner's own ILCE-1 series covers those variants) |
| `RAW` (`PW_TESTDATA`), RAW and DNG files directly in it | 63: 24 ARW (Sony ILCE-1, ILCE-7RM4A), 5 RAF (Fujifilm X-T30, lossless compressed), 25 RW2 (Panasonic DMC-GM1), 4 DNG (Ricoh GR III), 5 `.dng` (Xiaomi 17 Ultra) | `D:\PhotoWorkflowData\RAW\` | the same; make and model read with ExifTool |

- **Measured:** 362 files listed, **361 measured**; 1 skipped as the task says:
  `RAW-models\Sony ILCE-7RM4A\DNG converted (JPEG XL)\TN008613-Enhanced-NR.dng` (DNG 1.7, data
  already demosaiced).
- **Gaps, no file:** a DNG whose RAW data is compressed with JPEG XL (Q-R15); Olympus/OM (Q-R4):
  there is no such file in either folder.
- **Linear DNGs** (sensor `other`): the ProRAW DNG of the iPhone 12 Pro
  (`raw.pixls.us\Apple - iPhone 12 Pro\IMG_1361.DNG`) and the three Deflate DNGs of the Sony
  ILCE-7RM2 (`RAW-models\Sony ILCE-7RM2\DNG converted (deflate)\`, floating-point data) were
  measured; their `rawler-half-step`, `rawler-region-step` and Markesteijn rows are `skipped` (the
  step needs a Bayer or X-Trans sensor). The two Topaz DNGs
  (`RAW-models\Unknown make (third-party DNG)\DNG Topaz DeNoise\`) were measured with
  `--timeout-secs 300`; both engines refused them (point 2). The Sony lossless compressed M and S
  files (ILCE-1 and ILCE-7M4) are also read by `rawler` as a three-component image, so their step
  rows are not Bayer rows either (point 2).
- **Camera and variant** (the groups of points 2–5): make, model and variant are normalised before
  the files are grouped (`normalise_groups.py`, `files-groups.csv`), so that one variant is one
  group whichever folder or manifest it came from: one spelling per maker (Sony, Fujifilm, Nikon,
  Ricoh for `SONY`/`Sony`, `FUJIFILM`/`Fujifilm`, `NIKON CORPORATION`/`Nikon` and `RICOH`,
  `RICOH IMAGING`, `RICOH IMAGING COMPANY, LTD.`), the maker not repeated in the model
  (`Canon EOS 30D` → `EOS 30D`, `NIKON D700` → `D700`), and the first manifest's `<format>: `
  prefix removed from the variant, its technical descriptions written as short names
  (`ARW: SonyRawFileType=Sony Compressed RAW` → `ARW compressed`). The Xiaomi 17 Ultra files
  directly in `RAW\` are the `RAW-models` "rear wide" variant: ExifTool gives both the same model
  (`2512BPNDAG`), focal length (8.7 mm, 23 mm equivalent), size (4096 × 3072), CFA pattern and DNG
  version (1.4.0.0); they are one group. This gives **114 variants** among the 361 measured files.
- **The owner's current cameras** (the owner's decision, ADR 0033 header, 2026-12-03): the Sony
  A1 (ILCE-1), the Xiaomi 17 Ultra and the Panasonic DMC-GM1, each timed with three files from
  `RAW\`. The Sony A7R IVA (ILCE-7RM4A) is not one of them; its file `TN100423.ARW` stays as Q-R2's
  baseline (ADR 0006), and its two other timed files are extra.
- **The timing files** (points 3–7): **124** in 114 variants, one per variant except: Sony A1,
  ARW compressed, `RAW\TN005956.ARW`, `TN005701.ARW`, `TN006331.ARW` (ISO 2500) and one from
  `RAW-models\Sony ILCE-1\` (4 files); Xiaomi 17 Ultra, rear wide, `RAW\IMG_20261026_062851.dng`,
  `…_084628.dng`, `…_091722.dng` and one from `RAW-models\Xiaomi 17 Ultra\` (4 files); Panasonic
  DMC-GM1, `RAW\P1240231.RW2`, `P1240240.RW2` (ISO 800) and `P1240260.RW2` (ISO 1600) (3 files;
  `P1240233.RW2`, the file with red at 1.24, is not among them); Sony A7R IVA, Q-R2's baseline
  `RAW\TN100423.ARW` and the extra `TN100424.ARW`, `TN100433.ARW` (3 files). The owner's other
  cameras in `RAW\` have one timed file each (`_DSF4243.RAF`, `TN002512.DNG`). Q-R2's baseline files
  `TN100423.ARW` (A7R IVA) and `TN005956.ARW` (A1) and point 5's `TN005701.ARW` are among them. The
  list is `D:\PhotoWorkflowData\analysis\t407-20261202\timing-files.txt` and, for the two GM1 files
  timed on 2026-12-03 after the owner's decision (`add_gm1.py`, the same `run.ps1 -Reps 3` and
  `raw-decode-bench` calls), `timing-files-added.txt`; every file with its make, model and variant
  is in `files-groups.csv` beside them.
- **Three timing files were copied** before they were timed: `run.ps1` splits `-Files` on commas,
  and the folders `ARW lossless compressed (APS-C, M)`, `ARW lossless compressed (APS-C, S)` and
  `DNG in-camera (rear wide, 8192x6144)` hold a comma. The three files
  (`_TN06645.ARW`, `_TN06646.ARW`, `IMG_20261016_082941.dng`) were copied unchanged to
  `D:\PhotoWorkflowData\analysis\t407-20261202\timing-copies\` and timed from there; the support run
  called the tool directly and read them in place. No tool was changed.

### 2. Support

Every file, `measure --reps 1` (both thread counts) and `compare`, called directly. Per file the
verdict follows the task's rule: **wrong size** when `rawler-full`'s and `libraw-full-ahd`'s sizes
differ by more than 32 pixels or `compare` gives `offset_at_edge` = `yes`; **wrong picture** when, in
`linear` mode against `libraw-full-ahd`, a `mean_ratio_*` is outside 0.85–1.15 or `psnr_db` is more
than 10 dB below the same file's `libraw-full-ppg/libraw-full-ahd` row.

| Result per file (361) | Files |
|---|---|
| `rawler` ok, size and picture within the rule | **202** |
| `rawler` ok, **wrong picture** | 132 (of them **105 by the PSNR rule alone**, every `mean_ratio_*` inside 0.85–1.15) |
| `rawler` ok, **wrong size** | 21 |
| `rawler` refused | 4 |
| `rawler` ok, LibRaw refused (not compared) | 2 |
| `panic`, `crash` | 0 (both engines, every configuration) |
| `timeout` | 1, LibRaw (point 7) |

**What each engine refused:**

| File | `rawler` | LibRaw (`pw-libraw`) |
|---|---|---|
| Topaz DeNoise DNG ×2 (third-party, 361 MB) | `refused`: "TODO: Unsupported DNG compression" | `refused`: "open: Unsupported file format or not RAW file" |
| Nikon Z 9, NEF High Efficiency and High Efficiency ★ | `refused`: "NEF compression Some(HighEfficency) is not supported" (and `…Star`) | `refused`: "unpack: Unsupported file format or not RAW file" |
| Canon EOS 5D Mark III, converted DNG, lossy (`5G4A9394-compressed-lossy.DNG`) | ok | `refused`: "open: Unsupported file format or not RAW file" |
| Nikon D850, NEF 14-bit compressed | ok | `refused`: "damaged: RAW data incomplete, 1 bytes missing" (`pw-libraw`'s counting stream, ADR 0006 "Error handling") |

**Why files were marked** (a file can have more than one reason):

| Cause seen | Files | Cameras, variants | Looked at (`save`) |
|---|---|---|---|
| Strong colour cast: `mean_ratio` up to 2–5 (39 in one blue channel), PSNR 15–25 dB | 20 | Canon EOS 30D, EOS 350D DIGITAL, EOS-1Ds Mark III converted DNGs (all 19), one EOS 5D Mark II converted DNG (red 1.31) | `TN_081221_6249.dng` (30D), `TN_090805_0298.dng` (1Ds Mark III): `rawler`'s image is magenta-red with lifted blacks, LibRaw's is neutral. **Inference:** `rawler` reports black level 0 for all of them; the black level (or a linearisation) these converted DNGs carry is not applied (T405 point 5 names the open issue on `BlackLevelDeltaH/V`) |
| All three channels brighter by about the same factor, 1.13–1.37 | 21 | Canon CR3 (EOS R5, R6, 90D, all 14), Sony lossless compressed M and S (ILCE-1 ×3, ILCE-7M4 ×3), one EOS 5D Mark III CR2; besides them one Panasonic DMC-GM1 file (`P1240233.RW2`) with red alone at 1.24 | `Canon_EOS_R5_RAW_ISO_100_nocrop_nodual.CR3`: the same picture, `rawler`'s brighter; `TN_170219_3210.CR2`: the same picture, `rawler` brighter, and its specular highlight white where LibRaw's is pink. See point 5 for the white levels |
| Size: the Sony lossless M and S files | 6 | ILCE-1 (M, S, APS-C S), ILCE-7M4 (M, S; full frame and APS-C) | `_TN06630.ARW`: `rawler` 5632 × 4096 against LibRaw 5628 × 3756, `rawler_wb` 1 1 1 (no white balance), black 1024; the picture is similar but brighter. **Inference:** `rawler` reads these files (three components per pixel, the `decode_ljpeg` path T405 named) with a wrong height or crop |
| Size: another crop or active area | 15 | Canon EOS R5/R6 crop files, Sony ILCE-7M4 APS-C uncompressed/compressed/M (44–72 px wider), Panasonic DC-S1R, Pentax 645Z PEF, Canon 350D/30D DNGs and one G12 DNG (offset at the edge) | `IMGP2837.PEF`, `P1000077.RW2`: the same scene, shifted more than the ±16 px the comparison searches; no defect seen. **Inference:** a crop or active-area difference (`rawler-full` applies the active area, not the default crop), so the comparison numbers of these files are not to be trusted (`offset_at_edge`) |
| PSNR alone (more than 10 dB below the PPG/AHD row) | 105 | every maker: Sony ARW (A1 compressed 6 of 21, A7R IVA 3 of 5, 7RM3 4 of 5, …), Nikon NEF, Fujifilm (every RAF and X-T1 DNG), Xiaomi tele, Ricoh, Panasonic, Pentax PEF | `TN100423.ARW` (A7R IVA), `TN006331.ARW` (A1, ISO 2500), `_DSF4243.RAF`, `Fuji-X-H2-Lossless-Compressed-Raw.RAF`, `TN_160908_2093.CR2`: no defect seen beyond brightness and, on the RAFs, `rawler`'s softer bilinear X-Trans demosaic. **Inference:** the rule's reference (LibRaw PPG against AHD, 38–64 dB, 100 dB for a linear DNG that is not demosaiced) measures only a demosaic difference, while `rawler` against LibRaw also differs in levels and demosaic; the 105 files' linear mean ratio (mean of R, G, B) has a median of 1.013 (0.893–1.088), the same as the 202 files judged ok (median 1.006, 0.887–1.091) |

**Per camera and variant** (114 variants): **30 supported** (every file within the rule),
**25 partly**, **59 not supported**. The draft support list is under "Follow-up", point 1;
the table per variant with every reason is
`D:\PhotoWorkflowData\analysis\t407-20261202\report\support-groups.md`, per file
`report\support-files.md`.

### 3. Speed

Per camera and variant: the **median of the files' medians** (each file the median of 3 runs;
for a variant with one file, that file's median). "1" is one thread, "all" 8 threads. Unpack:
`rawler-unpack`'s `wall_ms` (the read into memory and `rawler::decode`) against
`raw-decode-bench single`'s `unpack_only` `total_ms` (LibRaw's baseline, run once with
`OMP_NUM_THREADS=1` and once without; `D:\…\t407-20261202\decode\`). `raw-engine-bench`'s own
LibRaw `unpack_ms` (`Session::open`, the product's figure) is in `report\speed-unpack.md`; it is
within 2–7 % of `unpack_only` on every file (A7R IVA 307 against 288 ms, A1 253 against 233 ms).

**Q-R2's baseline files:**

| | A7R IVA `TN100423.ARW` 1 / all | A1 `TN005956.ARW` 1 / all |
|---|---|---|
| `rawler-unpack` `wall_ms` (read 18 ms + `rawler::decode`) | 282 / **101** (cpu/wall 2.17) | 241 / **94** (3.34) |
| LibRaw `unpack_only` (`raw-decode-bench`) | 284 / 283 (1.00) | 232 / 236 (1.01) |
| LibRaw `Session::open` (`raw-engine-bench`) | 305 / 306 | 252 / 250 |
| `rawler-full` (PPG, colour, 8 bits) | 4 608 / **1 367** (3.93) | 3 924 / **1 150** (3.90) |
| `libraw-full-ppg` | 2 263 / 1 324 (3.14) | 1 847 / 1 084 (3.42) |
| `libraw-full-ahd` | 6 393 / 2 027 (4.15) | 5 282 / 1 733 (4.17) |
| `rawler-half-step` `develop_ms`, **demosaic only, no colour step** | 166 / 97 | 136 / 79 |
| `libraw-half` `develop_ms` | 480 / 261 | 391 / 220 |
| `rawler-region-step` `develop_ms` (2560 × 1440, PPG), **demosaic only, no colour step** | 112 / 20 | 113 / 20 |
| `libraw-region` `develop_ms` (2560 × 1440, PPG, margin 16) | 127 / 69 | 124 / 69 |

**Set against Q-R2's baseline (ADR 0006 §4):** LibRaw's unpack is now 0.28 s (A7R IVA) and
0.23 s (A1), against ADR 0006's "about 0.32 s"; OpenMP does not speed it up (cpu/wall 1.0), as
the 2026-11-04 analysis found. `rawler`'s unpack is as fast on one thread and **2.8× (A7R IVA) and
2.5× (A1) faster with all threads**. ADR 0006's "a tile about 0.06 s" is a 1024 × 1024 **AHD**
tile after one unpack; the tool's region is **2560 × 1440 (3.5× the pixels) with PPG**, after the
open. LibRaw's region takes 69 ms with all threads; `rawler`'s PPG step on the same size takes
20 ms, but **without** the colour step (white balance, matrix, curve), which would be RawStride's
own code (ADR 0033 header, decision (1)). **V3 and V7** (≤ 30 ms after the zoom command): neither
engine renders a region from the file within 30 ms (unpack alone is 94–306 ms); a region after a
kept unpack is 69 ms in LibRaw and 20 ms plus a colour step in `rawler`.

**Every Bayer and linear variant** (unpack and full image; median of the files' medians):

| Camera, variant | Sensor | unpack rawler 1 / all | LibRaw unpack_only 1 / all | rawler-full 1 / all | libraw-full-ahd 1 / all | libraw-full-ppg 1 / all | cpu/wall all: rawler-full, ahd, ppg |
|---|---|---|---|---|---|---|---|
| Topaz (unknown make), DNG (camera), uncompressed | ? | – / – | – / – | – / – | – / – | – / – | –, –, – |
| iPhone 12 Pro, DNG from the phone (ProRAW) | ? | 400 / 108 | 660 / 657 | 984 / 368 | 863 / 864 | 864 / 866 | 3.10, 0.99, 0.99 |
| EOS 30D, conv. DNG | Bayer | 138 / 67 | 173 / 171 | 754 / 247 | 1 011 / 467 | 452 / 322 | 3.67, 4.32, 4.02 |
| EOS 30D, conv. DNG, lossy JPEG previews | Bayer | 143 / 66 | 174 / 171 | 756 / 245 | 1 008 / 463 | 451 / 324 | 3.19, 4.36, 4.05 |
| EOS 350D DIGITAL, conv. DNG | Bayer | 140 / 66 | 172 / 171 | 731 / 240 | 967 / 454 | 433 / 313 | 3.58, 4.20, 4.14 |
| EOS 5D Mark II, conv. DNG | Bayer | 305 / 106 | 444 / 445 | 1 833 / 557 | 2 587 / 1 034 | 1 152 / 825 | 4.04, 4.09, 3.16 |
| EOS 5D Mark II, conv. DNG, lossy JPEG previews | Bayer | 301 / 106 | 451 / 447 | 1 793 / 552 | 2 616 / 1 044 | 1 153 / 827 | 4.28, 4.10, 3.23 |
| EOS 5D Mark III, CR2 | Bayer | 218 / 219 | 572 / 573 | 1 880 / 699 | 2 810 / 1 183 | 1 306 / 972 | 3.04, 3.66, 2.99 |
| EOS 5D Mark III, conv. DNG, lossless | Bayer | 339 / 114 | 490 / 485 | 1 988 / 596 | 2 752 / 1 102 | 1 231 / 890 | 3.91, 3.98, 3.07 |
| EOS 5D Mark III, conv. DNG, lossy | ? | 201 / 76 | – / – | 1 306 / 553 | – / – | – / – | 2.74, –, – |
| EOS 5D Mark III, conv. DNG, lossy JPEG previews | Bayer | 344 / 117 | 494 / 493 | 1 981 / 604 | 2 793 / 1 142 | 1 263 / 929 | 3.64, 3.87, 3.11 |
| EOS 5D Mark III, conv. DNG, uncompressed | Bayer | 64 / 60 | 75 / 75 | 1 716 / 536 | 2 326 / 677 | 801 / 463 | 3.76, 5.68, 5.16 |
| EOS 7D, conv. DNG | Bayer | 302 / 102 | 403 / 409 | 1 575 / 482 | 2 177 / 927 | 997 / 732 | 3.66, 3.96, 3.38 |
| EOS 7D, conv. DNG, lossy JPEG previews | Bayer | 274 / 99 | 380 / 382 | 1 578 / 483 | 2 188 / 906 | 976 / 713 | 4.14, 4.02, 3.35 |
| EOS 7D Mark II, CR2 | Bayer | 207 / 204 | 511 / 507 | 1 719 / 636 | 2 521 / 1 076 | 1 174 / 866 | 3.46, 3.81, 3.14 |
| EOS 7D Mark II, conv. DNG, lossy JPEG previews | Bayer | 288 / 104 | 413 / 419 | 1 790 / 535 | 2 423 / 983 | 1 083 / 780 | 4.24, 4.00, 3.39 |
| EOS 90D, CR3 RAW | Bayer | 831 / 237 | 348 / 97 | 3 213 / 927 | 3 558 / 1 170 | 1 395 / 643 | 4.15, 4.93, 5.32 |
| EOS 90D, CR3 cRAW | Bayer | 791 / 227 | 349 / 100 | 3 176 / 913 | 3 574 / 1 170 | 1 392 / 645 | 3.97, 4.89, 5.38 |
| EOS R5, CR3 RAW, crop | Bayer | 486 / 199 | 194 / 50 | 1 766 / 578 | 1 915 / 538 | 748 / 344 | 3.57, 6.62, 6.73 |
| EOS R5, CR3 RAW, crop, dual pixel | Bayer | 486 / 204 | 196 / 52 | 1 775 / 576 | 1 921 / 534 | 746 / 344 | 3.50, 6.64, 6.64 |
| EOS R5, CR3 RAW, full frame | Bayer | 1 119 / 673 | 491 / 123 | 4 391 / 1 610 | 4 986 / 1 490 | 2 049 / 873 | 3.23, 4.80, 4.69 |
| EOS R5, CR3 RAW, full frame, dual pixel | Bayer | 1 130 / 686 | 488 / 124 | 4 413 / 1 631 | 4 980 / 1 484 | 2 044 / 879 | 3.13, 4.83, 4.67 |
| EOS R5, CR3 cRAW, crop | Bayer | 426 / 190 | 188 / 56 | 1 712 / 558 | 1 912 / 540 | 742 / 348 | 3.50, 6.68, 6.90 |
| EOS R5, CR3 cRAW, crop, dual pixel | Bayer | 430 / 192 | 194 / 56 | 1 709 / 562 | 1 904 / 543 | 744 / 349 | 3.53, 6.71, 6.86 |
| EOS R5, CR3 cRAW, full frame | Bayer | 1 000 / 524 | 481 / 138 | 4 270 / 1 478 | 4 959 / 1 498 | 2 037 / 894 | 3.34, 4.81, 4.63 |
| EOS R5, CR3 cRAW, full frame, dual pixel | Bayer | 987 / 535 | 483 / 137 | 4 251 / 1 475 | 4 963 / 1 496 | 2 044 / 897 | 3.37, 4.73, 4.62 |
| EOS R6, CR3 RAW, crop | Bayer | 262 / 129 | 91 / 23 | 832 / 298 | 868 / 292 | 340 / 156 | 2.94, 6.37, 7.33 |
| EOS R6, CR3 RAW, full frame | Bayer | 524 / 216 | 217 / 56 | 2 001 / 640 | 2 212 / 598 | 865 / 397 | 3.66, 6.59, 6.30 |
| EOS R6, CR3 cRAW, crop | Bayer | 243 / 125 | 94 / 27 | 817 / 294 | 865 / 295 | 342 / 160 | 2.82, 6.88, 7.82 |
| EOS R6, CR3 cRAW, full frame | Bayer | 503 / 211 | 230 / 65 | 1 974 / 638 | 2 220 / 610 | 867 / 407 | 3.50, 6.63, 6.38 |
| EOS-1D X Mark II, conv. DNG, lossy JPEG previews | Bayer | 300 / 106 | 428 / 432 | 1 805 / 536 | 2 461 / 1 000 | 1 098 / 794 | 3.91, 4.03, 3.35 |
| EOS-1Ds Mark III, conv. DNG | Bayer | 307 / 107 | 446 / 449 | 1 868 / 562 | 2 599 / 1 045 | 1 156 / 829 | 3.87, 4.01, 3.24 |
| PowerShot G12, conv. DNG | Bayer | 165 / 73 | 211 / 212 | 902 / 289 | 1 224 / 539 | 552 / 396 | 4.53, 4.38, 4.02 |
| PowerShot G12, conv. DNG, lossy JPEG previews | Bayer | 168 / 73 | 210 / 207 | 909 / 293 | 1 213 / 534 | 546 / 393 | 3.84, 4.33, 4.05 |
| FC300X, DNG (camera) | Bayer | 52 / 49 | 38 / 38 | 945 / 304 | 1 247 / 404 | 431 / 250 | 3.49, 6.00, 6.56 |
| FC330, DNG (camera) | Bayer | 52 / 50 | 38 / 38 | 935 / 305 | 1 241 / 402 | 428 / 248 | 4.50, 6.11, 6.49 |
| FinePix X100, conv. DNG | Bayer | 192 / 81 | 252 / 250 | 1 102 / 344 | 1 477 / 643 | 662 / 473 | 4.17, 4.25, 4.00 |
| LYA-L29, DNG (camera), uncompressed | Bayer | 81 / 72 | 133 / 133 | 3 007 / 912 | 4 036 / 1 342 | 1 403 / 817 | 3.87, 4.42, 3.81 |
| D700, conv. DNG | Bayer | 185 / 81 | 250 / 247 | 1 088 / 341 | 1 481 / 634 | 664 / 467 | 3.57, 4.26, 3.81 |
| D850, NEF 12-bit compressed | Bayer | 275 / 274 | 805 / 808 | 3 607 / 1 236 | 5 369 / 2 182 | 2 315 / 1 558 | 3.30, 3.34, 2.60 |
| D850, NEF 12-bit lossless | Bayer | 282 / 283 | 817 / 812 | 3 618 / 1 238 | 5 355 / 2 179 | 2 274 / 1 566 | 3.52, 3.31, 2.55 |
| D850, NEF 12-bit uncompressed | Bayer | 103 / 88 | 274 / 277 | 3 441 / 1 046 | 4 832 / 1 650 | 1 737 / 1 029 | 3.92, 4.06, 3.42 |
| D850, NEF 14-bit compressed | Bayer | 292 / 294 | – / – | 3 623 / 1 245 | – / – | – / – | 3.28, –, – |
| D850, NEF 14-bit lossless | Bayer | 294 / 293 | 829 / 832 | 3 628 / 1 250 | 5 352 / 2 176 | 2 276 / 1 567 | 3.34, 3.33, 2.59 |
| D850, NEF 14-bit uncompressed | Bayer | 107 / 100 | 27 / 27 | 3 442 / 1 059 | 4 587 / 1 408 | 1 508 / 799 | 3.73, 4.60, 4.09 |
| D850, NEF medium | Bayer | 216 / 216 | 600 / 597 | 2 648 / 918 | 3 897 / 1 668 | 1 645 / 1 137 | 3.49, 3.38, 2.91 |
| D850, NEF small | Bayer | 174 / 174 | 455 / 454 | 2 048 / 714 | 2 973 / 1 133 | 1 261 / 878 | 3.24, 4.09, 3.26 |
| Z 6, NEF | Bayer | 81 / 70 | 34 / 34 | 1 866 / 581 | 2 463 / 668 | 823 / 448 | 3.77, 6.06, 5.59 |
| Z 9, NEF 14-bit lossless | Bayer | 319 / 320 | 841 / 842 | 3 594 / 1 261 | 5 312 / 2 182 | 2 286 / 1 627 | 3.21, 3.28, 2.53 |
| Z 9, NEF High Efficiency | ? | – / – | – / – | – / – | – / – | – / – | –, –, – |
| Z 9, NEF High Efficiency star | ? | – / – | – / – | – / – | – / – | – / – | –, –, – |
| Lumia 1020, DNG (camera), uncompressed | Bayer | 76 / 62 | 365 / 367 | 2 911 / 892 | 4 265 / 1 635 | 1 704 / 1 096 | 3.82, 3.77, 3.09 |
| Lumia 1020, conv. DNG, lossy JPEG previews | Bayer | 496 / 150 | 756 / 758 | 3 328 / 962 | 4 619 / 1 988 | 2 024 / 1 440 | 4.01, 3.25, 2.63 |
| DC-G9, RW2 1:1 | Bayer | 164 / 67 | 200 / 195 | 1 631 / 490 | 2 293 / 831 | 939 / 636 | 3.89, 4.65, 3.93 |
| DC-G9, RW2 4:3 | Bayer | 87 / 63 | 90 / 89 | 1 548 / 489 | 2 114 / 632 | 741 / 436 | 3.83, 5.78, 5.05 |
| DC-G9M2, RW2 | Bayer | 340 / 203 | 320 / 164 | 2 145 / 724 | 2 847 / 1 012 | 1 230 / 708 | 3.45, 5.03, 4.92 |
| DC-G9M2, RW2 high resolution (146 MB) | Bayer | 1 178 / 478 | 1 229 / 421 | 8 378 / 2 561 | 11 268 / 3 748 | 4 866 / 2 558 | 3.81, 3.70, 2.98 |
| DC-GH6, RW2 1:1 | Bayer | 337 / 202 | 296 / 154 | 2 137 / 728 | 2 899 / 1 038 | 1 220 / 698 | 3.43, 4.94, 4.84 |
| DC-GH6, RW2 4:3 | Bayer | 341 / 205 | 299 / 154 | 2 144 / 728 | 2 906 / 1 037 | 1 224 / 698 | 3.46, 5.03, 4.88 |
| DC-S1R, RW2 | Bayer | 233 / 99 | 229 / 227 | 3 608 / 1 074 | 5 110 / 1 838 | 1 940 / 1 212 | 3.93, 3.81, 3.08 |
| DC-S5M2, RW2 | Bayer | 318 / 194 | 287 / 148 | 2 053 / 691 | 2 752 / 884 | 1 166 / 670 | 3.32, 5.55, 5.13 |
| DC-S5M2, RW2 96 Mpix multi-shot | Bayer | 1 114 / 462 | 1 100 / 387 | 7 910 / 2 442 | 10 868 / 3 262 | 4 594 / 2 455 | 3.83, 4.19, 2.95 |
| DMC-GM1, RW2 (3 files) | Bayer | 142 / 62 | 164 / 164 | 1 350 / 418 | 1 879 / 692 | 762 / 511 | 4.03, 4.81, 4.31 |
| 645Z, DNG (camera) | Bayer | 474 / 470 | 1 054 / 1 061 | 4 196 / 1 537 | 6 141 / 2 572 | 2 792 / 1 983 | 3.14, 3.15, 2.36 |
| 645Z, PEF | Bayer | 326 / 326 | 894 / 901 | 4 028 / 1 395 | 6 065 / 2 420 | 2 627 / 1 824 | 3.36, 3.32, 2.48 |
| K-1 Mark II, DNG (camera) | Bayer | 302 / 300 | 708 / 708 | 2 938 / 1 060 | 4 284 / 1 890 | 1 918 / 1 367 | 3.11, 3.21, 2.66 |
| K-1 Mark II, PEF | Bayer | 216 / 219 | 622 / 602 | 2 853 / 976 | 4 182 / 1 781 | 1 799 / 1 246 | 3.46, 3.33, 2.75 |
| K-1 Mark II, PEF multi-frame (169 MB) | Bayer | 257 / 259 | 601 / 603 | 2 897 / 1 013 | 4 181 / 1 776 | 1 804 / 1 240 | 3.38, 3.36, 2.76 |
| K-1 Mark II, PEF small (24 MB) | Bayer | 131 / 130 | 267 / 270 | 1 250 / 459 | 1 830 / 734 | 779 / 547 | 3.17, 4.34, 3.97 |
| K-3 Mark III, DNG (camera) | Bayer | 223 / 226 | 509 / 513 | 2 132 / 768 | 3 103 / 1 246 | 1 366 / 976 | 3.09, 3.82, 3.11 |
| K-3 Mark III, PEF | Bayer | 165 / 164 | 415 / 415 | 2 035 / 702 | 2 943 / 1 120 | 1 261 / 883 | 3.34, 4.20, 3.22 |
| K-3 Mark III, PEF multi-frame (121 MB) | Bayer | 197 / 198 | 424 / 423 | 2 073 / 745 | 2 952 / 1 138 | 1 271 / 888 | 3.32, 4.16, 3.22 |
| KP, DNG (camera) | Bayer | 229 / 228 | 497 / 496 | 2 008 / 738 | 2 929 / 1 154 | 1 298 / 933 | 3.22, 4.12, 3.10 |
| KP, PEF | Bayer | 170 / 169 | 429 / 421 | 1 946 / 681 | 2 860 / 1 076 | 1 224 / 858 | 3.23, 4.24, 3.30 |
| GR DIGITAL 3, DNG (camera) | Bayer | 166 / 73 | 213 / 219 | 910 / 290 | 1 225 / 536 | 549 / 393 | 3.72, 4.26, 4.06 |
| GR DIGITAL 3, DNG (camera), uncompressed | Bayer | 48 / 47 | 105 / 105 | 792 / 262 | 1 127 / 440 | 447 / 299 | 3.52, 5.04, 5.01 |
| GR II, DNG (camera) | Bayer | 184 / 185 | 337 / 339 | 1 372 / 525 | 1 956 / 816 | 872 / 636 | 2.89, 4.12, 3.42 |
| GR III, DNG (camera) | Bayer | 262 / 261 | 522 / 522 | 2 011 / 764 | 2 936 / 1 178 | 1 326 / 961 | 2.95, 3.90, 3.04 |
| GXR A12, DNG (camera), uncompressed | Bayer | 48 / 48 | 113 / 114 | 830 / 275 | 1 217 / 466 | 488 / 318 | 3.75, 5.09, 5.07 |
| DSC-RX100M7, ARW compressed | Bayer | 120 / 60 | 95 / 97 | 1 617 / 491 | 2 127 / 656 | 759 / 449 | 3.66, 5.57, 5.08 |
| ILCE-1, ARW compressed (4 files) | Bayer | 242 / 93 | 233 / 233 | 3 938 / 1 147 | 5 260 / 1 738 | 1 859 / 1 093 | 3.98, 4.14, 3.37 |
| ILCE-1, ARW lossless compressed (APS-C, M; 5616x3744) | Bayer | 274 / 100 | 468 / 462 | 1 896 / 569 | 2 654 / 1 055 | 1 176 / 842 | 3.73, 3.94, 3.10 |
| ILCE-1, ARW lossless compressed (APS-C, S; 4320x2880) | ? | 348 / 118 | 272 / 272 | 1 056 / 426 | 493 / 492 | 492 / 490 | 2.78, 1.02, 1.02 |
| ILCE-1, ARW lossless compressed (L) | Bayer | 516 / 173 | 988 / 993 | 4 222 / 1 241 | 6 011 / 2 501 | 2 609 / 1 868 | 4.12, 3.18, 2.38 |
| ILCE-1, ARW lossless compressed (M) | ? | 482 / 134 | 368 / 372 | 1 614 / 626 | 724 / 720 | 723 / 722 | 2.89, 1.00, 1.00 |
| ILCE-1, ARW lossless compressed (S) | ? | 339 / 115 | 269 / 266 | 1 034 / 417 | 484 / 480 | 479 / 482 | 2.92, 1.01, 1.01 |
| ILCE-1, ARW uncompressed 14-bit | Bayer | 113 / 103 | 106 / 107 | 3 817 / 1 164 | 5 105 / 1 593 | 1 718 / 953 | 3.97, 4.45, 3.67 |
| ILCE-1, ARW uncompressed 14-bit (APS-C) | Bayer | 70 / 66 | 47 / 46 | 1 650 / 517 | 2 168 / 618 | 732 / 412 | 3.54, 6.07, 5.53 |
| ILCE-7M3, ARW compressed | Bayer | 140 / 65 | 115 / 115 | 1 919 / 576 | 2 492 / 750 | 899 / 536 | 3.72, 5.50, 4.67 |
| ILCE-7M4, ARW compressed, APS-C | Bayer | 102 / 57 | 71 / 72 | 1 182 / 371 | 1 544 / 506 | 549 / 326 | 3.96, 5.65, 5.65 |
| ILCE-7M4, ARW compressed, full frame | Bayer | 177 / 77 | 156 / 157 | 2 599 / 764 | 3 446 / 1 260 | 1 221 / 721 | 4.15, 4.17, 4.03 |
| ILCE-7M4, ARW lossless (L), full frame | Bayer | 390 / 142 | 637 / 635 | 2 759 / 839 | 3 889 / 1 737 | 1 707 / 1 213 | 3.76, 3.26, 2.81 |
| ILCE-7M4, ARW lossless (M), APS-C | Bayer | 224 / 88 | 331 / 326 | 1 301 / 406 | 1 764 / 760 | 792 / 584 | 4.04, 4.09, 3.61 |
| ILCE-7M4, ARW lossless (M), full frame | ? | 402 / 122 | 308 / 315 | 1 322 / 516 | 550 / 550 | 549 / 553 | 2.76, 0.99, 1.02 |
| ILCE-7M4, ARW lossless (S), APS-C | ? | 249 / 97 | 188 / 187 | 703 / 294 | 328 / 327 | 325 / 327 | 2.66, 1.00, 1.00 |
| ILCE-7M4, ARW lossless (S), full frame | ? | 252 / 99 | 196 / 195 | 705 / 298 | 333 / 333 | 333 / 332 | 2.57, 0.99, 0.99 |
| ILCE-7M4, ARW uncompressed, APS-C | Bayer | 62 / 60 | 32 / 32 | 1 148 / 372 | 1 498 / 462 | 503 / 282 | 3.74, 6.19, 6.43 |
| ILCE-7M4, ARW uncompressed, full frame | Bayer | 89 / 83 | 71 / 74 | 2 480 / 771 | 3 343 / 1 164 | 1 126 / 632 | 3.97, 4.22, 4.55 |
| ILCE-7RM2, ARW compressed | Bayer | 213 / 83 | 200 / 201 | 3 339 / 976 | 4 447 / 1 526 | 1 576 / 923 | 3.91, 4.17, 3.49 |
| ILCE-7RM2, ARW uncompressed 14-bit | Bayer | 100 / 91 | 91 / 91 | 3 224 / 981 | 4 334 / 1 410 | 1 452 / 799 | 3.82, 4.33, 3.93 |
| ILCE-7RM2, conv. DNG, Deflate (float) | ? | 2 352 / 503 | 1 308 / 1 314 | 4 441 / 1 440 | 1 972 / 1 965 | 1 979 / 1 972 | 3.46, 1.00, 1.00 |
| ILCE-7RM3, ARW compressed | Bayer | 208 / 82 | 186 / 187 | 3 327 / 975 | 4 433 / 1 513 | 1 556 / 914 | 4.00, 4.17, 3.52 |
| ILCE-7RM4A, ARW compressed (3 files) | Bayer | 282 / 101 | 288 / 285 | 4 608 / 1 369 | 6 392 / 2 027 | 2 263 / 1 328 | 3.95, 4.15, 3.14 |
| 17 Ultra, DNG (rear tele) | Bayer | 152 / 68 | 238 / 235 | 1 073 / 334 | 1 490 / 616 | 648 / 461 | 3.88, 4.51, 3.83 |
| 17 Ultra, DNG (rear ultrawide) | Bayer | 148 / 66 | 241 / 240 | 1 069 / 336 | 1 516 / 622 | 657 / 469 | 4.28, 4.42, 4.00 |
| 17 Ultra, DNG (rear wide) (4 files) | Bayer | 149 / 67 | 245 / 241 | 1 079 / 338 | 1 520 / 625 | 661 / 469 | 3.81, 4.38, 3.97 |
| 17 Ultra, DNG (rear wide, 8192x6144) | Bayer | 433 / 116 | 961 / 960 | 4 188 / 1 204 | 6 203 / 2 488 | 2 755 / 1 874 | 4.01, 3.22, 2.34 |

`rawler-unpack` uses several threads where its decoder does (cpu/wall with all threads 0.9–5.6:
about 2–5 for Sony compressed ARW and lossless-JPEG DNGs, about 1 for PEF, NEF and CR2);
LibRaw's unpack is single-threaded except for the CR3, Fujifilm compressed and newer Panasonic RW2
decoders (cpu/wall 4–8). Where LibRaw's unpack is multithreaded `rawler` is slower (CR3:
243–1 130 ms against 91–491 ms on one thread, 2.3–5.6× slower with all threads); elsewhere it is
mostly as fast or faster (Pentax PEF, Nikon NEF, Canon CR2: 2–3× faster on one thread).
`rawler-full` against LibRaw's PPG: 1.1–2.5× slower on one thread; with all threads 0.42–1.91×,
faster on 52 of 102 variants, within ±15 % on 26, and slower on 24 (all 14 CR3 variants
1.4–1.9×, uncompressed Sony and Nikon files and the DJI DNGs 1.2–1.3×). Against LibRaw's AHD with
all threads `rawler-full` is 0.43–1.10×.

**X-Trans, in rows of its own.** `rawler-full` here is `rawler`'s **bilinear** demosaic. LibRaw's
demosaic on an X-Trans file: LibRaw's documentation (`libraw_output_params_t`, `user_qual`) lists
only the Bayer methods (0 linear, 1 VNG, 2 PPG, 3 AHD, …) and an `interpolate_xtrans_cb` callback;
it does not say what X-Trans gets. LibRaw 0.22.3's own source (`src/postprocessing/dcraw_process.cpp`,
in vcpkg's build tree) says it: PPG is chosen only for `filters > 1000` (Bayer), so an X-Trans file
(`filters == 9`) falls through to `xtrans_interpolate(quality > 2 ? 3 : 1)`, **Frank Markesteijn's
X-Trans demosaic, 1 pass with `Demosaic::Ppg` and 3 passes with `Demosaic::Ahd`**. RawStride's view
(PPG, ADR 0008 §11) therefore uses 1-pass Markesteijn on RAF files, the export (AHD) 3 passes.

| Camera, variant | unpack rawler 1 / all | LibRaw unpack_only 1 / all | `rawler-full` (bilinear) 1 / all | `libraw-full-ahd` (Markesteijn 3-pass) 1 / all | `libraw-full-ppg` (Markesteijn 1-pass) 1 / all | Markesteijn step alone, pass 1, 1 / all | pass 3, 1 / all |
|---|---|---|---|---|---|---|---|
| X-T1, RAF uncompressed | 63 / 60 | 35 / 35 | 1 667 / 471 | 8 526 / 1 724 | 3 973 / 965 | 3 801 / 647 | 10 180 / 1 656 |
| X-T1, converted DNG | 256 / 96 | 341 / 337 | 1 853 / 513 | 8 848 / 2 047 | 4 276 / 1 288 | 3 696 / 643 | 10 195 / 1 650 |
| X-T3, RAF lossless | 924 / 221 | 1 189 / 293 | 3 490 / 886 | 14 784 / 3 140 | 7 517 / 1 840 | 5 977 / 1 031 | 16 452 / 2 559 |
| X-T30, RAF lossless (`RAW\`) | 913 / 223 | 1 170 / 288 | 3 491 / 884 | 14 796 / 3 138 | 7 540 / 1 831 | 5 911 / 1 026 | 16 413 / 2 572 |
| X-H2, RAF compressed (lossy) | 1 596 / 363 | 2 081 / 420 | 5 572 / 1 379 | 23 109 / 5 294 | 11 816 / 2 998 | 9 076 / 1 567 | 25 195 / 3 791 |
| X-H2, RAF lossless | 1 401 / 326 | 1 842 / 365 | 5 360 / 1 341 | 22 805 / 5 268 | 11 556 / 2 958 | 9 062 / 1 564 | 25 143 / 3 858 |
| X-H2, RAF uncompressed | 100 / 94 | 88 / 88 | 4 068 / 1 105 | 21 017 / 5 015 | 9 780 / 2 671 | 8 995 / 1 580 | 25 196 / 3 811 |

cpu/wall with all threads: `rawler-full` 3.9–4.4, LibRaw 4.6–6.2. LibRaw's **region on an X-Trans
file is slow**: `libraw-region` `develop_ms` on `_DSF4243.RAF` is 2 062 ms on one thread and
534 ms with all threads (Bayer: 122–149 / 68–90 ms). `rawler`'s half-size and region steps are
Bayer only (`skipped` on X-Trans).

**Half size and region, every Bayer variant** (`develop_ms`; the `rawler` columns are
**demosaic only, no colour step**):

| Camera, variant | rawler-half-step 1 / all | libraw-half develop 1 / all | rawler-region-step 1 / all | libraw-region develop 1 / all |
|---|---|---|---|---|
| EOS 30D, conv. DNG | 22 / 15 | 66 / 38 | 115 / 20 | 126 / 69 |
| EOS 30D, conv. DNG, lossy JPEG previews | 23 / 15 | 66 / 37 | 110 / 20 | 129 / 69 |
| EOS 350D DIGITAL, conv. DNG | 23 / 15 | 64 / 36 | 110 / 19 | 127 / 69 |
| EOS 5D Mark II, conv. DNG | 60 / 36 | 166 / 93 | 111 / 20 | 125 / 69 |
| EOS 5D Mark II, conv. DNG, lossy JPEG previews | 60 / 36 | 165 / 92 | 114 / 20 | 125 / 69 |
| EOS 5D Mark III, CR2 | 64 / 35 | 177 / 99 | 116 / 22 | 126 / 69 |
| EOS 5D Mark III, conv. DNG, lossless | 62 / 36 | 177 / 98 | 114 / 20 | 130 / 69 |
| EOS 5D Mark III, conv. DNG, lossy JPEG previews | 62 / 36 | 185 / 106 | 114 / 20 | 130 / 74 |
| EOS 5D Mark III, conv. DNG, uncompressed | 63 / 39 | 178 / 98 | 113 / 20 | 125 / 69 |
| EOS 7D, conv. DNG | 49 / 30 | 143 / 80 | 110 / 19 | 124 / 69 |
| EOS 7D, conv. DNG, lossy JPEG previews | 49 / 30 | 141 / 79 | 110 / 20 | 123 / 69 |
| EOS 7D Mark II, CR2 | 57 / 39 | 158 / 90 | 113 / 21 | 125 / 70 |
| EOS 7D Mark II, conv. DNG, lossy JPEG previews | 56 / 34 | 160 / 88 | 114 / 21 | 125 / 69 |
| EOS 90D, CR3 RAW | 90 / 51 | 255 / 140 | 113 / 20 | 126 / 68 |
| EOS 90D, CR3 cRAW | 91 / 49 | 254 / 140 | 112 / 21 | 125 / 68 |
| EOS R5, CR3 RAW, crop | 47 / 29 | 135 / 75 | 114 / 20 | 127 / 69 |
| EOS R5, CR3 RAW, crop, dual pixel | 47 / 29 | 136 / 75 | 114 / 20 | 126 / 69 |
| EOS R5, CR3 RAW, full frame | 124 / 72 | 349 / 192 | 115 / 20 | 127 / 70 |
| EOS R5, CR3 RAW, full frame, dual pixel | 125 / 73 | 350 / 192 | 114 / 20 | 127 / 71 |
| EOS R5, CR3 cRAW, crop | 47 / 28 | 137 / 75 | 115 / 20 | 126 / 68 |
| EOS R5, CR3 cRAW, crop, dual pixel | 47 / 28 | 136 / 75 | 115 / 20 | 126 / 68 |
| EOS R5, CR3 cRAW, full frame | 124 / 72 | 347 / 192 | 114 / 20 | 128 / 70 |
| EOS R5, CR3 cRAW, full frame, dual pixel | 124 / 72 | 348 / 192 | 113 / 20 | 127 / 70 |
| EOS R6, CR3 RAW, crop | 22 / 14 | 63 / 34 | 111 / 20 | 128 / 69 |
| EOS R6, CR3 RAW, full frame | 54 / 34 | 158 / 88 | 111 / 20 | 125 / 68 |
| EOS R6, CR3 cRAW, crop | 22 / 15 | 63 / 34 | 111 / 20 | 125 / 68 |
| EOS R6, CR3 cRAW, full frame | 56 / 34 | 160 / 88 | 115 / 20 | 125 / 68 |
| EOS-1D X Mark II, conv. DNG, lossy JPEG previews | 56 / 35 | 158 / 88 | 114 / 20 | 127 / 69 |
| EOS-1Ds Mark III, conv. DNG | 59 / 35 | 166 / 93 | 111 / 20 | 125 / 70 |
| PowerShot G12, conv. DNG | 28 / 18 | 81 / 45 | 106 / 19 | 126 / 72 |
| PowerShot G12, conv. DNG, lossy JPEG previews | 27 / 18 | 81 / 45 | 111 / 20 | 125 / 70 |
| FC300X, DNG (camera) | 33 / 22 | 97 / 54 | 113 / 20 | 127 / 69 |
| FC330, DNG (camera) | 33 / 21 | 97 / 53 | 114 / 20 | 127 / 71 |
| FinePix X100, conv. DNG | 33 / 23 | 97 / 55 | 112 / 20 | 125 / 69 |
| LYA-L29, DNG (camera), uncompressed | 109 / 68 | 312 / 174 | 112 / 20 | 125 / 70 |
| D700, conv. DNG | 34 / 22 | 96 / 54 | 114 / 20 | 125 / 69 |
| D850, NEF 12-bit compressed | 123 / 73 | 356 / 196 | 115 / 20 | 128 / 69 |
| D850, NEF 12-bit lossless | 125 / 73 | 361 / 198 | 116 / 20 | 124 / 69 |
| D850, NEF 12-bit uncompressed | 123 / 73 | 364 / 196 | 114 / 20 | 125 / 69 |
| D850, NEF 14-bit compressed | 125 / 73 | – / – | 113 / 20 | – / – |
| D850, NEF 14-bit lossless | 124 / 74 | 364 / 196 | 115 / 20 | 127 / 70 |
| D850, NEF 14-bit uncompressed | 124 / 73 | 359 / 196 | 114 / 20 | 127 / 69 |
| D850, NEF medium | 92 / 54 | 269 / 145 | 112 / 20 | 124 / 69 |
| D850, NEF small | 72 / 43 | 199 / 111 | 112 / 20 | 124 / 69 |
| Z 6, NEF | 68 / 42 | 194 / 106 | 111 / 20 | 126 / 69 |
| Z 9, NEF 14-bit lossless | 124 / 73 | 363 / 198 | 112 / 20 | 124 / 70 |
| Lumia 1020, DNG (camera), uncompressed | 106 / 64 | 309 / 174 | 115 / 20 | 131 / 73 |
| Lumia 1020, conv. DNG, lossy JPEG previews | 104 / 61 | 302 / 167 | 115 / 20 | 126 / 70 |
| DC-G9, RW2 1:1 | 55 / 34 | 209 / 140 | 114 / 20 | 144 / 87 |
| DC-G9, RW2 4:3 | 55 / 34 | 160 / 90 | 113 / 19 | 126 / 70 |
| DC-G9M2, RW2 | 70 / 41 | 260 / 173 | 109 / 19 | 142 / 87 |
| DC-G9M2, RW2 high resolution (146 MB) | 274 / 156 | 1 035 / 664 | 105 / 19 | 140 / 86 |
| DC-GH6, RW2 1:1 | 70 / 42 | 260 / 174 | 112 / 20 | 143 / 87 |
| DC-GH6, RW2 4:3 | 71 / 41 | 259 / 174 | 113 / 20 | 142 / 87 |
| DC-S1R, RW2 | 127 / 76 | 486 / 320 | 114 / 20 | 143 / 87 |
| DC-S5M2, RW2 | 67 / 38 | 248 / 166 | 111 / 21 | 143 / 87 |
| DC-S5M2, RW2 96 Mpix multi-shot | 262 / 148 | 994 / 640 | 110 / 20 | 142 / 87 |
| DMC-GM1, RW2 (3 files) | 45 / 28 | 174 / 112 | 117 / 20 | 149 / 90 |
| 645Z, DNG (camera) | 141 / 84 | 400 / 220 | 110 / 20 | 125 / 69 |
| 645Z, PEF | 139 / 81 | 412 / 224 | 110 / 22 | 125 / 69 |
| K-1 Mark II, DNG (camera) | 100 / 60 | 290 / 157 | 102 / 19 | 122 / 69 |
| K-1 Mark II, PEF | 101 / 59 | 283 / 157 | 102 / 19 | 126 / 69 |
| K-1 Mark II, PEF multi-frame (169 MB) | 101 / 58 | 284 / 157 | 103 / 19 | 124 / 69 |
| K-1 Mark II, PEF small (24 MB) | 43 / 28 | 125 / 68 | 108 / 20 | 125 / 70 |
| K-3 Mark III, DNG (camera) | 73 / 45 | 201 / 112 | 113 / 20 | 127 / 69 |
| K-3 Mark III, PEF | 72 / 43 | 203 / 112 | 109 / 20 | 125 / 69 |
| K-3 Mark III, PEF multi-frame (121 MB) | 72 / 43 | 205 / 112 | 111 / 20 | 125 / 70 |
| KP, DNG (camera) | 68 / 43 | 191 / 106 | 110 / 20 | 125 / 69 |
| KP, PEF | 68 / 43 | 191 / 106 | 109 / 19 | 125 / 69 |
| GR DIGITAL 3, DNG (camera) | 28 / 18 | 79 / 45 | 115 / 20 | 126 / 69 |
| GR DIGITAL 3, DNG (camera), uncompressed | 28 / 19 | 80 / 45 | 114 / 20 | 126 / 69 |
| GR II, DNG (camera) | 44 / 28 | 130 / 72 | 110 / 20 | 130 / 70 |
| GR III, DNG (camera) | 68 / 42 | 191 / 106 | 109 / 20 | 125 / 69 |
| GXR A12, DNG (camera), uncompressed | 30 / 21 | 85 / 48 | 110 / 20 | 127 / 69 |
| DSC-RX100M7, ARW compressed | 56 / 36 | 162 / 89 | 113 / 20 | 125 / 69 |
| ILCE-1, ARW compressed (4 files) | 136 / 79 | 393 / 215 | 114 / 20 | 126 / 69 |
| ILCE-1, ARW lossless compressed (APS-C, M; 5616x3744) | 62 / 35 | 171 / 93 | 118 / 21 | 130 / 70 |
| ILCE-1, ARW lossless compressed (L) | 143 / 83 | 394 / 215 | 115 / 22 | 124 / 69 |
| ILCE-1, ARW uncompressed 14-bit | 139 / 80 | 394 / 215 | 118 / 23 | 127 / 69 |
| ILCE-1, ARW uncompressed 14-bit (APS-C) | 60 / 35 | 170 / 92 | 116 / 21 | 128 / 69 |
| ILCE-7M3, ARW compressed | 67 / 41 | 190 / 105 | 116 / 20 | 127 / 69 |
| ILCE-7M4, ARW compressed, APS-C | 40 / 25 | 117 / 64 | 110 / 20 | 125 / 69 |
| ILCE-7M4, ARW compressed, full frame | 91 / 53 | 257 / 144 | 111 / 19 | 126 / 70 |
| ILCE-7M4, ARW lossless (L), full frame | 92 / 50 | 257 / 143 | 107 / 21 | 124 / 69 |
| ILCE-7M4, ARW lossless (M), APS-C | 41 / 25 | 112 / 63 | 111 / 21 | 124 / 70 |
| ILCE-7M4, ARW uncompressed, APS-C | 40 / 26 | 120 / 64 | 110 / 20 | 127 / 69 |
| ILCE-7M4, ARW uncompressed, full frame | 90 / 55 | 259 / 142 | 110 / 19 | 127 / 69 |
| ILCE-7RM2, ARW compressed | 116 / 69 | 332 / 183 | 115 / 20 | 126 / 69 |
| ILCE-7RM2, ARW uncompressed 14-bit | 116 / 69 | 333 / 182 | 114 / 20 | 126 / 69 |
| ILCE-7RM3, ARW compressed | 117 / 68 | 330 / 182 | 114 / 20 | 127 / 69 |
| ILCE-7RM4A, ARW compressed (3 files) | 166 / 97 | 478 / 262 | 112 / 20 | 124 / 69 |
| 17 Ultra, DNG (rear tele) | 34 / 22 | 98 / 56 | 116 / 20 | 126 / 70 |
| 17 Ultra, DNG (rear ultrawide) | 34 / 21 | 99 / 56 | 115 / 21 | 125 / 69 |
| 17 Ultra, DNG (rear wide) (4 files) | 33 / 22 | 100 / 56 | 116 / 21 | 127 / 69 |
| 17 Ultra, DNG (rear wide, 8192x6144) | 142 / 82 | 410 / 221 | 117 / 21 | 130 / 71 |

The `rawler-region-step` is about the same on every camera (it works on 2560 × 1440 pixels: 102–118
ms on one thread, 19–23 ms with all threads); `libraw-region` is 122–149 / 68–90 ms, 3.0–4.6× the
step with all threads. `rawler-half-step` is 2.7–3.9× (one thread) and 2.3–4.4× (all threads) below
`libraw-half`'s `develop_ms` on every Bayer variant.

### 4. Memory

`peak_ws_mb`: the whole child process (MiB): the file where it is read into memory, the unpacked
data, the working memory and the image. Median over the files. One thread and all threads differ
by a few percent at most, except LibRaw on X-Trans (AHD and region 18–45 % more with all threads,
for example X-T30 AHD 480 → 644 MiB) and `rawler-unpack` on small files (up to 15 %), so the table
gives the all-threads value, and both for LibRaw's AHD (`report\memory.md` has both everywhere).

| Camera, variant | rawler-unpack | LibRaw unpack_only (raw-decode-bench) | rawler-full | libraw-full-ahd 1 / all | rawler-half-step / -region-step | libraw-half | libraw-region |
|---|---|---|---|---|---|---|---|
| iPhone 12 Pro, DNG from the phone (ProRAW) | 123 | 99 | 504 | 228 / 228 | – / – | 228 | 140 |
| EOS 30D, conv. DNG | 56 | 22 | 253 | 110 / 116 | 80 / 90 | 45 | 63 |
| EOS 30D, conv. DNG, lossy JPEG previews | 56 | 22 | 253 | 110 / 116 | 80 / 90 | 45 | 63 |
| EOS 350D DIGITAL, conv. DNG | 53 | 22 | 246 | 107 / 114 | 77 / 89 | 44 | 62 |
| EOS 5D Mark II, conv. DNG | 119 | 48 | 625 | 271 / 271 | 183 / 183 | 104 | 89 |
| EOS 5D Mark II, conv. DNG, lossy JPEG previews | 118 | 48 | 625 | 271 / 271 | 183 / 183 | 104 | 89 |
| EOS 5D Mark III, CR2 | 132 | 51 | 661 | 287 / 287 | 192 / 192 | 110 | 92 |
| EOS 5D Mark III, conv. DNG, lossless | 130 | 50 | 663 | 287 / 287 | 194 / 193 | 110 | 92 |
| EOS 5D Mark III, conv. DNG, lossy | 149 | – | 900 | – / – | – / – | – | – |
| EOS 5D Mark III, conv. DNG, lossy JPEG previews | 133 | 50 | 662 | 287 / 287 | 194 / 193 | 110 | 92 |
| EOS 5D Mark III, conv. DNG, uncompressed | 104 | 50 | 661 | 287 / 287 | 192 / 192 | 110 | 92 |
| EOS 7D, conv. DNG | 110 | 42 | 536 | 232 / 232 | 159 / 159 | 90 | 83 |
| EOS 7D, conv. DNG, lossy JPEG previews | 106 | 42 | 536 | 232 / 232 | 159 / 159 | 90 | 83 |
| EOS 7D Mark II, CR2 | 116 | 45 | 593 | 258 / 258 | 171 / 171 | 99 | 86 |
| EOS 7D Mark II, conv. DNG, lossy JPEG previews | 115 | 45 | 595 | 258 / 258 | 173 / 173 | 99 | 86 |
| EOS 90D, CR3 RAW | 231 | 71 | 953 | 413 / 413 | 273 / 273 | 157 | 112 |
| EOS 90D, CR3 cRAW | 218 | 77 | 954 | 413 / 413 | 275 / 274 | 157 | 111 |
| EOS R5, CR3 RAW, crop | 141 | 42 | 521 | 223 / 224 | 156 / 156 | 88 | 82 |
| EOS R5, CR3 RAW, crop, dual pixel | 153 | 42 | 521 | 223 / 224 | 156 / 157 | 88 | 82 |
| EOS R5, CR3 RAW, full frame | 322 | 96 | 1 313 | 566 / 566 | 372 / 371 | 213 | 136 |
| EOS R5, CR3 RAW, full frame, dual pixel | 353 | 96 | 1 312 | 566 / 566 | 372 / 371 | 213 | 136 |
| EOS R5, CR3 cRAW, crop | 134 | 47 | 522 | 223 / 223 | 157 / 157 | 88 | 82 |
| EOS R5, CR3 cRAW, crop, dual pixel | 138 | 47 | 522 | 223 / 223 | 157 / 157 | 88 | 82 |
| EOS R5, CR3 cRAW, full frame | 306 | 104 | 1 314 | 566 / 566 | 372 / 372 | 214 | 136 |
| EOS R5, CR3 cRAW, full frame, dual pixel | 316 | 104 | 1 313 | 566 / 566 | 372 / 372 | 214 | 136 |
| EOS R6, CR3 RAW, crop | 74 | 23 | 244 | 105 / 112 | 81 / 91 | 44 | 63 |
| EOS R6, CR3 RAW, full frame | 158 | 46 | 594 | 258 / 258 | 173 / 173 | 99 | 87 |
| EOS R6, CR3 cRAW, crop | 72 | 27 | 245 | 105 / 112 | 82 / 91 | 44 | 63 |
| EOS R6, CR3 cRAW, full frame | 150 | 51 | 595 | 258 / 258 | 174 / 174 | 99 | 86 |
| EOS-1D X Mark II, conv. DNG, lossy JPEG previews | 118 | 45 | 595 | 258 / 258 | 173 / 173 | 99 | 86 |
| EOS-1Ds Mark III, conv. DNG | 119 | 47 | 623 | 270 / 270 | 180 / 180 | 103 | 88 |
| PowerShot G12, conv. DNG | 65 | 26 | 308 | 134 / 140 | 95 / 97 | 53 | 67 |
| PowerShot G12, conv. DNG, lossy JPEG previews | 64 | 26 | 308 | 134 / 140 | 95 / 97 | 53 | 67 |
| FC300X, DNG (camera) | 60 | 29 | 357 | 156 / 160 | 105 / 105 | 61 | 70 |
| FC330, DNG (camera) | 59 | 29 | 357 | 156 / 160 | 105 / 105 | 61 | 70 |
| FinePix X100, conv. DNG | 74 | 30 | 372 | 161 / 163 | 112 / 112 | 64 | 71 |
| X-H2, RAF compressed (lossy) | 147 | 85 | 1 168 | 722 / 886 | – / – | 190 | 240 |
| X-H2, RAF lossless | 164 | 85 | 1 167 | 722 / 886 | – / – | 190 | 240 |
| X-H2, RAF uncompressed | 252 | 84 | 1 168 | 722 / 886 | – / – | 190 | 240 |
| X-T1, RAF uncompressed | 108 | 37 | 480 | 311 / 448 | – / – | 81 | 240 |
| X-T1, conv. DNG, lossy JPEG previews | 101 | 37 | 481 | 310 / 448 | – / – | 80 | 240 |
| X-T3, RAF lossless | 116 | 58 | 764 | 480 / 644 | – / – | 126 | 261 |
| X-T30, RAF lossless | 119 | 58 | 764 | 480 / 644 | – / – | 126 | 261 |
| LYA-L29, DNG (camera), uncompressed | 166 | 82 | 1 156 | 502 / 502 | 318 / 318 | 188 | 123 |
| D700, conv. DNG | 73 | 29 | 364 | 158 / 160 | 108 / 108 | 62 | 70 |
| D850, NEF 12-bit compressed | 167 | 93 | 1 323 | 574 / 574 | 362 / 362 | 214 | 134 |
| D850, NEF 12-bit lossless | 178 | 93 | 1 323 | 574 / 574 | 363 / 362 | 214 | 134 |
| D850, NEF 12-bit uncompressed | 238 | 93 | 1 322 | 574 / 574 | 362 / 362 | 214 | 134 |
| D850, NEF 14-bit compressed | 185 | – | 1 323 | – / – | 363 / 362 | – | – |
| D850, NEF 14-bit lossless | 200 | 93 | 1 323 | 574 / 574 | 363 / 363 | 214 | 134 |
| D850, NEF 14-bit uncompressed | 282 | 93 | 1 322 | 574 / 574 | 362 / 362 | 214 | 134 |
| D850, NEF medium | 132 | 70 | 975 | 423 / 424 | 270 / 270 | 159 | 111 |
| D850, NEF small | 104 | 55 | 749 | 326 / 326 | 210 / 210 | 123 | 96 |
| Z 6, NEF | 146 | 53 | 714 | 311 / 311 | 200 / 200 | 118 | 94 |
| Z 9, NEF 14-bit lossless | 203 | 93 | 1 321 | 574 / 574 | 362 / 362 | 214 | 134 |
| Lumia 1020, DNG (camera), uncompressed | 134 | 79 | 1 110 | 482 / 482 | 306 / 306 | 180 | 120 |
| Lumia 1020, conv. DNG, lossy JPEG previews | 189 | 79 | 1 112 | 482 / 482 | 307 / 307 | 180 | 120 |
| DC-G9, RW2 1:1 | 99 | 45 | 593 | 260 / 260 | 171 / 170 | 99 | 86 |
| DC-G9, RW2 4:3 | 117 | 45 | 593 | 260 / 260 | 171 / 171 | 100 | 86 |
| DC-G9M2, RW2 | 140 | 56 | 731 | 318 / 319 | 206 / 206 | 121 | 95 |
| DC-G9M2, RW2 high resolution (146 MB) | 471 | 200 | 2 881 | 1 248 / 1 248 | 779 / 779 | 461 | 238 |
| DC-GH6, RW2 1:1 | 147 | 56 | 731 | 320 / 320 | 206 / 206 | 121 | 95 |
| DC-GH6, RW2 4:3 | 147 | 56 | 732 | 320 / 320 | 206 / 206 | 121 | 95 |
| DC-S1R, RW2 | 237 | 97 | 1 356 | 592 / 593 | 376 / 377 | 221 | 138 |
| DC-S5M2, RW2 | 131 | 54 | 701 | 306 / 306 | 198 / 197 | 116 | 93 |
| DC-S5M2, RW2 96 Mpix multi-shot | 442 | 191 | 2 761 | 1 199 / 1 199 | 747 / 747 | 442 | 231 |
| DMC-GM1, RW2 (3 files) | 83 | 38 | 471 | 206 / 206 | 141 / 141 | 81 | 79 |
| 645Z, DNG (camera) | 281 | 105 | 1 485 | 644 / 644 | 410 / 410 | 241 | 146 |
| 645Z, PEF | 180 | 105 | 1 481 | 652 / 652 | 410 / 410 | 243 | 146 |
| K-1 Mark II, DNG (camera) | 197 | 76 | 1 056 | 458 / 458 | 293 / 293 | 172 | 117 |
| K-1 Mark II, PEF | 126 | 76 | 1 056 | 458 / 459 | 292 / 293 | 172 | 117 |
| K-1 Mark II, PEF multi-frame (169 MB) | 244 | 76 | 1 056 | 458 / 459 | 292 / 292 | 172 | 117 |
| K-1 Mark II, PEF small (24 MB) | 66 | 36 | 458 | 200 / 200 | 133 / 132 | 78 | 77 |
| K-3 Mark III, DNG (camera) | 147 | 57 | 759 | 329 / 330 | 217 / 216 | 126 | 98 |
| K-3 Mark III, PEF | 95 | 57 | 758 | 330 / 330 | 216 / 216 | 126 | 98 |
| K-3 Mark III, PEF multi-frame (121 MB) | 179 | 57 | 758 | 329 / 330 | 216 / 216 | 126 | 98 |
| KP, DNG (camera) | 140 | 53 | 712 | 309 / 309 | 203 / 203 | 118 | 94 |
| KP, PEF | 91 | 53 | 712 | 309 / 310 | 203 / 203 | 118 | 94 |
| GR DIGITAL 3, DNG (camera) | 62 | 25 | 304 | 132 / 139 | 92 / 96 | 52 | 66 |
| GR DIGITAL 3, DNG (camera), uncompressed | 47 | 25 | 302 | 132 / 139 | 91 / 94 | 52 | 66 |
| GR II, DNG (camera) | 95 | 37 | 478 | 208 / 208 | 138 / 138 | 80 | 78 |
| GR III, DNG (camera) | 143 | 53 | 710 | 308 / 309 | 203 / 203 | 118 | 94 |
| GXR A12, DNG (camera), uncompressed | 49 | 26 | 322 | 141 / 147 | 96 / 97 | 56 | 68 |
| DSC-RX100M7, ARW compressed | 72 | 45 | 592 | 257 / 258 | 168 / 167 | 98 | 86 |
| ILCE-1, ARW compressed (4 files) | 163 | 102 | 1 449 | 628 / 628 | 396 / 396 | 234 | 143 |
| ILCE-1, ARW lossless compressed (APS-C, M; 5616x3744) | 127 | 54 | 645 | 278 / 278 | 207 / 207 | 111 | 95 |
| ILCE-1, ARW lossless compressed (APS-C, S; 4320x2880) | 159 | 116 | 582 | 246 / 246 | – / – | 246 | 155 |
| ILCE-1, ARW lossless compressed (L) | 246 | 108 | 1 468 | 635 / 635 | 423 / 423 | 240 | 149 |
| ILCE-1, ARW lossless compressed (M) | 228 | 184 | 939 | 405 / 404 | – / – | 405 | 223 |
| ILCE-1, ARW lossless compressed (S) | 159 | 116 | 582 | 246 / 246 | – / – | 246 | 155 |
| ILCE-1, ARW uncompressed 14-bit | 216 | 102 | 1 449 | 628 / 628 | 396 / 396 | 234 | 143 |
| ILCE-1, ARW uncompressed 14-bit (APS-C) | 100 | 47 | 624 | 271 / 271 | 176 / 176 | 103 | 88 |
| ILCE-7M3, ARW compressed | 84 | 52 | 710 | 308 / 308 | 199 / 199 | 117 | 93 |
| ILCE-7M4, ARW compressed, APS-C | 60 | 34 | 438 | 190 / 190 | 127 / 127 | 74 | 75 |
| ILCE-7M4, ARW compressed, full frame | 115 | 69 | 958 | 416 / 416 | 265 / 265 | 156 | 110 |
| ILCE-7M4, ARW lossless (L), full frame | 180 | 76 | 980 | 423 / 423 | 295 / 295 | 163 | 117 |
| ILCE-7M4, ARW lossless (M), APS-C | 103 | 41 | 456 | 192 / 192 | 155 / 155 | 79 | 82 |
| ILCE-7M4, ARW lossless (M), full frame | 188 | 148 | 750 | 296 / 296 | – / – | 296 | 187 |
| ILCE-7M4, ARW lossless (S), APS-C | 115 | 78 | 382 | 163 / 164 | – / – | 164 | 117 |
| ILCE-7M4, ARW lossless (S), full frame | 115 | 78 | 382 | 163 / 164 | – / – | 163 | 117 |
| ILCE-7M4, ARW uncompressed, APS-C | 78 | 34 | 438 | 190 / 190 | 127 / 127 | 74 | 75 |
| ILCE-7M4, ARW uncompressed, full frame | 153 | 69 | 958 | 416 / 416 | 265 / 265 | 156 | 110 |
| ILCE-7RM2, ARW compressed | 136 | 87 | 1 227 | 533 / 533 | 338 / 338 | 199 | 128 |
| ILCE-7RM2, ARW uncompressed 14-bit | 177 | 87 | 1 227 | 533 / 533 | 338 / 338 | 199 | 128 |
| ILCE-7RM2, conv. DNG, Deflate (float) | 1 132 | 731 | 1 947 | 732 / 732 | – / – | 732 | 732 |
| ILCE-7RM3, ARW compressed | 136 | 87 | 1 231 | 533 / 533 | 338 / 338 | 199 | 128 |
| ILCE-7RM4A, ARW compressed (3 files) | 189 | 123 | 1 765 | 764 / 764 | 480 / 480 | 284 | 164 |
| 17 Ultra, DNG (rear tele) | 57 | 30 | 374 | 162 / 166 | 110 / 110 | 64 | 71 |
| 17 Ultra, DNG (rear ultrawide) | 55 | 30 | 375 | 163 / 167 | 111 / 111 | 64 | 71 |
| 17 Ultra, DNG (rear wide) (4 files) | 55 | 30 | 375 | 163 / 167 | 111 / 111 | 64 | 71 |
| 17 Ultra, DNG (rear wide, 8192x6144) | 164 | 102 | 1 455 | 631 / 631 | 399 / 399 | 235 | 143 |

**For the owner's current cameras** (all threads): A1: `rawler-unpack` 163, LibRaw
`unpack_only` 102; `rawler-full` **1 449** against `libraw-full-ahd` 628 (2.3×); `rawler`'s step
rows 396 against `libraw-half` 234 and `libraw-region` 143. Xiaomi 17 Ultra (rear wide): 55 / 30;
375 / 167 (2.2×); 111 / 64 / 71. GM1: 83 / 38; 471 / 206 (2.3×); 141 / 81 / 79. Q-R2's baseline
file's camera, the A7R IVA: 189 / 123; **1 765** / 764 (2.3×); 480 / 284 / 164.

**ADR 0006's 170–280 MB** is LibRaw's **working memory on top of a kept session** (an unpacked
image of about 125 MB, ADR 0006 §5) while a tile (~170 MB) or a half-size image (~280 MB) is
processed, not a whole process. The tool's figures are whole processes, each with its own open
and unpack: `libraw-half` 284 MiB and `libraw-region` 164 MiB (A7R IVA), so LibRaw's working memory
above `unpack_only`'s 123 MiB is about 160 MiB for the half size and 40 MiB for the
2560 × 1440 PPG region in this tool. The `rawler` step rows are 480 MiB, of which about 60 MiB is the
file read into memory, about 120 MiB the unpacked 16-bit mosaic and about 245 MiB the mosaic scaled
to `f32` before the demosaic (61 Mpix × 4 bytes; **inference** from the sizes, not measured
separately). No colour step and no output image are in these rows.

### 5. The picture

`compare` on the 124 timing files, both modes, the three pairs: `report\compare.md` (every row) and
`report\compare-condensed.md` (one row per file); the condensed table here gives
`rawler-full/libraw-full-ahd` unless a column says otherwise. The normalised white balance
(`rawler_wb` against `libraw_wb`, green = 1) is **the same to three decimals on every file** that
both engines decoded, except the Sony lossless M and S files (`rawler` 1 1 1). LibRaw's levels and
crop are `n/a` in the tool. **The camera matrices (Q-R11) are `n/a`** in Y0: neither tool gives
them (the owner's decision of 2026-12-02); they are a gap for Y3.

**8-bit against linear.** In `8bit` mode the files give 9.6–27.9 dB PSNR (22–28 dB without a
colour cast) and `rawler`'s image is brighter in every comparison (8-bit `mean_ratio` 1.06 and
above): the two images carry different tone curves (`rawler` the sRGB curve, LibRaw its BT.709-like
default). After both curves are undone (`linear`) the same pairs give 15.1–58.1 dB, about 30–58 dB
without a colour cast or an offset at the edge, so most of the 8-bit difference is the curve. The
rule of point 2 uses the linear numbers.

One row per timing file, `rawler-full/libraw-full-ahd`; "LibRaw PPG/AHD linear" is the same file's
reference pair; `mean_abs` in levels of 255 (linear values × 255); `rawler`'s black level is the
first of its values; its crop and active area as `x,y w×h` (`none` when the file has none); WB
"same" when the normalised white balances agree to 0.001.

| File | Camera, variant | PSNR 8bit | PSNR linear | LibRaw PPG/AHD linear | mean_abs linear R / G / B | share_over_8 linear % | mean_ratio linear R / G / B | WB | `rawler` black / white | `rawler` crop; active area | size `rawler` vs LibRaw | dx, dy |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| TN008671-DeNoiseAI-low-light.dng | ?, DNG from the camera, uncompressed | – |  |  |  |  |  |  |  |  |  |  |
| IMG_1361.DNG | iPhone 12 Pro, DNG from the phone (ProRAW) | 25.55 | 55.92 | 100.00 | 0.280 / 0.276 / 0.344 | 0.0001 | 1.0014 / 1.0004 / 0.9993 | same | 0.0 / 65535 | none; none | 4032×3024 vs 4032×3024 | 0,0 |
| TN_061202_1379.dng | EOS 30D, converted DNG | 15.79 | 22.81 | 46.10 | 25.893 / 7.066 / 16.748 | 99.9953 | 1.9514 / 1.3224 / 1.7322 | same | 0.0 / 3346 | 84,19 3504×2336; 74,12 3522×2348 | 3522×2348 vs 3522×2348 | 0,1 |
| TN_080213_8868.dng | EOS 30D, converted DNG, lossy JPEG previews | 15.88 | 24.75 | 51.87 | 16.833 / 4.939 / 17.071 | 99.1274 | 1.4339 / 1.1498 / 1.6171 | same | 0.0 / 4095 | 84,19 3504×2336; 74,12 3522×2348 | 3522×2348 vs 3522×2348 | 0,1 |
| TN_060615_0710.dng | EOS 350D DIGITAL, converted DNG | 14.03 | 17.77 | 54.03 | 51.297 / 12.236 / 20.916 | 100.0000 | 2.6083 / 1.3327 / 1.4440 | same | 0.0 / 4095 | 52,19 3456×2304; 42,14 3474×2314 | 3474×2314 vs 3474×2314 | -15,-16 |
| TN_090916_5034.dng | EOS 5D Mark II, converted DNG | 24.97 | 46.12 | 57.04 | 0.982 / 0.584 / 0.706 | 0.3599 | 1.0040 / 1.0041 / 1.0048 | same | 1024.0 / 15600 | 168,56 5616×3744; 158,51 5634×3753 | 5634×3753 vs 5634×3752 | 1,-3 |
| TN_120401_9925.dng | EOS 5D Mark II, converted DNG, lossy JPEG previews | 25.91 | 48.70 | 58.90 | 0.549 / 0.324 / 0.373 | 0.0672 | 1.0106 / 1.0141 / 1.0170 | same | 1024.0 / 15600 | 168,56 5616×3744; 158,51 5634×3753 | 5634×3753 vs 5634×3752 | 1,-1 |
| TN_141113_0192.CR2 | EOS 5D Mark III, CR2 | 23.80 | 44.23 | 46.14 | 1.338 / 0.772 / 1.079 | 0.3115 | 1.0246 / 1.0221 / 1.0171 | same | 2047.0 / 15321 | 140,96 5760×3840; 122,80 5796×3870 | 5796×3870 vs 5796×3870 | 0,0 |
| 5G4A9394-compressed-lossless.DNG | EOS 5D Mark III, converted DNG, lossless | 24.68 | 50.77 | 54.07 | 0.526 / 0.321 / 0.387 | 0.0398 | 1.0018 / 1.0043 / 1.0090 | same | 2047.0 / 15000 | 140,96 5760×3840; 122,80 5796×3870 | 5796×3870 vs 5796×3870 | 0,0 |
| 5G4A9394-compressed-lossy.DNG | EOS 5D Mark III, converted DNG, lossy | – |  |  |  |  |  |  |  |  |  |  |
| TN_140124_4350.dng | EOS 5D Mark III, converted DNG, lossy JPEG previews | 24.80 | 42.95 | 45.85 | 1.295 / 0.697 / 0.949 | 1.0696 | 1.0053 / 1.0053 / 1.0137 | same | 2047.0 / 15000 | 140,96 5760×3840; 122,80 5796×3870 | 5796×3870 vs 5796×3870 | 0,0 |
| 5G4A9394-uncompressed.DNG | EOS 5D Mark III, converted DNG, uncompressed | 24.68 | 50.77 | 54.07 | 0.526 / 0.321 / 0.387 | 0.0398 | 1.0018 / 1.0043 / 1.0090 | same | 2047.0 / 15000 | 140,96 5760×3840; 122,80 5796×3870 | 5796×3870 vs 5796×3870 | 0,0 |
| TN_100506_6069.dng | EOS 7D, converted DNG | 24.87 | 38.13 | 41.61 | 1.580 / 0.975 / 1.120 | 5.4071 | 1.0052 / 0.9986 / 1.0007 | same | 2047.0 / 13600 | 168,56 5184×3456; 158,51 5202×3465 | 5202×3465 vs 5202×3464 | 0,-1 |
| TN_120502_1378.dng | EOS 7D, converted DNG, lossy JPEG previews | 24.96 | 49.14 | 51.31 | 0.718 / 0.447 / 0.531 | 0.1024 | 1.0024 / 1.0028 / 1.0028 | same | 2048.0 / 13600 | 168,56 5184×3456; 158,51 5202×3465 | 5202×3465 vs 5202×3464 | 0,-1 |
| TN_160908_2093.CR2 | EOS 7D Mark II, CR2 | 27.86 | 28.44 | 46.86 | 5.450 / 5.442 / 5.546 | 28.6643 | 0.9148 / 0.9068 / 0.9047 | same | 2047.0 / 15092 | 84,50 5472×3648; 72,38 5496×3670 | 5496×3670 vs 5496×3670 | 0,0 |
| TN_160818_0765.dng | EOS 7D Mark II, converted DNG, lossy JPEG previews | 25.05 | 43.14 | 49.18 | 0.784 / 0.852 / 0.652 | 2.1812 | 1.0014 / 0.9942 / 1.0011 | same | 2048.0 / 12400 | 84,50 5472×3648; 72,38 5496×3670 | 5496×3670 vs 5496×3670 | 0,0 |
| Canon-90D-RAW-ISO-100.CR3 | EOS 90D, CR3 RAW | 20.55 | 29.26 | 55.10 | 5.371 / 5.669 / 6.298 | 30.5484 | 1.2719 / 1.2710 / 1.2696 | same | 512.0 / 13036 | 156,84 6960×4640; 144,72 6982×4658 | 6982×4658 vs 6984×4660 | -1,-2 |
| Canon-90D-cRAW-ISO-100.CR3 | EOS 90D, CR3 cRAW | 20.63 | 29.92 | 55.56 | 4.493 / 4.997 / 6.217 | 29.0638 | 1.2752 / 1.2715 / 1.2670 | same | 512.0 / 13036 | 156,84 6960×4640; 144,72 6982×4658 | 6982×4658 vs 6984×4660 | -1,-2 |
| Canon_EOS_R5_RAW_ISO_100_crop_nodual.CR3 | EOS R5, CR3 RAW, crop | 22.44 | 38.69 | 59.49 | 2.504 / 1.952 / 1.254 | 5.2221 | 1.1859 / 1.1881 / 1.1947 | same | 510.0 / 14008 | 144,108 5088×3392; 128,96 5118×3414 | 5118×3414 vs 5087×3391 | -16,-12 |
| Canon_EOS_R5_RAW_ISO_100_crop_dual.CR3 | EOS R5, CR3 RAW, crop, dual pixel | 22.36 | 38.40 | 59.82 | 2.505 / 1.982 / 1.308 | 5.4548 | 1.1860 / 1.1882 / 1.1956 | same | 512.0 / 14008 | 144,108 5088×3392; 128,96 5118×3414 | 5118×3414 vs 5087×3391 | -16,-14 |
| Canon_EOS_R5_RAW_ISO_100_nocrop_nodual.CR3 | EOS R5, CR3 RAW, full frame | 22.62 | 39.15 | 60.37 | 2.049 / 1.820 / 1.244 | 4.5103 | 1.1877 / 1.1891 / 1.1957 | same | 510.0 / 14008 | 144,112 8192×5464; 132,100 8214×5478 | 8214×5478 vs 8191×5463 | -12,-11 |
| Canon_EOS_R5_RAW_ISO_100_nocrop_dual.CR3 | EOS R5, CR3 RAW, full frame, dual pixel | 22.55 | 39.24 | 59.86 | 2.117 / 1.833 / 1.198 | 4.5281 | 1.1873 / 1.1890 / 1.1971 | same | 512.0 / 14008 | 144,112 8192×5464; 132,100 8214×5478 | 8214×5478 vs 8191×5463 | -12,-13 |
| Canon_EOS_R5_CRAW_ISO_100_crop_nodual.CR3 | EOS R5, CR3 cRAW, crop | 22.34 | 38.58 | 60.42 | 2.380 / 1.979 / 1.338 | 5.0628 | 1.1862 / 1.1883 / 1.1948 | same | 510.0 / 14008 | 144,108 5088×3392; 128,96 5118×3414 | 5118×3414 vs 5087×3391 | -16,-16 |
| Canon_EOS_R5_CRAW_ISO_100_crop_dual.CR3 | EOS R5, CR3 cRAW, crop, dual pixel | 22.42 | 38.24 | 60.13 | 2.504 / 1.957 / 1.292 | 5.7836 | 1.1859 / 1.1884 / 1.1940 | same | 512.0 / 14008 | 144,108 5088×3392; 128,96 5118×3414 | 5118×3414 vs 5087×3391 | -16,-14 |
| Canon_EOS_R5_CRAW_ISO_100_nocrop_nodual.CR3 | EOS R5, CR3 cRAW, full frame | 22.52 | 39.01 | 60.37 | 2.226 / 1.880 / 1.188 | 4.8835 | 1.1867 / 1.1890 / 1.1970 | same | 510.0 / 14008 | 144,112 8192×5464; 132,100 8214×5478 | 8214×5478 vs 8191×5463 | -12,-11 |
| Canon_EOS_R5_CRAW_ISO_100_nocrop_dual.CR3 | EOS R5, CR3 cRAW, full frame, dual pixel | 22.55 | 39.05 | 60.50 | 2.130 / 1.863 / 1.210 | 4.8784 | 1.1871 / 1.1890 / 1.1962 | same | 512.0 / 14008 | 144,112 8192×5464; 132,100 8214×5478 | 8214×5478 vs 8191×5463 | -12,-13 |
| Canon_EOS_R6_RAW_ISO_100_crop_nodual.CR3 | EOS R6, CR3 RAW, crop | 21.44 | 33.21 | 58.46 | 5.622 / 3.481 / 2.916 | 25.4002 | 1.1790 / 1.1795 / 1.1808 | same | 512.0 / 14008 | 156,108 3408×2272; 144,96 3430×2286 | 3430×2286 vs 3407×2271 | -9,-16 |
| Canon_EOS_R6_RAW_ISO_100_nocrop_nodual.CR3 | EOS R6, CR3 RAW, full frame | 21.61 | 33.75 | 57.79 | 4.554 / 3.709 / 3.297 | 12.7466 | 1.1812 / 1.1820 / 1.1827 | same | 512.0 / 14008 | 84,50 5472×3648; 72,38 5494×3662 | 5494×3662 vs 5496×3670 | -1,-1 |
| Canon_EOS_R6_CRAW_ISO_100_crop_nodual.CR3 | EOS R6, CR3 cRAW, crop | 21.39 | 32.91 | 57.99 | 5.676 / 3.549 / 2.997 | 26.3248 | 1.1794 / 1.1802 / 1.1816 | same | 512.0 / 14008 | 156,108 3408×2272; 144,96 3430×2286 | 3430×2286 vs 3407×2271 | -11,-16 |
| Canon_EOS_R6_CRAW_ISO_100_nocrop_nodual.CR3 | EOS R6, CR3 cRAW, full frame | 21.61 | 33.82 | 57.81 | 4.569 / 3.712 / 3.284 | 12.6965 | 1.1811 / 1.1821 / 1.1828 | same | 512.0 / 14008 | 84,50 5472×3648; 72,38 5494×3662 | 5494×3662 vs 5496×3670 | -1,-1 |
| TN_160617_8048.dng | EOS-1D X Mark II, converted DNG, lossy JPEG previews | 24.58 | 39.78 | 46.49 | 1.993 / 1.304 / 1.818 | 1.9760 | 1.0033 / 1.0028 / 1.0052 | same | 2048.0 / 14888 | 84,50 5472×3648; 72,38 5496×3670 | 5496×3670 vs 5496×3670 | 0,1 |
| TN_090805_0298.dng | EOS-1Ds Mark III, converted DNG | 9.56 | 15.05 | 53.96 | 72.410 / 14.152 / 24.240 | 99.4280 | 5.0013 / 1.7307 / 2.2286 | same | 0.0 / 15100 | 72,25 5616×3744; 62,20 5640×3752 | 5640×3752 vs 5640×3752 | 1,0 |
| TN_101120_1645.dng | PowerShot G12, converted DNG | 25.74 | 44.60 | 46.72 | 1.047 / 0.801 / 1.007 | 0.7202 | 0.9999 / 0.9999 / 0.9996 | same | 128.1 / 4000 | 72,24 3648×2736; 52,12 3684×2760 | 3684×2760 vs 3684×2760 | 0,0 |
| TN_120407_0037.dng | PowerShot G12, converted DNG, lossy JPEG previews | 25.02 | 40.40 | 47.99 | 0.813 / 1.042 / 0.643 | 1.7898 | 1.0019 / 0.9883 / 1.0026 | same | 128.2 / 4000 | 72,24 3648×2736; 52,12 3684×2760 | 3684×2760 vs 3684×2760 | 0,0 |
| TN_160120_9827.DNG | FC300X, DNG from the camera | 27.04 | 32.81 | 42.75 | 2.001 / 2.385 / 2.779 | 9.2671 | 0.9966 / 0.9857 / 1.0130 | same | 800.0 / 16383 | 4,4 3992×2992; 0,0 4000×3000 | 4000×3000 vs 4000×3000 | 0,0 |
| TN_160913_3062.DNG | FC330, DNG from the camera | 24.68 | 35.65 | 45.01 | 1.499 / 0.922 / 1.304 | 2.6202 | 1.0333 / 1.0063 / 0.9948 | same | 800.0 / 16383 | 4,4 3992×2992; 0,0 4000×3000 | 4000×3000 vs 4000×3000 | 0,0 |
| TN_110611_6855.dng | FinePix X100, converted DNG | 24.81 | 31.48 | 52.53 | 0.706 / 2.056 / 2.595 | 9.9174 | 0.9965 / 0.9665 / 1.0450 | same | 254.0 / 4000 | 78,11 4288×2848; 68,0 4310×2870 | 4310×2870 vs 4310×2870 | 0,0 |
| TN_150916_4480.dng | X-T1, converted DNG, lossy JPEG previews | 23.89 | 36.85 | 57.08 | 2.040 / 1.921 / 2.020 | 6.9467 | 1.0030 / 1.0026 / 1.0018 | same | 1024.0 / 16383 | 20,16 4896×3264; 0,0 4936×3296 | 4936×3296 vs 4936×3296 | -1,0 |
| TN_181120_9328.dng | LYA-L29, DNG from the camera, uncompressed | 25.05 | 30.95 | 51.95 | 2.464 / 2.442 / 0.550 | 10.7086 | 1.0375 / 0.9561 / 0.9970 | same | 256.0 / 4095 | 8,8 7280×5456; 0,0 7296×5472 | 7296×5472 vs 7296×5472 | 0,0 |
| TN_081129_5646.dng | D700, converted DNG | 24.46 | 41.44 | 51.93 | 0.586 / 0.347 / 0.574 | 0.9918 | 0.9984 / 1.0078 / 1.0171 | same | 0.0 / 15892 | 13,6 4256×2832; 0,0 4284×2844 | 4284×2844 vs 4284×2844 | 0,0 |
| Nikon-D850-12bit-compressed.NEF | D850, NEF 12-bit compressed | 24.19 | 46.09 | 56.36 | 0.612 / 0.809 / 0.949 | 0.0902 | 1.0650 / 1.0650 / 1.0611 | same | 100.0 / 3880 | 16,8 8256×5504; 0,0 8288×5520 | 8288×5520 vs 8288×5520 | 0,0 |
| Nikon-D850-12bit-lossless-compressed.NEF | D850, NEF 12-bit lossless | 24.29 | 46.40 | 56.68 | 0.568 / 0.773 / 0.898 | 0.0779 | 1.0586 / 1.0628 / 1.0577 | same | 100.0 / 3880 | 16,8 8256×5504; 0,0 8288×5520 | 8288×5520 vs 8288×5520 | 0,0 |
| Nikon-D850-12bit-uncompressed.NEF | D850, NEF 12-bit uncompressed | 24.11 | 46.17 | 56.58 | 0.648 / 0.804 / 0.947 | 0.0826 | 1.0728 / 1.0662 / 1.0634 | same | 100.0 / 3880 | 16,8 8256×5504; 0,0 8288×5520 | 8288×5520 vs 8288×5520 | 0,0 |
| Nikon-D850-14bit-compressed.NEF | D850, NEF 14-bit compressed | – |  |  |  |  |  |  |  |  |  |  |
| Nikon-D850-14bit-lossless-compressed.NEF | D850, NEF 14-bit lossless | 24.11 | 46.10 | 56.53 | 0.637 / 0.809 / 0.949 | 0.0858 | 1.0692 / 1.0654 / 1.0620 | same | 400.0 / 15520 | 16,8 8256×5504; 0,0 8288×5520 | 8288×5520 vs 8288×5520 | 0,0 |
| Nikon-D850-14bit-uncompressed.NEF | D850, NEF 14-bit uncompressed | 24.06 | 46.02 | 56.47 | 0.662 / 0.818 / 0.965 | 0.0862 | 1.0727 / 1.0663 / 1.0634 | same | 400.0 / 15520 | 16,8 8256×5504; 0,0 8288×5520 | 8288×5520 vs 8288×5520 | 0,0 |
| Nikon-D850-medium.NEF | D850, NEF medium | 24.31 | 46.81 | 59.72 | 0.516 / 0.755 / 0.852 | 0.0173 | 1.0580 / 1.0630 / 1.0579 | same | 100.0 / 3880 | 15,5 7074×4716; 0,0 7104×4728 | 7104×4728 vs 7104×4728 | 0,0 |
| Nikon-D850-small.NEF | D850, NEF small | 24.21 | 45.10 | 59.65 | 0.722 / 0.922 / 1.008 | 0.3970 | 1.0574 / 1.0625 / 1.0569 | same | 100.0 / 3880 | 12,4 6192×4128; 0,0 6216×4136 | 6216×4136 vs 6216×4136 | 0,-1 |
| DSC_0750.NEF | Z 6, NEF | 23.49 | 40.55 | 58.72 | 2.179 / 1.573 / 1.285 | 2.1081 | 1.0617 / 1.0638 / 1.0656 | same | 1008.0 / 15520 | 8,8 6048×4024; 0,0 6064×4040 | 6064×4040 vs 6064×4040 | -1,1 |
| Nikon_-_NIKON_Z_9_-_14bit_compressed_(Lossless).NEF | Z 9, NEF 14-bit lossless | 23.94 | 44.38 | 53.34 | 0.971 / 0.924 / 0.980 | 0.4192 | 1.0656 / 1.0659 / 1.0657 | same | 1008.0 / 15520 | 12,8 8256×5504; 0,0 8280×5520 | 8280×5520 vs 8280×5520 | 0,0 |
| Nikon_-_NIKON_Z_9_-_14bit_compressed_(Lossy_High_Efficiency).NEF | Z 9, NEF High Efficiency | – |  |  |  |  |  |  |  |  |  |  |
| Nikon_-_NIKON_Z_9_-_14bit_compressed_(Lossy_High_Efficiency_Star).NEF | Z 9, NEF High Efficiency star | – |  |  |  |  |  |  |  |  |  |  |
| TN_140424_9545.dng | Lumia 1020, DNG from the camera, uncompressed | 23.30 | 35.84 | 38.24 | 2.736 / 1.423 / 2.769 | 12.8698 | 1.0073 / 1.0138 / 1.0091 | same | 0.0 / 1023 | 0,0 7152×5360; none | 7152×5360 vs 7152×5360 | 0,0 |
| TN_140512_0356.dng | Lumia 1020, converted DNG, lossy JPEG previews | 25.33 | 37.17 | 39.48 | 2.237 / 1.189 / 2.318 | 9.7069 | 1.0012 / 1.0012 / 1.0002 | same | 0.0 / 1023 | 0,0 7152×5360; 0,0 7152×5360 | 7152×5360 vs 7152×5360 | 0,0 |
| PANA2370_1x1.RW2 | DC-G9, RW2 1:1 | 24.47 | 51.06 | 54.13 | 0.568 / 0.349 / 0.423 | 0.0291 | 1.0039 / 1.0057 / 1.0065 | same | 143.0 / 4095 | 12,8 5184×3888; 12,8 5184×3888 | 5184×3888 vs 5208×3904 | 12,8 |
| P1000476.RW2 | DC-G9, RW2 4:3 | 24.36 | 37.75 | 42.96 | 0.832 / 0.830 / 0.620 | 3.5918 | 1.0151 / 0.9817 / 1.0148 | same | 127.0 / 4095 | 12,8 5184×3888; 12,8 5184×3888 | 5184×3888 vs 5208×3904 | 12,8 |
| P1000019.RW2 | DC-G9M2, RW2 | 24.95 | 45.53 | 49.52 | 0.961 / 0.560 / 0.833 | 0.6810 | 1.0028 / 1.0021 / 1.0010 | same | 2048.0 / 65535 | 4,4 5776×4336; 4,4 5776×4336 | 5776×4336 vs 5784×4344 | 4,4 |
| P1000022.RW2 | DC-G9M2, RW2 high resolution (146 MB) | 25.01 | 46.49 | 54.76 | 0.929 / 0.594 / 0.826 | 0.2008 | 1.0025 / 1.0019 / 1.0009 | same | 2048.0 / 65535 | 4,4 11552×8672; 4,4 11552×8672 | 11552×8672 vs 11544×8664 | -3,-4 |
| 1-1.RW2 | DC-GH6, RW2 1:1 | 24.49 | 42.63 | 45.94 | 1.197 / 0.699 / 0.927 | 2.5248 | 1.0096 / 1.0033 / 1.0079 | same | 2048.0 / 65535 | 8,8 5776×4336; 8,8 5776×4336 | 5776×4336 vs 5792×4352 | 8,8 |
| 4-3.RW2 | DC-GH6, RW2 4:3 | 24.50 | 42.79 | 46.12 | 1.194 / 0.692 / 0.906 | 2.4154 | 1.0086 / 1.0031 / 1.0077 | same | 2048.0 / 65535 | 8,8 5776×4336; 8,8 5776×4336 | 5776×4336 vs 5792×4352 | 8,8 |
| P1000077.RW2 | DC-S1R, RW2 | 23.93 | 32.87 | 51.63 | 2.265 / 2.124 / 1.903 | 5.9321 | 0.9952 / 0.9927 / 0.9924 | same | 510.0 / 16380 | 12,24 8368×5584; 12,24 8368×5584 | 8368×5584 vs 8392×5620 | 14,16 |
| P1126458_mechanical.RW2 | DC-S5M2, RW2 | 24.63 | 32.12 | 44.60 | 2.738 / 1.326 / 2.016 | 8.3878 | 1.0295 / 0.9923 / 0.9719 | same | 512.0 / 16383 | 4,4 6000×4000; 4,4 6000×4000 | 6000×4000 vs 6008×4008 | 4,4 |
| P1126473_96MP.RW2 | DC-S5M2, RW2 96 Mpix multi-shot | 24.94 | 34.11 | 50.96 | 1.851 / 0.927 / 1.433 | 4.9708 | 1.0161 / 0.9959 / 0.9787 | same | 512.0 / 16383 | 4,4 12000×8000; 4,4 12000×8000 | 12000×8000 vs 12008×8008 | 4,4 |
| P1240231.RW2 | DMC-GM1, RW2 | 24.15 | 40.23 | 46.37 | 1.078 / 1.053 / 2.069 | 3.5065 | 1.0506 / 1.0423 / 1.0362 | same | 143.0 / 3956 | 8,8 4592×3448; 8,8 4592×3448 | 4592×3448 vs 4608×3464 | 8,8 |
| P1240240.RW2 | DMC-GM1, RW2 | 23.91 | 36.23 | 44.49 | 3.110 / 2.038 / 2.384 | 12.0897 | 1.0386 / 1.0379 / 1.0374 | same | 143.0 / 3956 | 8,8 4592×3448; 8,8 4592×3448 | 4592×3448 vs 4608×3464 | 8,9 |
| P1240260.RW2 | DMC-GM1, RW2 | 24.28 | 39.70 | 45.58 | 1.467 / 0.983 / 1.264 | 2.7209 | 1.0382 / 1.0414 / 1.0488 | same | 143.0 / 3956 | 8,8 4592×3448; 8,8 4592×3448 | 4592×3448 vs 4608×3464 | 8,8 |
| IMGP2836.DNG | 645Z, DNG from the camera | 24.93 | 42.32 | 45.36 | 0.908 / 0.597 / 0.813 | 2.5910 | 1.0027 / 1.0008 / 1.0005 | same | 1.0 / 16316 | 58,8 8256×6192; 52,4 8268×6200 | 8268×6200 vs 8268×6200 | 0,0 |
| IMGP2837.PEF | 645Z, PEF | 17.90 | 21.45 | 45.45 | 9.613 / 9.617 / 11.069 | 32.6252 | 1.0060 / 1.0095 / 1.0150 | same | 1.0 / 16316 | 58,8 8256×6192; 58,8 8256×6192 | 8256×6192 vs 8384×6208 | 16,9 |
| _IMG2387.DNG | K-1 Mark II, DNG from the camera | 25.51 | 49.97 | 52.62 | 0.606 / 0.434 / 0.536 | 0.0353 | 1.0005 / 1.0002 / 0.9997 | same | 64.0 / 16318 | 14,28 7360×4912; 6,18 7376×4932 | 7376×4932 vs 7376×4932 | 0,0 |
| _IMG2388.PEF | K-1 Mark II, PEF | 25.17 | 41.43 | 51.85 | 2.145 / 1.419 / 0.623 | 1.7174 | 1.0252 / 1.0202 / 1.0066 | same | 64.0 / 16315 | 14,28 7360×4912; 6,18 7376×4932 | 7376×4932 vs 7376×4932 | 0,0 |
| _IMG2393.PEF | K-1 Mark II, PEF multi-frame (169 MB) | 25.14 | 41.84 | 51.63 | 2.020 / 1.353 / 0.618 | 0.9828 | 1.0261 / 1.0205 / 1.0066 | same | 64.0 / 16315 | 14,28 7360×4912; 6,18 7376×4932 | 7376×4932 vs 7376×4932 | 0,0 |
| _K1I9785.PEF | K-1 Mark II, PEF small (24 MB) | 24.22 | 40.85 | 49.70 | 1.841 / 1.249 / 0.720 | 2.2316 | 1.0609 / 1.0353 / 1.0119 | same | 64.0 / 16315 | 14,28 4800×3200; 6,18 4816×3220 | 4816×3220 vs 4832×3220 | 6,0 |
| _IMG0114.DNG | K-3 Mark III, DNG from the camera | 26.32 | 44.64 | 51.32 | 1.149 / 0.743 / 0.910 | 0.2849 | 0.9991 / 0.9990 / 0.9985 | same | 64.0 / 16379 | 54,58 6192×4128; 26,34 6224×4160 | 6224×4160 vs 6224×4160 | 0,1 |
| IMGP9854.PEF | K-3 Mark III, PEF | 25.06 | 42.20 | 51.66 | 0.814 / 0.554 / 0.375 | 1.6947 | 1.0078 / 0.9947 / 0.9993 | same | 256.0 / 16375 | 54,58 6192×4128; 26,34 6224×4160 | 6224×4160 vs 6224×4160 | 0,0 |
| IMGP9855.PEF | K-3 Mark III, PEF multi-frame (121 MB) | 25.03 | 40.29 | 47.28 | 0.897 / 0.667 / 0.449 | 2.3042 | 1.0083 / 0.9934 / 0.9996 | same | 256.0 / 16375 | 54,58 6192×4128; 26,34 6224×4160 | 6224×4160 vs 6224×4160 | 0,0 |
| IMGP0236.DNG | KP, DNG from the camera | 26.01 | 47.00 | 49.86 | 0.769 / 0.502 / 0.731 | 0.3413 | 1.0017 / 1.0000 / 0.9993 | same | 128.0 / 16254 | 60,44 6016×4000; 54,28 6028×4032 | 6028×4032 vs 6028×4032 | 0,0 |
| IMGP0237.PEF | KP, PEF | 25.31 | 38.36 | 48.97 | 3.268 / 1.504 / 1.263 | 7.9628 | 1.0632 / 1.0247 / 1.0159 | same | 128.0 / 16254 | 60,44 6016×4000; 54,28 6028×4032 | 6028×4032 vs 6028×4032 | 0,0 |
| TN_110101_2284.dng | GR DIGITAL 3, DNG from the camera | 24.71 | 39.49 | 51.43 | 0.630 / 0.379 / 0.630 | 0.2923 | 1.0052 / 1.0079 / 1.0190 | same | 0.0 / 4095 | 12,6 3648×2736; 0,0 3672×2748 | 3672×2748 vs 3672×2748 | 0,0 |
| TN_101217_1696.DNG | GR DIGITAL 3, DNG from the camera, uncompressed | 24.85 | 36.28 | 46.51 | 1.081 / 0.711 / 1.066 | 0.8070 | 1.0020 / 1.0023 / 1.0063 | same | 0.0 / 4095 | 12,6 3648×2736; none | 3672×2748 vs 3672×2748 | 0,0 |
| TN_180807_7778.DNG | GR II, DNG from the camera | 24.13 | 30.00 | 40.42 | 3.457 / 2.595 / 1.802 | 13.8052 | 1.0597 / 0.9609 / 0.9846 | same | 0.0 / 4095 | 8,8 4928×3264; 0,0 4944×3280 | 4944×3280 vs 4944×3280 | 0,0 |
| TN002512.DNG | GR III, DNG from the camera | 24.97 | 39.74 | 44.34 | 1.508 / 0.837 / 1.073 | 5.0942 | 1.0064 / 0.9999 / 1.0002 | same | 64.0 / 16314 | 68,40 6000×4000; 58,28 6020×4024 | 6020×4024 vs 6020×4024 | 0,0 |
| TN_101217_1726.DNG | GXR A12, DNG from the camera, uncompressed | 24.74 | 54.41 | 57.75 | 0.362 / 0.201 / 0.246 | 0.0350 | 1.0136 / 1.0164 / 1.0160 | same | 0.0 / 4095 | 7,7 3776×2832; none | 3792×2846 vs 3792×2846 | 0,0 |
| TN_190914_4415.ARW | DSC-RX100M7, ARW compressed | 23.66 | 38.08 | 47.92 | 2.107 / 1.781 / 1.597 | 6.5439 | 1.0694 / 1.0596 / 1.0584 | same | 800.0 / 15360 | 12,12 5472×3648; none | 5504×3672 vs 5496×3672 | 0,0 |
| TN005701.ARW | ILCE-1, ARW compressed | 23.16 | 36.26 | 45.99 | 3.082 / 2.505 / 2.725 | 13.1255 | 1.0714 / 1.0719 / 1.0716 | same | 512.0 / 15360 | 12,12 8640×5760; none | 8672×5784 vs 8660×5784 | 0,1 |
| TN005956.ARW | ILCE-1, ARW compressed | 23.67 | 36.88 | 46.68 | 2.584 / 2.068 / 2.136 | 12.0796 | 1.0713 / 1.0720 / 1.0720 | same | 512.0 / 15360 | 12,12 8640×5760; none | 8672×5784 vs 8660×5784 | 0,1 |
| TN006331.ARW | ILCE-1, ARW compressed | 22.89 | 34.12 | 42.10 | 4.505 / 3.228 / 3.316 | 24.6202 | 1.0706 / 1.0710 / 1.0715 | same | 512.0 / 15360 | 12,12 8640×5760; none | 8672×5784 vs 8660×5784 | 0,1 |
| _TN06632.ARW | ILCE-1, ARW compressed | 23.17 | 37.03 | 46.65 | 3.039 / 2.367 / 2.419 | 9.6865 | 1.0711 / 1.0717 / 1.0720 | same | 512.0 / 15360 | 12,12 8640×5760; none | 8672×5784 vs 8660×5784 | 0,1 |
| _TN06645.ARW | ILCE-1, ARW lossless compressed (APS-C, M; 5616x3744) | 23.14 | 36.26 | 46.19 | 3.324 / 2.630 / 2.671 | 12.9819 | 1.0717 / 1.0713 / 1.0720 | same | 512.0 / 15360 | 12,12 5616×3744; 0,0 5640×3768 | 5640×3768 vs 5636×3768 | 0,1 |
| _TN06646.ARW | ILCE-1, ARW lossless compressed (APS-C, S; 4320x2880) | 21.70 | 32.18 | 100.00 | 5.180 / 5.015 / 4.875 | 35.7397 | 1.1547 / 1.1546 / 1.1554 | 1.0000 1.0000 1.0000 vs 2.8350 1.0000 1.5332 | 1024.0 / 15360 | 8,8 4320×2880; 0,0 4336×2896 | 4608×3072 vs 4332×2892 | 0,-1 |
| _TN06629.ARW | ILCE-1, ARW lossless compressed (L) | 23.09 | 36.55 | 46.84 | 3.296 / 2.428 / 2.503 | 12.3701 | 1.0724 / 1.0719 / 1.0726 | same | 512.0 / 15360 | 12,12 8640×5760; 0,0 8664×5784 | 8664×5784 vs 8660×5784 | 1,1 |
| _TN06630.ARW | ILCE-1, ARW lossless compressed (M) | 21.75 | 32.47 | 100.00 | 4.624 / 4.554 / 4.442 | 29.4064 | 1.1558 / 1.1581 / 1.1562 | 1.0000 1.0000 1.0000 vs 2.8359 1.0000 1.5322 | 1024.0 / 15360 | 6,6 5616×3744; 0,0 5628×3756 | 5632×4096 vs 5628×3756 | 0,-1 |
| _TN06631.ARW | ILCE-1, ARW lossless compressed (S) | 21.86 | 33.38 | 100.00 | 4.318 / 4.240 / 4.163 | 24.2981 | 1.1564 / 1.1573 / 1.1568 | 1.0000 1.0000 1.0000 vs 2.8291 1.0000 1.5371 | 1024.0 / 15360 | 6,6 4320×2880; 0,0 4332×2892 | 4608×3072 vs 4332×2892 | 0,0 |
| _TN06628.ARW | ILCE-1, ARW uncompressed 14-bit | 23.18 | 37.01 | 46.62 | 3.069 / 2.388 / 2.442 | 9.8667 | 1.0724 / 1.0718 / 1.0725 | same | 512.0 / 15360 | 12,12 8640×5760; none | 8672×5784 vs 8660×5784 | 0,1 |
| _TN06641.ARW | ILCE-1, ARW uncompressed 14-bit (APS-C) | 23.23 | 37.71 | 47.46 | 2.700 / 2.075 / 2.143 | 8.4718 | 1.0730 / 1.0722 / 1.0728 | same | 512.0 / 15360 | 12,12 5616×3744; none | 5664×3768 vs 5636×3768 | 0,1 |
| TN_180418_3969.ARW | ILCE-7M3, ARW compressed | 23.24 | 41.06 | 53.40 | 1.569 / 1.559 / 1.778 | 0.2938 | 1.0735 / 1.0733 / 1.0724 | same | 512.0 / 15360 | 12,12 6000×4000; 0,0 6048×4024 | 6048×4024 vs 6024×4024 | 0,0 |
| ILCE-7M4_DSC06681_APS-C-Raw-Compressed.ARW | ILCE-7M4, ARW compressed, APS-C | 23.15 | 38.26 | 45.71 | 2.141 / 2.131 / 1.516 | 5.4290 | 1.0798 / 1.0775 / 1.0529 | same | 512.0 / 15360 | 44,30 4608×3072; 0,0 4736×3132 | 4736×3132 vs 4692×3132 | 0,0 |
| ILCE-7M4_DSC06677_FullFrame-Raw-Compressed.ARW | ILCE-7M4, ARW compressed, full frame | 23.25 | 37.43 | 44.67 | 2.101 / 2.159 / 1.436 | 4.7774 | 1.0738 / 1.0705 / 1.0462 | same | 512.0 / 15360 | 12,8 7008×4672; 0,0 7040×4688 | 7040×4688 vs 7028×4688 | 0,0 |
| ILCE-7M4_DSC06674_FullFrame-LossLess-Compressed-Large.ARW | ILCE-7M4, ARW lossless (L), full frame | 23.22 | 38.88 | 48.68 | 2.047 / 2.136 / 1.373 | 3.1393 | 1.0771 / 1.0743 / 1.0529 | same | 512.0 / 15360 | 12,8 7008×4672; 0,0 7032×4688 | 7032×4688 vs 7028×4688 | 0,0 |
| ILCE-7M4_DSC06679_APS-C-LossLess-Medium.ARW | ILCE-7M4, ARW lossless (M), APS-C | 23.14 | 37.91 | 45.33 | 2.346 / 2.269 / 1.621 | 6.3141 | 1.0815 / 1.0779 / 1.0543 | same | 512.0 / 15360 | 44,30 4608×3072; 0,0 4696×3132 | 4696×3132 vs 4624×3080 | 0,0 |
| ILCE-7M4_DSC06675_FullFrame-LossLess-Compressed-Medium.ARW | ILCE-7M4, ARW lossless (M), full frame | 21.83 | 33.15 | 100.00 | 3.683 / 4.103 / 2.640 | 12.6720 | 1.1544 / 1.1590 / 1.1280 | 1.0000 1.0000 1.0000 vs 2.3682 1.0000 1.7734 | 1024.0 / 15360 | 8,4 4608×3072; 0,0 4624×3080 | 5120×3584 vs 4624×3080 | 0,0 |
| ILCE-7M4_DSC06680_APS-C-LossLess-Small.ARW | ILCE-7M4, ARW lossless (S), APS-C | 21.91 | 34.08 | 100.00 | 3.761 / 4.162 / 2.626 | 16.4056 | 1.1620 / 1.1627 / 1.1361 | 1.0000 1.0000 1.0000 vs 2.3604 1.0000 1.8115 | 1024.0 / 15360 | 32,22 3504×2336; 0,0 3568×2380 | 3584×2560 vs 3516×2344 | 0,0 |
| ILCE-7M4_DSC06676_FullFrame-LossLess-Compressed-Small.ARW | ILCE-7M4, ARW lossless (S), full frame | 21.86 | 33.65 | 100.00 | 3.714 / 4.080 / 2.679 | 12.7478 | 1.1566 / 1.1596 / 1.1310 | 1.0000 1.0000 1.0000 vs 2.3662 1.0000 1.7578 | 1024.0 / 15360 | 6,4 3504×2336; 0,0 3516×2344 | 3584×2560 vs 3516×2344 | 0,0 |
| ILCE-7M4_DSC06678_APS-C-Raw-Uncompressed.ARW | ILCE-7M4, ARW uncompressed, APS-C | 23.17 | 38.11 | 46.16 | 2.283 / 2.267 / 1.701 | 6.2620 | 1.0800 / 1.0774 / 1.0573 | same | 512.0 / 15360 | 44,30 4608×3072; 0,0 4736×3132 | 4736×3132 vs 4692×3132 | 0,0 |
| ILCE-7M4_DSC06673_FullFrame-Raw-Uncompressed.ARW | ILCE-7M4, ARW uncompressed, full frame | 23.20 | 38.12 | 45.87 | 2.241 / 2.183 / 1.361 | 4.0709 | 1.0792 / 1.0760 / 1.0481 | same | 512.0 / 15360 | 12,8 7008×4672; 0,0 7040×4688 | 7040×4688 vs 7028×4688 | 0,0 |
| TN_171118_7723.ARW | ILCE-7RM2, ARW compressed | 23.28 | 38.85 | 45.29 | 2.062 / 1.622 / 1.596 | 5.3926 | 1.0628 / 1.0605 / 1.0604 | same | 512.0 / 15360 | 8,8 7952×5304; 0,0 7968×5320 | 7968×5320 vs 7968×5320 | 0,0 |
| TN_170322_4215.ARW | ILCE-7RM2, ARW uncompressed 14-bit | 23.15 | 39.06 | 57.16 | 2.209 / 1.954 / 1.933 | 2.4904 | 1.0713 / 1.0709 / 1.0707 | same | 512.0 / 15360 | 8,8 7952×5304; 0,0 7968×5320 | 7968×5320 vs 7968×5320 | -4,-15 |
| TN_180313_2445.dng | ILCE-7RM2, converted DNG, Deflate (floating point) | 24.84 | 58.10 | 100.00 | 0.151 / 0.131 / 0.141 | 0.0097 | 1.0163 / 1.0142 / 1.0193 | same | 0.0 / 32768 | 0,0 5304×7952; none | 5304×7952 vs 5304×7952 | 0,0 |
| TN_171124_8220.ARW | ILCE-7RM3, ARW compressed | 23.22 | 33.92 | 56.16 | 1.926 / 2.250 / 2.838 | 3.0571 | 1.0599 / 1.0663 / 1.0840 | same | 512.0 / 15360 | 8,8 7952×5304; none | 8000×5320 vs 7968×5320 | 2,1 |
| TN100423.ARW | ILCE-7RM4A, ARW compressed | 24.65 | 41.11 | 51.29 | 0.956 / 0.897 / 1.002 | 5.2476 | 1.0812 / 1.0744 / 1.0745 | same | 512.0 / 15360 | 32,20 9504×6336; none | 9600×6376 vs 9568×6376 | 0,0 |
| TN100424.ARW | ILCE-7RM4A, ARW compressed | 24.66 | 41.36 | 51.74 | 0.928 / 0.884 / 0.982 | 4.9869 | 1.0810 / 1.0749 / 1.0748 | same | 512.0 / 15360 | 32,20 9504×6336; none | 9600×6376 vs 9568×6376 | 0,0 |
| TN100433.ARW | ILCE-7RM4A, ARW compressed | 23.30 | 39.93 | 51.27 | 1.624 / 1.563 / 1.333 | 4.6157 | 1.0742 / 1.0728 / 1.0737 | same | 512.0 / 15360 | 32,20 9504×6336; none | 9600×6376 vs 9568×6376 | 0,0 |
| IMG_20261016_083058.dng | 17 Ultra, DNG from the phone (rear tele) | 24.61 | 40.02 | 50.57 | 1.390 / 1.117 / 1.412 | 3.4369 | 1.0087 / 0.9981 / 1.0054 | same | 64.0 / 1023 | 8,8 4064×3056; 0,0 4080×3072 | 4080×3072 vs 4080×3072 | 0,1 |
| IMG_20261016_083023.dng | 17 Ultra, DNG from the phone (rear ultrawide) | 26.34 | 42.72 | 45.54 | 0.999 / 0.490 / 0.909 | 2.0409 | 0.9664 / 1.0000 / 0.9893 | same | 63.9 / 1023 | 8,8 4080×3056; 0,0 4096×3072 | 4096×3072 vs 4096×3072 | 0,0 |
| IMG_20261016_082936.dng | 17 Ultra, DNG from the phone (rear wide) | 25.34 | 39.65 | 42.83 | 1.117 / 0.539 / 1.078 | 4.1215 | 1.0122 / 1.0015 / 1.0020 | same | 64.0 / 1023 | 8,8 4080×3056; 0,0 4096×3072 | 4096×3072 vs 4096×3072 | 0,0 |
| IMG_20261026_062851.dng | 17 Ultra, DNG from the phone (rear wide) | 24.95 | 48.88 | 50.89 | 0.615 / 0.329 / 0.600 | 0.1228 | 1.0050 / 1.0085 / 1.0077 | same | 64.0 / 1023 | 8,8 4080×3056; 0,0 4096×3072 | 4096×3072 vs 4096×3072 | 0,0 |
| IMG_20261026_084628.dng | 17 Ultra, DNG from the phone (rear wide) | 25.22 | 47.68 | 49.92 | 0.713 / 0.392 / 0.679 | 0.3944 | 1.0026 / 1.0017 / 1.0003 | same | 64.0 / 1023 | 8,8 4080×3056; 0,0 4096×3072 | 4096×3072 vs 4096×3072 | 0,0 |
| IMG_20261026_091722.dng | 17 Ultra, DNG from the phone (rear wide) | 25.02 | 42.50 | 44.79 | 0.852 / 0.478 / 0.864 | 2.0452 | 1.0028 / 1.0009 / 1.0002 | same | 64.0 / 1023 | 8,8 4080×3056; 0,0 4096×3072 | 4096×3072 vs 4096×3072 | 0,0 |
| IMG_20261016_082941.dng | 17 Ultra, DNG from the phone (rear wide, 8192x6144) | 25.87 | 52.17 | 57.15 | 0.372 / 0.250 / 0.346 | 0.1395 | 1.0059 / 1.0041 / 1.0022 | same | 64.0 / 1023 | 8,8 8176×6128; 0,0 8192×6144 | 8192×6144 vs 8192×6144 | 0,0 |

**The brightness on `TN005701.ARW`** (T406: about 7 % brighter in all three channels, linear):
confirmed here, linear `mean_ratio` 1.0714 / 1.0719 / 1.0716, white balance the same, offset
(0, 1). `rawler` reports black 512 and white **15 360** for it. **Hypothesis:** LibRaw scales the
same data between black 512 and the format's full scale, about 16 383 (14 bits), and does not
lower it (`adjust_maximum_thr = 0`, ADR 0006 §2). That would give
(16 383 − 512) / (15 360 − 512) = **1.069**, the measured ratio within 0.3 %. Exposure is not the
cause: both engines use the same file and neither applies an exposure value. The same rule
predicts the other formats where the ratio is away from 1 (`rawler`'s black / white from the tool,
LibRaw's full scale assumed):

| Camera (file) | `rawler` black / white | Assumed LibRaw full scale | Predicted ratio | Measured linear ratio R / G / B |
|---|---|---|---|---|
| Sony A1, A7R IVA, A7 III, A7R II (ARW) | 512 / 15 360 | 16 383 | 1.069 | 1.07–1.08 (A1 1.071–1.073, A7R IVA 1.074–1.081) |
| Canon EOS 90D (CR3) | 512 / 13 036 | 16 383 | 1.267 | 1.270 / 1.271 / 1.270 |
| Canon EOS R5, R6 (CR3) | 510–512 / 14 008 | 16 383 | 1.176 | 1.18–1.20 |
| Nikon Z 6, Z 9, D850 14-bit (NEF) | 400–1 008 / 15 520 | 16 383 | 1.057–1.059 | 1.058–1.073 |
| Nikon D850 12-bit (NEF) | 100 / 3 880 | 4 095 | 1.057 | 1.058–1.073 |
| Panasonic DMC-GM1 (RW2) | 143 / 3 956 | 4 095 | 1.036 | 1.051 / 1.042 / 1.036 (`P1240231.RW2`; `P1240240`, `P1240260` 1.037–1.049) |
| DNG (Xiaomi, Ricoh, Pentax, Canon converted) and RAF | the DNG's or RAF's own white level | the same tag | 1.00 | 0.99–1.02 |

Both engines read a DNG's white level from the file, and the DNGs and RAFs agree within about 1–2 %.
LibRaw's levels are not available in the tool (`n/a`), so this stays a hypothesis; it is checked
by printing LibRaw's `black` and `maximum` beside `rawler`'s (a change to `pw-libraw` or the tool,
not made here). Highlights: `TN_170219_3210.CR2` shows the other side of the same difference: a
specular highlight that LibRaw clips pink is white in `rawler`'s image (**inference** from the
`save` images).

**X-Trans** (`rawler`'s bilinear against LibRaw's 3-pass Markesteijn):

(The "LibRaw PPG/AHD" column is LibRaw's 1-pass against its 3-pass Markesteijn here; `rawler`'s
black level is the first of its 36 values, one per position of the 6 × 6 pattern.)

| File | Camera, variant | PSNR 8bit | PSNR linear | LibRaw PPG/AHD linear | mean_abs linear R / G / B | share_over_8 linear % | mean_ratio linear R / G / B | WB | `rawler` black / white | `rawler` crop; active area | size `rawler` vs LibRaw | dx, dy |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Fuji-X-H2-Compressed-Raw.RAF | X-H2, RAF compressed (lossy) | 24.43 | 39.72 | 62.38 | 0.822 / 0.890 / 0.731 | 1.9234 | 1.0018 / 0.9931 / 0.9986 | same | 1020.0 / 16383 | 12,21 7728×5152; 0,5 7752×5184 | 7752×5184 vs 7752×5178 | -1,-1 |
| Fuji-X-H2-Lossless-Compressed-Raw.RAF | X-H2, RAF lossless compressed | 24.32 | 41.96 | 63.95 | 0.649 / 0.658 / 0.603 | 1.1298 | 1.0066 / 0.9973 / 1.0017 | same | 1020.0 / 16383 | 12,21 7728×5152; 0,5 7752×5184 | 7752×5184 vs 7752×5178 | -1,-1 |
| Fuji-X-H2-Uncompressed-Raw.RAF | X-H2, RAF uncompressed | 24.29 | 43.23 | 64.10 | 0.627 / 0.614 / 0.590 | 1.0134 | 1.0071 / 1.0001 / 1.0031 | same | 1020.0 / 16383 | 12,21 7728×5152; 0,5 7752×5184 | 7752×5184 vs 7752×5178 | -1,-1 |
| TN_160910_2456.RAF | X-T1, RAF uncompressed | 24.58 | 37.69 | 57.90 | 1.754 / 1.426 / 1.583 | 4.2037 | 1.0008 / 1.0004 / 0.9996 | same | 1020.0 / 16383 | 24,16 4896×3264; 4,0 4936×3296 | 4936×3296 vs 4934×3296 | -1,1 |
| _DSF0001.RAF | X-T3, RAF lossless compressed | 24.94 | 42.24 | 60.58 | 0.787 / 0.815 / 0.794 | 1.7638 | 1.0023 / 0.9965 / 1.0039 | same | 1022.0 / 16383 | 6,13 6240×4160; 0,5 6252×4176 | 6252×4176 vs 6246×4170 | 0,-1 |
| _DSF4243.RAF | X-T30, RAF lossless compressed | 25.01 | 43.86 | 57.57 | 1.086 / 0.955 / 1.179 | 0.5892 | 1.0044 / 1.0009 / 1.0022 | same | 1018.0 / 16383 | 6,13 6240×4160; 0,5 6252×4176 | 6252×4176 vs 6246×4170 | 0,-2 |

Levels and colour agree (ratios within 0.7 %, the RAF's own white level 16 383 in both); the
difference is the demosaic: in the `save` crops of `_DSF4243.RAF` and the X-H2 file `rawler`'s fine
detail (branches against the sky) is visibly softer (**inference**). A full Markesteijn
development is not measured (Y3).

**`save`** (`raw-engine-bench.exe save <file> --out D:\PhotoWorkflowData\analysis\t407-20261202\images`,
called directly; the full images and 1024 × 1024 crops as TIFF, and half-size side-by-side PNGs of
the crops, `rawler` left, LibRaw right, in `images\png\`). For the owner's own look:

| File | Why |
|---|---|
| `RAW\TN100423.ARW` (A7R IVA) | sharp edges (wood, branches) |
| `RAW\TN006331.ARW` (A1, ISO 2500) | high-ISO noise |
| `RAW\_DSF4243.RAF` (X-T30) | X-Trans colour and detail |
| `raw.pixls.us\Fujifilm - X-H2\Fuji-X-H2-Lossless-Compressed-Raw.RAF` | X-Trans, 40 Mpix |
| `RAW\IMG_20261026_062851.dng` (Xiaomi 17 Ultra) | a phone DNG |
| `raw.pixls.us\Canon - EOS R5\Canon_EOS_R5_RAW_ISO_100_nocrop_nodual.CR3` | CR3, 19 % brighter |
| `RAW-models\Canon EOS 30D\DNG converted (lossy previews)\TN_081221_6249.dng`, `RAW-models\Canon EOS-1Ds Mark III\…\TN_090805_0298.dng` | wrong colour |
| `RAW-models\Sony ILCE-1\ARW lossless compressed (M)\_TN06630.ARW` | wrong size |
| `RAW\P1240233.RW2` (GM1) | red channel 1.24 |
| `RAW-models\Canon EOS 7D Mark II\CR2\TN_160908_2093.CR2`, `RAW-models\Canon EOS 5D Mark III\CR2\TN_170219_3210.CR2` | CR2 marked (PSNR; ratio 1.37) |
| `raw.pixls.us\Pentax - 645Z\IMGP2837.PEF`, `raw.pixls.us\Panasonic - DC-S1R\P1000077.RW2`, `raw.pixls.us\Sony - ILCE-7M4\ILCE-7M4_DSC06681_APS-C-Raw-Compressed.ARW` | wrong size (crop) |

The images are in `D:\PhotoWorkflowData\analysis\t407-20261202\images\` (`<name>-rawler-full.tif`,
`<name>-libraw-full-ahd.tif`, `<name>-…-crop1024x1024.tif`); the console output with each crop's
offset is `save.txt` and `save-more.txt` in `t407-20261202`. The owner's judgement is recorded by the reviewer.

### 6. Stop

`rawler` 0.8.0 has no stop (T405 point 4); a stop can be checked only between its calls. With
one thread and all threads, on the **largest Bayer file by pixel count** (judged supported:
`raw.pixls.us\Panasonic - DC-G9M2\P1000022.RW2`, 100.2 Mpix) and the **largest X-Trans files**
(X-H2, 40.2 Mpix; **no X-Trans file is judged supported** by point 2's rule, all by PSNR alone, so
the largest X-Trans file is used), on Q-R2's two baseline files (A7R IVA, A1) and on one file of
each of the owner's other current cameras (Xiaomi 17 Ultra, GM1):

| File | Mpix | Threads | read | unpack | `stop_demosaic_ms` | `stop_colour_ms` | `rawler-full` `max_gap_ms` | `rawler-unpack` `max_gap_ms` |
|---|---|---|---|---|---|---|---|---|
| G9M2 `P1000022.RW2` | 100.2 | 1 | 43 | 1 137 | 3 072 | 3 234 | **3 234** | 1 135 |
| | | 8 | 43 | 440 | 678 | 511 | **678** | 436 |
| X-H2 lossless compressed | 40.2 | 1 | 12 | 1 385 | 2 314 | 1 309 | **2 314** | 1 389 |
| | | 8 | 12 | 313 | 453 | 210 | **453** | 313 |
| X-H2 uncompressed | 40.2 | 1 | 25 | 74 | 2 316 | 1 298 | **2 316** | 75 |
| | | 8 | 26 | 67 | 454 | 205 | **454** | 68 |
| A7R IVA `TN100423.ARW` | 61.2 | 1 | 19 | 265 | 1 970 | 1 796 | **1 970** | 264 |
| | | 8 | 18 | 82 | 423 | 294 | **423** | 82 |
| A1 `TN005956.ARW` | 50.2 | 1 | 17 | 225 | 1 652 | 1 591 | **1 652** | 225 |
| | | 8 | 17 | 77 | 350 | 258 | **350** | 77 |
| Xiaomi 17 Ultra `IMG_20261026_062851.dng` | 12.6 | 1 | 4 | 146 | 421 | 394 | **421** | 146 |
| | | 8 | 4 | 65 | 90 | 63 | **90** | 64 |
| GM1 `P1240231.RW2` | 15.8 | 1 | 6 | 135 | 525 | 499 | **525** | 136 |
| | | 8 | 6 | 56 | 117 | 78 | **117** | 57 |

(The other two GM1 files: 120–122 ms with all threads, 550–554 ms with one thread.)

Against LibRaw's stop of 220–350 ms (ADR 0027 W5, T327): with all threads `rawler-full`'s longest
gap is 90 ms (Xiaomi), 117 ms (GM1) and 350 ms (A1) on the owner's current cameras, 423 ms on the
A7R IVA baseline file, 453 ms on the X-H2 and 678 ms on 100 Mpix; with one thread 0.42–0.55 s
(Xiaomi, GM1) and 1.6–3.2 s on the larger files. The unpack alone (`rawler-unpack`) is 57–82 ms on
the owner's current cameras and the A7R IVA file with all threads, at most 1.4 s (X-H2 compressed,
one thread). In `rawler-full` the longest gap is the
demosaic step (including the copy and scaling before it) in every row but the 100 Mpix file on
one thread, where it is the colour step.

### 7. Robustness seen

No `panic` and no `crash` in either run, on any file, engine or configuration (`rawler::decode`'s
caught panic would show as `panic` with its text; none did). Every case found:

| Run | File | Engine, configuration | What |
|---|---|---|---|
| support | `RAW-models\Fujifilm X-T1\RAF uncompressed\TN_160910_2456.RAF` | LibRaw, `libraw-full-ahd`, one thread | **`timeout`** after 120 s; not reproduced: in the timing run the same configuration took 8.5 s in all three runs, and with all threads 2.6 s. An X-Trans 3-pass AHD on 16 Mpix; cause unknown (**hypothesis:** a stall in LibRaw's OpenMP Markesteijn with `OMP_NUM_THREADS=1`, seen once) |
| support, timing | `raw.pixls.us\Panasonic - DC-G9M2\P1000022.RW2` (100 Mpix) | `rawler`, `rawler-full`, both thread counts | `peak_ws_mb` **2 881** (LibRaw AHD: 1 248) |
| support, timing | `raw.pixls.us\Panasonic - DC-S5M2\P1126473_96MP.RW2` (96 Mpix) | `rawler`, `rawler-full`, both thread counts | `peak_ws_mb` **2 761** (LibRaw AHD: 1 182) |

No damaged files were made (Q-R6 is Y2's). The file LibRaw calls damaged by one byte
(`Nikon-D850-14bit-compressed.NEF`, point 2) is decoded by `rawler` without a warning.

## Interpretation

Q-R2's rule: a Rust engine must be **no slower and no larger**, or the owner accepts the difference
with the figures in front of them.

1. **Y2, the unpack for the DNG check and the damage detection:**
   - *Speed:* on the DNG variants `rawler`'s unpack is 0.73–4.8× LibRaw's speed on one thread and
     0.76–8.3× with all threads (LibRaw time / `rawler` time); it is slower only on the two DJI
     variants (52 against 38 ms). Examples: Xiaomi 149 against 245 ms, Ricoh GR III 262 / 522,
     Pentax DNG 223–474 / 497–1 054, Canon converted DNG 138–344 / 172–494 on one thread.
     On the owner's current cameras' own formats `rawler`'s unpack is as fast or faster on one
     thread (A1 242 against 233 ms, GM1 142 / 164, Xiaomi 149 / 245) and 2.5–3.6× faster with all
     threads. **Inference:** "no slower" holds for the owner's current cameras, the Xiaomi 17
     Ultra's DNGs among them (and for the Ricoh GR III's DNGs in `RAW\`).
   - *Size:* `rawler-unpack` is 1.24–3.7× LibRaw's `unpack_only` as a whole process (on the
     owner's current cameras A1 163 against 102 MiB, Xiaomi 55 / 30, GM1 83 / 38; the A7R IVA
     baseline file 189 / 123), largely the file read into memory first (the tool's way,
     T405 point 4, to avoid the memory map). **Inference:** "no larger" does not hold as
     measured; a difference of about 25–70 MiB per check on the owner's files for the owner to
     accept, or to reduce by reading in parts (not measured).
   - *Damage:* not measured (Q-R6). One observation for Y2: the 1-byte short D850 file is refused
     by `pw-libraw` and decoded by `rawler`, so the Rust unpack alone does not detect a short file
     the way the C++ shim's counting stream does (**inference**).
2. **Y3, the development:**
   - *Speed, Bayer:* with all threads `rawler-full` (PPG, colour, 8 bits) is faster than LibRaw's
     PPG or at most 15 % slower on 78 of 102 variants, 1.4–1.9× slower on CR3, and never slower than
     LibRaw's AHD by more than 10 %; on one thread 1.1–2.5× slower than PPG. On the owner's current
     cameras with all threads it is 5 % slower than PPG on the A1 and faster on the GM1 (18 %) and
     the Xiaomi 17 Ultra (28 %); on the A7R IVA baseline camera 3 % slower. The demosaic steps alone (half size
     2.3–4.4× and region 3.0–4.6× below LibRaw's render, all threads) leave room for a colour step
     of RawStride's own. **Hypothesis:** `rawler`'s colour step on a full A1 image took 258 ms
     with all threads (`stop_colour_ms`), about 19 ms for a 2560 × 1440 region if it scales with the
     pixels, which would make a region about 40 ms after a kept unpack against LibRaw's 69 ms;
     to be measured in Y3.
   - *Speed, X-Trans:* `rawler`'s bilinear development is 2× faster than LibRaw's 1-pass
     Markesteijn and visibly softer. The Markesteijn step alone, 3 passes, takes 2.6 s (X-T30, all
     threads) against LibRaw's whole 3-pass development of 3.1 s; **hypothesis:** a full `rawler`
     Markesteijn development would be about as fast as LibRaw's (0.22 s unpack + 2.57 s + a colour
     step of ~0.13 s), to be measured in Y3 (Q-R5).
   - *Size:* `rawler-full` is 1.07–2.7× LibRaw's AHD as a whole process, 2.2–2.3× on the owner's
     current cameras (A1 1 449 against 628 MiB, Xiaomi 375 / 167, GM1 471 / 206) and on the A7R IVA
     baseline camera (1 765 / 764); up to 2.9 GiB at 100 Mpix.
     **Inference:** "no larger" does not hold
     for a full-image development; ADR 0006 §5's budgets and V8 would need a development that
     works in `f32` tiles or regions (a design question for Y3).
   - *Picture:* white balance agrees on every file except the Sony lossless M/S files; levels
     differ by 6–27 % on Sony ARW, Nikon NEF and Canon CR3, by 4–5 % on the Panasonic DMC-GM1
     (**hypothesis:** white level, point 5) and by about 2 % or less on DNG, RAF and the newer
     Panasonic RW2. Wrong pictures without a refusal: the old Canon converted DNGs (colour cast), the
     Sony lossless M/S files (size). **Inference:** Y3 cannot take `rawler`'s levels as they are;
     RawStride would have to decide which white level is right (LibRaw's full scale or the
     camera's measured clip point) and match the current look or change it on purpose.
3. **Y5, removing LibRaw:** **inference:** not reachable on these figures. 30 of 114 camera
   variants pass the rule; of the owner's current cameras the A1 passes only partly (ARW
   compressed: 15 of 21 files, the rest by PSNR alone), the GM1 24 of 25 (`P1240233.RW2`, red at
   1.24), the Xiaomi 17 Ultra fully on its rear wide camera (20 of 20, and 1 of 1 at 8192 × 6144) and
   partly on the tele (9 of 18) and the ultrawide (16 of 18; the rest by PSNR alone); the A7R IVA
   baseline camera 2 of 5 (the rest by PSNR alone); Fujifilm X-Trans passes on none; Olympus/OM has no file;
   Nikon High Efficiency NEF is refused by both. Removing LibRaw would also need the matrices,
   the damage detection and a memory design that Y0 does not cover.
4. **V1–V8:** Y0 changes nothing for V3 and V7 (≤ 30 ms): neither engine renders from the file in
   30 ms; both depend on a kept unpack and a fast region. **Hypothesis:** with a kept unpack,
   `rawler`'s region (20 ms demosaic + colour) is closer to the target than LibRaw's 69 ms, but
   V7 is measured in the running program, not in this tool.
5. **The rule for a wrong picture** (point 2) **marks 105 files on PSNR alone** whose level and
   colour ratios are no different from the files judged ok; the reference row (LibRaw PPG against
   AHD) measures only a demosaic difference and is 100 dB on linear DNGs that are not demosaiced.
   **Inference:** the rule is too strict to separate a wrong picture from a different demosaic and
   white level; the draft list below shows both the rule's verdict and the PSNR-only count, so
   the owner can decide with the `save` images.

**What Y0 cannot say:** the camera matrices (n/a in both tools; Y3); LibRaw's black and white
levels and its crop (n/a; the white-level explanation stays a hypothesis); a full Markesteijn
development (only the step's time); a colour step after the half size and the region (only the
demosaic's time); the damage detection on damaged files (Q-R6, Y2); a cold disk read; several
decodes at once (ADR 0006's four-decoder finding, Q-R7); the time in the running program (V1–V8);
an Olympus/OM file and a JPEG XL raw DNG (no file); and whether the 1-pass/3-pass Markesteijn
difference matters to the owner's eye (the owner's look at the `save` images).

## Follow-up

Proposals for the reviewer; nothing here is decided.

1. **Draft support list for Q-R15**, in the table below (maker, model, variant; "supported" = every
   file within point 2's rule; "Within rule / files" counts the files; "PSNR only n" = n files
   marked by the PSNR rule alone; "brighter (level)" and "colour cast" as in point 2). Gaps with no
   file: Olympus/OM (Q-R4), a JPEG XL raw DNG (Q-R15); the DNG 1.7 `TN008613-Enhanced-NR.dng` was
   skipped.

| Make | Model | Variant | Draft | Within rule / files | Why the others |
|---|---|---|---|---|---|
| Unknown (third-party DNG) | – | DNG written by Topaz DeNoise, uncompressed | not supported | 0 / 2 | refused: Failed to decode image, possibly corrupt image: TODO: Unsupported DNG compression |
| Apple | iPhone 12 Pro | DNG from the phone (ProRAW) | not supported | 0 / 1 | PSNR only 1 |
| Canon | EOS 30D | converted DNG | not supported | 0 / 5 | colour cast; crop/offset |
| Canon | EOS 30D | converted DNG, lossy JPEG previews | not supported | 0 / 4 | colour cast |
| Canon | EOS 350D DIGITAL | converted DNG | not supported | 0 / 5 | colour cast; crop/offset |
| Canon | EOS 5D Mark II | converted DNG | partly | 3 / 5 | PSNR only 2 |
| Canon | EOS 5D Mark II | converted DNG, lossy JPEG previews | partly | 2 / 5 | colour cast; PSNR only 2 |
| Canon | EOS 5D Mark III | CR2 | partly | 2 / 5 | brighter (level); PSNR only 2 |
| Canon | EOS 5D Mark III | converted DNG, lossless | supported | 1 / 1 |  |
| Canon | EOS 5D Mark III | converted DNG, lossy | not supported | 0 / 1 | decoded; LibRaw refused, not compared |
| Canon | EOS 5D Mark III | converted DNG, lossy JPEG previews | partly | 4 / 5 | PSNR only 1 |
| Canon | EOS 5D Mark III | converted DNG, uncompressed | supported | 1 / 1 |  |
| Canon | EOS 7D | converted DNG | supported | 5 / 5 |  |
| Canon | EOS 7D | converted DNG, lossy JPEG previews | partly | 4 / 5 | PSNR only 1 |
| Canon | EOS 7D Mark II | CR2 | partly | 2 / 5 | PSNR only 3 |
| Canon | EOS 7D Mark II | converted DNG, lossy JPEG previews | partly | 4 / 5 | PSNR only 1 |
| Canon | EOS 90D | CR3 RAW | not supported | 0 / 1 | brighter (level) |
| Canon | EOS 90D | CR3 cRAW | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R5 | CR3 RAW, crop | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R5 | CR3 RAW, crop, dual pixel | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R5 | CR3 RAW, full frame | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R5 | CR3 RAW, full frame, dual pixel | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R5 | CR3 cRAW, crop | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R5 | CR3 cRAW, crop, dual pixel | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R5 | CR3 cRAW, full frame | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R5 | CR3 cRAW, full frame, dual pixel | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R6 | CR3 RAW, crop | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R6 | CR3 RAW, full frame | not supported | 0 / 1 | brighter (level) |
| Canon | EOS R6 | CR3 cRAW, crop | not supported | 0 / 1 | brighter (level); crop/offset |
| Canon | EOS R6 | CR3 cRAW, full frame | not supported | 0 / 1 | brighter (level) |
| Canon | EOS-1D X Mark II | converted DNG, lossy JPEG previews | supported | 5 / 5 |  |
| Canon | EOS-1Ds Mark III | converted DNG | not supported | 0 / 5 | colour cast |
| Canon | PowerShot G12 | converted DNG | partly | 4 / 5 | crop/offset |
| Canon | PowerShot G12 | converted DNG, lossy JPEG previews | supported | 5 / 5 |  |
| DJI | FC300X | DNG from the camera | supported | 5 / 5 |  |
| DJI | FC330 | DNG from the camera | partly | 4 / 5 | PSNR only 1 |
| Fujifilm | FinePix X100 | converted DNG | partly | 2 / 3 | PSNR only 1 |
| Fujifilm | X-H2 | RAF compressed (lossy) | not supported | 0 / 1 | PSNR only 1 |
| Fujifilm | X-H2 | RAF lossless compressed | not supported | 0 / 1 | PSNR only 1 |
| Fujifilm | X-H2 | RAF uncompressed | not supported | 0 / 1 | PSNR only 1 |
| Fujifilm | X-T1 | RAF uncompressed | not supported | 0 / 5 | PSNR only 5 |
| Fujifilm | X-T1 | converted DNG, lossy JPEG previews | not supported | 0 / 5 | PSNR only 5 |
| Fujifilm | X-T3 | RAF lossless compressed | not supported | 0 / 5 | PSNR only 5 |
| Fujifilm | X-T30 | RAF lossless compressed | not supported | 0 / 5 | PSNR only 5 |
| HUAWEI | LYA-L29 | DNG from the camera, uncompressed | partly | 3 / 5 | PSNR only 2 |
| Nikon | D700 | converted DNG | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF 12-bit compressed | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF 12-bit lossless | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF 12-bit uncompressed | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF 14-bit compressed | not supported | 0 / 1 | decoded; LibRaw refused, not compared |
| Nikon | D850 | NEF 14-bit lossless | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF 14-bit uncompressed | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF medium | not supported | 0 / 1 | PSNR only 1 |
| Nikon | D850 | NEF small | not supported | 0 / 1 | PSNR only 1 |
| Nikon | Z 6 | NEF | not supported | 0 / 2 | PSNR only 2 |
| Nikon | Z 9 | NEF 14-bit lossless | supported | 1 / 1 |  |
| Nikon | Z 9 | NEF High Efficiency | not supported | 0 / 1 | refused: Failed to decode image, possibly corrupt image: NEF compression Some(HighEfficency) is not supported |
| Nikon | Z 9 | NEF High Efficiency star | not supported | 0 / 1 | refused: Failed to decode image, possibly corrupt image: NEF compression Some(HighEfficencyStar) is not supported |
| Nokia | Lumia 1020 | DNG from the camera, uncompressed | supported | 5 / 5 |  |
| Nokia | Lumia 1020 | converted DNG, lossy JPEG previews | supported | 2 / 2 |  |
| Panasonic | DC-G9 | RW2 1:1 | supported | 1 / 1 |  |
| Panasonic | DC-G9 | RW2 4:3 | supported | 1 / 1 |  |
| Panasonic | DC-G9M2 | RW2 | supported | 1 / 1 |  |
| Panasonic | DC-G9M2 | RW2 high resolution (146 MB) | supported | 1 / 1 |  |
| Panasonic | DC-GH6 | RW2 1:1 | supported | 1 / 1 |  |
| Panasonic | DC-GH6 | RW2 4:3 | supported | 1 / 1 |  |
| Panasonic | DC-S1R | RW2 | not supported | 0 / 1 | size |
| Panasonic | DC-S5M2 | RW2 | not supported | 0 / 1 | PSNR only 1 |
| Panasonic | DC-S5M2 | RW2 96 Mpix multi-shot | not supported | 0 / 1 | PSNR only 1 |
| Panasonic | DMC-GM1 | RW2 | partly | 24 / 25 | colour cast |
| Pentax | 645Z | DNG from the camera | supported | 1 / 1 |  |
| Pentax | 645Z | PEF | not supported | 0 / 1 | size |
| Pentax | K-1 Mark II | DNG from the camera | supported | 1 / 1 |  |
| Pentax | K-1 Mark II | PEF | not supported | 0 / 1 | PSNR only 1 |
| Pentax | K-1 Mark II | PEF multi-frame (169 MB) | supported | 1 / 1 |  |
| Pentax | K-1 Mark II | PEF small (24 MB) | supported | 1 / 1 |  |
| Pentax | K-3 Mark III | DNG from the camera | supported | 1 / 1 |  |
| Pentax | K-3 Mark III | PEF | supported | 1 / 1 |  |
| Pentax | K-3 Mark III | PEF multi-frame (121 MB) | supported | 1 / 1 |  |
| Pentax | KP | DNG from the camera | supported | 1 / 1 |  |
| Pentax | KP | PEF | not supported | 0 / 1 | PSNR only 1 |
| Ricoh | GR DIGITAL 3 | DNG from the camera | not supported | 0 / 1 | PSNR only 1 |
| Ricoh | GR DIGITAL 3 | DNG from the camera, uncompressed | partly | 4 / 5 | PSNR only 1 |
| Ricoh | GR II | DNG from the camera | partly | 2 / 5 | PSNR only 3 |
| Ricoh | GR III | DNG from the camera | partly | 2 / 4 | PSNR only 2 |
| Ricoh | GXR A12 | DNG from the camera, uncompressed | partly | 3 / 5 | PSNR only 2 |
| Sony | DSC-RX100M7 | ARW compressed | partly | 4 / 5 | PSNR only 1 |
| Sony | ILCE-1 | ARW compressed | partly | 15 / 21 | PSNR only 6 |
| Sony | ILCE-1 | ARW lossless compressed (APS-C, M; 5616x3744) | supported | 1 / 1 |  |
| Sony | ILCE-1 | ARW lossless compressed (APS-C, S; 4320x2880) | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-1 | ARW lossless compressed (L) | not supported | 0 / 2 | PSNR only 2 |
| Sony | ILCE-1 | ARW lossless compressed (M) | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-1 | ARW lossless compressed (S) | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-1 | ARW uncompressed 14-bit | partly | 8 / 10 | PSNR only 2 |
| Sony | ILCE-1 | ARW uncompressed 14-bit (APS-C) | supported | 4 / 4 |  |
| Sony | ILCE-7M3 | ARW compressed | not supported | 0 / 5 | PSNR only 5 |
| Sony | ILCE-7M4 | ARW compressed, APS-C | not supported | 0 / 1 | size |
| Sony | ILCE-7M4 | ARW compressed, full frame | supported | 1 / 1 |  |
| Sony | ILCE-7M4 | ARW lossless (L), full frame | supported | 1 / 1 |  |
| Sony | ILCE-7M4 | ARW lossless (M), APS-C | not supported | 0 / 1 | size |
| Sony | ILCE-7M4 | ARW lossless (M), full frame | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-7M4 | ARW lossless (S), APS-C | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-7M4 | ARW lossless (S), full frame | not supported | 0 / 1 | brighter (level); size |
| Sony | ILCE-7M4 | ARW uncompressed, APS-C | not supported | 0 / 1 | size |
| Sony | ILCE-7M4 | ARW uncompressed, full frame | supported | 1 / 1 |  |
| Sony | ILCE-7RM2 | ARW compressed | partly | 4 / 5 | PSNR only 1 |
| Sony | ILCE-7RM2 | ARW uncompressed 14-bit | partly | 1 / 5 | PSNR only 4 |
| Sony | ILCE-7RM2 | converted DNG, Deflate (floating point) | not supported | 0 / 3 | PSNR only 3 |
| Sony | ILCE-7RM3 | ARW compressed | partly | 1 / 5 | PSNR only 4 |
| Sony | ILCE-7RM4A | ARW compressed | partly | 2 / 5 | PSNR only 3 |
| Xiaomi | 17 Ultra | DNG from the phone (rear tele) | partly | 9 / 18 | PSNR only 9 |
| Xiaomi | 17 Ultra | DNG from the phone (rear ultrawide) | partly | 16 / 18 | PSNR only 2 |
| Xiaomi | 17 Ultra | DNG from the phone (rear wide) | supported | 20 / 20 |  |
| Xiaomi | 17 Ultra | DNG from the phone (rear wide, 8192x6144) | supported | 1 / 1 |  |

2. **ADR 0033 §1–§5, statements the measurement shows wrong or incomplete:**
   - §1 "LibRaw … demosaics (PPG; X-Trans needs its own algorithm)": LibRaw does run its own
     X-Trans algorithm: Markesteijn, 1 pass under RawStride's PPG setting and 3 passes under AHD
     (LibRaw 0.22.3's source; its documentation does not say). Proposal: name it, and note that
     the view's X-Trans quality today is 1-pass Markesteijn.
   - §2.1 "with the build that exists (`tools/raw-decode-bench`)": Y0 used `tools/raw-engine-bench`
     (T406) and `raw-decode-bench` only for LibRaw's unpack.
   - Q-R2 "unpack about 0.32 s": measured 0.28 s (A7R IVA) and 0.23 s (A1) now; ADR 0006's 170–280 MB
     is working memory above a kept session, while the tool gives whole processes (point 4).
     Proposal: Q-R2's baseline names both and says which is compared.
   - Q-R4 "A camera a crate does not know is a refusal with a clear text, never a wrong picture":
     `rawler` gives wrong pictures **without refusing** (old Canon converted DNGs, Sony lossless
     M/S, the brightness of CR3 and others). Proposal: Q-R4 needs RawStride's own guard (a
     support list checked before decoding, Q-R15), not `rawler`'s refusal.
   - Q-R7: add that `rawler`'s unpack is multithreaded for many formats (cpu/wall up to 5.6) while
     LibRaw's is single-threaded except CR3, Fujifilm compressed and newer RW2, and that a
     `rawler` development uses 2.6–4.5 of 8 cores (cpu/wall).
   - Q-R8: add the measured gaps (point 6): with all threads 90 ms (Xiaomi 17 Ultra), 117 ms (GM1)
     and 350 ms (A1) on the owner's current cameras and 423 ms on the A7R IVA baseline file; with
     one thread 0.42–0.55 s (Xiaomi, GM1) and 1.7–2.0 s (A1, A7R IVA); 678 ms / 3.2 s at 100 Mpix.
     A stop between calls meets LibRaw's 220–350 ms with all threads on the owner's current cameras
     (the A1 at the limit), not on one thread nor on the larger files; for the unpack alone it
     meets it everywhere but on the slowest files with one thread (up to 1.4 s, X-H2 compressed).
   - Q-R11: add that the white balance agrees on every file but the Sony lossless M/S files and
     the levels do not (point 5), and
     that the matrices remain unmeasured.
   - Q-R14: add what was seen: no panic or crash on 361 files; `rawler-full` 2.8–2.9 GiB on
     96–100 Mpix files; one LibRaw timeout not reproduced (point 7).
   - Q-R15: add that `rawler` decodes two files LibRaw refuses (a lossy converted DNG; a NEF
     `pw-libraw` calls damaged), and both refuse the Topaz DNGs and Nikon High Efficiency NEF.
   - T405's analysis (point 4's table, not ADR 0033) expected the Panasonic DC-G9 1:1 file to be
     refused (mode not listed): it decodes and passes the rule. Its "unsure until run" rows are
     answered: Nikon D850 medium and small decode (PSNR rule only); Sony lossless M and S decode
     with a wrong size.
3. **The rule for a wrong picture** (Interpretation 5): proposal for the reviewer and the owner,
   for Y3's acceptance: judge the picture after matching the levels (or against `rawler`'s own PPG
   pair, `rawler-full/libraw-full-ppg`), and keep the ratio band for colour.
4. **Tool notes** (each a task of its own if wanted; no tool was changed here): `run.ps1` splits
   `-Files` on commas, so a path with a comma cannot be timed through it (three files were copied,
   point 1); LibRaw's black and white levels in the tool would turn point 5's hypothesis into a
   measurement.

**Tool outputs** (all under `D:\PhotoWorkflowData\analysis\`):

- `t407-20261202\` — `files.csv` (every file with make, model, variant, size, timing yes/no, as
  the runs were listed), `files-groups.csv` (the same with make, model and variant normalised, the
  groups used here), `support-files.txt`, `large-files.txt`, `timing-files.txt`; the scripts
  `make_lists.py`, `normalise_groups.py`,
  `run_all.py`, `rerun_comma.py`, `run_save.py`, `run_save_more.py`, `aggregate.py`,
  `compare_table.py`, `doc_tables.py`, `check_claims.py` (the ranges stated in the text),
  `fill_doc.py` with `doc-template.md` (this document before its tables were filled in),
  `crops_to_png.py`; `run-all.log`; `probe\` (the agent's three-file trial before the runs);
- `t407-20261202\support\s01`–`s06`, `L01` — the support run (`measure --reps 1` and `compare`;
  `L01` the four files over 150 MB with `--timeout-secs 300`), each with `runs.csv`,
  `summary.csv`, `compare.csv`, `measure.txt`, `compare.txt`;
- `raw-engine-20261202-235412`, `raw-engine-20261203-001832`, `-004215`, `-012033`,
  `-025502` (the three copied files) and `-061859` (the two GM1 files added on 2026-12-03,
  `add_gm1.py`, `timing-files-added.txt`, `timing-batch6-gm1.txt`) — the timing run
  (`run.ps1 -Reps 3 -TimeoutSecs 300`);
- `t407-20261202\decode\` — `raw-decode-bench single --reps 3`, one file per call, `decode-<name>-1.csv`
  (`OMP_NUM_THREADS=1`) and `decode-<name>-all.csv` (unset), 119 files (those whose LibRaw rows
  were `ok`; the two GM1 files of 2026-12-03 among them);
- `t407-20261202\images\` — the `save` images; `save.txt` and `save-more.txt` in `t407-20261202`
  (`save.txt` ends with five calls with an empty path, a mistake in the agent's shell loop, redone
  in `save-more.txt`);
- `t407-20261202\report\` — the tables this document is made from; `report-v1\` the first
  version's tables (before the groups were normalised, 2026-12-03), with the scripts as they were
  then (`aggregate-v1.py`, `compare_table-v1.py`, `doc_tables-v1.py`, `fill_doc-v1.py`)
  and `check_claims.py`'s output (`claims-v1.txt`; `claims-v2.txt` for this version).
