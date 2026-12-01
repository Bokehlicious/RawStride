# T399. ADR 0017 U19: the frame of a menu's check boxes under the pointer — Open

- **Why:** ADR 0017 §6.9, U19-Q3 (the owner, 2026-12-01, after T395's short look). In View ▸ Filter
  the check boxes and radio buttons have their frame at rest (T395 point 11), but it vanishes under
  the pointer, pressed and with the keyboard focus, since egui's menu style draws no border there.
  Everywhere else the frame turns to the accent; it does so in the menu too.
- **What the reviewer checked (2026-12-01, the code at 3f46a48):**
  - `crates/pw-loupe/src/main.rs`, `with_field_border` (about line 15307): sets
    `widgets.inactive.bg_stroke`'s colour to `palette(theme).field_border`, and its width to 1.0
    when it is 0.0, runs `add` and puts the old stroke back.
  - egui 0.37's `menu_style` (`containers/menu.rs`) sets the `bg_stroke` of `inactive`, `hovered`,
    `active` and `open` to `Stroke::NONE`. A check box takes its stroke from the state's
    `bg_stroke` (`theme/default_style.rs`), a radio button from `ui.style().interact`; pressed and
    with the keyboard focus is `active`. Outside a menu `visuals` (`shell.rs`) gives `hovered` and
    `active` `Stroke::new(1.0, p.accent)`.
  - The four calls in a menu are in `filter_menu` (about line 10430). The calls in a `ComboBox`
    popup do not have egui's menu style.
  - `non_text_pairs` already has `("accent on panel", p.accent, p.panel)`, a menu's background.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12: one more test in the `pw-loupe` row and the total, and the row's sentence on
  `with_field_border` says the accent too), and this task's own file (status and log).
- **Model:** Sonnet — one function in one file, the values and the test named, no design left.
- **What:**
  1. `with_field_border` also sets `widgets.hovered.bg_stroke` and `widgets.active.bg_stroke`, each
     to `Stroke::new(1.0, palette(theme).accent)` when its width is 0.0; a stroke with another
     width is left as it is, its colour too. Each is judged by its own width. All three old
     strokes are put back after `add`. `open` is not touched.
     No call site changes.
  2. Its doc comment says so (the frame at rest, and the accent under the pointer, pressed and
     focused, where egui's menu style has no stroke).
- **Tests to add:** `with_field_border_shows_the_accent_in_a_menu_under_the_pointer` (`main.rs`,
  beside `with_field_border_shows_a_frame_in_a_menu_and_puts_the_stroke_back`, the same set-up): in
  both themes, after `menu_style`, the strokes of `hovered` and `active` inside the closure are
  `Stroke::new(1.0, palette(theme).accent)` and after it `Stroke::NONE`; in a `Ui` whose `hovered`
  stroke is `Stroke::new(1.5, Color32::RED)` and `active` stroke `Stroke::new(2.5, Color32::BLUE)`
  they are those inside and after; with `hovered` `Stroke::NONE` and `active` still the blue one,
  `hovered` is the accent inside and `Stroke::NONE` after, and `active` is unchanged. `open` is
  `Stroke::NONE` inside and after in the menu. No existing test changes.
- **Not in this task:** buttons and other rows of a menu; the Style Lab's border width 0.0, where
  the same rule now also gives the accent frame at 1.0 (only a debug build);
  `known-limits.md` and `CHANGELOG.md` (the reviewer's, at Done).
- **Rules:** `docs/tasks/README.md` rules 1–13. No user-visible text is added.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look: View ▸ Filter in both themes, the pointer over the radio buttons and
  check boxes, pressed (the button held down), and reached with the keyboard; one check box in Settings looks as before.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after T395's short look (the owner's yes). Waits for its cold read |
| 2026-12-01 | Open | Cold read: no contradiction with the code or egui 0.37 (the submenu has the menu style, the stroke is read inside the helper, no call outside a menu has width 0.0 in a release build). Fixed in the text: the test inventory's places; each state judged by its own width; the test tells `hovered` from `active` and checks `open`; `known-limits.md` is the reviewer's, whose item on the Style Lab's width 0.0 gets the accent at Done. Run alone, not beside T396 or T400 (the same file). Status Open |
