# T726. H2: the metadata window says which place, person or artwork is which — Blocked

- **Why:** ADR 0032 H2, Q-E33; task 3b3 of `plans/h2-chain.md`. T724 lets an edit carry the number of the old entry that each entry comes from, and T725 uses it (both in `done/`). The window does not say it yet. Without it, a place whose text is changed has no pair,
  and an unknown detail in it would make the whole list be left as it is when RawStride writes itself (4b).
- **The user notices:** nothing. ExifTool still makes the write.
- **What must never happen:** an entry gets another one's number, also after Add, Remove, Copy, Paste, a loaded template or a chosen conflict value; an entry the user did not remove counts as removed; ExifTool's arguments, a message, a count or what the
  window shows become others than before; a number reaches another marked image.
- **Crates:** `rawstride`, and `rawstride-metadata` for logic that needs no window. **Files:** `crates/rawstride/src/editor.rs`; `crates/rawstride-metadata/src/sidecar_entries.rs` with its tests; `edit.rs` there only if the edit cannot be used as it is; elsewhere in
  `crates/rawstride/src/` only where an edit is looked at by its kind and `Edit::Numbered` must count as the edit in it; `docs/architecture.md` and `docs/test-inventory.md` (the crates' rows). What an entry in the form needs is kept in the form; how the
  numbers and the removals of a list are made of it is put in `rawstride-metadata` (`AGENTS.md` §3).
- **What:**
  1. **Each entry of the form knows the number of the sidecar's entry it was read from,** and the form keeps the sidecar's list as it was read (`Metadata::entries_read`). Both follow the entry until the form is made anew from a read. An entry has no number when the
     file is not a RAW file, when the sidecar does not have the property, when the reading refused it, or when what is shown came from the camera, GPS or Exif alone (`list_origin` in `value.rs` says which).
     A first place with only a position, which the form leaves out, keeps the others' numbers right and does not count as removed.
  2. **What the user does:** a changed text keeps the number. Remove takes it away and notes it as removed. An entry whose texts are all emptied is not written, and is noted as removed. Add, and the three copies (from Location Created, Creator and Person Shown), give an
     entry without a number.
  3. **When a whole list is put in at once** (Paste All Fields, a template loaded into the window, a chosen conflict value) while old entries are still in the form, the edit says nothing of where its entries come from: they are then paired as for the other
     marked images (T725 point 4), since the user has not removed what is not shown. If the user had removed every old entry first, they count as removed, and the new ones as new. A template's fields put into the first place, or a structure's, change the entry that is there.
  4. **The window's own image gets `Edit::Numbered`** with the same edit in it as today, the numbers and the list as read. When the last entry is removed it says so with numbers and an empty list, and not as a cleared property (T725 point 2). The write's arguments are those of
     today's `Clear`. The image's position that is put back in the first place does not bring a number to another entry.
  5. **The other marked images** get the edits they get today, without numbers, also an emptied list as today's `Clear` or `Locations` without places.
  6. **Everything that looks at the edits** (the confirmation's lists and counts, what is shown after the write, undo, and what the catalog is told) takes `Edit::Numbered` as the edit in it, and an empty numbered list as today's `Clear`.
- **Edge cases:** the same place removed and added again (no change, no edit, as today); two entries with the same texts, one of them removed; an old entry that shows nothing in the form; an entry with only fields the form does not show; Undo typing back to the read text; an image without a
  sidecar; a JPEG; a list that is read-only; variables that leave nothing in an entry; a form with unsaved edits when the image is read again.
- **Tests to add:**
  - each line of 1 to 5 and each edge case through the form's own functions that the buttons and fields use: the numbers, the removals and the list as read written out;
  - over many made-up lists and series of Add, Remove, typing, copies and pastes: every number is that of the entry it was read from, no old entry is both there and removed, and none with a text is neither, unless the edit says nothing;
  - for the same series: ExifTool's arguments, notices, the confirmation's lists and what is shown afterwards are those of the edits as they were before this task;
  - from the form through the plan and `settle` to the engine's bytes: a changed, a removed and an added place, where each unknown detail is where it should be.
- **Tests that change:** those that write out the window's edits of a structure list get `Edit::Numbered` around the same edit.
- **Not in this task:** using the values in the write (4b); showing the report (4c); the position another program changed meanwhile (`known-limits.md`; it goes for RAW files with 4b, since the list is then left as it is).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and the window's code. Waits for its cold read |
