# T571. ADR 0030 K8c: the command View ▸ Show Exports on Thumbnails — Done

- **Why:** ADR 0030 K-Q141 (§5.9; owner, 2026-12-14). A saved setting, on by default: while it is
  on and a profile is active, an original's thumbnail shows its confirmed export (T572, T573). This
  task makes the setting, the command, the View menu item and its text, as T419 made Show Exports
  as Own Images; nothing on the thumbnails changes yet. First of T571 → T572 → T573.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/settings.rs`,
  `crates/rawstride/src/shell.rs`, `crates/rawstride/src/shell_text.rs`,
  `crates/rawstride/src/main.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, four code files, every place named after T419's pattern, the
  tests specified, no design choice left.
- **What:** (find functions by name; line numbers move) `ExportsAsImages` (T419) goes through
  every place this task touches; follow it:
  1. **The setting** (`settings.rs`): `const EXPORTS_ON_THUMBNAILS: &str =
     "exports_on_thumbnails";`, `pub exports_on_thumbnails: bool` in `ShellSettings` right after
     `exports_as_images` (doc comment: "Show exports on thumbnails (ADR 0030 §5.9, K-Q141,
     T571); on by default."), **`true`** in `ShellSettings::default()`; read as `true`/`false`
     with the same rule and problem text for a bad value: `| EXPORTS_ON_THUMBNAILS` in the outer
     key list after `| EXPORTS_AS_IMAGES` **and** `EXPORTS_ON_THUMBNAILS =>
     shell.exports_on_thumbnails = on,` in the inner match after the `EXPORTS_AS_IMAGES` arm (its
     `_` arm sets `columns_hidden`, so a missing arm fails quietly); written right after the
     `exports_as_images` line. A settings file without the line gives on, with no problem.
  2. **The command** (`shell.rs`): `Command::ExportsOnThumbnails` right after `ExportsAsImages`,
     doc comment "Show exports on thumbnails (ADR 0030 §5.9, K-Q141, T571).", `Where::Both`
     through `acts_in`'s `_` arm (no arm of its own, as `ExportsAsImages`); in the View menu `item(Command::ExportsOnThumbnails, None)` right after
     `item(Command::ExportsAsImages, None)`; not in `IMAGE_CONTEXT_MENU`; every `match` over
     `Command` gets its arm as `ExportsAsImages` has it.
  3. **The text** (`shell_text.rs`, `README.md` rule 13): `Command::ExportsOnThumbnails =>
     "Show Exports on Thumbnails".to_owned()` in `command_text`.
  4. **The state and the toggle** (`main.rs`): `Command::ExportsOnThumbnails =>
     Some(shell.exports_on_thumbnails)` in `command_checked`; `fn
     toggle_exports_on_thumbnails(&mut self)` flipping it and setting `exports_stale` (so T572's
     update runs), as `toggle_exports_as_images` does, from `run_command`'s new arm. No
     `command_enabled` arm (the item is always enabled, as Show Exports as Own Images; K-Q141's
     "only while a profile is active" is applied by T572 and T573).
  5. **The glossary** (`docs/glossary.md`): a row after "Show Exports as Own Images": "Show
     Exports on Thumbnails" — the View menu's check item, on by default: while a profile is
     active and Show Exports as Own Images is off, an original's thumbnail in the contact sheet
     and the filmstrip shows its confirmed export (the export's `xmpMM:PreservedFileName` names
     the original); the preview shows the original until Show Export (ADR 0030 §5.9, K-Q141), added
     by T571.
  6. **Existing tests updated** (asked for here, not a weakening, rule 5; what they check does
     not change otherwise):
     - `settings.rs`: `saved_file_has_the_comment_line_and_every_key`,
       `the_thumbnail_buttons_are_written_and_read`, `the_move_settings_are_written_and_read`
       and `the_external_program_line_is_after_the_shell_lines_and_before_the_library` get
       `exports_on_thumbnails = true` right after their `exports_as_images = false` line;
       `changed_shell()` gets `exports_on_thumbnails: false` (the opposite of the default, as
       its other fields);
     - `shell.rs`: `exports_as_images_follows_edit_marks_in_the_view_menu_only` is not changed
       (it checks a pair of neighbours, which stays);
     - `shell_text.rs`: `every_menu_item_text_in_menu_order` gets "Show Exports on Thumbnails"
       after "Show Exports as Own Images"; `every_menu_key_text_in_menu_order` gets one more
       `None` right after Show Exports as Own Images' `None`.
     Stop and report if another existing test would have to change.
- **Tests to add:**
  - `settings.rs`: `exports_on_thumbnails` defaults to on; written right after
    `exports_as_images` and read back for both values; a file without it gives on and no
    problem; a bad value keeps on and names the line.
  - `shell.rs`: `ExportsOnThumbnails` is the View menu's entry right after `ExportsAsImages`,
    acts in both views and is not in `IMAGE_CONTEXT_MENU`.
  - `shell_text.rs`: the menu text (in `export_commands_have_english_menu_texts` or beside it).
  - `main.rs` (with the `contact_sheet` helper, as the other command tests): `run_command(
    Command::ExportsOnThumbnails)` flips the setting, its `command_checked` follows, and
    `exports_stale` is set (asserted straight after `run_command`: `follow_hidden_exports` takes
    it at the next frame).
  `docs/test-inventory.md`: the `rawstride` row and T571 at the top.
- **Not in this task:** what the setting does (T572, T573); a key (K-Q141 names the menu only).
- **Rules:** `AGENTS.md`; `README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No text in drawing code. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0030 K8c, first of T571 → T572 → T573). Waits for the cold reads and the chain review |
| 2026-12-14 | Blocked | Cold read: doable with the named files; Sonnet kept. The only exhaustive `match`es over `Command` are `run_command` and `command_text`; the one full `ShellSettings` literal is `changed_shell()`; the settings and menu tests named are all that list the text. Corrected: `Where::Both` comes from `acts_in`'s `_` arm (no arm added); `command_text` returns `String`; the `main.rs` test's helper and when `exports_stale` is asserted. Noted: the item is reached from the View menu in the contact sheet, folder and catalog tab alike; the preview has no menu bar, as for Show Exports as Own Images. The key name `exports_on_thumbnails` in the settings file is the reviewer's, as `exports_as_images` was T419's; not an owner decision, so not in the ADR |
| 2026-12-14 | Blocked | Chain review (T571 → T572 → T573): the names and signatures are defined before they are used; after T571 alone and after T572 alone the program is consistent (a catalog tab draws as today until T573); the hidden exports, tab switches, sorts, moves, toggles, the compare and two tabs were checked across frames. Corrected: T572 names each loop's own offline check, compares resolved paths in `follow_orientations`, says the original's thumbnail is always made too and a View toggle makes the exports' thumbnails anew, and has the export still being written as a known limit; T573 cites T572 point 3, gives `update_stored_textures`' parameters, returns when there is no reader, widens where `changed_pictures` matters, and has a stored answer for a changed picture and the catalog turned off as known limits. Two questions for the owner before T572 is Open: whether the cell may show the export with Edit Marks on Thumbnails off (nothing then tells it is the export, K-Q143), and whether "the first program's" export in K-Q142 means the first program whose export is confirmed (T572's reading) |
| 2026-12-14 | Open | The owner answered both questions of the chain review as proposed: the cell shows the export also with Edit Marks on Thumbnails off (K-Q150), and "the first program's" export is the first program whose export is confirmed (K-Q151); both in ADR 0030 §5.9. Cold read and chain review done |
| 2026-12-14 | Ready for review | All six points and the tests done; six new tests, and the listed existing tests updated, no other. `.\tools\check.ps1` all OK (fmt, personal data, commit message hooks, cargo audit, tests, clippy, docs), 4458 passed, 144 ignored, 0 failed; no clippy warnings. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD efc593c1395476c6e330979c3d458ec6f29c5400`; `Tested state: files 406d6be53cf33acdd638819e64ab4009a45ef2329e42d2475059f3f35e959280`; unchanged during the run. No ignored run (the task needs none). This row and the heading's status were written after the run |
| 2026-12-14 | Done | Review: points 1–6 are there as written. The key is in the outer list and has its own inner arm, written right after `exports_as_images`; the command after `ExportsAsImages` in the enum, the View menu, `command_checked`, `run_command` and `command_text`, no `acts_in` or `command_enabled` arm, not in the context menu; the toggle sets `exports_stale`. The four settings tests, `changed_shell()` and the two menu tests updated as listed, no other; six new tests cover the list. Only the named files changed. The reviewer's `.\tools\check.ps1`: all OK, 4458 passed, 144 ignored, 0 failed, no clippy warnings; same tested state as the agent's run. No leftovers. No CHANGELOG line yet: the command does nothing until T572, whose Added line names it. T572 Open |
