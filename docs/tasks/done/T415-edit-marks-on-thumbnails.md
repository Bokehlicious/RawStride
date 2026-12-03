# T415. Editor profiles: the edit marks on the thumbnails — Done

- **Why:** ADR 0029 step P3 (`docs/adr/0029-editor-profiles.md` §2.3, §2.3.1, P-Q5, P-Q20,
  P-Q21, P-Q23, P-Q25). With a profile active, a cell in the contact sheet and the filmstrip shows
  whether its image is edited, exported, or has an export older than its edit. This task keeps
  each open folder's names (T413's `EditorFiles`), reads them again when the folder changes,
  draws the marks with their tooltip, and adds the View setting Edit Marks on Thumbnails.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/settings.rs`, `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/shell_text.rs`, `crates/pw-loupe/src/lib.rs` (`edit_marks_hover_text` added
  to the `pub use shell_text::{…}` list, about line 219, and `same_absolute_folder` to the
  `pub use tabs::{…}` list, about line 236), `crates/pw-loupe/src/tabs.rs` (that function), `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — the kept names must follow the folder's listings and the watcher's events in
  time (the README's state case), and the cold read found contradictions with the code.
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The setting** (`settings.rs`), as `thumbnail_buttons` was added (T245): a key
     `edit_marks` (`const EDIT_MARKS: &str = "edit_marks";`), a field
     `pub edit_marks: bool` in `ShellSettings` after `thumbnail_buttons`, **on** by default, read
     as `true`/`false` with the same rule and problem text for a bad value, written right after
     the `thumbnail_buttons` line. Doc comment: ADR 0029 §2.3.1, P-Q25, T415.
  2. **The command** (`shell.rs`): `Command::EditMarks` after `ThumbnailButtons`, doc comment
     naming P-Q25 and T415; in the View menu `item(Command::EditMarks, None)` right after
     `item(Command::ThumbnailButtons, None)`; it acts in both views (`Where::Both`); it is not in
     `IMAGE_CONTEXT_MENU`. Every `match` over `Command` gets the new arm as `ThumbnailButtons`
     has it. If an existing test fixes the View menu's length or the entry after Buttons on
     Thumbnails in a way the new item breaks, stop and report; do not change the test. Exception
     (2026-12-03, after the first run): the two whole-menu lists in `shell_text.rs`' tests are
     extended as named under Tests to add.
  3. **The colours** (`shell.rs`, `image_area`): `pub const EDIT_MARK: Color32 = TEXT;` (doc: the
     marks on the label bar without a label colour) and
     `pub const EDIT_MARK_OLD: Color32 = Color32::from_rgb(0xf0, 0xa0, 0x30);` (doc: the export
     older than its edit, P-Q20; told also by its "!"). In `non_text_pairs`: the two against
     `image_area::BACKGROUND` and against `over(image_area::MARKED_FILL, image_area::BACKGROUND)`
     (a marked cell), named "edit mark …" / "old export mark …". On a label pill the marks are
     drawn in `LABEL_TEXT` (`main.rs`), which `main.rs`' test
     `label_text_meets_wcag_aa_on_every_label_colour` already holds. If
     `EDIT_MARK_OLD` does not reach `NON_TEXT_CONTRAST` against both, stop and report.
  4. **The texts** (`shell_text.rs`, `docs/tasks/README.md` rule 13):
     - `Command::EditMarks => "Edit Marks on Thumbnails"` where the menu texts are made (about
       line 767);
     - `pub fn edit_marks_hover_text(marks: EditMarks) -> String`, one whole sentence per case
       (T413's `EditMarks`):
       edited only → "Edited: an edit file lies beside the image.";
       exported only → "Exported: an export of the image was found.";
       edited and exported → "Edited and exported.";
       edited and exported with `export_older` → "Edited and exported; the export is older
       than the edit.";
       nothing → an empty string (never shown).
     - `docs/glossary.md`: one row with the menu item and the four sentences, "added by T415".
  5. **The names per folder** (`main.rs`). A new app field beside `watched_folders`:
     `editor_files: Vec<(PathBuf, EditorFiles)>`, doc comment naming ADR 0029 §2.3.1 and T415:
     the names of each folder an open tab shows, read on first use and forgotten when the folder
     may have changed. It starts empty. The folder is stored as `std::path::absolute` gave it
     when the entry was pushed (the folder as given when that fails), so a lookup makes only the
     cell's folder absolute, once per call. A read that fails still pushes its (empty) entry, so
     a folder is not read again every frame. Three methods:
     - `fn profiles_active(&self) -> bool`: any `self.settings.external_programs` profile
       `is_active()`;
     - `fn forget_editor_files(&mut self, folder: &Path)`: removes every entry whose folder is
       `same_folder` (`tabs.rs`) as `folder`;
     - `fn image_edits(&mut self, path: &Path) -> Vec<ProfileMatch>`: empty when
       `!self.profiles_active()` or `path` has no file name; otherwise the folder is
       `path.parent()` (an empty parent is `Path::new(".")`, as `list_folder` does); the entry
       found by a new `pub fn same_absolute_folder(a: &Path, b: &Path) -> bool` in `tabs.rs`
       (`path_starts_with(a, b) && path_starts_with(b, a)`, what `same_folder_lexically` does
       for two paths already absolute; doc comment naming T415) between the cell's absolute
       folder and the stored one — not `same_folder`, which asks the disk and would run for
       every drawn cell in every frame — or one read with
       `read_editor_files(folder, &self.settings.external_programs)` and pushed; then
       `image_matches(<file name>, &self.settings.external_programs, files)`. The file name is
       taken with `to_str()`; a name that is not valid Unicode gives an empty result.
  6. **When the names are forgotten** (each call names T415 in a short comment):
     - `poll_folder_watcher` (about line 3858): for `Started(folder)` and `Changed(folder)`,
       `self.forget_editor_files(&folder)` before `note_changed_on_disk` (a `.dop` counts since
       T414; P-Q23);
     - after each listing of a tab's folder from disk, whether it succeeded or not unless said
       otherwise, at these places (later in these functions `self` is borrowed for
       `rating_of` and `pending`):
       `list_active_from_disk`, right after `let listing = …` (about line 3901), before
       `rating_of`; `open_import_folder`, right after the listing (about line 4369); `open`,
       only in the `Ok` branch, once `folder` is made (on `Err` no tab changes and the folder
       is not known); `reload_active_tab`, right after the listing (about line 4952), before
       the block that borrows the tab; `relist_folder_tabs`, for every folder of `folders`
       **before** `rating_of` and `pending` are made (about line 8757), through
       `without_folder(&mut self.editor_files, folder)` (the field, not the method);
       `replace_tab_files` (about line 8695; RawStride's own moves and deletes, which drop files
       without listing), for every folder of `folders` before `rating_of` (about line 8703),
       the same way; and the import's `PlacedTabs::Fill` arm (about line 4259), with
       `forget_editor_files(&group.folder)` before `fill_import_tabs` (an import may bring
       edit files into an open folder), so the names follow also when the folder is not
       watched;
     - after Save in the Settings window (right after `self.save_settings_window(chosen);`, where
       T414 set the suffixes): `self.editor_files.clear()` (the profiles may have changed);
     - `follow_tab_folders` (about line 3841), when the set changed: entries whose folder no tab
       of `self.tabs.tabs()` has (by `same_folder`) are removed, so a closed tab's names do not
       stay.
  7. **The marks in a cell** (`main.rs`). `paint_cell` (about line 15040) gets one more
     parameter `marks: EditMarks` (after `rating`) and returns
     `Option<egui::Rect>`: the rectangle the marks were drawn in, `None` when nothing was drawn.
     When `marks.any()`:
     - the marks are drawn at the right end of the label bar, inside `label_pill(label_rect)`
       with **8 points** from its right edge (clear of the pill's rounded end), vertically
       centred, from left to right: the pencil (edited) and the export arrow (exported); each
       symbol in a square of `label_rect.height() - 6.0` points with 3 points between them;
       the "!" is 4 points wide, 2 points after the arrow;
     - when the room between the end of the stars (the width `paint_rating_glyphs` returns,
       plus 4 points) and the marks' left edge is less than 0 (a small cell with many stars),
       the marks are not drawn and `paint_cell` returns `None`;
     - drawn as shapes, no font glyphs (as `paint_thumb_button_symbol`): **pencil**, a thick
       diagonal line from the lower left to the upper right with a small triangle tip at the
       lower left; **export**, an open box (three sides of a square, the top open) with an arrow
       out of it to the upper right; when `export_older`, the arrow is drawn in the old colour and
       a **"!"** follows it (a short vertical bar above a dot, as `paint_info_symbol` upside
       down), in the same colour;
     - the colour is `LABEL_TEXT` on a label pill (when the label has a colour), otherwise
       `image_area::EDIT_MARK`; the old export arrow and its "!" are `image_area::EDIT_MARK_OLD`
       without a label colour, and `LABEL_TEXT` on a label pill (the "!" tells it there);
     - the file name's clip rectangle ends 3 points before the marks, so the name is cut before
       them (P-Q20).
  8. **The callers:**
     - `draw_grid` (about line 5355): when `self.settings.shell.edit_marks`, the marks of the cell
       are `edit_marks(&self.image_edits(path))`, otherwise `EditMarks::default()`, computed
       before `paint_cell` (only for the cells drawn). When `paint_cell` returns `Some(rect)` and
       the pointer is over it (`response.hover_pos()` inside `rect`), the cell's response shows
       `edit_marks_hover_text(marks)` as its tooltip (`response.clone().on_hover_text(…)`).
     - `draw_filmstrip` (about line 8330): the same marks; the tooltip from the strip's own
       `response`, cloned (`response.clone().on_hover_text(…)`, since `response` is used again
       after the loop, about line 8363), when its `hover_pos()` lies in a drawn cell's marks
       rectangle (at most one).
     - The borrow of `self` for `image_edits` comes before the cell is painted; no clone of the
       names per frame.
  9. **The toggle** (`main.rs`): the check state `Command::EditMarks => Some(shell.edit_marks)`
     (about line 9870) and `Command::EditMarks => self.toggle_edit_marks()` (about line 9975),
     `toggle_edit_marks` flipping `shell.edit_marks` as `toggle_thumbnail_buttons` does.
- **Tests to add:**
  - `settings.rs`: `edit_marks` defaults to on; is written and read back for both values; a
    file without it gives on and no problem; a bad value keeps on and names the line (as the four
    `thumbnail_buttons` tests). These existing tests are extended by the new line after
    `thumbnail_buttons` or the new field, and no others: the whole-file test (about line 1569),
    the three tests that check the line after `thumbnail_buttons` with `ends_with`
    (`the_thumbnail_buttons_are_written_and_read`, about line 2904; the move-settings round
    trip, about line 3581; `the_external_program_line_is_after_the_shell_lines_and_before_the_library`,
    about line 3965), and the struct literal `changed_shell()` (about line 1719,
    `edit_marks: false`). Stop and report if another existing test would have to change;
  - `shell.rs`: `EditMarks` is the View menu's entry right after `ThumbnailButtons`, acts in
    both views, is not in `IMAGE_CONTEXT_MENU`; the new contrast pairs are in `non_text_pairs`
    for both themes and pass (the existing contrast test covers them once they are listed);
  - `shell_text.rs`: the menu text, and `edit_marks_hover_text` for the four cases and the empty
    one. Two existing tests list every menu item in order and are extended by exactly one entry
    each, nothing else changed (as T245 did for Buttons on Thumbnails):
    `every_menu_item_text_in_menu_order` gets `"Edit Marks on Thumbnails"` right after
    `"Buttons on Thumbnails"`, and `every_menu_key_text_in_menu_order` one more `None` at the
    same place (the new item has no key);
  - `main.rs`: a test of `forget_editor_files`' rule through a free function it uses,
    `fn without_folder(entries: &mut Vec<(PathBuf, EditorFiles)>, folder: &Path)` (removes the
    entries `same_folder` as `folder`, keeps the others), with two folders and a spelling that
    differs only in case or a trailing separator, as `same_folder`'s own tests use; and
    `fn keep_open_folders(entries: &mut Vec<(PathBuf, EditorFiles)>, open: &[PathBuf])` (for
    `follow_tab_folders`) with one folder kept and one removed;
  - `tabs.rs`: `same_absolute_folder` is true for two spellings differing only in case or a
    trailing separator, false for a folder and its subfolder (both ways).
  The drawing, the tooltip and the following of the disk are checked by the owner's hand check
  (T416). `docs/test-inventory.md`: the `pw-loupe` unit-test row (about line 21: the
  description and the count) and T415 added to the task list at the top (line 3).
- **Not in this task:** the inspector's section (T416); the confirmation by
  `xmpMM:PreservedFileName`, exports under their original, the switch to the export (P4). No
  change to `editor_files.rs`, `editor_profile.rs` or `watcher.rs`.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No text in drawing code. Existing tests are not changed except as
  point 2 and the tests above allow.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P3, third of T413 → T414 → T415 → T416). Waits for T414 |
| 2026-12-03 | Blocked | Cold read: `lib.rs` added (`shell_text` is private); four existing settings tests named as extended (three `ends_with` checks after `thumbnail_buttons`, `changed_shell()`); the forgetting placed where `self` is free (`relist_folder_tabs` before `rating_of`, through `without_folder` on the field; `open` only on `Ok`); `same_folder_lexically` for the per-frame lookup; the filmstrip's `response` cloned; the marks 8 points from the pill's end, the "!" sized, left out when the stars leave no room. Contrast computed: `EDIT_MARK_OLD` 8.6:1 on the background, 6.5:1 on a marked cell. Accepted: the names are read again on the UI thread after each watch event (one listing, as `list_folder`). Opus kept. Waits for T414 |
| 2026-12-03 | Blocked | After the chain review (T413's log): the names also forgotten in `replace_tab_files` (RawStride's own moves and deletes) and the import's `Fill` arm, so they follow without the watcher; the folder stored absolute and found with a new `same_absolute_folder` in `tabs.rs` (added to the files), so a frame does no disk access and no repeated `absolute` per entry. Waits for T414 |
| 2026-12-03 | Open | T414 Done (ac190e8); its `set_suffixes` after Settings Save is the place point 6 names. Cold read and chain review above (chain review in T413's log); the anchors checked again: `main.rs` lines 3843, 3855, 3903, 4261, 4371, 4953, 5357, 8332, 8697, 8741, 9872, 9977, 15042 (`paint_rating_glyphs` returns the width); `settings.rs` 1569, 1719, 2904, 3581, 3965; `shell.rs` the View menu test checks only the entry after Full Screen; `EditMarks` has `edited`, `exported`, `export_older` and `any()`; `same_absolute_folder` and `edit_marks_hover_text` do not exist yet. `lib.rs` line numbers updated (219, 236) |
| 2026-12-03 | Open | Implemented T415. All ten new tests passed. The two existing `shell_text::tests::every_menu_item_text_in_menu_order` and `shell_text::tests::every_menu_key_text_in_menu_order` tests fail because their expected View menu entries omit the new item and its empty shortcut. Stopped as instructed in point 2 with both tests unchanged. Formatting, personal data, audit and clippy passed. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD fbbf815b6ffac15474bd01a87612056aa15dee76. Tested state: files ac935ed9ff13c2d577502ef1487e6236dd6ecfdc0d4a0dd0d23559bf1b633c32. Tested state: unchanged during the run. |
| 2026-12-03 | Open | Reviewer: the agent stopped correctly. The two tests list the whole menu in order, so a new item needs one entry in each; the anchor check before Open missed them. Point 2 and Tests to add now allow exactly those two entries (`"Edit Marks on Thumbnails"` after `"Buttons on Thumbnails"`, one `None` at the same place in the key list). Next: the agent adds them and runs `.\tools\check.ps1` again |
| 2026-12-03 | Ready for review | Added the two approved expected menu entries in shell_text.rs. The ordinary check passed all five steps: 3345 passed, 122 ignored, 0 failed. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD fbbf815b6ffac15474bd01a87612056aa15dee76. Tested state: files 7f520b5945b0ece9a3a3e933c9a0b35f8bbdc02de9b8b7d66164a5b93481e776. Tested state: unchanged during the run. The owner's hand check is in T416. |
| 2026-12-03 | Done | Review: points 1–9 and every test as written (ten new tests; the two whole-menu lists extended by one entry each, as allowed). The setting on by default, written after `thumbnail_buttons`; `EditMarks` after Buttons on Thumbnails, both views, not in the right-click menu; the four contrast pairs listed; the hover texts one sentence each in `shell_text.rs`, glossary row added. The names: stored absolute, found with `same_absolute_folder` (no disk access per frame), a failed read pushes its empty entry, forgotten at every place point 6 names (`open` only on `Ok`, `relist_folder_tabs` and `replace_tab_files` through the field before `rating_of`), cleared after Settings Save; no new clone per frame (`draw_grid`'s tab and the filmstrip's cells were cloned before T415). The marks 8 points from the pill's end, left out when the stars leave no room, `LABEL_TEXT` on a label pill, the name cut 3 points before them, the tooltip only over the marks' rectangle. Accepted deviation: `follow_tab_folders` compares a new field `open_editor_folders` (every open tab's folder) instead of the watched set, so a closed tab's names are dropped also when its folder had no watch (an ejecting drive). Not blocking: `EDIT_MARKS` has no doc comment of its own; an existing settings test's comment reworded to "The two lines are next to each other". `git diff --stat` only the named files. `docs/test-inventory.md` 3335 → 3345, `pw-loupe` row 1877 → 1887. Reviewer's `.\tools\check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD fbbf815, files 7f520b59…, unchanged during the run; fmt, personal data, audit, test, clippy all OK, no `^warning` lines. Leftovers: none; the drawing, the tooltip and the following of the disk are in T416's hand check. Change log: one Added line |
