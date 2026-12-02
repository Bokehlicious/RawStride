# 2026-12-02 – rawler: licence, dependencies and what it offers

- Module: rawler (not in the workspace)
- Question: May `rawler` be added to a tool under `tools/`, which crates would come with it, and
  what can Y0 measure with it?
- Build: commit `5d6359c`, `rawler` 0.8.0

ADR 0033 Y0, first task of the chain T405 → T406 → T407. Nothing was built or run: a scratch Cargo
project outside the repository, with `rawler = "0.8.0"` as its only dependency and
`rust-version = "1.99"`, was resolved with `cargo +1.99.1 generate-lockfile`,
`cargo +1.99.1 tree --target x86_64-pc-windows-msvc -e normal,build` (and `-e normal,no-proc-macro`
for what is linked) and `cargo +1.99.1 metadata`, which fetched the sources into
`%USERPROFILE%\.cargo\registry\…`. `cargo audit --file <the scratch Cargo.lock>` ran with the
advisory database of 2026-12-02 (1,596 advisories). `rawler`'s sources were read in the registry
(`rawler-0.8.0\`; the paths below are relative to its `src\` unless they start with `data\`).
The release list came from the crates.io API, the project's activity from its public GitHub
repository (`dnglab/dnglab`) through `gh api`. Small scripts outside the repository did the
counting and the comparisons; they are not delivered and can be written again from the
descriptions. Nothing from the scratch project is delivered.

## Measured / observed

### 1. The version

| Item | Value | Source |
|---|---|---|
| Newest release on crates.io | **0.8.0**, published 2026-08-30 (not yanked) | crates.io API `crates/rawler/versions` |
| `rust-version` | 1.89; the workspace has 1.99 (`Cargo.toml`), so it builds with the repository's toolchain | `rawler-0.8.0\Cargo.toml` |
| Edition | 2024 | the same |
| Default features | **none** (the `[features]` table has no `default`) | the same |
| Optional features | `clap` (adds `clap`, for DNGLab's command line: `dng/mod.rs`); `inspector` (no dependency; extra dumps in `devtools/inspector.rs`, `ljpeg92.rs`); `rawdb` (adds `ureq` with TLS and `percent-encoding`: downloads of sample files, `devtools/rawdb.rs`, `dng/writer.rs`) | the same |
| Features a measurement needs | **none**: unpacking (`rawler::decode`, `Decoder::raw_image`) and the full development (`imgop::develop::RawDevelop`) are in the default build. `rawdb` must stay off (network code and a TLS stack) | `lib.rs`, `imgop/develop.rs` |

The package also declares two binaries (`benchmark`, `identify`), four benches and tests; as a
dependency none of them is built.

### 2. The licence

| Item | Value | Source |
|---|---|---|
| Declared licence | `license = "LGPL-2.1"` | `rawler-0.8.0\Cargo.toml` |
| SPDX reading | `LGPL-2.1` is a deprecated SPDX identifier; the SPDX list reads it as **LGPL-2.1-only** | SPDX licence list |
| Licence file in the package | `LICENSE`: the full GNU LGPL version 2.1 (February 1999), including its §13 ("any later version" applies only if the program says so) and its §3 (the option to apply the ordinary GNU GPL, version 2 "or, if a newer version … has appeared, … that version instead") | `rawler-0.8.0\LICENSE` |
| "Or later"? | **No**: no file in `src\` says "or (at your option) any later version"; 44 files carry `SPDX-License-Identifier: LGPL-2.1`, 50 carry `SPDX-License-Identifier: MIT` (the BMFF/CR3 box parsers `formats/bmff/…`, the TIFF reader and writer `formats/tiff/…` and `tags.rs`), the rest have no header and fall under the package licence | search of `src\` |
| Third-party origin noted in the sources | `imgop/sensor/xtrans/markesteijn.rs`: "Initial version written by Roman Kuraev 2026", from the repository `naorunaoru/demosaic`, whose licence on GitHub is Apache-2.0; `decoders/rw2/v5decompressor.rs`: "Ported from Libraw" | file headers; GitHub API |
| In `about.toml`'s `accepted` list? | No (the list has no LGPL); a marker only, not the compatibility test | `about.toml` |

The compatibility reasoning is under "Interpretation" (point 2 there).

### 3. Every crate it brings

With the default features (point 1), for `x86_64-pc-windows-msvc`, normal and build dependencies
(not dev): **105 crate versions** including `rawler` (84 are linked into a binary that uses it; 7 are
proc macros and 14 other crates are used only at build time, by build scripts and proc macros; they
run on the build machine and are not linked).

Compared with the repository's `Cargo.lock` (commit `5d6359c`):

| Count | Meaning |
|---|---|
| 39 | the same version is already in `Cargo.lock` |
| 12 | a newer patch of a version in `Cargo.lock`, in the same semver range: the scratch project resolved alone and took the newest; in the workspace cargo keeps the locked version (**inference**, confirmed when T406 adds the crate) |
| 5 | **another version** of a crate already in `Cargo.lock` (an older major line; it would be a second entry): `hashbrown` 0.16.1, `itertools` 0.14.0, `toml_datetime` 0.6.11, `toml_edit` 0.22.27, `winnow` 0.7.15 |
| **49** | **new crates**, `rawler` included |

- **Native code:** none. No crate is a `-sys` crate, none has a C, C++ or assembly file in its
  package (searched for `.c`, `.cc`, `.cpp`, `.h`, `.s`, `.S`, `.asm`), and no build script compiles
  code (`cc` is not in the tree). `rayon-core` has a `links` key but no native library.
  `backtrace` calls Windows' own `dbghelp.dll` (a system library) through `windows-link`.
- **Build scripts:** 16 crates have one, five of them new: `rawler` (`data\join.rs`: joins the
  camera and lens files of `data\` into `cameras.toml` and `lenses.toml` in `OUT_DIR`, reads the
  compiler version), `crossbeam-deque`, `crossbeam-epoch`, `rayon-core` and `target-features`.
  They would run at the first `cargo build --workspace` once a tool depends on `rawler` (relevant to
  `AGENTS.md` §5's note on antivirus programs).
- **`cargo audit`** (the scratch `Cargo.lock`, 135 entries: the lock file also holds the scratch
  project and crates for other platforms): **no
  vulnerability**; one warning: `chrono` 0.4.45, **RUSTSEC-2026-0543, "chrono is unmaintained"**
  (2026-09-14), no fixed version. `rawler` needs `chrono` without a feature to turn it off
  (`[dependencies.chrono]`, not optional). The audit exits with 0 on such a warning, as
  `.\tools\check.ps1`'s audit step does.
- **Licences:** every crate except `rawler` has a licence (or a choice) in `about.toml`'s
  `accepted` list: MIT, Apache-2.0, BSD-2-Clause, BSD-3-Clause, Zlib, Unlicense, Unicode-3.0. Only
  `rawler` is marked.

| # | Crate | Version | Licence | In `Cargo.lock` | Build script / native code | Use | Audit | Not in `accepted` |
|---|---|---|---|---|---|---|---|---|
| 1 | `adler32` | 1.2.0 | Zlib | **new** | — | linked | — |  |
| 2 | `alloc-no-stdlib` | 2.0.4 | BSD-3-Clause | **new** | — | linked | — |  |
| 3 | `alloc-stdlib` | 0.2.4 | BSD-3-Clause | **new** | — | linked | — |  |
| 4 | `allocator-api2` | 0.2.22 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 5 | `autocfg` | 1.5.1 | Apache-2.0 OR MIT | same version | — | build time only | — |  |
| 6 | `backtrace` | 0.3.77 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 7 | `bitstream-io` | 4.10.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 8 | `brotli-decompressor` | 5.0.3 | BSD-3-Clause OR MIT | **new** | — | linked | — |  |
| 9 | `bytemuck` | 1.25.2 | Zlib OR Apache-2.0 OR MIT | same version | — | linked | — |  |
| 10 | `byteorder` | 1.5.1 | Unlicense OR MIT | **new** | — | linked | — |  |
| 11 | `byteorder-lite` | 0.1.0 | Unlicense OR MIT | same version | — | linked | — |  |
| 12 | `cfg-if` | 1.0.5 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 13 | `chrono` | 0.4.45 | MIT OR Apache-2.0 | **new** | — | linked | RUSTSEC-2026-0543 (unmaintained, warning; no fixed version) |  |
| 14 | `crc32fast` | 1.5.6 | MIT OR Apache-2.0 | newer patch of 1.5.4 (same semver range) | build script | linked | — |  |
| 15 | `crossbeam-deque` | 0.8.8 | MIT OR Apache-2.0 | **new** | build script | linked | — |  |
| 16 | `crossbeam-epoch` | 0.9.21 | MIT OR Apache-2.0 | **new** | build script | linked | — |  |
| 17 | `crossbeam-utils` | 0.8.23 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 18 | `dary_heap` | 0.3.9 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 19 | `either` | 1.19.0 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 20 | `enumn` | 0.1.14 | MIT OR Apache-2.0 | **new** | — | proc macro | — |  |
| 21 | `equivalent` | 1.0.3 | Apache-2.0 OR MIT | same version | — | linked | — |  |
| 22 | `foldhash` | 0.2.0 | Zlib | same version | — | linked | — |  |
| 23 | `getrandom` | 0.4.3 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 24 | `glob` | 0.3.4 | MIT OR Apache-2.0 | **new** | — | build time only | — |  |
| 25 | `hashbrown` | 0.16.1 | MIT OR Apache-2.0 | **another version** (repo has 0.17.1) | — | linked | — |  |
| 26 | `hashbrown` | 0.17.2 | MIT OR Apache-2.0 | newer patch of 0.17.1 (same semver range) | — | linked | — |  |
| 27 | `hex` | 0.4.3 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 28 | `image` | 0.25.10 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 29 | `indexmap` | 2.14.2 | Apache-2.0 OR MIT | same version | — | linked | — |  |
| 30 | `itertools` | 0.14.0 | MIT OR Apache-2.0 | **another version** (repo has 0.15.0) | — | linked | — |  |
| 31 | `jxl-bitstream` | 1.1.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 32 | `jxl-coding` | 1.0.1 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 33 | `jxl-color` | 0.11.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 34 | `jxl-frame` | 0.13.3 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 35 | `jxl-grid` | 0.6.2 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 36 | `jxl-image` | 0.13.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 37 | `jxl-jbr` | 0.2.1 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 38 | `jxl-modular` | 0.11.3 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 39 | `jxl-oxide` | 0.12.6 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 40 | `jxl-oxide-common` | 1.0.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 41 | `jxl-render` | 0.12.4 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 42 | `jxl-threadpool` | 1.0.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 43 | `jxl-vardct` | 0.11.1 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 44 | `lazy_static` | 1.5.1 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 45 | `libflate` | 2.3.2 | MIT | **new** | — | linked | — |  |
| 46 | `libflate_lz77` | 2.3.0 | MIT | **new** | — | linked | — |  |
| 47 | `log` | 0.4.35 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 48 | `md5` | 0.8.1 | Apache-2.0 OR MIT | **new** | — | linked | — |  |
| 49 | `memchr` | 2.8.3 | Unlicense OR MIT | same version | — | linked | — |  |
| 50 | `memmap2` | 0.9.12 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 51 | `moxcms` | 0.8.1 | BSD-3-Clause OR Apache-2.0 | same version | — | linked | — |  |
| 52 | `multiversion` | 0.8.1 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 53 | `multiversion-macros` | 0.8.1 | MIT OR Apache-2.0 | **new** | — | proc macro | — |  |
| 54 | `no_std_io2` | 0.9.4 | Apache-2.0 OR MIT | **new** | — | linked | — |  |
| 55 | `num` | 0.4.3 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 56 | `num-bigint` | 0.4.8 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 57 | `num-complex` | 0.4.6 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 58 | `num-integer` | 0.1.47 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 59 | `num-iter` | 0.1.46 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 60 | `num-rational` | 0.4.2 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 61 | `num-traits` | 0.2.19 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 62 | `num_enum` | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | same version | — | linked | — |  |
| 63 | `num_enum_derive` | 0.7.6 | BSD-3-Clause OR MIT OR Apache-2.0 | same version | — | proc macro | — |  |
| 64 | `once_cell` | 1.21.4 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 65 | `pin-project-lite` | 0.2.19 | Apache-2.0 OR MIT | newer patch of 0.2.17 (same semver range) | — | linked | — |  |
| 66 | `proc-macro-crate` | 3.5.0 | MIT OR Apache-2.0 | same version | — | build time only | — |  |
| 67 | `proc-macro2` | 1.0.107 | MIT OR Apache-2.0 | same version | build script | build time only | — |  |
| 68 | `pxfm` | 0.1.30 | BSD-3-Clause OR Apache-2.0 | same version | — | linked | — |  |
| 69 | `quote` | 1.0.47 | MIT OR Apache-2.0 | same version | build script | build time only | — |  |
| 70 | `rawler` | 0.8.0 | LGPL-2.1 | **new** | build script | linked | — | **marked** |
| 71 | `rayon` | 1.12.0 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 72 | `rayon-core` | 1.13.0 | MIT OR Apache-2.0 | **new** | build script `links` | linked | — |  |
| 73 | `rle-decode-fast` | 1.0.3 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 74 | `rustc-demangle` | 0.1.28 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 75 | `rustc_version` | 0.4.1 | MIT OR Apache-2.0 | same version | — | build time only | — |  |
| 76 | `rustversion` | 1.0.23 | MIT OR Apache-2.0 | same version | build script | proc macro | — |  |
| 77 | `semver` | 1.0.28 | MIT OR Apache-2.0 | same version | — | build time only | — |  |
| 78 | `serde` | 1.0.229 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 79 | `serde_core` | 1.0.229 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 80 | `serde_derive` | 1.0.229 | MIT OR Apache-2.0 | same version | — | proc macro | — |  |
| 81 | `serde_spanned` | 0.6.9 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 82 | `syn` | 2.0.119 | MIT OR Apache-2.0 | same version | — | build time only | — |  |
| 83 | `syn` | 3.0.10 | MIT OR Apache-2.0 | newer patch of 3.0.9 (same semver range) | — | build time only | — |  |
| 84 | `target-features` | 0.1.6 | MIT OR Apache-2.0 | **new** | build script | linked | — |  |
| 85 | `thiserror` | 2.0.21 | MIT OR Apache-2.0 | same version | build script | linked | — |  |
| 86 | `thiserror-impl` | 2.0.21 | MIT OR Apache-2.0 | same version | — | proc macro | — |  |
| 87 | `toml` | 0.8.23 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 88 | `toml_datetime` | 0.6.11 | MIT OR Apache-2.0 | **another version** (repo has 1.1.2+spec-1.1.0) | — | linked | — |  |
| 89 | `toml_datetime` | 1.1.3+spec-1.1.0 | MIT OR Apache-2.0 | newer patch of 1.1.2+spec-1.1.0 (same semver range) | — | build time only | — |  |
| 90 | `toml_edit` | 0.22.27 | MIT OR Apache-2.0 | **another version** (repo has 0.25.17+spec-1.1.0) | — | linked | — |  |
| 91 | `toml_edit` | 0.25.21+spec-1.1.0 | MIT OR Apache-2.0 | newer patch of 0.25.17+spec-1.1.0 (same semver range) | — | build time only | — |  |
| 92 | `toml_parser` | 1.1.7+spec-1.1.0 | MIT OR Apache-2.0 | newer patch of 1.1.5+spec-1.1.0 (same semver range) | — | build time only | — |  |
| 93 | `toml_write` | 0.1.2 | MIT OR Apache-2.0 | **new** | — | linked | — |  |
| 94 | `tracing` | 0.1.44 | MIT | same version | — | linked | — |  |
| 95 | `tracing-core` | 0.1.36 | MIT | same version | — | linked | — |  |
| 96 | `unicode-ident` | 1.0.27 | (MIT OR Apache-2.0) AND Unicode-3.0 | same version | — | build time only | — |  |
| 97 | `uuid` | 1.29.3 | Apache-2.0 OR MIT | newer patch of 1.29.0 (same semver range) | — | linked | — |  |
| 98 | `weezl` | 0.1.12 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 99 | `windows-link` | 0.2.1 | MIT OR Apache-2.0 | same version | — | linked | — |  |
| 100 | `winnow` | 0.7.15 | MIT | **another version** (repo has 1.0.4) | — | linked | — |  |
| 101 | `winnow` | 1.0.5 | MIT | newer patch of 1.0.4 (same semver range) | — | build time only | — |  |
| 102 | `zerocopy` | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | newer patch of 0.8.63 (same semver range) | build script | linked | — |  |
| 103 | `zerocopy-derive` | 0.8.66 | BSD-2-Clause OR Apache-2.0 OR MIT | newer patch of 0.8.63 (same semver range) | — | proc macro | — |  |
| 104 | `zune-core` | 0.5.4 | MIT OR Apache-2.0 OR Zlib | newer patch of 0.5.3 (same semver range) | — | linked | — |  |
| 105 | `zune-jpeg` | 0.5.15 | MIT OR Apache-2.0 OR Zlib | same version | — | linked | — |  |

### 4. What `rawler` offers for Y0

**Formats and decoders.** `RawLoader::get_decoder` (`decoders/mod.rs`) tries, in this order: MRW,
RAF (`decoders/raf.rs`), ARRI, QuickTake, CRW, a Minolta JFIF, X3F, then CR3 (a BMFF file with the
`crx ` brand, `decoders/cr3.rs`), then any TIFF: a file with the `DNGVersion` tag goes to the DNG
decoder (`decoders/dng.rs`) whatever its maker; otherwise the EXIF `Make` picks the decoder: Canon
→ CR2, PENTAX / RICOH IMAGING → PEF, SONY → ARW, OLYMPUS / OM Digital Solutions → ORF, Panasonic and
LEICA → RW2, NIKON CORPORATION → NEF, Nikon (NRW), Samsung SRW, Phase One / Leaf IIQ, Hasselblad,
Mamiya, Epson, Kodak. A make it does not know is an error `Couldn't find a decoder for make "…"`.

**The camera list** is `data\cameras\<maker>\*.toml` (738 files, 19 maker folders; each file has
`make`, `model`, optional `model_aliases` and `[[cameras.modes]]`, the colour matrices for
illuminants A and D65, levels and crops). Every non-DNG decoder looks its camera up by make, model
and **mode** (`check_supported_with_mode`, `decoders/mod.rs`), and a camera or mode that is not
listed is **refused with an error** (`RawlerError::Unsupported`, "Unknown camera, model …, mode …"),
never decoded with guessed values. The mode is the RW2 aspect ratio (`1:1`, `4:3`, `3:2`, `16:9`,
`decoders/rw2.rs` `Rw2Decoder::new`), the NEF bit depth (`12bit`, `14bit`, `decoders/nef.rs`
`NefDecoder::new`), the CR3 kind (`raw`, `craw`, `crm`, `decoders/cr3.rs` `get_mode`), the CR2 sRAW
size (`sRaw1`, `sRaw2`) and the ARW `arw6` compression. The DNG decoder does **not** need the list:
it reads the matrices, levels, white balance and crop from the DNG's own tags and uses a listed
entry only for the clean names and hints (`decoders/dng.rs`, "camera … is not in the camera
catalog" is only a debug line). So a DNG from any camera is decoded if its data is supported.

**The test data against the list.** One row per camera of the two manifests (233 + 66 files);
"converted DNG" rows are DNGs made by a converter from the camera's own format; the raw.pixls.us
folder "Adobe DNG Converter - Canon EOS 5D Mark III" is in the Canon EOS 5D Mark III row. "Listed"
means the camera's file and the mode the decoder asks for exist; "partly" means some variants are
refused or unsure; "not needed" means DNG files only. Everything here is read from the code: whether
each file really decodes is T407's measurement.

| Maker and model | Files (manifest) | Decoder | In `rawler`'s list | Verdict |
|---|---|---|---|---|
| Unknown make (third-party DNG) | 2 DNG written by other programs, uncompressed (RAW-models) | DNG | — | not needed; decoded if its photometric interpretation is CFA (32803) or linear (34892); grey (1) decodes but its development hits `todo!()` (`rawimage.rs` `apply_scaling`), and any other value hits `todo!()` (`decoders/dng.rs` `raw_image`) |
| Canon EOS 30D | 9 converted DNG, some with lossy JPEG data (RAW-models) | DNG | `canon/30d.toml` | not needed (converted DNG); lossy JPEG DNG data is supported (`plain_image_from_ifd`, `LossyJPEG`) |
| Canon EOS 350D DIGITAL | 5 converted DNG (RAW-models) | DNG | not listed | not needed (converted DNG) |
| Canon EOS 5D Mark II | 10 converted DNG (RAW-models) | DNG | `canon/5dmk2.toml` | not needed (converted DNG) |
| Canon EOS 5D Mark III | 5 CR2 (RAW-models); 5 converted DNG (RAW-models) and 3 converted DNG: lossless, lossy, uncompressed (raw.pixls.us) | CR2, DNG | `canon/5dmk3.toml` (modes `""`, `sRaw1`, `sRaw2`) | listed |
| Canon EOS 7D | 10 converted DNG (RAW-models) | DNG | `canon/7d.toml` | not needed (converted DNG) |
| Canon EOS 7D Mark II | 5 CR2, 5 converted DNG (RAW-models) | CR2, DNG | `canon/7dmk2.toml` | listed |
| Canon EOS-1D X Mark II | 5 converted DNG (RAW-models) | DNG | `canon/1dxm2.toml` | not needed (converted DNG) |
| Canon EOS-1Ds Mark III | 5 converted DNG (RAW-models) | DNG | `canon/1dsm3.toml` | not needed (converted DNG) |
| Canon PowerShot G12 | 10 converted DNG (RAW-models) | DNG | `canon/g12.toml` | not needed (converted DNG) |
| Canon EOS 90D | 2 CR3: RAW, cRAW (raw.pixls.us) | CR3 | `canon/90d.toml` (`raw`, `craw`) | listed |
| Canon EOS R5 | 8 CR3: RAW and cRAW, crop and full frame, with and without dual pixel (raw.pixls.us) | CR3 | `canon/r5.toml` (`raw`, `craw`, `crm`) | partly: listed; the dual-pixel files have an open issue (#577, "Dual Pixel Raw gave green tint") |
| Canon EOS R6 | 4 CR3: RAW and cRAW, crop and full frame (raw.pixls.us) | CR3 | `canon/r6.toml` (`raw`, `craw`) | listed |
| DJI FC300X | 5 DNG from the camera (RAW-models) | DNG | not listed | not needed; an open report of a DNG from another DJI model failing ("DNG opcode data truncated", issue #939) |
| DJI FC330 | 5 DNG from the camera (RAW-models) | DNG | not listed | not needed (the same note) |
| Fujifilm FinePix X100 | 3 converted DNG (RAW-models) | DNG | `fuji/x100.toml` | not needed (converted DNG; a Bayer sensor) |
| Fujifilm X-T1 | 5 RAF uncompressed, 5 converted DNG (RAW-models) | RAF, DNG | `fuji/x-t1.toml` | listed (X-Trans) |
| Fujifilm X-T3 | 5 RAF lossless compressed (RAW-models) | RAF | `fuji/x-t3.toml` | listed (X-Trans; compressed data through `decoders/raf/fuji_decompressor.rs`) |
| Fujifilm X-H2 | 3 RAF: compressed, lossless compressed, uncompressed (raw.pixls.us) | RAF | `fuji/x-h2.toml` | listed (X-Trans); the decoder does not tell lossy from lossless compression (the mode code is commented out, `decoders/raf.rs` `RafDecoder::new`): both go through the same decompressor |
| Huawei LYA-L29 | 5 DNG from the camera (RAW-models) | DNG | not listed | not needed |
| Nikon D700 | 1 converted DNG, from a lossless NEF (RAW-models) | DNG | `nikon/d700.toml` | not needed (converted DNG) |
| Nikon D850 | 8 NEF: 12 and 14 bit compressed, lossless, uncompressed; medium; small (raw.pixls.us) | NEF | `nikon/d850.toml` (`12bit`, `14bit`) | partly: the Bayer variants are listed; medium and small are the three-component path (`decoders/nef.rs` `raw_image`, `cpp = 3`), unsure until run |
| Nikon Z 6 | 2 NEF (raw.pixls.us) | NEF | `nikon/z6.toml` | listed |
| Nikon Z 9 | 3 NEF: lossless, High Efficiency, High Efficiency ★ (raw.pixls.us) | NEF | `nikon/z9.toml` | **partly**: High Efficiency and High Efficiency ★ are refused ("NEF compression … is not supported", `decoders/nef.rs` `raw_image`); lossless is listed |
| Nokia Lumia 1020 | 5 DNG from the camera, 2 converted DNG (RAW-models) | DNG | not listed | not needed |
| Panasonic DC-G9 | 2 RW2: 4:3 and 1:1 (raw.pixls.us) | RW2 | `panasonic/g9.toml` (mode `4:3` only) | **partly**: the 1:1 file asks for mode `1:1`, which is not listed, so it is refused (`decoders/rw2.rs` `Rw2Decoder::new`) |
| Panasonic DC-G9M2 | 2 RW2, one of 146 MB (raw.pixls.us) | RW2 | `panasonic/g9mk2.toml` (`4:3`) | listed for 4:3 files; the format version is read from the file's `RawFormat` tag (v4–v8 decompressors in `decoders/rw2/`) |
| Panasonic DC-GH6 | 2 RW2: 1:1 and 4:3 (raw.pixls.us) | RW2 | `panasonic/gh6.toml` (`4:3`, `1:1`, `16:9`, `3:2`) | listed |
| Panasonic DC-S1R | 1 RW2 (raw.pixls.us) | RW2 | `panasonic/s1r.toml` (`3:2`) | listed |
| Panasonic DC-S5M2 | 2 RW2, one a 96 Mpix multi-shot (raw.pixls.us) | RW2 | `panasonic/s5m2.toml` (`3:2`) | listed |
| Pentax 645Z | 1 PEF, 1 DNG (raw.pixls.us) | PEF, DNG | `pentax/645z.toml` | listed |
| Pentax K-1 Mark II | 3 PEF, one of 169 MB, 1 DNG (raw.pixls.us) | PEF, DNG | `pentax/k-1II.toml` | listed; a multi-frame (pixel shift) file gives one frame only: the PEF decoder keeps the default `raw_image_count` of 1 (`decoders/mod.rs` `Decoder`) |
| Pentax K-3 Mark III | 2 PEF, one of 121 MB, 1 DNG (raw.pixls.us) | PEF, DNG | `pentax/k-3III.toml` | listed (the same note) |
| Pentax KP | 1 PEF, 1 DNG (raw.pixls.us) | PEF, DNG | `pentax/kp.toml` | listed |
| Ricoh GR DIGITAL 3 | 6 DNG from the camera (RAW-models) | DNG | not listed | not needed |
| Ricoh GR II | 5 DNG from the camera (RAW-models) | DNG | not listed | not needed (its make goes to the PEF decoder only for a non-DNG file) |
| Ricoh GXR A12 | 5 DNG from the camera (RAW-models) | DNG | not listed | not needed |
| Sony DSC-RX100M7 | 5 ARW compressed (RAW-models) | ARW | `sony/rx100m7.toml` | listed |
| Sony ILCE-1 | 18 ARW: uncompressed, compressed, lossless L, M, S, APS-C (RAW-models); 3 ARW: uncompressed, compressed, lossless (raw.pixls.us) | ARW | `sony/a1.toml` | partly: uncompressed and compressed (`ARW2`, compression 32767) and lossless (compression 7, `ArwDecoder::decode_ljpeg`) are decoded; whether the M and S sizes take the one- or three-component path of `decode_ljpeg` is unsure until run |
| Sony ILCE-7M3 | 5 ARW compressed (RAW-models) | ARW | `sony/a7m3.toml` | listed |
| Sony ILCE-7RM2 | 10 ARW compressed and uncompressed, 3 converted DNG with Deflate among the compressions (RAW-models) | ARW, DNG | `sony/a7rm2.toml` | partly: the ARW files are listed; Deflate is supported only for floating-point DNG data (`plain_image_from_ifd`), so if the RAW image itself is Deflate-compressed integers the DNG is refused ("Unsupported compression method"); which image of the file uses Deflate is not in the manifest |
| Sony ILCE-7RM3 | 5 ARW compressed (RAW-models) | ARW | `sony/a7rm3.toml` | listed |
| Sony ILCE-7RM4A | 1 converted DNG with JPEG XL (RAW-models) | DNG | `sony/a7rm4a.toml` | not needed (converted DNG); JPEG XL data is decoded (`decompressors/jpegxl.rs`, through `jxl-oxide`); ADR 0033 Q-R15 skips this file for Y0 |
| Sony ILCE-7M4 | 10 ARW: full frame and APS-C, uncompressed, compressed, lossless L, M, S (raw.pixls.us) | ARW | `sony/a7m4.toml` | partly (the same note as ILCE-1 for M and S) |
| Apple iPhone 12 Pro | 1 DNG (raw.pixls.us) | DNG | not listed | not needed |
| Xiaomi 17 Ultra | 52 DNG from the phone: tele, ultrawide, wide, wide 8192×6144 (RAW-models) | DNG | not listed | not needed; the DNG's opcode lists (for example a lens-shading gain map) are copied, not applied, by the development (`decoders/dng.rs`) |

Not in the test data but in the code: Sony's newest compression `arw6` (compression 32766) is an
`unimplemented!()` (`decompressors/arw6/mod.rs` `decompress_arw6`); a camera with such files would
end in a panic, which `rawler::decode` catches (see "a bad file" below).

**Development steps** (`imgop/develop.rs`, `RawDevelop::default()` and `develop_intermediate`):

| Step | What `rawler` does | Where |
|---|---|---|
| Order | `Rescale`, `Demosaic`, `FujiRotate`, `CropActiveArea`, `WhiteBalance`, `Calibrate`, `CropDefault`, `SRgb`; a caller may pick a subset with `RawDevelop::new_with` | `RawDevelop::default` |
| Black and white levels | `RawImage::apply_scaling`: per CFA colour, `(value − black) / (white − black)` into `f32` (camera file or the file's tags) | `rawimage.rs` |
| Demosaic, Bayer | **PPG only** (`PPGDemosaic`); four-colour sensors bilinear (`Bilinear4Channel`). There is no AHD | `imgop/sensor/bayer/ppg.rs`, `bilinear.rs` |
| Demosaic, X-Trans | the development uses **bilinear** (`XTransBilinearDemosaic`). A Markesteijn demosaic (`XTransMarkesteijnDemosaic::new_pass_1`, `new_pass_3`) exists and is public, but the development does not call it | `imgop/sensor/xtrans/bilinear.rs`, `markesteijn.rs` |
| White balance | the file's as-shot coefficients (`RawImage::wb_coeffs`; a DNG's `AsShotNeutral`); 1.0 for all channels when the file has none. No presets and no daylight balance are exposed | `develop_intermediate`, `decoders/dng.rs` `get_wb` |
| Camera matrix | the D65 matrix of the camera file or the DNG; another illuminant is adapted to D65 (Bradford); none at all gives the identity matrix with a warning. Then camera RGB → sRGB primaries | `develop_intermediate` (`Calibrate`), `imgop/raw.rs` `map_3ch_to_rgb` |
| Crop | the active area during the demosaic, then the default crop (`crop_area`, or the DNG's `DefaultCropOrigin`/`DefaultCropSize`) | `CropActiveArea`, `CropDefault` |
| Output | an `Intermediate` of `f32` values, three colours, **sRGB primaries with the sRGB curve** (`imgop/srgb.rs`: 2.4, 12.92, crossover 0.00304); `Intermediate::to_dynamic_image` gives **16-bit** RGB; an 8-bit result is the caller's conversion. The development **does not rotate**: `RawImage::orientation` is only reported (written as a tag by `RawDevelop::develop`); Fujifilm's 45° sensors are turned (`FujiRotate`) | `imgop/develop.rs`, `imgop/srgb.rs` |
| Highlights | the values are clipped by the conversion to integers; no highlight recovery | `convert_from_f32_scaled_u16` |

**Half size and regions.** `RawDevelop` has no half-size mode and no region. The pieces exist: a
2×2 "superpixel" demosaic (`Superpixel3Channel`, `imgop/sensor/bayer/superpixel.rs`, Bayer only) and
a region of interest (`roi`) in every `Demosaic::demosaic` call, so PPG and Markesteijn can work on a
region. But the **unpack is always the whole file** (`Decoder::raw_image`), and the colour step
(`map_3ch_to_rgb`) is `pub(crate)`, so a half-size or region development outside `RawDevelop` needs
its own colour step in the caller.

**Threads.** `rawler` uses `rayon` (a new crate here) on its global thread pool: the PPG, bilinear,
superpixel and Markesteijn demosaics, the sRGB curve and the colour step, and the unpack where the
data is in strips, tiles or blocks (`decompressors/mod.rs` `decompress_strips`, `decompress_lines`,
`decompress_chunked_fn`; `decoders/mod.rs` `decode_tiles`; the CR3, Fujifilm compressed and
Panasonic v8 decompressors). Other decoders run on one thread. `rawler` itself sets no thread
count; the caller sets it with `RAYON_NUM_THREADS` or by running the call inside its own
`rayon::ThreadPoolBuilder::new().num_threads(n).build()?.install(…)` (Q-R7).

**Stopping.** There is **no stop**: `RawDecodeParams` holds only `image_index`, and no decoder or
development step takes a callback or flag (no `cancel`, `abort` or `stop` in `decoders`,
`decompressors` or `imgop`). A call runs to its end (Q-R8). A stop would have to be between
`rawler`'s calls (after the unpack, after the demosaic) or in a changed copy of the code.

**A bad file** (Q-R14):

- **Panics are caught at the top:** `RawLoader::decode` (behind `rawler::decode` and
  `decode_file`) runs the decoder inside `panic::catch_unwind` and turns a panic into
  `DecoderFailed("Caught a panic while decoding.")`. `rawler::get_decoder` followed by
  `Decoder::raw_image` does **not**, nor does `RawDevelop::develop_intermediate`. This works only
  with `panic = "unwind"`.
- **Panic paths** (a rough count by search, test modules left out; an "index" is an expression
  followed by `[…]`, an upper bound that also counts some type expressions): in `decoders/`,
  `decompressors/`, `formats/`, `imgop/` and the top-level files together 1 `.unwrap()`, 76
  `.expect(`, 152 `panic!`/`unreachable!`/`todo!`/`unimplemented!`, 97 `assert!` and about 2,600
  indexings. `decoders/camera.rs` alone has 18 `.expect` and 27 panic macros, on the built-in
  camera files rather than the RAW file. Per decoder (panic macros / asserts / indexings): ARW 1/1/59, CR2 3/1/67, CR3
  1/8/21, DNG 1/0/10, NEF 1/0/64, ORF 1/1/50, PEF 1/0/34, RAF 2/2/18 plus its decompressor 2/2/199,
  RW2 2/0/8 plus v4–v8 decompressors 5/5/116, the CR3 decompressor (`decompressors/crx/`) 0/14/366,
  lossless JPEG (`decompressors/ljpeg/`) 1/0/114, `ljpeg92.rs` 4/0/83, packed data
  (`decompressors/packed.rs`) 0/3/198.
- **Examples on the file's own values:** `decoders/arw.rs` `decode_ljpeg` divides by the file's tile
  width and subtracts 1 from its width without a check (`(width - 1) / twidth + 1`);
  `decoders/rw2/v5decompressor.rs` has `unreachable!()` for a bit depth other than 12 or 14;
  `decoders/dng.rs` has `todo!()` for an unknown photometric interpretation;
  `decoders/mod.rs` `plain_image_from_ifd` has `todo!()` for an interleave factor other than 1 or 2
  and `unimplemented!` for an unknown sample format; `imgop/develop.rs` panics when a Fujifilm
  rotation meets an active area. The project's open issues list more found by fuzzing (point 5).
- **Limits before allocating:** **none on the image size.** The check in the allocation macros
  (`alloc_image_plain!`, `alloc_image_f32_plain!`, `alloc_image_plain_typed!` in `pixarray.rs`:
  "> 500000000 pixels or > 50000 wide or tall") is **commented out** (open issue #856). The only
  limits found are 4,096 entries per TIFF directory (`formats/tiff/ifd.rs`, `MAX_IFD_ENTRIES`) and a
  64×64 image in the fuzzing-only `decoders/unwrapped.rs`. A file can therefore ask for an
  allocation as large as its width × height tags.
- **Memory-mapped files:** `RawSource::new` maps the file (`rawsource.rs`, `unsafe` `memmap2`). A
  file that shrinks while it is mapped (a card pulled out) can stop the process with an access
  violation, which no `catch_unwind` catches. `RawSource::new_from_shared_vec` and
  `new_from_slice` read from memory instead. `unsafe` is on about 57 lines in 9 files (also
  `pixarray.rs`, `tiles.rs`, `ljpeg92.rs`, `decoders/mod.rs`, the PPG and Markesteijn demosaics
  and two decompressors).

### 5. How active the project is

| Item | Value | Source |
|---|---|---|
| Releases of the last two years | 0.6.1 (2024-04-14), 0.6.2 (2024-06-28), 0.6.3 (2024-08-24), 0.7.0 (2025-06-01), 0.7.1 (2025-10-03), 0.7.2 (2026-02-26), 0.8.0 (2026-08-30) as DNGLab releases on GitHub; on crates.io `rawler` 0.7.0 (2025-06-07), 0.7.1, 0.7.2, 0.8.0 (0.6.0 from 2024-01-06 was the one before) | GitHub releases, crates.io API |
| Last release | 0.8.0, 2026-08-30 | the same |
| Last commit | 2026-11-27 on `main` ("Update testdata for EOS-1Ds") | GitHub API |
| Commits in the last year | 723 since 2025-12-02, by **28** authors (27 people and Dependabot); one maintainer made 589 of them, the next 56 | GitHub API, commits since 2025-12-02 |
| Open issues | 58 (80 with pull requests) | GitHub API |
| Open issues about crashes or wrong pictures | **28** match a search for panic, crash, wrong, colour, corrupt, artefact, magenta, green, overflow, out of memory and similar words; for example #940 "Fuzzing: Issues found when testing public functions with random inputs" (2026-11-08), #939 "Rawler vs. LibRaw: Supported Formats and Image Output Differences" (2026-11-08: files LibRaw opens and `rawler` refuses, among them Nikon High Efficiency NEF), #856 the commented-out size check (2026-10-11), #852 "Panics instead of errors in the NEF, RAF and RW2 decoders on a file with a zeroed tail" (2026-09-26), #850 a division by zero in `rw2.rs`, #820 "DNG decoder ignores BlackLevelDeltaV/BlackLevelDeltaH, causing strong magenta cast" (2026-08-04), #804 a wrong colour tint for a Leica camera, #577 a green tint on dual-pixel CR3 (2025-07), #570 out of memory on an ARW file (2025-07) | GitHub API, open issues |
| How a camera is added | a `.toml` file in `rawler/data/cameras/<maker>/` (make, model, modes, matrices, levels, crop) and, for a new format, decoder code; the project asks for a full CC0 sample set uploaded to its sample database before support is added (`CONTRIBUTE_SAMPLES.md`); `SUPPORTED_CAMERAS.md` lists the support per camera and mode. Recent examples: issues closed in the last week of November 2026 added the Samsung EK-GN120, Phase One P40+ and Hasselblad Lunar | the repository's files, GitHub API |

Fixes made after 2026-08-30 (for example the camera additions above) are on `main` only; the
crates.io version is 0.8.0.

## Interpretation

**Point 1 (the version).** 0.8.0 with no features is the right version for T406: it builds with
the workspace's 1.99 and brings no network code. **Inference**, confirmed when T406 builds it.

**Point 2 (the licence).** Labelled **inference**; the owner decides.

- `rawler` is **LGPL-2.1-only** (the deprecated `LGPL-2.1` identifier and no "or later" text). That
  is the same licence as LibRaw's option RawStride already uses (ADR 0002 §2 point 2).
- **Compatible with `GPL-3.0-or-later`:** LGPL-2.1 §3 lets anyone apply the ordinary GNU GPL to the
  library, version 2 "or, if a newer version … has appeared, … that version instead", so GPL-3.0
  may be chosen; and LGPL-2.1 §6 allows a combined work under other terms. ADR 0002 §2 point 2
  relies on the same reasoning for LibRaw. The MIT-licensed files and the Apache-2.0 origin of the
  Markesteijn file are compatible with GPL-3.0 as well (Apache-2.0 is compatible with GPL-3.0, not
  with GPL-2.0; whether `rawler` may relabel Apache-2.0 code as LGPL-2.1 is the upstream project's
  question, and does not change the result for a GPL-3.0 program).
- **(a) A tool under `tools/` that is not shipped:** the licence asks nothing as long as the tool is
  not distributed in binary form; the tool's source is in the public repository anyway, and
  `tools/third-party-notices.ps1` reads only `crates\pw-loupe`'s packages, so the notices do not
  change.
- **(b) A shipped crate (Y1 onward):** compatible, with the same duties as LibRaw today: the
  release must name `rawler`, its version and where its source is, and carry its licence text; the
  relinking condition for a static link is met because RawStride's complete source and build
  instructions are public (ADR 0002 §2 point 2). `about.toml`'s `accepted` list would then need
  `LGPL-2.1-only` (or a `[rawler.clarify]` entry for the deprecated identifier), which is the owner's
  decision at that step.
- Confirmed by the owner's decision, not by a test.

**Point 3 (the crates).** Every licence is permissive or has a permissive choice, no crate brings
native code, and the audit has no vulnerability. The one finding is `chrono`'s "unmaintained"
warning, which `rawler` cannot do without. **Inference**: acceptable for a tool that is not shipped;
for a shipped crate it would be a known warning in every `cargo audit` until upstream replaces
`chrono`. If the tool is a workspace member, its crates also enter the root `Cargo.lock`, and `image`
(the same 0.25.10) gets the `jpeg` feature when the whole workspace is built together (cargo unifies
features); a separate workspace for the tool would avoid both, at the cost of the shared
`check.ps1` run. **Hypothesis**: that `jpeg` on `image` changes nothing in `rawstride.exe`; it could
be confirmed with `cargo tree -e features -p pw-loupe` after T406.

**Point 4 (what it offers).**

- Every camera of the test data has a decoder; the DNGs of unlisted makers (Ricoh, DJI, Huawei,
  Nokia, Apple, Xiaomi, the third-party DNGs) need no list entry. **Inference** from the code;
  T407's run is the confirmation. Expected refusals: Nikon High Efficiency and High Efficiency ★,
  the Panasonic G9's 1:1 file; unsure: Sony lossless M and S, Nikon medium and small, the Sony
  ILCE-7RM2 Deflate DNGs, the third-party DNGs.
- A camera `rawler` does not know is **refused with an error**, never a guess, which matches ADR
  0033 Q-R4's "a refusal with a clear text"; `rawler`'s message would need RawStride's own text.
- The development is simpler than LibRaw's: PPG only for Bayer (no AHD), bilinear for X-Trans in the
  ready-made path, no half size, no region, no stop, no presets. For Q-R5 that means **X-Trans**
  (the owner's Fujifilm files) has only a bilinear development unless T406 calls Markesteijn itself.
- For Q-R14: panics are caught only through `rawler::decode`; there is no size limit; and the file
  is memory-mapped unless the caller reads it first. A shipped engine would need RawStride's own
  limits and reading, as Q-R14 already proposes.

**Point 5 (activity).** Active: commits every month, many contributors but one main maintainer, a
camera list that grows, and a crates.io release every four to six months. **Inference**: a new
camera reaches crates.io months after it reaches `main`, and only once the project has a CC0
sample set; how that compares with LibRaw's pace is not measured here.

**Point 6 (proposals for T406, not decisions).**

- **(a) Unpack only:** `RawSource::new_from_shared_vec(Arc::new(std::fs::read(path)?))` (reading the
  file first keeps it out of the memory map and makes the read a separate, comparable time), then `rawler::decode(&source, &RawDecodeParams::default())` (with
  `catch_unwind`) → `RawImage` (`width`, `height`, `cpp`, `data`, levels, `wb_coeffs`, matrices).
  Time the read and the decode separately; compare with `pw-libraw`'s `Session::open` (which
  opens and unpacks).
- **(b) A full development** comparable to `render_full_with`:
  `RawDevelop::default().develop_intermediate(&raw_image)` → `Intermediate::ThreeColor`, converted by
  the tool to 8 bits (`to_dynamic_image()` then 16 → 8 bits, or the `f32` values × 255 rounded). To
  make it comparable: the as-shot white balance (both use the camera's; `pw-libraw` sets
  `use_camera_wb`), sRGB primaries (both), 8 bits (the tool's conversion), **no rotation** (neither
  rotates: `pw-libraw` sets `user_flip = 0`, and `rawler` only reports the orientation), and **the
  same crop**: LibRaw as `pw-libraw` sets it is expected to give the visible area without the DNG
  default crop (**inference**; T406 compares the sizes), so drop `CropDefault`
  (`RawDevelop::new_with` without it) and align the two images by their sizes before a pixel
  difference. What cannot be made the same: the demosaic (`rawler` has PPG for Bayer, so compare
  with `render_full_with(Demosaic::Ppg)` and report the difference to `Demosaic::Ahd` as the quality
  reference; X-Trans: `rawler`'s bilinear, or Markesteijn called by the tool, against LibRaw's
  X-Trans method), the tone curve (`rawler` applies the sRGB curve; `pw-libraw` leaves LibRaw's
  default output gamma, which is BT.709-like, not sRGB: `pwlr.cpp` does not set `gamm`), the
  clipping and highlight handling, and the colour matrices (the camera files' against LibRaw's own).
  A difference in tone or colour should therefore be shown per step (levels, white balance, matrix)
  before it is called a quality difference (Q-R3, Q-R11).
- **(c) Half size and region:** not in `RawDevelop`. Proposed: time `Superpixel3Channel` (Bayer) and
  the PPG demosaic with a `roi` on the unpacked image, as the cost of the step only, and say that
  the colour step would be RawStride's own code; X-Trans has no half size.
- **Features:** none (`rawler = { version = "=0.8.0", default-features = false }`; `rawdb` off).
- **Threads:** one thread with `rayon::ThreadPoolBuilder::new().num_threads(1).build()` and
  `pool.install(…)` around each call (or `RAYON_NUM_THREADS=1` for the whole run); all threads with
  the default pool. `rayon` must then be a direct dependency of the tool (the same version
  `rawler` brings, 1.12.0), or the environment variable is used instead.
- **Stop (Q-R8):** not measurable in `rawler`; T406 can measure the time between the points where a
  stop could be checked (after the read, the unpack, the demosaic, the colour step).

## Follow-up

**Point 7: the owner's list.** Each line is one new crate version for the owner to approve (name,
version, licence). First `rawler`, then the other 48 new crates, then the 5 second versions of
crates already in `Cargo.lock`. The 12 newer patches are expected to stay at the locked versions
and are not listed.

1. `rawler` 0.8.0 — LGPL-2.1 (only)
2. `adler32` 1.2.0 — Zlib
3. `alloc-no-stdlib` 2.0.4 — BSD-3-Clause
4. `alloc-stdlib` 0.2.4 — BSD-3-Clause
5. `allocator-api2` 0.2.22 — MIT OR Apache-2.0
6. `backtrace` 0.3.77 — MIT OR Apache-2.0
7. `bitstream-io` 4.10.0 — MIT OR Apache-2.0
8. `brotli-decompressor` 5.0.3 — BSD-3-Clause OR MIT
9. `byteorder` 1.5.1 — Unlicense OR MIT
10. `chrono` 0.4.45 — MIT OR Apache-2.0 (audit warning, below)
11. `crossbeam-deque` 0.8.8 — MIT OR Apache-2.0
12. `crossbeam-epoch` 0.9.21 — MIT OR Apache-2.0
13. `dary_heap` 0.3.9 — MIT OR Apache-2.0
14. `enumn` 0.1.14 — MIT OR Apache-2.0
15. `glob` 0.3.4 — MIT OR Apache-2.0 (build only)
16. `jxl-bitstream` 1.1.0 — MIT OR Apache-2.0
17. `jxl-coding` 1.0.1 — MIT OR Apache-2.0
18. `jxl-color` 0.11.0 — MIT OR Apache-2.0
19. `jxl-frame` 0.13.3 — MIT OR Apache-2.0
20. `jxl-grid` 0.6.2 — MIT OR Apache-2.0
21. `jxl-image` 0.13.0 — MIT OR Apache-2.0
22. `jxl-jbr` 0.2.1 — MIT OR Apache-2.0
23. `jxl-modular` 0.11.3 — MIT OR Apache-2.0
24. `jxl-oxide` 0.12.6 — MIT OR Apache-2.0
25. `jxl-oxide-common` 1.0.0 — MIT OR Apache-2.0
26. `jxl-render` 0.12.4 — MIT OR Apache-2.0
27. `jxl-threadpool` 1.0.0 — MIT OR Apache-2.0
28. `jxl-vardct` 0.11.1 — MIT OR Apache-2.0
29. `lazy_static` 1.5.1 — MIT OR Apache-2.0
30. `libflate` 2.3.2 — MIT
31. `libflate_lz77` 2.3.0 — MIT
32. `md5` 0.8.1 — Apache-2.0 OR MIT
33. `multiversion` 0.8.1 — MIT OR Apache-2.0
34. `multiversion-macros` 0.8.1 — MIT OR Apache-2.0
35. `no_std_io2` 0.9.4 — Apache-2.0 OR MIT
36. `num` 0.4.3 — MIT OR Apache-2.0
37. `num-bigint` 0.4.8 — MIT OR Apache-2.0
38. `num-complex` 0.4.6 — MIT OR Apache-2.0
39. `num-integer` 0.1.47 — MIT OR Apache-2.0
40. `num-iter` 0.1.46 — MIT OR Apache-2.0
41. `num-rational` 0.4.2 — MIT OR Apache-2.0
42. `rayon` 1.12.0 — MIT OR Apache-2.0
43. `rayon-core` 1.13.0 — MIT OR Apache-2.0
44. `rle-decode-fast` 1.0.3 — MIT OR Apache-2.0
45. `rustc-demangle` 0.1.28 — MIT OR Apache-2.0
46. `serde_spanned` 0.6.9 — MIT OR Apache-2.0
47. `target-features` 0.1.6 — MIT OR Apache-2.0
48. `toml` 0.8.23 — MIT OR Apache-2.0
49. `toml_write` 0.1.2 — MIT OR Apache-2.0
50. `hashbrown` 0.16.1 — MIT OR Apache-2.0 (second version; the repository has 0.17.1)
51. `itertools` 0.14.0 — MIT OR Apache-2.0 (second version; 0.15.0)
52. `toml_datetime` 0.6.11 — MIT OR Apache-2.0 (second version; 1.1.2)
53. `toml_edit` 0.22.27 — MIT OR Apache-2.0 (second version; 0.25.17)
54. `winnow` 0.7.15 — MIT (second version; 1.0.4)

**Crates with a problem, and what would avoid it:**

| Crate | Problem | What would avoid it |
|---|---|---|
| `rawler` 0.8.0 | LGPL-2.1-only, not in `about.toml`'s `accepted` list; compatible by the reasoning of point 2 (**inference**, the owner decides) | nothing for a tool that is not shipped; for a shipped crate, the owner adds `LGPL-2.1-only` to the list and the notices name `rawler` as they name LibRaw |
| `chrono` 0.4.45 | RUSTSEC-2026-0543, unmaintained (a warning, no vulnerability, no fixed version) | no feature or version of `rawler` 0.8.0 avoids it (a required dependency); only an upstream change, or ignoring the advisory by name in the audit with the owner's approval |
| `rawler`, `crossbeam-deque`, `crossbeam-epoch`, `rayon-core`, `target-features` | new build scripts that run at the first build (no native code) | none needed; noted for `AGENTS.md` §5 (antivirus) |

No crate brings native code, and no other licence or audit finding was seen.

**For the reviewer** (not decided here): the expected refusals and the unsure variants of point 4
are what T407 confirms; the missing stop (Q-R8), the missing size limit and the memory map (Q-R14),
and the X-Trans demosaic (Q-R5) are findings for ADR 0033.
