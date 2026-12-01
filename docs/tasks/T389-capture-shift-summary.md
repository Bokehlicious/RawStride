# T389. ADR 0020 C5: the capture-time batch's status line, summary and Try Again — Open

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
