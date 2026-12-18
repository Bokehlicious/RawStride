# T604. ADR 0030 K9: the tab modules read the image list through `FileList` — Done

- **Why:** ADR 0030 §5.8 (owner, 2026-12-18): a tab's list of images is stored compactly (T603's
  `TabFiles`). Changing `Tab::files` from `Vec<PathBuf>` to `TabFiles` touches several hundred
  places; so this task first moves every module **except `main.rs` and the modules T605 names**
  onto a trait both types have, while `Tab::files` is still a `Vec<PathBuf>`, and T605 moves the
  rest and changes the type. **No change a user can see.** Chain: T602 → T603 → T604 (this task)
  → T605 → … → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tab_files.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/browse.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/sort.rs`,
  `crates/rawstride/src/filter_values.rs`, `crates/rawstride/src/lib.rs`,
  `crates/rawstride/src/shell_text.rs` (one text, point 5), and `main.rs` only as point 5 says;
  `docs/test-inventory.md`.
- **Model:** Opus — more than eight files, and the refiltering, sorting and selection code in
  `browse.rs` must not change behaviour.
- **What:** (find functions by name; line numbers move)
  1. **The trait.** `pub trait FileList` in `tab_files.rs`, exported from `lib.rs`, implemented for
     `Vec<PathBuf>` and for `TabFiles`. **Its method names differ from `Vec`'s and `Extend`'s**, so
     the compiler, not the reader, makes sure a call goes through the trait (on a `Vec`, a call of
     `remove` would otherwise reach `Vec::remove`):
     - reading: `len`, `is_empty` (same meaning on both), `path(i) -> Option<PathBuf>`,
       `file_name(i) -> Option<&OsStr>`, `folder(i) -> Option<&Path>`,
       `paths() -> impl Iterator<Item = PathBuf>` (on `Vec` it clones),
       `iter_parts() -> impl Iterator<Item = (&Path, &OsStr)>`, `position_of(&Path) -> Option<usize>`,
       `holds(&Path) -> bool`, `to_vec() -> Vec<PathBuf>`, `same_paths(&[PathBuf]) -> bool`,
       `ends_with_paths(&[PathBuf]) -> bool`;
     - changing, with the results of T603's methods: `take(i) -> Option<PathBuf>`,
       `keep(FnMut(&Path) -> bool)`, `append_path(PathBuf) -> Result<(), TooManyFiles>`,
       `append_paths(impl IntoIterator<Item = PathBuf>) -> Result<(), TooManyFiles>`,
       `insert_at(i, PathBuf) -> Result<bool, TooManyFiles>`,
       `set_path(i, PathBuf) -> Result<bool, TooManyFiles>`,
       `replace_all(Vec<PathBuf>) -> Result<(), TooManyFiles>` (the list becomes these paths; on
       `Err` it is unchanged), `reverse_order()`, `clear_all()`;
     - `TabFiles` gains `reorder(&[usize]) -> bool` here (entry `i` of the argument is the old index
       of the new `i`th image, as `Tab::reorder` uses it; `false` and nothing changed when it is
       not a permutation), and the trait `reorder_by(&[usize]) -> bool`.
     A `TooManyFiles` in a `Tab` method keeps the tab's old list and is returned to the caller (the
     methods that replace or extend a list return a `Result`); `main.rs`'s callers are T605's.
  2. **The modules.** In `tabs.rs`, `browse.rs`, `map_state.rs`, `map_draw.rs` and
     `catalog_tab.rs`, every use of a tab's `files`, in the program and in its tests, goes through
     `FileList` only: no indexing (`files[i]`), no slice method (`get`, `first`, `last`,
     `ends_with`, `get(..n)`, `as_slice`), no `self.files = …` (use `replace_all`), no `!=` on the
     list (use `same_paths`), and no `&tab.files` passed as `&[PathBuf]`. Where only an image's
     name or folder is needed, `file_name(i)`/`folder(i)` are used, so no path is built.
  3. **Borrowed paths.** These build sets or maps of `&PathBuf` borrowed from the list, or return
     such a borrow, which a compact list cannot give; each uses owned paths, indexes or `holds`/
     `position_of` instead: `check_unplaced`, `relist`, `mark_unread`, `keep_unread_listed` and
     `place_waiting` (`browse.rs`); `visible_positions` (`map_state.rs`, returning the index and an
     owned path); `PinSelection` (`map_draw.rs`, built every frame: it holds what it needs without
     borrowing the list, for example the marked indexes); `catalog_hidden_exports` and
     `folder_labels` (`catalog_tab.rs`, taking `&impl FileList`); `Tabs::catalog_tabs_mut`
     (returning `&impl FileList` or the tab).
  4. **Functions given the list.** `sort::plan` and `CaptureTimes::read_count` (`sort.rs`), and
     `TabValues::retain`, `mark_in_flight`, `iptc_chunk`, `counts` and `value_counts`
     (`filter_values.rs`) take `&impl FileList` rather than `&[PathBuf]`; several run every frame
     (`follow_sort`, the filter window, the sort's status text), so they get no `to_vec()`.
  5. **`main.rs`:** only the lines the compiler asks for because of points 1–4 (a `use` of
     `FileList`, `&tab.files` where it passed `&tab.files[..]`, a `Result` from a changed `Tab`
     method handled as T605 point 3 says); no other line of it. The text for `TooManyFiles` is
     made here, so `main.rs` never shows another text in its place: a new
     `too_many_files_text()` in `shell_text.rs`, "This folder has too many images to show.", shown
     in the status line; the tab is not opened or changed.
  6. **Tests** in the named files change only where they read or build the list (for example
     `folder_labels(&[…])` given a `Vec`, a `PinSelection` built in a test); **no assertion
     changes.** A test that only changes how it reads the list needs no load run
     (`docs/TESTING.md` §4.8).
- **Tests to add:** in `tab_files.rs`, the same small cases through `FileList` on a `Vec<PathBuf>`
  and on a `TabFiles` give the same answers (`path`, `position_of`, `holds`, `keep`, `take`,
  `insert_at`, `replace_all`, `reorder_by`, `same_paths`, `ends_with_paths`), and `reorder_by`
  with a non-permutation changes nothing. In `shell_text.rs`, `too_many_files_text`, as the
  module's other texts are tested.
- **Not in this task:** `main.rs` beyond point 5, `thumbs.rs`, `capture_window.rs`, `compare.rs`,
  `metadata.rs` and the type change (T605).
- **Rules:** `docs/tasks/README.md`. No new dependencies. No user-visible change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added (ADR 0030 K9, §5.8's paths stored compactly); waits for T603 |
| 2026-12-18 | Blocked | Cold read: the trait's names made different from `Vec`'s so the compiler enforces it; signatures and `TooManyFiles` handling given; `replace_all`, `same_paths`, `ends_with_paths` and `reorder` added; the borrowed-path sites named; `sort.rs` and `filter_values.rs` added (per-frame callers take the trait, no `to_vec()`); tests' setup may change, not their assertions |
| 2026-12-18 | Open | T603 Done; the chain review is in T602's log |
| 2026-12-18 | Open | The agent stopped: point 5 handles `TooManyFiles` as T605 point 3, whose text was in T605's `shell_text.rs`. The reviewer moved `too_many_files_text()` and its test here (`shell_text.rs` added to the files), so the right text is there from the first task that can show it; T605 uses it |
| 2026-12-18 | Ready for review | Moved the tab modules onto FileList, kept capacity failures atomic, and added the status text and tests. The owner approved updating the single open_catalog call in catalog_tab_measure.rs for the new Result. All checks OK, 4744 passed, 146 ignored, 0 failed. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 376622199f3332e5ed1ab21e2f1696cae57c65ce`, `Tested state: files 83113a15f1801983c05627b51e8c1647f4bf7b3c67bb1dedfb79e8c5b2a04965`, `Tested state: unchanged during the run` |
| 2026-12-18 | Done | Reviewed: `check.ps1` all OK, 4744 passed, 146 ignored, 0 failed, the same tested state as the agent's run; no clippy warning. `crates/rawstride/tests/catalog_tab_measure.rs` (outside the list, one `open_catalog` call given `.unwrap()`) approved by the owner during the task. `/code-review` (the extra review, more than eight files): (1) `drop_from_catalog_tabs` returning `Err` after changing some tabs: cannot happen, the new list is never longer than the old; (2) a refused catalog answer leaves "Searching…" shown, and `TooManyFiles` told by comparing texts in `main.rs`: in T605 point 3; (3) `paths()` builds a `PathBuf` per image in per-frame callers: noted in T608 for its measurement. Also theoretical, left here: `folder_labels` gives an empty folder for a path ending in `..`, which no listed image has. No change a user sees, so no change-log line |
