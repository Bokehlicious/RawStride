# T561. The import window's error line stays while typing — Done

- **Why:** with Source empty, the owner types in a field further down and the window jumps at every
  key press (owner, 2026-12-13). `ImportDialog::edit` drops the error at once, the next preview
  brings it back 0.3 s later, and the centred window changes height both times.
- **Crates:** `rawstride` **Files:** `crates/rawstride/src/import_dialog.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`
- **Model:** Sonnet — one layer, the functions and tests named, no design choice left.
- **Looks like:** the same error lines as now, under their fields in `draw_import_dialog`.
- **What:**
  1. `ImportDialog` gets a field `shown_error: Option<FieldError>`, `None` in `new`, and
     `pub fn shown_error(&self) -> Option<&FieldError>`: the error line to draw, that of the last
     preview answer.
  2. `apply` sets it to `None` for a preview that succeeded and to the error for one that failed;
     `disconnected`, while `Previewing`, sets it to the error it puts in the state.
  3. `back_to_editing`, and an `edit` that leaves `Done`, set it to `None`.
  4. Every other `edit`, `rescan` and `tick` leave it as it is.
  5. `ImportDialogState`, `can_start`, `marks_only`, `shown_preview` and `preview_is_current` are
     unchanged: the kept error line does not decide anything.
  6. `draw_import_dialog`'s error lines under the fields are made from `shown_error`, not from the
     state; `field_error` takes `Option<&FieldError>`.
- **Tests to add:**
  - In `import_dialog.rs`: after a failed preview, `shown_error` is the error after an `edit` and
    after the following `tick`; a successful preview then clears it.
  - In the same file: a failed preview made by `disconnected` sets it; with `shown_error` set
    directly and the state set to `Done` (as the `can_start` test sets `state`), `back_to_editing`
    sets it to `None`, and so does, on a second such dialog, an `edit`.
  - In `main.rs`'s `mod tests::reload_folder`, beside T560's test:
    `ImportDialog::new(ImportForm::default())`, `tick(Instant::now() + Duration::from_secs(1))`,
    `sent(1)`, `apply` of `ImportEvent::Previewed { id: 1, result: Err(..) }` with `Field::Source`
    and "Choose a source.", then an `edit` of `job`; three frames drawn as in T560's test; the last
    frame has a `Shape::Text` whose text is that message.
- **Not in this task:** where the window is anchored; the preview list; the 0.3 s delay;
  `import_submit_error`; any text.
- **Rules:** `AGENTS.md` §3; `docs/tasks/README.md` rules 2, 5, 8 and 12. No new dependencies. Never
  weaken an existing test.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added. Waits for T560: both change `draw_import_dialog`. Cold read: a test that could not fail rewritten, the drawing test's call order written out. |
| 2026-12-13 | Open | T560 done. |
| 2026-12-13 | Ready for review | The import dialog keeps its last preview error separately from state, clears it only at the specified transitions, and draws field lines from that error. |
| 2026-12-13 | Done | Review: points 1–6 as written (`shown_error` set in `apply` and `disconnected`, cleared by `back_to_editing` and an `edit` leaving `Done`, `field_error` takes `Option<&FieldError>`); the three tests as specified, by the code, the drawing test cannot pass without the change (the old `edit` cleared the state's error). The agent's row lacked the run's lines: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 2820e91, files 8ae142ed…, unchanged during the run. The agent left `docs/test-inventory.md`'s `rawstride` count at 2548 and the total at 4363 (T560 had also missed the total); the reviewer set them from `test-output.txt` to 2551 and 4364. Reviewer's `.\tools\check.ps1` all OK (4364 passed, 142 ignored, no warnings). No leftovers. Change log: one line under Fixed. |
