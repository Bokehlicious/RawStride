# T727. H2: RawStride writes the copy of a sidecar and it is checked, not used yet — Open

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E27); the first of the three parts of tasks 4b and 4c in `plans/h2-chain.md` (owner, 2026-12-31). The engine (T692–T695), the values (T706, T724), the pairing (T725) and the window's numbers (T726) are there, all in `done/`. This task puts them into the
  safe write, with the checks that a wrong copy cannot pass.
- **The user notices:** nothing. No write of the app uses it.
- **What must never happen:** a sidecar is replaced by a copy in which something other than the asked change differs, or in which ExifTool does not read the values that were asked for; a failure at any step leaves the sidecar changed or gone, or a temporary file without a journal entry; a full
  disk, a lock or a stopped ExifTool is taken for a refusal; a file that RawStride did not make is deleted; what ExifTool writes today becomes different.
- **Crate:** `rawstride-metadata`. **Files:** a new `src/sidecar_write.rs` with `src/sidecar_write/tests.rs`; `src/safe_write.rs` and its `meanwhile_tests.rs`; `src/lib.rs`; `src/read.rs`, `src/sidecar_settle.rs` and `src/sidecar_changes.rs` only to let the new module read a sidecar's JSON, take the trial's bytes and
  use what is there for comparing values; `docs/architecture.md`, `docs/test-inventory.md`.
- **What:**
  1. **The transaction gets a writer** (`Transaction` in `safe_write.rs`): ExifTool with the plan's arguments, as today, or RawStride with finished bytes. Everything around it is the same for both and is not written twice: the prechecks, the names, the journal, the flush, the comparison just before the
     replace (Q-E25), the replace, the backup and the final check. For RawStride's writer the free space is counted from the finished bytes, not from the arguments.
  2. **`ExifTool::write_own_from`** (`pub(crate)`) takes what `write_from` takes and the `Metadata` that the plan was made from. It is for a manufacturer RAW's sidecar, one that is there or a new one; for another file it is a refusal. The steps: `SidecarBuild::read` of the bytes in `Before`, never read
     again from the disk; `settle`; the new bytes, which are those of `settle`'s trial, so that the engine makes them once; the transaction. A panic in any of the engine's steps, `settle` included, is caught.
  3. **Nothing to do:** a plan without arguments, new bytes that are the old ones, and `new_sidecar` that gives none are `WriteReport::Unchanged`, before the prechecks, so also for a read-only sidecar. No file is touched, and the `Report` is still given.
  4. **The answer** is the `WriteReport` and settle's `Report`, or one of two kinds of failure, told apart by type and never by their text:
     - **a refusal** (Q-E24), with its reason in words: the engine cannot read or change the sidecar (an empty file too), `settle` says ExifTool is to write (with its `left` and `Report`), the engine panicked (Q-E15), the sidecar is over the limit in point 7, or `verify_copy`, `verify_new_sidecar` or point 6 did not
       accept the copy, or an ExifTool that is alive could not read it;
     - **a failure as today** (`SafeWriteError`): everything else, among it any error from the disk, a lock, a copy that is not there or has other bytes than were written, and an ExifTool that has stopped (`is_broken`).

     Before a refusal of the copy is given, `Before::meanwhile` is asked: if another program changed or removed the sidecar, that is the failure. After a refusal the copy is deleted, the journal entry ended and the sidecar untouched. If the copy or the entry cannot be removed it is a failure.
  5. **The copy is what the engine gave.** It is made with `create_new`; if the name is taken it is a failure, and the file that has the name is not deleted, now or at the next start. After the flush it is read back and must be the engine's bytes, one for one. The engine's own check has compared those bytes with the old
     file. Then `verify_copy` or `verify_new_sidecar` runs as today; for a new sidecar of RawStride's, ExifTool's validation must also give no error and no warning.
  6. **ExifTool reads what was asked** (new; `verify_copy` says nothing of the values in what the plan changes). What was asked is the **settled changes** that the engine was given, not `Metadata`: that one can hold merged languages, and lacks entries that only have unknown details. Each change is compared with the copy's JSON under
     ExifTool's name for the property, at every depth:
     - texts and numbers as text, white space exactly; dates parsed; coordinates and heights with the tolerance that `sidecar_changes/tests.rs` states; languages by their name and not their order; a PLUS code without its prefix; ExifTool's forms of numbers, codes and `True`/`False` as that test file has them;
     - a kept field, and each detail RawStride does not know in an entry that has an old one, is as in that old entry's JSON from the old sidecar. A detail whose name is there twice is left to the engine's check;
     - a removed property has no key, nor one with a language after its name;
     - as many entries as were given, in their order.

     A kind of value without a comparison is a refusal, not a pass.
  7. **A lower limit for the write:** 8,000,000 bytes, for the old sidecar before `SidecarBuild::read` and for the new bytes. Over it is a refusal. Changing one of 63 MB took 2.4 GB of memory, and four writes run at once; at 8 MB four took 1.5 GB at most (cold read). `MAX_BYTES` stays for reading.
- **Edge cases:** no sidecar; an empty file; a sidecar in UTF-16; `.XMP` in capitals; a sidecar that is read-only or locked; one changed, removed or added by another program at each step of the transaction; no room for the copy; the copy's name taken; a panic in the engine; ExifTool that stops
  between the copy and its reading; a rating, a rotation and a capture time (`Metadata` may be empty for a rotation); a write where one list is left and other fields change, and with a new position too; a write where everything asked for is left; an entry with only unknown details; a title that the camera has in more languages; a blank
  keyword; `-0` and `+5`; a text with a line break or white space at its ends; a clear of the only property.
- **Tests to add:**
  - each edge case, with the sidecar's bytes, the folder's files and the journal afterwards written out. Where there is no way in to a step ("no room", ExifTool stopping), a step is added to the test hooks of `meanwhile_tests.rs`;
  - for the five kinds of write in `edit.rs` and `capture_time.rs`, with ExifTool: RawStride's copy and ExifTool's are read the same, but for the differences that `sidecar_changes/tests.rs` already lists;
  - **right copies pass:** every kind of change over the starting files that the tests have, UTF-16 and no sidecar among them, is accepted by points 5 and 6. The cold read's trial made 676 such copies;
  - **wrong copies do not:** a test hook changes the engine's bytes before the copy is made and before they are taken as what to expect. Once for each: a wrong value, a missing one, a wrong language, two entries that changed places, a detail lost or moved to another entry, a kept field changed, a value in another property, a removed neighbour.
    Each is a refusal with the sidecar untouched. And a copy changed on the disk after it was made, or cut off, is a failure;
  - a refusal and a failure at every step are told apart;
  - the arguments and answers of ExifTool's writing are the same as before (the golden tests stay as they are).
- **Tests that change:** none is expected.
- **Not in this task:** what follows a refusal, the setting, and any use by the app (next part); showing the `Report` (4c); Licensor's list type (a task of its own, before it is turned on); JPEG, TIFF and DNG.
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code of the safe write. Waits for its cold read |
| 2026-12-31 | Open | Cold read by an agent that had not seen the task, with 676 copies made by the engine and read by ExifTool 13.64; the reviewer checked its findings against the code. Corrected: the copy is compared with the settled changes and not with `Metadata` (84 right copies would have been refused), the copy is read back byte for byte (lost details, a cut file and a changed list type would have passed), refusal and failure are told apart by type, a taken name, the panic, the free space and the limit. Licensor's list type is moved out |
