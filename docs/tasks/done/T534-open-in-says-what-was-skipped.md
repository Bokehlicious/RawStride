# T534. Open in {name} says how many offline images were skipped — Done

- **Why:** the backlog sort after the hand check of ADR 0030 K6d's chain 1 (owner, 2026-12-12).
  Open in {name} on a batch that mixes connected and offline images starts the program on the
  connected ones, but the status line ends with "2 images opened in Editor.": that text replaces
  "1 image skipped: its disk is not connected." a frame later. Every other command lets the user
  see what was skipped (K-Q108).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/external_text.rs`,
  `crates/rawstride/src/lib.rs` (the export only), `crates/rawstride/src/main.rs`,
  `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, three code files, the functions, texts and tests are named.
- **What:** (find functions by name; line numbers move)
  1. **The text (`external_text.rs`, beside `opened_text`).**
     `opened_with_skipped_text(count: usize, name: &str, skipped: usize) -> String`: "2 images
     opened in Editor; 1 image skipped: its disk is not connected." One `format!` template per
     case, so each is a whole sentence (`README.md` rule 13), with singular and plural of both
     numbers: "1 image opened in …" / "N images opened in …", and "1 image skipped: its disk is
     not connected." / "N images skipped: their disk is not connected." (the words of
     `offline_skipped_text`). With `skipped` 0 it gives `opened_text(count, name)`. `lib.rs`
     exports both; in `main.rs` it replaces `opened_text` in the import, which has no other use
     there (an unused import is a warning).
  2. **The number is kept with the request (`main.rs`).** A new field `open_skipped: usize` in
     `Loupe`, beside `open` (0 at the start). `open_in` takes the targets with
     `key_targets_split` and `say_offline`, which is what `connected_targets` does, so it knows
     the number. It sets `open_skipped` only where it sets `self.open` or calls `open_wait`
     (`OpenPlan::Ask` and `OpenPlan::Start`): a refusal (no images, a path error, a missing
     program, a command line too long) leaves a waiting request and its number as they are.
     `OpenRequest` is not changed. `open_cancelled` sets it to 0.
  3. **The start (`follow_open`).** When the request is taken (`std::mem::take(&mut self.open)`),
     the number is taken too (`std::mem::take(&mut self.open_skipped)`), so it is 0 for the next
     request whatever happens. On `Ok(())` the status line is `opened_with_skipped_text` with the
     images opened and that number. The other texts (nothing to open, program missing, start
     failed) are unchanged.
  4. `connected_targets` stays as it is: other commands call it.
- **Existing test that changes:**
  `open_in_starts_the_program_on_the_connected_images_only` expects "2 images opened in Editor."
  after the mixed batch; it now expects "2 images opened in Editor; 1 image skipped: its disk is
  not connected.", and its comment follows. Nothing else in it changes.
- **Tests to add:**
  - `external_text.rs`: the four combinations of one and several, and `skipped` 0, word for word;
  - `main.rs`, a new test beside the one above, through Ctrl+E as it does: after a mixed batch, the
    same key with only the two connected images marked gives "2 images opened in Editor." (the
    number does not stay). Mark them with `batch.mark(&connected, &connected[0])`, `connected`
    from `batch.connected()`: `mark_connected` marks one image only;
  - a mixed batch that waits, then a refused one. `press` draws a frame, which can answer the
    write first, so this test uses `search.command`, which does not: `OfflineBatch::with_writes`
    and `add_program`; a connected image marked and `Command::Stars(2)`; `mark_mixed` and
    `Command::OpenIn(0)`, and the step is `OpenStep::Waiting`; `mark_offline` and
    `Command::OpenIn(0)`, which says "Volume not connected." and leaves the step `Waiting`; then
    `wait_for_writes()`, after which the first request has started and the status line says two
    opened and one skipped;
  - the question (more than 100 images) cancelled: set `open` to `OpenStep::Confirming` and
    `open_skipped` to 1 in the test and call `open_cancelled`: the number is 0.
- **Not in this task:** the skipped Missing images (they are named in the Tasks list); the other
  commands; the status line's other texts.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added from the backlog sort after K6d chain 1's hand check (owner, 2026-12-12: the known limit "Open in with offline images marked" becomes a task). Waits for its cold read |
| 2026-12-12 | Open | Cold read (fresh agent): the design fits and the named files are enough; no path where a request is replaced or dropped gives a wrong number. Fixed in the text: the import that would be unused; the waiting test's steps without a frame between them; which images are marked; `connected_targets` stays. Sonnet fits. Set Open |
| 2026-12-12 | Ready for review | Implemented the combined opened/skipped status text and kept the skipped count with Open in requests through confirmation, waiting and cancellation. Added the named text and main.rs tests, updated the test inventory count, and left no commit. `.\tools\check.ps1`: all OK. Mode ordinary; PW_TESTDATA set; Tested state: HEAD 9f26ce1c90b3548c49026f3f17ed2c6c4f36fe64, files 88b648ca5db1caf16dc26de260dbefd9ceca5d17afb23bc968342a79a2b04cd9, unchanged during the run. |
| 2026-12-12 | Done | Review (reviewer): the texts, the field and where it is set and cleared are as points 1–4 say; a refused request leaves the waiting one and its number alone. **Fixed by the reviewer with the owner's yes (2026-12-12):** the check that the number does not stay was put inside `open_in_starts_the_program_on_the_connected_images_only`; it is now the new test the task asked for, `open_in_forgets_the_skipped_images_after_the_start`; that older test's comment follows the new text; the waiting test's name said the refused request replaces the waiting one, and is now `refused_open_in_keeps_the_waiting_request_and_its_skipped_count`; `docs/test-inventory.md` said the same, and its count (2411, one too many in the agent's run) is now right. Reviewer's `.\tools\check.ps1` after the fixes: all seven steps OK, 4123 passed, 0 failed, 140 ignored, no clippy warnings, `Tested state: unchanged during the run` (HEAD 9f26ce1, files 0e2743ce…). No leftovers. `CHANGELOG.md` unchanged: the unreleased offline images' line already says that the status line tells how many were skipped. No ADR change: K-Q108 already asks for it |
