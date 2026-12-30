# T725. H2: which old place, person or artwork a changed one comes from — Open

- **Why:** ADR 0032 H2, Q-E31, Q-E33; task 3b2 of `plans/h2-chain.md`, whose points 1 to 7 under "What 3b2 must hold", and the lines "From T724's build", are part of this task. T724 (in `done/`) gives a structure's
  new value and the numbers of the entries as they were read. Before the engine may use them, they are settled against the sidecar as it is now.
- **The user notices:** nothing. Nothing calls it yet; ExifTool writes as before.
- **What must never happen:** a detail RawStride does not know, or a date it could not read, lands in another place, person or artwork, or goes without the user having removed its entry or cleared the property; anything
  that was kept, or left as it was, is not in the report; a field nobody edited is written anew; an entry another program added is lost.
- **Crates:** `rawstride-metadata`. **Files:** a new module with its own tests; `sidecar_changes.rs`, `sidecar_entries.rs`, `value.rs`, `edit.rs` and `write_plan.rs` for the marks and the values it needs, with their tests; `sidecar_build.rs` and its modules
  only for visibility and for reading what an old entry holds, not for how it writes; `lib.rs` (a line); `docs/architecture.md` and `docs/test-inventory.md` (the crate's row).
- **What:** three lists are meant below. **The window's** is the one the edit carries. **The write's** is the one the write itself reads just before it plans (`Metadata::entries_read`), from the same bytes that the engine gets. **The engine's** is in `SidecarBuild`.
  1. **One function without files** takes a plan's changes, the write's lists and the `SidecarBuild`. It gives the changes for the engine and a report; or says that the write cannot be given, and why, and which properties are to be left as they are all the same.
     ExifTool then makes the write without those (4b plans it anew with them put back as they were read), so that no fallback writes over a list that was to be left. Changes that are not structures go through unchanged.
  2. **Was the list changed since the window read it?** The window's and the write's lists are both ExifTool's reading and are compared exactly, all of them: entries, order, fields, empty and unreadable ones, unknown details. If they are the same, the numbers and removals count.
     If not, the list is left as it is and is in the report (owner, 2026-12-30), also when the edit took the last entry away. A property that the user cleared as a whole goes with everything in it, always; today the plan cannot tell the two apart, so the edit marks it.
  3. **Do the write's and the engine's lists fit together?** Only the number of entries and which known fields each has are compared, never the texts, since ExifTool gives dates, fractions, languages and names in another form than the file. A known
     field that is there twice under ExifTool's name (`Iptc4xmpExt:City` and another namespace's `City`), or only in the other namespace, makes the list be left as it is, with a reason of its own; checked before point 2. Two unknown details with the same name are no hindrance: what is unknown
     is kept and reported from the engine's side.
  4. **If the edit gave no numbers** (the other marked images, a template's whole list): an old and a new entry with the same content are paired when each is there only once. Alike is not the same. The write's old values and the new ones are compared in the same form, and in
     Location Created without the position. If an old entry that holds something unknown, or a field that was empty or could not be read, then has no pair, the list is left as it is and is in the report. Else the unpaired old entries go, as the edit says.
     The same in a list inside a paired entry; if that list is left, the rest of the entry is still changed.
  5. **In a paired entry** a field that is as in the file is given as kept, and so is every known field that was empty or could not be read, unless the edit gave it a new value.
  6. **A single structure** (Creator's Contact Info) is always the one in the file. What is unknown in it stays until all its fields are emptied.
  7. **The position.** A position that is set goes in the first entry of the list as it will be after the write, also when that is a kept one with only unknown details. When the list of places is left as it is but the write sets or removes the image's position, only the four position fields of
     the file's first entry are changed, all four, so that no old altitude stays. An entry that then has nothing left goes, and the property with it if it was the only one. A list without entries is left alone. A position that is only in the place, and not in `exif:GPS…`, is removed too: that is seen in the
     write's reading, not in the plan's `exif:GPS…`. If ExifTool must make the write (point 1), the position is not changed either, and the report says so. So the image's position and the place's never say different things.
     Half a position in the first entry (a latitude without a longitude), which a change of the place's texts takes away today, is in the report.
  8. **An entry with nothing at all in it** in the file: the engine refuses such a list, so the property cannot be given (point 1).
  9. **The report** has, for each property: each changed entry that kept something, named by its texts, with each unknown detail or unreadable field as a name and a readable text, also when it is a list or a structure; or that the list was left as it was, and which of
     points 2, 3 and 4 it was for. What is kept in an entry that nobody changed is not in it.
- **Edge cases:** no sidecar; a sidecar without the property, or with it in a form the engine calls unchangeable; two entries alike in what RawStride knows but not in the rest; the same place removed and added again (no change, so nothing is written, as today); only the position
  changed; a list whose entries only changed places; GPS only at the top of the sidecar.
- **Tests to add:**
  - each point above and each edge case with a made-up sidecar: the engine's new bytes, and the report written out;
  - an entry added, removed or moved by another program since the window read it, also among entries that look alike, and when the last place was removed in the window;
  - "circa 1880" in an artwork on another marked image, in an entry with a pair and in one without; a field with a known name in another namespace, alone and beside the real one;
  - a list that is left, together with: a position set and removed, a first place with only a position, a position that is only in the place, and a property that the engine refuses;
  - over many made-up lists, edits, templates and changes by another program: every old field and detail is kept, changed or removed by the edit, or in the report; none is in another entry; the engine accepts every result; and the same holds for what is left when ExifTool is to make the write;
  - with ExifTool, in the ordinary run: an unchanged sidecar never counts as changed, with every kind of structure and value in the table and with the forms ExifTool rewrites: a wrong date `1880-1890`, unknown details that are a date and time, a fraction or have a digit last in their name, languages `EN-us` and
    `sv_SE`, an altitude `1/3`, a latitude `abc`, and two unknown details with the same name. After the change ExifTool reads the known fields as the edit has them.
- **Tests that change:** none in what they expect.
- **Not in this task:** the window's numbers (3b3); calling it from the write (4b); showing the report (4c).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and T724's code. Waits for its cold read |
| 2026-12-30 | Open | Cold read (a fresh agent, with trials in ExifTool and in a copy of the code): not ready to build as written. Comparing ExifTool's reading with the engine's would have called unchanged files changed; the write's own reading is used instead (the reviewer saw in `write_edits_from` that it is made anew, after the sidecar's bytes are taken). Written in: a list that is left stays so also when ExifTool makes the write; the last place removed; an unreadable date in a paired entry; the position when a list is left; a field with a known name in another namespace. Both of its questions for the owner are answered by Q-E33: what cannot be tied for certain is left as it is, the rest is saved, and the image is named |
