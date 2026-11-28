# T360. ADR 0017 U16: the Settings window in cards, two columns and a page menu — Done

- **Why:** ADR 0017 §6.6, U16-Q1–U16-Q5 (approved by the owner 2026-11-28, raised at ADR 0027
  W7's hand check). The Settings window has become hard to read: five pages in a row of tabs that
  wraps, and the page Preview holds five sections, each only a heading over its controls, with
  sliders whose label sits to their right. This task gives each section a card, puts the controls
  in two columns, replaces the tabs with a page menu on the left and splits the page Preview in
  two. Nothing in `settings.txt` changes. Step U16's only task; the fonts (U16-Q6) are a task of
  their own after it.
- **What the reviewer checked (2026-11-28):**
  - `crates/pw-loupe/src/shell.rs`: `SettingsPage` and `SettingsPage::ALL` (about line 48, five
    pages); `SETTINGS_WINDOW_MIN` (440 × 320), `SETTINGS_WINDOW_DEFAULT` (640 × 560),
    `SETTINGS_WINDOW_MARGIN` and `settings_window_size` (about line 214); `Palette` and
    `palette` (about line 344); `text_pairs` and `non_text_pairs` (about line 565), which the
    contrast tests walk.
  - `crates/pw-loupe/src/main.rs`: the Settings window (about line 2300): the tabs drawn with
    `ui.horizontal_wrapped` and `selectable_label`, the bottom panel with Restore Defaults, Save and
    Cancel, the scroll area per page and its id (about line 2355), the pages' contents (about
    line 2388); `restore_preview` (about line 2545), which today restores every Preview field;
    `draw_sharpening_section`, `draw_shadows_section`, `draw_exposure_section`,
    `draw_marks_section`, `draw_histogram_section`, `draw_mark_colour` (about line 11360–11540).
  - `crates/pw-loupe/src/shell_text.rs`: `SettingsText::Page` (about line 391) and its tests
    (about lines 1449 and 1481).
  - `docs/glossary.md`: the rows of Marks (about line 268) and of the histogram scale (about line
    309), which say "Settings ▸ Preview ▸ …".
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/shell_text.rs`,
  `crates/pw-loupe/src/lib.rs` (only the four new functions added to the `pub use shell::{…}`
  list, about line 174, since `shell` is private and `main.rs` imports through `pw_loupe::`),
  `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — `main.rs`'s Settings window drawing across every page, six files.
- **What:**
  1. **A new page** (U16-Q4): `SettingsPage::MarksAndHistogram` after `Preview`;
     `SettingsPage::ALL` gets six pages in this order: General, External Programs, Metadata
     Window, Keyboard Shortcuts, Preview, Marks and Histogram. Its text (rule 13):
     `SettingsText::Page(SettingsPage::MarksAndHistogram)` → **"Marks and Histogram"**. The page
     Preview keeps Sharpening, Shadows and Exposure; the new page gets Marks and Histogram, in
     that order. Its scroll area gets its own id (`"settings-marks-and-histogram"`). The doc
     comments of `SettingsPage` and `Preview` are brought up to date.
  2. **Restore Defaults per page** (U16-Q4): two public functions in `shell.rs`,
     `restore_preview_defaults(shell: &mut ShellSettings)` (sharpening, shadows amount, auto
     exposure at start) and `restore_marks_defaults(shell: &mut ShellSettings)` (levels, focus
     threshold, mark colours, histogram scale), each field set from `ShellSettings::default()`
     (the same values as today's `restore_preview`, `settings.rs` about line 361).
     The page Preview's button calls the first, the new page's the second (a second flag beside
     `restore_preview`, and a sixth arm in the bottom panel's match); both pages show the button. Like every change in the window, kept only by Save.
  3. **The page menu** (U16-Q3): the row of tabs goes. After the bottom panel (so the buttons keep
     the window's whole width), an `egui::Panel::left("settings-pages")`, not resizable, with
     `frame(egui::Frame::NONE.inner_margin(egui::Margin { right: 8, ..Default::default() }))` and
     its own separator line (the panel's default; no second separator), lists the six pages top
     to bottom, each a `selectable_label` as wide as the menu, the chosen page selected. Its
     `exact_size` is `settings_menu_width(…) + 8.0` (the margin), where the pure function
     `settings_menu_width(name_widths: &[f32], padding: f32) -> f32` in `shell.rs` gives the
     largest width plus twice the padding (no widths give twice the padding), with
     `padding = ui.spacing().button_padding.x` and the widths measured from the page names'
     galleys, so no name wraps. The pages are reached with the pointer and with
     Tab, as the tabs today.
  4. **The window's size** (U16-Q3): `SETTINGS_WINDOW_DEFAULT` becomes **740 × 560** (under
     760, so the const check at `shell.rs` about line 1831, default width below two template
     columns, still holds) and `SETTINGS_WINDOW_MIN` **600 × 360**. `settings_window_size` is
     unchanged (it still fits a small program window first). The page Keyboard Shortcuts gets the
     menu's width less room; its columns follow `ui.available_width()` as today, so a saved
     action-column width may be clamped (accepted).
  5. **Cards** (U16-Q1): a public function in `shell.rs`, `settings_card(palette: &Palette) ->
     egui::Frame`: fill `palette.card`, a 1-point stroke in `palette.border`, corner radius 4,
     inner margin 10. `Palette` gains **`card`**: `grey(0x2e)` in the dark theme, `grey(0xfa)` in
     the light (cold read: text 10.9 and 16.0, weak text 5.7 and 6.6, accent 4.2 and 5.7, border
     3.08 and 3.31; all pass). The cards take the palette of the applied theme
     (`self.settings.shell.theme`), not the window's unsaved choice. `text_pairs` gains "text on a card" and "weak text on a card", `non_text_pairs`
     "accent on a card" and "border on a card", so the existing contrast tests hold the new
     colour to WCAG AA and to the non-text contrast. In `main.rs` one function draws a section:
     `draw_settings_card(ui, heading: Option<&str>, add: impl FnOnce(&mut egui::Ui))`, the frame
     at the page's full width (`ui.set_min_width(ui.available_width())` inside it), the heading (as today's `ui.heading`) inside it when given, and an
     8-point gap after it. Every section of General, Preview and Marks and Histogram is one card;
     General's content is one card without a heading. External Programs and Metadata Window are
     each one card without a heading. **Keyboard Shortcuts is unchanged** (no card).
  6. **Two columns** (U16-Q2): inside a card the controls are in an `egui::Grid` with two
     columns (`num_columns(2)`, spacing 12 × 6 points, a grid id per section): the label left (a plain `egui::Label` without `.wrap()`, so the
     column takes the longest label), the control right, each control `labelled_by` its label;
     the columns line up within a card, not across cards, and sliders keep egui's width. A slider keeps its value field and its
     suffix but loses `.text(…)`; that text becomes the label in the left column. A check box is
     not in the grid (its text is its label): Create IIM (General) and Auto exposure at start
     (Exposure) stay full width. A note that wraps stays full width in small text: a section's
     note above its grid (Sharpening, Shadows, Exposure, Marks), and a note that belongs to one
     control (Create IIM's, the companion suffixes', the focus threshold's, the histogram's) right
     after the grid. In General the grid holds Encoding, Theme and Companion suffixes. In Marks it
     holds Clipping level, Deep shadows, Focus threshold and the three colours (`draw_mark_colour`
     draws its label and box as one grid row). In Histogram it holds Scale, its two radio buttons
     side by side in the right column.
  7. **Glossary:** a row (or the Settings row) gets the page name "Marks and Histogram". Every
     "Settings ▸ Preview ▸ Marks" or "▸ Histogram" (about lines 266, 267, 268 and 309) says
     "Settings ▸ Marks and Histogram ▸ …"; the Preview row (about line 293) no longer calls it "the
     fifth page" and says Restore Defaults resets its three sections; the Restore Defaults row
     (about line 286) names both pages. Named in the report.
- **Tests to add:** `shell.rs`: `SettingsPage::ALL` has the six pages in the order of point 1;
  `restore_preview_defaults` sets only its three fields and `restore_marks_defaults` only its
  four (each from a `ShellSettings` whose seven fields are all changed); `settings_menu_width` (several
  widths, one width, none); `settings_window_size` with the new constants (a large, a small and a
  tiny program window); `settings_card` uses `card`, `border`, radius 4 and margin 10; the new
  pairs are in `text_pairs` and `non_text_pairs` for both themes. `shell_text.rs`: the new page's
  name. **Existing tests** (an exception to rule 5 named by this task, and only these): the test of
  `SettingsPage::ALL`'s texts (`shell_text.rs` about line 1441) gets the new page; the five
  window-size tests (`shell.rs` about lines 1539–1584) get new inputs and expected values that
  test the same cases (a large program window, a mid-sized one showing the margin, exactly the
  minimum, just above it, smaller than the minimum) at the new sizes; and
  `backgrounds_and_text_are_neutral_greys` (`shell.rs` about line 1443) also checks `card`. The look is the
  owner's hand check.
- **Not in this task:** the fonts (U16-Q6, a task of its own after this one); the library's look
  (U17, T361); any change to what a setting does or how it is saved; the page Keyboard Shortcuts'
  table.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-28 | Blocked | Added after U16-Q1–U16-Q5 (owner, 2026-11-28); waits for its cold read |
| 2026-11-28 | Open | Cold read: the default width 760 broke the const check that it stays below two template columns (760), so 740 × 560 (ADR 0017 U16-Q3 notes it); `lib.rs` added for the re-exports; the five window-size tests get new inputs, and the neutral-grey test checks `card` (named exceptions to rule 5); restore functions from `ShellSettings::default()`; the menu panel's frame, margin, separator and `exact_size` named; grid labels without `.wrap()`; cards full width, from the applied theme; the narrower Keyboard Shortcuts page accepted; the glossary rows 266, 267, 286 and 293 added. Contrast of `card` computed: all pairs pass (dark border 3.08) |
| 2026-11-28 | Ready for review | Implemented the six-page menu, Settings cards and grids, and page-specific Restore Defaults. The Windows check was all OK with 3002 passed and 116 ignored by default. The visual hand check awaits the owner. |
| 2026-11-28 | Done | Review (reviewer): all seven points and the named tests done; `check.ps1` all OK (3002 passed, 0 failed, 116 ignored; clippy clean, the only warnings are cargo's incremental-cache hard-link notices). Read differently from the text, left for the hand check: the 8-point gap sits under a card's heading and cards are `PANEL_ROW_SPACING` (6) apart; General's order is the grid, then Create IIM last; External Programs' rows use `horizontal_wrapped` (not named); the window's doc comment was shortened. No extra code review needed (one crate, seven files). No new owner decision. CHANGELOG: one Changed line, and the three unreleased W7 lines now say Settings → Marks and Histogram. Leftovers: the three look points are in the U16 row of `plans/adr-0018-0025-steps.md` for the hand check; the fonts task (U16-Q6) is still to be written. T361 stays Blocked until this hand check (its own text) |
| 2026-11-28 | Hand-checked | The owner's hand check: approved with no change, the three look points of the Done row included (the gap between cards, Create IIM last on General, External Programs' rows that wrap) |
