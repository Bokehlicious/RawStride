# T633. The RAW/JPEG control is off while the shown image is a JPEG or TIFF file — Open

- **Why:** issue 20, last comment: with a JPEG in the preview the status bar shows "Mode: RAW (R)",
  and pressing it does nothing, although it should not be there for a file with no RAW. This is by
  design underneath: the display mode (G4, ADR 0008) is global and a plain JPEG or TIFF file is
  always shown as itself (`is_shown_as_itself` in `crates/rawstride-viewcore/src/state.rs`,
  ADR 0015 §4.2). But the control looks like it works, and the user cannot tell why not. The mode
  still has to be switchable for the next RAW file, so the control is not removed; it is switched
  off while it cannot change what is on the screen.
- **Crates:** `rawstride` (the shell). **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/loupe_text.rs`, `docs/test-inventory.md`. `rawstride-viewcore` is not
  changed: `is_shown_as_itself` is already public and the shell already calls it.
- **Looks like:** the status bar's own buttons, drawn in `draw_status_bar` (`main.rs`), as the
  exposure buttons are switched off when their command is not enabled.
- **What the user notices:** with a JPEG or TIFF file as the current image, the RAW/JPEG button in
  the status bar is greyed out and cannot be clicked; its hover text says that the mode applies to
  RAW files only. The R key and the menu item "RAW ↔ JPEG" do nothing then either, as the button.
  With a RAW file as the current image everything works as today. Stepping from a JPEG to a RAW
  file (or back) turns the button on (or off) at once, and the mode set earlier is unchanged by
  the JPEG in between.
- **What:**
  1. The RAW/JPEG control is enabled only when the current image is not shown as itself. The
     button, the key and the menu item follow the same rule, decided in one place (the menu item
     and the button through `command_enabled`). The R key does not go through `command_enabled`
     today (`key_map_action`, `A::RawJpeg`, goes straight to the action), so it gets the same
     check from the same place. The current file is taken from the active tab's current file, not
     from the path of the last drawn preview (it lags one frame after a step), and not from
     `frame.source` (a RAW file in JPEG mode also has `Source::Jpeg`).
  2. While it is off, the button still shows the mode label as today (the mode is still the
     user's), drawn as a disabled button, with a hover text for the disabled state (rule 13: a
     whole sentence from a function in `loupe_text.rs`). `StatusBar` gets the field(s) this
     needs, and the disabled button shows its hover text as the exposure buttons do.
  3. With no image shown (an empty folder, a folder with no listed file) the control behaves as
     today.
  4. Where the control is not drawn today (the contact sheet), nothing is added. It is drawn in
     the loupe and in the preview's title bar; both follow point 1. Pressing R on a JPEG shows no
     message.
- **Tests to add:** through the key, the menu and the drawing, not the inner function:
  - with a JPEG as the current image, R does not change the mode, the menu item "RAW ↔ JPEG" is
    disabled, and the status bar's mode button is drawn disabled;
  - the same for a TIFF file;
  - with a RAW file as the current image (a test file the neighbouring tests already use that
    does not need `PW_TESTDATA`, else an ignored test like them), R changes the mode and the
    button is enabled;
  - stepping JPEG → RAW → JPEG turns the button off, on, off, and a mode set to JPEG before the
    first JPEG is still JPEG after;
  - the new hover text function has a unit test next to the other texts in `loupe_text.rs`.
- **Not in this task:** hiding the control; any change to how a JPEG, a TIFF or the mode is
  loaded or cached; a RAW + JPEG pair (the RAW file is the listed one and keeps the control on);
  `known-limits.md` and the issue's reply (the reviewer); the pointer problem in the same issue.
- **What must never happen to the user's files:** nothing is written; this is display only.
- **Rules:** `docs/tasks/README.md` rules 13 and 14 (the text and the style of the status bar);
  `AGENTS.md` §3.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added |
| 2026-12-20 | Open | Cold read: doable with the named files. Fixed: the R key bypasses `command_enabled` (own check, same place); the current file comes from the tab, not `last_preview_path` or `frame.source`; `StatusBar` needs a disabled flag and hover text; `rawstride-viewcore` files dropped; both places the button is drawn named. Tests can use fake `.dng`/`.jpg` names as the neighbouring tests do |
