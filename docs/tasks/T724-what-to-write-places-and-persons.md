# T724. H2: what to write in places, persons and other structures — Blocked

- **Why:** ADR 0032 H2, Q-E24, Q-E27, Q-E31, Q-E33; task 3b of `plans/h2-chain.md`, whose section "For task 3b" is part of this task. T706 (in `done/`) gives a sidecar's changes as values, but not
  a structure that gets a value. RawStride's own writer (T694) can write one, if it is told which old entry each new one comes from.
- **The user notices:** nothing. Nothing uses the values yet; ExifTool writes as before.
- **What must never happen:** a detail RawStride does not know is given to another place, person or artwork, or goes when only a text beside it was changed, without that being said; a field nobody
  edited is written anew; ExifTool's arguments, the notices or what is shown change.
- **Crates:** `rawstride-metadata`. **Files:** `sidecar_changes.rs` with its tests, and a new module beside it if needed; `value.rs`, `read.rs`, `reconcile.rs`, `edit.rs`, `template.rs`, `write_plan.rs`; `sidecar_build.rs`
  and its modules only for reading what an old entry holds, not for how it writes; in `crates/rawstride/src/` only what does not compile otherwise; `docs/architecture.md` and `docs/test-inventory.md` (the crate's row).
- **What:**
  1. **The reading keeps the sidecar's own structures:** for each property that is a structure or a list of them, the value as the `.xmp` had it, before anything from the camera, GPS or Exif was
     put in, with the number of each entry, and which known fields were there but empty or could not be read. Nothing that is shown or compared today changes.
  2. **An edit can say where an entry comes from:** the number of the entry it was read from and that entry as it was read, or that it is new. The window does not say it yet (the task after this one); an edit
     that says nothing follows point 4. An edit of one field, a template's field and a position change the entry that is there, and know its number themselves.
  3. **The plan gives structures as values,** in the engine's own types, with dates, coordinates, altitudes, PLUS codes and languages in XMP's form as T706 point 3. A coordinate in a place may be written with an
     exponent. The Licensor's two telephone types get the PLUS prefix. A field that is as it was read is given as kept, at every depth, also one that was empty or could not be read. An old entry with nothing
     RawStride knows in it was not removed by the user: it is given as kept, before the entry that followed it.
  4. **Which old entry a new one comes from** is settled against the sidecar's bytes by a function of its own without files, which 4b will call: it takes the plan's changes and the sidecar as the engine reads it, and gives
     the changes for the engine and a report.
     - A number is used only when the entry in the file is still the one that was read.
     - Else an old and a new entry with the same content are paired, when each is there only once. Texts that are only alike are never paired.
     - If an old entry that holds unknown details then has no pair, and the edit did not say that it was removed, the whole list is left as it is in the file.
     - An entry that was removed takes its details with it. An entry whose texts are all emptied counts as removed (the owner, 2026-12-30). A new entry starts empty. Clearing the property removes everything in it.
     - The same in a list inside a paired entry. A single structure (Creator's Contact Info) always keeps what is unknown in it, until it is emptied.
  5. **The report** names, for each changed entry, what was kept: the unknown details and the dates that could not be read, each with its name and text; and each list that was left as it was. It is shown by 4c.
  6. **Cannot be given,** so that ExifTool makes the whole write (Q-E24): a property that the reading refused, unless it is removed; image regions with a value; and T706's reasons, inside structures too.
- **Edge cases:** one place, removed and another added in the same edit; two entries with the same content; entries that changed places; a first place with only a position; an image with a position from the
  camera; a `.xmp` changed by another program since it was read; a sidecar without the property, and no sidecar; Contributor filled from the Exif editor; an unknown detail in a place inside an artwork or a person.
- **Tests to add:**
  - for every structure of the table: each field set, changed and removed, the values against ExifTool's arguments as in T706's test, and the expected values written out;
  - each line of 4 and each edge case with the engine: the new sidecar's bytes, where every unknown detail is in the entry it was in or gone with it, and the report;
  - for every way to change a list (edit of the whole list, one field, template, position, removal): no unknown detail in another entry, tried over many made-up lists;
  - with ExifTool, in the ordinary run: a sidecar with an entry of only unknown fields before a known one, and both writes read back the same in the known fields;
  - reading: what is shown and compared is the same as before, for a value from the camera, GPS and Exif.
- **Tests that change:** those of T706 that expect a structure not to be given.
- **Not in this task:** the window's numbers (the next task); using the values (4b); showing the report (4c).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and the code. The owner approved two agents, one for the cold read and one that builds, that the count in the owner's own sidecars waits, and that an emptied entry counts as removed. Waits for the cold read |
