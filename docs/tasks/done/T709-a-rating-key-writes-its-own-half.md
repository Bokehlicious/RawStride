# T709. H2: a rating key writes only the half it changes — Done

- **Why:** ADR 0032 Q-E34 (owner, 2026-12-29). A star key also writes the label RawStride shows, and a label key the stars (`ratings.rs`, `apply` and `set_many`; `edit.rs`, `write_rating_safely`). What
  another program has saved since the folder was read is then overwritten, and so is a value already in the file when the key is pressed before the folder has been read. T708 does not help: nothing needs to happen at the same time.
- **The user notices:** nothing in the ordinary case. A label set in another program is still in the file after a star key in RawStride, and a star after a label key.
- **What must never happen:** a star key changes or removes a label in the file, or a label key the stars; a key press is lost; two quick keys on one image give only one of them.
- **Crates:** `rawstride-metadata`, `rawstride`. **Files:** `lib.rs`, `edit.rs`, `worker.rs`, `backend.rs`, `test_support.rs`; in the shell `ratings.rs`, `metadata.rs` and `main.rs`, and the fakes in `import_worker.rs`
  and `catalog_index.rs`; the tests in both crates, `rawstride-metadata/tests/` included, where they call a rating write; `docs/test-inventory.md`.
- **What:**
  1. **A rating write says for the stars and for the label whether it is changed,** and to what; "removed" is not the same as "not changed". It is so all the way from the key to the write plan. A half that is not changed gives
     no argument for ExifTool and no change in `WritePlan::sidecar`, whatever the file holds.
  2. **The keys:** 0–5 and X change the stars only; the label keys and clearing the label change the label only. How a key chooses its value from what is shown is as today (X and a label again take it away), for one image and for several.
  3. **Two keys on one image before the first is sent** become one write with both changes; for the same half the last one holds. The order between images is as today.
  4. **Shown at once:** the last read value with the queued changes, and those sent after that read, on top, half by half. A read with a higher number than a sent write has seen it (the worker answers in order), as today. A folder read that comes after a key press gives the other half its value from the file. A successful write confirms only its own half;
     a failed one takes back only its own half, and not one with a newer change.
  5. **Catalog tabs:** an answer changes only the written half of what a tab knows of the image (`note_catalog_write`), with the value that was written, never one still unanswered. `keep_catalog_written` stores the confirmed rating, not one still unanswered.
  6. **The undo of a rejection** gives back the stars only, since X changes nothing else: a label set after the X stays. An X pressed before the folder has been read gives back the stars that read found, not "none":
     the read answers before the X's write. If that read failed, the undo does as today.
- **Not changed:** what a rating writes beside its value (`xmp:RatingPercent`), the texts of a failed write, the template, the metadata window, the answers of the golden tests for a rating with both halves changed.
- **Accepted:** after the undo of an X, a label set meanwhile is in the file but may be shown first after F5. The other program's label is in the file but shown first when the folder is read again (F5), as today; T708's following task reads the values again after a collision. A key that sets or removes a label replaces the
  label in the file, also one RawStride has not shown: the user changed that half.
- **Edge cases:** a key before the folder's read, and when that read failed; stars and label from two keys in one, two and three writes; the first of two writes fails; a rejected image; the stars a camera has set in the RAW file
  (`known-limits.md`): a label key must not write or show them; no sidecar and a key that removes what is not there (no sidecar is made); 0 on a RAW file with the camera's stars and no sidecar does as before, whatever that is: a test says what.
- **Tests to add:** from the key to what the worker is given, for each key, one image and several; each of point 3 and 4 and the edge cases in the store; with ExifTool: a sidecar with a label written after the read keeps it after a
  star write, and the other way round, also when the label is one RawStride does not know, for a JPEG as well; the undo of X keeps a new label.
- **Tests that change:** those that expect both halves in a rating write, only in that. Three more by name: the random sequences against a model (`ratings.rs`, `Model`), whose model goes half by half and which must still
  compare confirmed and shown after every step; the store's restore test; and `restore_rating_queues_the_rating` (`metadata.rs`). `read_updates_shown_only_when_its_id_is_newer_than_sent_writes` and
  `each_rating_answer_carries_its_sent_value_even_with_a_newer_rating_shown` keep what they check. The review goes through each of them.
- **Not in this task:** comparing the sidecar (T708); reading the values again; the metadata window's lists.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from T708's cold read and the code. Waits for its cold read |
| 2026-12-29 | Open | Cold read: nothing needs the owner. The reviewer read the findings in the code and wrote them into 4, 5, 6, the edge cases, what is accepted and the tests that change; among them an X pressed before the read, whose undo removed the file's stars |
| 2026-12-29 | Ready for review | Points 1 to 6 built: `RatingChange` goes from the key to the write plan; the store shows the confirmed rating with the unseen changes on top, half by half; the undo of an X gives back stars only, from the read that came before the X's write when X was pressed first. Run on Linux: `cargo fmt --all --check` and clippy for the Windows target clean; `cargo test -p rawstride-metadata` and the shell crate's library and binary tests in a copy adapted to Linux, with no other failures than before the task. `check.ps1` is not run. The Windows-only tests `tests/edit.rs` and `tests/edits.rs` ran only in a Linux copy with the file calls emulated: all pass but the one that needs Windows file locking; the other Windows-only tests are only type-checked |
| 2026-12-29 | Done | Review: approved. The code read against points 1 to 6 and the edge cases, and each changed test against "Tests that change"; no file outside the list. The independent code review (`reviewing.md` §8 point 3) is made once for this task and T708 together, after T708. `check.ps1` on GitHub (Windows, run 52503256276) all OK: 5893 passed, 0 failed, 173 ignored, the tests with ExifTool among them. The first run (52498965861) passed the same tests and stopped at `cargo audit` on `zbus` (RUSTSEC-2026-0724), raised to 5.19.1 with the owner's approval.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 9c6d9ee9c1b5bee98de3d1b7f64ffc7bf6e1fea8<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: 0 on a RAW file with the camera's stars and no sidecar fails, as before; in `known-limits.md`, "Stars set in the camera" |
