# T364. ADR 0017 U17-Q10: the metadata window's section bands — Done

- **Why:** ADR 0017 §6.7, U17-Q10 (decided by the owner 2026-11-29 at T361's hand check). After
  T363 the library and both right columns draw their sections under T361's band; the metadata
  window's sections are still egui's collapsing headings. This task gives them the same band. The
  small groups inside a list entry (Address, More) keep their heading (U17-Q10). Waits for T363
  (it extends T363's `BandSection` and the disabled band; one hand check at a time).
- **What the reviewer checked (2026-11-29, before T363's change):**
  - `crates/pw-loupe/src/main.rs`: `draw_window_form` (about line 11943, called once, about line
    5880: the sections in one or two columns, `heights` kept for the split, `toggled` from
    `SectionResponse::clicked`); `SectionResponse` (about line 12104); `draw_window_section`
    (about line 12118: inside `push_id(("metadata-window-section", section))` and
    `add_enabled_ui(section_enabled)`, an `egui::CollapsingHeader` with
    `editor_text(&EditorText::SectionHeading(section))`, open as `shell.editor_section(section)`;
    Rating and Label's buttons, the fields and the lists in its body; the height is the whole
    drawn rect's); `draw_structure_list` (about line 12485: Address and More stay collapsing
    headings); `BandSection`, `band_menu` and `draw_library_band` (about line 14051, as T363
    leaves them, with the disabled look).
  - `crates/pw-loupe/src/editor.rs`: `EditorSection` (about line 61, `Copy` and `Hash`).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/editor.rs` (one doc comment), `docs/glossary.md`,
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Sonnet — one function in one file, T361's band reused, no design choice left.
- **What:**
  1. `BandSection` gains `Editor(EditorSection)`; `band_menu` returns `&[]` for it (no "…").
  2. `draw_window_section` draws the section's heading with `draw_library_band` (the title from
     `editor_text(&EditorText::SectionHeading(section))`, the state from
     `shell.editor_section(section)`, an empty `refresh_hover`, `palette(shell.theme)`), inside
     the same `push_id` and `add_enabled_ui`, so a disabled section (Rating and Label while
     `rating_enabled` is false) has the disabled band of T363. The body is drawn only when the
     section is open, with no indent of its own, `PANEL_ROW_SPACING` under the band and after
     the body; 2 points after a closed band. `SectionResponse::clicked` is the band's `toggled`;
     `height` stays the whole section's height (band and body), so the two columns' split is
     unchanged. In two columns each band is its column's width.
     The band's title is drawn in capitals by `band_title`, as in the library (U17-Q1); the
     glossary's names do not change. After every closed band, the last one included,
     `ui.add_space(2.0)`.
  3. **Keys and focus:** the band is focusable, and Enter or Space on it toggles it (T361). Its
     `has_focus` is a local bool that is not used further: while the metadata window is open the
     central key loop takes no key but Escape (about line 10465), and the window's own keys need
     Ctrl or Alt. **The open "▼" value list** (`draw_values_field`, about line 12321) takes a plain
     Enter wherever the focus is: so when a band toggles, the band closes an open value list
     (`*values.list = None`) in the same frame. A band drawn after the open list's field does not
     get that Enter (the list takes it first); this is accepted.
  4. **Doc comments:** `SectionResponse::clicked` ("its band was clicked"), the doc of
     `draw_window_section` (a band, not a collapsible heading), and the doc of
     `draw_library_band` (also the metadata window's sections) in `main.rs`; the doc of
     `EditorSection` in `editor.rs` (about line 58, "each is a collapsible heading" → "each has a
     band"). No code in `editor.rs` changes.
  5. **Glossary:** rows 223 (Content, Creator and Rights, Time and Place, Assignment) and 224
     (Rating and Label) say each section has the band with "+" / "−" and no "…" (U17-Q10, T364).
     Named in the report.
- **Tests to add:** `main.rs`: in the existing test `library_band_menus_follow_the_section`,
  asserts that `band_menu` is empty for `BandSection::Editor` of every `EditorSection`
  (`EditorSection::ALL`, `editor.rs` about line 75). The look is the owner's hand check (one column and two, a disabled Rating and
  Label, the light theme).
- **Not in this task:** Address and More (U17-Q10); the Settings page Metadata Window; which
  sections are shown or their order; `settings.txt`.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added after U17-Q10 (owner, 2026-11-29, at T361's hand check); waits for its cold read and for T363 |
| 2026-11-29 | Blocked | Cold read: line numbers right; nesting, heights and palette work as written. Decided by the reviewer: `has_focus` a local bool not used further (the central loop takes only Escape while the window is open); a band's toggle closes an open "▼" value list, which takes a plain Enter wherever the focus is; titles in capitals; 2 points after every closed band; the doc comments, also `EditorSection`'s in `editor.rs` (added to the files); glossary rows 223 and 224; the asserts in the existing band-menu test. Waits for T363 |
| 2026-11-29 | Open | T363 Done and hand-checked by the owner 2026-11-29; cold read done above |
| 2026-11-29 | Ready for review | Reused the section band in the metadata window, closed open value lists on band toggles, and extended the menu test to every editor section. The owner's hand check covers one and two columns, disabled Rating and Label, and the light theme. |
| 2026-11-29 | Done | Reviewed: points 1–5 and the test as written. Reviewer: the glossary's row Licence (PLUS) also says its band has "+" / "−" and no "…" (a section the task text left out). `.\tools\check.ps1` all OK, 3010 passed, 0 failed, 116 ignored; no clippy warnings (only the incremental cache's hard-link warnings). `docs/test-inventory.md` updated by the agent (no new test). CHANGELOG line extended. No leftovers. Awaits the owner's hand check (one column and two, a disabled Rating and Label, the light theme) |
| 2026-11-29 | Done | Hand-checked by the owner 2026-11-29: approved, no change |
