# T401. A map of `pw-loupe` (an analysis) — Done

- **Why:** ADR 0034 Z1 (owner, 2026-12-01; step plan order 6b). `pw-loupe` holds the interface and
  much plain logic in one crate, and `main.rs` alone has more than 21,000 lines. Before the owner
  decides which code moves to other crates (ADR 0034 Z2, also for ADR 0032 H1 and the catalog of
  ADR 0030) and how `main.rs` is split into modules, the code is mapped. This task changes no code.
  The second half of Z1, the Windows-specific code of every crate, is T402.
- **Crates:** `pw-loupe` (read only; other crates only to follow a use). **Files:**
  `docs/analyses/2026-12-<dd>-pw-loupe-map.md` (new; `<dd>` the day it is written) and this task's
  own file (status and log).
- **Also read:** ADR 0034 (whole), ADR 0032 §3–§5, ADR 0030 §3 and §6 (by section),
  `docs/architecture.md` (the crates), `docs/analyses/TEMPLATE.md`, `docs/test-inventory.md` (by
  search only), and in `docs/tasks/backlog.md` the item "The catalog search against the folder tab's
  search" (by search; not the whole file).
- **Model:** Opus — an analysis of a whole crate, with judgement on where the borders go.
- **The file's form:** the template's headings, with points 1–4 as `###` headings under "Measured /
  observed", point 5 under "Interpretation" and point 6 under "Follow-up". The `Build` line gives only
  the commit; the `Machine and conditions` and `Tool outputs` lines are left out; tables may have
  other columns than the template's.
- **What:**
  1. **Every file of `crates/pw-loupe/src`**, one table row each:
     - lines before the test module and in all. Items marked `#[cfg(test)]` outside the test module
       (`main.rs`, `capture_window.rs` and `template_io.rs` have some) stay in the count and are
       named;
     - *logic* (no egui, eframe or wgpu type in its non-test code, comments not counted),
       *interface* or *mixed*; for a *logic* file also whether it uses, directly or through others,
       an *interface* or *mixed* one;
     - the egui types in its `pub` and `pub(crate)` functions, fields and trait implementations;
     - the other `pw-loupe` modules it uses and the modules that use it. Names are resolved, not
       matched as text (`meta_filter::Field` is another `Field` than the import's): a name that
       comes through `lib.rs`'s re-exports (`pw_loupe::X` in the program, `crate::X` in the library)
       is a use of the module that defines it, and an item defined in `lib.rs` itself is a use of
       `lib.rs`;
     - whether it belongs to the library (`lib.rs`) or the program (`main.rs` declares `camera_data`,
       `camera_data_text`, `capture_summary`, `focus_point`, `inspector`, `inspector_text` and
       `metadata`);
     - the threads and processes it starts and the files it writes.
     How the counts were made is described in words so they can be repeated.
  2. **The groups:** modules that use each other and so must move together, and cycles.
  3. **`main.rs` by part:** the areas of it (for example the metadata window, the template window,
     the contact sheet, the library, the settings, the import dialog, the keys, the writes'
     answers), with line ranges and their main structs and functions. `struct Loupe`'s fields: for an
     area that could be a struct of its own, the fields it would take; for the others, how many it
     uses and which of them it shares with other areas. Say which areas could become a module of the
     same crate with a struct of their own, which only as `impl Loupe` in another file, and which not
     at all; and how the tests of `main.rs` would follow. Rust's privacy is taken into account (what
     a child module sees of its parent).
  4. **What a split or a move breaks, also silently.** At least:
     - the check that no string literal is passed to a text call (`literal_text_calls` in `main.rs`)
       reads `include_str!("main.rs")` only, cuts at the first `#[cfg(test)]` `mod tests` and writes
       `main.rs:` in its findings: code moved out of `main.rs` would no longer be checked, with no
       test failing. Say how it could cover new files;
     - the check for Swedish letters (`info_panel.rs`'s tests) scans every crate's `src`, has the
       fixed path `pw-loupe/src/info_panel.rs`, and skips files by name;
     - a module path kept as a string (`FAKE_ENTRY` in `import_worker.rs`'s tests), and paths to
       other crates' and the crate's own files (`#[path]`, `include!`, `include_bytes!`, `build.rs`,
       `tests/exe_resources.rs`);
     - test helpers shared between modules (`metadata::tests` is used by `capture_summary`'s tests),
       tests that use private items, and `docs/test-inventory.md`'s counts.
  5. **Proposals, not decisions:** (a) which modules could move first for ADR 0032 H1 (code that
     starts ExifTool: at least `import_worker.rs` and `template_io.rs`) and to which crate; (b) the
     same for the catalog (the filter's model and value conversion: `meta_filter.rs`,
     `filter_values.rs`, and what they need); (c) an order for splitting `main.rs`, each step with
     its size, its files and its risk; (d) what is better left where it is. For each: what it costs,
     what it gives, and whether it must be done before the ADR step it serves or only could be. No
     new dependency is proposed without saying so. Each conclusion is labelled **inference** or
     **hypothesis** (the template); build times and gains that are not measured are called
     estimates.
  6. **Corrections:** figures or statements of ADR 0034 §1 that the map shows to be wrong.
- **How:** small counting scripts are fine, written outside the repository and not delivered. No
  build is needed besides `.\tools\check.ps1`.
- **Tests to add:** none (an analysis).
- **Not in this task:** any change to code, tests or `Cargo.toml`; the Windows-specific code (T402);
  the list of ExifTool calls and their arguments (ADR 0032 H0); a Slint test (Z0); the README, the
  ADRs and the backlog (the reviewer updates them).
- **Rules:** `docs/tasks/README.md` rules 1–13; `AGENTS.md` §2 (no personal data in the file) and §4.
- **Done when:** the analysis file answers points 1–6, `git status --short` shows only the files
  above, and `.\tools\check.ps1`, run after the last change, is all OK (its personal-data step reads
  the new file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added by the reviewer from the owner's decision of 2026-12-01 (the survey round Z1 → H0 → Y0). Waits for its cold read |
| 2026-12-01 | Open | Cold read (a fresh agent): doable, but large, and the Windows part shares no method with the rest: split off as T402. Also changed: the file's form against the template; `crate::X` and `lib.rs`'s own items as uses, names resolved; what a *logic* file uses; `pub(crate)`; the test-only items outside the test modules; the fields of `struct Loupe` limited; more that a move breaks (the Swedish letters check, `FAKE_ENTRY`, `#[path]` and `include!`, shared test helpers); `check.ps1` all OK |
| 2026-12-02 | Ready for review | `docs/analyses/2026-12-02-pw-loupe-map.md` written (points 1–6; counting scripts outside the repository, not delivered). Main findings: `src` has 63 files and 101,497 lines (48,397 before tests); 3 interface, 11 mixed, 49 logic files, of which 23 are egui-free with everything they use; six cycles, the largest `shell`/`keymap`/`settings`/`shell_text`/`preview_text`/`histogram`/`field_values`/`style_lab`; `ratings::rating_key_action` alone makes eight logic files reach egui; `main.rs` mapped in 21 areas over `struct Loupe`'s 132 fields; the literal check, `FAKE_ENTRY`, the Swedish-letters check's name rules, `shell.rs`'s `CARGO_PKG_*` constants and the test inventory's file names break silently or misleadingly. ADR 0034 §1 corrections in the file's Follow-up; for the reviewer: `architecture.md`'s `pw-loupe` row, the inventory's 1,838 against 1,840 `#[test]` lines. `.\tools\check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD f79229dad3a8f653516e9a9f5328cedf1779f478, files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855, unchanged during the run; fmt, personal data, cargo audit, tests, clippy all OK |
| 2026-12-02 | Done | Reviewed and approved by the owner. Spot checks against the code agreed (63 files and 101,497 lines; the areas of `main.rs` add up to 17,176 lines and the fields to 132; only `template_io.rs` and `import_worker.rs` start ExifTool; the import's uses of `editor.rs`; `FAKE_ENTRY` and the literal check's cut). One figure corrected by the reviewer: the program's 7 modules have 3,757 lines before tests besides `main.rs`, not 20,933 (that figure includes `main.rs`). Leftovers: the ADR 0034 §1 corrections and the proposals (a)–(d) as Q-Z8–Q-Z11 (open) in ADR 0034; `architecture.md`'s `pw-loupe` row corrected; the inventory's 1,838 against 1,840 in `known-limits.md` ("The test inventory"); the step's row in `plans/adr-0018-0025-steps.md`. Documents only, no `check.ps1` run (the agent's run above was all OK, with no code changed since). No hand check (an analysis). T402 waits for its cold read |
