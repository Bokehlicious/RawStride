# T388. ADR 0020 C5: the Adjust Capture Time window and its menu item — Done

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
  13. **The camera's read** (added by the reviewer at the review, 2026-12-01; it adds to points 2 and
      3). The embedded time is kept in `tab.capture` and the camera in `tab.filter_values`, and the
      second can be gone while the first is kept: Reload Folder clears the filter values
      (`reload_active_tab`), and a file that leaves the list and comes back loses its own
      (`keep_unread_listed`). Opening therefore asks for a chosen image when its embedded time is
      not read **or** its filter values have no embedded summary (as `exif_wanted` tests), except
      those in flight; and `CaptureDialog::refresh` counts a listed image as read only when
      `tab.capture.is_read` is true **and** the embedded summary is there. The getter in
      `filter_values.rs` tells "no summary" from a summary without make and model (a failed read is
      a summary). Make the choice of paths a function of its own, so it is tested without a window.
  14. A way's own fields only (the owner, 2026-12-01, ADR 0020 C5-Q4): point 6's "no field is in
      error" means the fields of the chosen way and the time zone. The code already does this;
      test 9 is added.
  15. In `metadata.rs` the comment "T388 starts the batch …" above `start_capture_batch` is also
      removed (an exception to point 10). In `docs/test-inventory.md` the total on line 4 and its
      list of tasks are brought up to date.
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
  7. `main.rs` (point 13): a tab with two cameras, both reads recorded for every image, then
     `filter_values.clear()` (as Reload Folder): the function gives every chosen image, less one in
     flight; after `CaptureDialog::refresh` the window is still reading; after `record_capture` with
     each camera it is ready with the two groups and each one's count. The same for one image that
     left `files` and came back (`retain`): only that image is asked for, and it ends in its own
     camera's group. An image whose read failed (no summary values) is ready as "Unknown camera".
     The make, model and serial number each reach their own field of the `CameraKey`.
  8. `capture_window.rs`: two images of two cameras, the known time changed, and only the reference
     blocked, once because its camera is unticked and once because it has no time, while the other
     image could be shifted: `can_apply` is false and `apply` gives `None`.
  9. `capture_window.rs` (point 14): an error in a Shift field does not stop Apply in Known time, nor
     an error in the known time in Shift; a zone error stops both.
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
| 2026-12-01 | Ready for review | Points 1–12 and the tests done, started in one session and reviewed and finished in another. Fixed in the second: Cancel has a fixed id, so it keeps the focus when Apply appears after the reading; the window is fixed only when every image is read, also an unsupported one (`plan_shift` waits only for the writable ones; meanwhile "Reading capture times" counts all the images); a move or delete finishing behind the window also sets the arrival flag. Beyond the task's text: the arrival flag is also set when images leave the active tab (a relist); the wheel over the image and Reload Folder's key over the library column are blocked while the window is open; in a way, only its own fields' errors stop Apply. Not tested by a test: the drawing, the focus and keys in `main.rs` (by the hand check). The comments "T388 …" / "T389 …" above `start_capture_batch` and `capture_batch_progress` in `metadata.rs` are left (point 10). `check.ps1` all OK: fmt, personal data, cargo audit, test, clippy OK. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 7a3fb874fc9b916015a96dde75be55205d973c55; files 1e98e2275bce998aabcecc548ec9eec284c18e35b738987046d45f9961897629; unchanged during the run. The ignored run was not done (not needed by the task) |
| 2026-12-01 | Open | Reviewed and sent back (the owner's yes the same day). The reviewer's `.\tools\check.ps1`: all OK, 3223 passed, 0 failed, 122 ignored, `Mode: ordinary`, `PW_TESTDATA: set`, the same `HEAD` and `files` as the row above. The independent review of the diff found (confirmed by the reviewer in the code, not run): after F5, or for a file that left the list and came back, the window takes every such image as read without its camera, so it is in "Unknown camera" and can be shifted with the wrong group; nothing in the write stops it. The task's point 2 had the gap: points 13–15 and tests 7–9 added. Left: points 13 and 15 and tests 7–9; the rest of the code was found as written, no existing test weakened. The log's other additions are accepted. Known limits added (`known-limits.md`): an old XMP time while its read runs, long lists of left-out images. After the fix the changed parts are reviewed again |
| 2026-12-01 | Ready for review | Points 13 and 15 and tests 7–9 done (14 needed only test 9). `TabValues::camera` gives `None` without a summary; `capture_window_requests` (`main.rs`) chooses the paths; `CaptureDialog::refresh` counts a listed image as read only with its summary. New tests: three in `main.rs` (a reload, an image that left and came back, a failed read), two in `capture_window.rs` (a blocked reference; only the chosen way's fields and the zone). `metadata.rs`: the "T388 starts …" comment removed. `test-inventory.md`: the total and its list of tasks. `check.ps1` all OK: fmt, personal data, cargo audit, test, clippy OK; 3228 passed, 0 failed, 122 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 7a3fb874fc9b916015a96dde75be55205d973c55; files 1821136877407722dc436fbc9732d9770b379ed64a4b1caaadad61c01138d17d; unchanged during the run. The ignored run was not done |
| 2026-12-01 | Done | The changed parts reviewed again, no code change by the reviewer; the owner's yes the same day. Points 13 and 15 and tests 7–9 done as written. Seven temporary changes in the new parts (the camera not asked for, the reads in flight asked for again, the camera not waited for, make and model swapped, a shift made although the reference is blocked, a hidden field's error stopping the plan, a zone error ignored) each made at least one of this task's tests fail; the files were restored (`files` equal to the row above). The independent review read the version before the fix; the fix was reviewed by the reviewer. The reviewer's `.\tools\check.ps1`: all OK, 3228 passed, 0 failed, 122 ignored, `Mode: ordinary`, `PW_TESTDATA: set`, the same `HEAD` and `files` as the row above. No ignored run (none added, the safe write untouched). Not tested by a test: the drawing, the focus and the keys in `main.rs`, which are the hand check's. Leftovers: the two limits are in `known-limits.md`; the change-log line is written at T389's Done (C5-Q13). The hand check of C5 follows T389 |
