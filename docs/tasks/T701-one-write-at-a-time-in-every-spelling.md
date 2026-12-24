# T701. One write at a time to a file, however its folder is spelled — Ready for review

- **Why:** found by the review of the whole of ADR 0028 L7 (owner, 2026-12-24); older than L7. When the same folder is open as `D:\Photos` in one tab and `d:\photos` in another, two writes to one image, for example a rating and a position, are not kept apart: both can start from the same original, the later one replaces the earlier, and both count as written. Not seen in use.
- **Crates:** `rawstride-metadata`. **Files:** `src/write_pool.rs`; `CHANGELOG.md`, `docs/test-inventory.md`.
- **What:** the key that decides which writes may run at the same time compares the folder without regard to letter case, as it already does the file's name. It is still compared part by part, as a path, so that `/` and `\` stay the same on Windows as today. Nothing else changes: the order of writes to one image, the writes of different images side by side, and the path each write uses, which keeps the spelling it was given. On a system where two such folders are two places, their writes wait for each other, which costs time only.
- **Tests to add:** two spellings of one folder give one key, with a letter outside a–z (Å), a drive letter and a network share; two different folders do not; on Windows `D:/Photos` and `d:\photos` give one key; in the pool, two jobs under two spellings never run at the same time and run in the order given, shown without a sleep (`docs/TESTING.md` §4.8): the first waits to be let go, and a third job with a key of its own, given after both, answers first.
- **Tests to change:** `write_key_is_the_folder_and_the_stem_in_lower_case`, for the folder only.
- **Not in this task:** other ways to one folder (a `subst` drive, a link, `\\?\`); the metadata worker's pool and the import's pool, which stay two (`known-limits.md`).
- **Rules:** no new dependency.
- **Done when:** `.\tools\check.ps1` is all OK (the reviewer runs it on GitHub), an independent code review has read the diff (`reviewing.md` §8), and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-24 | Blocked | Written from the review of the whole of L7, whose finding the reviewer checked in the code; the owner's yes the same day. Waits for its cold read |
| 2026-12-24 | Open | Cold read (with T699): compared as text, the folder would have lost today's equality of `/` and `\`; written in, with a test, and how the pool's test waits. It confirmed that the key decides only what may run at the same time, and that no job can wait for ever or lose its order |
| 2026-12-24 | Ready for review | Built: `write_key` in `write_pool.rs` holds the folder in lower case, still as a path. 3 tests added, 1 changed for the folder only. Run on Linux: the new and changed tests 500 times in a row and all 19 of `write_pool` 50 times, all passed; 4 rules broken one at a time, each caught. Clippy for the Windows target, test code too: no warning. Not run: `both_separators_of_windows_give_one_key` (Windows only) and the rest of the crate's tests. `check.ps1` was not run (no Windows), so there are no `Mode`, `PW_TESTDATA` and `Tested state` lines; the reviewer runs it on GitHub. The independent code review (`reviewing.md` §8) remains |
