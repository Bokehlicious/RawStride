# T728. H2: the five writes can use RawStride's copy, and ExifTool takes over after a refusal; still off — Blocked

- **Why:** ADR 0032 H2 (Q-E11, Q-E24, Q-E26, Q-E31, Q-E33); part 4b2 in `plans/h2-chain.md` (owner, 2026-12-31). T727 made the write; no write of the app calls it.
- **The user notices:** nothing. Every sidecar is still written by ExifTool until 4c has made the notices.
- **What must never happen:** ExifTool writes after a failure (a lock, a full disk, another program's change), only after a refusal; a list that was to be left is written by ExifTool instead; the image's position says something else than the first place's; another program's change is overwritten because
  a second attempt was made; the way back in `settings.txt` is lost when RawStride saves its settings; what ExifTool writes today becomes different.
- **Crates:** `rawstride-metadata`, and in `rawstride` the settings and the import. **Files:** `src/sidecar_write.rs` and its tests, `src/edit.rs`, `src/capture_time.rs`, `src/value.rs`, `src/safe_write.rs` with `meanwhile_tests.rs`, `src/backend.rs`, `src/exiftool.rs`, `src/worker.rs`, `src/test_support.rs`; `src/lib.rs` and
  `src/sidecar_settle.rs` for a public type and the comments that say nothing uses them; `crates/rawstride/src/settings.rs` and `src/import_worker.rs`; what only follows a changed parameter in other files; `docs/architecture.md`, `docs/test-inventory.md`, `docs/tasks/known-limits.md`.
- **What:**
  1. **One way for all five writes** (rating and label, edits, template, rotation, capture time; the import uses the template's). Where each now gives its plan to the safe write, it gives it to one shared function with the metadata the plan was made from. For a manufacturer RAW, when RawStride is chosen as the writer, that function
     tries RawStride's copy. For every other file, and when ExifTool is chosen, it does exactly what is done today.
  2. **After a refusal, and only then, ExifTool writes.**
     - Nothing is to be left: ExifTool gets the same plan. This is always so for the rating, the rotation and the capture time, whose dates are added after the plan is made and would be lost by a new one.
     - Something is to be left (only edits and templates): it is put back as it was read, and the plan is made again from that. When the places (Location Created) are among it, every change of the image's position is dropped too, whatever the report says: after a refused copy it says nothing of it, and ExifTool would write a
       position that the first place does not have (tried in the cold read). A new plan with nothing to write is `Unchanged`.
     - The second attempt has its own copy, journal entry and check. A failure of either attempt is the write's answer, as today.
  3. **The same reading of the sidecar serves both attempts.** ExifTool's attempt compares the sidecar before its replace with the bytes taken before the values were read, so a change by another program in between is seen there and the write starts over once, as today (Q-E25). A new start tries RawStride's copy again.
  4. **Details that RawStride does not know, when ExifTool takes over:** waits for the owner (Q-E40 below).
  5. **What happened is kept for 4c**, for each write: which writer made the file, why RawStride refused, and the `Report`. It is taken from the tool after the write, in the way it is told today that a write started over, so the answers of the writes do not change. It is cleared before a write can answer at all, also when it is
     refused at once, and at a new start, so that one image never gets another's. A write that fails leaves none. After a refusal of any kind the report is what ExifTool's write did: nothing is kept, the whole property is left also when only a list inside an entry was to be, no position is lost in what was left, and the
     position is left as point 2 says. The worker and both of the import's writes take it, also after a failure, and do nothing with it yet.
  6. **The choice of writer** is one of the options that a write gets. Its default is ExifTool, and the app always gives ExifTool until 4c. The rotation has no options today and gets them.
  7. **The way back** (Q-E26): the line `sidecar_writer = exiftool` in `settings.txt`, read at start and written back whenever the settings are saved, but only when it was there. Another value gives a problem in the log, is not used and is gone after
     the next save, as for the other keys. A change of the file while RawStride runs is overwritten, as today. It is not shown in the program.
- **Edge cases:** each of the five writes, written by RawStride, refused, and failed; a refusal before any copy and one after; both writers say no; a write where one list is left and other fields change; one where all that was asked is left; a position with the places left; a conflict or a list with qualifiers in the same write; the
  sidecar changed, removed or added between the two attempts, once and twice; a sidecar in `.XMP`; no sidecar; four writes at once, and the import's own pool beside the worker; a template that sets City where a later place has only unknown details (RawStride's copy keeps that place; ExifTool leaves an empty entry there, as today, and what it does after a refusal follows from point 4); JPEG, TIFF and DNG.
- **Tests to add:** the edge cases, with the sidecar's bytes, the folder and the journal afterwards; that no failure of any kind is followed by a second attempt; that a write leaves no note for the next; the settings line read, kept, wrong and missing; that
  the capture time and the rotation are written after a refusal; that the image's position and the first place's are the same after every refusal with the places left. ExifTool's safe write needs Windows, so these run there; a test in a pool uses sidecars that are really refused, since the hooks are per thread, and holds a write by a counter with a time limit, not by a barrier; the golden tests as they are with ExifTool chosen.
- **Tests that change:** those that call the rotation's write, for its new parameter.
- **Known limits to write:** two unknown details with the same name (the chain's list, "From T727's build" and "From T725's build"), and a field that is an empty list inside an entry. They are written as true from when it is turned on.
- **Not in this task:** any text shown to the user, and turning it on (4c); Licensor's list type; the comparison on real sidecars (the chain's 5).
- **Rules:** `AGENTS.md` §3, §4 (clean room: ExifTool's source is not to be opened), §5, §7. No new dependency. The branch is `h2/keep-unknown-details`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

**Q-E40, for the owner.** RawStride cannot write a sidecar itself, so ExifTool does it, and the user has changed a place, a person, an artwork or Creator's Contact Info that holds a detail RawStride does not know. ExifTool writes it anew, so the detail is lost, as today (Q-E31; tried for every kind of refusal). Proposal:
that property is left as it is, the other changes are saved, and the notice names the image and the property. The write's own reading knows of the detail in every such case. This changes Q-E31's second half for sidecars. The cost, on such an image: the property cannot be changed, only cleared as a whole; one place of several
cannot be removed; and **the image's position cannot be set, by hand or from a track, when a place holds such a detail,** since the position is also in the first place. The other way: ExifTool writes it, the detail goes, and the notice says so; then a rule is needed against the empty entry that a template's City can leave.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list and the code of the five writes. Waits for its cold read and for the owner's answer to Q-E40 |
| 2026-12-31 | Blocked | Cold read by an agent that had not seen the task, with trials on Linux and ExifTool 13.64; the reviewer checked its findings against the code. Corrected: the position is dropped whenever the places are left, the same plan is used when nothing is left (else a capture time or a rotation was lost), the files, the note after a refusal and a failure, the settings line, and Q-E40's costs. Found sound: the same reading for both attempts. Waits for the owner's answer to Q-E40 |
