# 2026-12-02 – workspace: Windows-specific code

- Module: every workspace member
- Question: What in the code, build and tools is tied to Windows, and what would a Linux build
  need?
- Build: commit `912860b`

The second half of ADR 0034 Z1 (T402); the map of `pw-loupe` is
[`2026-12-02-pw-loupe-map.md`](2026-12-02-pw-loupe-map.md) (T401). Nothing was built or run off
Windows, and no target or toolchain was installed.

## Measured / observed

**How the places were found** (small search scripts outside the repository, not delivered; they
can be written again from this description):

- **Searched:** every `.rs`, `.toml`, `.c` and `.cpp` file of the workspace members
  (`crates/*`, `tools/rea-probe`, `tools/preview-bench`, `tools/raw-decode-bench`), plus the
  workspace `Cargo.toml`, `rust-toolchain.toml`, `.cargo/config.toml` and the root `vcpkg.json`.
  `prototypes/` is left out.
- **Patterns:** `windows-sys`/`windows_sys`, `cfg(windows)`, `cfg(not(windows))`, `cfg!(windows)`,
  `cfg(any(windows, …))`, `cfg(all(windows, …))`, `target_os`, `windows_subsystem`,
  `std::os::windows`, `LOCALAPPDATA` and every other `env::var`/`var_os` read, `SystemRoot`,
  program names ending in `.exe`, `explorer`, `powershell`, drive letters, `\\?\` and `\\.\`,
  a backslash character or string used as a separator, `Prefix::`, `to_lowercase`,
  `to_ascii_lowercase`, `eq_ignore_ascii_case`, `modifiers.ctrl`, `modifiers.command`,
  `Modifiers::CTRL`, `wchar_t`, `.lib`, `ws2_32` and the vcpkg triplet. Each hit was read by
  hand; a hit inside a file's `#[cfg(test)] mod tests`, in `tests/` or in `examples/` is counted
  as test or example code.
- **Tests that run only on Windows:** every `#[test]` in a file gated `#![cfg(windows)]` (or
  `#![cfg(all(windows, …))]`), in a `#[cfg(windows)] mod` block, or with `#[cfg(windows)]` within
  three lines of its `#[test]`. The workspace has 3,406 lines `#[test]`.
- **The GUI dependencies:** the sources of `winit` 0.30.13 and `rfd` 0.17.2 in the local cargo
  registry, and LibRaw's headers in the vcpkg install (`include/libraw/`), were read for what they
  do without the features this workspace leaves off. Nothing was compiled.

**Off Windows today** uses four words: *does not compile* (the build stops), *returns an error*
(the function runs and gives an error the caller shows or logs), *does nothing* (it runs and does
not do its work, without an error), *works* (it does its work; the column says what differs).

### 1. Every place in the crates

**Build, manifests and native code**

| # | Crate | File and function | What it does | Off Windows today | Source |
|---|---|---|---|---|---|
| 1 | workspace | `rust-toolchain.toml` | `targets = ["x86_64-pc-windows-msvc"]`, nothing else | no target for Linux is listed (see I-1) | read from the code |
| 2 | workspace | `.cargo/config.toml` `[env]` | `VCPKGRS_TRIPLET` and `VCPKG_DEFAULT_TRIPLET` = `x64-windows-static-md` | does nothing: no build script reads them (they hard-code the triplet, rows 4–5); only the `vcpkg` command reads the second | read from the code |
| 3 | workspace | root `vcpkg.json` | `libjpeg-turbo` and `libraw[openmp]` | works: the manifest names no platform | read from the code |
| 4 | `pw-libraw` | `build.rs` `main` | headers and libraries under `vcpkg_installed/x64-windows-static-md`, the status check for that triplet, `raw_r.lib`, `lcms2.lib`, `jasper.lib`, `jpeg.lib`, `zs.lib` by their `.lib` names, `ws2_32` | does not compile: the triplet folder and the `.lib` names are fixed, and the script stops with `assert!` | read from the code |
| 5 | `pw-libjpeg` | `build.rs` `main` | the same triplet and status check, `turbojpeg.lib`/`turbojpeg-static.lib`, `spng_static.lib`, `zs.lib` | does not compile: the script stops (`fail`) | read from the code |
| 6 | `pw-libraw` | `csrc/pwlr.cpp` `PwStream`, `pwlr_open` | opens a RAW file from a `const wchar_t *` path through `LibRaw_bigfile_buffered_datastream(const wchar_t *)` | does not compile: in LibRaw's `libraw_datastream.h` that constructor exists only with `LIBRAW_WIN32_UNICODEPATHS`, which `libraw.h` defines for MSVC, the Intel compiler, libstdc++ with `_wfopen` and libc++ with `_LIBCPP_HAS_OPEN_WITH_WCHAR` | read from the code (and LibRaw's headers) |
| 7 | `pw-libraw` | `src/lib.rs` `wide` (for `pwlr_open(path: *const u16, …)`) | the path as UTF-16 with an ending NUL; off Windows from `to_string_lossy` | compiles; the C side (row 6) does not, and a 32-bit `wchar_t` would read the UTF-16 wrongly | read from the code |
| 8 | workspace / `pw-loupe` | workspace `Cargo.toml`: `eframe` with `default-features = false`, features `glow`, `accesskit`, `default_fonts`, `clipboard` | the window system: neither `x11` nor `wayland` | does not compile: in `winit` 0.30.13 `x11_platform` and `wayland_platform` need the features (`build.rs`), so on Linux no platform is set and `platform_impl/mod.rs` stops with `compile_error!("The platform you're compiling for is not supported by winit")` | read from the code (and `winit`'s source) |
| 9 | `pw-loupe` | `Cargo.toml`: `rfd = { version = "=0.17.2", default-features = false }` | the file and message dialogs: neither `xdg-portal` nor `gtk3` | does not compile: without `gtk3`, `rfd` builds `backend/xdg_desktop_portal.rs`, which uses `pollster`, an optional dependency only the `xdg-portal` feature turns on | read from the code (and `rfd`'s source) |
| 10 | `pw-ingest`, `pw-loupe`, `pw-metadata` | `Cargo.toml` `[target.'cfg(windows)'.dependencies]` | `windows-sys` 0.61.2 | works: not built elsewhere | read from the code |
| 11 | `pw-loupe` | `build.rs` `main`, `version_resource`, `find_rc_exe` | on Windows with MSVC: the Common Controls 6 manifest, `rc.exe` from the Windows SDK, the icon and the version resource; on every platform `RAWSTRIDE_COMMIT` from `git` | works: the Windows part is skipped (no icon or version resource) | read from the code |
| 12 | `pw-loupe` | `src/main.rs` line 8, `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` | no console window in a release build | works: the attribute applies to Windows targets only | read from the code |

**Saving, moving and deleting** (`pw-metadata`)

| # | Crate | File and function | What it does | Off Windows today | Source |
|---|---|---|---|---|---|
| 13 | `pw-metadata` | `fileops.rs` `free_space`, `is_read_only_volume`, `is_locked` | `GetDiskFreeSpaceExW`; `GetVolumePathNameW` + `GetVolumeInformationW`; an open with `share_mode(0)` and `ERROR_SHARING_VIOLATION`/`ERROR_LOCK_VIOLATION` | returns an error: `Error::Unsupported("… is only available on Windows")` | read from the code |
| 14 | `pw-metadata` | `fileops.rs` `can_write` | the checks of ADR 0007 §9.1 point 2, using row 13 | returns an error: `Refusal::Error` with row 13's text, for every file | read from the code |
| 15 | `pw-metadata` | `fileops.rs` `replace`, `move_new`, `replace_by_rename` | `ReplaceFileW`; `MoveFileExW` with `MOVEFILE_WRITE_THROUGH` and without replacing; two `move_new` calls | returns an error: `replace` gives `ReplaceError::OriginalIntact`, `move_new` `Unsupported`, so `replace_by_rename` fails at its first move | read from the code |
| 16 | `pw-metadata` | `fileops.rs` `flush`, `set_modified`, `temp_name`, `unique_number` | `File::sync_all`, `File::set_modified`, the `.pwtmp-…`/`.pwbak-…` names | works (standard library on every platform) | read from the code |
| 17 | `pw-metadata` | `safe_write.rs` (the transaction; `can_write` at the start, `is_read_only_volume` and `free_space` for a new sidecar, then `flush`, `replace` or `move_new`) | every write of ratings, labels, edits, capture times and templates | returns an error: refused at the first check, before any file is written | read from the code |
| 18 | `pw-metadata` | `relocate.rs` `move_group`, `move_back` (through `fileops::move_new`) | moves an image's group to `_rejected`/`_picked` and back (ADR 0017 U9b) | returns an error: the first move fails, nothing is moved | read from the code |
| 19 | `pw-metadata` | `relocate.rs` `reason_of_io` | Windows errors 32/33 and 80/183 in RawStride's own words | works: the system's text instead | read from the code |
| 20 | `pw-metadata` | `journal.rs` (the recovery's `fileops::move_new` of a backup) | puts an original back after a crash (ADR 0007 §9.5) | returns an error for such an entry; with row 17 no entry is ever written off Windows | read from the code |
| 21 | `pw-metadata` | `recycle.rs` `mod imp` (`drive_allows_delete`, `inspect`, `delete_group`) | the Recycle Bin (ADR 0018): drive type, volume GUID, the bin's registry settings, `SHFileOperationW`, `SHQueryRecycleBinW` | returns an error: `DeleteRefusal::Unsupported`; nothing is touched | read from the code |
| 22 | `pw-metadata` | `read.rs` `source_key`, `find_sidecars`, `sidecar_as_stored` | ExifTool's `SourceFile` key in lower case on Windows; sidecars found by two direct look-ups on Windows, by listing the folder elsewhere, without regard to case | works (the `not(windows)` branch lists the folder) | read from the code |
| 23 | `pw-metadata` | `exiftool.rs` `start_with` | `CREATE_NO_WINDOW` for the ExifTool process | works (no flag needed) | read from the code |
| 24 | `pw-metadata` | `exiftool.rs` `exiftool_program`, `EXIFTOOL_FILE_NAME` | `exiftool.exe` in the program folder, else `exiftool` on PATH | works when `exiftool` is on PATH (a file named `exiftool.exe` beside the program is not expected off Windows) | read from the code |

**The import and the card** (`pw-ingest`)

| # | Crate | File and function | What it does | Off Windows today | Source |
|---|---|---|---|---|---|
| 25 | `pw-ingest` | `volumes.rs` `card_volumes` | the drives `A:\`–`Z:\` with a `DCIM` folder; off Windows `/Volumes`, `/media` and `/run/media`, two levels down | works (the `not(windows)` branch exists) | read from the code |
| 26 | `pw-ingest` | `eject.rs` `eject` (with `eject_with_verb`: `powershell.exe` from `SystemRoot`; `eject_through_device`: SetupAPI and `DeviceIoControl`) | ejects the card's drive after an import (T156) | does nothing: `drive_of` finds no drive letter in a Unix path, so the answer is "The source is not a drive, so nothing was ejected."; the `not(windows)` text "Ejecting {drive} is only supported on Windows." is not reached | read from the code |
| 27 | `pw-ingest` | `lib.rs` `slot`, `copy_verified` | compares and sets the creation time on Windows (`FileTimesExt::set_created`) | works: only the modification time is compared and set | read from the code |

**The program** (`pw-loupe`)

| # | Crate | File and function | What it does | Off Windows today | Source |
|---|---|---|---|---|---|
| 28 | `pw-loupe` | `settings.rs` `settings_path`; `keymap.rs` `keys_path` and `field_values.rs` `field_values_path` (both beside it); `main.rs` `journal_folder`, `raw_stride_folder`, `templates_start_folder`, `templates_menu` | every file of RawStride's own under `%LOCALAPPDATA%\RawStride`: `settings.txt`, `keys.txt`, `field-values.txt`, `journal\`, ExifTool's config for templates, the templates folder | does nothing: without `LOCALAPPDATA` the defaults are used and nothing is saved; `open_journal` gives `None`, and then "RawStride still starts, but writes nothing" (its comment, T91); the template thread has no config folder (`NoConfig::NoFolder`); Apply Template lists nothing | read from the code |
| 29 | `pw-loupe` | `library.rs` `read_drives` | `GetLogicalDrives`, `GetDriveTypeW`, `GetVolumeInformationW`; `Drive` holds a letter (`char`) | does nothing: an empty list, so the library has no drives | read from the code |
| 30 | `pw-loupe` | `library.rs` `suppress_no_disk_dialogs` | `SetErrorMode(SEM_FAILCRITICALERRORS)` | does nothing (not needed) | read from the code |
| 31 | `pw-loupe` | `library.rs` `hidden_or_system` | the attributes Hidden and System | works: a name starting with a dot is hidden | read from the code |
| 32 | `pw-loupe` | `library.rs` `comparison_key`, `folder_key` | lower case and without `\\?\` on Windows | works (case kept) | read from the code |
| 33 | `pw-loupe` | `tabs.rs` `components_equal` (under `same_folder_lexically`, `inside_lexically`) | path components equal without regard to ASCII case on Windows | works (exact comparison) | read from the code |
| 34 | `pw-loupe` | `tabs.rs` `drive_letter`, `same_drive` (in `folders_to_watch`) | leaves out the folders on a drive being ejected | works: no Unix path has a drive, so nothing is left out | read from the code |
| 35 | `pw-loupe` | `monitor_profile.rs` `primary_monitor_profile_path` | `GetICMProfileW` for the primary monitor (ADR 0016) | does nothing: `Ok(None)`, so sRGB (`ProfileSource::Missing`) | read from the code |
| 36 | `pw-loupe` | `shell.rs` `rect_on_a_screen` | `MonitorFromRect` with `MONITOR_DEFAULTTONULL`, for the saved window place | works partly: always `true`, so a saved place off every screen is used as it is | read from the code |
| 37 | `pw-loupe` | `tasks.rs` `local_offset_seconds` (for `ClockTime::now`) | the time zone's offset through `FileTimeToLocalFileTime` | works with UTC: the Tasks list's times are UTC | read from the code |
| 38 | `pw-loupe` | `template_io.rs` `config_argument`, `short_path` | the `-config` path for ExifTool: as it is when ASCII, else its 8.3 form (`GetShortPathNameW`) | returns an error when the config path is not ASCII (`short_path` gives `None`, `NoConfig::NotAscii`); works when it is | read from the code |
| 39 | `pw-loupe` | `watcher.rs` `mod sys` (`ReadDirectoryChangesW` on an I/O completion port) | the folder watcher (ADR 0026) | does nothing: `Running::start` returns "folder watching is not supported on this system" and every folder is answered `Ended`; a tab is listed again only by hand | read from the code |
| 40 | `pw-loupe` | `external.rs` `show_in_explorer`, `explorer_select_argument` | `explorer.exe /select,"<path>"` (ADR 0019 §2.8) | returns an error: "File Explorer exists only on Windows", shown through `explorer_failed_text` | read from the code |
| 41 | `pw-loupe` | `external.rs` `start_program`, `images_that_fit`, `COMMAND_LINE_LIMIT` | starts the chosen program with the images as arguments (`Command::new(..).args(..)`); the plan counts Windows' limit of 32,767 UTF-16 units | works: the start is plain `std::process`; the limit is Windows' | read from the code |
| 42 | `pw-loupe` | `main.rs` `pick_program` | the dialog that chooses an external program, filtered on `exe` (`add_filter(.., &["exe"])`) | works once row 9 compiles, but it lists only files ending in `.exe` | read from the code |
| 43 | `pw-loupe` | `shell.rs` `take_key_press`; `main.rs` `draw_grid`, `draw_metadata_window`, `draw_columns`, `draw`; `main.rs` `draw_style_lab` | the shortcut modifier: every check reads `modifiers.ctrl \|\| modifiers.command`; only the Style Lab (debug builds) uses `Modifiers::CTRL` | works | read from the code |
| 44 | `pw-loupe` | `keymap.rs` (`KeyChord.ctrl`, `parse_chord`); `shell_text.rs` (the key texts "Ctrl+…") | keys are stored and shown as Ctrl, Shift, Alt | works (Linux keyboards have Ctrl) | read from the code |

**Names compared without regard to case on every platform** (not behind `cfg`; on a
case-sensitive file system two names that differ only in case count as one)

| # | Crate | File and function | What it compares | Off Windows today | Source |
|---|---|---|---|---|---|
| 45 | `pw-loupe` | `deletes.rs` `same_path` | two paths, component by component (Unicode lower case) | works; two such files count as the same | read from the code |
| 46 | `pw-ingest` | `paths.rs` `inside`; `register.rs` `same_part`, `parse_line`, `contains`; `lib.rs` `plan` (the destination keys) | a path inside another; the card's register of imported files; names planned in one destination | works; two such files count as one, and only one is imported | read from the code |
| 47 | `pw-metadata` | `relocate.rs` `companions`, `plan_into` | an image's companion files; names planned in one target folder | works; the accepted limit in `known-limits-accepted.md` ("Moves to `_rejected` and `_picked`") | read from the code |
| 48 | `pw-metadata` | `write_pool.rs` `write_key`; `lib.rs` `read_folder_values` | the key that puts two writes in order; a sidecar's name in a folder read | works; two such images share a key (their writes wait for each other) | read from the code |
| 49 | `pw-loupe` | `import_tabs.rs` `insert_name`, `contains_name`, `with_placed`; `capture_shift.rs` `folder_and_stem` | names of an import in a folder; RAW+JPEG partners | works; two such names count as one | read from the code |

File extensions (`.xmp`, `.jpg`, `.tif`, the RAW list) and sorting by name are also compared in
lower case everywhere; that is the same on every platform and is not listed.

**Tests that run only on Windows** (234 `#[test]` of 3,406)

| Crate | File | Windows-only tests | Why (the file's own comment, or the gate) |
|---|---|---:|---|
| `pw-imagecheck` | `tests/real_files.rs` | 5 of 5 (file) | the safe write uses `ReplaceFileW` |
| `pw-ingest` | `tests/ingest.rs` | 3 of 20 | creation times (`FileTimesExt`) |
| `pw-loupe` | `src/import_tabs.rs` | 1 of 13 | Windows paths |
| `pw-loupe` | `src/import_worker.rs` | 9 of 49 | the safe write and moves |
| `pw-loupe` | `src/library.rs` | 5 of 24 (and 1 only off Windows) | drives, attributes, `\\?\` |
| `pw-loupe` | `src/tabs.rs` | 5 of 43 | drive letters, `\\?\`, UNC |
| `pw-loupe` | `src/watcher.rs` | 18 of 40 | the Windows watcher |
| `pw-loupe` | `tests/exe_resources.rs` | 1 of 1 (file, `all(windows, target_env = "msvc")`) | the version resource |
| `pw-metadata` | `src/fileops.rs` | 13 of 16 | the Windows file operations |
| `pw-metadata` | `src/journal.rs` | 2 of 11 | `move_new` |
| `pw-metadata` | `src/recycle.rs` | 15 of 30 (and 1 only off Windows) | the Recycle Bin |
| `pw-metadata` | `src/relocate.rs` | 7 of 17 | `move_new` |
| `pw-metadata` | `src/worker.rs` | 30 of 67 (`mod real_exiftool`) | "The safe write uses Windows file operations." |
| `pw-metadata` | `tests/camera_data.rs`, `capture_time.rs`, `edit.rs`, `edits.rs`, `focus_point.rs`, `level_c.rs`, `safe_write.rs`, `template.rs` | 1, 9, 22, 27, 1, 17, 18, 15 (eight files) | the safe write |
| `pw-metadata` | `tests/sidecar.rs` | 8 of 9 | the safe write |
| `pw-metadata` | `tests/read.rs` | 1 of 23 | Windows paths |
| `pw-viewcore` | `tests/native_files.rs` | 1 of 19 | an exclusive open (`share_mode(0)`) |

**The tools** (workspace members, not shipped)

| # | Tool | File and function | What it does | Off Windows today | Source |
|---|---|---|---|---|---|
| T1 | `rea-probe` | `src/main.rs` | a small program with known code for checking the binary-analysis tool; its comment names `rea-probe.exe` | works (plain Rust) | read from the code |
| T2 | `preview-bench` | `build.rs` (only with the feature `turbojpeg`) | `turbojpeg.lib` from `x64-windows-static-md` | without the feature works; with it does not compile (`panic!`) | read from the code |
| T3 | `preview-bench` | `src/main.rs` `process_cpu_time`, `open_uncached` | `GetProcessTimes` through its own `extern "system"`; `FILE_FLAG_NO_BUFFERING` | works: no CPU time, and the reads are cached (its comment says so) | read from the code |
| T4 | `raw-decode-bench` | `build.rs` | the triplet, `.lib` names, `ws2_32` | does not compile (`assert!`, `panic!`) | read from the code |
| T5 | `raw-decode-bench` | `csrc/shim.c` (`pw_decode`, `pw_session_open`, …) | `libraw_open_wfile(lr, const wchar_t *)`, which `libraw.h` declares only under `_WIN32` | does not compile | read from the code (and `libraw.h`) |
| T6 | `raw-decode-bench` | `src/main.rs` `wide`, `mod sys` | UTF-16 paths; CPU time and peak memory from Windows | works as Rust (zeros for the metrics); the C side does not compile | read from the code |
| T7 | `raw-decode-bench` | `run.ps1`, `run-crops.ps1`, `run-openmp.ps1`, `run-tiles.ps1`, `run-verify.ps1`, `suite.ps1`, `openmp/vcpkg.json` | the bench's scripts in PowerShell | not run off Windows (Windows PowerShell) | read from the code |
| T8 | `pw-imagecheck` (examples) | `examples/check_timing.rs`, `examples/dng_damage.rs` `mod libraw_c`; `dng_damage.rs` `on_path` | LibRaw's C API through `libraw_open_wfile`; `exiftool.exe` or `exiftool` on PATH | works: a `not(windows)` `libraw_c` without the C API's steps | read from the code |

### 2. The survey of 2026-11-17

The survey is the backlog item "Linux and macOS ports" in `docs/tasks/backlog.md`, written at
commit `bf3c321`. Each of its points, in its order:

| Survey point | Today | Status |
|---|---|---|
| *Build:* `rust-toolchain.toml` lists only the MSVC target | the same (row 1) | holds |
| `.cargo/config.toml`, `pw-libraw/build.rs` and `pw-libjpeg/build.rs` assume `x64-windows-static-md` and `*.lib` names; `ws2_32` Windows only | the same (rows 2, 4, 5); the tools' `preview-bench` and `raw-decode-bench` build scripts too (T2, T4), which the survey did not name | holds |
| LibRaw's OpenMP: `libgomp` on Linux; `libomp` or an ADR 0006 exception on macOS | `vcpkg.json` still asks for `libraw[openmp]`; the zip and MSI ship `VCOMP140.DLL` with the MSVC runtime DLLs (`tools/package-dist.ps1`) | holds |
| `pwlr.cpp` takes a `wchar_t*` path, the Rust side sends UTF-16; LibRaw's wide-path stream is Windows only | the same (rows 6, 7); the headers confirm it: the constructor exists only with `LIBRAW_WIN32_UNICODEPATHS`. The same holds for `raw-decode-bench`'s `shim.c` (T5) | holds |
| `tools/check.ps1` and the `.cmd` scripts are Windows only | `check.ps1` is Windows PowerShell and starts `powershell` for `test-state.ps1`. The 16 `.cmd` files (`git ls-files '*.cmd'`) are all under `prototypes/` (phase 1–3, P7); none is used by the workspace | holds; the `.cmd` scripts are not part of the product |
| *Safe write:* `fileops.rs` returns `Unsupported` for `free_space`, `is_read_only_volume`, `is_locked`, `replace` and `move_new`; nothing can be saved | the same (rows 13–17); `replace` gives `ReplaceError::OriginalIntact` with the `Unsupported` text | holds |
| Unix versions: `statvfs`, `rename` + `fsync` of the folder, `renameat2` / `renamex_np`; `is_locked` has no Unix equivalent (an ADR 0007 decision); likely `libc` or `rustix` | no change; no direct `libc` or `rustix` dependency | holds |
| Six test files in `pw-metadata/tests/` are `#![cfg(windows)]` | at `bf3c321` five files were gated as a whole (`edit`, `edits`, `level_c`, `safe_write`, `template`) and `sidecar.rs` test by test. Today **eight** files are gated as a whole (`camera_data`, `capture_time` and `focus_point` added), `sidecar.rs` has 8 of 9 tests gated and `read.rs` 1; in all 234 Windows-only tests in the workspace (table above) | changed |
| *Worse off Windows:* settings, journal and field values need `LOCALAPPDATA` | the same, and also `keys.txt` (U8) and the templates with ExifTool's config (U13) (row 28); without the journal no write is made | changed (more files) |
| the drive tree is empty | the same (row 29) | holds |
| eject is Windows only (`diskutil`, `udisksctl`) | the same, and off Windows the answer is "The source is not a drive", not the "only supported on Windows" text (row 26) | holds |
| the monitor profile falls back to sRGB (ColorSync; colord or X11 `_ICC_PROFILE`) | the same (row 35) | holds |
| `local_offset_seconds` in `tasks.rs` is always UTC | the same (row 37) | holds |
| 5 shortcuts use `modifiers.ctrl` where macOS wants Cmd (`modifiers.command`) | no non-test code reads `modifiers.ctrl` alone, and none did at `bf3c321`: every check reads `modifiers.ctrl \|\| modifiers.command` (row 43). Only the Style Lab, in debug builds, uses `Modifiers::CTRL` | wrong when written |
| the moves' limits on case-sensitive file systems are in `known-limits.md` | they are in `known-limits-accepted.md`, "Moves to `_rejected` and `_picked`" (accepted for good, 2026-11-24) | changed (moved) |
| *GUI:* eframe's `wayland`/`x11` and rfd's `xdg-portal`/`gtk3` are off; one of each is needed on Linux | the same (rows 8, 9); from the dependencies' source, without them neither compiles for Linux | holds |
| glow works on macOS (OpenGL 4.1, deprecated) | not checked (macOS) | not checked |
| GUI_REQUIREMENTS §7's timings are Windows-only measurements | no measurement off Windows has been made since | holds |
| *Distribution:* `docs/distribution.md` (the portable zip) is Windows only | the same, and the MSI (ADR 0031 RL9, T305) and the release workflow (`release.yml`, `windows-latest`, `RawStride-<version>-windows-x64.zip` and `.msi`) have come since | changed (more) |
| macOS needs an `.app`, signing, notarization, `libomp.dylib` and a Mac; Linux a tarball or AppImage | not touched | holds |
| ExifTool shipping (ADR 0002 §2.5) per platform | `package-dist.ps1` and `ci.yml` take the Windows package (`exiftool-13.64_64.zip`, `exiftool.exe` + `exiftool_files`); off Windows the program looks for `exiftool` on PATH (row 24) | holds |
| *Size:* Linux about 1–1.5 weeks; macOS about as much again | written before the Recycle Bin, the watcher, Show in Explorer, the templates and the MSI; see I-6 | out of date |

**What has come since, or was there and not named** (the date is the commit that added the file
or function):

| What | Where | Since |
|---|---|---|
| The Recycle Bin (ADR 0018) | row 21 | 2026-11-18 (`recycle.rs`) |
| Show in Explorer and the `.exe` program picker (ADR 0019) | rows 40–42 | 2026-11-19 (`external.rs`) |
| The version resource, icon and its test (ADR 0031 RL2) | row 11, `tests/exe_resources.rs` | 2026-11-20 |
| The folder watcher (ADR 0026) | rows 34, 39 | 2026-11-21 (`watcher.rs`) |
| `keys.txt` beside the settings (U8) | row 28 | 2026-11-22 (`keymap.rs`) |
| The template thread's ExifTool config and its 8.3 path (U13) | rows 28, 38 | 2026-11-23 (`template_io.rs`) |
| The MSI and the release workflow (ADR 0031 RL9) | survey table, distribution | after the survey |
| The moves and the journal's recovery through `move_new` | rows 18, 20 | `relocate.rs` 2026-11-17, the survey's day; not named by it |
| The saved window place checked against the screens | row 36 | 2026-11-13; not named |
| Hidden/System attributes and `SetErrorMode` in the library | rows 30, 31 | 2026-11-14; not named |
| Names compared without regard to case on every platform | rows 45–49 | various; only the moves' part was named |

## Interpretation

Grouped by what a Linux build needs. Size: *small* (a day or less), *medium* (a few days),
*large* (a week or more). "ADR 0032/0033" says whether that ADR would remove the part.

**I-1. To compile** (rows 1–9, T2, T4, T5)

| Part | Size | Risk | ADR 0032 / 0033 |
|---|---|---|---|
| The Linux target beside the MSVC one in `rust-toolchain.toml` | small | low | neither |
| `eframe` with `x11` and/or `wayland`, `rfd` with `xdg-portal` or `gtk3` (GUI_REQUIREMENTS §6; the owner approves features as dependencies, `AGENTS.md` §3) | small in code | medium: new transitive packages for Linux, a licence and `cargo audit` look | neither |
| `pw-libraw` and `pw-libjpeg` build scripts: the triplet and the library file names per platform, `ws2_32` on Windows only, `libgomp` | medium | medium (the static link and OpenMP check of ADR 0006 must hold) | ADR 0033 removes both, libjpeg-turbo only if Q-R9 chooses zune-jpeg |
| `pwlr.cpp`: a `char *` UTF-8 path off Windows, with the same `LibRaw_bigfile_buffered_datastream` subclass (its `const char *` constructor exists on every platform) | small to medium | medium: the C++ shim, and the truncated-file check (`PwStream`) must keep working | ADR 0033 |

- **inference:** every other Windows call in the crates has a `not(windows)` branch (rows 10–49),
  so these four are all that stop a Linux build of the shipped crates; confirmed only by a build
  on Linux (a CI job on `ubuntu-latest`, which needs the owner).
- **hypothesis:** a Linux host gets its own target from `rustup` whatever `targets` lists, so row 1
  matters for a cross check from Windows (`cargo check --target …`) rather than for a build on
  Linux. Confirmed by the first Linux build.
- **inference:** of the tools, `raw-decode-bench` (T4, T5) and `preview-bench` with `turbojpeg` (T2)
  do not compile; they are benches for Windows and could be left out of a Linux build with
  `--exclude` or a `cfg`. `rea-probe` compiles.
- **macOS, at no extra work (inference):** neither `winit` nor `rfd` needs a feature for macOS (read
  from their sources: `winit`'s `macos_platform` and `rfd`'s `macos` backend have no feature gate;
  the gates are for the Linux and BSD backends), so rows 8–9 do not stop a macOS build; rows 1,
  4–7 do.

**I-2. To save safely** (rows 13–21)

| Part | Size | Risk | ADR 0032 / 0033 |
|---|---|---|---|
| Unix versions of `free_space`, `is_read_only_volume`, `replace` (the backup kept, `fsync` of the folder), `move_new` (never replacing: `renameat2` with `RENAME_NOREPLACE`, or `link` + `unlink` where it is missing) | medium | high: the safe write (ADR 0007 §9); the whole ignored run on Linux, with ExifTool | neither: ADR 0032 replaces ExifTool, not the file operations |
| `is_locked`: Unix has advisory locks only; what "locked by another program" means is an ADR 0007 decision | small in code | medium: a decision, not code | neither |
| The 234 Windows-only tests (table above): those of the file operations need Unix versions, not only a changed gate | medium | medium | neither |
| The journal folder off `LOCALAPPDATA` (see I-3), since without it nothing is written | small | low | neither |
| The trash instead of the Recycle Bin (ADR 0018's rules: never delete permanently, refuse a card and a drive without a trash), after the freedesktop.org trash specification, or a new dependency | medium | high: deleting files | neither |

- **inference:** with rows 13 and 15 done, the moves (row 18) and the journal's recovery (row 20)
  work too, because they use the same `move_new`.
- **inference:** a likely new dependency is `rustix` or `libc` (the survey's point); the trash may be
  a second one. Both need the owner's approval.

**I-3. To be usable** (rows 25–49)

| Part | Size | Risk | ADR 0032 / 0033 |
|---|---|---|---|
| RawStride's folder: one function instead of the five `LOCALAPPDATA` reads (row 28), `$XDG_CONFIG_HOME`/`$XDG_DATA_HOME` or `~/.config`, `~/.local/share` | small | low; macOS `~/Library/Application Support` at no extra work | neither |
| The library's drives (row 29): mounted volumes (`/media`, `/run/media`, `/mnt`; `pw-ingest` already scans the first two, row 25); `Drive` holds a letter today, so the type changes | medium | medium (the library's tree and its tests) | neither |
| The folder watcher (row 39): inotify (a new dependency or `rustix`) | medium | medium: a thread with cancellation (ADR 0026) | neither |
| Show in Explorer (row 40): the file manager through `xdg-open` on the folder, or D-Bus `FileManager1.ShowItems` | small | low | neither |
| The program picker (row 42): no `exe` filter off Windows | small | low | neither |
| The eject (row 26): `udisksctl unmount` + `power-off`, and a source path that is a mount point, not a letter | small to medium | medium (a card in use) | neither |
| The monitor profile (row 35): colord or X11 `_ICC_PROFILE`; Wayland has none stable | medium, or keep sRGB | low (sRGB is the fallback today) | neither |
| The local time (row 37): the time zone from the system (a new dependency or `libc`) | small | low | neither |
| The window place (row 36): the monitors from `winit` instead of `MonitorFromRect` | small | low | neither |
| The template config path (row 38): off Windows pass the path as it is (Linux passes UTF-8 bytes, no code page) | small | low | ADR 0032 (H1) would remove ExifTool's config |
| Names that differ only in case (rows 45–49): each place decides whether case matters off Windows | medium (many places, each small) | medium: a wrong choice imports or deletes the wrong file | neither |

- **inference:** the shortcuts need nothing for Linux (row 43); on macOS Cmd already works, and only
  the texts say "Ctrl" (row 44).
- **hypothesis:** with I-2 done and none of I-3, RawStride would run on Linux with an empty drive
  list, no automatic refresh, no settings saved and no writes (no journal folder); so the folder of
  RawStride's files (the first line) belongs with I-2, not later.

**I-4. To be packaged**

| Part | Size | Risk | ADR 0032 / 0033 |
|---|---|---|---|
| An AppImage or a Flatpak (ADR 0034 Q-Z2), with ExifTool (Perl) and `libgomp` | medium to large | medium | ADR 0032 removes ExifTool and Perl, ADR 0033 the OpenMP library |
| A Linux CI job and a check script that runs there (`check.ps1` starts `powershell` by name) | medium | low | ADR 0033 removes vcpkg from it |
| A release workflow job and its file names (`RawStride-<version>-linux-x64…`) | small | low | neither |

**I-5. What ADR 0032 and 0033 do and do not remove (inference).** ADR 0033 removes rows 3–7 and
most of I-4's native build (vcpkg, OpenMP, the C++ shim), libjpeg-turbo only with Q-R9's
zune-jpeg. ADR 0032 removes ExifTool from the package and row 38. Neither removes I-2 or the rest
of I-3: the file operations, the trash, the folders, the watcher, the drives, the monitor profile
and the case questions are RawStride's own.

**I-6. Size (hypothesis).** Compiling about 2–3 days (about 1 after ADR 0033); saving safely about
1–1.5 weeks with its tests and the trash; usable about 1 week; packaging about 3–5 days: about
3–4 weeks in all, against the survey's 1–1.5, because the Recycle Bin, the watcher, Show in
Explorer, the templates and the MSI came after it. Confirmed only when the tasks are written.

## Follow-up

**Corrections** (point 4: statements the map shows to be wrong or incomplete; the reviewer updates
the documents, this task changes none of them):

- **ADR 0034 §2, "Open in another program" as Windows-specific:** the start is plain
  `std::process::Command` with the images as arguments (row 41); only the program picker's `exe`
  filter (row 42) and the Windows command-line limit used by the plan are Windows' own. "Show in
  Explorer" is Windows only (row 40).
- **ADR 0034 §2, "the `FlushFileBuffers` of the safe write":** the flush is `File::sync_all`, which
  works on every platform (row 16). What is Windows only is `ReplaceFileW`, `MoveFileExW` and the
  checks of free space, read-only volume and locks (rows 13–15), and they carry the moves to
  `_rejected`/`_picked` and the journal's recovery as well (rows 18, 20).
- **ADR 0034 §2, "the Windows paths":** the tie is `LOCALAPPDATA`, read in five places (row 28);
  without it nothing is saved and no write is made (no journal).
- **ADR 0034 §2, the list is incomplete:** it lacks the eject (row 26), the local time (row 37),
  the window place (row 36), the template config path (row 38), the names compared without regard
  to case (rows 45–49), and the GUI dependencies' features (rows 8–9), without which the program
  does not compile on Linux.
- **ADR 0034 §2, "The build: LibRaw through vcpkg and the C++ shim":** libjpeg-turbo through vcpkg
  (`pw-libjpeg`, row 5) is the same kind of part; ADR 0033 removes it only if Q-R9 chooses
  zune-jpeg.
- **ADR 0034 §2, "egui and Slint both run on Linux":** true of egui, but egui as this workspace
  configures it does not compile on Linux until `eframe` and `rfd` get a Linux feature each
  (rows 8–9), which the owner approves.
- **The backlog item, "5 shortcuts use `modifiers.ctrl`":** wrong, also at `bf3c321`; every check
  reads `modifiers.ctrl || modifiers.command` (row 43).
- **The backlog item, "The moves' limits … are in `known-limits.md`":** they are in
  `known-limits-accepted.md`.
- **The backlog item, "Six test files in `pw-metadata/tests/` are `#![cfg(windows)]`":** eight
  today, plus 8 of 9 tests in `sidecar.rs` and 1 in `read.rs`; 234 Windows-only tests in the
  workspace.
- **The backlog item, "settings, journal and field values need `LOCALAPPDATA`":** also `keys.txt`
  and the templates.
- **The backlog item, the `.cmd` scripts:** all 16 are under `prototypes/`; none is used by the
  workspace.
- **The backlog item, the size:** out of date (I-6).
- **`README.md`, "RawStride runs only on Windows today":** not wrong. The map adds only that it
  also does not compile elsewhere (rows 4–9), which the paragraph does not need to say.

**Open, for the reviewer and the owner:**

- Whether the "compiles" inferences (I-1) are confirmed by a Linux CI job before Z3; it needs the
  owner (a new runner and, for the GUI, the features of rows 8–9).
- Whether I-2's Unix file operations and the trash wait for ADR 0007/0018 decisions (`is_locked`,
  what a "card" is on Linux) before any task is written.
