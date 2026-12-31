# T728. H2: the five writes can use RawStride's copy, and ExifTool takes over after a refusal; still off — Blocked

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E26, Q-E31, Q-E33); part 4b2 in `plans/h2-chain.md` (owner, 2026-12-31). T727 made the write; no write of the app calls it.
- **The user notices:** nothing. Every sidecar is still written by ExifTool until 4c has made the notices.
- **What must never happen:** ExifTool writes after a failure (a lock, a full disk, another program's change), only after a refusal; a list that was to be left is written by ExifTool instead; the image's position says something else than the first place's; another program's change is overwritten because
  a second attempt was made; the way back in `settings.txt` is lost when RawStride saves its settings; what ExifTool writes today becomes different.
- **Crates:** `rawstride-metadata`, and in `rawstride` the settings alone. **Files:** `src/sidecar_write.rs` and its tests, `src/edit.rs`, `src/capture_time.rs`, `src/safe_write.rs` with `meanwhile_tests.rs`, `src/backend.rs`, `src/exiftool.rs`, `src/worker.rs`, `src/test_support.rs`; `crates/rawstride/src/settings.rs`; what only follows a changed
  parameter in other files; `docs/architecture.md`, `docs/test-inventory.md`, `docs/tasks/known-limits.md`.
- **What:**
  1. **One way for all five writes** (rating and label, edits, template, rotation, capture time; the import uses the template's). Where each now gives its plan to the safe write, it gives it to one shared function with the metadata the plan was made from. For a manufacturer RAW, when RawStride is chosen as the writer, that function
     tries RawStride's copy. For every other file, and when ExifTool is chosen, it does exactly what is done today.
  2. **After a refusal, and only then, ExifTool writes.** What the refusal says is to be left is put back as it was read, the image's position too when the report says it is left, and the plan is made again from that. A plan that then has nothing to write is `Unchanged`. The second attempt has its own copy, journal entry and
     check. A failure of either attempt is the write's answer, as today.
  3. **The same reading of the sidecar serves both attempts.** ExifTool's attempt compares the sidecar before its replace with the bytes taken before the values were read, so a change by another program in between is seen there and the write starts over once, as today (Q-E25). A new start tries RawStride's copy again.
  4. **Details that RawStride does not know, when ExifTool takes over:** waits for the owner (Q-E40 below).
  5. **What happened is kept for 4c**, for each write: which writer made the file, why RawStride refused, and the `Report`. It is taken from the tool after the write, in the way it is told today that a write started over, so the answers of the writes do not change. It is cleared when a write begins and at a new start, so that one image never
     gets another's. After a refused copy nothing is said to be kept. The worker and the import take it and do nothing with it yet.
  6. **The choice of writer** is one of the options that a write gets. Its default is ExifTool, and the app always gives ExifTool until 4c. The rotation has no options today and gets them.
  7. **The way back** (Q-E26): the line `sidecar_writer = exiftool` in `settings.txt`, read at start and written back whenever the settings are saved, but only when it was there. Another value gives a problem in the log, as other keys do, and is not used. It is not shown in the program.
- **Edge cases:** each of the five writes, written by RawStride, refused, and failed; a refusal before any copy and one after; both writers say no; a write where one list is left and other fields change; one where all that was asked is left; a position with the places left; a conflict or a list with qualifiers in the same write; the
  sidecar changed, removed or added between the two attempts, once and twice; a sidecar in `.XMP`; no sidecar; four writes at once, and the import's own pool beside the worker; a template that sets City where a later place has only unknown details (today an empty entry is left there); JPEG, TIFF and DNG.
- **Tests to add:** the edge cases, with the sidecar's bytes, the folder and the journal afterwards; that no failure of any kind is followed by a second attempt; that a write leaves no note for the next; the settings line read, kept, wrong and missing; the golden tests as they are with ExifTool chosen.
- **Tests that change:** those that call the rotation's write, for its new parameter.
- **Known limits to write:** two unknown details with the same name (the chain's list, "From T727's build" and "From T725's build"), and a field that is an empty list inside an entry. They are written as true from when it is turned on.
- **Not in this task:** any text shown to the user, and turning it on (4c); Licensor's list type; the comparison on real sidecars (the chain's 5).
- **Rules:** `AGENTS.md` §3, §4 (clean room: ExifTool's source is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

**Q-E40, for the owner.** RawStride cannot write a sidecar itself, so ExifTool does it, and the user has changed a place, a person or an artwork that holds a detail RawStride does not know. ExifTool writes such an entry anew, so the detail is lost, as today (Q-E31). Proposal: that list is left as it is, the other changes are
saved, and the notice names the image and the list, as Q-E33 has it for a detail that cannot be tied to an entry. The cost: that place cannot be changed in RawStride for such an image. The other way: ExifTool writes it, the detail goes, and the notice says so. Removing the whole list removes the details in both.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code of the five writes. Waits for its cold read and for the owner's answer to Q-E40 |
