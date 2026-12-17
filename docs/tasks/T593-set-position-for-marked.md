# T593. ADR 0028 L5: Set Position for Marked, its question and its write — Open

- **Why:** ADR 0028 L5, §4.13, L5-Q3, L5-Q4, L5-Q7, L5-Q9–L5-Q13 (owner, 2026-12-17). The user
  right-clicks a place on the map and gives it to the marked images. This task makes the write that
  T594–T596 use: which images are written, the question, the batch, its faults and what the map
  shows after it. Chain: T593 (this task) → T594 → T595 → T596.
- **Crates:** `rawstride`, `rawstride-metadata` (a test only). **Files:**
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/metadata.rs`,
  `crates/rawstride/src/map_state.rs`, `crates/rawstride/src/map_draw.rs`,
  `crates/rawstride/src/map_text.rs`, `crates/rawstride/src/lib.rs` (the `pub use` of the new
  texts and items; `map_text` is private), `crates/rawstride/src/browse.rs` (point 8),
  `crates/rawstride/src/tabs.rs` (point 7), `crates/rawstride-metadata/src/reconcile.rs` (a
  test), `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — a batch write and a question followed over frames in the shell's largest file,
  two crates.
- **Looks like:** the question: the delete confirmation (`draw_delete_window`, an `egui::Modal`
  with Cancel focused first) with the check box of the metadata window's Apply to All Marked
  confirmation. The menu: the image right-click menu's items (`menu_entry`).
- **What:** (find functions by name; line numbers move)
  1. **The map with no position** (L5-Q15, owner, 2026-12-17): today `draw_map` disables
     the map's wheel, drag and buttons when no image of the tab has a position (`no_positions`), and
     always draws the fitted world. It now takes the wheel, the drag and the buttons as usual and
     keeps its view in `tab.map.view`; the text "No images with a position" stays until the first
     pin; Show All Places returns to the whole world. Only an open dialog disables it.
  2. **The map's right-click menu** (L5-Q4): `map_pointer`'s response already senses a secondary
     click. At the frame of a secondary click on the map where no pin is hit (`hit_pin` gives
     `None`, or no cluster build exists yet), the point under the pointer in the view drawn that
     frame (`MapView::to_world_point` of the pointer less the rectangle's corner) is kept in a new
     field of the main window, which lives while the menu is open and is cleared when it closes.
     The menu is opened only for such a click (a right-click on a pin opens nothing here; T594
     gives it its own menu), and not while a dialog is open. It has one item, a plain button with
     `set_position_for_marked_text()` (not `menu_entry`: a `Command` cannot carry the point),
     greyed when no image is marked (`tab.selection.marked_in(&tab.visible)` empty) or the point
     is outside the world (x or y outside 0..1). Choosing it gives the point (`to_lat_lon`) and
     the marked images to `ask_set_position`.
  3. **`ask_set_position(images: Vec<PathBuf>, latitude, longitude)`** (a method of the main
     window; T595 and T596 call it), the paths in the active tab's own form (not indexes, which a
     relisting can move): it leaves out, and counts, the offline ones (`offline_in`), the Missing
     ones (`filter_missing_targets`, which returns the kept paths and sets the status line itself:
     its count is the difference, and its status text is cleared when the question is asked, whose
     own line says it) and those without metadata support (`supports_rating`, as `apply_targets`).
     With none left the status line says why (`offline_message`, the Missing text, or the skipped
     files) and nothing more happens. The coordinates are written as plain signed decimals with
     six decimals, without altitude (L5-Q7). An image counts as **having another position** when
     the map knows it at another place (`tab.filter_values.position`: `At` more than 0.0001° away
     in latitude or longitude; `same_position` takes metadata `Position`s, so the same tolerance is
     applied to the floats) or does not know it (`Unknown`, `Unreadable`).
  4. **When to ask** (L5-Q3):
     - exactly one image given, writable, not having another position: written at once with
       `keep_other: true`, so a position it got meanwhile is kept;
     - exactly one image given, writable, having another position:
       `replace_position_question(name)` "{name} already has a position. Replace it?" with
       `Replace` and `Cancel`, no check box; Replace writes with `keep_other: false`;
     - otherwise: `set_position_question(n)` "Set the position of {n} images?" (singular for one),
       `others_have_position_text(k, n)` "{k} of the {n} images already have another position."
       when k > 0 with the check box `Leave their positions as they are`
       (`EditorText::LeavePositions`) ticked from the start (L1-Q9), the left-out lines
       (`offline_skipped_text`, `missing_skipped_text`, `EditorText::SkippedFiles`), and the
       buttons `Set Position` and `Cancel` (`EditorText::Cancel`'s text). Ticked, every image is
       written with `keep_other: true`; unticked, with `false`.
     The question is an `egui::Modal` drawn as `draw_delete_window` and called beside it in the
     frame (Cancel focused on the first frame; Escape or a click outside is Cancel; dropped when
     another tab becomes active), kept in the main window's own state, so T594 can add its removal
     question beside it. It counts in `dialog_open()` and `other_dialog_open()`, so the map, the
     keys and the menus are blocked under it and it never stacks with the delete confirmation.
  5. **The batch** (L5-Q9): `MetadataCache::start_position_batch(images: Vec<(PathBuf,
     Vec<Edit>)>)`, absolute paths, each image its own `write_edits` as `start_batch` sends them,
     no window image. A batch kind keeps it apart from a template batch: the status line's
     "Applying the template …" (`template_batch_progress`) and `take_template_batch_done` ignore
     it, and `take_position_batch_done` gives its `BatchSummary`. False while the editor's write or
     any batch runs; the status line then says `write_running_text()` "Metadata is being written.
     Try again when it is done." and nothing is written. `ask_set_position` checks the same
     (`batch_running()` or the editor's write) **before** asking, so the user never answers a
     question that is then refused. Like every batch it locks an open metadata window while it runs
     (accepted, as for a template batch).
  6. **Progress and faults** (L5-Q9): Tasks shows "Saving metadata: n of m" through
     `pending_writes` and `batch_progress`, which already count every editor batch. The batch's
     progress and end are polled with `request_repaint_after` as the template batch's are, so it
     never stalls until the mouse moves. At the end every line of the summary's `failed` and `kept`
     goes into Tasks' error list (`tasks.add_error`); nothing else is said when all succeeded. A
     failed image keeps its old pin.
  7. **Each pin moves when its file is written** (L5-Q9, L3-Q13): the filter reads wait while any
     batch runs, and `forget_iptc` keeps the old position until the new read, so today a pin would
     move only after the whole batch. The main window therefore keeps, per image of the position
     batch (by absolute path), what its pin becomes when its write succeeds, as a type T594 also
     uses: `PinAfterWrite::At { latitude, longitude }`, `PinAfterWrite::None` (T594) or
     `PinAfterWrite::Keep`. At each successful answer of **this batch's own** edit writes (not a
     rating's or a turn's answer for the same file, which `take_written` also gives), in `draw`'s
     loop over `take_written` after `forget_iptc`, it sets the tab's known position directly (a
     `Tabs` helper beside `forget_iptc`, going through `for_filter_path`, so a catalog tab's image
     is found as there). `At` is kept for an image written with `keep_other: false` or known
     without a position; `Keep` for one written with `keep_other: true` that had another position:
     its pin stays until the read after the batch, which shows what the file holds. The map is
     cleared when the batch is refused or ends. Accepted: an image known without a position that
     got one meanwhile and was kept by `keep_other: true` shows the written point until the read
     after the batch corrects it; a catalog relisting during the batch is corrected the same way.
  8. **"Show only images without a position"** (L5-Q12): an image that gets a position leaves the
     map strip (`strip_list`); nothing moves the current image then today. New code (in
     `browse.rs` or `map_state.rs`, where the known position is set) makes the next image of the
     strip current (the previous at the end) when the current image leaves the strip this way.
  9. **Exports** (L5-Q11, L-Q20): a position is written to originals only. An image the tab knows
     as the export of another (shown as its own image with View ▸ Show Exports as Own Images, the
     K8 pairing) is left out and counted with the files without metadata support; an export hidden
     under its original is never a target. A file changed outside RawStride meanwhile is read again
     as today (L4-Q8); nothing new.
  10. **Texts** (rule 13), in `map_text.rs`: `set_position_for_marked_text()`,
     `set_position_question(n)`, `replace_position_question(name)`, `others_have_position_text(k,
     n)`, `set_position_button_text()` "Set Position", `replace_button_text()` "Replace",
     `write_running_text()`. `docs/glossary.md`: the Map view's row gets every one of them, the
     menu item, the questions, their lines and buttons.
- **The test fixture** (T594–T596 use it too): the `MapWindow` fixture is extended to three or
  more images and to a catalog tab with an offline image, and built with a journal
  (`contact_sheet_with_journal`, as the tests of the safe write in this file are) so the real
  writes succeed; what was written is observed by reading the file back. A failing write is made
  by removing or locking a file after the question. Files with a camera Exif position, an added
  position and an added altitude are made in the test's folder with ExifTool, as the existing
  position tests make them. The per-answer pin update of point 7 is also tested directly, with
  constructed write answers for one image of a batch of three.
- **Tests to add** (through the right-click, the menu and the question, `reviewing.md` §6), with
  that fixture:
  - a right-click on the map's background with two images marked, then Set Position for Marked:
    the question names 2 images; Set Position writes each an `Edit::Position` with the point under
    the right-click within 1e-6 degrees, no altitude, `keep_other: true`; the item is greyed with
    none marked;
  - one marked image without a position: written at once, no question;
  - one marked image with another position (and one with a camera position): "Replace it?";
    Replace writes `keep_other: false`; Cancel and Escape write nothing;
  - three marked, one with another position: the line "1 of the 3 images …" and the box ticked;
    unticked, `keep_other: false` for all;
  - a catalog tab with one connected and one offline image marked: the question's offline line and
    only the connected one written; with only the offline one: the status line "Volume not
    connected." and no question; a file type without metadata support is counted and not written;
  - a batch already running: the status line's text before any question, nothing written;
  - a rating answer for an image of the batch before its position write answers does not move its
    pin;
  - an image with an added altitude, given a position from the map: the file has no altitude
    after the write (L5-Q7);
  - an export shown as its own image is left out and counted (point 9);
  - a failed write: its line is in Tasks' error list and its pin stays; the others are written;
  - after the write the pin is drawn at the new place, in a folder tab and in a catalog tab; in a
    batch of three, the first image's pin has moved while the others' writes are still unanswered;
  - while the question is open, a click on the map and a key do nothing;
  - a right-click on a pin opens no Set Position for Marked menu;
  - with "Show only images without a position" ticked the written current image leaves the strip
    and the next becomes current;
  - point 1 (L5-Q15): in a tab where no image has a position the wheel changes the zoom and the
    view is kept;
  - `reconcile.rs`: a file whose `exif:GPS*` in XMP has no altitude while the camera's Exif has
    one reads a position without altitude (L5-Q7).
- **Not in this task:** Remove Position and a right-click on a pin (T594); Set on Map… (T595); the
  drag (T596).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L5); waits for the owner's answer to L5-Q15 (point 1) |
| 2026-12-17 | Blocked | Cold read: `lib.rs`, `browse.rs` and `tabs.rs` added; the right-clicked point kept while the menu is open, the menu only off a pin, a plain button (not `menu_entry`); paths, not indexes; `filter_missing_targets`' count and status text; the tolerance applied to floats; the question in `dialog_open` and `other_dialog_open`, drawn beside the delete window, Cancel's text; the batch's repaint; **point 7 rewritten**: filter reads wait during a batch, so each pin is moved by setting the known position at each answer (L5-Q9 asks it per file); point 8 needs new code; the fixture extended; three tests added |
| 2026-12-17 | Blocked | L5-Q15 approved by the owner (point 1), written in ADR 0028 §4.14; L3-Q14 marked as changed. Waits for the chain review |
| 2026-12-17 | Blocked | Chain review: the fixture named (a journal so writes succeed, files read back, a failing write, made GPS files); the per-file pin update counts only this batch's own answers, after `forget_iptc`, with `PinAfterWrite` for T594, cleared at the end; `batch_running` checked before asking; exports left out (point 9, L5-Q11); the added altitude removed tested (L5-Q7); every text in the glossary. Waits for nothing more: Open with this commit |
