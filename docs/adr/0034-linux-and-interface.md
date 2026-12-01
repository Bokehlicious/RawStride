# ADR 0034: Linux, and the choice of interface technology

- Status: **proposed** (the owner's ideas, 2026-11-30). Nothing is built by this ADR.
  Its first steps are a map and an optional measurement (Z0, Z1); no rewrite of the interface is
  proposed. Only Z1 is placed in the plan (§5).
- **Decided by the owner, 2026-12-01** (the rest stays proposed): **Z1 (the map) comes first**,
  before ADR 0032 H0, ADR 0033 Y0 and ADR 0029 P1 (step plan, order 6b); and Z2's scope is wider
  (§4, Z2 and Q-Z3).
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

## 2. Linux

- **Windows-specific code today** (to be listed in Z1): the Recycle Bin (ADR 0018), `windows-sys`
  calls, "Open in another program" and "Show in Explorer" (ADR 0019), the drives in the library
  (ADR 0017), the monitor's colour profile (ADR 0016), the folder watcher (ADR 0026), the Windows
  paths and the `FlushFileBuffers` of the safe write, the installer and the portable zip (ADR
  0031), the `vcomp140.dll`.
- **The build:** LibRaw through vcpkg and the C++ shim, and ExifTool (Perl) as a shipped program,
  are the heavy parts (ADR 0032 and ADR 0033 remove them).
- **Packaging:** an AppImage or a Flatpak.
- **The interface:** egui and Slint both run on Linux; the choice of interface does not decide
  Linux.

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

## 5. Not decided

- Whether Linux is built, when, and where this ADR goes in the plan: all the owner's.
- Android (the owner's own device, no new hardware): not in this ADR; see the backlog.
