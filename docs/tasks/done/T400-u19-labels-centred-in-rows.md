# T400. ADR 0017 U19: labels centred beside a field or a button — Done

- **Why:** ADR 0017 §6.9, U19-Q4 (the owner's short look at T395, 2026-12-01): in the import dialog
  the labels Job, First number and Metadata template stand at different heights. Since T395 a
  field or a button is 27 points high, but egui starts a horizontal row at 20 (`interact_size.y`),
  so a label or a check box placed first is centred in 20 and stands 3.5 points too high, while
  one placed after the field is centred in 27.
- **What the reviewer checked (2026-12-01, the code at 3f46a48, measured with a temporary test that
  is removed):**
  - In `ui.horizontal` and `ui.horizontal_wrapped` a first label's centre is 3.5 points above the
    field's; every later item is centred with it. A row allocated with
    `ui.allocate_ui_with_layout(vec2(ui.available_size_before_wrap().x, button_row_height(ui)),
    egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(wrap), …)` (as egui's own
    `horizontal` does, with a higher start) centres them all, also when a button or an error text
    wraps. A label that itself runs over several lines still stands about 5 points above a button
    after its last line, as before.
  - A `ui.horizontal` nested in such a row starts at 20 again, so its field stands 3.5 points
    lower than its label and the outer check box. Without it (the items straight in
    `add_enabled_ui`, whose `Ui` keeps the row's layout) all are centred.
  - The rows that start with a label or a check box and then hold a field or a full-size button, all
    in `crates/pw-loupe/src/main.rs`: in the import dialog the backup row (about line 4405, with a
    nested `ui.horizontal` at about 4410), Job and First number (about 4445), Metadata template
    (about 4461, wrapped) and Preview with Rescan (about 4511); in `draw_capture_inputs` (all
    wrapped) the known time (about 13793), the shift's four fields (about 13827) and the zone
    (about 13844). Also the entries of `draw_mark_colour`'s drop-down (about
    12426): a colour swatch of 12 points before a selectable value of 27. The other horizontal rows
    start with a field, a button or a drop-down, hold only small buttons, only buttons or only
    check boxes and radio buttons, or are grid rows of a label and a field or a drop-down (a
    `Grid` centres its cells), and are right as they are. A `Slider` makes its own row of 20
    inside egui, so its value box stands about 3.5 points low (Settings, the command bar's
    thumbnail size; from the code, not measured): `button_row` cannot reach it, not in this task.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`
  (rule 12), and this task's own file (status and log).
- **Model:** Opus — the cold read found contradictions with the code (sliders, a wrapped label;
  README's rule); the text is corrected.
- **What:**
  1. A helper in `main.rs` beside `button_row_height`:
     `fn button_row<R>(ui: &mut egui::Ui, wrap: bool, add: impl FnOnce(&mut egui::Ui) -> R) -> R`,
     the allocation above, returning its `inner`. Documented: a row that starts with a label or a
     check box and holds a field or a button, centred from the start (U19-Q4, T400).
  2. The eight rows above use it in place of their `ui.horizontal` (`wrap` false: backup, Job,
     Preview, the mark colours' entries) or `ui.horizontal_wrapped` (`wrap` true: Metadata template, the known time, the
     shift's fields, the zone). Nothing else in them changes: same items, order, texts and
     handling. A wrapped row whose first line holds only labels gets a first line of 27 (20
     before); that is accepted.
  3. In the backup row the nested `ui.horizontal` goes away; its items are added straight in
     `add_enabled_ui`.
- **Tests to add** (`main.rs`, with `measured`, beside `button_row_height_is_…`):
  - `button_row_centres_a_label_and_a_check_box_before_a_field`: for `wrap` false and true, a row
    of a label, a one-line `TextEdit` (`desired_width(80.0)`), a label, a `DragValue`, a check
    box and a button have the same centre (`rect.center().y`) within 0.5 points (each value its own
    `measured` call);
  - `button_row_wraps_only_when_asked`: in a `Ui` of `set_max_width(150.0)`, a row of two
    buttons each wider than half of it: with `wrap` true the second's `rect.top()` is at or below
    the first's `rect.bottom()`, with false both have the same centre within 0.5 points;
  - `button_row_centres_what_add_enabled_ui_holds`: a check box, then in
    `ui.add_enabled_ui(true, …)` a `TextEdit` and a button, in `button_row` with `wrap` false:
    the same centre within 0.5 points;
  - no existing test changes. The rows themselves are drawing; the owner's short look checks them.
- **Not in this task:** egui's row height (`interact_size`, unchanged, U19-Q4); the rows that are
  right as they are; sliders, a label over several lines and the first check box of a filter row's
  value list (`known-limits.md`); `CHANGELOG.md` (the reviewer's, at Done).
- **Rules:** `docs/tasks/README.md` rules 1–13. No user-visible text is added or changed.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The owner's short look: the import dialog (backup on and off, Job, First number, Metadata
  template with a file name so long that the buttons wrap, Preview), Image ▸ Adjust Capture Time…
  (both ways, and the zone) and the colour lists of Settings → Marks and Histogram.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added after T395's short look. Waits for its cold read |
| 2026-12-01 | Open | Cold read: the seven rows and their lines are right. Two claims corrected: a `Slider`'s value box is not centred (inside egui; `known-limits.md`), and a label that itself wraps keeps its offset (as before; `known-limits.md`). An eighth row added (the mark colours' swatch); a test added that `wrap` is obeyed; the first line's height named; the hand check's long name made exact. Model Sonnet → Opus by README's rule. The reviewer looks in the diff that the backup row's nested `horizontal` is gone. Run alone, not beside T396 or T399 (the same file). Status Open |
| 2026-12-01 | Ready for review | `main.rs`: `button_row` beside `button_row_height`; the eight rows use it (`wrap` as in What 2), nothing else in them changed; the backup row's nested `horizontal` is gone. Three tests as written, with a small `assert_centred` they share; the wrapping test makes its buttons 100 points wide with `min_size`. With the row started at `interact_size.y` the two centring tests fail (10.0 beside 13.5), with `wrap` ignored the wrapping test fails; the code was put back. `test-inventory.md`: counts and description. `check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 3c232333a8eea3dceacb888275e82b21732169a7; Tested state: files d842525d1261db037fbb888229487a6bff1295de922699437d7334a2769956d8; unchanged during the run. Summary: cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK (3270 passed, 0 failed, 122 ignored). No clippy lint; the log's warnings are the compiler's failed hard links in `target`, `pw-libraw`'s counts of them, `raw-decode-bench`'s LibRaw line and `cargo audit`'s 3 allowed. No ignored run (none added). Left: the owner's short look |
| 2026-12-01 | Done | Reviewed: the diff is the three named files and every point of What; `button_row` is egui's own `horizontal` with the higher start, the eight rows keep their items, order, texts and handling, and the backup row's nested `horizontal` is gone (the cold read's point). The other `ui.horizontal` rows of `main.rs` were read again by their first lines: none left that starts with a label or a check box before a field or a full-size button. The three tests are as written. The reviewer's `check.ps1`: all OK (3270 passed, 0 failed, 122 ignored), the same `Tested state` as the agent's, unchanged during the run; the warnings are only the failed hard links. `CHANGELOG.md`: the line on U19's look names it (the fault was never released). Leftovers: none new; the cold read's are in `known-limits.md` (The interface's look). Left: the owner's short look |
