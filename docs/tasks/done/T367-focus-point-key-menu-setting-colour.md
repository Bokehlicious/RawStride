# T367. ADR 0027 W9a: the focus point's key, menu item, setting and colour — Done

- **Why:** ADR 0027 §3.9 and W9-Q8, W9-Q9 (answered by the owner 2026-11-29, ADR 0027 §4.8). The
  user turns the focus point on and off with **Shift+E**, "Show Focus Point", next to the focus
  marking's E (as J and Shift+J), in the View menu; it is kept between sessions as the focus
  marking is, and can be on together with it. Its colour is a **fourth colour in the section
  Marks** of the Settings page Marks and Histogram (ADR 0027 W9-Q9 says "the page Preview"; the
  section is on Marks and Histogram in the code today), from the same eight colours (W7-Q5), **default Red** (owner,
  2026-11-29). This task makes the command, the key, the menu item, the saved setting and the
  colour; nothing is drawn yet (T368 draws with them). The third task of W9a's chain T365 → T366
  → **T367** → T368.
- **What the reviewer checked (2026-11-29):** the focus marking (`Command::FocusMarking`,
  `KeyAction::FocusMarking`, `PreviewKey::FocusMarking`, `shell.focus_marking`) goes through
  every place this task touches:
  - `crates/pw-loupe/src/keymap.rs`: the enum `KeyAction` (about line 101, `FocusMarking` then
    `FineDetails`) and `KeyAction::ALL: [KeyAction; 59]` (about line 176, the same order);
    `name()` (`"focus_marking"`, about line 282), `group()` and `acts_in()` (about lines 349 and
    388), `default_keys()` (about line 452: `FocusMarking => [plain(Key::E), None]`; keymap.rs's helper for a shifted key is `with_shift`,
    shell.rs's is `shift` (about line 745),
    `DeepShadows => [with_shift(Key::J), None]`), `of_command` and `command` (about lines 520
    and 585), the test helper `today()` (about line 1253, exhaustive on `PreviewKey`); the test
    `fine_details_is_d_in_the_view_group_after_focus_marking` (about line 1939) asserts
    `ALL[place + 1] == FineDetails` where `place` is `FocusMarking`'s. The tests that take
    `FineDetails`' or `Sharpening`'s place (about lines 2006–2009 and 2082) are not moved by an
    action placed before `FineDetails`.
  - `crates/pw-loupe/src/lib.rs`: `PreviewKey` (about line 512) and `preview_key_action` (about
    line 574: `(K::E, false, false, false) => Some(PreviewKey::FocusMarking)`; J and Shift+J are
    told apart there, as W and Shift+W are); `command_of_key` (about line 1257); the test
    `e_is_the_focus_marking_key_of_the_preview` (about line 1794) asserts that **with any
    modifier, E is no key of the preview**, Shift+E included.
  - `crates/pw-loupe/src/shell.rs`: `Command` (about line 844), `acts_in` (about line 951,
    `Where::Loupe`), the View menu (about lines 1236–1262: … `ClipShadows` (Shift+J),
    `FocusMarking` (E), `FineDetails` (D), …); the tests
    `the_focus_marking_command_has_e_right_after_show_deep_shadows` (about line 2522),
    `the_fine_details_command_has_d_right_after_show_focus_marking` (about line 2566, asserts
    `entries.get(focus + 1)` is Show Fine Details) and the View-menu slice after Zoom at Pointer
    (about line 2489, `anchor + 1..anchor + 17`); the slice after Fine Details (about line 2642)
    is not moved.
  - `crates/pw-loupe/src/shell_text.rs`: `command_text` (about line 688, "Show Focus Marking"),
    `SettingsText` (about line 364, `FocusColour`) and `settings_text` (about line 438, "Focus
    marking colour"); the tests `every_menu_item_text_in_menu_order`,
    `every_menu_key_text_in_menu_order`, the settings texts test (about line 797) and
    `the_focus_marking_menu_item_and_its_key` (about line 1160).
  - `crates/pw-loupe/src/main.rs`: the list of preview commands (about line 1619), the key map's
    actions (about lines 6814 and 6840), `toggle_focus_marking` (about line 7131), `command_checked`
    (about line 9245, `Some(shell.focus_marking)`), `run_command` (about line 9334, exhaustive),
    the section Marks of the page Marks and Histogram (`SettingsPage::MarksAndHistogram`, about
    line 2489; `draw_marks_section`, about line 11533; the colours about line 11581, `draw_mark_colour(ui,
    SettingsText::FocusColour, &mut mark_colours.focus)`), and the test list of commands (about
    line 16231).
  - `crates/pw-loupe/src/settings.rs`: `FOCUS_MARKING` (about line 73) and `FOCUS_COLOUR` (about
    line 105); `ShellSettings::focus_marking` and `mark_colours` (about lines 257 and 287) and
    their defaults; the boolean keys' parse (about line 523) and the colours' parse (about line
    675); the writer (about lines 906–911, `focus_marking` after `clip_shadows`, and about lines
    956–959, the three colours before `histogram_scale`); `changed_shell()` (about line 1600, a
    full `ShellSettings` literal with a full `MarkColours` at about line 1666); the tests that
    compare the whole written file or its end (they contain `focus_marking = false` and
    `focus_colour = green\nhistogram_scale = standard`, about lines 1446–1454, 2668, 2836, 2888,
    2940, 3003, 3051, 3334 and 3481) and the colour tests (about lines 2987–3073).
  - `crates/pw-loupe/src/clipping.rs`: `MarkColours { highlights, shadows, focus }` and
    `MarkColours::DEFAULT` (about lines 51–63); `OverlayCache` keeps the whole `MarkColours`, so a
    new focus point colour makes the clipping texture once more: accepted, not changed.
  - `crates/pw-loupe/src/shell.rs` `restore_marks_defaults` (about line 248) already sets
    `shell.mark_colours = defaults.mark_colours`, so Restore Defaults restores the new colour
    without a change; `save_settings_window` already takes `mark_colours`. The test helper
    `nondefault_preview_and_marks()` (about line 1641) builds a full `MarkColours` literal (about
    line 1660), checked by `restore_marks_defaults_changes_only_marks_and_histogram_settings`
    (about line 1687); `menu_key_follows_the_map` (about line 1401) sets Shift+E on `OpenIn`
    (about line 1426), which the new default would refuse (`can_set`, `keymap.rs` about line
    853); `the_focus_marking_command_has_e_right_after_show_deep_shadows` (about line 2522)
    asserts that every item whose key is E (any modifiers) is Show Focus Marking.
    `clipping.rs`'s tests use `..MarkColours::DEFAULT`; `focus.rs` has no `MarkColours` literal.
  - `docs/glossary.md`: the rows "Focus marking, Show Focus Marking" (about line 267) and
    "Marks, …, Focus marking colour, Red, …" (about line 268).
- **Crate:** `pw-loupe`. **Files:** `crates/pw-loupe/src/keymap.rs`,
  `crates/pw-loupe/src/lib.rs`, `crates/pw-loupe/src/shell.rs`,
  `crates/pw-loupe/src/shell_text.rs`, `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/settings.rs`, `crates/pw-loupe/src/clipping.rs`, `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — ten files (seven code files, the glossary, the test inventory, this file),
  more than about eight (README, "Model"). Not split further: the command, its menu item and its
  setting are one change the owner checks together, and most of the files get a few lines.
- **What:**
  1. **The command and the key** (W9-Q8), everywhere `FocusMarking` is handled in `keymap.rs`,
     `lib.rs`, `shell.rs` and `main.rs` (the places above), the same way:
     | Command / `KeyAction` / `PreviewKey` | name in `keys.txt` | default key | `command_text` |
     |---|---|---|---|
     | `FocusPoint` | `focus_point` | Shift+E | "Show Focus Point" |
     group View, acting in the preview (`Where::Loupe`), placed **right after `FocusMarking`**
     in the enum `KeyAction` **and** in `KeyAction::ALL` (the array one longer, 60), and in
     `PreviewKey` after `FocusMarking`; `default_keys()` gives `[with_shift(Key::E), None]` (doc
     comment "`Shift+E`: the camera's focus point drawn on
     the image, on ↔ off (ADR 0027 §3.9, W9-Q8, T367)"); `preview_key_action` gets
     `(K::E, false, true, false) => Some(PreviewKey::FocusPoint)` with the existing comment on J
     and Shift+J extended to E; `command_of_key`, `today()`, the preview command list (about
     line 1619), the key map's actions (about lines 6814 and 6840) and `run_command` get their
     arms; the test list of commands (about line 16231) gets `Command::FocusPoint` after
     `Command::FocusMarking`. A user's `keys.txt` that already gives Shift+E to an action of the
     preview now has that line refused with one problem, as with any new default key: accepted.
  2. **The menu item** (W9-Q8): in the View menu, `item(Command::FocusPoint, shift(Key::E))`
     **right after** Show Focus Marking (E) and before Show Fine Details (D). Ticked by
     `command_checked`: `Command::FocusPoint => Some(shell.focus_point)`; enabled as Show Focus
     Marking is (no new rule).
  3. **The setting** (W9-Q8): `ShellSettings::focus_point: bool`, default `false`, key
     `focus_point` (`const FOCUS_POINT: &str = "focus_point";`), parsed with the other booleans:
     `| FOCUS_POINT` in the key list of the `parse_bool` arm (about lines 503–515) and
     `FOCUS_POINT => shell.focus_point = on` in its inner match (about line 523) (a bad value keeps `false` with one problem naming the line, as `focus_marking`), and written
     **right after `focus_marking`** (`…\n{FOCUS_MARKING} = {}\n{FOCUS_POINT} = {}\n{PREVIEW_CLIPPING}
     = {}\n`). `main.rs` gets `toggle_focus_point(&mut self)` beside `toggle_focus_marking` (doc
     comment: "`Shift+E` and View ▸ Show Focus Point: the camera's focus point drawn on the image,
     on ↔ off (ADR 0027 §3.9, W9-Q8, T367). Kept between sessions; it can be on together with the
     focus marking."), called from the key's and the command's arms. It sends nothing to a view
     core and draws nothing yet (T368).
  4. **The colour** (W9-Q9): `MarkColours` gains `focus_point: MarkColour` (doc comment: the
     camera's focus point, ADR 0027 W9-Q9), and `MarkColours::DEFAULT.focus_point` is
     `MarkColour::Red` (the same colour as the clipped highlights is allowed, W7-Q5). Saved as
     `focus_point_colour` (`const FOCUS_POINT_COLOUR`) **right after `focus_colour`** and before
     `histogram_scale`, with the same values and the same rules as the other three (a missing key
     keeps Red; another value keeps Red and gives one problem with the same `bad(…)` text): add
     `| FOCUS_POINT_COLOUR` to the `HIGHLIGHT_COLOUR | SHADOW_COLOUR | FOCUS_COLOUR` arm (about
     line 675), where `FOCUS_COLOUR` becomes an explicit inner arm (it is the `_` fallback today)
     and `FOCUS_POINT_COLOUR` gets its own arm with `MarkColours::DEFAULT.focus_point`. In the section
     Marks, a fourth choice after "Focus marking colour":
     `draw_mark_colour(ui, SettingsText::FocusPointColour, &mut mark_colours.focus_point)`, with
     the new `SettingsText::FocusPointColour` and the label **"Focus point colour"** in
     `settings_text` (rule 13).
  5. **Existing tests updated** (asked for here, not a weakening, rule 5; what they check does not
     change otherwise):
     - `keymap.rs` `fine_details_is_d_in_the_view_group_after_focus_marking`: `ALL[place + 1]` is
       `FocusPoint` and `ALL[place + 2]` is `FineDetails` (its doc comment says "after Show Focus
       Marking and Show Focus Point");
     - `lib.rs` `e_is_the_focus_marking_key_of_the_preview`: the modifier loop leaves out
       `(false, true, false)` (Shift+E is now Show Focus Point, checked in the new test below);
       every other combination still gives no preview key;
     - `shell.rs` `the_fine_details_command_has_d_right_after_show_focus_marking`: Show Fine
       Details is at `focus + 2`, and `focus + 1` is `item(Command::FocusPoint, shift(Key::E))`
       (rename it `the_fine_details_command_has_d_right_after_show_focus_point`); the slice after
       Zoom at Pointer (about line 2489) is one longer (`anchor + 18`) with the new item in its
       place; `the_focus_marking_command_has_e_right_after_show_deep_shadows` compares the whole
       chord (`item.key == Some(e)`), so only plain E must be Show Focus Marking (its doc comment
       "no other item has the key E" says "the chord E"); `menu_key_follows_the_map` uses
       Ctrl+Shift+E instead of Shift+E (a chord no action has); `nondefault_preview_and_marks()`
       gets `focus_point: MarkColour::Yellow` in its `MarkColours`, so
       `restore_marks_defaults_changes_only_marks_and_histogram_settings` checks the new colour
       too;
     - `shell_text.rs` `every_menu_item_text_in_menu_order` and `every_menu_key_text_in_menu_order`:
       "Show Focus Point" and Shift+E after "Show Focus Marking" and E; the settings texts test
       (about line 797) lists "Focus point colour" after "Focus marking colour";
     - `settings.rs`: the whole-file tests listed above get `focus_point = false` after
       `focus_marking = …` and `focus_point_colour = red` after `focus_colour = …`;
       `changed_shell()` gets `focus_point: true` and a `focus_point` colour other than Red (for
       example `MarkColour::Yellow`); `every_mark_colour_is_written_and_read_back_for_each_key`
       (about lines 2980–3003) gets `focus_point` in its literal and `focus_point_colour =
       {value}` in its `ends_with` text; `each_invalid_mark_colour_gives_one_problem_and_keeps_its_default`
       (about line 3013) gets `"focus_point_colour"` in its key list;
       `each_histogram_scale_is_written_after_the_focus_colour_and_read_back` (about line 3034)
       gets `focus_point_colour = red` in its text (about line 3051) and is renamed
       `each_histogram_scale_is_written_after_the_focus_point_colour_and_read_back`;
     - `clipping.rs`: no test change (its tests use `..MarkColours::DEFAULT`).
  6. **Glossary** (rule 13): a row "Focus point, Show Focus Point" (the camera's focus point or
     points from the file's maker note, drawn on the image in the preview and both sides of the
     compare, ADR 0027 §3.9; "Show Focus Point" (Shift+E) in the View menu, ticked when on, kept
     between sessions, can be on together with the focus marking; Sony ARW files in this version;
     "Choose the colour in Settings ▸ Marks and Histogram ▸ Marks", as the focus marking's row
     says it);
     the row "Marks, …" gains "Focus point colour" (default red). Named in the report.
- **Tests to add:**
  - `keymap.rs`: `focus_point` round trips and is unique; its default key is Shift+E, unique
    among the defaults, and E stays `FocusMarking`'s; group View, acting in the preview;
    `KeyAction::ALL` has it right after `FocusMarking`; `of_command(Command::FocusPoint)` and
    `command()` agree.
  - `lib.rs`: Shift+E gives `PreviewKey::FocusPoint` and `Command::FocusPoint` in the preview
    and nothing in the contact sheet; Ctrl+Shift+E and Alt+Shift+E give nothing; the menu has the
    item with Shift+E (so the every-menu-key test covers it).
  - `shell.rs`: `the_focus_point_command_has_shift_e_right_after_show_focus_marking` (the model:
    `the_focus_marking_command_has_e_right_after_show_deep_shadows`); `Command::FocusPoint.acts_in()`
    is `Where::Loupe`.
  - `shell_text.rs`: "Show Focus Point" and "Focus point colour".
  - `settings.rs`: `focus_point` defaults to off, is written after `focus_marking` and read back
    for both values, a bad value keeps off with one problem naming the line, a file without it
    gives off and no problem; `focus_point_colour` is written after `focus_colour` and read back
    for each of the eight colours, its default is Red, a bad value keeps Red with one problem.
  - `clipping.rs`: `MarkColours::DEFAULT.focus_point` is Red.
  - The menu item, the key and the Settings choice are checked by the owner with T368.
- **Not in this task:** drawing the point, asking for the read and the texts in the image area
  (T368); the preview's right-click menu (W9-Q8 names the View menu only; the right-click menu's
  View submenus are a backlog question, "Exposure and Channel in the preview's right-click menu");
  a frame for other makers (W9b–W9f).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (user-visible text: the menu text in
  `shell_text.rs` `command_text`, the label in `settings_text`; "Focus point colour" is spelled
  as the three labels beside it, "… colour", which the glossary's Marks row lists). No new
  dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added; waits for T366, the cold read, the chain review and the owner's approval |
| 2026-11-29 | Blocked | Cold read: three more tests named (`the_focus_marking_command_has_e_right_after_show_deep_shadows`'s key loop, `menu_key_follows_the_map`'s Shift+E, `nondefault_preview_and_marks()`'s `MarkColours`), and the settings colour tests made exact; `restore_marks_defaults`, not `restore_preview_defaults`; the section Marks is on the page Marks and Histogram; `with_shift` in `keymap.rs`; both places of the boolean parse and the colour parse's explicit arms; a user's `keys.txt` with Shift+E accepted; no Shift+E clash found; the Model reason |
| 2026-11-29 | Blocked | Chain review (T365–T368): the glossary row names where the colour is chosen; at Done, no CHANGELOG line (it comes with T368, when something is drawn) |
| 2026-11-29 | Open | T366 Done; cold read and chain review already done; set to Open by the reviewer |
| 2026-11-29 | Ready for review | Added Shift+E, the View menu item, the saved focus point toggle and the fourth Marks colour. All checks passed outside the sandbox (3035 passed, 117 ignored by default). Owner hand check with T368. |
| 2026-11-29 | Done | Reviewed by the reviewer: every point under What and every test under Tests to add is there; `.\tools\check.ps1` all OK (3035 passed, 0 failed, 117 ignored; no clippy warnings, only the incremental cache's hard-link warnings). Independent review (one agent): no bugs; four nits (three doc comments over 100 characters or shorter than their neighbours, the glossary row says "drawn" before T368), accepted, not changed. Leftovers: none. No CHANGELOG line (it comes with T368). The owner's hand check with T368. T368 set to Open |
