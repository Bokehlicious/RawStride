# Architecture (draft)

> **2026-12-04 (owner):** the crates were renamed for RawStride (ADR 0012 decision 6),
> superseding the 2026-11-09 decision to keep the `pw-` prefix.

> **2026-11-09 (owner):** the product is called **RawStride** (ADR 0012). Crate names keep the `pw-`
> prefix.

> **2026-11-12 (owner):** the interface is decided in [ADR 0017](adr/0017-interface-shell.md): a main
> window (library, folder tabs with the contact sheet, inspector, tasks), a full-screen preview (a separate window later) and
> a full metadata window. The crates below are unchanged; only the shell in `pw-loupe` is rebuilt.

> **2026-11-07 (owner):** the GUI is built in pure Rust with eframe + egui
> ([GUI_REQUIREMENTS.md](GUI_REQUIREMENTS.md)). The app crate below replaces `src-tauri` when the egui GUI
> takes over. Until then, the current Tauri app keeps working.

## Goals

1. **Culling speed above everything.** Moving to the next image must feel instant.
   To get there, we show the embedded JPEG preview first and only decode the RAW when the user asks for it.
2. **Safe ingest.** Every copy is verified, and the source card is never modified.
3. **Portable metadata.** User-facing metadata is written to XMP, so other tools can read it.
   The SQLite catalog is an index and cache, not the only copy.
4. **Lightweight.** The app starts fast, uses little memory when idle, and needs no background services.

## Camera support

- **Long term:** most cameras that LibRaw supports.
- **Development phase:** Sony A1 (ILCE-1) and A7R IVA (ILCE-7RM4A) (`.ARW`), Panasonic (`.RW2`) and DNG (`.dng`).
  These formats define the test set in `D:\PhotoWorkflowData\RAW`.
- Sony files are tested as **Compressed RAW** only, since that is the format in use. LibRaw still
  decodes Lossless Compressed and Uncompressed, but we neither test nor optimise for them in this phase.
- The fast path, which uses the embedded previews, is designed per format with a generic fallback.
  This means a camera without a usable preview still works, just more slowly.

## Crates

```
                                        ┌────────────────┐
                                        │ rawstride      │  eframe window, egui UI, view model
                                        └───────┬────────┘
        ┌──────────────────┬────────────────────┼─────────────────────┬────────────────────┐
        ▼                  ▼                    ▼                     ▼                    ▼
rawstride-ingest   rawstride-catalog   rawstride-metadata   rawstride-thumbcache   rawstride-render
        │                  │                    │                     │                    │
        └──────────────────┴───────────┬────────┴─────────────────────┴─────────┬──────────┘
                                       ▼                                        ▼
                                 rawstride-core                           rawstride-raw (LibRaw FFI)
```

| Crate | Responsibility |
|---|---|
| `rawstride-core` | IDs, errors, config, paths. No I/O. |
| `rawstride-raw` | ARW preview extraction (fast path) and the LibRaw full decode (slow path); the Exif colour space (ColorSpace and the Interop index `R03`, the Adobe RGB marker) of a file or a JPEG's APP1 (ADR 0016) |
| `rawstride-libjpeg` | JPEG decoding with libjpeg-turbo (TurboJPEG FFI), for JPEG files and embedded previews; the embedded APP2 ICC profile (ADR 0016) |
| `rawstride-metadata` | ExifTool process pool, EXIF/IPTC/XMP read and write; a write that ExifTool refuses is reported by kind (`WriteError`: read-only, not written, other). Milestone 8 added the IPTC property table, the value model, the reader with IIM/XMP/Exif reconciliation and conflicts and the sidecar rules, the write plan, the safe write (snapshot, verification, Windows file operations, the write journal), the ingest template modes, edits, validation warnings, the PLUS vocabularies, and the ExifTool version check (ADR 0007). `sidecar_build` reads with `quick-xml` where each property stands in a `.xmp` sidecar, or why RawStride does not change that file itself, and gives the checked bytes after single values, lists, texts in languages and structures are set or removed, or of a new sidecar (ADR 0032 H2). `sidecar_changes`: a write plan for a manufacturer RAW also holds what it changes in the sidecar as values in XMP's form, made from the same change as each of ExifTool's arguments, or which properties cannot be given; structures are given entry by entry, with what is kept. `sidecar_entries`: the sidecar's structures as they were read, with their empty and unreadable fields and the details that RawStride does not know, kept beside the values in `Metadata`, and the number of the old entry that each entry of a changed list comes from, which an edit can carry (`Edit::Numbered`); `ListSource` keeps it for a form while the user edits the list. The metadata window sends it for its own image. `sidecar_settle`: settles a plan's values against the sidecar as it is now, so that every detail stays with its own entry; a list that another program changed, or whose old entries cannot be told for certain, is left as it is, and a report says what was kept and what was left. `sidecar_write`: RawStride makes the copy of a sidecar from the settled values, in the same transaction as when ExifTool makes it (`safe_write`); ExifTool reads the copy, which must have exactly RawStride's bytes and the values asked for. A refusal is told apart from a failure by type. Every write (rating, edits, template, rotation, capture time) goes through `write_planned` there: with RawStride as the writer in `EditOptions` and a manufacturer RAW, RawStride tries first, and after a refusal, never after a failure, ExifTool writes the same plan; a place, person or other structure with a detail that ExifTool would lose, or that was to be left anyway, is then put back and the plan made again, with the places also the image's position (Q-E40). `WriteNote` says who wrote, why RawStride refused and what was kept or left. It comes with the worker's answer and with the import's writes; `WriteNote::to_tell` decides, without texts, what the user is due to be told (T730), and `save_note_text.rs` in the shell has the texts. Something that was left was not saved: a left position is not shown or counted as written. The app chooses RawStride; the line `sidecar_writer = exiftool` in `settings.txt` gives every write to ExifTool and is kept at every save (Q-E26). ExifTool makes every write |
| `rawstride-imagecheck` | The real image check of the safe write: previews compared byte for byte with `rawstride-raw`, the DNG opened with LibRaw (ADR 0007 §9.3, D4) |
| `rawstride-catalog` | SQLite schema, migrations and queries (WAL, single writer) |
| `rawstride-ingest` | Card detection, request validation, scan, plan, verified copy, renaming, backup, eject; shared by the Tauri app and the egui program |
| `rawstride-thumbcache` | Thumbnails from the embedded previews (never a RAW rendering), a small pool of background workers with visible-first priority, and an in-memory cache with a byte limit (ADR 0011). TIFF files are decoded from their image data with `rawstride-tiff` (ADR 0015). Thumbnails are converted from their source profile to the monitor profile with `rawstride-colour` (ADR 0016). A disk cache is not built: the first measurement showed it is not needed for the test set |
| `rawstride-tiff` | TIFF decoding to 8-bit RGB (`tiff` 0.9.1), one decode at a time in the process, an optional memory limit, and the box filter `fit` / `downscale`; shared by RawStride and the Tauri app (ADR 0015). For display, `decode_rgb8_for_display` reads the embedded ICC profile (tag 34675) and converts a 16-bit image before the reduction to 8 bit (ADR 0016) |
| `rawstride-colour` | ICC profiles and transforms with `moxcms` 0.8.1 (relative colorimetric, 8 and 16 bit), the transform cache, and the JPEG source rule (APP2 ICC, else the Exif Adobe RGB marker, else sRGB); a profile that cannot be used falls back to sRGB (ADR 0016) |
| `rawstride-resample` | Image reduction with a separable Lanczos-3 filter in linear light, 8 and 16 bit, the output rows split over up to 8 threads, without dependencies; shared by the view and the export (ADR 0027 §3.2, A-Q7) |
| `rawstride-map` | The map's plain part without egui: Web Mercator, the view, tiles; later the clusters and the built-in background (ADR 0028 L2, L2-Q1); reading the recorded tracks of a GPX file with `quick-xml` 0.41.0, its only dependency (ADR 0028 L6, L6-Q11), and finding images' positions in those tracks from their capture times |
| `rawstride` | The egui program, built as `rawstride.exe`: loupe, contact sheet, folder tabs, the import dialog with its worker (ADR 0009, 0010, 0011), and ratings and labels: the key map, the rating store with its ordered write queue, and the wait for pending writes at exit (ADR 0013), and filter and multi-selection: the filter and marking of each tab, the visible list, and one rating key on several images (ADR 0014), and TIFF files (ADR 0015), and the monitor profile read at start (named in the window title) and the status-line note for an unusable embedded profile (ADR 0016), and IPTC metadata: the metadata worker, journal recovery at start, the ExifTool check at start, the settings file and window (D10), and the metadata window (ADR 0007 D16, ADR 0017), which says for its own image which of the sidecar's entries each place, person or artwork comes from (ADR 0032 Q-E33). Much UI logic is plain Rust in its library and tested, but the program also has seven modules of its own (`metadata.rs` the largest) and `main.rs` holds state logic besides the drawing; the map of 2026-12-02 (`docs/analyses/2026-12-02-pw-loupe-map.md`) shows which code is logic, interface or mixed. `crates/rawstride/build.rs` embeds the Common Controls 6 manifest that `rfd`'s message box needs |
| `rawstride-viewcore` | The view core of the egui loupe: view model, plan, budgets and workers (ADR 0009). `set_files` takes a new file list (the loupe under a filter) and keeps the decoded views and sessions of the paths that remain (ADR 0014); a TIFF is opened whole with `rawstride-tiff` and shown as itself in both modes (ADR 0015); every session is converted from its source profile to the monitor profile, and reports when an embedded profile cannot be used (ADR 0016); views below 100 % reduced with `rawstride-resample` (Lanczos, linear light) and converted to the monitor profile after the reduction (ADR 0027 W1); the RAW sessions of a file are closed before it is written (T89) |
| `rawstride-render` | Image presentation in egui: texture upload and residency within the budget, through eframe's renderer only (no separate wgpu pipelines) |

## Storage on the dev machine

| Drive | Use |
|---|---|
| C: (NVMe, Kingston NV3) | Repo, build output, thumbnail cache, catalog |
| D: (SATA SSD) | `D:\PhotoWorkflowData` – test RAWs, cache experiments |
| E: (SATA SSD), F/G/H (HDD) | Ingest destinations and backup targets for testing |

Note: the NV3 is DRAM-less, and its sustained writes drop once the SLC cache is full.
Benchmark large ingests before choosing default destinations.

## Open questions

- ~~How GPU rendering integrates with the Tauri webview.~~ Settled 2026-11-07: there is no webview; the
  GUI and image presentation are eframe + egui (ADR 0008 §16).
- ~~eframe rendering backend (OpenGL through glow, or wgpu).~~ Settled 2026-11-07: **glow**, after the
  P7 measurements (ADR 0008 §18, GUI_REQUIREMENTS.md §7).
- ~~Thumbnail cache format and sizes.~~ Settled 2026-11-09 for now: thumbnails are made from the embedded
  previews on demand and kept in memory only; sizes 96–480 pt, default 200 (ADR 0011 §11, K5). A disk
  cache is reconsidered only if larger folders need it.
- ~~Catalog per volume or global.~~ Settled 2026-11-19: one global catalog, with the disks in a
  `volumes` table (ADR 0030 K-Q1).
