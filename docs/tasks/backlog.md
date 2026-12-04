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
- **An image editor's crop shown on the image** (owner, 2026-11-29, at W8's survey; not ADR
  0027 W8, which is the camera's own aspect ratio from the maker note): a crop the user has made
  in an image editor is shown as a frame, the rest dimmed. Reading such a crop is new (ADR 0027
  §6 leaves out development settings, and RawStride reads none today).
  - **Test files** (owner, 2026-12-04): `D:\PhotoWorkflowData\RAW\Dxo-crop`, five RAW files
    cropped in DxO PhotoLab 10.3.2 (RW2, DNG, two ARW, RAF), each with its `<name>.<ext>.dop`
    and a full-size JPEG export of the crop in `export\`. No XMP sidecar was written, and the
    crop is not in any XMP: DxO PhotoLab keeps it only in its `.dop` file.
  - **What the reviewer measured** (2026-12-04, level C of `docs/clean-room.md`: the program's
    output files only). The `.dop` is plain text; an edited crop is in the image's
    `Overrides = { … CropRect = { x, y, w, h } }`, four fractions of the whole image (left, top,
    width, height); the base `CropRect = { 0, 0, 1, 1 }` with `CropAuto = true` is "no crop".
    The origin is the top left (`_DSF4248.RAF`, `{ 0, 0, … }`, keeps the sky and loses the
    bottom left). The fractions are in the sensor's frame, before the Exif orientation
    (`TN100423.ARW`, `Orientation = 8`: only that reading puts the bridge and the people where
    the export has them). A straightened image (`P1240245.RW2`, `KeystoningHorizon =
    -23.9034042` in the same `Overrides`) has the fractions of the rotated image's bounding box:
    4592 × 3448 turned 23.9° gives 5595 × 5013, and the export's size divided by the fractions
    gives 5595 × 5013. `TN002512.DNG` has its crop in the same form in
    its `.dop` (`CropRect = { 0.2418, 0.3830, 0.5608, 0.5632 }`, saved 2026-12-04 after the first
    export, which is still the uncropped 6000 × 4000); the DNG's own XMP holds `crs:Crop*` for the
    full frame and is not changed by DxO PhotoLab. A new export of it would check the fractions
    against the DNG's `DefaultCropSize` 6000 × 4000 (expected about 3365 × 2253).
  - **Limits seen:** the fractions are of the developer's corrected image, whose size the `.dop`
    does not hold. For the ARW and RW2 files the export matches the camera's crop size within
    0.6 %; for the RAF the export is 2 % wider than the fractions of 6240 × 4160 give, though
    the frame on the camera's preview lands within about 1 %. A frame is therefore close, not
    pixel exact. Lens-distortion correction may move the edges a little.
  - **Open questions for an ADR** (or an ADR 0027 amendment) before any task: `.dop` against
    XMP (`crs:CropLeft`, `CropTop`, `CropRight`, `CropBottom`, `CropAngle`, from other
    editors; untested), and which wins when both exist, also sidecar against embedded XMP; how a
    straightened crop is shown on the unstraightened preview (an angled frame, or a plain mark);
    a `.dop` with more than one item (virtual copies); the mapping to the shown image
    (orientation, borders, half size, as the clipping overlay); the key and the mark; a file
    without a crop; a value that cannot be read.
- **Sony's phase-detect points on the image** (owner, 2026-11-29, ADR 0027 W9-Q11): some Sony
  files hold `FocalPlaneAFPointsUsed` and up to 15 `FocalPlaneAFPointLocation` values in a
  640 × 428 area (one ILCE-1 file of the owner's, mode Multi, has 6). W9a draws only
  `FocusLocation`. Open before any task: how the 640 × 428 area maps onto a 3:2 image, and
  whether the points add anything to the frame; test files with more such points.
- **Exposure and Channel in the preview's right-click menu** (owner, 2026-11-28, at T351; ADR
  0027 §4.6 "Where the menu is reached"): the preview has no menu bar (ADR 0017 U3-Q1), so the
  View menu's submenus Exposure and Channel cannot be reached where they act; every item has a
  key, so only White Balance went into the right-click menu (T351). Not decided at W6's hand
  check (2026-11-28), where the owner also saw that the View menu's White Balance submenu does
  little: the preview has no menu bar and the contact sheet does not use the balance. One
  question for the three submenus: leave the menus as they are, grey the submenus in the View
  menu when no preview is open, or take them out of the View menu. **The same for every View
  menu item that acts only in the preview** (owner, 2026-11-29, W9a's hand check): Show Focus
  Point (Shift+E) is greyed in the contact sheet, as Show Focus Marking (E) and Show Clipped
  Highlights (J) are, so the menu cannot turn it on anywhere; the menu itself is right (the item,
  its key and its place). Not decided; to be answered together with the submenus.
- **The camera's brightness worked out from the embedded JPEG** (W5's hand check, 2026-11-26;
  ADR 0027 §4.4): the file's own value (DNG `BaselineExposure`, the Fujifilm value) exists only
  in some formats and matches the camera's JPEG only roughly. An offset worked out by comparing
  the embedded JPEG's histogram with the RAW view's would serve every format (ARW and RW2
  included). A new design with its own questions (which part of the histogram, the JPEG's tone
  curve, the cost per image); an ADR question before any task.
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
  "Filter…" window); which fields get a column, and whether the user picks them; whether the
  columns and the window's rows are one filter; how picks change the other columns' counts; the
  date tree.
- **The catalog search against the folder tab's search** (owner's question, 2026-11-26; ADR 0022,
  ADR 0030 §3.3, §3.6): found by comparing the two ADRs; the first three bear on the schema, so
  they are settled before K1. (1) **Part of a word:** a folder tab finds `gjuse` in `fiskgjuse`
  (ADR 0022 §2.2); ADR 0030 §3.6 counts on a prefix (`fiskgjus*`), and FTS5's word tokenizers
  find no text inside a word. Proposed: keep ADR 0022's rule in both and try FTS5's `trigram`
  tokenizer, with a way of its own for search texts under three characters; the index size and
  speed measured on about 250,000 images. (2) **The fields searched:** the quick search covers
  ten; §3.3's FTS table names neither the file name, Person Shown nor Creator. Proposed: all ten.
  (3) **å, ä and ö:** the folder search tells them from a and o; by SQLite's documentation
  `unicode61` removes diacritics unless told not to, so whichever tokenizer is chosen is set to
  keep them, with a test (not tried here). (4) **Where a search of the whole catalog starts**
  (with K5's questions): Ctrl+F in a folder tab searches the folder; the catalog tab comes in K5
  and the library's "All Photos" in K6. Proposed: a command of its own that opens a catalog tab
  with the folder tab's search text, rather than a folder-or-catalog switch at the search box.
  Also for K1 and K5: the filter's model and the Exif and IPTC value conversion are in
  `pw-loupe`, which `pw-catalog` should not depend on, so they likely move to a shared crate; and
  the filter then has two evaluations (in Rust and in SQL, the star and label filter too), which
  need common test cases that give the same hits.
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

## Technical work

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
- **ORF and CR2 in `pw-raw`** (survey, 2026-11-17; owner: no need now, the cameras are gone).
  Both are listed in `SUPPORTED_EXTENSIONS` and LibRaw 0.22.3 renders both, but `pw-raw` falls
  short. Sample files: the owner's five ORF (OM-1, E-M1 Mark II) and three CR2 (EOS-1D X Mark II)
  in the `RAW-ny` subfolder of the test-data folder, kept out of `PW_TESTDATA` until fixed.
  - *ORF is refused*: `inspect_tiff` accepts only TIFF magic 42 and 0x55; Olympus uses 0x4F52
    (`IIRO`, older 0x5352). Accepting the magic is not enough: IFD0 is the uncompressed raw data
    and the only large preview sits in the Olympus maker note (ExifIFD → MakerNote 0x927C →
    CameraSettings 0x2020 → PreviewImageStart/Length 0x0101/0x0102, offsets from the maker-note
    start), which `pw-raw` does not read today.
  - *CR2 shows only the 160 px thumbnail*: IFD0 holds a 5472 × 3648 JPEG as a strip with
    Compression 6 but no PhotometricInterpretation tag, and `inspect_tiff` requires YCbCr for strip
    previews. A small change; the candidate is validated as a JPEG anyway.
  - Then: fixed cases in `pw-raw/tests/real_files.rs`, the files moved into `PW_TESTDATA`, and
    `orf`/`cr2` in the LibRaw tests' extension filters.
  - Later formats (CR3 above all; also NRW, RWL, 3FR, IIQ) need sample files; raw.pixls.us has
    them (mostly CC0, check each file's licence) and LibRaw already renders them.
- **Linux and macOS ports** (owner, 2026-11-17: only if there is interest now that the repository
  is public; the owner uses only Windows; the README's "Building" section says so). Keep putting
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
- **Rustdoc warnings** (owner, 2026-12-04, at T428's review; picked up when the owner chooses).
  `cargo doc --workspace --no-deps` gives 28 warnings, none from a recent task's code and none
  affecting the program: `pw-loupe` 23 (mostly public doc comments linking private items, for
  example `property_tooltip` in `editor.rs` and `MIN_COLUMN_WIDTH` in `shell.rs`), `pw-metadata` 2
  ("redundant explicit link" in `write_pool.rs`, left at T427), `raw-engine-bench` 2 (unresolved
  `srgb_encode` and `Self::encode` in `compare.rs`), `pw-imagecheck` 1. `check.ps1` does not build
  the docs, so new ones are not caught. Two steps: (1) one task that fixes all of them in doc
  comments only (Sonnet); (2) after it, a tool task that adds `cargo doc` with warnings as errors
  to `tools/check.ps1` (a tooling change, so a task; it lengthens every check run).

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

- [#2](https://github.com/Bokehlicious/RawStride/issues/2): the metadata window's "Apply to {n}
  Marked" is greyed by a field error without saying why (owner's hand check of T181, 2026-11-17);
  a text on hover over the disabled button.
- [#3](https://github.com/Bokehlicious/RawStride/issues/3): `rawstride_metadata::Error::ReadOnly`
  and `Error::NotWritten` are no longer built by production code (since T211); remove them.
- [#4](https://github.com/Bokehlicious/RawStride/issues/4): a new program icon; changing it is
  replacing `crates/rawstride/assets/rawstride.ico` and `rawstride-128.png`, no code change (T226
  brought back the old Tauri app's icon from M1).
