# T554. Thin progress bars in the Tasks area — Open

- **Why:** ADR 0017 U5-Q8 (owner, 2026-12-13): the progress bars in the Tasks area under the
  library are as tall as a button (egui's default, `interact_size.y`) and look far too thick in the
  narrow column. They become thin, 6 points.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one file of code, two calls and a constant, everything named.
- **Looks like:** the Tasks area's own progress bars as today (`draw_tasks`, `draw_import_row`),
  only lower; still `egui::ProgressBar`, with its default colours and rounded ends.
- **What:** (find functions by name; line numbers move)
  1. **A constant** beside `TASKS_ERRORS_MIN_HEIGHT` in `main.rs`:
     `TASKS_PROGRESS_HEIGHT: f32 = 6.0`, with a doc comment: the height of the Tasks area's progress
     bars, in points (ADR 0017 U5-Q8).
  2. **`draw_tasks`:** the catalog's bar (`egui::ProgressBar::new(progress.done as f32 / …)`) gets
     `.desired_height(TASKS_PROGRESS_HEIGHT)`.
  3. **`draw_import_row`:** the import's bar (`egui::ProgressBar::new(row.fraction())`) gets
     `.desired_height(TASKS_PROGRESS_HEIGHT)`.
  4. Nothing else changes: the bars keep their width, fraction, colours and place, and no text is
     added to them.
- **Tests to add:** one test that needs no test files, directly in the module
  `tests::reload_folder::catalog_window` (not in its Windows-only `connected` module, and without
  `Window`), with `Tasks` and `TASKS_PROGRESS_HEIGHT` added to its `use crate::{…}`: a
  `Tasks::new()` with `import_started(1, "E:\\", "D:\\Pictures")` (the row is running, so it has
  its bar) is drawn once with `draw_tasks` (`ShellSettings` with
  `library_tasks: ColumnState::Open`, no pending writes, no catalog progress) in a fresh, unstyled
  `egui::Context::default()` through `ctx.run_ui`, and `textures_delta` is cleared as `task_frame`
  does. Inside the closure, `ui.visuals().extreme_bg_color` is kept. Among the output's shapes, the
  bar's background is the filled `RectShape` whose fill is that colour, whose corner radius is not
  zero (the Tasks band's own background, drawn by `draw_library_band`, can have the same fill but
  square corners) and whose width is greater than its height; exactly one such shape is found, and
  its height equals `TASKS_PROGRESS_HEIGHT` within 0.01. The catalog's bar uses the same constant;
  it needs test files to appear and gets no test of its own.
- **Not in this task:** the import dialog's bar (`ImportDialogState::Copying` and `::Ejecting`),
  which holds its text inside and keeps its height; any other bar or the Tasks area's texts.
- **Rules:** `AGENTS.md`; `README.md`. No existing test should need to change; if one does, stop
  and explain.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (the owner: the bar under a running task is far too thick). Waits for its cold read |
| 2026-12-13 | Open | Cold read: doable with the named files; the bars are reached through the Tasks band under the library during an import and while the catalog index runs. Changed: the test's place (`catalog_window` itself, as the Tasks tests in `connected` are Windows-only and need test files) and its imports; the colour read with `ui.visuals()` inside the closure (`Context` has no `visuals()`); a non-zero corner radius added to the shape filter, since the Tasks band's background can have the same fill; the context kept unstyled |
