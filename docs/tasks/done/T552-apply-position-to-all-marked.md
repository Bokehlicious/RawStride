# T552. Apply to All Marked gives the other images the position — Done

- **Why:** ADR 0028 L1, the last task of the chain T546 → T547 → T548 → T549 → T550 → T551 →
  T552. A position changed in the metadata window goes to the other marked images only after a
  confirmation that says how many already have another position and offers to leave them
  (ADR 0028 L1-Q5, L1-Q9). Until this task, Apply to All Marked never sends the position (T550).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/editor.rs`,
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/metadata.rs`,
  `crates/rawstride/src/lib.rs` (re-exports), `docs/glossary.md`, `docs/test-inventory.md`.
  The `#[allow(dead_code)] // used by T552` that T551 put in `metadata.rs` is removed.
- **Model:** Opus — a state that waits for a read in the background, with Cancel, before a batch
  write.
- **Looks like:** the Apply to All Marked confirmation in the window's bottom panel as it is
  today (`ui.label` lines, `ui.button` Write and Cancel). The progress line as the window's own
  "Writing {current} of {total} …" (`EditorText::Writing`); waiting for a read before a
  confirmation as the capture time window does ("Reading capture times: {read} of {total}",
  `ShiftPlan::Reading`). The check box with `with_field_border(ui, |ui| ui.checkbox(…))`, as
  `draw_window_field` draws one, in a call of its own (that code is tied to `EditorField`).
- **What:** (find functions by name; line numbers move). "The position" is T546's
  `Metadata::position()`; "the same position" is T546's `same_position`.
  1. **The batch's edits (`editor.rs`).** `BatchEdits::others` gets T547's `Edit::Position` when
     the window's position changed (T550's rule: a line's text differs from the read one), after
     any Location Created edit. T550's rule that a change of only the position does not enable
     Apply to All Marked is removed, and its test changes to expect the button enabled (say so in
     the report). The question line and the Changed / Emptied lines already name the position
     (T550 point 9). Images whose position is the same position as the new one are written too
     (made equal), and not counted below.
  2. **The confirmation's state (`main.rs`).** `window.apply_question` holds either today's
     `ApplyPlan` or, when the batch holds `Edit::Position`, a reading state: the batch, the other
     marked images with metadata support, and T551's read. Choosing Apply to All Marked then
     starts T551's read and the bottom panel shows a progress line ("Reading positions: 120 of 400
     images") and Cancel, no Write. The reading state counts as asking (the window's keys and
     buttons are ignored, as today). While the read runs, the metadata worker's other requests
     wait behind it, reads too, and a submit past its queue of 8 is refused (accepted, owner,
     2026-12-13, ADR 0028 L1-Q5): this task starts nothing else on the worker while it waits. Cancel, Escape, `close_metadata_window` and
     `follow_catalog_metadata_window` cancel the read and close the question; nothing is
     written and the form keeps its unsaved edits. When the read is finished, the plan is made
     and the confirmation shows its lines and buttons. Without `Edit::Position` in the batch
     nothing changes: no read.
  3. **The lines (`editor.rs`, a function beside `apply_confirmation`, re-exported from
     `lib.rs` as `apply_confirmation` is).** Its inputs are the batch, `n` (the other images
     with support) and `k`:
     - the position set: "<k> of the <n> other images already have another position.", where
       "another position" is a position that is not the same position as the new one, from any
       source (the camera's too, L-Q3: never overwritten silently), and an image whose position
       could not be read counts as having another;
     - the position emptied: "The position is removed from <k> of the <n> other images.", where
       `k` counts the images whose position source is `Xmp` or `LocationCreated`, those with
       `exif:GPS*` that is not usable (T551's `has_xmp_gps`, which T547 removes), and an image
       whose position could not be read; an image with only the camera's position is not changed
       (L1-Q4, T547) and not counted;
     - either line is left out when `k` is 0. Singular and plural inside the same function
       (`README.md` rule 13); every text in `editor.rs`, entered in `docs/glossary.md`.
  4. **The check box (L1-Q9).** With the position set and `k` above 0, the confirmation has the
     check box "Leave their positions as they are", ticked when the confirmation opens. Ticked:
     every other image's `Edit::Position` has `keep_other: true`; not ticked: `false`. Emptied:
     no check box, `keep_other: false`. The window's own image always gets its position
     (`this_image` is unchanged).
  5. **At the write.** Write goes to `start_batch` as today; one file failing does not stop the
     others, and the errors are shown as today. `keep_other` is checked again by `apply_edit` on
     the file as it is when it is written (T547), so an image that got a position between the
     read and the write is left too.
  6. The comments of `ApplyPlan`, `apply_allowed` and `BatchEdits::others` say the new rule.
- **Tests to add:**
  - with `FakeSubmit` (T551), through the confirmation's state functions and `ApplyPlan`, as the
    always-run Apply to All Marked tests do: a changed position with four marked images, two with
    another position (one the camera's), one with the same position within 0.0001°, one
    without: the read is asked for the three others; the line says 2 of 3; the box is ticked;
    Write gives `keep_other: true` to all three; with the box cleared, `false`; an emptied
    position counts only XMP positions and read errors; Cancel, Escape and closing the window
    during the read write nothing and keep the form's edits; a read error counts as another
    position; a batch without a position change asks for no read and shows today's lines; the
    question and Changed / Emptied lines name the position; singular and plural of both lines.
  - one test through the window's command as the existing fixture tests do
    (`click_label("Apply to 3 Marked")`, then `"Write"`; skipped without test data): a
    position written to three copies, one of which keeps its own with the box ticked.
- **Not in this task:** setting a position on the map (L5); a position in templates (L1-Q6);
  undoing a batch.
- **Rules:** `AGENTS.md`; `README.md` rules 13 and 14.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  and this task file. Then the owner's hand check of L1 (plan row L1), among others: a position
  opened in another program; an altitude below sea level; a RAW without an `.xmp`; several
  marked images with and without a position, with the box ticked and cleared; Cancel during a
  long read, then Apply to All Marked again; a place edit on an image with only the camera's
  position (no position written); an image with only unusable `exif:GPS*`; the info panel's
  conflict when `exif:GPS*` and Location Created differ; the catalog's new read (T548).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T551) |
| 2026-12-13 | Blocked | Cold read: the confirmation's state with a reading phase written out, and its cancel points (Cancel, Escape, `close_metadata_window`, `follow_catalog_metadata_window`; Previous / Next cannot happen while asking); the Looks like line names the window's "Writing …" line and the capture time window's reading; the position in the question and Changed / Emptied lines; read errors and `k` = 0 for both lines; the tolerance from T546; the tests through `FakeSubmit` and the state functions, plus one fixture test; `lib.rs` added |
| 2026-12-13 | Blocked | Waits for T553 too: until then a metadata template writes the camera's position, which this task would count as the user's |
| 2026-12-13 | Blocked | T553 is done; waits only for T551 |
| 2026-12-13 | Blocked | T551's review: point 2 says that the worker's other requests wait behind the read and that this task starts nothing else on the worker meanwhile (owner, 2026-12-13, ADR 0028 L1-Q5) |
| 2026-12-13 | Open | T551 is done; the cold read and the chain review (T546's log) are done |
| 2026-12-13 | Ready for review | Done as written. `BatchEdits::others` ends with the position edit; `ApplyQuestion` (reading or asking) in `main.rs`, `apply_position_line` in `editor.rs`. T550's tests changed to expect the position sent and Apply enabled: `a_position_edit_prompts_on_leaving_and_enables_apply_by_itself` (main.rs), `batch_names_position_once_and_sends_it_to_the_other_images_after_the_places` (editor.rs). Two fixture tests read the plan through the test-only `ApplyQuestion::plan`. 7 new tests. check.ps1: all OK, 4338 passed, 0 failed, 142 ignored, no clippy warnings. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 8143a1c, files 281fdd16…, unchanged during the run |
| 2026-12-13 | Done | Review: the diff follows points 1–6 and the tests asked for; Looks like followed (the bottom panel's labels and buttons, the check box in `with_field_border`). No extra code review needed (one crate, four code files). The reviewer's `.\tools\check.ps1`: all OK, 4338 passed, 0 failed, 142 ignored, no clippy warnings; Mode: ordinary; PW_TESTDATA: set; the fixture test `applying_a_position_to_all_marked_leaves_another_with_the_box_ticked` ran. No ignored tests added or changed. Left in this log (theoretical): when the read cannot be started (the worker's queue full), the confirmation is asked at once with every other image counted as unread, so its line may overstate the count; the box is then ticked, so nothing is overwritten. Same coordinates with another altitude count as the same position (ADR 0007 §6.7) and get the new altitude. `CHANGELOG.md`: the Added line now says the position goes to the other marked images. L1 awaits the owner's hand check (plan row) |
| 2026-12-13 | Done | The owner's hand check of L1: all nine points passed. (1) a position set in another program; (2) an altitude below sea level; (3) a RAW without an `.xmp`; (4) Apply to All Marked on images with and without a position, the box ticked and cleared; (5) Cancel during the read of positions, then Apply to All Marked again; (6)–(8) on copies made with ExifTool: a place given to an image with only the camera's position wrote no position, an image with only a latitude or unreadable values in `exif:GPS*` opened without a position, and the info panel showed the conflict of `exif:GPS*` and Location Created; (9) approved on the tests and the catalog's read, since nothing in a catalog tab shows a position before the map. Found: a write after Write cannot be stopped, as before L1; `known-limits.md`, metadata |
