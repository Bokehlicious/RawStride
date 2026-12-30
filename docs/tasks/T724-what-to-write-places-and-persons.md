# T724. H2: what to write in places, persons and other structures — Open

- **Why:** ADR 0032 H2, Q-E24, Q-E27, Q-E31, Q-E33; task 3b1 of `plans/h2-chain.md`, whose section "For task 3b" says what the three tasks 3b1 to 3b3 do together. T706 (in `done/`) gives a sidecar's changes
  as values, but not a structure that gets a value. This task gives those too, with what is needed later to know which old entry each new one comes from. Which one it is, is settled in 3b2.
- **The user notices:** nothing. Nothing uses the values yet; ExifTool writes as before.
- **What must never happen:** the values say something else than the arguments without this task saying so; a field nobody edited is given as a new value; something the reading left out is not told;
  ExifTool's arguments, the notices, or what is shown or compared today change.
- **Crates:** `rawstride-metadata`. **Files:** `sidecar_changes.rs` with its tests, and a new module beside it if needed; `value.rs`, `read.rs`, `reconcile.rs`, `edit.rs`, `template.rs`, `write_plan.rs`; elsewhere in the crate, its
  tests and `crates/rawstride/src/` only what does not compile otherwise; `docs/architecture.md` and `docs/test-inventory.md` (the crate's row). The engine (`sidecar_build`) is not changed, but for visibility.
- **What:**
  1. **The reading keeps the sidecar's own structures:** for each property that is a structure or a list of them, the value as the `.xmp` had it, before anything from the camera, GPS or Exif was put in, with every
     entry in the file's order, the empty ones too. With each entry, at every depth: the known fields that were there but empty or could not be read, with their text; and the names and texts of what RawStride does not know, which ExifTool
     gives but the reading drops today. Also that the property was refused. It is kept beside the values in `Metadata`, not in `StructValue`, and is left out when two `Metadata` are compared.
  2. **An edit can carry where its entries come from:** beside the entries, for each one the number of the sidecar's entry it was read from, or that it is new; the numbers of those the user removed; and the sidecar's
     list as it was when it was read (point 1's, not the one shown, and never with variables filled in). An edit may also say nothing of this; nothing in the window says it yet (3b3).
     An edit of one field, a template's field and a position change the entry that is there and know its number themselves. The numbers follow their entries through every step that drops, moves or rebuilds
     entries before the write (among them the filling of variables and the four functions in `edit.rs` that take places apart from their position). A position put into another entry does not bring that entry's number.
  3. **The plan gives structures as values:** for each new entry its fields and what point 2 knows of where it comes from, for each property the sidecar's list as read. Dates, coordinates, altitudes, PLUS codes and languages
     are in XMP's form as T706 point 3. A coordinate in a place may be read with an exponent. The Licensor's two telephone types get the PLUS prefix.
     - A field that is as it was read is given as kept, at every depth, also one that was empty or could not be read. A text in languages is kept only when all its languages are.
     - A position that the reading put into the first place from GPS is a new value there, as it is in ExifTool's arguments today. That is the one field nobody edited that may be given as new.
     - An old entry with nothing RawStride knows in it is given as kept, before the entry that followed it. It was not removed by the user.
     - An entry whose texts are all emptied counts as removed (owner, 2026-12-30). A place whose position alone was removed is not removed if it holds something unknown; it is given as kept (owner, 2026-12-30).
  4. **Cannot be given,** so that ExifTool makes the whole write (Q-E24): a property that the reading refused, unless it is removed; image regions with a value; and T706's reasons, inside structures too.
- **Edge cases:** a place removed and another added in the same edit; two entries with the same content; entries in another order; a first place with only a position; a position from the camera or from GPS; a sidecar without the property, and no
  sidecar; Contributor filled from the Exif editor; a place inside an artwork; a person's own lists; a wrong date in an artwork whose title is changed; `CiAdrExtadr=""`.
- **Tests to add:**
  - for every structure of the table: each field set, changed and removed, the values against ExifTool's arguments as in T706's test, and beside it the expected values written out;
  - each line of 1, 2 and 3 and each edge case, with the expected numbers, kept fields and unknown details written out;
  - for every way to change a list (the whole list, one field, a template, a position, removal), over many made-up lists: each number is that of the entry it was read from, and each old field is kept, given or removed by the edit;
  - with ExifTool, in the ordinary run: sidecars with unknown details, empty fields and wrong dates in every kind of structure are read as point 1 says. The new sidecar from the values and ExifTool's from the arguments read the same;
  - what is shown and compared is the same as before, for a value from the camera, GPS and Exif.
- **Where the values and ExifTool differ, and the tests say so:** an old entry with only unknown details is kept by the values. ExifTool's write drops it, or leaves an empty entry.
- **Tests that change:** those of T706 that expect a structure not to be given.
- **Not in this task:** which old entry is used, what is left alone and the report (3b2); the window's numbers (3b3); using the values (4b).
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Written by the reviewer from the chain's list and the code. The owner approved two agents, one for the cold read and one that builds, that the count in the owner's own sidecars waits, and that an emptied entry counts as removed. Waits for the cold read |
| 2026-12-30 | Open | Cold read (a fresh agent): not ready to build as written. The rules for pairing entries could lose a date that cannot be read, or an entry another program had added; it was too large; and where the numbers are kept was not said. The reviewer opened the code behind the findings on GPS, positions and what the engine removes. The owner: split in three (3b1, this task; 3b2; 3b3), and the two answers now in Q-E33. This file is rewritten as 3b1; the findings for the others stand in the chain |
