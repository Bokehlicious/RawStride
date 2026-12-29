# T708. H2: a sidecar another program saves meanwhile is not overwritten — Done

- **Why:** ADR 0032 H2, Q-E25, Q-E32 and Q-E35–Q-E37; task 4a of `plans/h2-chain.md`. The safe write replaces a RAW file's sidecar without looking at whether another program has saved it
  since RawStride read it, so that change is lost (`safe_write.rs`, `replace`).
- **The user notices:** normally nothing: both changes are in the file. Otherwise one of Q-E37's three texts, or, after a cut-off write, the kept file's name in the message at the next start.
- **What must never happen:** another program's saved sidecar is lost or replaced without the user being told; the kept file is deleted, also at the next start; a write that failed is shown as saved, or one that was made as not saved.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `safe_write.rs`, `edit.rs`, `capture_time.rs`, `journal.rs`, `lib.rs`, `worker.rs`, and `read.rs` only for looking up the sidecar; in the shell `metadata.rs`, `ratings.rs` and `orientations.rs` (the
  answers), `editor.rs`, `capture_time_text.rs`, `shell_text.rs`, `import_worker.rs`, `import_text.rs`, `match_gpx_summary.rs`, `capture_summary.rs`, `main.rs` for what does not compile without it and for showing the texts; the crates' tests; `docs/test-inventory.md`.
  A file outside these that has an exhaustive `match` on a changed enum may get its arm; say which.
- **Looks like:** no new part. The texts go where a failed write's reason and a write's notices go today (the message line, Tasks' error list, the metadata window, the summaries of the capture time, the import and Match GPX Track).
- **What:**
  1. **The sidecar's bytes and its name as stored, or that there is none, are taken before the values are read,** in each of the five writes: rating, edits (also a matched position), template, orientation, capture time.
  2. **They are compared just before the replace,** after the copy is written, checked and flushed, by reading the file again. The size and the time are not enough. A write whose plan is empty compares nothing, as today.
     A sidecar that cannot be read then is a failed write, never "the same".
  3. **A sidecar that has changed or appeared starts the whole write over, once,** from 1: the values are read again and the change is made on them. The first copy and its journal entry are gone before that. A check that refuses the
     second time (the capture time is no longer the expected, say) refuses as today.
  4. **A second difference** fails the write, with a kind of its own; the sidecar is untouched and no copy is left. **A sidecar that has disappeared** fails at once, with another kind, and none is made (Q-E35).
  5. **The same comparison after any failure before the replace** that left the sidecar as it was (the check of the copy, a lock, a sidecar that appeared when a new one was to be moved in): a difference counts as in 3 and 4. If there is none, the failure is as today.
  6. **The backup is compared before it is deleted** (Q-E32), with the bytes of 1. If it differs, or cannot be read, it is kept, its journal entry ended, and the write has succeeded with the kept file's name in its report. The final check's failure keeps the backup as today.
  7. **All five writes tell the shell** of a kept file, also the rating and the orientation, which have no report today, and also when the program is closing. It is a write that succeeded: the rating is confirmed, and the text comes where failures come.
  8. **The next start** (`journal.rs`): with both the original and the backup of a **sidecar** present, the backup is kept, the copy deleted, the entry ended, and the message at the start names the sidecar and the backup (Q-E36). An image's backup is deleted as today.
     A backup with the same bytes as the sidecar may be deleted.
  9. The import's own pool goes through the same functions and gets the same protection.
- **Not changed:** a JPEG, TIFF or DNG is written, and its backup handled, as today; the journal's form, the names, `verify_copy`, the final check, `write_safely`'s signature (`tests/safe_write.rs` and `rawstride-imagecheck` call it), and the golden answers: what is new in a
  report is a variant or a field that only a kept file shows.
- **Edge cases:** the five of 3 and 4 for a sidecar with and without other metadata; `.XMP` in upper case, and a name whose case alone has changed (not a difference in itself; the stored name is used); the same size and time but other bytes; two of
  RawStride's own pools on one sidecar; a sidecar shared by two RAW files; a batch where one image is refused (the others are written); another program saving right after the replace (the final check fails: both files are left).
- **Tests to add:**
  - changed, removed and added between the reading and the replace, once and twice, for each of the five writes: the other program's value and ours are both in the file; after a refusal its bytes are exactly the other program's, and no copy, backup or journal entry is left;
  - a difference that first shows as another failure (5), and a failure without a difference;
  - a backup that differs is kept with its bytes, and `Journal::recover` leaves it; one that is the same is deleted; recovery for a sidecar and for an image, each with both files present;
  - a JPEG as today; each new text wherever it is shown; the rating and the orientation after a kept file, and at exit.
  - The other program's change is made at a named step inside the write: `ImageCheck::release` runs once in each attempt, after the values are read; between the comparison and the replace a hook that only tests have. No second thread and no sleep (`docs/TESTING.md` §4.8).
- **Not in this task:** reading the values again and showing them (the next task); the new engine (4b); the line about who wrote (4c); a lock against other programs.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from the chain's list and the code. Waits for its cold read and the owner's answers on the texts, and on a rating key that also writes the label it was shown (`ratings.rs`, `apply`): a label another program has set since the folder was read is overwritten, and starting over does not help |
| 2026-12-29 | Blocked | Cold read: the findings above. Waits for the owner's answers on the split, on 2 and 5, and on the texts |
| 2026-12-29 | Blocked | The owner approved the split, 2 and 5 of the findings and the texts (ADR 0032 Q-E34–Q-E37). T709 comes first; then this task is rewritten against the code as it is |
| 2026-12-29 | Blocked | Rewritten with the owner's answers and the cold read's findings (they are in the commit before this one); reading the values again is a task of its own after it. Waits for T709 to be Done |
| 2026-12-29 | Open | T709 is Done |
| 2026-12-29 | Ready for review | Points 1 to 9 built: `Before` takes the sidecar before the values are read; the safe write compares it just before the replace, and after another failure; `start_over_once` runs the whole write once more; a replaced file with other bytes is kept and told by all five writes, in the import and at exit; the recovery keeps a sidecar's differing backup. Run on Linux: `cargo fmt --all --check` and clippy for the Windows target clean; `cargo test -p rawstride-metadata`, and the shell crate's library and binary tests in a copy adapted to Linux, with no other failures than before the task. `check.ps1` is not run. The Windows-only tests of the transaction ran only in a Linux copy with the file calls emulated: all pass but the three that need Windows file locking. Faults put into copies, one for each point and edge case, each failed a test |
| 2026-12-29 | Ready for review | Review: the reviewer read all the code against points 1 to 9 and found no fault. The independent review of T708 and T709 found none in T708 and one in T709, confirmed in the code: a folder read sent after an X's write, answered while a later star key of the image waited, was noted as the stars the X had replaced, so the undo of the move could give back -1. Corrected by the reviewer: `RatingStore::follow_stars` remembers the first write of the stars since the X, and a read after it is not noted; two tests, both fail without the correction. Two cases it found by reading stay as they are, as theoretical: a version saved in the last moment is kept but not named when the final check then fails as well (the text says that the earlier version is kept as a backup); and an X sent before the folder's first read, when the worker's queue has a place free just between the two, is undone to no stars |
| 2026-12-29 | Done | Review: approved, with the independent review of the row above, which covers T709 too. `check.ps1` on GitHub (Windows, run 52515934620) all OK: 5935 passed, 0 failed, 173 ignored, the Windows-only tests of the transaction among them. The first run (52512486825) passed every test and failed in `cargo doc` on two comment links, corrected.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 3adce344fd265ee11dcb90cba86041e202339257<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>`test_support.rs` was changed outside the task's list, a test helper. Left: reading the values again is T710 |
