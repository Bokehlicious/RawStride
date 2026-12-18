# T605. ADR 0030 K9: `Tab::files` becomes `TabFiles` — Open

- **Why:** ADR 0030 §5.8 (owner, 2026-12-18): a tab's list of images is stored compactly, so a
  catalog tab of 500,000 images stays within K-Q126's 100 MB. T603 made `TabFiles`, T604 moved the
  tab modules onto the `FileList` trait; this task moves `main.rs` and the modules that are given
  the list from it, and then changes the field's type. **No change a user can see**; folder tabs
  use the same type. Chain: T602 → T603 → T604 → T605 (this task) → T606 → … → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/tab_files.rs`,
  `crates/rawstride/src/thumbs.rs`, `crates/rawstride/src/capture_window.rs`,
  `crates/rawstride/src/compare.rs`, `crates/rawstride/src/metadata.rs`,
  and the test lines that read a tab's `files` in
  `crates/rawstride/src/lib.rs`, `map_state.rs`, `catalog_tab.rs` and under
  `crates/rawstride/tests/` (named in the report); `docs/test-inventory.md`.
- **Model:** Opus — a type change through the shell's largest file and the modules it feeds, with
  no behaviour to change.
- **What:** (find functions by name; line numbers move)
  1. **`main.rs`:** every use of a tab's `files`, in the program and in its tests, goes through
     `FileList` (T604): `files[i]`, `get`, `first`, `last` by `path(…)` (or `file_name`/`folder`
     where only those are needed), `iter()` by `paths()` or `iter_parts()`, `contains` and
     `iter().position` by `holds`/`position_of`, `clone()` by `to_vec()` only where a
     `Vec<PathBuf>` is really needed and not per frame, and the mutations by T604's methods.
     Borrow patterns that hold a `&PathBuf` from the list (`.iter().find(..)`, `named_files:
     Vec<(String, &PathBuf)>`, `capture_sort_waiting`'s choice of list, the
     `flat_map(|tab| &tab.files)` in `open_tab_files` and its kin) use owned paths or indexes.
  2. **Modules given the list from `main.rs`:**
     - `Compare::still_valid` (`compare.rs`) and `CaptureWindow::refresh` (`capture_window.rs`,
       which builds a `HashSet<&Path>` from the list) take `&impl FileList` and use `holds`; both
       may run per frame or per read;
     - `thumbs.rs`: `thumb_files` becomes a `TabFiles` (a copy of the active tab's list, as today
       a `Vec`), `ThumbGrid::carried` and `files_gone` taking it; a second copy of the list, which T608's measurement of the whole process (the Map view's, in the window) includes;
     - `metadata.rs`: `begin_known`, `begin_load` and `begin_reload` keep their owned `Vec`
       argument, given `to_vec()` (they run when a tab is loaded, not per frame);
     - `import_tabs::with_placed` keeps `&[PathBuf]` (it is also given a listing) and is given
       `to_vec()`.
  3. **`Tab::files` becomes `TabFiles`.** `Tabs::open_in_active`, `open_new`, `open_behind`,
     `load_catalog_files`, `replace_files` and the other constructors take `Vec<PathBuf>` and build
     the list with `TabFiles::from_paths`. On `TooManyFiles` (more than 4,294,967,295 images) the
     tab is not opened or changed and the status line shows T604's `too_many_files_text()` (in
     `shell_text.rs`). No panic path. In `apply_ready_catalog_answer` (T604 moved the line), a
     refused answer still sets the search's `answered` to the answer's number, so the status line
     does not show "Searching…" for good; where `main.rs` tells `TooManyFiles` from another error
     by comparing the status text with `too_many_files_text()` (`batch_done`, `undo_done`,
     `deletes_done`), it uses the error's type instead.
  4. **`FileList` stays** with its `Vec<PathBuf>` implementation, since T604's tests use it.
  5. Nothing walks a tab's whole list per frame that did not do so before.
- **Tests to add:** none new; **every existing
  test passes with its assertions unchanged in meaning** — a test changes only how it reads a
  tab's files (`assert_eq!(tab.files, [..])` becomes `assert_eq!(tab.files.to_vec(), [..])`,
  `tab.files[0]` becomes `tab.files.path(0).unwrap()`). Such a change in a test that waits on a
  worker needs no load run (`docs/TESTING.md` §4.8): its waits are unchanged.
- **Not in this task:** the catalog tab's model (T606).
- **Rules:** `docs/tasks/README.md` (rule 13 for the one text). No new dependencies. No other
  user-visible change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, §5.8's paths stored compactly); waits for T604 |
| 2026-12-18 | Blocked | Cold read: `thumbs.rs`, `capture_window.rs`, `compare.rs`, `metadata.rs` and the test lines in `lib.rs`, `map_state.rs`, `catalog_tab.rs` and `tests/` added; per-frame callers take the trait (`sort.rs` and `filter_values.rs` moved to T604); `TooManyFiles` refused with a text; `FileList` kept for T604's tests; the borrow patterns named; how tests may change and that they need no load run |
| 2026-12-18 | Blocked | Chain review: `docs/test-inventory.md` added to the files |
| 2026-12-18 | Blocked | `too_many_files_text()` and its test moved to T604 (its agent stopped on point 5); point 3 uses it, `shell_text.rs` taken off the files |
| 2026-12-18 | Open | T604 Done. From its review: point 3 now also says that a refused catalog answer still sets `answered` (T604 left "Searching…" shown) and that `TooManyFiles` is told by its type, not by comparing the status text |
