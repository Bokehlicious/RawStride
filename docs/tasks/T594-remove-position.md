# T594. ADR 0028 L5: Remove Position and the right-click on a pin — Open

- **Why:** ADR 0028 L5, §4.13, L5-Q4, L5-Q6 (owner, 2026-12-17). The user removes an added
  position from the Location section or the filmstrip's right-click menu, always after a question,
  as it cannot be undone; a right-click on a pin or a cluster marks its images and opens that menu.
  The write path and its faults are T593's. Chain: T593 → T594 (this task) → T595 → T596.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:**
  `crates/rawstride-metadata/src/worker.rs`, `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/metadata.rs`, `crates/rawstride/src/location_text.rs`,
  `crates/rawstride/src/lib.rs` (the `pub use` of the new texts), `crates/rawstride/src/shell.rs`,
  `crates/rawstride/src/shell_text.rs`, `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, a read and a question followed over frames.
- **Looks like:** the button: Show on Map and Copy in `draw_location_section`. The menu item: the
  items of `image_context_menu` (`menu_entry`). The question: T593's position question
  (`egui::Modal`, as the delete confirmation).
- **What:** (find functions by name; line numbers move)
  1. **The read knows the camera's position:** `rawstride_metadata::PositionRead`'s `Ok` gets a
     third value, the file's camera position (`metadata.camera_position().cloned()`, which holds
     only a usable one), set in `worker.rs`'s `read_positions` beside `has_xmp_gps()`. Every user
     and test that builds or takes the tuple changes only by the added value (`main.rs`'s
     `ApplyPlan::with_positions` and its tests, `metadata.rs`'s and `worker.rs`'s tests); a named
     struct instead of the 3-tuple is allowed if it reads better.
  2. **The command:** a new `Command::RemovePosition` (`shell.rs`), `command_text`
     `Remove Position` and a `run_command` arm (both exhaustive), no `KeyAction` (L5-Q13: Delete
     deletes files). Its targets are `key_targets_split`'s (the marked images, else the current
     one: unlike T593's menu, which needs marked images, Remove Position from the Location section
     acts on the current image when nothing is marked), the offline left out and counted, the
     Missing left out when the command runs (`filter_missing_targets`), the exports left out as
     T593 point 9. `command_enabled(&self)` (L5-Q6, with what is known without a read; Missing
     checked without `&mut`, as `catalog_image_missing` does; false while a batch or the editor's
     write runs): one target, the current image, whose Location state is `Position` with origin
     `Added` (a single target that is not the current image counts as several); or two or more
     targets of which at least one has a position on the map (`ImagePosition::At`, which has no
     source: several images with only camera positions give an enabled button, the read, and the
     status line of point 4, as the owner amended L5-Q6 on 2026-12-17). Otherwise greyed, with
     `on_disabled_hover_text`
     `remove_position_camera_hover()` "The camera's position is never changed." when the only
     target shows Source: Camera. `draw_location_section` and `draw_inspector` are free functions:
     their callers pass the enabled flag and the hover text in.
  3. **Where it is:** a button `Remove Position` in `draw_location_section`'s row after Copy, shown
     while the section shows a position (also Camera, greyed then); and an item at the end of the
     right-click menu of the map strip's cells only: `image_context_menu` (or
     `image_context_entries_for_tab`) gets a flag, true from the map strip's caller and false from
     the contact sheet's and the preview's.
  4. **The read and the question** (L5-Q6): the command opens the removal question at once, an
     `egui::Modal` beside T593's that counts in `dialog_open()` and `other_dialog_open()` (so
     nothing else starts meanwhile), showing `EditorText::ReadingPositions` and Cancel while it
     reads the targets' positions with `MetadataCache::request_positions`, its paths resolved to
     absolute with the working folder (`resolve_path`) and its results mapped back to the tab's
     paths the same way. Cancel or Escape then calls `cancel_positions`. `request_positions`
     refused (another read running, which the modal metadata window makes all but impossible):
     every image counts as one whose read failed, as `ApplyQuestion::ask` does. When the read has
     finished:
     - an image counts as **removed** when its read position is added (not the camera's: its
       source is not Camera and it is not the same as the read camera position by
       `same_position`, the rule of `position_origin`), or it has `exif:GPS*` that cannot be used,
       or its read failed; of those, **camera again** when the read camera position is there. An
       `exif:GPS*` equal to the camera's is not counted: removing it shows nothing new, and the
       button is greyed for it as Camera;
     - none removed: no question; the status line says `no_added_position_text()` "None of these
       images has an added position.";
     - otherwise the question, always, also for one image: `remove_position_question(n)` "Remove
       the position of {n} images?" (singular for one), the line
       `camera_shown_again_text(k)` "The camera's position is shown again for {k} of them." when
       k > 0, T593's lines for images left out (offline, without metadata support, Missing), and
       the buttons `Remove Position` and `Cancel`, Cancel focused first; Escape or a click outside
       is Cancel.
  5. **The write:** Remove Position starts T593's position batch with `Edit::Position { position:
     None, keep_other: false }` for each removed image, and nothing for the others; progress,
     faults and the pins as T593 points 6–8, and checked for a running batch before the question as
     T593 point 5. For T593 point 7 the pin after a successful answer is `PinAfterWrite::None` for an
     image without a camera position; `PinAfterWrite::Keep` for one with a camera position, which
     keeps its pin until the read after the batch shows the camera's. A right-click on a pin has
     marked its images (point 6) also when the question is then cancelled, by design.
  6. **The right-click on a pin or a cluster** (L5-Q4): in `draw_map` (its `commands` parameter
     now used), at the frame of a secondary click, `hit_pin` decides which menu opens and the
     choice is kept while the popup is open: on a pin, its images are marked as a primary click
     marks them (`click_group` without Ctrl: the first becomes current, all marked) and the map
     strip cells' right-click menu (point 3, with Remove Position) opens at the pointer; off a pin,
     T593's map menu. Before the clusters are built, a right-click counts as off a pin (accepted).
  7. **Texts** (rule 13), in `location_text.rs`: `remove_position_label()` (also for
     `command_text`), `remove_position_camera_hover()`, `no_added_position_text()`,
     `remove_position_question(n)`, `camera_shown_again_text(k)`. `docs/glossary.md`: the Location
     section's row and the map strip's right-click menu.
- **Tests to add** (through the button, the menu and the question, `reviewing.md` §6):
  - `worker.rs`: a file with camera GPS and an added position reads the camera flag true; one with
    only an added position, false;
  - `main.rs` with `MapWindow`: the button is enabled for an Added position and greyed with the
    hover text for a Camera one; with several marked it is enabled when one has a pin;
  - Remove Position on one image with an added position asks, also for one image; Remove writes
    `Edit::Position { position: None, .. }` to it; Cancel and Escape write nothing;
  - with three marked, two added (one over a camera position) and one camera only: the question
    says 2 images, "shown again for 1 of them", and only the two are written;
  - all three camera only: no question, the status line's text;
  - a right-click on a cluster marks its images and the menu holds Remove Position; the contact
    sheet's right-click menu does not;
  - an image whose `exif:GPS*` equals the camera's: the button is greyed, and among several marked
    it is not counted as removed;
  - Cancel while the positions are read cancels the read and writes nothing;
  - a file removed between the question and the write: its line is in Tasks' error list and the
    others are written;
  - a catalog tab with an offline image marked with a connected one: only the connected one is read
    and written, and the question names the left-out one;
  - the existing `ApplyPlan` tests change only by the added value and pass.
- **Not in this task:** setting a position (T593, T595, T596).
- **Rules:** `docs/tasks/README.md` (rules 13 and 14). No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (ADR 0028 L5); waits for T593 |
| 2026-12-17 | Blocked | Cold read: `lib.rs` added; the third value is the camera position itself, and the tuple's users and tests change only by it; the removal rule follows `position_origin`, so an `exif:GPS*` equal to the camera's is neither enabled nor counted; the enabled flag and hover passed in by the callers (`on_disabled_hover_text`), Missing checked without `&mut`; the question opens at once while reading, as a dialog, with Cancel cancelling the read and `QueueFull` handled; the menu choice kept from the click, clusters not built counted as off a pin; the strip-only menu through a flag; `command_text` and `run_command` arms; three tests added |
| 2026-12-17 | Blocked | Chain review: the targets (`key_targets_split`, unlike T593's menu) and the read's absolute paths stated; a refused read counts every image as failed, as `ApplyQuestion::ask`; a running batch checked before asking and in `command_enabled`; `PinAfterWrite` from T593; a vanished file tested. **Asked of the owner (L5-Q6):** with several targets the map has no source, so several images with only camera positions give an enabled button and the status line "None of these images has an added position." instead of a greyed button |
| 2026-12-17 | Blocked | The owner approved the several-image rule of point 2 as an amendment of L5-Q6 (ADR 0028 §4.14) |
| 2026-12-17 | Blocked | Waits also for T597 (owner, 2026-12-17): the tests that fail now and then are fixed first |
| 2026-12-17 | Blocked | T593 done; waits for T597 |
| 2026-12-17 | Open | T597 done |
