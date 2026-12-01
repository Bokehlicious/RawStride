# T389. ADR 0020 C5: the capture-time batch's status line, summary and Try Again — Done

- **Why:** ADR 0020 C5-Q6, C5-Q9, C5-Q10 and C5-Q12 (§3.5, the owner, 2026-12-01), C-Q10 and §2.7.
  While T386's batch runs the status line shows its progress; when it ends, the user gets either one
  status line or a summary window, with "Try Again" for the images that failed with an error. This
  is the chain's last task; the owner's hand check of C5 follows it. Chain T386 → T387 → T390 →
  T388 → T389.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/capture_summary.rs` (new, a module of
  the **binary**, declared `mod capture_summary;` in `main.rs` beside `mod metadata;`: the
  summary's lines and the retry rows, no egui), `crates/pw-loupe/src/metadata.rs` (only
  the dead-code attribute point 6 names), `crates/pw-loupe/src/main.rs` (the module, the
  status line, drawing the summary, Try Again), `crates/pw-loupe/src/capture_time_text.rs` (the new
  texts), `docs/glossary.md`, `docs/test-inventory.md` (rule 12), and this task's own file (status
  and log).
- **Model:** Opus — it ends a chain across the worker and the shell; a retry starts a new batch with
  kept `expected` values while other writes may run.
- **What the reviewer checked (2026-12-01, a code read and a cold read):**
  - `metadata.rs` is a binary module (`main.rs`, about line 179); `CaptureBatchDone`,
    `CaptureOutcome` (T386) and `StatusLine` (about line 277, `text` and `error`) are `pub(crate)`
    there, so the summary's logic is a binary module too.
  - `main.rs`: the template batch's part of the status line (`template_batch_status`, about line
    9572) is pushed in two places, the contact sheet's (about line 5196) and the preview's (about
    line 11029), both through `status_line_text`; its end (`finish_template_batch`, about line 9582)
    is taken every frame (about line 15463), also while another window is open, and puts a text in
    `self.message`. Its `rfd` box is **not** used here (C5-Q9). The key loop (about lines
    10536–10600) gives each dialog a branch that takes the keys; `dialog_open` /
    `other_dialog_open` (about lines 6670–6685) block `run_command` and the menu. The delete
    confirmation (`draw_delete_window`, about line 8879) is an `egui::Modal` with its button focused
    once by a kept id, `should_close()` closing it, and drawn only when no other dialog is open.
  - After T386: `capture_batch_progress()`, `start_capture_batch(rows, worker) -> bool` (false
    while another batch runs), `batch_running()`, `CaptureBatchDone { total, outcomes:
    Vec<(PathBuf, CaptureTimeChange, CaptureOutcome)> }` in the rows' order, `CaptureOutcome`
    (`Answered(CaptureTimeReport)`, `AlreadyShifted { found }`, `Failed(WriteError)`); the paths are
    absolute. After T387: `capture_done: Option<CaptureBatchDone>`. After T388:
    `capture_left_out: Option<CaptureLeftOut>` (`no_time`, `unsupported`, `shared_sidecar`,
    `out_of_range`).
  - C4's texts: `capture_report_text(name, change, report: &CaptureTimeReport)`,
    `capture_error_text(name, error)`, `capture_notice_text(notice)`, `no_time_count_text`,
    `unsupported_count_text`, `shared_sidecar_text`, `out_of_range_text`. "OK" is in the glossary.
- **What:**
  1. **The status line** while a capture batch runs: `capturing_text(i, n)`, "Changing capture times
     {i} of {n} …", from `capture_batch_progress`, pushed in both places the template batch's part
     is (contact sheet and preview) (C5-Q6).
  2. **The end** (C5-Q9), every frame as `finish_template_batch`: take `capture_done` and
     `capture_left_out` (both become `None`; a missing left-out counts as none left out) and decide:
     - when every image is written (`Answered(Written)` or `AlreadyShifted`), none has
       `DateCreatedChange::Left` or a notice, and none was left out: only `self.message` =
       "Capture time changed for {n} images" (one image: "Capture time changed for 1 image");
     - otherwise `self.message` = "{w} of {n} images changed" and a summary is kept to be shown.
  3. **The summary window**, an `egui::Modal` as the delete confirmation, shown when no other dialog
     is open (it waits otherwise), titled "Capture Times Changed", scrolling when long: first
     "{w} of {n} images changed" (`w` counts the written ones); then, in the rows' order, a line for
     each image that needs naming: `Answered` with `NoCaptureTime`, `Changed` or `OutOfRange` by
     `capture_report_text`, `Failed` by `capture_error_text`, each marked as an error (`StatusLine`
     with `error: true`, drawn in the error colour as the metadata window's failed lines); a
     `Written` with `DateCreatedChange::Left` by `capture_report_text`; each notice of a written
     image by a new `capture_notice_line_text(name, notice)`, "{file}: {notice}", one template
     (rule 13); then the `Answered(Unchanged)` count, "{u} images were already right" (when not 0);
     then the left-out images (`no_time_count_text`, `unsupported_count_text` when not 0, each
     `shared_sidecar_text` and `out_of_range_text`). Written images without a remark are counted,
     not listed. The file name is the path's file name, or the whole path when it has none. Buttons
     "Try Again" (point 4; shown only when an image has `Failed`) and "OK" (focused once when the
     window appears; Enter presses the focused button; `should_close()` closes). The window counts
     in `other_dialog_open`, and the key loop gets a branch for it that takes every key (Escape
     closes) as for the delete confirmation. A new result while it is shown replaces it.
  4. **Try Again** (C5-Q10): starts `start_capture_batch` with only the `Failed` images, each with
     the `CaptureTimeChange` it was sent with (its own `expected`) and the path as it was sent; the
     window closes and the new batch has no left-out images. A `Changed`, `NoCaptureTime` or
     `OutOfRange` is not retried (the user presses F5 and starts anew). Greyed while
     `batch_running()`, with "Wait until the other metadata writes are done" as its tooltip; should
     `start_capture_batch` still return false, the window stays open.
  5. **"Apply to All Marked" during a capture batch.** T386 makes `start_batch` refuse while a
     capture batch runs, and its caller in `main.rs` (about line 6011) then only clears
     `window.written`, so nothing would happen without a word. While `capture_batch_progress()` is
     `Some`, the metadata window's "Apply to All Marked" is greyed with point 4's tooltip.
  6. Point 2's step runs after T387's step in the same frame (which fills `capture_done`). Remove T386's
     dead-code attribute of `CaptureBatchDone::total` (`capture_batch_progress`'s went in T388), T387's of
     `capture_done` and T388's of `capture_left_out`.
  7. **The logic in `capture_summary.rs`:** from `CaptureBatchDone` and the left-out images, the
     choice between status line and window, the window's lines in order with their error mark
     (`StatusLine`), and the retry rows, as plain functions, so they are tested without a window.
     `main.rs` only draws and sends.
  8. **Texts** (rule 13), by functions in `capture_time_text.rs`, numbers formatted in the same
     function: `capturing_text`, "Capture time changed for {n} images", "{w} of {n} images
     changed", "{u} images were already right", the title "Capture Times Changed",
     `capture_notice_line_text`, "Try Again", "OK" and the tooltip of point 4. "Try Again" in
     `docs/glossary.md` (C5-Q12).
- **Tests to add:**
  1. `capture_summary.rs`: every image written with no remark and nothing left out gives the status
     line only; one `Left` Date Created, one notice, one `Unchanged` or one left-out image each
     gives the window, with the unchanged line after the per-image lines.
  2. `capture_summary.rs`: the lines come in the rows' order, the refused and failed ones marked as
     errors; an `AlreadyShifted` counts as written and is not listed.
  3. `capture_summary.rs`: the retry rows are exactly the `Failed` images with their own changes
     and paths, in order; none when there are none.
  4. `capture_time_text.rs`: each new text, singular and plural.
  5. `main.rs` (or `capture_summary.rs`, whichever holds the rule): "Apply to All Marked" is greyed
     while a capture batch runs and not otherwise.
- **Not in this task:** anything in `pw-metadata` or `metadata.rs` (T386) beyond point 6; the kept times (T387);
  the window (T388).
- **Rules:** `docs/tasks/README.md` rules 1–13; ADR 0020 §4 points 1–3 (no write engine's name or
  raw error text in a line shown); no `.unwrap()`, `.expect()` or unchecked indexing outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
  After the Done: an independent review of the chain's diff (C5-Q13), a `CHANGELOG.md` line, and
  the owner's hand check of C5 (ADR 0020 §4 C5's list, a Xiaomi JPEG rotated, DxO writing a shifted
  ARW's metadata).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added (ADR 0020 C5-Q1–C5-Q13, §3.5); waits for T388 |
| 2026-12-01 | Blocked | Cold read: `capture_summary.rs` is a binary module (`metadata.rs`'s types are not in the library), `lib.rs` taken off the list; T386's outcome keeps the report, so `capture_report_text` takes it directly; the notice line, the status texts and the tooltip named as functions; the status line's two places named; the summary is a modal with its own key branch, in `other_dialog_open`, shown when no other dialog is; Try Again greyed while a batch runs, stays open on refusal; `capture_left_out` (T388) taken with `capture_done`; file names defined |
| 2026-12-01 | Blocked | Chain review (in T386's log): "Apply to All Marked" greyed while a capture batch runs (point 5, test 5); the frame order after T387 and the dead-code attributes removed (point 6) |
| 2026-12-01 | Blocked | T390's chain review: `metadata.rs` on the list for point 6's attribute only; `capture_batch_progress`'s attribute is removed in T388 |
| 2026-12-01 | Open | T388 Done; the change-log line for C5 is written at this task's Done |
| 2026-12-01 | Ready for review | Points 1–8 and tests 1–5 done (9 new tests: 6 in `capture_summary.rs`, 3 in `capture_time_text.rs`; test 5 in `capture_summary.rs` as `apply_to_marked_enabled`, with a real `MetadataCache`). **A file outside the list:** `crates/pw-loupe/src/lib.rs`, only its `pub use capture_time_text::{…}` list, since `capture_time_text.rs` is a library module and `main.rs` reaches its texts only through it (the owner approved it, 2026-12-01). Choices: `{n}` in "{w} of {n} images changed" is `CaptureBatchDone::total` (the images sent, not the left-out ones); "{w} of 1 image changed" and "1 image was already right" for the singular; left-out lines are not marked as errors; a status-line-only result does not close a summary still shown, only a new summary replaces it; Enter with neither button focused closes the summary; the summary also blocks the raw wheel events as the delete confirmation does. `check.ps1`: fmt, personal data, audit, test, clippy all OK; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD bfe96c0ca312b5e4a9e5b9c65eebdc66643c38a2, files c87ed260ddb7f8931bae0b03baad30bb19b4d24209fde60c1398be31d5fd2331, unchanged during the run; 3237 passed, 122 ignored, 0 failed |
| 2026-12-01 | Open | Reviewed (the reviewer's own `check.ps1` all OK on the same `files` state, 3237 passed) and sent back. What is left: (1) **Test 1:** every case with a remark also holds an `Unchanged` image, which gives the window on its own, so `has_remark` is not tested. Add one batch with only a written image with `DateCreatedChange::Left`, one with only a written image with a notice, and one per kind of left-out image alone (`no_time`, `shared_sidecar`, `out_of_range`; `unsupported` is there), each giving the window. (2) **The batch's end is taken too late in the frame:** the slot is free from `poll`, so Apply or Try Again in that frame, drawn before `finish_capture_batch`, overwrites or clears the ended batch's `capture_left_out`, and Enter or Escape in the next frame closes a summary not yet drawn. Call `finish_capture_batch` after `draw` (after the `if self.in_preview()` block) and before `draw_import_dialog`, so before every window is drawn; update its comments and drop the repaint if it is not needed any more. (3) **The delete confirmation (the owner, 2026-12-01, ADR 0020 C5-Q9):** the one shown first stays. A summary waits while a delete confirmation already shown is up; a delete that becomes ready to ask while a summary is shown, or before its confirmation was drawn, waits for the summary. `delete_button` being `Some` while the step is `Confirming` says the confirmation was drawn, but a stale id of an earlier delete must not count (see to it that it is `None` when a new confirmation begins). The two must never wait for each other: `other_dialog_open` does not count a summary that waits for the confirmation, while `dialog_open` is true in both cases. Make the rule a plain function and test its cases. (4) **A dropped file or folder (the owner, 2026-12-01)** is not opened while there is a summary, as for the delete confirmation (the drop's condition in `draw`). `crates/pw-loupe/src/lib.rs` is on the list, for its `pub use` of the new texts only (the cold read wrongly took it off). For the Done, the reviewer's: a summary that waited behind the capture-time window can be replaced by the next batch's, with its Try Again, goes to `known-limits.md` |
| 2026-12-01 | Ready for review | The review's four points done. (1) A new test in `capture_summary.rs`: a written image with Date Created left alone, a written image with a notice alone, and `no_time`, `shared_sidecar` and `out_of_range` each alone give the window. (2) `finish_capture_batch` is called in `ui` right after `draw` (after the `if self.in_preview()` block), before `draw_import_dialog` and every other window; its repaint stays, since the status line was drawn earlier in the frame and shows the message only in the next one. (3) `summary_waits_for_delete(summary, delete_confirming, confirmation_drawn)` in `capture_summary.rs`, with a test of its cases; `main.rs` `capture_summary_waits` gives it `delete_button.is_some()`, `delete_button` is set to `None` when a new confirmation begins, `other_dialog_open` does not count a waiting summary and `capture_summary_shown` is false while it waits, so `dialog_open` is true in both cases and the two never wait for each other. (4) The drop's condition in `draw` also requires `capture_summary.is_none()`. 11 tests in all (8 in `capture_summary.rs`, 3 in `capture_time_text.rs`). `check.ps1`: fmt, personal data, audit, test, clippy all OK; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD bfe96c0ca312b5e4a9e5b9c65eebdc66643c38a2, files cdc1578b86e359455e2ed367cf99892918265ed9c07f9d93c0c7e1d9a7249377, unchanged during the run; 3239 passed, 122 ignored, 0 failed |
| 2026-12-01 | Done | The fix reviewed, no code change by the reviewer; the owner's yes the same day. The four points done as asked. The reviewer's `.\tools\check.ps1`: all OK, 3239 passed, 0 failed, 122 ignored, `Mode: ordinary`, `PW_TESTDATA: set`, the same `HEAD` and `files` as the row above. No ignored run (none added, the safe write untouched). Owner decisions in ADR 0020 C5-Q9 (the delete confirmation, a dropped file). Not tested by a test (`docs/test-inventory.md`): the drawing, the keys, Try Again's start, a dropped file, the status line's progress; the hand check covers them. Leftovers in `known-limits.md`: the six from the chain reviews (moved from C5's plan row), a waiting summary replaced by the next one, long lists in the summary. `CHANGELOG.md`: one line under Added. Left for C5: the independent review of the chain's diff (C5-Q13) and the owner's hand check |
