# Building RawStride

RawStride builds and runs on **Windows 10 or 11, x64** only for now. This guide assumes nothing
about your machine beyond that.

## 1. Install the tools

| Tool | Why | How |
|---|---|---|
| Visual Studio Build Tools (2022 or newer) | the MSVC compiler and linker, the Windows SDK | the "Desktop development with C++" workload |
| Rust | the compiler | [rustup](https://rustup.rs). The version is pinned in `rust-toolchain.toml`; rustup installs it, with `rustfmt` and `clippy`, the first time you build |
| vcpkg | builds LibRaw and libjpeg-turbo, the native libraries | clone [vcpkg](https://github.com/microsoft/vcpkg), run its `bootstrap-vcpkg.bat`, and put the folder on `PATH` (or set `VCPKG_ROOT`) |
| Git | the source | enable long paths: `git config --global core.longpaths true` |
| ExifTool | reading and writing metadata, at run time and in the tests | the Windows package from [exiftool.org](https://exiftool.org), version 13.64 or newer; put `exiftool.exe` (with its `exiftool_files` folder) on `PATH` |
| cargo-audit (optional) | checks the dependencies in `Cargo.lock` against known security advisories, in `.\tools\check.ps1` | `cargo install cargo-audit --locked` |
| cargo-about (optional) | needed only to make `THIRD-PARTY-NOTICES.txt` with `.\tools\third-party-notices.ps1` | `cargo install cargo-about --locked --version 0.9.3 --features cli` (the `cli` feature gives the `cargo about` command) |

Windows' long-path support (`LongPathsEnabled`) helps with vcpkg's deep build folders. Some
antivirus programs slow the build down a lot; that is a choice for your own machine, not a
requirement.

## 2. Get the source and the native libraries

```powershell
git clone <repository URL>
cd <repository folder>
vcpkg install --triplet x64-windows-static-md
```

`vcpkg install` reads `vcpkg.json` (versions pinned by its baseline) and builds the libraries into
`.\vcpkg_installed`. The triplet must be given: without it vcpkg builds for `x64-windows`, while the
build looks for `x64-windows-static-md` (static libraries with the dynamic C runtime, as Rust links
on MSVC). The first run takes a while, because LibRaw is built from source.

The build looks for the libraries in `.\vcpkg_installed`. To use them from another folder (for
example a second Git worktree), set `VCPKG_INSTALLED_DIR` to that folder's `vcpkg_installed`.

## 3. Build and run

```powershell
cargo run --release -p rawstride
```

The crate `rawstride` builds the RawStride program, `target\release\rawstride.exe` (window title
"RawStride"). A folder can be given on the command line:
`cargo run --release -p rawstride -- "D:\Photos\2026-11-14"`. The built program can also be started
directly with a folder: `target\release\rawstride.exe "D:\Photos\2026-11-14"`.

The build runs the Windows SDK's resource compiler `rc.exe` (from the Build Tools) to give
`rawstride.exe` its version resource and icon; without it the build prints a warning and goes on.

## 4. Check your changes

```powershell
.\tools\check.ps1
```

It runs `cargo fmt --all --check`, a personal-data search, the commit message hooks, `cargo audit`,
`cargo test --workspace`, `cargo clippy --workspace --all-targets`, and `cargo doc --workspace --no-deps`
(with rustdoc warnings as errors), and writes the whole output to `test-output.txt`. It must
end with every step OK before a change is committed (`CONTRIBUTING.md`). The personal-data search
looks for paths into a user's folder and for real e-mail addresses; `THIRD-PARTY-NOTICES.txt` is
not searched for e-mail addresses, since it holds other people's copyright notices as they are
written. `cargo audit` fetches the
RustSec advisory database, so it needs the network; it fails only on a known vulnerability, not on
warnings such as unmaintained crates. Without cargo-audit installed the step is reported as
`SKIPPED` and does not fail the check. If PowerShell refuses to
run the script, run it with `powershell -ExecutionPolicy Bypass -File .\tools\check.ps1`.

The workflow `.github/workflows/ci.yml` runs the same check on GitHub, on a clean Windows machine,
when started by hand, on a push to `main` or `feature/gui-workspace`, and on a pull request to
`main`, and keeps `test-output.txt` from the run.

Some tests need more than the source:

- **ExifTool:** the `rawstride-metadata` tests and a few import tests start ExifTool. Without it they
  fail on purpose instead of passing silently. `PW_EXIFTOOL_PL` can point to ExifTool's Perl
  script (`exiftool` from the Perl package) instead; the tests then start it through `perl`.
- **Real camera files:** tests that need them are ignored by default. They read the files from the
  folder in `PW_TESTDATA`; the repository does not ship such files (`tests/fixtures/README.md`).
  With your own files: `$env:PW_TESTDATA = '<folder>'; .\tools\check.ps1 -Ignored`.

`docs/TESTING.md` explains the tests and `docs/test-inventory.md` lists them.

## 5. When something goes wrong

| Message | Cause |
|---|---|
| `VCPKG_INSTALLED_DIR is not set and neither … exists` | `vcpkg install` has not been run in the repository root |
| a linker error naming `raw_r.lib` or `turbojpeg` | the libraries were built for another triplet or are missing; run `vcpkg install --triplet x64-windows-static-md` again |
| `ExifTool is missing` in RawStride, or the metadata tests fail at start | `exiftool.exe` is not on `PATH` |

`docs/dev-setup.md` describes the maintainer's own machine (exact versions and local paths); you do
not need it to build.
