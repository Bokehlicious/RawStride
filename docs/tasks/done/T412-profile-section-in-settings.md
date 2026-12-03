# T412. Editor profiles: the profile section in the Settings window — Done

- **Why:** ADR 0029 step P2 (`docs/adr/0029-editor-profiles.md` §2.1.2, P-Q14, P-Q16–P-Q19).
  Draws what T411 made: on the page External Programs, each program row gets the fields Edit File
  and Export, the reason under a bad field, the button Use DxO PhotoLab Profile and the DxO
  PhotoLab note; a note under the list; Save greyed while a pattern is bad; Save puts the fields
  into the programs.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one file, the places in it named, T411's functions and texts ready, one
  small function to test; no design choice left.
- **What** (all in `main.rs`; the line numbers are as of 2026-12-03 and only a guide):
  1. **State.** A new field of the app beside `suffixes_text` (about line 2005):
     `profile_texts: Vec<ProfileTexts>`, with a doc comment naming ADR 0029 §2.1.2 and T412: the
     fields Edit File and Export of each program row while the Settings window is open, in the
     list's order, read only by Save. It starts empty where the app is built.
     `open_settings_window` sets it, where it sets `suffixes_text`, to
     `self.settings.external_programs.iter().map(|p| ProfileTexts::from_profile(&p.profile)).collect()`;
     `close_key_page` clears it, where it clears `suffixes_text`.
  2. **`draw_settings_window`** takes a copy at its start, `let mut profile_texts =
     self.profile_texts.clone();` (as `suffixes`). The local is used through the whole function
     (drawing, point 4, point 5) and written back **only in the final `else` branch**, beside
     `self.settings_window = Some(chosen);` (`self.profile_texts = profile_texts;`); Save and
     Cancel clear it through `close_key_page`. It is **not** written back where
     `self.suffixes_text = suffixes;` is: the row moves, "Add…" and Save come after that line and
     change or read the local.
  3. **The rows** (the `SettingsPage::ExternalPrograms` arm, about line 2677). Inside each row's
     `ui.push_id(index, …)`, after the path label, when `profile_texts.get_mut(index)` is
     `Some(texts)` (otherwise nothing more is drawn for the row; no indexing):
     - a `settings_grid("program-profile")` with two rows: a label
       `let label = ui.add(egui::Label::new(settings_text(SettingsText::EditFileRule)));` and the
       field
       `with_field_border(ui, |ui| ui.text_edit_singleline(&mut texts.edit_file))`
       `.labelled_by(label.id)`, then the same for `ExportRule` and `texts.export` (as the
       companion field on the page General is drawn, `draw_general_settings`);
     - under the grid, for each field whose `ProfileTexts::check` is `Err(e)`, one line
       `ui.colored_label(ui.visuals().error_fg_color, pattern_error_text(e))`, the edit file's
       first; nothing for a field that is empty or good;
     - a button `settings_text(SettingsText::UseDxoProfile)`; a click sets
       `*texts = ProfileTexts::dxo_photolab()` (over what the fields held, P-Q17);
     - when `texts.is_dxo_photolab()`, `draw_settings_note(ui, SettingsText::DxoSyncNote)`.
     Each row after the first starts with `ui.add_space(PANEL_ROW_SPACING)`, so the rows stand
     apart. After "Add…": `ui.add_space(PANEL_ROW_SPACING)` and
     `draw_settings_note(ui, SettingsText::ProfileNote)`, also while the list is empty.
  4. **Moving and removing rows.** A new free function, doc comment naming T412:
     `fn move_program_rows(programs: &mut Vec<ExternalProgram>, texts: &mut Vec<ProfileTexts>,
     move_up: Option<usize>, remove: Option<usize>)`, which does today's swap (`move_up`) and
     remove (`remove`) on `programs`, with today's checks, and the same on `texts` when `texts`
     had the same length as `programs` at the call. Whenever the two lengths differ at the end of
     the call (whether or not anything moved), `texts` is set to one
     `ProfileTexts::from_profile` per program, so the rows never get another row's fields. It replaces the two `if let` blocks after the window (about lines
     2830–2841). "Add…" pushes `ProfileTexts::default()` onto `profile_texts` when it pushes the
     program.
  5. **Save** (the bottom panel, about line 2602): `let patterns_ok =
     profile_texts.iter().all(|texts| texts.profile().is_ok());` before the panel; Save is
     `ui.add_enabled(patterns_ok, egui::Button::new(settings_text(SettingsText::Save)))`
     `.on_disabled_hover_text(settings_text(SettingsText::PatternInvalid))`, on every page
     (P-Q16). The bottom panel is drawn before the page, so `patterns_ok` is of the frame's
     start: after the window, when the same test over `profile_texts` gives another value,
     `ctx.request_repaint()` is called, so Save greys or comes back at once. The condition of the `if save` branch becomes
     `save && apply_profile_texts(&mut chosen.external_programs, &profile_texts).is_ok()`, so
     the profiles are put into the programs before today's steps, which stay unchanged
     (`tidied_programs`, the companion suffixes, `add_profile_suffixes`, …; the profile's suffix
     is added on Save, P-Q19); a bad text (a second guard, the greyed button already stops it)
     falls through to the `else` branch, which keeps the window open. Cancel is unchanged and
     drops the texts with the window.
  6. Imports: `ProfileTexts`, `apply_profile_texts` and `pattern_error_text` added to the
     `use pw_loupe::{…}` lists.
- **Tests to add** (`main.rs` tests): `move_program_rows` with three programs and their texts:
  `move_up = Some(2)` swaps the last two in both lists; `move_up = Some(0)` changes nothing;
  `remove = Some(1)` removes the middle one from both; an index past the end changes nothing;
  with `texts` shorter than `programs`, after a remove the texts are one per program and each
  is `from_profile` of its program; with equal lengths and nothing to do, nothing changes.
  The tests import what they need themselves (`use super::move_program_rows`,
  `pw_loupe::dxo_photolab_profile`; not in the main import list, where it would be unused), and
  build `ExternalProgram { name, path: PathBuf::from(…), profile }` with no real user folder. The
  drawing is checked by the owner's hand check.
  `docs/test-inventory.md`: the `pw-loupe` row and the total.
- **Not in this task:** matching, marks, the age rule (P3); the preview switch and exports under
  their original (P4). No change to `settings.rs`, `editor_profile.rs`, `shell_text.rs` or the
  `settings.txt` format. No text in drawing code (T411 made them all).
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. Existing tests are not changed.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
- **The owner's hand check (P2, after T412 is Done):** Settings ▸ External Programs: each program
  has Edit File and Export; DxO PhotoLab's row shows `{file}.dop` and `{base}_DxO.jpg` (from P1's
  hand check) and the note about "Synchronize metadata with XMP sidecar files". Typing
  `{name}.dop` shows the reason under the field and greys Save (tooltip on Save, also from the
  page General); emptying the field makes Save work again. On another program, Use DxO PhotoLab
  Profile fills both fields; Cancel, then open Settings again: the fields are as before. Fill it
  in, Save: `settings.txt` has the program's line with the two rules, and Companion File
  Suffixes on General shows `dop`. Export `Exports/{base}.jpg`, Save, open again: shown as
  `Exports\{base}.jpg`. Move Up and Remove carry the fields with their program. Both fields
  emptied and saved: the line has two fields again.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P2, second of T411 → T412). Waits for T411 |
| 2026-12-03 | Blocked | Cold read: the texts were written back to the app before the row moves and Save used them (would not compile, or would give rows the wrong fields); now written back only in the final `else` branch. `move_program_rows`' rebuild rule made exact; a repaint when Save's greying changes; the label's `let label`; the tests' imports named. Sonnet kept after the fix: one file, places and functions named, no gap left (the README's rule). No chain review: the chain is a pure layer and its drawing, nothing runs in time or across workers. Waits for T411 |
| 2026-12-03 | Open | T411 Done; `ProfileTexts` (`from_profile`, `dxo_photolab`, `check`, `profile`, `is_dxo_photolab`), `apply_profile_texts`, `pattern_error_text` and the six `SettingsText` variants are as this task uses them, all exported from `lib.rs` |
| 2026-12-03 | Ready for review | Implemented the profile fields, validation, preset and Save handling in Settings. The new row-alignment test passed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 6c4d47bf89f95d03a5da25a44a1a360d339d45e7<br>Tested state: files a68b3e399f28f024fb65d743760af46cc33574cef6d6d250142e488978375f53<br>Tested state at end:<br>Tested state: HEAD 6c4d47bf89f95d03a5da25a44a1a360d339d45e7<br>Tested state: files a68b3e399f28f024fb65d743760af46cc33574cef6d6d250142e488978375f53<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-03 | Done | Reviewed: points 1–6 and every listed test are there (one test with the six cases); the texts are written back only in the final `else` branch; Save is greyed on every page with the tooltip, a repaint when its state changes, and `apply_profile_texts` guards the `if save` branch; no text in drawing code, no panic paths outside tests. `move_program_rows` rebuilds the texts when the lengths differed at the call, not at the end: the stricter reading, which the task's own test (shorter texts, then a remove, giving equal lengths) needs. The reviewer's `.\tools\check.ps1` all OK: 3319 passed, 0 failed, 122 ignored; no clippy warning (only the incremental cache's hard-link note); `Mode: ordinary`, `PW_TESTDATA: set`, same `Tested state` as above, unchanged during the run. CHANGELOG line added under Added. Leftovers: none; the plan's P2 row awaits the owner's hand check |
