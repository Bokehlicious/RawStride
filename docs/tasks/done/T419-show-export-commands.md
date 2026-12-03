# T419. Editor profiles: the commands Show Exports as Own Images and Show Export (Shift+R) — Done

- **Why:** ADR 0029 step P4 (`docs/adr/0029-editor-profiles.md` §2.3.2, P-Q28, P-Q30). Two
  View menu items: **Show Exports as Own Images**, a saved setting (off), and **Show Export**, a
  check item with the key **Shift+R** in the preview only, not saved. This task makes the
  commands, the key, the menu items, the setting and their texts, as T367 made Show Focus Point;
  nothing is hidden or switched yet (T420 hides, T421 switches). Third of T417 → T418 → T419 →
  T420 → T421.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/keymap.rs`,
  `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/shell_text.rs`, `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/settings.rs`, `docs/glossary.md`, `docs/test-inventory.md` (rule 12).
- **Model:** Opus — eight files, more than Sonnet's four, and the cold read found a test the task
  did not name (`lib.rs` `j_and_shift_j_are_the_clipping_keys_of_the_preview`); as T367.
- **What the reviewer checked (2026-12-03; line numbers only a guide):** `FocusPoint` (T367) and
  `EditMarks` (T415) go through every place this task touches:
  - `keymap.rs`: the enum `KeyAction` (`LockZoom` about line 121, then `MarkedOnly`),
    `KeyAction::ALL: [KeyAction; 60]` (about line 178; `LockZoom`, `MarkedOnly` about lines
    234–235), `name()` (about line 304), `group()` (about line 372), `acts_in()` (about line
    412), `default_keys()` (about line 477), `of_command` (about line 546), `command` (about line
    612), the test helper `today()` (about lines 1257–1281, exhaustive on `PreviewKey`).
  - `lib.rs`: `PreviewKey` (about line 538), `preview_key_action` (about line 602; its comment
    on J and Shift+J, E and Shift+E: `key_action` does not look at Shift), `command_of_key`
    (about line 1302); the test `j_and_shift_j_are_the_clipping_keys_of_the_preview` (about
    line 1594; its loop at about lines 1655–1659 asserts that Shift+R gives nothing). In the
    app keys go through the key map; `keymap.rs`' test oracle `today()` (about line 1244) maps
    Shift+R to `RawJpeg` through `key_action` unless `preview_key_action` takes it first, and
    `the_default_map_is_todays_keys` (about line 1424) would then fail.
  - `shell.rs`: `Command` (`LockZoom` about line 1046, `EditMarks` after `ThumbnailButtons`),
    `acts_in` (about line 1122), the View menu (Lock Zoom about line 1411; Buttons on
    Thumbnails and Edit Marks on Thumbnails about lines 1431–1432); the tests
    `the_clipping_commands_have_j_and_shift_j_after_the_zoom_items` (about line 2732: the View
    menu slice after Zoom at Pointer ends with Lock Zoom and the separator, about line 2809) and
    `edit_marks_follow_thumbnail_buttons_in_the_view_menu` (about line 2365).
  - `shell_text.rs`: `command_text` (Lock Zoom about line 761, Edit Marks about line 769); the
    tests `every_menu_item_text_in_menu_order` (about line 975) and
    `every_menu_key_text_in_menu_order` (about line 1067); `the_compare_menu_items_and_their_keys`
    (about line 1327) is not changed.
  - `main.rs`: `pick_ends` (about lines 1830–1869, the commands that end the gray pick), the key
    map's actions (about lines 7317 and 7344), `toggle_edit_marks` (about line 7718),
    `command_checked` (`&self`, with `let shell = &self.settings.shell;`, about lines 9960–9987;
    it already returns app fields such as `Some(self.fine_details)`), `run_command` (about lines
    10059 and 10093), the app's constructor literal (`fine_details: false`, about line 17439),
    and `pick_gray_ends_on_view_changes_and_either_kind_of_click` (about line 18124, its list of
    commands about line 18166).
  - `settings.rs`: `EDIT_MARKS` (about line 96), `ShellSettings::edit_marks` (about line 299)
    and its default (about line 389), the boolean parse (about lines 545 and 561), the writer
    (about line 1000); the tests that hold the line after `edit_marks`:
    `saved_file_has_the_comment_line_and_every_key` (about line 1585),
    `the_thumbnail_buttons_are_written_and_read` (about line 2974),
    `the_move_settings_are_written_and_read` (about line 3699),
    `the_external_program_line_is_after_the_shell_lines_and_before_the_library` (about line
    4084), and the struct literal `changed_shell()` (about line 1793).
- **What:**
  1. **Show Export, the command and the key** (P-Q30), everywhere `FocusPoint` is handled in
     `keymap.rs`, `lib.rs`, `shell.rs` and `main.rs` (the places above), the same way:
     | Command / `KeyAction` / `PreviewKey` | name in `keys.txt` | default key | `command_text` |
     |---|---|---|---|
     | `ShowExport` | `show_export` | Shift+R | "Show Export" |
     group View, acting in the preview (`KeyView::Preview`, `Where::Loupe`, so the menu item is
     greyed in the contact sheet), placed **right after `LockZoom`** in the enum `KeyAction`, in
     `KeyAction::ALL` (61) and in `Command`, and in `PreviewKey` after `LockZoom`;
     `default_keys()` gives `[with_shift(Key::R), None]`; the doc comment "`Shift+R`: the
     preview shows the image's export instead of the original, on ↔ off (ADR 0029 §2.3.2,
     P-Q30, T419)" goes on the `KeyAction::ShowExport` and `PreviewKey::ShowExport` variants,
     and `Command::ShowExport` and `Command::ExportsAsImages` get a one-line doc as `EditMarks`
     has (shell.rs about line 1057); `preview_key_action` gets
     `(K::R, false, true, false) => Some(PreviewKey::ShowExport)` with the comment on J and
     Shift+J extended to R and Shift+R (and its doc comment, about lines 597–599, says Shift+R is
     Show Export); `command_of_key`, `today()`, the key map's actions and `run_command` get their
     arms; `pick_ends` gets `| Command::ShowExport` after `Command::LockZoom` (Show Export ends
     the gray pick, as Show Focus Point does), and its test's list gets `Command::ShowExport`
     after `Command::LockZoom`. `command_enabled` gets no arm (greyed in the contact sheet by
     `acts_in`). A user's `keys.txt`
     that already gives Shift+R to an action of the preview now has that line refused with one
     problem, as with any new default key: accepted.
  2. **Show Export, the menu item and its state:** in the View menu,
     `item(Command::ShowExport, shift(Key::R))` **right after Lock Zoom and Position** (L) and
     before the separator. Ticked by `command_checked`: `Command::ShowExport =>
     Some(self.show_export)`. A new app field `show_export: bool` (doc comment: "View ▸ Show
     Export (Shift+R): the preview shows each image's export instead of the original (ADR 0029
     §2.3.2, P-Q30, T419); not saved, turned off when the preview closes (T421)"), `false` at
     start (`show_export: false` beside `fine_details: false` in the constructor), flipped by
     `fn toggle_show_export(&mut self)` from the key's and the command's arms.
     It changes nothing else yet (T421).
  3. **Show Exports as Own Images** (P-Q28), as `EditMarks` (T415):
     - `settings.rs`: `const EXPORTS_AS_IMAGES: &str = "exports_as_images";`,
       `pub exports_as_images: bool` in `ShellSettings` after `edit_marks` (doc comment: ADR 0029
       §2.3.2, P-Q28, T419), **off** by default, read as `true`/`false` with the same rule and
       problem text for a bad value: `| EXPORTS_AS_IMAGES` after `| EDIT_MARKS` in the outer key
       list (about line 545) **and** `EXPORTS_AS_IMAGES => shell.exports_as_images = on,` in the
       inner match (about line 561; its `_` arm sets `columns_hidden`, so a missing arm fails
       quietly); written **right after** the `edit_marks` line (about line 1000);
     - `shell.rs`: `Command::ExportsAsImages` after `EditMarks`, `Where::Both`, in the View menu
       `item(Command::ExportsAsImages, None)` right after `item(Command::EditMarks, None)`, not in
       `IMAGE_CONTEXT_MENU`; every `match` over `Command` gets its arm as `EditMarks` has it;
     - `main.rs`: `Command::ExportsAsImages => Some(shell.exports_as_images)` in
       `command_checked`, and `toggle_exports_as_images` flipping it as `toggle_edit_marks` does
       (saved the same way). It changes nothing else yet (T420).
  4. **The texts** (`shell_text.rs`, `docs/tasks/README.md` rule 13):
     `Command::ShowExport => "Show Export"`, `Command::ExportsAsImages => "Show Exports as Own
     Images"`. `docs/glossary.md`: one row for "Show Export" (the View menu's check item, Shift+R,
     in the preview only: the image's export is shown instead of the original, the first
     program's when there are several; ratings, labels, the inspector and Delete still act on
     the original; not kept between sessions) and one for "Show Exports as Own Images" (the View
     menu's check item, off by default: when on, an export found by a profile in the image's
     folder is a cell of its own; when off, it is shown under its original), each "added by T419".
  5. **Existing tests updated** (asked for here, not a weakening, rule 5; what they check does
     not change otherwise):
     - `lib.rs` `j_and_shift_j_are_the_clipping_keys_of_the_preview`: `K::R` leaves the loop of
       "the loupe's other keys still give nothing with Shift" (Shift+R is now Show Export, tested
       in the new `lib.rs` test);
     - `shell.rs` `the_clipping_commands_have_j_and_shift_j_after_the_zoom_items`: the slice after
       Zoom at Pointer is one longer (`get(anchor + 1..anchor + 19)`), with `item(Command::ShowExport,
       shift(Key::R))` between Lock Zoom and the separator, and its comment names Show Export;
     - `shell_text.rs` `every_menu_item_text_in_menu_order` gets "Show Export" after "Lock Zoom
       and Position" and "Show Exports as Own Images" after "Edit Marks on Thumbnails";
       `every_menu_key_text_in_menu_order` gets `Some("Shift+R")` right after `Some("L")` and one
       more `None` right after Edit Marks' `None`;
     - `settings.rs`: the four tests named above get `exports_as_images = false` right after
       their `edit_marks = …` line; `changed_shell()` gets `exports_as_images: true`.
     Stop and report if another existing test would have to change (for example one that
     asserts a place in `KeyAction::ALL` after `LockZoom`).
- **Tests to add:**
  - `keymap.rs`: `show_export` round trips and is unique; its default key is Shift+R, unique
    among the defaults, and R stays `RawJpeg`'s; group View, acting in the preview;
    `KeyAction::ALL` has it right after `LockZoom`; `of_command(Command::ShowExport)` and
    `command()` agree.
  - `lib.rs`: Shift+R gives `PreviewKey::ShowExport` and `Command::ShowExport` in the preview and
    nothing in the contact sheet; plain R still gives RAW ↔ JPEG; Ctrl+Shift+R and Alt+Shift+R
    give no preview key.
  - `shell.rs`: `ShowExport` is the View menu's entry right after Lock Zoom with Shift+R, acts in
    the preview (`Where::Loupe`), and no other item has the chord Shift+R; `ExportsAsImages` is
    right after `EditMarks`, acts in both views, and is not in `IMAGE_CONTEXT_MENU`.
  - `shell_text.rs`: the two menu texts.
  - `settings.rs`: `exports_as_images` defaults to off; written right after `edit_marks` and read
    back for both values; a file without it gives off and no problem; a bad value keeps off and
    names the line.
  - The menu items and the key are checked by the owner with T421.
  `docs/test-inventory.md`: the `pw-loupe` unit-test row and T419 at the top.
- **Not in this task:** hiding exports, the counts and the marks' confirmation (T420); what Show
  Export does in the preview, its status line texts, turning it off when the preview closes
  (T421); the right-click menu (P-Q30 names the View menu only).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or
  unchecked indexing outside tests. No text in drawing code. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P4, third of T417 → T418 → T419 → T420 → T421). The place of Show Export in the View menu (after Lock Zoom and Position, the last of the preview's items) is the reviewer's, since P-Q30 names only the menu; the owner may move it. Waits for T418, its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: doable with the named files; the settings and menu tests checked complete, `KeyAction::ALL`'s position tests are before `LockZoom`. Fixed: `lib.rs`' `j_and_shift_j_are_the_clipping_keys_of_the_preview` asserts Shift+R gives nothing, now named as changed; the claim on Shift+R corrected (in the app keys go through the key map; the oracle `today()` is what needs `preview_key_action` first); "the preview command list" is `pick_ends` and its test named; both places of the boolean parse (its `_` arm sets `columns_hidden`) and the writer; the constructor's `show_export: false`; no `command_enabled` arm; where the doc comments go; the menu key list spelt out; the Model reason. Opus kept |
| 2026-12-03 | Open | T418 Done (7ab02de). Anchors rechecked: T418 changed none of this task's files except two test literals in `main.rs` after line 21750, so the line numbers in **What the reviewer checked** are unchanged (`toggle_edit_marks` 7718, `command_checked` 9960, `fine_details: false` 17439, `pick_gray_ends_on_view_changes_and_either_kind_of_click` 18124, `LockZoom` 121/234 in `keymap.rs`). Cold read done (above), chain review done (T417's log) |
| 2026-12-03 | Ready for review | Added the preview-only Show Export command and Shift+R, the saved Show Exports as Own Images setting, and nine tests. The ordinary run outside the sandbox passed 3381 tests, with 122 ignored and 0 failed. The first sandboxed run could neither lock the audit database nor run the ExifTool tests. The final audit reported five allowed dependency warnings. The build reported incremental-cache hard-link warnings. The owner checks the menu items and key with T421. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state: HEAD e432f19eeef74faed560f0addeb8b70d2707ef96<br>Tested state: files 2ec939c7e289379820bff3d5972bcf994659329b48a82c43e383b196862d587a<br>Tested state: HEAD e432f19eeef74faed560f0addeb8b70d2707ef96<br>Tested state: files 2ec939c7e289379820bff3d5972bcf994659329b48a82c43e383b196862d587a<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-03 | Done | Reviewed: points 1–5 and every listed test as written; every `match` over `KeyAction`, `PreviewKey` and `Command` has its arm; the boolean parse has both arms (outer list and inner match); the writer puts the line right after `edit_marks`; `KeyMap::action_of` matches chords exactly, so Shift+R does nothing in the contact sheet and plain R stays RAW ↔ JPEG. Nine tests (keymap 1, lib 1, shell 2, shell_text 1, settings 4). `docs/test-inventory.md` (by the agent, checked): `pw-loupe` 1913 → 1922, total 3372 → 3381. Reviewer's `.\tools\check.ps1` (ordinary, `PW_TESTDATA` set, same `HEAD` and `files` state as the agent's run): all five steps OK, 3381 passed, 122 ignored, 0 failed; warning lines only the incremental cache's hard-link notice and the five allowed audit warnings. No independent review (one crate, six code files). Left over: none; the owner checks the menu items and the key with T421. No change-log line (the items do nothing yet; T420 and T421 give the line) |
