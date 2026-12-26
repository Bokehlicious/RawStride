# ADR 0034: Linux, and the choice of interface technology

- Status: **accepted by the owner, 2026-12-03:** Z1 done, Z2 as needed, Z0 dropped, Z3 parked
  (below). Before that **proposed** (the owner's ideas, 2026-11-30). Nothing is built by this ADR.
  Its first steps are a map and an optional measurement (Z0, Z1); no rewrite of the interface is
  proposed. Only Z1 is placed in the plan (§5).
- **Decided by the owner, 2026-12-01** (the rest stays proposed): **Z1 (the map) comes first**,
  before ADR 0032 H0, ADR 0033 Y0 and ADR 0029 P1 (step plan, order 6b); and Z2's scope is wider
  (§4, Z2 and Q-Z3).
- **Decided by the owner, 2026-12-03 (after order 6b):**
  - **Z0 is dropped:** no Slint test. Q-Z1 stands (the interface is not rewritten), Q-Z4 falls
    away, and ADR 0021 and ADR 0025 are built in egui (Q-Z5). Q-Z6 and Q-Z7 as proposed.
  - **Z3 (Linux) is parked** until there is interest from other users (backlog, "Linux and macOS
    ports"); Q-Z2, Q-Z12 and Q-Z13 wait with it.
  - **Q-Z8–Q-Z11 as proposed:** each move is made when a step needs it; `template_io.rs` with
    ADR 0032 H3b; the filter crate before ADR 0030 K5; `main.rs` split area by area, its step 0
    first.
- **Decided by the owner, 2026-12-24:** steps 1 and 2 of splitting `main.rs` (Q-Z10: the
  library and the inspector) are made now, although no step needs them; Tasks waits for ADR
  0028 L7's hand check. Done the same day (T697, T698).
- Date: 2026-11-30
- Android: **taken out of this ADR by the owner on 2026-11-30** ("to think about in peace"). The
  notes made so far are kept in `docs/tasks/backlog.md` ("An Android version"); nothing here
  depends on Android.
- Related:
  - `docs/GUI_REQUIREMENTS.md` (the interface is pure Rust with eframe + egui, owner decision
    2026-11-07) and ADR 0009 (the egui migration): changed only if §3's choice says so;
  - ADR 0017 (the interface shell), ADR 0021 (renaming and moving) and ADR 0025 (exporting): the
    steps that still build new screens in egui, and so the time limit of this ADR (§4, Q-Z5);
  - ADR 0032 (replacing ExifTool) and ADR 0033 (replacing LibRaw): they make the core easier to
    build and package on Linux;
  - ADR 0016 (colour management), ADR 0018 (the Recycle Bin), ADR 0019 (open in another program),
    ADR 0026 (watching a folder), ADR 0031 (releases and installation): the parts that are
    Windows-specific today (§2);
  - [clean-room.md](../clean-room.md): the functions are described from RawStride's own needs.

## 1. Context

- **Linux:** wanted mostly for other users, not for the owner (2026-11-30).
- **The look of the interface:** the owner finds that egui looks "boring" on Windows. The look is
  already being worked on (Inter, ADR 0017 U16–U19, the Style Lab); the question here is whether
  another technology (Slint is the one the owner named) is worth a rewrite.
- **Size of the current interface:** `crates/pw-loupe` is about 93,000 lines in 57 files, and 376
  tasks are done in `docs/tasks/done/`. About 34,000 of the lines are in files that do not mention
  egui at all (`metadata.rs`, `import_worker.rs`, `histogram.rs`, `tabs.rs`, `sort.rs`, `filter.rs`,
  `library.rs` and others); `main.rs` alone is almost 20,000 lines with about 770 references to
  egui. These figures are a first count (2026-11-30), not a map.
  Counted again on 2026-12-01: about 102,000 lines in `src`, `tests` and `build.rs`, `main.rs`
  21,782 (about 17,200 of them before its test module). Z1 gives the figures to use.
- **The map (Z1, T401, 2026-12-02;
  [`docs/analyses/2026-12-02-pw-loupe-map.md`](../analyses/2026-12-02-pw-loupe-map.md)) corrects
  the first count:** `src` holds 63 files with 101,497 lines (48,397 before their tests), 65 files
  and 101,859 lines with `build.rs` and `tests/exe_resources.rs`. 49 files (64,022 lines, 24,767
  before their tests) have no egui in their non-test code, but only 23 of them (14,806 lines) are
  free of egui with everything they use: `metadata.rs`, `tabs.rs`, `library.rs`, `histogram.rs`
  and `import_worker.rs` reach egui types through other modules, and `metadata.rs` is in the
  program, not the library. `main.rs` has 21,782 lines (17,176 before its test module) and the
  words `egui` and `eframe` 936 times; the 770 of the first count could not be reproduced. The
  "376 tasks" are not a figure of the map.

## 2. Linux

- **Windows-specific code today** (to be listed in Z1): the Recycle Bin (ADR 0018), `windows-sys`
  calls, "Open in another program" and "Show in Explorer" (ADR 0019), the drives in the library
  (ADR 0017), the monitor's colour profile (ADR 0016), the folder watcher (ADR 0026), the Windows
  paths and the `FlushFileBuffers` of the safe write, the installer and the portable zip (ADR
  0031), the `vcomp140.dll`.
- **The map (Z1, T402, 2026-12-02;
  [`docs/analyses/2026-12-02-windows-code-map.md`](../analyses/2026-12-02-windows-code-map.md))
  corrects the list above:** "Open in another program" is plain `std::process` and works off
  Windows; only its program picker's `exe` filter and the command-line limit are Windows' own. The
  safe write's flush is `File::sync_all` on every platform; what is Windows only is `ReplaceFileW`,
  `MoveFileExW` and the checks of free space, read-only volume and locks, and they also carry the
  moves to `_rejected`/`_picked` and the journal's recovery. "The Windows paths" are
  `LOCALAPPDATA`, read in five places; without it nothing is saved and no write is made. The list
  lacked the eject, the local time (UTC off Windows), the saved window place, the template
  config's 8.3 path, the names compared without regard to case on every platform, and
  libjpeg-turbo through vcpkg beside LibRaw. Four parts stop a Linux build today: the toolchain's
  target, `eframe` and `rfd` without a Linux feature, the two vcpkg build scripts, and `pwlr.cpp`'s
  `wchar_t` path. 234 of 3,406 tests run only on Windows. The map's size estimate for Z3 is about
  3–4 weeks (a hypothesis).
- **A trial build (2026-12-25;
  [`docs/analyses/2026-12-25-linux-trial-build.md`](../analyses/2026-12-25-linux-trial-build.md)),
  in a copy that was not kept, corrects the map:** with small changes to the build the program
  builds, starts and shows folders, RAW previews and the map on Linux. `pwlr.cpp`'s stream class
  exists only on Windows (the map said everywhere), and `main.rs` calls four Windows-only
  functions outside any `cfg`. With trial Unix versions of `fileops.rs`'s five functions the safe
  write's tests pass, except two about locked files. 983 of 5,831 tests run only on Windows. New
  since the map: the catalog's disks and its lock, the folder changes, the online map's tiles and
  the update check. Z3 stays parked.
- **The build:** LibRaw through vcpkg and the C++ shim, and ExifTool (Perl) as a shipped program,
  are the heavy parts (ADR 0032 and ADR 0033 remove them).
- **Packaging:** an AppImage or a Flatpak.
- **The interface:** egui and Slint both run on Linux; the choice of interface does not decide
  Linux. egui as this workspace configures it does not compile on Linux until `eframe` gets `x11`
  or `wayland` and `rfd` gets `xdg-portal` or `gtk3` (the map, rows 8–9; the owner approves the
  features).

## 3. The interface technologies

| Technology | For | Against |
|---|---|---|
| **egui** (today) | works and is measured (6 ms loupe latency); the look is being worked on | the look needs hand work; touch and text input are weaker |
| **Slint** | ready-made themes, redraws only on change, touch, a GPL option | a new DSL; the loupe's tiles on the GPU are less proven for us; a rewrite of the screens |
| **Qt/QML** (`cxx-qt`) | the most mature | a large C++ dependency; heavy build and packaging |
| **Flutter** + a Rust bridge | polished | Dart and a bridge; a GPU loupe is awkward |
| **Webview** (Tauri, Dioxus) | easy to make pretty | RawStride left Tauri for speed (ADR 0009); not proposed |
| Makepad, Xilem, Freya, Iced | Rust, GPU | young |

The table is from the reviewer's knowledge on 2026-11-30 and has **not** been checked against
today's versions.

**What is the same in every choice:** a new interface is a rewrite of the screens, and the loupe
(zoom in tiles, colour management, histogram, marks) must be shown to work in it.

**The reviewer's lean (not a decision):** keep egui, finish the look with ADR 0017 U16–U19, and
make a Slint measurement (Z0) only if the owner still wants a different look after the Style
Lab.

## 4. Steps and questions (proposed)

| # | Step | Result |
|---|---|---|
| Z0 | **Optional:** a small Slint test (a large image with zoom and pan, latency, a text field) next to the same in egui | An analysis document; the owner decides |
| Z1 | A **map of `pw-loupe`** (what is logic, what is interface, what is mixed in `main.rs`) and the list of Windows-specific code (§2) | A document; no code |
| Z2 | **Move logic** out of `pw-loupe` into crates without egui, a module at a time, when a new interface, Linux, ADR 0032 (H1) or the catalog (ADR 0030) needs it; `main.rs` may also be split into modules inside `pw-loupe` (owner, 2026-12-01). Each move is a task of its own with no change in behaviour and the same tests | A smaller `pw-loupe` |
| Z3 | **Linux:** build the core and the egui app on Linux; replace the Windows-specific parts behind traits (trash, open, colour profile, drives) | A Linux build for other users |

| # | Question | Proposal |
|---|---|---|
| Q-Z1 | **Is the whole interface rewritten?** | No. The owner may change this after Z0, not before there are figures |
| Q-Z2 | **Linux scope** | The same features as Windows with the Windows-specific parts replaced; an AppImage or a Flatpak at first |
| Q-Z3 | **Moving logic out of `pw-loupe` (Z2)** | Gradual, only when a step needs it; a number of lines is not a goal. **Decided by the owner 2026-12-01:** ADR 0032 and ADR 0030 are such steps too, and `main.rs` may be split into modules of the same crate. A module that uses egui types in its interface is split, not copied |
| Q-Z4 | **A new dependency for Z0** (Slint) | Needs the owner's approval before it is installed (AGENTS §3); the test lives in `tools/`, not in the shipped crates |
| Q-Z5 | **The time limit:** every new egui screen (ADR 0021, ADR 0025 and others) makes a later change dearer | If the owner wants Z0, it is done before ADR 0021 and ADR 0025; otherwise they are built in egui |
| Q-Z6 | **The look of the Windows interface** | Stays the work of ADR 0017 U16–U19; not decided here |
| Q-Z7 | **Documents:** `GUI_REQUIREMENTS.md` §6, ADR 0009 and the README | Change only if a technology is chosen, by the reviewer |
| Q-Z8 | **Z2 for ADR 0032 H1** (from the map, 2026-12-02; open) | The map's proposal (a): `template_io.rs` could move to `pw-metadata` as it is, before or after H1, not needed for it (also an input to ADR 0032 §4's place of the template files); `import_worker.rs` stays in `pw-loupe` for H1, and a later move first takes `rating_key_action` to `lib.rs` and `editor.rs`'s write texts to a module of their own |
| Q-Z9 | **Z2 for the catalog** (from the map, 2026-12-02; open) | The map's proposal (b): `meta_filter`, `filter`, `filter_values` and `CaptureTime` (about 1,320 lines) to a crate that `pw-loupe` and `pw-catalog` both use; needed before ADR 0030 K5, before K1 only if its schema takes `meta_filter::Field`. Includes whether `camera_with_serial_text` (a stored value, not a sentence) may leave the text module (README rule 13) |
| Q-Z10 | **Splitting `main.rs`** (from the map, 2026-12-02; open) | The map's proposal (c): eleven steps, each a task with no change in behaviour; step 0 (the literal check reads every file of the program) **must** come first, or moved code is silently unchecked. None is needed before ADR 0032 or ADR 0030; each could be done when a step touches its area |
| Q-Z11 | **What stays** (from the map, 2026-12-02; open) | The map's proposal (d): `struct Loupe`, the frame and the commands; the module group around `shell.rs` while `KeyChord` and `Palette` hold egui types; `editor.rs` and `template_form.rs`; the program's own modules unless ADR 0030 K4 or ADR 0032 H1 needs them |
| Q-Z12 | **A Linux CI job before Z3** (from the Windows map, 2026-12-02; open) | The map's "compiles" inferences (I-1) are confirmed only by a build on Linux; a job on `ubuntu-latest` needs the owner (a new runner and, for the program, the `eframe` and `rfd` features) |
| Q-Z13 | **Decisions before Z3's tasks** (from the Windows map, 2026-12-02; open) | What `is_locked` means on Unix (advisory locks only; ADR 0007), and the trash and what a "card" is on Linux (ADR 0018), are decided before any task of the Unix file operations or the trash is written |

## 5. Not decided

- Whether Linux is built, when, and where this ADR goes in the plan: all the owner's.
- Android (the owner's own device, no new hardware): not in this ADR; see the backlog.
