# T709. H2: a rating key writes only the half it changes — Blocked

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
  4. **Shown at once:** the last read value with the unanswered changes on top, half by half. A folder read that comes after a key press gives the other half its value from the file. A successful write confirms only its own half;
     a failed one takes back only its own half, and not one with a newer change.
  5. **Catalog tabs** get the rating as it is shown after the answer, not only the half that was written.
  6. **The undo of a rejection** gives back the stars only, since X changes nothing else: a label set after the X stays.
- **Not changed:** what a rating writes beside its value (`xmp:RatingPercent`), the texts of a failed write, the template, the metadata window, the answers of the golden tests for a rating with both halves changed.
- **Accepted:** the other program's label is in the file but shown first when the folder is read again (F5), as today; T708's following task reads the values again after a collision. A key that sets or removes a label replaces the
  label in the file, also one RawStride has not shown: the user changed that half.
- **Edge cases:** a key before the folder's read, and when that read failed; stars and label from two keys in one, two and three writes; the first of two writes fails; a rejected image; the stars a camera has set in the RAW file
  (`known-limits.md`): a label key must not write or show them; no sidecar and a key that removes what is not there (no sidecar is made).
- **Tests to add:** from the key to what the worker is given, for each key, one image and several; each of point 3 and 4 and the edge cases in the store; with ExifTool: a sidecar with a label written after the read keeps it after a
  star write, and the other way round, also when the label is one RawStride does not know, for a JPEG as well; the undo of X keeps a new label.
- **Tests that change:** those that expect both halves in a rating write, only in that. The review goes through each of them.
- **Not in this task:** comparing the sidecar (T708); reading the values again; the metadata window's lists.
- **Rules:** `AGENTS.md` §3, §4 (nothing from ExifTool's source, which is not to be opened), §5, §7. No new dependency. The branch is `h2/sidecar-changed-meanwhile`.
- **Done when:** `.\tools\check.ps1` is all OK, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Written by the reviewer from T708's cold read and the code. Waits for its cold read |
