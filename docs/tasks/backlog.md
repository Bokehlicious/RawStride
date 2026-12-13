# Backlog

Ideas and work that wait for the owner's decision, an ADR or a new dependency before any task is
written. Not for agents.

- Accepted limits and leftovers ("a task only if it is seen") are in
  [`known-limits.md`](known-limits.md), by area.
- Leftovers that a planned step must take up are in that step's notes in `plans/`.
- An item that becomes a task, an ADR or a step, or is dropped, is removed from this file; git
  history and `done/` keep it. Nothing is struck and left here.
- Only what waits for the owner's decision is kept here (owner, 2026-12-01). A review's small
  leftover or a fault seen at a hand check becomes a task or goes to `known-limits.md`. A new item
  is a few lines: the details stay in the task, review or analysis it came from.

Reorganised on 2026-11-21 (owner): the earlier file mixed these three kinds and kept done items.

## Waiting for a decision or an ADR

- **The catalog's fallback encoding** (ADR 0030 K-Q29, owner, 2026-12-06, T461 review).
  The catalog uses Windows-1252 for legacy metadata that needs a fallback encoding. Decide how the
  catalog will use the encoding chosen in Settings and when existing index rows are read again
  after a change. Until then a folder set to Latin-1 can show different text from the catalog.

- **A metadata template writes the camera's position** (T547's review, 2026-12-13; older than T547).
  A template with a place (a city, for example) on an image with camera GPS also copies the camera's
  position into Location Created (`replace_in_first_entry` in `template.rs`). It then counts as a
  position the user has set, also in T552's confirmation. ADR 0028 L1-Q13 says that a position is
  written only when the user changes it, but names only edits of a place. The reviewer's proposal:
  L1-Q13 holds for templates too, and a small task of its own before T552.

- **Place names suggested from a position** (owner, 2026-12-13; left out of ADR 0028 by L-Q4).
  When an image gets a position, on the map for example, RawStride would suggest city, country and
  the other place fields that are empty. Taken up after ADR 0028 L5, when the owner has used the
  map. To decide then:
  - *The source:* an online service (more detail; needs the network, so after L9, and the service
    learns where the images were taken; its terms are checked), or a list of places in the program
    (no network; the map's Natural Earth data has only larger places, and a fuller list needs a
    licence check, ADR 0002).
  - *The rule* (the reviewer's proposal, not decided): only suggestions, only for empty fields,
    and nothing written before the user accepts.
  - *Which fields:* Location Created, the older City and Country fields, or both.

- **DNG ratings can still fail while stepping very fast** (T450 hand check, 2026-12-05).
  The short retry helps at a moderate pace. The lock precheck still refuses some writes during
  very fast stepping, reproduced on copies. Decide whether to coordinate preview reads with
  pending metadata writes (ADR 0007 §9.1 point 2). The steps and both observed messages are in
  [T450's hand check](done/T450-a-short-wait-for-a-locked-file.md#log).

- **An Android version** (owner, 2026-11-30; taken out of ADR 0034 the same day, for the owner to
  think over). The wish: a complement on journeys, on the owner's **existing** Android device
  (no new hardware; phone or tablet not yet said): **import** from a card, a **quick cull**
  (Rejected, stars, colour), metadata if it is not too hard, and a **simple edit of a single RAW
  image in the field, shared at once as a JPEG** (the engine of ADR 0033, or a
  ready-made open-source one, is the candidate). Notes from the discussion: the cull uses the embedded JPEG, not a RAW
  decode; ratings and the template go to XMP sidecars (needs ADR 0032 H2–H3); embedded writing
  in JPEG, TIFF and DNG is left out; a JPEG made for sharing is a new file, so ADR 0007 §9's risks
  do not apply to it (it needs a JPEG writer, ADR 0032 H6); file access on Android (an all-files
  permission or the system's document access) decides whether import is possible and how fast;
  the interface must be designed for touch, with no hover, right-click or shortcuts, and is a
  separate small app over the same core (technology to choose: Slint, egui, Compose or Qt; a
  spike first); the Rust core must build for `aarch64-linux-android` without ExifTool and
  LibRaw (ADR 0032, ADR 0033); a full demosaic's memory and time on the device and the GPU
  (Vulkan) are not measured. **Alternatives to weigh first:** a Windows tablet or a small laptop
  with today's RawStride (touch support is a far smaller task); existing Android RAW editors and
  the camera's own transfer of JPEGs. The owner's decision before any ADR.
- **The library tree's top level and icons** (owner, 2026-11-29, after T364's hand check; ADR
  0017 §6.7 U17-Q4–U17-Q7): Desktop, Pictures, Documents, Downloads, the user's folder and This
  PC above the drives; icons drawn by RawStride's own code (grey, or a muted yellow for folders);
  two more `windows-sys` features in `crates/pw-loupe/Cargo.toml`. Proposed in the ADR, postponed
  by the owner after U17's other changes; the owner's decision before any task.
- **Sony's phase-detect points on the image** (owner, 2026-11-29, ADR 0027 W9-Q11): some Sony
  files hold `FocalPlaneAFPointsUsed` and up to 15 `FocalPlaneAFPointLocation` values in a
  640 × 428 area (one ILCE-1 file of the owner's, mode Multi, has 6). W9a draws only
  `FocusLocation`. Open before any task: how the 640 × 428 area maps onto a 3:2 image, and
  whether the points add anything to the frame; test files with more such points.
- **The auto exposure rule's target** (W5's hand check, 2026-11-26; ADR 0027 §3.4, §4.4): the
  owner may want the auto-exposed view a little brighter than the 99.9th percentile 1/3 EV
  below clipping; to be tuned after T338–T340, when the owner has used auto exposure at start
  for a while.

- **Custom buttons in the template window's questions** (found at T293's review, 2026-11-23):
  `rfd` is built without its `common-controls-v6` feature, so "Discard the changes to the
  template?" and "{file} already exists. Replace it?" show OK and Cancel instead of Discard
  / Replace and Cancel; both answers work. Turning the feature on changes `pw-loupe`'s
  `Cargo.toml`, and the test binaries, which get no Common Controls 6 manifest, would then
  import `TaskDialogIndirect` and fail at start as before T47. Needs the owner's decision
  (keep OK/Cancel, or a task that turns it on and gives the tests the manifest). **Kept** at the
  sort after U13c, 2026-11-23 (owner): OK/Cancel for now; a later task would take every Windows
  question of the program, not only the template window's.
- **Swedish names for every IPTC property** (owner, 2026-11-12, after ADR 0007 D11): every
  property and structure field in T102's name table, so the Swedish info panel and editor show no
  English IPTC names. Today D11 names about 35 of them; the rest fall back to IPTC's English name.
  Needs the owner's approval of the full list; would become the second language's catalog below.
- **A second language: a text catalog with keys** (owner, 2026-11-14). Only when a second language
  is wanted (GR14: no language choice for now). Done already by T116–T121: every text the user
  sees is made by a function in a text module (rule 13), whole sentences from one template, the
  tests check the texts through those functions, and one test keeps Swedish letters out of the
  code. Left: one catalog with keys in place of the text modules; typed kinds instead of finished
  English sentences from the lower crates (`pw-ingest`'s form checks and eject results, the error
  texts of `pw-metadata`, `pw-viewcore`, `pw-thumbcache`); the tests then check the key or the
  catalog, no weaker than today. Needs an ADR first: a library (Fluent, rust-i18n; a new
  dependency, the owner's approval) or our own simple table.
- **Editing a list whose items have qualifiers, with the qualifiers kept** (ADR 0007 §8; T193 only
  keeps such a list unwritten). Needs RawStride to edit the XMP packet itself, since ExifTool
  13.59 cannot change or remove a qualified item. The limits until then are in
  `known-limits.md`, "Lists with qualifiers".
- **A filter bar of toggle buttons instead of drop-down lists** (owner idea, 2026-11-10, after T61;
  ADR 0014 §15): a row "0★ 1★ 2★ 3★ 4★ 5★" and a row of colour swatches, each clicked on and off,
  with a check box per row that turns the row on or off. Needs an amendment of ADR 0014 first: the
  star part would become a set of star values instead of the ≥ / = / ≤ condition (T60).
- **Value columns over the catalog** (owner, 2026-11-26, during S4's hand check; ADR 0030 K5,
  ADR 0022): columns side by side, for example Capture Date, Camera, Lens and File Type, each
  listing the catalog's values with the number of images for each and an "All" row at the top
  (the number of values and of images). Several values picked in one column mean "or", picks in
  different columns "and", and a pick narrows the other columns' counts. Capture Date as a tree
  of years, months and days. **Only in the catalog, not in a folder tab** (owner, 2026-11-26): a
  folder holds one shoot or day, so its columns would hold one or two values each, and the
  "Filter…" window's "is one of" rows cover a folder; over the catalog the values are in the
  database, so the counts are cheap queries. To build on the filter's model (a column as an "is
  one of" row) so a folder version stays possible if it is ever wanted. Open questions, settled
  with K5's questions: where the columns are shown (a panel above the contact sheet or the
  "Filter…" window); whether the columns and the window's rows are one filter; how picks change
  the other columns' counts; the date tree. Not in K5 (owner, 2026-12-07, ADR 0030 K-Q61): taken up after the owner has used the
  catalog for a while, as K6 and K7, and these questions are settled then. The user picks the
  field each column shows, since only a few columns fit on a screen (owner, 2026-12-13). Still
  open: how many columns, which fields can be picked (every field of "Filter…", ISO included, or
  fewer), the columns shown at first, and whether the choice is kept between sessions.
- **Search by place radius** (owner, 2026-12-13, ADR 0028 L-Q21, ADR 0030 §7): find the images
  taken within a distance of a point, in a folder tab or over the catalog. Taken up after ADR 0028
  L7, when the owner has used the map; until then a catalog tab's search shown on the map (L-Q19)
  covers much of the need. Open: how the point and the distance are chosen (on the map or in
  "Filter…"), and whether it is a row of "Filter…" like the others.
- **A single moved file suggested by the catalog** (ADR 0030 §3.5, K-Q92, 2026-12-09): a Missing
  image and a new image with the same name, size and capture time are only suggested as one, never
  matched silently. Not in K6; needs the owner's questions on how the suggestion is shown and
  accepted.
- **Rotate items in the right-click menu** (cold reads of T235–T237, 2026-11-20): ADR 0024 names
  only the Image menu, and the right-click menu's items and order are ADR 0019's (E-Q17). Needs an
  ADR addition if the owner wants them.
- **Smaller functions, not important** (owner, 2026-11-17, after ADR 0018–0025): each needs an
  ADR with the owner's answers before any task. Choosing images on the card before an import;
  importing from several cards at once; spell checking in the metadata window; a custom sort order
  (dragging images into an order of the user's own, beside U14's keys); printing and slide shows;
  uploading. Deliberately left out, not to be taken up: video (ADR 0005 choice 5) and deleting
  from the card (ADR 0005 choice 3, ADR 0018 §2.6).
- **ExifTool's timeout and version check wait for ADR 0032** (owner, 2026-12-01): a timeout when
  an ExifTool process hangs (today only the shutdown has one, `SHUTDOWN_TIMEOUT` in `pw-metadata`'s
  `exiftool.rs`; a hung worker also holds a delete, a move and an "Open in"), and a check that the
  ExifTool `tools/package-dist.ps1` ships is not below `MIN_EXIFTOOL_VERSION` (chain review of
  T270–T272, 2026-11-22; a tooling change, so a task). Both become tasks if ADR 0032 keeps
  ExifTool, and are dropped if it replaces it. Stays until ADR 0032 H9, where ExifTool's removal
  is decided (owner, 2026-12-04, sorted after H1).

- **Original and export as one image, also in the catalog** (owner, 2026-12-13). Takes in two
  items of 2026-12-04: "The export as the thumbnail in the contact sheet" (after W10's hand check:
  see the finished image when browsing a folder or a search result; a mark or frame for an
  editor's crop was dropped by the owner the same day) and "Search for images with an export, yes
  or no" (not in K5, ADR 0030 K-Q62: the catalog does not know whether an image has an export).
  - **Why:** RawStride does not edit; the export from the editing program lies beside its original
    as a file of its own. A folder tab already pairs them (ADR 0029 P3–P4: a confirmed export is
    hidden under its original, the marks, Shift+R), but a catalog tab does not (K5: the editor
    files would be read per folder on the window thread), so in a catalog search the original and
    its export are two unrelated images, and the catalog feels like a register of RAW files rather
    than the archive of the finished pictures.
  - **The walkthrough, agreed by the owner 2026-12-13:** the owner culls a new folder as today and
    sees the RAW files, since nothing is edited yet; sends the best to the editing program and
    exports. Back in RawStride, the cells show the finished picture instead of the RAW, with the
    export mark in the corner; the export file is not a cell of its own. A month later a catalog
    search for `fiskgjuse` shows each subject once, the edited ones as finished pictures. In
    "Filter…", Exported: yes gives only the finished ones, and no what still waits for editing.
    Shift+R switches the preview between original and export, as in a folder tab. An image on a
    disk not connected still shows the finished picture from the catalog's thumbnails. Rating
    and keywords act on the original as before; the export is only shown.
  - **Draft proposals, not decided** (numbered when written into the ADRs):

    | # | Question | Proposal |
    |---|---|---|
    | 1 | What the catalog keeps | When indexing, the catalog matches the editor profiles' patterns against the folder's file names it already lists, and keeps whether an edit file exists with its mtime, and the link from an export to its original. The export's `xmpMM:PreservedFileName` is read with its other metadata. No edit file is ever opened (ADR 0029 §2.2) |
    | 2 | The export in a catalog tab | Hidden under its original, as in a folder tab (P-Q27); only a confirmed export is hidden. View ▸ Show Exports as Own Images applies here too |
    | 3 | The marks in a catalog tab | The same three marks as in a folder tab, read from the catalog, not from the disk; this removes K5's reason (files read on the window thread) |
    | 4 | The finished picture as the thumbnail | A new View setting, **Show Exports on Thumbnails**, for folder tabs and catalog tabs alike, on by default while a profile is active. An image without an export shows the original as before. Rating, label, Delete and every command act on the original |
    | 5 | Searching | Three rows in "Filter…": **Edited**, **Exported** and **Export Older Than Edit**, yes or no, in both kinds of tab; in SQL in the catalog. Takes up K-Q62 |
    | 6 | Offline | The export is itself an indexed image with its own stored thumbnail, so an image on a disk not connected shows the finished picture with nothing new stored |
    | 7 | Keeping up | The change check sees a new or changed edit file as it sees a sidecar (K-Q31); the watcher of open folders and RawStride's own writes follow as before (K4). An export in a folder outside the catalog folders is not linked (a known limit) |
    | 8 | A profile changed in Settings | The links are counted again at the next change check; the page Catalog says that Update Catalog is needed. No file is read again, only listed |
    | 9 | Edge cases | An export deleted: the original loses the mark at the next check. An original missing while its export exists: the export is shown as an image of its own. A RAW+JPEG whose export names the RAW: linked to the RAW (P-Q26). With the catalog off only the folder tab's part applies (points 4 and 5) |
  - **On the map** (decided, owner, 2026-12-13, ADR 0028 L-Q20): the pair is one pin, the
    original's, and a position is written to the original only.
  - **Where and when (owner, 2026-12-13):** points 1–3 and 6–9 are ADR 0030 step K8, before ADR
    0028 L3, so the map in a catalog tab has one pin per subject (L-Q20). Points 4 and 5, also for
    folder tabs (an addition to ADR 0029), wait until after the map. The whole is about 12–20 Opus
    tasks, a schema change and one re-read of every image (estimate, unmeasured).

## Technical work

- **The next LibRaw release, and libjpeg-turbo 3.2.1** (release checks for 0.10.0, 2026-12-05,
  and 0.11.0, 2026-12-12; `docs/distribution.md`, "Making a release"). Take the next LibRaw release when it is out: it
  should hold the fix for CVE-2026-135167 (commit `d270dbf`) and the later checks in the CR3 and
  Nikon decoders; see whether LibRaw issue 894 (CVE-2026-135176) is fixed in it. libjpeg-turbo
  3.2.1 comes with a newer vcpkg `builtin-baseline`; ExifTool 13.65 has no security fix.
- **Large TIFF files that stutter when dragged between 50 % and 100 % in RAW mode** (T394,
  2026-12-02; waits for the owner's checks). T394's analysis
  (`docs/analyses/2026-12-02-pw-viewcore-tiff-drag.md`) found the cause for the small TIFFs (C1,
  task T403) but only two hypotheses for the large ones: C2, the RAW neighbours' shown views
  follow the centre and LibRaw re-renders them at every step of a drag; C3, a ProPhoto TIFF's open
  and a second whole-file decode for its statistics keep its session busy for seconds. The owner's
  checks (analysis §2) decide: `TN002683.tif` at 75 % in JPEG mode right after opening the folder
  (C1); `TN006967.tif` reached forward from `TN006658.tif` in RAW mode, and the CPU in Task Manager
  during a drag of `TN006025.tif` in each mode (C2); a large TIFF in JPEG mode first after a fresh
  open, and a drag again after 10 s standing still in RAW mode (C3). Then a task: F2 (no
  centre-following neighbour views during a drag, `state.rs` only) for C2, or the TIFF statistics
  from one decode (`pw-tiff`, `native.rs`) for C3. Best done after T403, so the small TIFFs no
  longer blur the result.

- **LibRaw's black and white levels and crop in `tools/raw-engine-bench`** (T407, 2026-12-03;
  for ADR 0033 Y3). The tool reports `n/a` for LibRaw's black level, white level and crop, so
  T407's explanation of `rawler`'s brighter images (LibRaw's full-scale white level against
  `rawler`'s camera white level; analysis `docs/analyses/2026-12-03-raw-engines.md`, point 5) stays
  a hypothesis. A tool task that reports them would turn it into a measurement; written when Y3
  is planned, or earlier if the owner asks.

- **The speed of an import of thousands of images with metadata** (owner, 2026-11-30, in the
  discussion of ADR 0032–0034; picked up when the owner chooses). The owner sometimes imports
  thousands of images that get the template in the same pass. What is known:
  `docs/analyses/2026-11-21-metadata-write-time.md` and ADR 0007 §9.6–§9.7: the time of an
  embedded write is the safe write (a complete copy, then readings with a SHA-256 of the image
  data), not ExifTool's start; a RAW with a sidecar is about 0.06 s; four ExifTool processes
  write a batch 3.5 times as fast as one (T267, warm cache; a memory card, a network share and a
  hard disk were not measured); a larger file costs more (3.8 s for a 177 MB TIFF). Replacing
  ExifTool or LibRaw does not by itself make this faster (ADR 0032 §2.2, ADR 0033). First step
  would be a **measurement of a real import** of a few hundred images (card to disk, copy,
  template, checks), to see which part is the largest: the copy, the template writes, the
  checks, or the thumbnails. Then the owner decides whether the safe write's checks can be made
  cheaper without proving less, whether the number of processes should depend on the disk, or
  whether the template is written to RAW files' sidecars only during the import.
- **More RAW formats in `rawstride-raw`** (survey, 2026-11-17; ORF and CR2 became T441–T442 on
  2026-12-05). Later formats (CR3 above all; also NRW, RWL, 3FR, IIQ) need sample files;
  raw.pixls.us has them (mostly CC0, check each file's licence) and LibRaw already renders them.
  Left by T441: older ORF files (magic 0x5352, or the `OLYMP\0` maker note; no sample files), the
  ORF maker note's small thumbnail (0x0100) and the maker notes' EXIF (lens, serial number).
- **Linux and macOS ports** (owner, 2026-11-17: only if there is interest now that the repository
  is public; the owner uses only Windows; the README's "Building" section says so). Asked for in
  issue [#17](https://github.com/Bokehlicious/RawStride/issues/17) (2026-12-09). Keep putting
  Windows code behind `#[cfg(windows)]` with a `not(windows)` branch, as now. The full list is the
  map of 2026-12-02 (T402, ADR 0034 Z1,
  [`docs/analyses/2026-12-02-windows-code-map.md`](../analyses/2026-12-02-windows-code-map.md));
  the survey below is corrected by it. Survey of the code, 2026-11-17, nothing built off Windows:
  - *Build*: `rust-toolchain.toml` lists only the MSVC target; `.cargo/config.toml`,
    `pw-libraw/build.rs` and `pw-libjpeg/build.rs` assume the `x64-windows-static-md` triplet and
    `*.lib` names (`lib*.a` on Unix; `ws2_32` Windows only). LibRaw's OpenMP (ADR 0006): `libgomp`
    on Linux; Apple clang has none, so `libomp` or an ADR 0006 exception on macOS. `pwlr.cpp` takes
    a `wchar_t*` path and the Rust side sends UTF-16; on Unix `wchar_t` is 32 bits and LibRaw's
    wide-path stream is Windows only, so a UTF-8 `char*` path is needed or no RAW opens.
    `tools/check.ps1` is Windows only; the `.cmd` scripts are all under `prototypes/` and not
    used by the workspace.
  - *The safe write does not work off Windows*: `pw-metadata`'s `fileops.rs` returns `Unsupported`
    for `free_space`, `is_read_only_volume`, `is_locked`, `replace` and `move_new`, so nothing can
    be saved. Unix versions: `statvfs`, `rename` + `fsync` of the folder, `renameat2`
    (`RENAME_NOREPLACE`) / `renamex_np` (`RENAME_EXCL`). `is_locked` has no Unix equivalent
    (advisory locks only): an ADR 0007 decision. Likely a new dependency (`libc` or `rustix`).
    Eight test files in `pw-metadata/tests/` are `#![cfg(windows)]` (2026-12-02); 234 of the
    workspace's 3,406 tests run only on Windows.
  - *Worse off Windows today*: settings, journal, field values, `keys.txt` and the templates need
    `LOCALAPPDATA` (nothing is
    saved without it; XDG / `~/Library/Application Support`); the drive tree is empty; eject is
    Windows only (`diskutil`, `udisksctl`); the monitor profile falls back to sRGB (ColorSync;
    colord or X11 `_ICC_PROFILE`; ADR 0016); `local_offset_seconds` in `tasks.rs` is always UTC;
    the shortcuts already read `modifiers.ctrl || modifiers.command` (the survey said `ctrl`
    alone, which was wrong); only the texts say "Ctrl". The moves' limits on case-sensitive file
    systems are in `known-limits-accepted.md`.
  - *GUI*: eframe's `wayland`/`x11` and rfd's `xdg-portal`/`gtk3` are off (GUI_REQUIREMENTS §6) and
    one of each is needed on Linux. glow works on macOS (OpenGL 4.1, deprecated); GUI_REQUIREMENTS
    §7's timings are Windows-only measurements.
  - *Distribution*: `docs/distribution.md` (RawStride's portable zip, T228) is Windows only. macOS
    needs an `.app`, signing and notarization (Apple Developer account), `libomp.dylib` and a Mac
    for the hand checks; Linux a tarball or AppImage. ExifTool shipping (ADR 0002 §2.5) per
    platform.
  - *Size (estimate)*: Linux about 3–4 weeks (the map's I-6, a hypothesis; the survey's 1–1.5
    weeks came before the Recycle Bin, the watcher, Show in Explorer, the templates and the MSI);
    macOS about as much again, mostly packaging. Ongoing
    cost: every later change to files, cards or windows tested on three platforms.

## Watched

- **`cargo audit` warns of unmaintained crates** (`tools/check.ps1`; updated 2026-11-19, seen in
  T213's run): `zbus_names` 4.3.5, `zvariant` 5.15.1 and `zvariant_derive` 5.15.1 are marked
  unmaintained (RUSTSEC-2026-0370, -0371, -0372). Warnings, not vulnerabilities, so the check
  passes. They come only through `eframe` 0.37 → `egui-winit` → `accesskit_winit` →
  `accesskit_unix` (the Linux screen-reader bridge, D-Bus): in `Cargo.lock` but not built on
  Windows (`cargo tree --offline -i zvariant` finds nothing without `--target all`). Nothing to
  do on our side but wait for an `eframe` / `accesskit` release that moves off them, and take it
  in a normal egui update; until then the warning shows in the public CI log (plan
  `public-release.md` §3).
  - **`chrono` 0.4.45** (RUSTSEC-2026-0543, unmaintained, no fixed version; added 2026-12-04)
    comes only through `rawler` 0.8.0 in `tools/raw-engine-bench` (Y0's tool), not through a
    shipped crate. The owner accepted the warning on 2026-12-02 (ADR 0033, Q-R10). With Y1–Y5
    parked, taking the tool out of the workspace would drop it from `Cargo.lock`; that waits for
    the owner's decision on Y1.
  - The yanked `pin-project-lite` 0.2.17 (through the same D-Bus crates) was moved to 0.2.19 with
    `cargo update -p pin-project-lite` on 2026-12-04 (`Cargo.lock` only).

## Reserved for outside contributors

GitHub issues marked `good first issue` (owner, 2026-11-20); no agent task, and a task in the same
code leaves them alone.

- [#13](https://github.com/Bokehlicious/RawStride/issues/13): no unchecked indexing in
  `rawstride-ingest` (`lib.rs`, `template.rs`'s `clean_segment`) and `rawstride-metadata`
  (`lib.rs`); `editor.rs`'s `const` block is left as it is (2026-12-05).
- [#18](https://github.com/Bokehlicious/RawStride/issues/18): `rawstride-catalog`'s
  `ImageLists::read_into` replaces `other_languages` instead of adding to it (T472's independent
  review; from `known-limits.md`, 2026-12-09).
- [#19](https://github.com/Bokehlicious/RawStride/issues/19): a `rawstride-catalog` test that a
  stored `"` or `'` is found by the search (review of T453; from `known-limits.md`, 2026-12-09).
