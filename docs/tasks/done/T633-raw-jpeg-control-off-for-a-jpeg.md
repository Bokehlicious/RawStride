# T633. The RAW/JPEG control is off while the shown image is a JPEG or TIFF file — Done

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
| 2026-12-20 | Ready for review | The current file controls R, the menu and the mode button. Added three tests and updated the inventory. With owner approval, the two existing menu tests use RAW paths and keep their assertions. Ordinary check all OK, 4912 passed, 161 ignored, 0 failed. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7ae23f3cc2c042121d749fc78f7b79fc89fdd1dd<br>Tested state: files 039f42c1427502870e8a8a04f92ac11a046f08ca94c1f9399e1fe39582ddd25a<br>Tested state at end:<br>Tested state: HEAD 7ae23f3cc2c042121d749fc78f7b79fc89fdd1dd<br>Tested state: files 039f42c1427502870e8a8a04f92ac11a046f08ca94c1f9399e1fe39582ddd25a<br>Tested state: unchanged during the run |
| 2026-12-20 | Open | Review: sent back. The reviewer's `check.ps1` all OK (4912 passed, 161 ignored, 0 failed; clippy clean). The owner confirmed the approval of the two existing tests now using RAW paths (`image_context_view_toggles_raw_jpeg_mode` and the short-window/compare test). Left: (1) the new test in `loupe_text.rs` stands between the doc comment of `the_mode_texts_show_the_maps_key` and that test; move it so the comment stays with its test. (2) The hover text is an associated function in `impl crate::shell::Command`; make it a free function like `mode_label` and `exposure_button_hover`, and give `StatusBar::mode_disabled_hover` a doc comment like the other fields. (3) The tests call `command_enabled` and `draw_mode_button` directly; as **Tests to add** says, check the menu item "RAW ↔ JPEG" disabled through the menu, and the mode button disabled in the status bar drawn in a frame (as the test that calls `draw_status_bar` does), with its hover text shown while disabled |
| 2026-12-20 | Open | The owner approved one file outside the list for point (2): `crates/rawstride/src/lib.rs`, only the new free function added to the existing `pub use loupe_text::{…}` list, nothing else in that file |
| 2026-12-20 | Ready for review | Restored the test comment, documented the status field and exported the free hover text function. Tests inspect the painted View menu and status bar and hover over the disabled button. Ordinary check all OK, 4912 passed, 161 ignored, 0 failed. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 7ae23f3cc2c042121d749fc78f7b79fc89fdd1dd<br>Tested state: files 05b7f0c1b7ba8d23f114db90d5525eeda48eb04d2c840ca9e5612f115265d33c<br>Tested state at end:<br>Tested state: HEAD 7ae23f3cc2c042121d749fc78f7b79fc89fdd1dd<br>Tested state: files 05b7f0c1b7ba8d23f114db90d5525eeda48eb04d2c840ca9e5612f115265d33c<br>Tested state: unchanged during the run |
| 2026-12-20 | Done | Review: the three points sent back are fixed: the doc comment is back with its test, the hover text is a free function in `loupe_text.rs` exported through `lib.rs` (only that name, as approved), `StatusBar::mode_disabled_hover` is documented, and the tests now check the painted View menu item and the status bar button, with the tooltip over the disabled button. The reviewer's `check.ps1` all OK (4912 passed, 161 ignored, 0 failed), clippy without warnings. Files outside the list: `lib.rs`, approved by the owner. Leftovers: none; the pointer problem of issue 20 is already in `known-limits.md` under "The window and full screen". Change log: a Fixed line. The reply to issue 20 waits for the owner |
