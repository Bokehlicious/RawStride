# T371. ADR 0023 A2b: the All Camera Data section in the inspector and the preview — Done

- **Why:** ADR 0023 §2.1–§2.4 and A-Q1, A-Q7, A-Q8, A2-Q1–A2-Q6 (answered by the owner, ADR 0023
  §3, §3.1). T369 reads every tag of a file; T370 asks for the reads by T103's rules, keeps them,
  and makes the texts, the rows shown for a search and the copied text. This task draws the
  section "All Camera Data" in the inspector (after Metadata) and in the preview's right column
  (after Clipping), with the groups, the search box and Copy, and remembers whether each section
  is open. The last task of the chain T369 → T370 → **T371**; the owner's hand check of A2
  follows it (ADR 0023 §4).
- **What the reviewer checked (2026-11-29, a code read):**
  - `crates/pw-loupe/src/settings.rs`: the section keys (about lines 49–72, for example
    `INSPECTOR_HISTOGRAM = "inspector_histogram"` and `PREVIEW_CLIPPING = "preview_clipping"`),
    their fields in `ShellSettings` (about lines 215–265), their defaults (about lines 340–356),
    their reading (about lines 580–592, with `parse_column`) and writing (about lines 910–925,
    `column_value`), and the tests that list every field of `ShellSettings` in a struct literal
    (about lines 1650–1665, 2385–2395, 2500–2510) or check the written file's text (about line
    1459). Any other struct literal of `ShellSettings` in the workspace needs the new fields too
    (search for `preview_clipping:`).
  - `crates/pw-loupe/src/main.rs`:
    - `enum BandSection` (about line 14195) and `band_menu` (about line 14216, an exhaustive
      match that lists the inspector's and preview's sections with no menu);
    - `draw_inspector` (about line 14875): the sections Info, Metadata, Histogram drawn with
      `draw_library_band` from an array, returning `[bool; 3]` (which band was toggled); its call
      (about line 10261, `let mut toggled = [false; 3];`) and the toggles applied to
      `self.settings.shell` (about lines 10279–10287);
    - the preview's right column (about lines 7571–7725): `let mut toggled = [false; 4];`, the
      `sections` array (Info, Zoom, Histogram, Clipping, about line 7609), the `match section`
      that draws each, and the toggles applied (about lines 7713–7724);
    - `follow_inspector` (about line 7012): the inspector's and the preview's reads are asked for
      every frame there, with `inspector_subject` (the image), `column_open`, `in_preview` and
      `preview_info_shown(&shell)` (`preview.rs` about line 138: the preview's column open), and
      the waits joined into one `ctx.request_repaint_after`;
    - `draw_inspector_metadata` (about line 15011) and `draw_exif_rows`: the label style
      (`egui::RichText::new(…).weak()`, the grey of T363's hand check) and wrapping labels
      (`egui::Label::new(…).wrap()`); `PANEL_ROW_SPACING`. Labels are selectable by default in
      this program (only one label sets `.selectable(false)`, about line 14816), so a value can be
      selected and copied with Ctrl+C (A2-Q6).
  - The clipboard: `eframe` has the feature `clipboard` (workspace `Cargo.toml`), so
    `ui.ctx().copy_text(text)` puts text on the Windows clipboard; nothing in the program uses it
    yet.
  - T370's `MetadataCache::camera_data(path)` / `camera_data_request(paths, worker)`,
    `CameraAnswer`, `shown_groups`, `copy_text` and `camera_data_text.rs`, marked
    `#[cfg_attr(not(test), allow(dead_code))] // Used by T371.` — this task removes those marks
    for what it uses.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/main.rs`, `crates/pw-loupe/src/camera_data.rs` and
  `crates/pw-loupe/src/camera_data_text.rs` (only the dead-code marks, and the session state of
  point 3 if it is put there), `crates/pw-loupe/src/metadata.rs` (only the dead-code marks),
  `docs/test-inventory.md` (rule 12), and this task's own file (status and log).
- **Model:** Opus — the drawing in two places of `main.rs`, the per-frame request and session
  state, and the hand check follows it (README "Model": more than about four files, and a
  design left to the drawing).
- **What:**
  1. **Settings** (A-Q1): two keys `inspector_camera_data` and `preview_camera_data`, fields
     `inspector_camera_data: ColumnState` and `preview_camera_data: ColumnState` in
     `ShellSettings` with a doc comment ("The All Camera Data sections of the inspector and of the
     preview's column, ADR 0023 A-Q1, T371"), **default `Collapsed`** (A-Q1: collapsed at
     first), read and written as `preview_clipping` is (an unreadable value keeps the default and
     adds the same problem line, `bad("open or collapsed")`). Written on a line of their own
     right after the line with `preview_clipping` (about line 918), `inspector_camera_data`
     first. The one test literal that lists every field, `changed_shell` (about line 1616), sets
     both to `Open` (the non-default); the exact-text test (about line 1459) gets the new line.
     Every other `ShellSettings { … }` literal ends in `..` and needs no change.
  2. **The section in both places:** `BandSection::InspectorCameraData` and
     `BandSection::PreviewCameraData` (no band menu); in `draw_inspector`'s array after
     Metadata and before Histogram (return `[bool; 4]`; its caller and the toggles follow), and in
     the preview column's array after Clipping (`toggled` gets five entries). The title is
     `camera_data_text(&CameraDataText::Section)`. An open section draws, for the shown image
     (A2-Q4, as Info and Metadata do, the current image also when several are marked):
     - `None` from `camera_data(path)` → `Reading camera data …`;
     - `Failed(reason)` → `ReadError(reason)`'s text (also without ExifTool, A-Q9);
     - `Read(data)` → a row with the search box (`egui::TextEdit::singleline` with the hint
       `SearchHint`, `id_salt` `camera-data-search-inspector` or `camera-data-search-preview`,
       the width left of the button, in a right-to-left row with the button) and the `Copy`
       button (no hover text), which is enabled only when `shown_groups(&data, search)` is not
       empty (A2-Q3) and on a click calls `ui.ctx().copy_text(copy_text(&groups))` with every
       shown group, collapsed or not; then, when no group is shown and the data has groups, `No
       tags match the search.`; otherwise each shown group as a collapsible heading `heading`
       (`egui::CollapsingHeader::new(heading)` with `id_salt` of the place and the group's name
       and `.open(Some(!collapsed))` from point 3; a click on its `header_response` toggles the
       name in point 3's set), and in an open group its rows. **A row:** the name in the weak
       label colour (`RichText::weak()`) in a column of 40 % of the section's width and the
       value in the other 60 %, both wrapping (`egui::Label::new(…).wrap()` inside
       `ui.allocate_ui` / `ui.horizontal_top` of those widths, or an `egui::Grid` with
       `max_col_width` set from `ui.available_width()`: a plain `Grid` does not wrap, its
       `max_cell_size` is infinite). The section's other rows (Info, Metadata) put the label above
       the value; this section uses two columns because of its 300 rows (A2-Q6). The layout must
       not assume a fixed text width (rule 13). A `Read` with no groups at all shows nothing
       below the search row. Nothing can be edited (A-Q8). The search is run every frame (about
       300 rows; no delay).
  3. **Session state** (A2-Q1, A2-Q2), not saved: in `camera_data.rs` a
     `#[derive(Debug, Default)] pub(crate) struct CameraDataView { pub search: String,
     collapsed: Vec<String> }` with `pub(crate) fn is_collapsed(&self, group: &str) -> bool` and
     `pub(crate) fn toggle(&mut self, group: &str)`, and two fields on the app
     (`inspector_camera_view`, `preview_camera_view`; the app's struct literal about line 15738
     gets them). Every group is open at first; a group the user collapses stays collapsed for the
     session in that place, by its name, also for the next image. The search text stays when the
     image changes. `draw_inspector` gets a `&mut CameraDataView` parameter (it takes `shell` and
     `metadata` by shared reference, about lines 14875–14883), and the preview column's closure
     uses the preview's.
  4. **The reads:** in `follow_inspector`, the section is shown when (not in the preview, the
     right column open as `column_open` is, and `inspector_camera_data` open) or (in the
     preview, `preview_parts(&shell).column == Some(ColumnState::Open)` — not
     `preview_info_shown`, which also needs Info open — and `preview_camera_data` open); then
     `self.metadata.camera_data_request(image.as_deref().as_slice(), &mut self.metadata_worker)`
     with the image of `inspector_subject`, otherwise with `&[]`. Its wait joins the others in
     the one `ctx.request_repaint_after`.
  5. **Keys and focus:** while the search box has the keyboard focus, the keys typed go into it
     and none of the program's shortcuts acts. The key loop already skips shortcuts while
     `ctx.egui_wants_keyboard_input()` (about lines 10560–10562), but **Escape** would leak: the
     columns are drawn before the key loop, so when Escape takes the focus from the box, the same
     Escape reaches `FixedKey::ClosePreview` or `ClearMarking`. The command bar's search box
     avoids this with `self.search_took_key` (`draw_search_box` about lines 9849–9858, read about
     line 10467); the new box sets the same flag when it had the focus this frame and Escape or
     Enter was pressed, **OR-ing it in** (`draw_search_box` assigns it with `=`, so assign the
     new box's part after it or OR both). Escape leaves the box and **keeps its text** (A2-Q2;
     unlike the quick search, which clears it); Enter does nothing else. In the preview column,
     a click on Copy or a group heading counts toward the column's `clicked` (focus handed back,
     about lines 7700–7741); a click into the search box does not, or it would lose the focus at
     once.
- **Tests to add:**
  - `settings.rs`: both keys default to `collapsed` (missing from the file), are read and
    written as `open` and `collapsed`, an unreadable value keeps `Collapsed`; the existing tests
    that list every field and the written text are extended, not weakened.
  - `camera_data.rs`: `CameraDataView` starts with every group open and an empty search;
    `toggle` collapses a group and a second `toggle` opens it again; a collapsed name stays
    collapsed whatever data is shown next; two views are independent.
  - The drawing is checked by the owner's hand check (below); no test draws egui.
- **Hand check (the owner, after the commit; ADR 0023 §4):** in the inspector and in the
  preview, the section is collapsed at first and remembered after a restart, apart for the two
  places; an ILCE-1 ARW shows System, File, IFD0, ExifIFD, Sony, SR2…, Composite, then the
  others, with the counts; a value can be selected and copied with Ctrl+C; the search `focus`
  shows only matching rows and groups, and Copy pasted in a text editor gives those rows as
  `{group} {name}: {value}`; `zzz` shows "No tags match the search."; a collapsed group stays
  collapsed on the next image; stepping fast through images reads only where it stops; a rating
  set on a JPEG reads its rows again (`XMP-xmp Rating` changes); a binary value shows
  `(binary data, … bytes)`; while typing in the search box no shortcut acts, and Escape there
  leaves the box with its text kept, without closing the preview or clearing the marking; Copy
  with a group collapsed still copies that group's matching rows; the shown file renamed in
  Explorer gives "The camera data could not be read: …", and a file of another type renamed to
  `.arw` (on a copy) shows an `ExifTool` group with its `Error` at the top; another folder and
  Reload Folder read anew; the preview's section reads only while the preview's column is open;
  a read asked for while a template is applied to many images says "Reading camera data …" until
  the writes queued before it are done (reads wait behind earlier writes; expected).
- **Not in this task:** Info's rows (T372); a right-click menu on a row; exporting the list;
  reading the sidecar (A-Q3).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–13 (no user-visible string literal in
  the drawing code: every text from `camera_data_text.rs`). No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-11-29 | Blocked | Added (ADR 0023 A2, A-Q1, A-Q7, A-Q8, A2-Q1–A2-Q6); waits for T370. |
| 2026-11-29 | Blocked | Cold read: doable with the named files; no other file must change. Worked in: Escape would leak from the box to Close Preview / Clear Marking (the columns are drawn before the key loop), so the box sets `search_took_key` as the command bar's search does, OR-ed in, and keeps its text; which clicks hand the preview column's focus back; `draw_inspector` gets a `&mut CameraDataView`; a plain `egui::Grid` does not wrap, so the row layout is named (40 % / 60 %, both wrapping); `CollapsingHeader` with `.open(Some(…))` and the header's click toggling the set; the preview column's "open" is `preview_parts`, not `preview_info_shown`; settings: only `changed_shell` lists every field, a bad value adds a problem line, the keys' place in the file; the session state as `CameraDataView` in `camera_data.rs` with a test; the search run every frame without a delay. |
| 2026-11-29 | Blocked | Chain review (T369–T372): the hand check gets Copy of a collapsed group, the error texts (a renamed file, a damaged file's `ExifTool` group at the top), another folder and Reload Folder, the preview column's own reads, and a read behind a long template batch. The groups' collapsed state kept apart for the inspector and the preview (as the search box, A2-Q2): the reviewer's reading of A2-Q1, recorded in ADR 0023 §3.1. |
| 2026-11-29 | Open | T370 Done; cold read and chain review already in the log. |
| 2026-11-29 | Ready for review | Added both All Camera Data sections, their saved open states, independent searches and group states, and clipboard and keyboard handling. Workspace checks passed with 3086 tests passed and 118 ignored. Owner hand check pending. |
| 2026-11-29 | Done | Reviewed: matches points 1–5 and the tests listed (3 in `settings.rs`, 1 in `camera_data.rs`); the search box ORs `search_took_key` after the command bar's `=` (the bar is drawn before the columns), Escape keeps the text, a click in the box does not hand the preview column's focus back. Reviewer fixed two doc comments (the inspector field's comment named both sections; `draw_inspector`'s list lacked All Camera Data). `check.ps1` all OK (3086 passed, 0 failed, 118 ignored; no clippy warnings). One crate and seven files, so no extra review. No leftovers. The row layout and the search row's height are for the owner's hand check of A2. |
| 2026-11-29 | Done | Hand-check fix: the search row with Copy took the whole height left (a right-to-left layout centred vertically), so a large gap stood between the title and the first group; it is now one row high (`allocate_ui_with_layout` with `interact_size.y`). Owner confirmed the gap gone in a new build. `check.ps1` all OK (3086 passed, 0 failed, 118 ignored; no clippy warnings). |
| 2026-11-29 | Done | Owner's hand check of A2: every point approved, no further change (after the search row fix). |
