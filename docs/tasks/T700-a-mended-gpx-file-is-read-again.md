# T700. L7: a mended GPX file is read again — Ready for review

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
| 2026-12-24 | Ready for review | Built: `add` in `match_gpx_files.rs` puts a new entry (new id, not started) in the place of a refused one and returns true. 3 tests added, none changed. Run in a copy patched to link on Linux: the 11 tests of `match_gpx_files`, 60 times in a row, all passed; the library's tests, 2020 passed and 38 failed, the same 38 as without the change (2017 passed). 5 rules broken one at a time, each caught. Clippy for the Windows target, test code too: no warning but the missing `rc.exe`. `check.ps1` was not run (no Windows), so there are no `Mode`, `PW_TESTDATA` and `Tested state` lines; the reviewer runs it on GitHub |
