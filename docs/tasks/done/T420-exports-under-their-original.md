# T420. Editor profiles: exports under their original, and the marks confirmed — Done

- **Why:** ADR 0029 step P4 (`docs/adr/0029-editor-profiles.md` §2.3.2, P-Q4, P-Q26, P-Q27,
  P-Q29). An export in the image's folder is today a cell of its own. With this task it is shown
  under its original (hidden from the tab's shown images) when its `xmpMM:PreservedFileName`
  confirms the original or is not read yet, unless View ▸ Show Exports as Own Images is on; and
  the marks and the inspector's section Edits drop an export whose value names another file.
  Fourth of T417 → T418 → T419 → T420 → T421.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/tabs.rs`,
  `crates/pw-loupe/src/browse.rs`, `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the hidden set must follow the folder's listings, the watcher, the metadata
  worker's answers and two settings in time (the README's state case).
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The hidden exports of a tab** (`tabs.rs`): `Tab` gets
     `pub exports_hidden: HashSet<PathBuf>`, the exports hidden under their original, in the
     tab's own form (as `files`); doc comment naming ADR 0029 §2.3.2, P-Q27 and T420, and that
     only the shell sets it (`update_hidden_exports`, point 4); a tab that is not active keeps
     its last set (it holds paths, so a refilter meanwhile is harmless) until it becomes active.
     `HashSet` is added to `tabs.rs`' `use std::collections::…`. `Tab::open` empties it
     **before** its `refilter` call (about line 93; the shell sets it again, point 5); `clear`
     does already (`Self::default()`).
     `pub fn shown_total(&self) -> usize`: `files.len().saturating_sub(exports_hidden.len())`
     (no hashing per frame; the set is a subset of `files`, since the shell replaces it at the
     update that follows every change of the files).
  2. **Never shown** (`browse.rs`, `Tab::refilter`, about line 164): a file in `exports_hidden`
     is never in `visible` and loses its mark, in each of the three branches; `star_label_list`
     is unchanged and `refilter` filters its result:
     - while a star filter waits for the ratings (about lines 173–174, where every mark is kept
       on purpose): the marks of hidden files are dropped through `retain_visible` with every
       index except the hidden ones; the other marks are kept as today;
     - without an active filter (about lines 175–177): the hidden indexes are taken out of
       `candidates` before `retain_visible` and before it becomes `visible`;
     - with a filter (about lines 183–201): a hidden file is checked first, before
       `keep == Some(index)` and before the unknown and unread mark rules, so it is neither
       shown (**also when it is `keep`**) nor keeps its mark.
     The doc comment says so (P-Q29: the count, Select All, the filter, the sort, Delete, the
     moves and Open in act on the shown images only, which all go through `visible` and the
     marks; so the status line's `marked_text` counts only shown images too).
  3. **The marks and Edits confirmed** (`main.rs`, `image_edits`, T415): the result of
     `image_matches` goes through `confirmed_matches` (T417) with the image's file name and
     `|found| self.metadata.preserved(&key)`, where `key` is the image's path resolved as the
     metadata cache keys it (`resolve_path(cwd, path)`; without a current folder the path as
     it is), its `parent()` joined with `found.relative`. So a `Broken` export gives no export
     mark, no Edits line and (T421) no switch, from the next frame that draws the cell.
     (`self.editor_files`, `self.settings.external_programs` and `self.metadata` are separate
     fields: borrow them, not `self`, as `image_edits` does today.) `cwd` is
     `std::env::current_dir().ok()`, taken only when a match has an export (most cells have
     none), once per `image_edits` call.
  4. **`fn update_hidden_exports(&mut self)`** (`main.rs`, doc comment naming ADR 0029 §2.3.2,
     P-Q27, P-Q28 and T420), for the **active** tab with a folder (another tab is updated when
     it becomes active, point 5):
     - the new set is empty when `!self.profiles_active()` or
       `self.settings.shell.exports_as_images` (T419); the reads below run whenever profiles
       are active, whatever `exports_as_images` is (P-Q28: the marks still work);
     - otherwise the folder's names as `image_edits` gets them: the part of `image_edits` that
       finds or reads the folder's `EditorFiles` becomes a method of its own (for example
       `fn editor_files_index(&mut self, folder: &Path) -> Option<usize>`) used by both, called
       with a clone of the tab's folder before the tab is borrowed; then
       `hidden_exports(&names, &self.settings.external_programs, files, preserved_of)` (T417)
       with `names` the file names of the tab's files, built as owned `String`s and then given
       as `&[&str]` (`to_str()`; a name that is not valid Unicode is left out), and
       `preserved_of` the `self.metadata.preserved(…)` of the tab file with that name, resolved
       as point 3 resolves: one map from the name's `to_lowercase()` (the lowering T417 uses) to
       the resolved path, built once per call; the name asked is lowered before the lookup, and
       a name not in the map is resolved as `folder.join(name)`. The lower-case names returned
       (the map's keys) become the tab's files whose `file_name()`'s `to_lowercase()` is among
       them; the map's values name each hidden export's original (P-Q33, below);
     - **the subfolder exports' read** (T418): in the same call, while profiles are active, the
       exports with a subfolder that the tab's files find (`image_matches` of each name, an
       export whose `relative` has more than one component), resolved as point 3, are given in
       one `self.metadata.request_export_values(paths, &mut self.metadata_worker)` after the
       immutable borrows end (it returns nothing; it leaves out the paths already known or in
       flight, so calling it again sends nothing new);
     - **read again** (chain review: an export listed while DxO PhotoLab was still writing it
       reads `Absent` and would otherwise stay a cell of its own): when this call read the
       folder's names anew (they had been forgotten), the subfolder exports found and the
       exports in the folder whose value is `Absent` go to `read_values_again` (T418) instead,
       which keeps their value until the answer. An answer equal to the old value does not set
       `preserved_changed`, so this does not loop;
     - when the new set differs from `tab.exports_hidden`: it is stored; **when the current image
       is in the new set, its original becomes the current image** (P-Q33, owner 2026-12-03: a
       folder opened on the export file, Show Exports as Own Images turned off, a value read):
       `tab.current` is set to the index of the tab file whose lower-case name is the map's
       value; then the tab is refiltered keeping the current image when it is shown, as
       `refilter_before_move` does (`refilter_active(tab.position().map(|_| tab.current))`,
       which keeps the original even under a filter it does not match, as after a move; the
       hidden set still wins over `keep`, point 2); then `loupe_follows_visible()` (it checks the mode itself), and in the contact
       sheet `scroll_request` is set to the current image's position, as `set_filter` does;
     - the cost: `image_matches` for every file of the tab, at most once per frame and only when
       `exports_stale`; it runs again for each batch of values a folder read gives, and after
       each watch event also when no cell is drawn: accepted.
  5. **When it runs:** a new app field `exports_stale: bool` (doc comment: T420), `true` at
     start (in the app's one constructor literal in `run()`, about line 17459), set `true`:
     - inside `forget_editor_files` itself (so its calls at about lines 3929, 3974, 4334, 4449,
       4891 and 5033 set it: a watch event, a listing, an import's `Fill`, the import folder,
       `open`, Reload Folder), beside the two direct `without_folder(&mut self.editor_files, …)`
       calls (about lines 8829 in `replace_tab_files` and 8887 in `relist_folder_tabs`, where
       `self` is borrowed and the method cannot be called), and beside
       `self.editor_files.clear()` after Settings Save (about line 2936) (P-Q29: an export
       written while the folder is open is hidden as soon as the watcher lists it);
     - in `load_tab` (about line 4934, the body of every tab load: a tab switch by click or key,
       a close, `open`, Reload Folder), in `active_changed` (about line 3583: a reorder, a move,
       an undo, a delete), and in `toggle_exports_as_images` (T419).
     **A guarded method** `fn follow_hidden_exports(&mut self)`:
     `if self.metadata.take_preserved_changed() { self.exports_stale = true; }` and then
     `if std::mem::take(&mut self.exports_stale) { self.update_hidden_exports(); }`. It is
     called in three places, so a change is applied before anything is drawn in the same frame:
     (a) in `ui()` right after `follow_disk_changes` and `follow_tab_folders` (about lines
     16850–16851), before the columns and the central area are drawn; (b) right after
     `self.refilter_when_ratings_change()` (about line 11258), for the worker's answers;
     (c) after the key loop (about lines 11366–11541), before `follow_compare()` (about line
     11547) and before the early `return` (about line 11570). Menu and command-bar commands run
     after `draw` and are applied at (a) of the next frame (one frame, accepted). So a value that
     confirms keeps the export hidden, one that does not shows it again (P-Q27).
  6. **The counts** (P-Q29): `tab.files.len()` becomes `tab.shown_total()` in the grid's status
     position (about line 5634, `position_text`), the empty grid's text (about line 5701,
     `no_match_text`) and the preview's `total` (about line 11640). `marked_text` follows from
     point 2. The capture-time sort's progress (about line 3637), the search's read counts and
     `unreadable_images_text` keep counting every file (they count reads, and the hidden exports
     are read): accepted.
  7. **Delete Rejected Images** (`delete_rejected`, about line 9151, which takes the tab's whole
     list on purpose): the files in `exports_hidden` are left out of that list (P-Q29: Delete
     acts on the shown images only). `still_rejected` (about line 9376) still judges a file's
     same-stem partners against the whole list: accepted (an export with the same stem as its
     original is not made by the shipped profile), named in the report.
  7a. **The compare:** `follow_compare` (about line 7872) also closes the compare when the held
     image (`open.compare.held()`) is in the active tab's `exports_hidden` (a value arrived, or
     Show Exports as Own Images was turned off).
  8. **What follows by itself** (checked, no change): an original deleted or moved is no longer a
     tab file, so `hidden_exports` gives its export no original and it is shown again at the next
     update (P-Q29); a new export listed by the watcher is matched at the update the listing
     starts; the folder's ordinary read (`begin_load` with `tab.files`) includes the hidden
     exports, so their values are read. Accepted, named in the report: when nothing is shown,
     `current` may stay on a hidden export (`nearest_visible`), and the commands that do not
     check `position()` (`show_current_in_explorer`, `hold_current_image`) could act on it; a
     metadata window open on an image that becomes hidden stays on it.
- **Tests to add:**
  - `browse.rs`: `refilter` with no filter leaves a hidden file out of `visible`; with a star
    filter and the ratings ready, likewise; with `keep` on the hidden file's index it is still
    not shown; a hidden file that was marked loses its mark, another marked file keeps it, also
    while a star filter waits for the ratings (the other marks kept there); a current image that
    becomes hidden and is not `keep` gives way to the nearest shown one (the shell gives `keep`
    the original first, point 4).
  - `tabs.rs`: `shown_total` counts the files not hidden; `Tab::open` empties `exports_hidden`.
  - `main.rs`: the rule of point 4 that maps the lower-case names back to tab files, through a
    free function (for example `fn hidden_tab_files(files: &[PathBuf], names: &HashMap<String,
    String>) -> HashSet<PathBuf>`), with a name differing in case and a file outside the map;
    the choice of the new current image (P-Q33) through a free function (for example
    `fn original_index(files: &[PathBuf], current: usize, hidden: &HashMap<String, String>) ->
    Option<usize>`): the current image hidden gives its original's index, one not hidden gives
    `None`, an original not among the files gives `None`; and the
    resolution of point 3 through a free function (for example `fn export_key(image: &Path,
    relative: &Path, cwd: Option<&Path>) -> PathBuf`) for a relative and an absolute image path
    and a relative export path with a subfolder.
  The hiding as a whole (the update after a listing, a value that does not confirm, the setting)
  is checked by the owner's hand check (T421). `docs/test-inventory.md`: the `pw-loupe` row
  (about line 21) and T420 at the top (about line 4).
- **Not in this task:** the preview's switch (T421). The filter window's value lists (about
  lines 14390 and 14412) count every file of the tab, the hidden exports' values included:
  accepted for now and named in the report, so the reviewer gives it a home at Done.
  `editor_files.rs`, `metadata.rs` and `settings.rs` are not changed.
- **Rules:** `docs/tasks/README.md` rules 1–12 (no new text the user sees). No `unwrap`,
  `expect`, `panic!` or unchecked indexing outside tests. No disk access per frame: the names are
  read only where T415 reads them, and `update_hidden_exports` runs only when `exports_stale`.
  Existing tests are not changed; stop and report if one would have to.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P4, fourth of T417 → T418 → T419 → T420 → T421). Waits for T419, its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: doable with the named files; every trigger checked to reach `exports_stale`; no existing test breaks (struct literals use `..Default`). Fixed: the three branches of `refilter` named, the hidden marks dropped also while a star filter waits; the update runs from a guarded `follow_hidden_exports` at three places in the frame, so nothing is drawn with an old set; the refilter keeps a shown current image (as `refilter_before_move`) and the grid scrolls to it; the lower-case lookup and a name not in the map; the flag set inside `forget_editor_files` and beside the two direct `without_folder` calls; `Tab::open` empties the set before its refilter; the constructor literal; the compare closes when its held image becomes hidden; `marked_text`, `unreadable_images_text` and the cost named. Accepted and named for `known-limits.md`: `still_rejected` judges partners over the whole list, a current image left on a hidden export when nothing is shown, a metadata window left on one. Opus kept |
| 2026-12-03 | Blocked | After the chain review (T417's log): the reads again after names read anew, the subfolder read also with Show Exports as Own Images on, `cwd` only when needed, `shown_total` without hashing. The owner answered P-Q33 as proposed: when the current image becomes a hidden export, its original becomes current (point 4; `hidden_exports` gives the originals, T417) |
| 2026-12-03 | Open | T419 Done (bc142dd): `toggle_exports_as_images` and `ShellSettings::exports_as_images` exist as named. Anchors rechecked: T418 and T419 moved `main.rs` by 5–20 lines, so the line numbers in **What** and **Not in this task** are updated (`forget_editor_files`' calls 3929–5033, the direct `without_folder` calls 8829 and 8887, Settings Save 2936, `load_tab` 4934, `active_changed` 3583, `ui()`'s follows 16850–16851, the ratings refilter 11258, the key loop 11366–11541, `follow_compare()` 11547, the early `return` 11570, the counts 5634, 5701 and 11640, the sort's progress 3637, `delete_rejected` 9151, `still_rejected` 9376, `follow_compare` 7872, the constructor 17459, the filter window's value lists 14390 and 14412); `tabs.rs` and `browse.rs` unchanged; T417's and T418's functions in `editor_files.rs` and `metadata.rs` are there as named. Cold read and chain review done (above, T417's log) |
| 2026-12-03 | Ready for review | Added per-tab export hiding, preserved-name confirmation and rereads, original selection, shown totals, and the delete and compare rules. Eight tests added (3389 passed, 122 ignored, 0 failed). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD a5057dc0a6d0d9cdefa42f8697d121a2f5925c55`; `Tested state: files 529acccc1b46d7c16452bcaba324ca089d5ccb8166767dd6dc39df662ca0c49a`; same at start and end, `Tested state: unchanged during the run`. All five check steps OK outside the sandbox. The owner checks the listing, confirmation and View setting by hand in T421. Accepted limits: the filter window includes hidden values, rejected partners are checked across the whole folder, an empty view may leave a hidden current image for Show in Explorer or Hold Current Image, and an open metadata window stays on its image. |
| 2026-12-03 | Done | Reviewed: every point as written; one choice kept: when the current image becomes hidden, its original is always given as `keep` (the intent of point 4, so it is shown even under a filter it does not match), and `editor_files_index` returns `(usize, bool)`. One crate, five files: no extra code review. Reviewer's `check.ps1`: fmt, personal data, audit, test (3389 passed, 0 failed, 122 ignored), clippy all OK, no code warnings; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD a5057dc`, files `529acccc…`, unchanged during the run (the same as the agent's). Leftovers: the four accepted limits (filter window values, `still_rejected`, a current image left on a hidden export, a metadata window left on one) in `known-limits.md` under "Editor profiles (ADR 0029)"; the four stale `allow(dead_code) // Used by T420` in `metadata.rs` as T421 point 10. CHANGELOG line added |
