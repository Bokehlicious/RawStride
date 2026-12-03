# T413. Editor profiles: the folder's names, the matching and the age rule — Done

- **Why:** ADR 0029 step P3 (`docs/adr/0029-editor-profiles.md` §2.2, §2.3.1, §2.5, P-Q6,
  P-Q21–P-Q23). An image is "edited" when a profile's edit file lies beside it and "exported"
  when its export does. This task reads a folder's file names and times, and matches one image's
  name against the profiles, as plain data and functions. Nothing is drawn and nothing is wired
  into the shell yet: T414 gives the watcher the edit file suffixes, T415 keeps the names per
  folder and draws the marks, T416 the inspector's section.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/editor_files.rs` (new),
  `crates/pw-loupe/src/lib.rs`, `docs/test-inventory.md` (the `pw-loupe` row gets
  `src/editor_files.rs` in its file list, its tests and the counts; the file is over 100 kB, so it
  is changed by a script, never read whole).
- **Model:** Sonnet — one layer, three files, the types, functions and tests named, no design
  choice left.
- **What** (all in the new `editor_files.rs` unless named otherwise):
  1. **`FoundName`** (`#[derive(Clone, Debug, PartialEq, Eq)]`): `pub name: String` (the file
     name as it is on disk) and `pub modified: Option<SystemTime>` (its mtime; `None` when it
     could not be read).
  2. **`FolderNames`** (`#[derive(Clone, Debug, Default, PartialEq, Eq)]`): the files of one
     folder by name, found **without regard to case** (ADR 0029 §2.3.1).
     - `FolderNames::from_entries(entries: impl IntoIterator<Item = FoundName>) -> FolderNames`;
       kept in a `HashMap<String, FoundName>` keyed by `name.to_lowercase()`; when two entries
       have the same key, the first is kept.
     - `pub fn find(&self, name: &str) -> Option<&FoundName>`: looked up by
       `name.to_lowercase()`.
     - `pub fn len(&self) -> usize` and `pub fn is_empty(&self) -> bool`.
     All four are `pub`.
  3. **`EditorFiles`** (`#[derive(Clone, Debug, Default, PartialEq, Eq)]`): the names a folder's
     matching needs: `folder: FolderNames` (the image folder itself) and
     `subfolders: HashMap<String, FolderNames>`, keyed by **`subfolder_key(folders)`**, a private
     function: the pattern's subfolder names (`NamePattern::folders`) each `to_lowercase()`,
     joined with `\`. A subfolder that was not listed or could not be read has no entry.
     The fields are private. Two builders, so the tests make values without touching the disk:
     `pub fn in_folder(names: FolderNames) -> EditorFiles` (no subfolders) and
     `pub fn with_subfolder(mut self, folders: &[String], names: FolderNames) -> EditorFiles`
     (adds or replaces the entry under `subfolder_key(folders)`).
  4. **`read_folder_names(folder: &Path) -> std::io::Result<FolderNames>`:** `std::fs::read_dir`
     of `folder`; for every entry that reads without error, whose `entry.metadata()` (taken
     once; on Windows it needs no extra system call) reads and `is_file()`, and whose name is
     valid Unicode (`entry.file_name().into_string()` is `Ok`), one `FoundName` with
     `modified = meta.modified().ok()`. (`DirEntry::metadata` does not follow a symbolic link,
     so a link is left out; accepted.) An entry that gives an
     error is skipped (unlike `list_folder`: a missing name costs a mark, not the tab). The error
     of `read_dir` itself is returned.
  5. **`read_editor_files(folder: &Path, programs: &[ExternalProgram]) -> EditorFiles`:**
     - Returns `EditorFiles::default()` without touching the disk when no program's profile is
       active (`EditorProfile::is_active`).
     - `folder` is read with `read_folder_names`; an error gives an empty `FolderNames` and one log
       line `eprintln!("pw-loupe: the names of {} could not be read for the editor profiles:
       {error}", folder.display())`.
     - For every **distinct** non-empty `folders` of the active profiles' rules (edit file and
       export; distinct by `subfolder_key`; of two spellings differing only in case, the first in
       the list's order, edit file before export, is read), `folder.join(<the names>)` is read
       the same way and stored with `with_subfolder`. An error of kind `NotFound` is normal (no
       export yet) and gives no entry and no log line; any other error gives no entry and one log
       line as above, with `folder.join(<the names>).display()` as the path (ADR 0029 §2.3.1: no
       message).
  6. **`FoundFile`** (`#[derive(Clone, Debug, PartialEq, Eq)]`): `pub relative: PathBuf` (the
     subfolder names as the pattern writes them, then the name **as found on disk**, so
     `Exports\IMG_1.jpg`; a file in the image's folder is just its name) and
     `pub modified: Option<SystemTime>`.
  7. **`ProfileMatch`** (`#[derive(Clone, Debug, PartialEq, Eq)]`): `pub program: String` (the
     program's name), `pub edit_file: Option<FoundFile>`, `pub export: Option<FoundFile>`, and
     `pub fn export_older(&self) -> bool`: the free function `export_older(edit.modified,
     export.modified)` of point 8 (the same name; a bare call in the method reaches the free
     function) when both files are found, otherwise `false`.
  8. **`EXPORT_AGE_MARGIN: Duration`** = 60 s (`pub const`, P-Q6) and
     **`export_older(edit: Option<SystemTime>, export: Option<SystemTime>) -> bool`:** `true`
     only when both are `Some` and `edit.duration_since(export)` is `Ok(d)` with
     `d > EXPORT_AGE_MARGIN` (strictly more: exactly 60 s is not older; an edit file older than
     its export, which gives `Err`, is not older).
  9. **`image_matches(image_name: &str, programs: &[ExternalProgram], files: &EditorFiles) ->
     Vec<ProfileMatch>`:** `image_name` is the image's `file_name()` (no folder). For each program
     whose profile is active, in the list's order, each of its two rules is looked up:
     - the rule's file name is `pattern.fill(image_name).file_name()` taken with `to_str()`
       (`None` at either step: the rule finds nothing); it is looked for in `files.folder` when
       `pattern.folders` is empty, otherwise in
       `files.subfolders.get(&subfolder_key(&pattern.folders))` (no entry: not found);
     - **never the image itself** (ADR 0029 §2.3.1, T409's leftover): when `pattern.folders` is
       empty and the filled-in name equals `image_name` ignoring case
       (`to_lowercase()` on both), the rule finds nothing;
     - a found name gives a `FoundFile` as point 6.
     A program is in the result only when at least one of its two rules found a file.
  10. **`EditMarks`** (`#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]`): `pub edited`,
      `pub exported`, `pub export_older` (all `bool`), and `pub fn any(self) -> bool`
      (`edited || exported || export_older`).
      **`edit_marks(matches: &[ProfileMatch]) -> EditMarks`:** the union (P-Q21): edited when any
      match has an edit file, exported when any has an export, export older when any match's
      `export_older()` is true (the age is always within one profile).
  11. **`watched_suffixes(programs: &[ExternalProgram]) -> Vec<String>`:** the
      `EditorProfile::companion_suffix` of every active profile, lower case, without repeats, in
      the list's order (T414 gives them to the folder watcher, P-Q23).
  12. **`lib.rs`:** `mod editor_files;` and `pub use editor_files::{EXPORT_AGE_MARGIN, EditMarks,
      EditorFiles, FolderNames, FoundFile, FoundName, ProfileMatch, edit_marks, export_older,
      image_matches, read_editor_files, read_folder_names, watched_suffixes};`.
  13. **Doc comments** on each public item name ADR 0029 §2.3.1 and T413.
- **Tests to add** (in `editor_files.rs`, `#[cfg(test)] mod tests`; programs built as
  `ExternalProgram { name, path: PathBuf::from("dxo.exe"), profile }` with the profile from
  `dxo_photolab_profile()` or from `NamePattern::parse(...).ok()`, no real user folder):
  - `FolderNames::find` ignores case both ways (`IMG_1.ARW.dop` found as `img_1.arw.DOP`), and
    the first of two names differing only in case is kept;
  - `export_older`: edit 61 s after the export → true; exactly 60 s → false; 59 s → false; edit
    before the export → false; either time `None` → false;
  - `image_matches` with the DxO PhotoLab profile and a folder holding `IMG_1.ARW`,
    `IMG_1.ARW.dop` and `IMG_1_DxO.jpg`: one match, program name kept, both files found with
    their names and times; for `IMG_2.ARW` with nothing beside it: empty;
  - the names are found when their case differs from the filled-in name (`img_1.arw.DOP`), and
    `FoundFile::relative` keeps the case on disk;
  - **never the image itself:** a profile with export `{base}.arw` and the folder holding
    `IMG_1.ARW` gives no export for `IMG_1.ARW` (its filled-in name differs only in case);
  - a RAW+JPEG pair `IMG_1.ARW` and `IMG_1.JPG` with `IMG_1_DxO.jpg`: both images find the same
    export (P-Q21);
  - a subfolder rule `Exports\{base}.jpg`: found through
    `with_subfolder(&["Exports".to_owned()], …)`, also when the subfolder is given as
    `"exports".to_owned()`; not found when the subfolder has no entry;
    `relative` is `Exports\IMG_1.jpg` (compared with `Path::new("Exports").join("IMG_1.jpg")`);
  - two programs, both active, in the list's order: the result keeps that order and leaves out
    the program without a found file; a program without a profile is never in the result;
  - `edit_marks`: empty → default; one match with only an edit file → edited only; two matches,
    one with an old export and one with a fresh one → all three true; `any()`;
  - `watched_suffixes`: DxO PhotoLab's profile gives `["dop"]`; two programs with `{file}.dop`
    and `{base}.DOP` give `["dop"]` once; an export-only profile and a program without a profile
    give nothing;
  - `read_folder_names` and `read_editor_files` on a temporary folder made in the test under
    `std::env::temp_dir()` with a unique name, by a private `TempDir` in the test module that
    removes it on `Drop`, numbered by its own `static NEXT_TEMP: AtomicUsize` (as `settings.rs`'
    tests have one, about line 1454): `pw-loupe-editor-files-<pid>-<n>`:
    the files are found with a `modified` time,
    a subfolder of the folder is not listed as a name, an `Exports` subfolder named by a rule is
    read, a missing subfolder gives no entry and no error, no active profile gives
    `EditorFiles::default()`, and a missing folder gives an empty `folder`.
  `docs/test-inventory.md`: the `pw-loupe` unit-test row (about line 21: the file list, the
  description and the count) and T413 added to the task list in the paragraph at the top
  (line 3).
- **Not in this task:** the folder watcher (T414); keeping the names per folder, the marks, the
  View setting (T415); the inspector (T416); the confirmation by `xmpMM:PreservedFileName` and
  exports under their original (P4, P-Q22). No text the user sees is added; the log lines are
  for the log only.
- **Rules:** `docs/tasks/README.md` rules 1–12. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No change to `editor_profile.rs` or `settings.rs`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P3, first of T413 → T414 → T415 → T416). Waits for its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: doable with the named files; the types of P1 are as the task uses them. Fixed: the subfolder test's `&["Exports"]` would not compile against `&[String]` (now `.to_owned()`); `FolderNames`' methods made `pub`; the lookup with `.get`, the file name through `file_name()` and `to_str()` (one way); which spelling of a subfolder is read and what the log line names; `any()` defined; the test's `NEXT_TEMP`; the test inventory's places named (no total line exists). Sonnet kept after the fixes. Waits for the chain review |
| 2026-12-03 | Open | Chain review (T413–T416, one fresh agent): the chain holds; every name a later task needs is exported by an earlier one; the DxO sequence (export, `.dop` 2 s later, a later edit) gives the right marks; no per-frame loop or unbounded growth. Fixed: T413 takes `entry.metadata()` once (no extra system call per file); T415 forgets the names also after RawStride's own moves and deletes and an import into an open tab, and stores the folder absolute (`same_absolute_folder`), so a frame does no disk access; T416's hand check gets a real edit a minute after the export, the RAW+JPEG pair's JPEG, another active tab, a deleted export, 2,000 images, and the rules filled in again. ADR §2.3.1 now says the marks are left out in a too small cell, "none found" is one line, a `.dop` event lists the tab, and an unwatched folder follows at activation and Reload Folder. No write chain, so `reviewing.md` §6's check question does not apply |
| 2026-12-03 | Ready for review | Added folder reads, profile file matching, age and marks, watcher suffixes, and eleven unit tests in `editor_files.rs`; exported the API in `lib.rs` and updated the test inventory. An unconfigured program uses the existing empty `EditorProfile`. Mode: ordinary; PW_TESTDATA: set; Tested state at start:; Tested state: HEAD e4c5254105942c54e51e5beaa9ee1e6317f65c14; Tested state: files eddb438d8cb4491f135fb3887d27ad47d474199fee09b411ff92e03edd5ffb28; Tested state at end:; Tested state: HEAD e4c5254105942c54e51e5beaa9ee1e6317f65c14; Tested state: files eddb438d8cb4491f135fb3887d27ad47d474199fee09b411ff92e03edd5ffb28; Tested state: unchanged during the run; cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK |
| 2026-12-03 | Done | Review: points 1–13 and every test as written; `FolderNames` keeps the first of two spellings, the image itself is never matched, subfolders are read once per key and `NotFound` is silent, no panic path outside tests; `git diff --stat` only the named files; `docs/test-inventory.md` 3319 → 3330 and the `pw-loupe` row 1861 → 1872. Reviewer's `.\tools\check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD e4c5254, files eddb438d…, unchanged during the run; fmt, personal data, audit, test, clippy all OK, no `^warning` lines. Leftovers: none (nothing is wired into the shell yet; T414–T416 take that up). No change log line: nothing a user sees changes until T415 |
