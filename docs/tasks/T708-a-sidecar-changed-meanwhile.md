# T708. H2: a sidecar another program saves meanwhile is not overwritten — Blocked

- **Why:** ADR 0032 H2, Q-E25 and Q-E32; task 4a of `plans/h2-chain.md`. The safe write replaces a RAW file's sidecar without looking at whether another program has saved it
  since RawStride read it, so that change is lost (`safe_write.rs`, `replace`).
- **The user notices:** normally nothing: both changes are in the file, and the other program's new values are shown. If the sidecar changes again during the second attempt, nothing
  is saved, and the reason says that another program was saving it. If it changed in the last moment, RawStride's version is in place, and a message names the file beside it that holds the other program's version.
- **What must never happen:** another program's saved sidecar is lost, or replaced, without the user being told; the kept file is deleted, also at the next start; a write that failed is shown as saved.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `safe_write.rs`, `edit.rs`, `capture_time.rs`, `lib.rs`, `worker.rs`; in the shell `metadata.rs`, `editor.rs`, `capture_time_text.rs`,
  `import_worker.rs` and, for reading the values again, `main.rs`; the tests beside them and `tests/safe_write.rs`; `docs/test-inventory.md`.
- **Looks like:** no new part. The texts go where a failed write's reason and a write's notices go today (the message line, Tasks' error list, the metadata window, the capture time's and the import's summaries).
- **What:**
  1. **The sidecar's bytes, or that there is none, are taken before the values are read,** in each of the five writes: rating, edits (also a matched position), template, orientation, capture time. Its name as stored is part of it.
  2. **They are compared just before the replace,** after the copy is written, checked and flushed. A sidecar that has changed, gone or appeared is a difference. A sidecar that cannot be read then is a failed write, never "the same".
     A write whose plan is empty compares nothing and writes nothing, as today.
  3. **A difference starts the whole write over, once,** from 1: the values are read again and the change is made on them. The first copy and its journal entry are gone before that. A check that refuses the
     second time (the capture time is no longer the expected, say) refuses as it does today.
  4. **A second difference** fails the write with a kind of its own, the original untouched, no copy left.
  5. **The backup is compared before it is deleted** (Q-E32), with the same bytes. If it differs it is kept, its journal entry is ended so that the next start does not delete it, and the write
     reports that it succeeded and the kept file's name. All five report it; the rating and the orientation have no report to the shell today.
  6. **After a write that started over or kept a backup, the image's values are read again** and shown: stars, label, rotation, capture time and the open panels. A newer key press not yet written keeps its shown value.
  7. The import's own pool goes through the same functions and gets the same protection.
- **Not changed:** a JPEG, TIFF or DNG is written as today; the journal's form, the names, `verify_copy`, the final check.
- **Edge cases:** no sidecar, then one appears; one that disappears; `.XMP` in upper case; the same size and time but other bytes; two of RawStride's own pools on one sidecar; a sidecar shared by two RAW files;
  a batch where one image is refused (the others are written); the program ends between the replace and the comparison.
- **Tests to add:** changed, removed and added between the reading and the replace, once and twice, for each of the five writes; the other program's value and ours are both in the file afterwards; the
  second refusal leaves the other program's bytes exactly; a backup that differs is kept with its bytes, and `Journal::recover` leaves it; one that is the same is deleted as today; a JPEG as today; each new text; the values
  read again. The change is made by the test at a named step inside the write, not by a second thread and a sleep (`docs/TESTING.md` §4.8).
- **Not in this task:** the new engine (4b); the line about who wrote (4c); a lock against other programs.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## The cold read's findings (2026-12-29)

Read again in the code by the reviewer: 1, 2 and the plain lists of 3; the rest is the cold read's. The task's text is changed when the owner has answered.

1. **A rating key writes both halves.** `apply` and `set_many` (`ratings.rs`) copy the whole shown rating, and `write_rating_safely` writes stars and label. A label another program has set since the folder was
   read is cleared by a star key, and a star by a label key. So it is while the folder's read has not come: the key starts from an empty rating. Starting over repeats the loss.
   Proposed: a task of its own before this one; the key sends only what it changes, merged in the queue, and the write answers with the whole rating. X's undo still gives both.
2. **The next start deletes a backup** when the original exists (`journal.rs`, `resolve`), also another program's version: when the program ended between the replace and the comparison, and when the original
   could not be put back and another program made a new sidecar. Proposed: for a sidecar with both files present the backup is kept, the entry ended, and the file named in the message at the start.
   Needs `journal.rs` and `shell_text.rs`. A backup that only could not be deleted is then also kept.
3. **The metadata window** sends a changed list of the window's own image whole (`editor.rs`, `field_edit` and the structure lists), so a keyword another program has added since is dropped. The other marked images get
   added and removed entries only. Not in this task.
4. A backup that cannot be read counts as different: kept, the entry ended.
5. A sidecar that has disappeared: making a new one with our change alone can stand in the way of a program that saves by deleting and renaming. Proposed: nothing is saved and the user is told.
6. After any failure that left the sidecar as it was, the bytes are compared too; a difference counts as point 3's. Otherwise a change during ExifTool's copy is an ordinary failure.
7. The values are read again also after `Replaced`, `Lost` and the new refusal. The capture time's reread (`send_capture_rereads`) already gets stars, label and rotation; an answer that failed changes nothing. Catalog tabs need the reread value too.
8. The message about a kept file must be shown also when the program is closing.
9. A new `WriteReport` variant, used only when a write started over or kept a backup, leaves the golden answers as they are; `write_safely` keeps its signature. `RatingWritten` and `OrientationWritten` need a report, which means mechanical changes in tests.
   `backend.rs`, `test_support.rs` and the fakes in `import_worker.rs` and `catalog_index.rs` change if the trait does.
10. Tests: `ImageCheck::release` runs once in each attempt, after the values are read, so it can make the other program's change; between the comparison and the replace a hook in the tests only is needed.
11. **Size:** too large for one task. Proposed: the rating key; the metadata crate with the texts; the shell's reading again.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the chain's list and the code. Waits for its cold read and the owner's answers on the texts, and on a rating key that also writes the label it was shown (`ratings.rs`, `apply`): a label another program has set since the folder was read is overwritten, and starting over does not help |
| 2026-12-29 | Blocked | Cold read: the findings above. Waits for the owner's answers on the split, on 2 and 5, and on the texts |
| 2026-12-29 | Blocked | The owner approved the split, 2 and 5 of the findings and the texts (ADR 0032 Q-E34–Q-E37). T709 comes first; then this task is rewritten against the code as it is |
