# raw-engine-bench

Measures the Rust RAW decoder `rawler` against LibRaw on the owner's files, for ADR 0033's step
Y0 (T406 made the tool; T407 does the measurement and its analysis). It is a development tool,
not application code: `rawler` is in this tool only, not in the shipped crates (the owner's
decisions of 2026-12-01 and 2026-12-02 in ADR 0033's header).

- **`rawler` 0.8.0**, pinned (`=0.8.0`), with no features (`default-features = false`; `rawdb`,
  its network code, is off). LGPL-2.1-only; the crates it brings were approved by the owner on
  2026-12-02 (`docs/analyses/2026-12-02-rawler-dependencies.md`, "Follow-up", point 7).
- **LibRaw** through `rawstride-libraw`'s own API, with the product's settings (camera white balance, no
  auto brightness, 8 bits, sRGB primaries, not rotated). The tool changes nothing in `rawstride-libraw`.

## Running it

```powershell
# From the repository root; builds with the profiling profile, then runs measure and compare.
powershell -NoProfile -ExecutionPolicy Bypass -File tools\raw-engine-bench\run.ps1 `
  -Files D:\PhotoWorkflowData\RAW\TN005701.ARW,D:\PhotoWorkflowData\RAW\_DSF4243.RAF `
  -Reps 3 -TimeoutSecs 120 [-Save]

powershell -NoProfile -ExecutionPolicy Bypass -File tools\raw-engine-bench\run.ps1 `
  -ListFile D:\PhotoWorkflowData\analysis\bench-files.txt `
  -Reps 3 -TimeoutSecs 120 [-Save]
```

Specify exactly one of `-Files` and `-ListFile`. `-Files` splits on commas. Use `-ListFile` for any
path containing a comma. The list file is UTF-8 with one path per line. Leading and trailing
whitespace is trimmed, blank lines and lines starting with `#` are skipped, and quotes are
preserved as part of the path. Relative paths are resolved from the directory where you run the
script.

`run.ps1` writes everything to a new folder `D:\PhotoWorkflowData\analysis\raw-engine-<yyyyMMdd-HHmmss>`:
`runs.csv`, `summary.csv`, `compare.csv`, `measure-info.txt`, `compare-info.txt` and the console
output (`measure.txt`, `compare.txt`); with `-Save`, the TIFF images in `images\`. It needs the
normal `vcpkg install --triplet x64-windows-static-md` of `docs/building.md` (for `rawstride-libraw`).

The program itself:

```text
raw-engine-bench measure <file>... --out <folder> [--reps N] [--timeout-secs S]
raw-engine-bench compare <file>... --out <folder> [--timeout-secs S]
raw-engine-bench save    <file>    --out <folder>
```

`--reps` is 3 and `--timeout-secs` 120 unless given. The output folder is created if needed; a
folder inside a git repository is refused, so results and images never land in the repository.

## `measure`: time, threads and memory

**One child process per run.** The tool starts itself once for every run, so the peak memory of
a row is that of one run alone. Before a file's runs the parent reads the file once, unmeasured,
so every run reads it from the warm file cache, not from the disk. Each configuration is run
`--reps` times with one thread and `--reps` times with all threads; `summary.csv` and the console
give the median of the `ok` runs.

Before the runs, a child reads the file with `rawler` once to learn its sensor (Bayer, X-Trans or
other). A configuration that does not apply to that sensor is one row with the result `skipped`.

| Configuration | Engine | What is timed | Image |
|---|---|---|---|
| `rawler-unpack` | rawler | the read into memory (`std::fs::read`), then `RawSource::new_from_shared_vec` and `rawler::decode` (not the memory-mapped `RawSource::new`: a map can end the process, T405 point 4) | none |
| `rawler-full` | rawler | the same, then `RawDevelop::new_with` with `RawDevelop::default()`'s steps **without `CropDefault`**, `develop_intermediate`, and the tool's conversion to 8 bits (the `f32` values × 255, rounded, clamped to 0–255). Bayer: `rawler`'s PPG; **X-Trans: `rawler`'s own bilinear demosaic** | full size, 8-bit sRGB |
| `rawler-half-step` | rawler | **the demosaic step's cost only** (Bayer): `Superpixel3Channel` (2 × 2 to one pixel) on the active area of the unpacked image | none kept |
| `rawler-region-step` | rawler | **the demosaic step's cost only** (Bayer): the PPG demosaic with a `roi` of 2560 × 1440 at the centre of the active area | none kept |
| `rawler-xtrans-markesteijn-step-pass1` and `-pass3` | rawler | **the demosaic step's cost only** (X-Trans): `XTransMarkesteijnDemosaic::new_pass_1` or `new_pass_3` on the whole active area | none kept |
| `libraw-full-ahd`, `libraw-full-ppg` | LibRaw | `Session::open` (opens and unpacks), then `render_full_with(Demosaic::Ahd)` or `(Demosaic::Ppg)` | full size, 8-bit |
| `libraw-half` | LibRaw | `Session::open`, then `render_half` (2 × 2 binning) | half size, 8-bit |
| `libraw-region` | LibRaw | `Session::open`, then `render_region_with` of 2560 × 1440 at the centre, margin 16, `Demosaic::Ppg` (as `crates/rawstride-viewcore/src/native.rs` renders a region) | 2560 × 1440, 8-bit |

**The step rows** (`step_only` = `yes` in the CSV) are not comparable with LibRaw's half size or
region as they stand: `RawDevelop` offers neither a half size nor a region, and the colour step
(white balance, camera matrix, sRGB curve) after such a demosaic would be RawStride's own code
(`rawler`'s colour step is not public). They time the demosaic call alone, on the mosaic after
the black and white levels are applied (as the development does before its demosaic); that
scaling is done before the timer starts and is in no column. The unpack before it is timed as in
`rawler-unpack`.

The region is a 100 % view on a QHD screen, 2560 × 1440, at the image's centre (LibRaw: the
visible image; `rawler`: the active area, or the whole image when the file has none). An image
smaller than that gets `refused` with the tool's text.

### The timed spans

| Column | rawler | LibRaw |
|---|---|---|
| `read_ms` | the read into memory | empty: LibRaw reads the file inside `Session::open` |
| `unpack_ms` | `rawler::decode` | `Session::open` (opens, reads and unpacks) |
| `develop_ms` | the rest: the development and the 8-bit conversion, or the demosaic step | the render |
| `wall_ms` | read + unpack + develop, timed as one span; for the step rows the sum of the three spans (the untimed scaling left out) | open + render |
| `max_gap_ms` | the longest time without a point where a stop could be checked (below) | empty: LibRaw's stop is measured elsewhere (ADR 0027 W5, T327) |
| `stop_demosaic_ms`, `stop_colour_ms` | `rawler-full` only (below) | empty |
| `cpu_ms` | the process's CPU time (all threads, kernel and user) over the same spans as `wall_ms` | the same |
| `cpu_wall_ratio` | `cpu_ms / wall_ms`: about 1 for one thread; well below the thread count for all threads means the run did not use the threads it was given | the same |
| `peak_ws_mb` | the child process's peak working set, in MiB | the same |
| `out_w`, `out_h` | the size of the result (unpack: the RAW image; step: the demosaic's output) | the rendered image |

**The stop (ADR 0033 Q-R8).** `rawler` 0.8.0 has no stop: a call runs to its end. A stop could
be checked only between its calls: after the read, after the unpack, after the demosaic and after
the colour step. `RawDevelop` has no public call for its single steps, but `RawDevelop::new_with`
takes a list of steps, so the tool times them as differences: after the full development of
`rawler-full` (the timed run above), the child runs the development again with the steps up to
the demosaic's end (`Rescale`, `Demosaic`, `FujiRotate`, `CropActiveArea`) and times it:

- `stop_demosaic_ms`: that partial development (the copy of the RAW image `develop_intermediate`
  makes, the scaling and the demosaic), from the unpack's end to the demosaic's end;
- `stop_colour_ms`: the full development's `rawler` time minus that, from the demosaic's end to
  the colour step's end (white balance, camera matrix and the sRGB curve; the tool's 8-bit
  conversion is not in it). Two separate runs, so it carries their noise; it is never below 0;
- `max_gap_ms`: the longest of `read_ms`, `unpack_ms`, `stop_demosaic_ms` and `stop_colour_ms`.
  For `rawler-unpack` it is the longer of the read and the unpack. Empty for the step rows.

The second, partial development comes after the timed spans, so it is in none of `wall_ms`,
`cpu_ms` or `develop_ms`; it can only add to the peak working set if it needed more than the full
development, which it does not (it makes fewer copies).

### Threads

Every configuration runs with one thread and with all threads. For one thread the child gets
`RAYON_NUM_THREADS=1` (`rawler` uses `rayon`'s global pool and sets no count of its own) and
`OMP_NUM_THREADS=1` (LibRaw is built with OpenMP, `vcpkg.json`; the shim sets no count); for all
threads both are removed from the child's environment, so the caller's shell cannot change them.
Each engine reads only its own variable. The `threads` column is 1 or
`std::thread::available_parallelism()`.

### Results

| `result` | Meaning |
|---|---|
| `ok` | the run finished |
| `refused` | the engine (or the tool) gave an error; `message` has its text |
| `panic` | a panic in `rawler`: `rawler::decode` catches panics in its decoders and returns "Caught a panic while decoding." (counted as `panic`, with that text); every other `rawler` call (`RawDevelop`, the scaling, the demosaic steps) is wrapped in `std::panic::catch_unwind` by the tool, since `rawler` catches nothing there |
| `crash` | the child ended without a result line, or with an exit code other than 0 (for example an access violation or an aborted allocation); `message` has the exit code and the last line the child wrote to its error output |
| `timeout` | no result within `--timeout-secs`; the parent killed the child |
| `skipped` | the configuration does not apply to the file's sensor |

In `summary.csv`, `result` is the runs' common result or `mixed`, and `message` counts them (for
example `ok 2/3, crash 1/3`) with the first other result's text.

`runs.csv` and `summary.csv` have the same columns: `file`, `engine`, `config`, `step_only`,
`threads`, `run` (0, 1, … or `median`), the timed spans above, `cpu_ms`, `cpu_wall_ratio`,
`peak_ws_mb`, `out_w`, `out_h`, `result`, `message`. A row is written as soon as its run ends.

## `compare`: the images

For each file, in a child of its own (so a crash or a timeout is one row, not the end of the run),
the full images of `rawler-full`, `libraw-full-ahd` and `libraw-full-ppg` are made as in
`measure` (all threads) and compared in pairs: `rawler-full/libraw-full-ahd`,
`rawler-full/libraw-full-ppg` and, as the reference for what a different demosaic alone does,
`libraw-full-ppg/libraw-full-ahd`. In each pair the first image is `a`, the second `b`.

- **Orientation:** neither engine rotates (`rawstride-libraw` sets `user_flip = 0`; `rawler` only
  reports the orientation), so both are compared in the sensor's orientation.
- **Alignment:** the images may differ in size and position (`rawler`'s active area against
  LibRaw's visible area). Every offset of up to ±16 pixels each way is tried, on a grid of about
  250,000 sampled pixels of the common area (every pixel of a small image), and the one with the
  smallest mean difference of all three channels is kept (a tie goes to the offset nearest zero).
  `dx`, `dy`: `a`'s pixel (x, y) is compared with `b`'s (x + dx, y + dy). `offset_at_edge` is
  `yes` when the best offset is ±16 in either direction: the true offset may then be larger, and
  the numbers of that row are not to be trusted. The comparison then uses every pixel of the
  common area (`common_w` × `common_h`).
- **Twice:** `mode` `8bit` compares the 8-bit values as they come; `mode` `linear` compares them
  after each image's tone curve is undone, so a difference of curve is told apart from one of
  colour and levels (ADR 0033 Q-R11):
  - `rawler`: the **sRGB curve** (`rawler`'s `SRgb` step; undone with the IEC 61966-2-1 inverse:
    power 2.4, slope 12.92, linear crossover 0.0031308; `rawler`'s own code uses the crossover
    0.00304, which differs only in the darkest few levels);
  - LibRaw as `rawstride-libraw` sets it: **LibRaw's default output curve**, power 0.45 with a linear
    toe of slope 4.5, BT.709-like (`pwlr.cpp` sets no `gamm`), undone with the same curve solved
    for a toe that meets the power part with the same slope (toe ≈ 0.018, offset ≈ 0.099);
  - for `libraw-full-ppg/libraw-full-ahd` both sides use LibRaw's curve.

  Linear values are written ×255, so both modes are in levels of 255.
- **Per comparison:** per channel the mean (`mean_abs_*`) and largest (`max_abs_*`) absolute
  difference; `share_over_8`, the percentage of pixels where any channel differs by more than 8
  levels (linear: by more than 8/255); `psnr_db`, against a peak of 255 over all three channels,
  **100 dB for identical images** (and never above it); and `mean_ratio_*`, the channel mean of
  `a` divided by that of `b` (a colour or white-balance shift shows as a ratio away from 1 in one
  channel, a brightness difference in all three).
- **Beside them,** on every row of the file: both images' sizes (`a_w`, `a_h`, `b_w`, `b_h`);
  `rawler`'s crop (`rawler_crop`, the file's default crop, which `rawler-full` does not apply) and
  active area (`rawler_active_area`, which it does), its black levels (`rawler_black`, at most 8
  values, then a count) and white levels (`rawler_white`); the white balance as shot, raw and
  normalised to green = 1: `rawler`'s `wb_coeffs` (`rawler_wb`, R G B E) and LibRaw's camera
  multipliers (`libraw_wb`, `cam_mul`: R G B G2, from `white_balance_diagnostics`).
  `libraw_levels` and `libraw_crop` are `n/a`: `rawstride-libraw`'s API does not offer LibRaw's black
  and white levels or its crop, and the tool does not change `rawstride-libraw`.
- **Results** as in `measure`. A pair whose image could not be made is one row with the failing
  side's result and text.

## `save`: images for the owner's look

For one file, writes into the output folder, as uncompressed 8-bit RGB TIFF (the tool's own
writer, `src/tiff_out.rs`; sensor orientation, as compared):

- `<name>-rawler-full.tif` and `<name>-libraw-full-ahd.tif`, the whole images;
- `<name>-rawler-full-crop1024x1024.tif` and `<name>-libraw-full-ahd-crop1024x1024.tif`, the same
  1024 × 1024 area at the centre of the aligned common area of both (a smaller common area gives
  a smaller crop); the console names the offset and where each crop starts.

`save` runs in the tool's own process (no child).

## What it leaves out

- **LibRaw's unpack alone:** measured by `tools/raw-decode-bench` (`single`, `unpack_only`).
- **A full Markesteijn development:** `rawler`'s development uses bilinear for X-Trans; the
  Markesteijn rows time the demosaic step alone. A development with it needs RawStride's own colour
  step (T407 or Y3, ADR 0033).
- **The camera matrices:** `rawstride-libraw` does not offer LibRaw's; comparing them with `rawler`'s is
  noted for Q-R11 (T407).
- **LibRaw's levels and crops** (`n/a` above), a JPEG decoder comparison (Y4), the disk read (the
  file cache is warm).

## Tests

`cargo test --workspace` runs the tool's unit tests (no test data): the comparison
(`src/compare.rs`: identical images, a known shift found, a channel scaled by 1.1, different
sizes, both inverse tone curves), the TIFF writer (`src/tiff_out.rs`) and the CSV and result
lines (`src/main.rs`).
