# T725. H2: which old place, person or artwork a changed one comes from — Blocked

- **Why:** ADR 0032 H2, Q-E31, Q-E33; task 3b2 of `plans/h2-chain.md`, whose points 1 to 7 under "What 3b2 must hold", and the lines "From T724's build", are part of this task. T724 (in `done/`) gives a structure's
  new value and the numbers of the entries as they were read. Before the engine may use them, they are settled against the sidecar as it is now.
- **The user notices:** nothing. Nothing calls it yet; ExifTool writes as before.
- **What must never happen:** a detail RawStride does not know, or a date it could not read, lands in another place, person or artwork, or goes without the user having removed its entry or cleared the property; anything
  that was kept, or left as it was, is not in the report; a field nobody edited is written anew; an entry another program added is lost.
- **Crates:** `rawstride-metadata`. **Files:** a new module with its own tests; `sidecar_changes.rs` and `sidecar_entries.rs` for what it needs from them; `sidecar_build.rs` and its modules only for visibility and for reading what an old
  entry holds, not for how it writes; `lib.rs` (a line); `docs/architecture.md` and `docs/test-inventory.md` (the crate's row).
- **What:**
  1. **One function without files** takes a plan's changes and the sidecar as the engine has read it (`SidecarBuild`), and gives the changes for the engine and a report, or says that the write cannot be given, and why; then ExifTool makes the whole write.
     Changes that are not structures go through unchanged.
  2. **Is the file's list the one that was read?** As many entries, in the same order, each with the same known fields with the same values, and the same unknown details. Values are compared as values, a coordinate with a stated tolerance. If it is, the
     numbers and the removals count.
  3. **If it is not, and the edit gave numbers,** the list is left as it is in the file and is in the report (owner, 2026-12-30).
  4. **If the edit gave no numbers** (the other marked images, a template's whole list): an old and a new entry with the same content are paired when each is there only once. Alike is not the same. If an old entry that holds something
     unknown, or a field that could not be read, then has no pair, the list is left as it is and is in the report. Else the unpaired old entries go, as the edit says.
     A cleared property goes with everything in it, always. The same in a list inside a paired entry; if that list is left, the rest of the entry is still changed.
  5. **In a paired entry** a field that is the same as in the file is given as kept. A known field that the file has and the reading did not give (twice under different names, for example) makes the list be left as it is.
  6. **A single structure** (Creator's Contact Info) is always the one in the file. What is unknown in it stays until all its fields are emptied.
  7. **The position:** when the list of places is left as it is, but the same write sets or removes the image's position, only the position in the file's first entry is changed, with its other bytes as they were. A position that is set goes in the file's
     first entry, never a later one. So the image's position and the place's never say different things.
  8. **The report** has, for each property: each changed entry that kept something, named by its texts, with each unknown detail or unreadable field as a name and a readable text, also when it is a list or a structure; or that the list was left as it was, and
     which of points 3, 4 and 5 it was for. What is kept in an entry that nobody changed is not in it.
- **Edge cases:** no sidecar; a sidecar without the property, or with it in a form the engine calls unchangeable; an entry with nothing at all in it; two entries alike in what RawStride knows but not in the rest; the same place
  removed and added again (no change, so nothing is written, as today); only the position changed; a list whose entries only changed places.
- **Tests to add:**
  - each point above and each edge case with a made-up sidecar: the engine's new bytes, and the report written out;
  - an entry added, removed or moved by another program since the reading, also among entries that look alike; a wrong date in an entry without a pair; a field with a known name in another namespace; a position together with a list that is left;
  - over many made-up lists, edits, templates and changes by another program: every old field and detail is kept, changed or removed by the edit, or in the report; none is in another entry; and the engine accepts every result;
  - with ExifTool, in the ordinary run: sidecars that ExifTool wrote, with every kind of structure and value in the table, count as the ones that were read. After the change ExifTool reads the known fields as the edit has them.
- **Tests that change:** none in what they expect.
- **Not in this task:** the window's numbers (3b3); calling it from the write (4b); showing the report (4c).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and T724's code. Waits for its cold read |
