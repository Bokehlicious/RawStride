# T700. L7: a mended GPX file is read again — Open

- **Why:** the review of the whole of ADR 0028 L7 (owner, 2026-12-24: L7-Q59). The user notices it: a GPX file that is refused as damaged, then mended in another program and chosen again with Add…, keeps its old error, with no word that nothing happened. Only Remove and then Add… helps.
- **Crates:** `rawstride`. **Files:** `src/match_gpx_files.rs`; `docs/test-inventory.md`.
- **What:** adding a file that is in the list and was refused reads it again, in its own row and place in the list: the row shows that it is read, then its times or the new error. It counts as a new file: a new id, so that a late answer is not taken for the new one, not started yet, and `add` returns true. A file that is read or usable and is added again still counts once and is not read again. The refusal shown above the buttons goes away as when a new file is added.
- **Tests to add:** a refused file added again, then usable, and refused once more; its place among other files; one added, removed while it is read, added again and refused, then added once more: the answer of the very first read, coming now, is not taken; a usable one and one being read, added again.
- **Tests to change:** none.
- **Rules:** no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub) and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | Blocked | Written from the review of the whole of L7, whose finding the reviewer checked in the code; the owner's yes the same day. Waits for its cold read |
| 2026-12-24 | Open | Cold read (with T699): the test of a late answer could not happen as it was written; how the file is read again is named |
