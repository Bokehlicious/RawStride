# T641. A close button at the right end of the preview's title line — Done

- **Why:** issue 20, the last comment (2026-12-21): in the preview the user looked for an "×" at
  the right end of the title line to leave it with the mouse. Today the preview is left only with
  the keys Escape, G and Enter (ADR 0017 §2.2, the table "Close the preview"). The preview has no
  menu bar (U3-Q1, T111), a double click zooms, and the right-click menu has no item that closes
  it, so a user who works with the mouse has no visible way back to the contact sheet.
- **Crates:** `rawstride` (the shell). **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/loupe_text.rs`, `crates/rawstride/src/lib.rs` (only the new text
  function(s) added to the existing `pub use loupe_text::{…}` list, as T633 did),
  `docs/test-inventory.md`.
- **Looks like:** the small "×" button that hides the update notice in the main window's status
  bar (`draw_status_bar`, `main.rs`): the same kind of button, at the right end of the preview's
  title line, which is drawn by the same function (`draw_preview`).
- **What the user notices:** in the preview, an "×" at the right end of the title line. Its hover
  text says that it closes the preview and names the key. A click does what G does: the preview
  closes, the contact sheet shows with the same image current and scrolled into view, and an open
  compare closes with the preview. Nothing changes in the contact sheet, the map or the main
  window's status bar.
- **What:**
  1. The preview's title line gets the button at the window's right edge, not straight after the
     status text (the line is laid out left to right and wraps today). Only the preview's title
     line gets it, not the main window's status bar, which is drawn by the same function. A click
     closes the preview the same way G does, through the same code (the command G's menu item
     runs), so that everything G does on leaving the preview (the compare, the current image, the
     scroll) happens just the same.
  2. While a dialog holds the program, the button is disabled, like the line's other buttons.
  3. The hover text is one whole sentence from a function in `loupe_text.rs` (rule 13): with the key
     the key map gives the Preview action when it has one, without a key when it has none (as
     `mode_label_with_key` does). The button's "×" is also given by a function in `loupe_text.rs`,
     not a literal in the drawing code.
  4. In a narrow window the button keeps its place at the right edge of the line's first row; the
     rest of the line wraps in the width left of it, so the button never covers the other
     controls or the status text.
- **Tests to add:** through the drawing and a click, not the inner function:
  - in the preview, the title line drawn in a frame has the button; a click on it leaves the
    preview with the same image current, as G does;
  - the button sits at the right edge of the title line, also in a narrow window, and does not
    overlap the other controls;
  - with a compare open, a click closes the preview and the compare (the compare closes in the
    frame after the click, so the test runs a whole frame of the program after it, not only the
    drawing of the preview);
  - with a dialog open, the button is drawn disabled (checked on the drawn control, since the
    command does nothing while a dialog is open anyway) and a click leaves the preview open;
  - the contact sheet's status bar has no such button;
  - the new text function(s) have unit tests next to the other texts in `loupe_text.rs`, with and
    without a key.
- **Not in this task:** a change to Escape, G or Enter; a close item in the right-click menu; the
  map or any other window; `CHANGELOG.md` and the reply to the issue (the reviewer).
- **What must never happen to the user's files:** nothing is written; this only leaves a view.
- **Rules:** `docs/tasks/README.md` rules 13 and 14; `AGENTS.md` §3.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-21 | Open | Added |
| 2026-12-21 | Open | Cold read: doable with the named files; nothing harms the user's files. Fixed: the button sits at the window's right edge (the line is `horizontal_wrapped`, so "added last" would land after the status text) and the rest wraps left of it; only the preview's title line, since the main window's status bar uses the same function; the compare closes in the next frame (`follow_compare`), so its test runs a whole frame; the dialog test checks the drawn disabled state, since `run_command` already does nothing while a dialog is open |
| 2026-12-21 | Ready for review | Done: `loupe_text.rs` gains `close_preview_label` ("×") and `close_preview_hover` ("Close the preview (G)." / "Close the preview."), exported from `lib.rs`; `draw_preview` lays the title line out right to left, the button (`draw_close_preview_button`, a small button as the update notice's "×", centred in a row of the line's height) first at the right edge, the status bar in the width left of it; a click pushes `Command::ToggleView`, as G. Six tests (one unit test, five drawing tests in `main.rs`, `reload_folder::close_preview_button`, whose frame takes `App::ui`'s steps for T641, the dialog's own window left undrawn). `.\tools\check.ps1` all OK, 4996 passed, 161 ignored, 0 failed; `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 94b9f22c3854fdcb645679b082331ae505bbf632`; `Tested state: files 9c00ad99caee524f0f1fd7136f54269fcb4eec2a0bc21a0a0393507cbf4075b4`; `Tested state: unchanged during the run` |
| 2026-12-21 | Done | Review: as the task says; the button sits in a right-to-left layout with the status bar in the width left of it, a click pushes `Command::ToggleView` as G, disabled while a dialog is open. `lib.rs` changed only in the `pub use loupe_text` list (rustfmt rewrapped it). The tests use a copy of `App::ui`'s steps, as the T627 tests do; `follow_compare` runs in it through `draw`. The reviewer's `check.ps1` all OK (4996 passed, 161 ignored, 0 failed), clippy without warnings. Leftovers: none. Change log: an Added line. The reply to issue 20 waits for the owner |
| 2026-12-21 | Done | Hand-checked by the owner 2026-12-21: OK. The reply to issue 20 is posted |
