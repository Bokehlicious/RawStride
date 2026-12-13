# T560. The import window's template fields are wider — Done

- **Why:** the owner's folder template (`{year}_{month}/{year}_{month}_{day} {job}`) does not fit in
  the Folder Template field (owner, 2026-12-13). No new template variables are needed.
- **Crates:** `rawstride` **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`
- **Model:** Sonnet — one layer, one function, the test named, no design choice left.
- **Looks like:** the same fields as now: a single-line `egui::TextEdit` inside
  `with_field_border`, in `draw_import_dialog`.
- **What:**
  1. A constant beside `draw_import_dialog`'s code for the width of the two template fields:
     480.0 points.
  2. The Folder Template and File Name Template fields of `draw_import_dialog` are
     `egui::TextEdit::singleline(..).min_size(egui::vec2(<the constant>, 0.0))`, added with
     `ui.add`, each still inside `with_field_border`. Use `min_size`, not `desired_width`: egui caps
     `desired_width` at the width available, and only `min_size` makes the window grow to the field.
  3. A fixed minimum width, never `f32::INFINITY`. That a field is cut off on a screen narrower than
     the window is accepted.
- **Tests to add:** one test in `main.rs`'s `mod tests::reload_folder`, beside its helpers:
  1. Build the program with `contact_sheet`.
  2. Set `loupe.import_dialog = Some(ImportDialog::new(ImportForm { folder, name, job,
     ..Default::default() }))` with three different short texts.
  3. Set `animation_time = 0.0` with `ctx.all_styles_mut`.
  4. Run three frames of `ctx.run_ui` with a 900 × 650 `screen_rect`, each calling
     `loupe.draw_import_dialog(ui.ctx())`.
  5. In the last frame's shapes, a field's frame is the smallest `Shape::Rect` with the stroke colour
     `palette(Theme::Dark).field_border` that contains the position of that field's text.
  6. Assert that the Folder Template and File Name Template frames are at least 479.5 wide and the
     Job frame is narrower than 480.
- **Not in this task:** the Source, Destination, Backup and Job fields; new template variables; any
  text; the settings.
- **Rules:** `AGENTS.md` §3; `docs/tasks/README.md` rules 2, 5, 8 and 12. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Open | Added. Cold read: `desired_width` cannot widen the window, so `min_size`; the test's setup and how it finds a field's frame written out. |
| 2026-12-13 | Ready for review | Folder Template and File Name Template use a fixed 480-point minimum width; the reload-folder UI test verifies both frames widen while Job stays narrower. Mode: ordinary; PW_TESTDATA: set; Tested state at start: HEAD 8297cf9b9eff66db0d2cb6ba219d92ebd55d03ab; Tested state: files d8fd8e40ec3f6acdac0012293f167d7a3ad00fa5be4f1c2f01966b42a97260c0; Tested state: unchanged during the run. |
| 2026-12-13 | Done | Review: the diff follows the task's points (a 480-point constant beside `draw_import_dialog`, `min_size` on both template fields inside `with_field_border`); the test does the six steps; only the named files changed. Reviewer's `.\tools\check.ps1` all OK (4361 passed, 142 ignored, no warnings; same Tested state as the agent's run). No leftovers. Change log: one line under Changed. T561 set Open. |
