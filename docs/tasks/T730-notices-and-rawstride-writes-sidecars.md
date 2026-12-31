# T730. H2: the user is told what a save kept or left, and RawStride writes the sidecars — Blocked

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E26, Q-E31, Q-E33, Q-E40); part 4c in `plans/h2-chain.md`, the last (owner, 2026-12-31). T727 and T728 made the write; its note is taken and dropped.
- **The user notices:** a manufacturer RAW's `.xmp` keeps details that RawStride does not know, and everything outside the change. A line says what was kept, what was not saved and why. Nothing stops the user.
- **What must never happen:** something the user changed was not saved and nothing says so; a position that was left is shown or counted as saved; a line names another image; a line says that something is kept that is not there; the way back in `settings.txt` does not work.
- **Crates:** `rawstride-metadata` (`src/worker.rs`, `src/sidecar_write.rs`, `src/sidecar_settle.rs`), `rawstride` (`src/metadata.rs`, `src/editor.rs`, `src/main.rs`, `src/capture_summary.rs`, `src/match_gpx_summary.rs`, `src/import_worker.rs`, `src/import_text.rs`, `src/settings.rs`, one new file for the texts); what only gets a
  new field's line in other files; `CHANGELOG.md`, `docs/glossary.md`, `docs/architecture.md`, `docs/test-inventory.md`, `docs/tasks/known-limits.md`.
- **Looks like:** no new part. Each line goes where the line of a kept version goes after the same kind of write (`version_kept_text`, `VersionKept`): the metadata window's own status, the batch's list, the capture time's and the GPX summary's lists, the import's list, and for the rest Tasks' error list with the message line.
- **What:**
  1. **The answers of the worker's four write events, and of the import's two writes, carry the note.** One function decides from a note which things are due to be told, without texts and without a window, in `rawstride-metadata`.
  2. **The texts** (owner, 2026-12-31), each after the image's name and `: `; in the metadata window's own status without the name, as the kept version's:
     - **kept:** `Location Created (Umeå) kept "Venue: Umeå stadshus", which RawStride does not know. To remove it, remove the whole entry.`
     - **left, a detail would be lost:** `Location Created was not saved, because "Venue: Umeå stadshus" would have been lost. The other changes were saved.` The last sentence only when something was written. The note must hold the detail for this; it does not today.
     - **left, no pair:** `Location Created was not saved, because the old entries hold details RawStride does not know. Remove the old entries first, then paste again.`
     - **the position was left too:** ` The position was not saved either.` at the end of the places' line.
     - **a copy that was not accepted,** or a panic: `saved by ExifTool, because RawStride's own copy was not accepted.` The reason goes to the log. No other refusal gives a line.
  3. **Texts that wait for the owner,** in the same form:
     - **left, changed by another program:** `Location Created was not saved, because another program has changed it since it was read. Open the image again and make the change anew.`
     - **left, not readable:** `Location Created was not saved, because RawStride cannot read all of it.`
     - **a later place's position went:** `Location Created (Lund): the position in it was removed, because the entry was changed.`
     - **Creator's Contact Info** has no Remove: `… To remove it, empty all its fields and save.`
  4. **Form:** property names from `property_label`; an entry without a text has no parentheses; a list inside an entry is named after it (`Location Created (Umeå), Location ID`); several details in one entry stand in one line; a long text is cut with `…`. Lines are whole sentences from one template (rule 13).
  5. **A position that was left was not saved.** It is not counted as saved, no pin moves, and the GPX summary names the image as one that did not get its position, with the line's reason. The same for the position batch and Set Position for Marked. What the map and the inspector show is read again from the file.
  6. **Many images:** each image has its own line, in the lists and with their limits as they are. A write that changed nothing can still have a line, and the metadata window then stays open with it as with other notices. What the note says is told also when the image has left the tab.
  7. **Turned on:** `Settings::edit_options()` gives RawStride as the writer, and ExifTool when `settings.txt` has `sidecar_writer = exiftool`. JPEG, TIFF and DNG are written by ExifTool as before. The three tests in `settings.rs` that pin ExifTool change with it.
- **Edge cases:** one image, a batch with the window's own image and others, a template on marked images, the import with one process and with a pool; the same detail kept in two entries; kept and left in one write; a kept version of another program and a note together; a save at exit; an undo; a note after `Unchanged`; the window closed or moved to the next image while it
  saves; the form after a list was left (it is filled from the file again, so the text the user typed there goes; the line says so).
- **Tests to add:** each text; each write's line in its place, through the event and the drawing's own lists; that nothing is said of an ordinary write; point 5 for the three ways to set a position; the settings line with and without; with ExifTool on Windows, one save of each kind by the app's own options that keeps a made-up `Venue`.
- **Not in this task:** the comparison on real sidecars, the independent review and the hand check (the chain's 5), which come before a release; Q-E33's count in the owner's own sidecars.
- **Rules:** `AGENTS.md` §3, §4, §5, §7; `README.md` rules 13 and 14. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code that tells of a kept version. The texts in point 2 are the owner's. Waits for its cold read and for the owner's answer to point 3 |
