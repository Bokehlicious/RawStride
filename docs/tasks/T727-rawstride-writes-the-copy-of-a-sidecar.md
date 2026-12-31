# T727. H2: RawStride writes the copy of a sidecar and it is checked, not used yet — Blocked

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E27); the first of the three parts of task 4b in `plans/h2-chain.md` (owner, 2026-12-31). The engine (T692–T695), the values (T706, T724), the pairing (T725) and the window's numbers (T726) are there, all in `done/`. This task puts them into the
  safe write, with the checks that a wrong copy cannot pass.
- **The user notices:** nothing. No write of the app uses it.
- **What must never happen:** a sidecar is replaced by a copy in which something other than the asked change differs, or in which ExifTool does not read the values that were asked for; a failure at any step leaves the sidecar changed or gone, or a temporary file without a journal entry; a full
  disk, a lock or a stopped ExifTool is taken for a refusal; what ExifTool writes today becomes different.
- **Crate:** `rawstride-metadata`. **Files:** a new `src/sidecar_write.rs` with `src/sidecar_write/tests.rs`; `src/safe_write.rs` and its `meanwhile_tests.rs`; `src/lib.rs`; `src/read.rs` and `src/sidecar_settle.rs` only to let the new module read a sidecar's JSON and compare values; `src/properties.rs` and the
  tests that name the list type of Licensor (point 8); `docs/architecture.md`, `docs/test-inventory.md`.
- **What:**
  1. **The transaction gets a writer** (`Transaction` in `safe_write.rs`): ExifTool with the plan's arguments, as today, or RawStride with finished bytes. Everything around it is the same for both and is not written twice: the prechecks, the names, the journal, the flush, the comparison just before the
     replace (Q-E25), the replace, the backup and the final check.
  2. **`ExifTool::write_own_from`** (`pub(crate)`) takes what `write_from` takes and the `Metadata` that the plan was made from. It is for a manufacturer RAW's sidecar, one that is there or a new one; for another file it is a refusal. The steps: `SidecarBuild::read` of the bytes in `Before`; `settle`; the new bytes, from `change`
     or `new_sidecar`; the transaction. The bytes that the engine read are those in `Before`, never read again from the disk.
  3. **Nothing to do:** a plan without arguments, new bytes that are the old ones, and `new_sidecar` that gives none are `WriteReport::Unchanged`. No file is touched, and the `Report` is still given.
  4. **The answer** is the `WriteReport` and settle's `Report`, or one of two kinds of failure:
     - **a refusal** (Q-E24), with its reason in words: the engine cannot read or change the sidecar, `settle` says ExifTool is to write (with its `left` and `Report`), the engine panicked (Q-E15), the sidecar is over the limit in point 7, or the copy did not pass a check in point 5 or 6;
     - **a failure as today** (`SafeWriteError`): everything else, among it a full disk, a lock, an ExifTool that does not answer, and the sidecar changed meanwhile.

     After a refusal the copy is deleted, the journal entry ended and the sidecar untouched. If the copy cannot be deleted it is a failure, not a refusal.
  5. **Nothing else changed.** The engine's own check runs in `change`. After it `verify_copy`, or `verify_new_sidecar`, runs on the copy as today, with what the plan may change.
  6. **The right values** (new; `verify_copy` says nothing of what the plan changes). ExifTool reads the copy as RawStride reads a sidecar, and each changed property must be read as was asked:
     - a property of the table as the planned `Metadata` has it, compared as `sidecar_settle.rs` compares fields; a removed one is not there;
     - a list or structure that was left as it is, as it was read before; one with a changed position only, with the new position;
     - what is not in the table (`lr:hierarchicalSubject`, `xmp:RatingPercent`, the four `exif:GPS…`, `tiff:Orientation`, the three dates of a corrected capture time) from the copy's JSON, against the change's own value;
     - coordinates and heights with the tolerance that `sidecar_changes/tests.rs` states, white space exactly.

     A property that has no such comparison is a refusal, not a pass.
  7. **A lower limit for the write:** a sidecar over 8 MB, and new bytes over 8 MB, are a refusal. Changing one of 63 MB took 2.4 GB of memory, and four writes run at once. `MAX_BYTES` stays for reading.
  8. **Licensor is an ordered list** (`Seq`), as PLUS, which owns the property, specifies it; the property table's list type said `Bag`. ExifTool warns when it later writes a file with a `Bag`, and the safe write refuses that warning. A list that is there keeps its type, as for other properties.
- **Edge cases:** no sidecar; an empty file; a sidecar in UTF-16; `.XMP` in capitals; a sidecar that is read-only or locked; one changed, removed or added by another program at each step of the transaction; no room for the copy; the copy's name taken; a panic in the engine; ExifTool that stops
  between the copy and its reading; a rating, a rotation and a capture time (no list of structures; `Metadata` may be empty for a rotation); a write where one list is left and other fields change; a write where everything asked for is left; a text with a line break or white space at its ends; a clear of the only property.
- **Tests to add:**
  - each edge case, with the sidecar's bytes, the folder's files and the journal afterwards written out;
  - for the five kinds of write in `edit.rs` and `capture_time.rs`, with ExifTool: RawStride's copy and ExifTool's are read the same, but for the differences that `sidecar_changes/tests.rs` already lists;
  - the checks refuse bad copies: a test hook changes the engine's bytes before they are written, once for each kind of value: a wrong value, a missing one, a removed neighbour, a value in another property, a wrong language, two entries of a list that changed places, a cut-off file. Each is a refusal with the
    sidecar untouched;
  - a refusal and a failure at every step are told apart;
  - the arguments and answers of ExifTool's writing are the same as before (the golden tests stay as they are).
- **Tests that change:** those that write out Licensor's list type. No other expected value changes.
- **Not in this task:** what follows a refusal, the setting, and any use by the app (next part); showing the `Report` (4c); JPEG, TIFF and DNG.
- **Rules:** `AGENTS.md` §3, §4 (clean room: nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code of the safe write. Waits for its cold read. Licensor's type is from the PLUS XMP specification (ns.useplus.com/LDF/ldf-XMPSpecification) as a web search gave it; the page itself was not opened |
