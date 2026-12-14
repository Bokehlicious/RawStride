# T567. ADR 0030 K8b: the catalog tab keeps each file's links, and finds its marks and hidden exports — Done

- **Why:** ADR 0030 K-Q135, K-Q136, K-Q140, K-Q148, K-Q149 (§5.9). T566 gives each catalog hit its
  editor links and each linked export's stored preserved name. This task keeps them with the
  catalog tab, per file, and adds the plain functions the shell uses: the profile matches of one
  file (for the marks, Edits and Shift+R, T568) and the exports to hide under their original
  (T569). Nothing is shown yet. The chain: T566 → T567 (this task) → T568 → T569.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_tab.rs`,
  `crates/rawstride/src/editor_files.rs`, `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/lib.rs` (the new names in its `pub use` lines), `docs/test-inventory.md`.
- **Model:** Opus — the hiding rule decides which images a catalog tab shows; four code files and
  the confirmation's case rules to keep in step with the folder tab's.
- **What:** (find functions by name; line numbers move)
  1. **The links with the files (`catalog_tab.rs`, `tabs.rs`).** `CatalogFiles` and
     `CatalogSearch` get `links: HashMap<PathBuf, Vec<HitLink>>` (`HitLink`, T566), keyed by the
     same path as `known` and `values`. `catalog_files` fills it for each hit with at least one
     link, connected or offline. `Tab::load_catalog_files` (`tabs.rs`) replaces the search's
     `links` with the answer's, as it does `known`. `catalog_folder_moved` and
     `catalog_volume_moved` leave `links` alone: the next answer brings them under the new paths.
  2. **A time from the catalog (`editor_files.rs`).** `pub(crate) fn time_from_ns(ns: i64) ->
     Option<SystemTime>`, the inverse of `catalog_scan.rs`'s `time_ns` (nanoseconds since
     1970-01-01 UTC; a time before 1970 is subtracted from `UNIX_EPOCH`; one that does not fit
     gives `None`).
  3. **The matches of one file (`editor_files.rs`).** `pub fn catalog_matches(image_name: &str,
     links: &[HitLink], programs: &[ExternalProgram]) -> Vec<ProfileMatch>`: only the links whose
     `program` is the name of a program with an active profile in `programs` count (a link
     stored for a program removed, renamed or without a profile since the last check gives
     nothing, as in a folder tab, until Update Catalog counts again, T565); one `ProfileMatch`
     per such link, in `position` order,
     `program` the link's program; `edit_file` and `export` as `FoundFile` with `relative` the
     link's path split at `\` and pushed part by part onto a `PathBuf` (the same relative path
     `image_matches` gives, except that the catalog spells a subfolder as on disk where
     `image_matches` keeps the pattern's spelling, T563) and `modified` from `time_from_ns`.
     The export is dropped when the link is broken: `export_link(&preserved, image_name)` (the
     folder tab's rule, P-Q26: the comparison without regard to case in Rust, not SQLite's
     `NOCASE`, which folds ASCII only) with `preserved` `Preserved::Name(value)` for
     `Some(value)` with a non-empty value, and `Preserved::Absent` for `Some("")` and `None` (in
     the catalog a value never read stays unread until the next check: the link stays by name,
     P-Q26). A link left with neither file is dropped. So `edit_marks`, `first_export` and
     `draw_inspector_edits` work on it unchanged.
  4. **The exports to hide (`catalog_tab.rs`).** `pub fn catalog_hidden_exports(files:
     &[PathBuf], known: &HashMap<PathBuf, CatalogFileMetadata>, links: &HashMap<PathBuf,
     Vec<HitLink>>, missing: &HashSet<PathBuf>, programs: &[ExternalProgram]) ->
     HashMap<PathBuf, PathBuf>` (each hidden export's path → its original's path), the catalog's
     form of `hidden_exports` (ADR 0029 §2.3.2, P-Q27; K-Q135, K-Q148):
     - the same program filter as `catalog_matches` (only links of programs with an active
       profile, by name), so an export is never hidden without its original's mark;
     - an original in `missing` (the tab's images noticed Missing while shown, K6a) hides
       nothing, as a Missing hit has no links (K-Q140);
     - files are found by their catalog identity, not their path: a map from `known`'s
       `(volume_key, folder, file_name)` to the path, for the paths in `files` only. An export's
       identity is the original's volume key and `export_location(folder, export_file)` (T566),
       compared exactly (T563 stores
       both spelled as on disk, as `folders.path` and `images.file_name` are);
     - an export is a candidate only when `export_link` gives `ExportLink::Confirmed` (K-Q135:
       only a confirmed export is hidden, never one with no value) and the export is itself in
       `files`; one in a subfolder counts as one in the folder (K-Q148);
     - its original is the first candidate original, in the order of `files`, that is not
       itself a candidate export (as `hidden_exports`: a hidden export is not matched as an
       original itself); an export whose original is not in `files` is not hidden (P-Q27,
       K-Q140);
     - a Missing original has no links (T566), so it hides nothing (K-Q140).
     A comment over it names these rules, its two deliberate differences from `hidden_exports`
     (an export in a subfolder is hidden too, K-Q148; only a confirmed export is hidden, never
     one whose value is unread, K-Q135), and why identities, not paths, are compared (a path of an
     offline file is made by `offline_image_path`).
- **Tests to add:**
  - `editor_files.rs`: `time_from_ns` against `time_ns` both ways, for a time after and before
    1970, with values that are multiples of 100 ns (Windows' `SystemTime` counts in 100 ns
    steps); `catalog_matches` gives the same `ProfileMatch`es as `image_matches` +
    `confirmed_matches` for the DxO PhotoLab profile and a second program with
    `Exports\{base}_DxO.jpg` (same relative paths and times), drops an export whose value names
    another file (also when it differs only beyond ASCII case, for example `ÄBC.ARW` against
    `äbc.arw`, which confirms), keeps one with `""` or `None`, and drops a link left empty;
    a link of a program renamed, removed or with its profile turned off gives nothing.
  - `catalog_tab.rs`: `catalog_files` keeps the links by path, connected and offline;
    `catalog_hidden_exports` with: an export in the folder and one in `Exports\` (both hidden);
    one with `None` or `""` (not hidden); an export whose original is not in `files` (not
    hidden); a RAW+JPEG pair both linked to `IMG_1_DxO.jpg` with the value `IMG_1.ARW` (hidden
    under the RAW only); a chain A → B → C of confirmed exports (B hidden under A, C not hidden,
    since its only original B is itself hidden); offline paths; the root folder `""`; an
    original in `missing` (not hidden); a program whose profile is turned off (its export not
    hidden, another program's still is).
  - `tabs.rs`: `load_catalog_files` replaces the links; the existing tests that build
    `CatalogFiles` keep passing (`..Default::default()` where they use it).
- **Not in this task:** using them in the shell (T568, T569).
- **Rules:** `AGENTS.md`; `README.md`. The new public items are exported from `lib.rs`, as
  `hidden_exports` is, so they need no `allow(dead_code)` before the shell uses them.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for the cold reads, the chain review and T566) |
| 2026-12-14 | Blocked | Cold read: the named files are enough (the derives fit; every other `CatalogFiles` and `CatalogSearch` literal uses `..Default`; identity matching is sound, as `known` follows moves in place). Written out: test times in multiples of 100 ns; the subfolder's spelling differs from `image_matches` only where pattern and disk differ; the comment names the two differences from `hidden_exports`; the chain test's expected result. Seen, not changed: a value of only spaces counts as a name and breaks the link, as in a folder tab; `links` entries of a folder removed from the tab stay until the next answer (harmless: only paths in `files` are looked up) |
| 2026-12-14 | Open | T566 is Done |
| 2026-12-14 | Ready for review | Catalog answers retain editor links per file. Active-profile matches use the stored paths, times and preserved names. Confirmed exports hide under the first eligible original in tab order. Nine new tests; `check.ps1` all OK (4435 passed, 144 ignored, 0 failed). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 6900e1af50267212b2d9ffddbe1ac1b1e0399edf`; `Tested state: files 28fd2253a8b103b78db2f15d671ad552f209281469e19b2d0a2d2216df337a7a`; `Tested state: unchanged during the run`. |
| 2026-12-14 | Done | Review: the diff matches every point and test of the task; only the named files changed; no findings. The reviewer's `check.ps1` all OK (4,435 passed, 144 ignored, 0 failed; no clippy warnings; same tested state as the agent's). No extra code review (one crate, four code files). No leftovers: the two things the cold read saw stay here |
