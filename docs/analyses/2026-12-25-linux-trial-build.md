# 2026-12-25 – workspace: a trial build on Linux, and the map of Windows code brought up to date

- Module: every workspace member
- Question: What stops a Linux build when it is really tried, what works and what does not once it
  runs, and what has changed since the map of 2026-12-02?
- Build: commit `e7647d3`, profile `dev` (with the changes of §1 in a copy that is not kept)
- Machine and conditions: a cloud container, Ubuntu 24.04 x64, 4 cores, no GPU (software OpenGL,
  Xvfb); Rust 1.100.1; ExifTool 13.68 (the Perl distribution) on PATH

This continues [`2026-12-02-windows-code-map.md`](2026-12-02-windows-code-map.md) (T402), which was
read from the code only. Its row numbers (1–49, T1–T8) are used here. Its crates `pw-*` are now
`rawstride-*`, and `pw-loupe` is `rawstride`. No code of the repository was changed: Linux stays
parked (ADR 0034, Z3), and the changes in §1 and §4 are trial code, not proposals for how to write
it.

## Measured / observed

### 1. What stops the build

LibRaw 0.22.3 with OpenMP and libjpeg-turbo built from the repository's own `vcpkg.json` with
`vcpkg install --triplet x64-linux`, unchanged, in 1.5 minutes. `cargo check --workspace
--all-targets` was then run until nothing more stopped it:

| # | What stops | The change that got past it in the copy | Old map |
|---|---|---|---|
| B1 | `rfd` without `xdg-portal` (or `gtk3`): its own build script stops | the feature `xdg-portal` | row 9 holds |
| B2 | `eframe` without `x11`/`wayland` (changed together with B1, so not seen to fail by itself) | the features `x11` and `wayland` | row 8 |
| B3 | `rawstride-libraw/build.rs`, `rawstride-libjpeg/build.rs`: the Windows triplet, `.lib` names, `zs`, `ws2_32` | `x64-linux`, `lib….a`, `z`, `gomp` | rows 4, 5 hold |
| B4 | `pwlr.cpp`: `PwStream` is built on `LibRaw_bigfile_buffered_datastream`, which LibRaw declares **only** with `LIBRAW_WIN32_CALLS` | `LibRaw_bigfile_datastream`, which exists everywhere and has no read buffer of its own | **row 6 and I-1 were wrong**: they said the class exists on every platform |
| B5 | `pwlr_open` takes `const wchar_t *`, `wide` sends UTF-16 | `const char *` and the path's bytes | rows 6, 7 hold |
| B6 | `rawstride/src/main.rs` calls four functions that exist only on Windows, outside any `cfg`: `catalog_kept_folder`, `drop_removed_roots_from_draft`, `known_gone`, `send_folder_removal` (the folder delete, T649) | four empty stand-ins | **new**; I-1's "every other Windows call has a `not(windows)` branch" is no longer true |
| B7 | Tests only: `#[path = "../../…/jpeg_fixture.rs"]` inside an inline module (`rawstride-libjpeg/src/lib.rs`, `rawstride-viewcore/src/native.rs`, `rawstride-metadata/src/worker.rs`, `rawstride/src/import_worker.rs`): Linux wants every folder of the path to exist, Windows does not | the empty folders were created | **new** |
| B8 | `tools/raw-decode-bench`: its build script and `shim.c` | left out with `--exclude` | T4, T5 |

- `rust-toolchain.toml`'s Windows-only `targets` did not matter for a build on Linux (row 1; the old
  map's hypothesis is confirmed).
- B1–B5 changed six files (20 lines added, 33 removed).
- **Packages:** 112 packages are built only on Linux (146 are built on Windows). By their
  own `license` fields all are MIT, Apache-2.0 (also with the LLVM exception) or Zlib, or a choice
  that includes one of them. `about.toml` lists only the Windows target, and no `cargo audit` was
  run on the longer lock file.

### 2. The tests

`cargo test --workspace --exclude raw-decode-bench`, with only §1's changes, against the Windows run
of the same code (`check.ps1` on GitHub: 5,659 passed, 172 ignored), compared by test name:

| | Tests |
|---|---:|
| On Windows | 5,831 |
| Only on Windows (not compiled on Linux) | 983 |
| Only off Windows | 3 |
| On Linux | 4,851 |
| of them passed / failed / ignored | 4,651 / 80 / 120 |

The 983 replace the old map's 234 of 3,406 (counted then in the source, now from the two runs):

| Crate | Only on Windows | Where most of them are |
|---|---:|---|
| `rawstride` (`main.rs`) | 463 | the catalog's window tests 410, folder delete 24, folder rename 18 |
| `rawstride` (the library and `tests/`) | 229 | `catalog_index` 141, `watcher` 18 |
| `rawstride-metadata` | 277 | the safe write's files in `tests/` 146, `worker` 48, `folder_delete` 24, `recycle` 17, `fileops` 16 |
| `rawstride-catalog` 5, `rawstride-imagecheck` 5, `rawstride-ingest` 3, `rawstride-viewcore` 1 | 14 | |

The 80 that failed:

| Crate | Failed | Why |
|---|---:|---|
| `rawstride-metadata` | 5 | the moves: `move_new` is Windows only (row 15) |
| `rawstride`, `main.rs` | 32 | positions written from the map: `replace` is Windows only (they pass in §4) |
| `rawstride`, `main.rs` | 1 | the catalog has no lock off Windows (N3 below) |
| `rawstride`, `main.rs` | 12 | the tests use paths such as `C:\t\News.xmp`, which Linux does not split |
| `rawstride`, the library | 30 | the same: paths such as `D:\Import\A\1.arw` and `C:\Tools\viewer.exe` in the tests |

Every test that ran in the other crates passed, among them the decoding, the colour, the map, the
catalog's database and the import. The 120 ignored ones include those that need real camera files,
so **no real RAW file has been opened on Linux**.

### 3. The program itself

Started on a virtual X11 screen, with `LOCALAPPDATA` set to a test folder unless said otherwise.
The system library `libxkbcommon-x11` had to be installed; without it the program stops at the start.

| Tried | Result |
|---|---|
| Open a folder named `Åre höst`, the contact sheet, thumbnails | works |
| The preview of a RAW file (a made-up DNG), with histogram and exposure | works |
| The same DNG cut short | refused as damaged, as on Windows, so `PwStream`'s count works on the other class |
| ExifTool's camera data in the inspector | works |
| The Map with the built-in world map | works |
| Settings saved | works with `LOCALAPPDATA` set; without it "the default settings are used" and nothing is saved |
| A rating on a JPEG | "Could not save the rating …; the file is unchanged": refused, nothing damaged |
| The folder tree | empty; no folder is watched (one line of text at the start) |
| The monitor's profile | "No display profile – shown as sRGB" |

Not tried: Wayland, a real graphics card, the file dialogs, a card and its eject, an import, the
catalog in the window, speed, a release build.

### 4. The safe write, with trial Unix functions

In the copy the five functions of `fileops.rs` that only return an error off Windows were given
short Unix bodies: `statvfs` for `free_space` and `is_read_only_volume`, a hard link and a removal
for `move_new` (never replaces a file), the existing `replace_by_rename` for `replace`, and
`is_locked` always `false`. The Windows gate was taken off the nine test files of the safe write, off
`sidecar.rs` and off `worker.rs`'s `real_exiftool`; one test and two `share_mode` calls that cannot
compile were left out.

- `rawstride-metadata`: **867 passed, 2 failed**, 31 ignored, with the real ExifTool. The two are
  about a file locked by another program, which this trial answers with `false`.
- `rawstride`'s `main.rs`: the failures went from 45 to 13 (the 12 with Windows paths and the
  catalog's lock).
- In the program a rating of 3 on a JPEG was saved, and ExifTool reads it from the file.

What this does not show: that a power cut is survived (the trial did not flush the folder after the
renames), that owner, permissions and extended attributes are kept (`ReplaceFileW` keeps their
Windows counterparts), or that it works on exFAT cards and network drives, some of which have no
hard links.

### 5. What has changed in the map since 2026-12-02

The functions of rows 2–49 are still there, with the same behaviour off Windows (found by name and
by their `cfg` lines, not all read again); row 6 is corrected by B4 and row 1 by §1. Beside rows
45–49, more comparisons without regard to case have come with the catalog and the folder changes;
they were not listed one by one.

Row 28 grows: `LOCALAPPDATA` is also read for the catalog (`rawstride-catalog/src/lib.rs`
`default_path`), the map's tiles (`map_tiles.rs`) and the time of the last update check
(`update_check.rs` `last_check_path`).

New Windows-only code:

| # | Crate | File and function | What it does | Off Windows today |
|---|---|---|---|---|
| N1 | `rawstride-metadata`, `rawstride` | `folder.rs`, `folder_delete.rs`, `recycle_folder.rs`, the worker's folder requests; in the program some 55 functions of `main.rs` and the texts | Rename, Move and Delete Folder | not compiled; Move Folder and Delete Folder do nothing when chosen; dragging a folder is off |
| N2 | `rawstride` | `catalog_volumes.rs` `catalog_place`, `folder_on_letter`; `CatalogPlace.letter` | which disk a catalog folder is on, by drive letter and volume | returns an error ("not supported"), so no folder can be put in the catalog |
| N3 | `rawstride-catalog` | `writer.rs` `open_lock` (an exclusive open of `….lock`) | only one program writes to a catalog | **does nothing**: two programs can write to the same catalog; N2 hides it today |
| N4 | `rawstride` | `http.rs` (WinHTTP) | the online map's tiles and the update check | returns an error (`Unsupported`) |
| N5 | `rawstride` | `update_check.rs` `open_release_page` | opens the release page in the browser | returns an error |
| N6 | `rawstride` | `computer_zone.rs` | the computer's time zone with each year's rules | works without an answer: the zone is unknown, never guessed |
| N7 | `rawstride` | `catalog_index.rs` `background_priority`; `rawstride-metadata` `exiftool.rs` `creation_flags` | low priority for background work | does nothing |
| N8 | `rawstride` | `catalog_scan.rs` `excluded_directory` | leaves out hidden and system folders and links | works: names that start with a dot |
| N9 | `rawstride` | `library_catalog.rs` `folder_spelling` | the disk's own spelling of a folder | not compiled |

## Interpretation

- **Building is smaller than the old map thought; keeping it building is not free.** B6 shows that
  the rule "Windows code behind `cfg` with a `not(windows)` branch" is not kept by itself: nothing
  tells anyone when it is broken. **Inference**; a Linux job that only runs `cargo check` (Q-Z12)
  would confirm and prevent it.
- **B4 is a choice, not only a name.** `LibRaw_bigfile_datastream` leaves the buffering to the C
  library. **Hypothesis:** that is fast enough on Linux; confirmed by timing real RAW files.
- **The safe write's design holds on Linux.** §4 is strong support: the same transaction, the same
  tests and the same ExifTool. **Inference:** what is left is the part §4 lists as not shown, and the
  decision about `is_locked` (Q-Z13), rather than a new design. It stays the part with the highest
  risk, because it writes to the user's files.
- **The catalog is the largest new part.** Its disks are named by drive letters (N2), it has no lock
  (N3), and 551 of the 983 tests that Linux never sees are its window and index tests. N3 must be
  solved before or together with N2, never after. **Inference** from the code and the counts.
- **Many failures come from the tests, not the program.** 42 of the 80 need other paths in the
  tests, not other code. **Inference.** How many of the 551 catalog tests need no more than that is
  not known.
- **A first useful version without the catalog is possible:** a folder, the contact sheet, the
  preview, the metadata and the map, with RawStride's own folder (row 28) and the safe write (§4).
  **Inference** from §3 and §4; which parts a first version has is the owner's choice.
- **Size:** the old map's 3–4 weeks (I-6) is not replaced by a new figure. Its compile part was too
  large, but the catalog, the folder changes and the network part (N1–N5) are not in it.

## Follow-up

- ADR 0034 §2 and the backlog's "Linux and macOS ports" point here (changed together with this
  document).
- Questions for the owner if Z3 is taken up, beside Q-Z2, Q-Z12 and Q-Z13: whether the catalog is in
  the first Linux version, and which systems it is for (X11 and Wayland, which distributions).
- Before a Linux version is given to anyone: real RAW files from each supported camera, the ignored
  tests, a real graphics card, Wayland and a card reader.
