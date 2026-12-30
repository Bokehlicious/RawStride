# T726. H2: the metadata window says which place, person or artwork is which — Open

- **Why:** ADR 0032 H2, Q-E33; task 3b3 of `plans/h2-chain.md`. T724 lets an edit carry the number of the old entry that each entry comes from, and T725 uses it (both in `done/`). The window does not say it yet. Without it, a place whose text is changed has no pair,
  and an unknown detail in it would make the whole list be left as it is when RawStride writes itself (4b).
- **The user notices:** nothing, but for the one difference in point 7. ExifTool still makes the write.
- **What must never happen:** an entry gets another one's number, also after Add, Remove, Copy, Paste, a loaded template or a chosen conflict value; an entry the user did not remove counts as removed; ExifTool's arguments, a message, a count or what the
  window shows become others than before, but for point 7; a number reaches another marked image.
- **Crates:** `rawstride`, and `rawstride-metadata` for logic that needs no window. **Files:** `crates/rawstride/src/editor.rs`; in `crates/rawstride-metadata/src/`: `sidecar_entries.rs` with its tests, and `value.rs` only to make `Metadata::list_origin` public;
  `docs/architecture.md` and `docs/test-inventory.md` (the crates' rows). What an entry in the form needs is kept in the form; how the numbers and the removals of a list are made of it is put in `sidecar_entries.rs` (`AGENTS.md` §3).
- **What:**
  1. **Each entry of the form knows the number of the sidecar's entry it was read from,** and the form keeps the list as it was read. Both come from `Metadata::list_origin` when the form is made from a read, and stay until it is made anew. An entry has no number when
     `list_origin` gives none. A first place with only a position, which the form leaves out, does not shift the others' numbers and does not count as removed.
  2. **What the user does:**
     - a changed text keeps the number;
     - Remove notes the entry's number as removed, also for a row that shows no text;
     - an entry that writes nothing, or in Location Created only a position, is noted as removed if it had a text when it was read. If it had none, and nobody pressed Remove on it, it is neither among the entries nor removed;
     - an entry that still writes a field the form does not show keeps its number, also when every shown text is emptied (`unknown_sub_fields_are_kept_through_an_edit`);
     - Add, and the three copies (from Location Created, Creator and Person Shown), give an entry without a number.
  3. **When a whole list is put in at once** (Paste All Fields, `load_template`, a chosen conflict value) while a row with a number is still in the form, blank and emptied rows too, nothing is said of where its entries come from: `Edit::Numbered` with the list as read and
     `numbers: None`; never a plain `Set`, never without the list as read. This is remembered for the list until the form is made anew, whatever is typed, added, removed or put in afterwards, also when the list ends up empty. If the user had removed every row with a number first, those
     count as removed and the new ones as new. A template's fields that are put into the first place change the entry that is there.
  4. **The window's own image gets `Edit::Numbered`** around an `Edit::Set` of the whole list, with the entries of today. An emptied list is a `Set` of an empty `StructList`, also for Location Created; `Clear` and `Locations` are never put in `Numbered`. So taking away the last
     entry is told apart from clearing the property (T725 point 2). For a JPEG, and a RAW file whose sidecar lacks the property, the same edit has no list as read and every entry is new. Of the chosen conflict values only a list of structures is numbered (Creator's Contact Info is a
     single structure and is sent as today).
  5. **The position that is put back** (`keep_location_position`) brings no number to another entry. An entry it drops takes its number along. If no entry is left, the position gets number 0 when that old entry held only a position and was not removed, else none, as
     `NumberedList::put_position` does.
  6. **The other marked images** get exactly the edits they get today, without numbers: `batch_lists` turns the window's edit back, an emptied list into `Clear`, and Location Created into `Locations`. `BatchEdits::lists` counts an empty numbered list in `this_image` as today's `Clear`,
     so that a licence list emptied on this image only is still named. The cold read found nothing else that looks at the kind of a list's edit; the builder checks it once more.
  7. **The one difference allowed:** `Edit::Numbered` drops an entry whose fields are all without content, which `Set` does not. A place with a city and an empty hidden name, whose city is emptied, is then no longer written as an entry with an empty name; alone in the list, the save no longer
     fails with `Empty` but clears the property. No other argument changes.
- **Edge cases:** the same place removed and added again (as today: no edit when the list writes the same; a place with a hidden field or a position gives an edit); two entries with the same texts, one of them removed; an old row that shows nothing, left alone, and removed, alone and together with another change; the first place left
  out of the form and every other one removed; paste, then typing, Add, Remove of one row and of all; paste after every old row was removed; a paste that is skipped since the places are the same (the numbers stay); typing back to the read text; an image without a sidecar; a JPEG; a
  read-only list; variables that leave nothing in an entry; a form with unsaved edits when the image is read again.
- **Tests to add:**
  - each line of 1 to 6 and each edge case through the form's own functions that the buttons and fields use: the edit, the numbers, the removals and the list as read written out. The list as read is put into the form by a test function in `editor.rs`. A conflict on a list of
    structures is made up, since no file gives one;
  - over many made-up lists and series of Add, Remove, typing, copies and pastes: every number is that of the entry it was read from; no old entry is both there and removed; none that had a text is neither, unless nothing is said;
  - for the same series: ExifTool's arguments, notices, the confirmation's lists and what is shown afterwards are those of the edits as they were before this task. Point 7 is left out of the comparison and has a test of its own;
  - `batch_edits` for every list: no `Numbered` in `others`, and a licence list emptied here only is named;
  - with ExifTool reading a real sidecar, from the form through the plan and `settle` to the engine's bytes: a changed, a removed and an added place, and a paste after another program added a place, where each unknown detail is where it should be and no place is lost.
- **Tests that change:** those that write out the window's edits of a structure list get the edit of point 4. No other expected value changes.
- **Not in this task:** using the values in the write (4b); showing the report (4c); the position another program changed meanwhile (`known-limits.md`; it goes for RAW files with 4b, since the list is then left as it is).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and the window's code. Waits for its cold read |
| 2026-12-31 | Open | Cold read by an agent that had not seen the task, with trials in a copy; the reviewer checked its findings against the code. Corrected: what "says nothing" is and how long it lasts (a plain `Set` after a paste would have lost places), an emptied entry with a field that is not shown, the form of an emptied list, the position put back, the one difference in the arguments, and how the tests get a list as read |
