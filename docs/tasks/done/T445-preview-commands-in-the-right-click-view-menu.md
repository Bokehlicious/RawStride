# T445. The preview's commands in the right-click menu's View, not in the menu bar — Done

- **Why:** the owner's decision of 2026-12-05 (ADR 0027 §4.6 "The preview's commands leave the
  menu bar", ADR 0019 §2.9, ADR 0017 §2.1). The menu bar is never drawn in the preview (ADR 0017
  U3-Q1), so the View menu's 20 items and three submenus that act only in the preview, and
  RAW ↔ JPEG in the Image menu, are always greyed there and make the View menu long. They move to
  the image's right-click menu in the preview, under View, where they act.
- **Crate:** `rawstride`. **Files:** `crates/rawstride/src/shell.rs`, `main.rs` and
  `shell_text.rs` (its tests), and one comment in `keymap.rs` (all under the same `src/`);
  `docs/glossary.md`; this task's status and
  log, and `docs/test-inventory.md` where README rule 12 applies.
- **Model:** Opus — a new kind of menu entry drawn in two places, about a dozen existing tests
  pointed at a new table, and drawing tests through the right-click menu.
- **What:**
  1. **The table of the preview's View** (`shell.rs`): add `pub const PREVIEW_VIEW_MENU:
     &[MenuEntry]` with these entries, in this order, each group set off by
     `MenuEntry::Separator`, each item with the key it has today in `MENUS`:
     - `Fit` (F), `ToggleZoom` (Z), `ZoomIn` (+), `ZoomOut` (−), `ToggleAnchor` (A);
     - `ClipHighlights` (J), `ClipShadows` (Shift+J), `FocusMarking` (E), `FocusPoint`
       (Shift+E), `SHOW_CROP_ITEM` (Shift+C);
     - `FineDetails` (D), `Sharpening` (U), `Shadows` (O), `Submenu(Exposure, EXPOSURE_ITEMS)`,
       `Submenu(WhiteBalance, WHITE_BALANCE_ITEMS)`, `Submenu(Channel, CHANNEL_ITEMS)`,
       `ResetAdjustments` (Backspace);
     - `Compare` (C), `HoldImage` (K), `SwapImages` (Shift+K), `AboveBelow` (V), `LockZoom` (L);
     - `ShowExport` (Shift+R), `ToggleMode` (R).

     No separator first or last. `PREVIEW_VIEW_ITEMS` goes away.
  2. **The menu bar** (`shell.rs` `MENUS`): the View menu loses every item from `Fit` through
     `ShowExport` (today lines about 1402–1424) and the three submenus; it begins `ToggleView` (G),
     a separator, Filter, Sort, a separator, Next Tab, … as today, with no two separators in a
     row. The Image menu loses `ToggleMode` and one of the two separators around it, so Rotate
     Left, Rotate Right, Adjust Capture Time are followed by one separator and the external
     programs. Nothing else in `MENUS` changes.
  3. **A new entry for the submenu** (`shell.rs` `MenuEntry`): replace `PreviewViewMenus` by
     `PreviewView`, "the submenu View of the preview's right-click menu, drawn from
     `PREVIEW_VIEW_MENU`". `IMAGE_CONTEXT_MENU` keeps it in the same place (after Templates and
     its separator, before Delete to Recycle Bin). `image_context_entries(true)` gives
     `…, Templates, Separator, PreviewView, Separator, DeleteToRecycleBin`;
     `image_context_entries(false)` gives `…, Templates, Separator, DeleteToRecycleBin`, as
     today. `IMAGE_CONTEXT_MENU` has no separator after the entry, so `image_context_entries`
     adds the one after `PreviewView` itself, in the preview only, as it does today. White Balance
     is no longer a top-level entry of the right-click menu.
  4. **`menu_items()`** (`shell.rs`): returns the menu bar's items as today, followed by the
     items of `PREVIEW_VIEW_MENU` with its submenus' items, so the key lookups (`main.rs` about
     line 5892, `keymap.rs`, `lib.rs`) still find every command. Update its doc comment to say so,
     and the comment in `keymap.rs` (about line 1187, "every item of `MENUS`"), the only change
     in that file. The `Command::acts_in` table does not change.
  5. **Drawing** (`main.rs`): `draw_menu_bar` draws nothing for `PreviewView`. `menu_entry`
     draws `PreviewView` as `ui.menu_button(submenu_text(SubmenuKind::View), …)` whose body calls
     `self.menu_entry` for each entry of `PREVIEW_VIEW_MENU`, so items, check marks, keys,
     greying and the White Balance presets are drawn as before. Update the doc comments of
     `menu_entry` (the White Balance remark) and `image_context_menu`.
  6. **Glossary** (`docs/glossary.md`): every row that says a preview-only command is in "the
     View menu" or "View ▸ …" says instead "the preview's right-click menu ▸ View" (for example
     Show Export, Show Clipped Highlights, Show Focus Marking, Show Focus Point, Show Crop, Show
     Fine Details, Compare, Hold Current Image, Lock Zoom and Position, Show Sharpening, Exposure,
     Camera Brightness, Show Shadows, Channel view, White balance, Reset Adjustments). Rows for
     Filter…, Buttons on Thumbnails, Edit Marks on Thumbnails and Show Exports as Own Images stay.
     Find them with `grep -n "View menu\|View ▸\|right-click menu" docs/glossary.md`; the row
     for Pick Gray ("White Balance ▸ Pick Gray in the right-click menu", about line 325) becomes
     "right-click menu ▸ View ▸ White Balance ▸ Pick Gray", and the rows for Exposure (about 315)
     and White balance (about 320) are reworded the same way.
- **Tests to change** (the requirement changed, owner 2026-12-05; each assertion is kept and
  pointed at the new place, none is removed): the `shell.rs` tests that read the View menu's
  order or keys of a moved item (about lines 2417, 2810, 2924, 2966, 2992, 3011, 3057) read
  `PREVIEW_VIEW_MENU` instead, with the same neighbours and keys except where point 1's groups
  put a separator between them (2417: Lock Zoom is now followed by a separator, Show Export
  starts the last group; 2810: the entries after Zoom at Pointer now have separators; 3011:
  `focus + 3` is now a separator); `show_export_follows_lock_zoom…` keeps "Shift+R is the only
  Shift+R item" over `menu_items()`. The tests of the submenus' own items (about lines 3110,
  3143, 3184) read `EXPOSURE_ITEMS`, `WHITE_BALANCE_ITEMS` and `CHANNEL_ITEMS` and do not change.
  The Image menu tests (about lines 2522 and 2556, and their doc comments at about 2518 and 2553)
  expect no RAW ↔ JPEG. `the_image_context_menu_holds_the_image_commands_in_order`,
  `only_the_preview_context_menu_includes_white_balance_and_view` (rename it, for example
  `only_the_preview_context_menu_has_the_view_submenu`) and
  `every_item_of_the_image_context_menu_is_the_menu_bars_item` follow points 1 and 3; in the last,
  the arm for `PreviewView` checks nothing (the test of `Where::Loupe` below covers its items),
  and it still checks that RAW ↔ JPEG is not a top-level item. In `shell_text.rs`,
  `every_menu_item_text_in_menu_order` (about line 1092) and `every_menu_key_text_in_menu_order`
  (about line 1188) list the whole order of `menu_items()`: RAW ↔ JPEG and the View items leave
  their old places and come after About, in point 1's order (separators are not items).
- **Tests to add:**
  - `shell.rs`: no item of `MENUS` (its submenus included) has `acts_in() == Where::Loupe`, and
    every item of `PREVIEW_VIEW_MENU` (its submenus included) has; every command is listed once
    across both tables (the existing "listed once" test covers it if `menu_items()` holds both).
  - `shell.rs`: `PREVIEW_VIEW_MENU` equals the list of point 1 exactly, separators included.
  - `main.rs` drawing tests, through the right-click menu (beside
    `image_context_view_toggles_crop_without_a_shortcut_in_preview_and_on_both_compare_sides`,
    with its helpers `previewing`, `click` and `menu_label_position`; `previewing` writes only
    JPEGs, so no command that is greyed outside RAW mode is used): in the preview, right-click
    ▸ View ▸ Channel ▸ Red sets the red channel (`command_checked(Command::Channel(Red))`, a
    submenu inside the submenu); right-click ▸ View ▸ Show Focus Marking turns its check on;
    right-click ▸ View ▸ RAW ↔ JPEG toggles the current frame's `mode` (the source of a plain
    JPEG does not change). Right-click on the left of the image, as the crop test's first
    position; if a submenu does not fit in `draw_frame`'s 900 × 650 screen, the test may draw a
    larger one and says so in a comment. In the contact sheet (a new test helper in the same test
    module draws the folder without opening the preview): count the text shapes "View" before and
    after a right-click on a cell; the count is the same (only the menu bar's heading). Open the
    menu bar's View menu by clicking its heading: no text "Fit" appears; open the Image menu: no
    text "RAW ↔ JPEG" appears.
- **Not in this task:** the key map and its keys; the contact sheet's right-click menu; the
  filmstrip; the texts of the commands; the Settings page Keys; `CHANGELOG.md` (the reviewer adds
  the line at Done); the compare's or preview's layout.
- **Rules:** `AGENTS.md`, `docs/tasks/README.md` (rule 13 for the texts: the submenu's name comes
  from `submenu_text`, no string literal in drawing code).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  Then the owner's hand check: in the preview and on both sides of the compare, right-click ▸ View
  holds the groups of point 1 and every item acts; the menu bar's View menu is short; the Image
  menu has no RAW ↔ JPEG; the contact sheet's right-click menu is unchanged.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Open | Added after the owner's decision (ADR 0027 §4.6, ADR 0019 §2.9, ADR 0017 §2.1); the backlog item "Exposure and Channel in the preview's right-click menu" removed |
| 2026-12-05 | Open | Cold read: doable with the named files plus one comment in `keymap.rs` (added). Fixed: the two `shell_text.rs` order tests (1092, 1188) named; 3110/3143/3184 taken out (they read the submenus' own tables); the separator after `PreviewView` added by `image_context_entries`; the always-true check in 2679 dropped; the glossary's Pick Gray row named; the drawing tests changed to commands enabled on JPEGs (Channel ▸ Red, Show Focus Marking, RAW ↔ JPEG by the frame's mode), the contact sheet checked by counting "View" shapes, a larger screen allowed. Reached by the user: right-click in the preview and on both compare sides (`main.rs` about 12285), nested submenus as White Balance's today |
| 2026-12-05 | Ready for review | Moved the preview commands to the image right-click menu’s View submenu. Added six tests for menu scope, groups, preview commands and the contact sheet. Ordinary check all OK (3502 passed, 132 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1c3a62b986477e5e6e7b6d600fc9fe7d2a80f38f50fc0f3177d256166119ccc6`<br>`Tested state at end:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1c3a62b986477e5e6e7b6d600fc9fe7d2a80f38f50fc0f3177d256166119ccc6`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Open | Returned after review. `menu_entry` in `main.rs` draws all 24 rows and four separators of the preview's right-click View submenu in a popup without scrolling. When the window is shorter than the menu, egui clips part of it. Show Export and RAW ↔ JPEG can be out of mouse reach. Bound the height and make View scrollable so every group is reachable in the preview and on both sides of the compare. Add a drawing test in a short window that opens the real menu, scrolls to RAW ↔ JPEG and clicks it, then checks the frame mode. Keep the existing drawing tests, including the nested Channel test. The reviewer's ordinary check run outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` was all OK (3502 passed, 132 ignored, 0 failed, no Clippy warnings). The finding comes from code inspection. |
| 2026-12-05 | Ready for review | Bounded the View submenu by the window height and added vertical scrolling. A 900 × 340 drawing test opens the menu, scrolls to the last group and clicks RAW ↔ JPEG in the preview and on both sides of the compare. The existing nested Channel test still passes. Ordinary check all OK (3503 passed, 132 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1b7620f3ecacfbcfc71bf3eb057041d0e3b9a283592d13c324af44c470c9694d`<br>`Tested state at end:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1b7620f3ecacfbcfc71bf3eb057041d0e3b9a283592d13c324af44c470c9694d`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed the menu tables, shared key lookup, drawing and glossary. The 900 × 340 test verifies that scrolling exposes the final group and clicking RAW ↔ JPEG changes the mode in the preview and from both compare sides. The nested Channel test also passed. The test inventory records seven added tests and 1993 passing rawstride tests. The reviewer ran `.\tools\check.ps1` outside the sandbox with `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` for the process. All five steps OK, 3503 passed, 132 ignored, 0 failed, no Clippy warnings. CHANGELOG: Changed. The owner's hand check is pending.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1b7620f3ecacfbcfc71bf3eb057041d0e3b9a283592d13c324af44c470c9694d`<br>`Tested state at end:`<br>`Tested state: HEAD 2d32ed058ccf203cec20995822b8c3b4d807b722`<br>`Tested state: files 1b7620f3ecacfbcfc71bf3eb057041d0e3b9a283592d13c324af44c470c9694d`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Hand-checked | The owner approved the hand check for T445. |
