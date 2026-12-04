# T433. Rename the crates from `pw-*` to RawStride's name — Open

- **Why:** ADR 0012 decision 6 (owner, 2026-12-04): the crates still carry the project's former
  name, and outside contributors are expected.
- **Crates:** all. **Files:** every file under `crates/`; the root `Cargo.toml` and `Cargo.lock`;
  `tools/` (scripts, READMEs, `raw-engine-bench`); `.github/workflows/release.yml`; the three
  prototype `Cargo.toml` files of point 5; `README.md`; the current documents of point 6. The
  rename is one change (the workspace does not build halfway), so the usual size limit does not
  apply.
- **Model:** Opus — more than one crate and more than eight files.
- **Names:** `pw-loupe` → `rawstride`; each of `pw-catalog`, `pw-colour`, `pw-core`,
  `pw-imagecheck`, `pw-ingest`, `pw-libjpeg`, `pw-libraw`, `pw-metadata`, `pw-raw`, `pw-render`,
  `pw-resample`, `pw-thumbcache`, `pw-tiff`, `pw-viewcore` → `rawstride-<the same ending>`. In Rust
  paths `pw_loupe` → `rawstride`, `pw_<x>` → `rawstride_<x>`.
- **What is an old name:** a match of one of these two regular expressions (case-sensitive), with
  `<n>` = `catalog|colour|core|imagecheck|ingest|libjpeg|libraw|loupe|metadata|raw|render|resample|thumbcache|tiff|viewcore`:
  `\bpw-(<n>)(?![A-Za-z0-9])` and `\bpw_(<n>)\b`. So:
  - renamed: test folder and fixture names (`pw-loupe-batch-a`) and thread names that begin with a
    crate name (`pw-metadata-write-{n}`);
  - **kept:** other thread names (`pw-import`, `pw-exif-reader`, …); the C functions
    `pw_libraw_version` and `pw_libraw_capabilities` in `tools/raw-decode-bench`; test function
    names that only contain a name (`…_pw_raw_…`, `…_pw_tiff…`); `pw-rawview` and `pw-raw100.cmd`;
  - **kept:** file names under `docs/analyses/` wherever they are cited
    (`crates/pw-raw/tests/real_files.rs`, `docs/rea-workflow.md`, `tools/raw-decode-bench/README.md`),
    although they match.
- **What:**
  1. `git mv` each folder under `crates/` to its new name. `git mv` stages the move; that is
     allowed here, nothing is committed.
  2. Replace **only the old names** (as defined above) in the code, the manifests, comments, paths
     and strings under `crates/` and in the root `Cargo.toml`. This includes error and log texts
     (`pw-loupe: …` → `rawstride: …`, `pw-raw cannot inspect …`), the tests that assert them, test
     folder names, `#[path = …]` attributes, `SV_LABELS_FILE` in `info_panel.rs`, and the
     `-p`/path mentions in doc comments.
  3. The program stays `rawstride.exe`. The package `rawstride` keeps its library and its binary
     (both named `rawstride`).
  4. The scripts and the release workflow: package name lookups, `-p` arguments, paths
     (`package-dist.ps1`, `package-msi.ps1`, `release-build.ps1`, `third-party-notices.ps1`,
     `iptc-table.ps1`, `release.yml`; search `tools/` and `.github/` for the rest). Rename
     variables such as `$loupePackages` only if the line changes anyway.
  5. `prototypes/phase1`, `prototypes/phase2/p2-webview2` and `prototypes/phase2/p3-wgpu` depend
     on `pw-raw` by path: change only the dependency line, to
     `pw-raw = { package = "rawstride-raw", path = "…" }`, so their code is untouched. They are
     not built.
  6. Documents that describe the project as it is now: `README.md` (also remove the sentence that
     folder and crate names keep the old name for now), `docs/GUI_REQUIREMENTS.md`,
     `docs/TESTING.md`, `docs/architecture.md`, `docs/building.md`, `docs/dev-setup.md`,
     `docs/distribution.md`, `docs/glossary.md`, `docs/libraw-build.md`, `docs/rea-workflow.md`,
     `docs/requirements-image-viewer.md`, `docs/test-inventory.md` (change it by script, see
     `CLAUDE.md` §4) and `tools/**/README.md`. A dated note or a measurement that reports what
     was run keeps the old name. In `docs/architecture.md` the dated notes stay, and a new note
     above them says that the crates were renamed on 2026-12-04 (ADR 0012 decision 6), replacing
     the 2026-11-09 note's "keep the `pw-` prefix"; realign the diagram there by hand.
  7. `cargo fmt --all`, since `use` lines may sort differently.
  8. Run `cargo build --workspace` before the final `check.ps1`, so `Cargo.lock` is already
     updated when it records the tested state (the release scripts build with `--locked`). No
     version of an external package may change. `prototypes/phase1/Cargo.lock` stays as it is.
- **Tests to add:** none; no behaviour changes. The number of tests passed and ignored is the same
  as before the change: run `.\tools\check.ps1` before the first edit and report both summaries.
  If a test fails because a new name sorts or filters differently, stop and report; do not change
  its assertion.
- **Not in this task:** the repository's folders and branches; `PW_TESTDATA`, `PW_EXIFTOOL` and
  other `PW_*` variables; `.pwtmp-…`/`.pwbak-…`; the C++ shim's identifiers and file names
  (`pwlr…`); `docs/adr/`, `docs/analyses/`, `docs/tasks/`; `CHANGELOG.md`.
- **Rules:** `docs/tasks/README.md`. The `[dependencies]` keys in the `Cargo.toml` files change
  with the names (approved by the owner with ADR 0012 decision 6); no dependency is added, removed
  or given other features. A changed assertion is allowed only where it holds a renamed name.
- **Done when:** `.\tools\check.ps1` is all OK; a search with the two expressions, outside
  `docs/adr/`, `docs/analyses/`, `docs/tasks/`, `CHANGELOG.md` and `prototypes/`, finds only
  dated notes or measurements and cited `docs/analyses/` file names, each named in the report;
  `.\tools\package-dist.ps1` finishes.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Blocked | Added; waits for the cold read |
| 2026-12-04 | Open | Cold read: no other file needed. Fixed: the old names defined by two expressions, with what is kept (C functions, test names, other thread names, cited analysis file names); "Done when" made reachable; a new dated note in `architecture.md`; build before the final check; stop if a test depends on sort order |
