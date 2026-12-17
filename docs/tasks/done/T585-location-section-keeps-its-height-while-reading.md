# T585. The Location section keeps its whole height while reading — Done

- **Why:** a finding of ADR 0028 L4's hand check (owner, 2026-12-16; T584's log). L4-Q11: while a
  new image is read, the section keeps its place, so it does not shrink and grow at each step. It
  keeps only the small map's height: the line with the coordinates and the line "Source: …" are
  missing while it reads, so the section is two rows lower then. With All Camera Data open the
  column is scrolled down to reach Location; at each image whose position is read again the
  column grows shorter, scrolls up, and grows again when the position arrives, so All Camera Data
  and the section jump.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (`draw_location_details` and
  its tests, the `MapWindow` fixture), `docs/test-inventory.md`.
- **Model:** Opus — the cold read found gaps in the height's arithmetic and the window test, and
  an existing test's comparison changes.
- **Looks like:** the section as T583 and T584 draw it; nothing new is drawn.
- **What:** (find functions by name; line numbers move)
  1. In `draw_location_details`, `LocationState::Reading` takes the height that
     `LocationState::Position` takes with a small map, a line that fits on one row and a source.
     It stays **one block**, as today (`allocate_ui` with `set_min_size`, the reading text in it),
     now of the height `h + 2 * (r + s)`: `h` is `location_map_height` of the width, `r` one row of
     body text rounded as a label's row is,
     `ui.text_style_height(&egui::TextStyle::Body).round_to_pixels(ui.pixels_per_point())` (as
     elsewhere in `main.rs`), and `s` is `ui.spacing().item_spacing.y`. Not the map's block
     followed by `add_space`: that gives the column the same height but the section's own
     rectangle one spacing less.
  2. Nothing else of the section changes: the texts, the buttons and their disabled state, the
     other states (`NoPosition`, `Unreadable`, an offline image) and the reads.
- **Tests to add or change:**
  - in `location_section`, `while_reading_the_section_keeps_the_height_of_a_shown_positions_map`:
    its comparison of `Reading`'s height with the map's (within 1.0) becomes a comparison with the
    whole rectangle `draw` gives for the `Position` with an altitude and an origin it already
    draws, within 0.5 points; its other asserts stay. This is the behaviour the task changes, so
    the change is asked for here (`README.md` rule 5);
  - in the map window tests: `MapWindow::with_location` gets a way to open the preview's All Camera
    Data (`preview_camera_data`), and the window's `height` is lowered as needed so the preview's
    column must scroll. In the preview with All Camera Data and Location open and two images with
    a position (`write_location`): show the first image until its position shows, step with → to
    the second until its position shows, so All Camera Data has both images' answers (it keeps
    the last 64) while the Location section's read keeps only one. Scroll the column to its end
    (`scroll_at` over the column with a large negative delta; `wheel` scrolls towards the top),
    then step with ← back to the first: in every frame until its position shows, the column's text
    "LOCATION" stays at the same height on the screen within 0.5 points, and "Reading metadata …"
    is shown in at least one of those frames.
- **Not in this task:**
  - a section that changes height because the next image shows another state (No position,
    Position could not be read, or a line that wraps to two rows): that is a change of what is
    shown, not of the read;
  - All Camera Data on an image whose camera data it has not read yet: it shows one line,
    "Reading …", instead of its search and rows until the answer comes, so the column changes
    height then too, with or without the Location section (ADR 0023). The owner decides whether
    that is a task of its own.
- **Rules:** `docs/tasks/README.md` (rules 5, 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-16 | Open | Added, from L4's hand check (T584's log) |
| 2026-12-16 | Open | Cold read: the height as one block with the label's rounded row height (an `add_space` after the map's block leaves the section's rectangle one spacing short, and the unrounded row height can miss 0.5 points); the existing test of the reading height named and its comparison changed; the window test steps back to an image All Camera Data has already read, since that section also shows "Reading …" on a new image; `with_location` opens All Camera Data, the window lower, `scroll_at` to the column's end; Model Sonnet → Opus. All Camera Data's own change of height on a new image put under "Not in this task", for the owner |
| 2026-12-16 | Ready for review | The reading block reserves the map, coordinate row and source row. The height test and the scrolled preview test both passed. `check.ps1` all OK (4585 passed, 145 ignored, 0 failed). `Mode: ordinary` · `PW_TESTDATA: set` · Start and end: `Tested state: HEAD 66a42fca0aa6da4c6830895c61c7163540446ac5` · `Tested state: files f125a4e904b7e86e0b20bdd4bc6d036ca700fe81320eb105efbc33e2d76bdd79` · `Tested state: unchanged during the run`. |
| 2026-12-17 | Done | Review: the reading block is one `allocate_ui` of `h + 2 * (r + s)` with the label's rounded row height, as point 1 says (`column_note` is Body text, so the source row matches); the existing test now compares with the whole `Position` rectangle within 0.5; the window test scrolls the preview column to its end, steps back with ← and checks "LOCATION" within 0.5 in every frame and that "Reading metadata …" shows (it also waits for All Camera Data's answer of both images, stricter than asked); `with_location` takes the preview's All Camera Data state, for T586. Only the task's files changed; `docs/tasks/` diff only the status and the log row. The reviewer's `check.ps1` all OK (4585 passed, 145 ignored, 0 failed; no clippy warnings), same `Tested state` as the agent's run. L4-Q11 in ADR 0028 now says the whole height; `CHANGELOG.md` the Location section's Added line. Leftovers: All Camera Data's own height is T586 (now Open); a change of height from another state or a wrapped line stays here, a change of what is shown |
