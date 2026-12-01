# T388. ADR 0020 C5: the Adjust Capture Time window and its menu item — Open

- **Why:** ADR 0020 C5-Q1–C5-Q6 and C5-Q12 (§3.5, the owner, 2026-12-01), with C4's logic
  (`capture_shift.rs`, T384) and texts (`capture_time_text.rs`, T385). This task adds Image ▸
  "Adjust Capture Time…", the modal window that gathers the chosen images, waits for their capture
  times, lets the user give a shift or a known time and a zone, shows C4's list and sentences, and on
  Apply starts T386's batch. Chain T386 → T387 → T390 → T388 → T389.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/capture_window.rs` (new, a library
  module: the window's state and logic, no egui, no file access), `crates/pw-loupe/src/lib.rs` (the
  module and its exports), `crates/pw-loupe/src/main.rs` (gathering, drawing, keys, Apply),
  `crates/pw-loupe/src/metadata.rs` (only the dead-code attributes point 10 names),
  `crates/pw-loupe/src/shell.rs` (the command and the menu), `crates/pw-loupe/src/shell_text.rs`
  (the command's text), `crates/pw-loupe/src/capture_time_text.rs` (the window's new texts),
  `crates/pw-loupe/src/filter_values.rs` (only a getter for an image's make, model and serial
  number), `docs/glossary.md`, `docs/test-inventory.md` (rule 12), and this task's own file (status
  and log).
- **Model:** Opus — more than about eight files, and a window whose values arrive late and must be
  kept fixed once shown (the README's state case). One layer; the files are split by role only.
- **What the reviewer checked (2026-12-01, a code read and a cold read):**
  - `metadata.rs` is a module of the binary (`main.rs`: `mod metadata;`), so only `main.rs` calls
    `start_capture_batch`; `capture_window.rs` is in the library and cannot use `metadata.rs` or
    `main.rs`'s private `resolve_path` (about line 13082).
  - `shell.rs`: `pub enum Command` (about line 771), `MENUS` with the Image menu (Rotate Left and
    Rotate Right about line 1228, then a separator and `ToggleMode`), `IMAGE_CONTEXT_MENU`;
    `Command::acts_in` already gives `Where::Both` by default; the test
    `the_image_menu_begins_with_rating_and_label_then_the_rotate_items` (about line 2171).
    `shell_text.rs`: `command_text` (about line 650).
  - `main.rs`: `command_enabled` (about line 9240); `run_command` (about line 9356) does nothing
    while `dialog_open()` (about line 6670: `other_dialog_open()` or the delete confirmation), and
    the menu bar is blocked by `dialog_open()` (about line 15376). **Keys are not:** the key loop
    (about lines 10536–10600) has a branch per dialog that takes the keys (`continue`), and the
    others go to `key_map_action`, which rates, rotates, closes the tab (Ctrl+W) and so on. The
    dropped-file guard (about line 10447) names the dialogs one by one; so does
    `open_window_shown` (about line 6693). The delete confirmation (`draw_delete_window`, about
    line 8879) is an `egui::Modal` whose `should_close()` (Escape or a click outside) is Cancel,
    with the focus put on its button once by a kept id. `key_targets()` (about line 7999) gives the
    chosen images as tab paths in the shown order (`Selection::targets` with `tab.visible`; in the
    preview only the current image). `request_captures` (about line 2999) asks the capture reader
    for every path given, without filtering; `capture_requests` filters by
    `!tab.capture.embedded_read(p) && !capture_in_flight.contains(p)`. `filter_window_tab_matches`
    (about line 474) identifies a window's tab by index and folder. `CAPTURE_POLL_INTERVAL` (about
    line 223).
  - A tab keeps both reads in `tab.capture` (`CaptureTimes::is_read`, `get`). The make, model and
    serial number come with the embedded read into the tab's filter values (`TabValues`, its
    private entries' `embedded: Option<ExifSummary>`, which has `make`, `model`,
    `serial_number`; after a failed read it is `Some(ExifSummary::default())`). No getter exists.
    An image whose XMP read cannot run already completes with `None` (`capture_unread`,
    `fail_added`), so it counts as read.
  - C4: `ShiftImage`, `camera_groups`, `CameraKey`, `parse_shift_field`, `shift_seconds`,
    `shift_parts`, `parse_known_time`, `known_shift`, `parse_zone`, `plan_shift(images, tab_files,
    unticked, shift, zone)` (`ShiftPlan::Reading` / `Ready(ReadyShift)`, `can_apply`),
    `known_time_reference` (on a plan with shift 0); the texts `camera_group_text`,
    `reading_capture_times_text`, `shift_text`, `shift_field_error_text`, `known_time_error_text`,
    `zone_error_text`, `known_time_block_text`, `shift_row_text(name, old, new, zone)` (it formats
    the times itself), `more_rows_text` (`SHIFT_LIST_LIMIT` = 10), `shift_count_text(images,
    sidecars, image_files)`, `image_files_changed_text`, `date_created_rule_text`,
    `unchosen_partners_text`, `no_time_count_text`, `unsupported_count_text`,
    `shared_sidecar_text`, `out_of_range_text`. "known time" is already in `docs/glossary.md`.
  - After T386: `MetadataCache::start_capture_batch(rows, worker) -> bool` (absolute paths; false
    while another batch runs) and `batch_running()` (true for every kind of batch).
- **What:**
  1. **The command.** `Command::AdjustCaptureTime`, text "Adjust Capture Time…" (`command_text`),
     in the Image menu right after `RotateRight`, before its separator, without a key; not in
     `IMAGE_CONTEXT_MENU`; acting in both views. `command_enabled`: true when `key_targets()` is not
     empty, `metadata.batch_running()` is false and `capture_rereads_in_flight()` (T387) is false
     (C5-Q1). Update the Image menu test.
  2. **Opening.** `run_command` opens the window with `key_targets()` (the chosen images as tab
     paths, in the shown order; C4-Q1), the tab's current image as the known time's reference, and
     the tab's index and folder. The window keeps them; it does not follow a later change of marks.
     The embedded reads not yet read or in flight are asked for at once (`request_captures`, the
     paths filtered as `capture_requests` filters); the XMP reads come with the folder read as now.
  3. **Reading** (C5-Q3, C4-Q3). While `plan_shift` gives `Reading`, the window shows only
     `reading_capture_times_text` and Cancel. The `ShiftImage`s are gathered from the tab again
     only on a frame where a capture read has arrived: set a flag in `follow_sort`'s reader loop for
     each answer recorded (an answer T387 drops sets none) and when `deliver_capture_reads`
     delivered anything, and take it in the window's step. While
     reading, a frame is asked for after `CAPTURE_POLL_INTERVAL`. An image no longer listed in the
     tab counts as read, without a time.
  4. **Fixed values** (C5-Q2). On the first frame where every image is read, the `ShiftImage`s and
     the tab's file list (`plan_shift`'s `tab_files`) are fixed in the window, and `camera_groups`
     is made once from them. Nothing later (a read, the folder watcher, a write) changes the
     window's images, files, values or groups. All groups start ticked; the unticked ones are kept
     as `CameraKey`s from these fixed images.
  5. **The plan, made again only on change** (C5-Q4). `plan_shift` (and, for Known time,
     `known_time_reference` on a plan with shift 0 and no zone) is called when the window becomes
     ready and when a field, the way, Forwards/Backwards or a tick changes; its result is kept and
     drawn from.
  6. **The window's content** (C5-Q4, C5-Q5), an `egui::Modal` as the delete confirmation, from the
     top: the title "Adjust Capture Time"; the cameras, each with a check box and
     `camera_group_text` (shown also for one camera); the way, "Shift" or "Known time" (radio
     buttons); for Shift, "Forwards" and "Backwards" (radio buttons) and the fields "Days", "Hours",
     "Minutes", "Seconds" (`parse_shift_field`; a field that does not parse shows
     `shift_field_error_text` beside it), then the shift as `shift_text`; for Known time, one field
     that starts with the reference image's time in `YYYY-MM-DD hh:mm:ss` form, or empty when the
     reference has none (`known_time_error_text` when it does not parse; not refilled when ticks
     change), then the computed shift as `shift_text`; when the reference is blocked,
     `known_time_block_text` instead. Switching ways keeps both ways' fields. Then "Time zone" with
     the hint "for example +02:00" (`parse_zone`, `zone_error_text`). Then, for a `Ready` plan: the
     first `SHIFT_LIST_LIMIT` rows by `shift_row_text` (the file name, the row's old and new time,
     the zone), `more_rows_text` for the rest; the left-out lines (`no_time_count_text` and
     `unsupported_count_text` when not 0, each `shared_sidecar_text` and `out_of_range_text` by
     file name); `shift_count_text`; `image_files_changed_text` when `image_files` > 0;
     `date_created_rule_text`; `unchosen_partners_text` when `unchosen_partners` > 0. Last
     "Apply" and "Cancel". Apply is greyed unless the plan is `Ready`, `can_apply()`, no field is in
     error, the Known-time reference is not blocked (in that way), `batch_running()` is false and
     `capture_rereads_in_flight()` is false.
     Cancel gets the focus once when the window opens; Enter presses the focused button (as in the
     delete confirmation); `should_close()` (Escape or a click outside) cancels. Texts wrap; the
     list scrolls when it is taller than the window allows.
  7. **Modal.** While the window is open: it counts in `other_dialog_open` (so `run_command` and the
     menu do nothing), the key loop gets a branch for it as for the delete confirmation (Escape
     cancels; every other key is taken and does nothing, so Ctrl+W cannot close its tab), and the
     dropped-file guard and `open_window_shown` name it beside the other dialogs. If its tab no
     longer matches (index and folder, as `filter_window_tab_matches`), the window closes without
     writing.
  8. **Apply** (C5-Q6). `capture_window.rs` gives the plan's rows (tab path and `change`, each its
     own `expected`) and the left-out images; `main.rs` makes each path absolute with the current
     directory as `resolve_path` does (when the current directory cannot be read, nothing is sent
     and the status line shows `path_resolution_error_text`, as for the other writes) and calls
     `start_capture_batch`. When it returns true, the window closes and the left-out images are
     kept in a new app field `capture_left_out: Option<CaptureLeftOut>`, where `CaptureLeftOut`
     (in `capture_window.rs`) holds `no_time: usize`, `unsupported: usize`,
     `shared_sidecar: Vec<PathBuf>` and `out_of_range: Vec<PathBuf>` (tab paths, used for their
     names), for T389's summary (marked as allowed dead code until T389, with a comment). When it
     returns false the window stays open and nothing is sent.
  9. **The window's logic in `capture_window.rs`:** the state (images, files, reading or fixed,
     fields, way, ticks, the kept plan) and the functions that change it, so points 3–5 and 8 are
     tested without a window. `main.rs` only gathers the values, draws and sends.
  10. Remove the dead-code attributes of the items this task begins to use (`start_capture_batch` and
      `capture_batch_progress` from T386, `capture_rereads_in_flight` from T387); in `metadata.rs`
      nothing else is changed.
  11. **Texts** (rule 13): every new text of the window (title, ways, directions, field labels, the
      zone's hint, Apply, Cancel) by a function in `capture_time_text.rs`; Forwards and Backwards in
      `docs/glossary.md` beside the other capture-time terms (C5-Q12).
  12. **Frames while the batch runs.** The metadata worker does not wake the window, so while
      `capture_batch_progress()` is `Some` or `capture_rereads_in_flight()` is true a frame is asked
      for after `WINDOW_POLL_INTERVAL`, beside `finish_template_batch` in the frame (as for the
      template batch), so the batch and its rereads go on without a mouse move.
- **Tests to add:**
  1. `shell.rs`: the Image menu has Adjust Capture Time after Rotate Right, no key, not in the
     right-click menu, acting in both views.
  2. `capture_window.rs`: reading → ready when the last read arrives; the images, files and groups
     do not change after ready when a value given later differs; an image gone from the tab counts
     as read without a time.
  3. `capture_window.rs`: the plan is made again on a field, way, direction and tick change and not
     when nothing changed (shown by a counter of plans made).
  4. `capture_window.rs`: Known time starts with the reference image's time, or empty without one; a
     blocked reference keeps Apply off; switching ways keeps the fields.
  5. `capture_window.rs`: Apply gives the rows with their tab paths and their own `expected`, and
     the left-out images; a field in error or `nothing_to_change` gives no Apply.
  6. `capture_time_text.rs`: each new text.
- **Not in this task:** the batch (T386), the kept times after the answers (T387), the summary, Try
  Again and the status line while the batch runs (T389).
- **Rules:** `docs/tasks/README.md` rules 1–13; ADR 0020 §4 point 3; no `.unwrap()`, `.expect()` or
  unchecked indexing outside tests; drawing code holds no user-visible string literal.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  The reviewer has the diff reviewed independently before asking the owner to approve (more than
  about eight files; README "An extra code review").

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (ADR 0020 C5-Q1–C5-Q13, §3.5); waits for T387 |
| 2026-12-01 | Blocked | Cold read: keys are not blocked by `other_dialog_open`, so the key loop gets a branch and the drop guard and `open_window_shown` name the window; the chosen images by `key_targets()` (shown order); `request_captures` filtered by the caller; an arrival flag named; `tab_files` fixed with the images; the tab by index and folder; Apply's paths resolved in `main.rs` (binary), the left-out type and field named; `should_close` and Enter as the delete confirmation; Apply greyed while a batch runs; the Known-time field's start and the reference plan's zone fixed; `shift_row_text` formats the times itself; `command_text`'s line corrected; only Forwards and Backwards new in the glossary |
| 2026-12-01 | Blocked | Chain review (in T386's log): the menu item and Apply wait for `capture_rereads_in_flight` (T387); the menu item needs a non-empty `key_targets()`; a dropped reader answer sets no arrival flag; dead-code attributes removed (point 10); an independent review of the diff before approval |
| 2026-12-01 | Blocked | T387 Done; waits for T390 (the answers for images of a tab that is not active, found in T387's review) |
| 2026-12-01 | Blocked | T390's chain review: frames while the batch or its rereads run (point 12); `metadata.rs` on the list for point 10's attributes only |
| 2026-12-01 | Open | T390 Done |
