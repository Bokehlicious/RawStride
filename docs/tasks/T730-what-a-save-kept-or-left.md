# T730. H2: the user is told what a save kept or left; still off — Ready for review

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E26, Q-E31, Q-E33, Q-E40); part 4c in `plans/h2-chain.md` (owner, 2026-12-31). T727 and T728 made the write; its note is taken and dropped.
- **The user notices:** nothing until T731 turns RawStride's writing on. Then a line says what was kept, what was not saved and why. Nothing stops the user.
- **What must never happen:** something the user changed was not saved and nothing says so; a position that was left is shown or counted as saved; a line names another image; a line says that something is kept that is not there, or gives advice that cannot be followed.
- **Crates:** `rawstride-metadata` (`src/worker.rs`, `src/sidecar_write.rs`, `src/sidecar_settle.rs`), `rawstride` (`src/metadata.rs`, `src/editor.rs`, `src/main.rs`, `src/capture_summary.rs`, `src/match_gpx_summary.rs`, `src/import_worker.rs`, `src/match_gpx_text.rs`, `src/import_text.rs`, one new file for the texts); what only gets a
  new field's line in other files; `docs/glossary.md`, `docs/architecture.md`, `docs/test-inventory.md`, `docs/tasks/known-limits.md`.
- **Looks like:** no new part. Every line goes to Tasks' error list and the message line, and also to the write's own place, as the line of a kept version does (`version_kept_text`, `VersionKept`): the metadata window's status, the batch's and the template's list, the capture time's and the GPX summary's lists, the import's list, the message
  box at exit.
- **What:**
  1. **The answers of the worker's four write events, and of the import's two writes, carry the note.** One function in `rawstride-metadata` decides, without texts and without a window, what is due to be told. For that the note must say more than today:
     - whether the places' own texts were to be changed. When only the position was, and it was written, a left Location Created gives no line; when it was left too, the line is about the position;
     - the details that would have been lost (`EntryRead.unknown`, at every depth);
     - for each kept detail whether RawStride knows the field. A known field that was only empty gives no line;
     - a list whose reading was refused, apart from the other lists without a pair: its rows are not shown, so nobody can remove them. It is told as not readable, and so are `OtherFields` and a list left for an unreadable field.
     Of a list that was left as a whole nothing is said to be kept.
  2. **A list whose old entries the user removed one by one counts as cleared as a whole** (`lists_left`, `sidecar_write.rs`). Today it is left after a refusal, so the advice in the lines could not be followed (tried in the cold read; Q-E40).
  3. **The texts,** each after the image's name and `: `; in the metadata window's own status without the name, as the kept version's. Approved by the owner, 2026-12-31:
     - **kept:** `Location Created (Umeå) kept "Venue: Umeå stadshus", which RawStride does not know. To remove it, remove the whole entry.` For Creator's Contact Info: `… To remove it, empty all its fields and save.` The last sentence is left out for an entry without texts, which is not shown.
     - **kept, a known field that cannot be read:** `Artwork or Object in the Image (Anna) kept "Date Created: abc", which RawStride cannot read.`
     - **left, a detail would be lost:** `Location Created was not saved, because "Venue: Umeå stadshus" would have been lost. The other changes were saved.` The last sentence only when something was written.
     - **left, no pair:** `Location Created was not saved, because the old entries hold details RawStride does not know. Remove the old entries first, then make the change again.` (A template and Apply to Marked come here too.)
     - **left, changed by another program**: `Location Created was not saved, because another program has changed it since it was read. Open the image again and make the change anew.`
     - **left, not readable**: `Location Created was not saved, because RawStride cannot read all of it.`
     - **the position was left too:** ` The position was not saved either.` at the end of the places' line. **Only the position was to be saved**: `The position was not saved, because "Venue: Umeå stadshus" in Location Created would have been lost.`, and the same form for the other reasons.
     - **a later place's position went**: `Location Created (Lund): the position in it was removed, because the places were changed.`
     - **a copy that was not accepted,** or a panic, when ExifTool then wrote: `saved by ExifTool, because RawStride's own copy was not accepted ({reason}).` The reason stands in the line, since a released RawStride has no log. No other refusal gives a line.
     - **many images**: when a run left the position or a list on more than one image, one last line: `{n} of {m} images did not get their position.` or `{n} of {m} images were not saved completely.` Tasks keeps 200 lines, so the number is always seen.
  4. **Form:** property names from `property_label`; an entry without a text has no parentheses; a list inside an entry is named after it (`Person Shown in the Image (Anna), Characteristics`); several details in one entry stand in one line; line breaks become spaces and a long text is cut with `…`. Whole sentences from one template (rule 13). Lines of what was
     not saved come before those of what was kept where a list is cut, and last where only the last is shown.
  5. **A position that was left was not saved,** whatever else was written (`is_position_left`). No pin moves and none disappears, in folder tabs, catalog tabs and the filmstrip (`position_written`, `WrittenValue::Position`); a matched image is an outcome of its own, listed with the failed ones with its reason, not among those that got a position or kept the one they
     had, and Mark Written Images does not mark it. `MatchedRunDone::error_lines` and `add_matched` do not tell it a second time.
  6. **The metadata window:** `Saved.` stands above the lines only when something was written, and an image where nothing was is not counted in `Written to {n} of {m} images.` A failed read after the save does not take the lines away; it adds its own, as after a batch. A write that changed nothing can have a line, and the window then stays open
     with it as with other notices.
  7. **At exit** a line of something that was not saved counts as unsaved in the title and stands with the failures.
- **Edge cases:** one image, a batch with the window's own image and others, a template on marked images, the import with one process and with a pool; the same detail kept in two entries; kept and left in one write; a kept version of another program and a note together; an image that has left the tab; the window closed or moved to the next image while it saves; the form after a
  list was left (it is filled from the file again, so the text typed there goes; the line says so); 300 images whose position was left. An import still running at exit is not waited for, as today.
- **Tests to add:** each text, and each reason with and without a written file; each kind of write's line in its places and nowhere twice (`kept_writes()` in `metadata.rs` has the kinds); that nothing is said of an ordinary write; point 2; point 5 for the three ways to set a position; point 6. The order between the images of a pool is not fixed, so the tests compare without it.
- **Known limit to write:** a place that shows no text cannot be removed in the window, so a template on such an image cannot be saved there until all places are cleared.
- **Not in this task:** turning it on (T731: `edit_options()` with its three tests, a save of each kind on Windows by the app's own options that keeps a made-up `Venue`, `CHANGELOG.md`, the known limits' tense, the comments that name part 4c); the comparison on real sidecars, the independent review and the hand check (the chain's 5), which come before a release; Q-E33's count in the owner's own sidecars.
- **Rules:** `AGENTS.md` §3, §4, §5, §7; `README.md` rules 13 and 14. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code that tells of a kept version. The texts in point 2 are the owner's. Waits for its cold read and for the owner's answer to point 3 |
| 2026-12-31 | Blocked | Cold read by an agent that had not seen the task, partly with trials; the reviewer checked its main findings against the code. Corrected: what the note must hold, since a left list was told also when only the position was asked for and was saved, and empty known fields were told as unknown; the advice that could not be followed (point 2); `Saved.` above what was not saved; a position told as saved; lines told twice; no log for the reason. Proposed to the owner: turning it on is a task of its own (T731), and the texts marked * |
| 2026-12-31 | Open | The owner approved all texts, and that turning it on is a task of its own (T731) |
| 2026-12-31 | Ready for review | Built and tested on Linux; the Windows run is left. Where the text was unclear it was read so that nothing unsaved goes untold: "The other changes were saved." stands only after the would-be-lost line, and only when one list was left, the position was not and no list with qualifiers was kept; a list without a pair says so also when it held only an empty known field; images whose write failed are in the last line's number, those not reached are not; an image written in the backup too is one image; a list that another program has changed is told so, also when it holds a detail that would be lost and whenever the refusal came; a failed write is told by its failure alone; the metadata window records no recent values when nothing was written. The position's lines for the three other reasons are the same form with the property's name put in (`save_note_text.rs`), for the owner to see |
