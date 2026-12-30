# RawStride

[![CI](https://github.com/Bokehlicious/RawStride/actions/workflows/ci.yml/badge.svg)](https://github.com/Bokehlicious/RawStride/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Bokehlicious/RawStride)](https://github.com/Bokehlicious/RawStride/releases/latest)
[![License: GPL-3.0-or-later](https://img.shields.io/badge/license-GPL--3.0--or--later-blue)](LICENSE)
![Platform: Windows](https://img.shields.io/badge/platform-Windows-0078D6)
[![Support on Ko-fi](https://img.shields.io/badge/Ko--fi-support-FF5E5B?logo=ko-fi&logoColor=white)](https://ko-fi.com/bokehlicious)

A fast and lightweight photo culling and ingest program for Windows: copy the photos off the card,
step through them quickly, rate and label them, and add IPTC metadata.

> **Status: in development; latest release `0.13.0` (2026-12-30), an early version, with an
> installer and a portable zip for Windows on the
> [Releases page](https://github.com/Bokehlicious/RawStride/releases/latest).** The program
> (`rawstride.exe`, built from the crate `rawstride`; eframe + egui) has the loupe and preview, the
> contact sheet, folder tabs, the import dialog, ratings and labels, filter and multi-selection, TIFF
> viewing, colour management, the metadata window and a catalog across folders (off until turned
> on) with smart collections, a map of where images were taken and matching GPX tracks. See
> [Planned](#planned) for what is not there yet.

The project was called PhotoWorkflow until 2026-11-09 ([ADR 0012](docs/adr/0012-product-name-rawstride.md)).

![The contact sheet: folders on the left, thumbnails with ratings and labels in the middle, the inspector with camera data and histogram on the right](docs/images/contact-sheet.jpg)

## What it does

- **Import:** copies from a memory card to a destination and an optional backup, with folder and
  file name templates, and can write a metadata template into the copies and eject the card.
- **Culling:** a contact sheet and a loupe built for speed: RAW files are shown from their embedded
  preview or rendered with LibRaw, and the next image is prepared ahead.
- **Assessment:** temporary exposure (also the camera's own brightness, worked out from the
  embedded JPEG for every RAW format), shadow lifting, white balance, sharpening and a channel view
  in the preview, clipping and focus marks with their own levels and colours, an EV histogram, and
  the camera's focus point for Sony; nothing is written to the file.
- **Ratings and labels:** stars, reject and colour labels in XMP (`xmp:Rating`, `xmp:Label`), read
  and written the way other photo programs do.
- **Metadata:** IPTC Core and Extension in XMP, and the older IIM, following the IPTC standards. A
  proprietary RAW file is never modified: its metadata goes into an XMP sidecar. DNG, JPEG and TIFF
  get the metadata inside the file, written safely (a backup and a check after every write).
- **All camera data:** every Exif and maker tag of the current image, by group, in the inspector
  and the preview, with a search box and Copy; Info also shows exposure compensation and the
  image size.
- **Search and filter:** a search box (Ctrl+F) over the file name and the IPTC text fields, and a
  "Filter…" window with conditions on camera, lens, exposure, capture date, file type and IPTC
  fields, together with the star and label filter.
- **A catalog across folders:** turned on in Settings, it lists and searches the images of all the
  folders you choose, by year and month, by folder or by a search, also on drives that are not
  connected. It is an index only: your metadata stays in the image files and sidecars. A switch
  at the top of the library shows either your folders or the catalog, each with its own tabs.
- **Smart collections:** saved searches over the whole catalog, each with its number of images, made
  from rules or from what a tab is searched and filtered by.
- **Renaming, moving and deleting folders:** rename a folder or move it within a drive, from the
  menus or by dragging it in the library; the open tabs, favorites, recent folders and the catalog
  follow, and Ctrl+Z undoes it. Delete a folder to the Recycle Bin, after a question that says what
  it holds.
- **Positions and a map:** see a folder's or the catalog's images as pins on a built-in world
  map, or on OpenStreetMap's street map if you turn it on, and give images a position by dragging
  them from the filmstrip onto the map, by a right-click on the map or with Set on Map…; edit or
  remove a position in the metadata window and the Location section.
- **Matching a GPX track:** give images positions from recorded tracks, by the time each was taken,
  after a look at the result on a map.
- **Correcting the capture time:** shift the capture time for one camera or several, or set it
  from one image's known time, for example when a camera's clock was wrong, with an optional
  time zone.
- **Metadata templates:** fill in and save templates as XMP files, load and save them from the
  metadata window, and apply them to the marked images from the right-click menu or to every
  image of an import; text fields can hold variables such as `{date}` and `{name}`.
- **Editor profiles:** see which images have been edited or exported in another program (a
  profile for DxO PhotoLab is built in), with the exports kept under their original, and switch
  the preview between an original and its export. The crop saved by DxO PhotoLab can be shown
  on the original.
- **Settings:** choose which sections and fields the metadata window shows and in which order,
  and change the keyboard shortcuts.
- **A check for a new version:** from the Help menu, or at startup if you turn it on (at most once
  a day), with a link to the release; nothing is downloaded or installed.

| Loupe | Metadata window |
| --- | --- |
| ![The loupe: one image at fit size with clipping shown, the filmstrip below and zoom and histogram on the right](docs/images/loupe.jpg) | ![The metadata window over the contact sheet, showing the IPTC Content fields](docs/images/metadata.jpg) |

**Cameras:** the goal is most cameras, through LibRaw. Development and testing use Sony (ARW),
Panasonic (RW2), Fujifilm (RAF), Olympus/OM System (ORF), Canon (CR2 and CR3) and DNG files.

**Files named `.pwtmp-` or `.pwbak-`:** when RawStride writes metadata into a file, it first
writes and checks a temporary copy (`<name>.pwtmp-<hex>.<ext>`), then puts the copy in the
original's place and keeps the original as a backup (`<name>.pwbak-<hex>.<ext>`) until the result
has been read back. Normally you never see them. If RawStride closes in the middle of a write (a
crash or a power cut), it resolves them at the next start: it deletes them, or puts the backup
back if the original is missing. If it cannot tell which file to keep, it leaves them and shows a
message naming the image and its backup. If the final read-back fails, the write is reported as
failed and the backup is kept. RawStride does not list these files in its own views.

## Planned

Not in RawStride yet, roughly in the order they are planned. The order can change, and there
are no dates.

- **The camera's focus point for more cameras:** Panasonic, Fujifilm, Olympus/OM System, Canon
  and Ricoh.
- **Rename, copy and move** selected images, with their sidecars, also by dragging them to a
  folder.
- **Move folders to another drive,** with the catalog and the open tabs following.
- **Export:** JPEG and TIFF at a chosen size, with colour conversion and metadata.
- **The camera's crop frame:** the aspect ratio chosen in the camera shown on the image.
- **Signed releases.**

Ideas and wishes are welcome as [issues](https://github.com/Bokehlicious/RawStride/issues/new/choose).

## Try it

Testers are welcome, especially with cameras and file types other than the ones above.

1. Download one of the two from the
   [Releases page](https://github.com/Bokehlicious/RawStride/releases) (Windows 10 or 11, x64;
   nothing else to install, ExifTool is included):
   - `RawStride-<version>-windows-x64.msi`, the installer: run it, and RawStride is in the Start
     menu. It installs for you only and needs no administrator rights.
   - `RawStride-<version>-windows-x64.zip`, the portable version: unpack it anywhere and start
     `rawstride.exe`.
2. Neither is signed yet, so Windows SmartScreen warns the first time: choose "More info", then
   "Run anyway".
3. **Try it on copies of your photos first.** RawStride writes ratings, labels and metadata (into
   XMP sidecars for RAW files, into DNG, JPEG and TIFF files themselves), and this is an early
   version.

Found a bug, or a file that does not open? [Open an issue](https://github.com/Bokehlicious/RawStride/issues/new/choose);
the form asks for what helps. Ideas are welcome the same way. To remove RawStride, uninstall it in
Installed apps (the installer) or delete its folder (the zip); your settings stay in
`%LOCALAPPDATA%\RawStride` until you delete that folder too.

## Building

Windows 10 or 11, x64. RawStride runs only on Windows today; if you would like it on Linux or
macOS, open an issue to say so. See [docs/building.md](docs/building.md): Visual Studio Build Tools, Rust,
vcpkg and ExifTool, then

```powershell
vcpkg install --triplet x64-windows-static-md
cargo run --release -p rawstride
```

The tests that read real camera files need the maintainer's test files and are skipped without
them, also in CI: a green CI run does not mean a RAW file was decoded or written
([docs/TESTING.md](docs/TESTING.md) §11).

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). Open an issue before a larger change. Test reports are
contributions too: a bug report with the camera and file type helps as much as code.

## How RawStride is developed

RawStride is written with AI coding agents, directed and reviewed by its maintainer.

- **The maintainer decides.** Requirements, architecture and every design decision are the
  maintainer's, recorded with their reasons in the [ADRs](docs/adr/) and
  [requirements](docs/GUI_REQUIREMENTS.md).
- **Agents do small, written tasks.** Each change starts as a task file under
  [`docs/tasks/`](docs/tasks/README.md) that states what to change, which files, and which tests
  to add. An agent carries out one task and leaves its change uncommitted.
- **Nothing goes in unreviewed.** Every change is reviewed against its task and must pass
  `tools/check.ps1` (formatting, personal data, `cargo audit`, all tests, clippy and documentation
  without warnings) before the maintainer approves it. Changes that affect what the user sees or
  what is written to files are also checked by hand in the running program.
- **The same rules bind people and agents.** [`AGENTS.md`](AGENTS.md) holds the rules every agent
  follows: no panics in non-test code, no new dependencies without approval, no weakened tests,
  and the [clean-room policy](docs/clean-room.md).

The task files are kept as part of the project's history: [`docs/tasks/done/`](docs/tasks/done/)
shows how each feature was specified and built. You do not need to read them to contribute; the
ADRs and [CONTRIBUTING.md](CONTRIBUTING.md) are the place to start. Contributions written with or
without AI tools are welcome under the same review.

## Layout

```
crates/        Rust libraries and the RawStride program (crate rawstride, rawstride.exe)
docs/          Architecture, requirements, ADRs, building, testing
third_party/   Notes, pins and licences for native dependencies
tools/         Developer scripts and benchmarks
tests/fixtures Small, licence-clean test files only
```

## Stack

| Area | Choice |
|---|---|
| Program | Rust, eframe + egui (renderer glow) |
| RAW decoding | LibRaw (vcpkg, static), plus a fast path for the embedded preview |
| JPEG decoding | libjpeg-turbo (vcpkg, static) |
| Metadata | ExifTool (one persistent `-stay_open` process) |

## Licence

RawStride is licensed under the GNU General Public License, version 3 or later
([LICENSE](LICENSE), [ADR 0002](docs/adr/0002-licensing.md)). LibRaw is used under the LGPL-2.1;
ExifTool is a separate program, used unmodified.

## Clean room

RawStride is developed under a [clean-room policy](docs/clean-room.md). No code, assets or
decompiled material from other products may enter this repository. Product names mentioned in the
repository are trademarks of their respective owners; RawStride is not affiliated with them.
