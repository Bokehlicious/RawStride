# T671. K10a1: the smart collections and their file — Done

- **Why:** ADR 0030 §5.10, K-Q184, K-Q187 and K-Q208 (owner, 2026-12-23): the user's smart collections
  are kept in a small file beside the program's settings, not in the catalog. This task makes the list
  of collections and that file, before anything the user sees is built on them.
- **The user notices:** nothing yet.
- **What must never happen:** a collection is lost or changes its meaning through a damaged file, a
  file from a newer RawStride, a full disk, a crash while saving or another window; a file that could
  not be read is written over; a change that was not saved looks saved.
- **Crates:** `rawstride`. **Files:** a new module in `crates/rawstride/src/` with its tests;
  `crates/rawstride/src/lib.rs` (the module and its exports only); `docs/test-inventory.md`.
- **What** (plain Rust, no window; the file's path is given by the caller, so tests never touch the
  user's own):
  1. **A collection** has an identity, a name and a set of rules (T669's `RuleSet`). The identity never
     changes with the name or the rules, and is never given to another collection, not even after a
     removal followed by a new reading or a restart.
  2. **The names** (K-Q184): spaces at the ends are taken away; an empty name, or one another collection
     has (case ignored, `Å` and `å` too), is refused, with errors that tell the two apart. A collection
     may keep its own name when it is changed. A file with two equal names is still read: K10e will
     allow them in different groups.
  3. **The file** is `smart-collections.json` in the folder of `settings.txt`; without `LOCALAPPDATA`
     there is no file, and opening says so. Every rule T669 can hold, the Folder rule too, reads back
     equal, with its texts, their order and every number exactly the same, infinite bounds included.
     `serde_json`, already a dependency, may as it is built here read a decimal number one step off.
     Its format is yours, with room for K10e's groups without converting the file. In it, a number
     that is not a small whole number is written as text, so that a version that does not know a
     rule (point 5) still writes its numbers back exactly.
  4. **Reading:**
     - No file: an empty list, and no file is made until something is saved.
     - A file that cannot be opened or understood, an empty one (0 bytes), one with two equal
       identities and one with a collection without a readable identity or name included: an error with the reason. Nothing can then be added, changed, removed or
       saved, and the file is left exactly as it is, until it is read again without an error.
     - A byte order mark at the start is accepted. A leftover temporary file is never read.
  5. **What this version does not know** (K10d and K10e add to the file): a collection with a readable
     identity and name but with a rule, condition, value or field that is unknown or refused by the
     rules' own checks is kept as one that cannot be opened. It has its name and identity but no rules,
     can be removed but not changed, and its name counts in point 2. Each save writes back
     everything in it that was read, and also unknown things outside the collections. Such a rule is
     never dropped, not even alone. Stars outside 1–5, and a label that is unknown or named twice,
     count as refused: today's types take them without an error and would change the rule.
  6. **Adding, changing and removing** one collection is saved at once: to a temporary file in the same
     folder, written to the disk, which then takes the old one's place, as `keys.txt` is. If the save
     fails, the list is as it was before the change, the old file is still there whole, and the error
     says why.
     - Right before a save the file is compared with what this list last read or wrote. If it is
       another, has appeared since, or cannot be read now, the save is refused with an error of its own.
       If it is gone, it is written anew. Two saves at the same instant are not guarded here: only
       the window that holds the catalog has an open list (K-Q26, task 4).
  7. **Letting go:** the list can be closed. After that every change is refused with an error of its own
     and the file is not touched; to go on, the file is read anew. Task 4 closes it when this window no
     longer holds the catalog (K-Q26).
- **Tests to add** (each in a temporary folder of its own):
  - Every field with each of its conditions, every star and label choice, Folder (a whole disk too) and
    any text, with All, Any and None, read back equal; texts with quotes, `\`, line breaks and `å`;
    numbers such as 1/3 s, infinity and a date before 1970.
  - The names: empty, only spaces, used, used with another case, its own; two equal names in a file.
  - The identity over a change of name and rules, a new reading; the newest removed, the file
    read anew and one added: a new identity.
  - Each kind of file in point 4: the answer, and the file's bytes unchanged after an attempted change.
  - An unknown rule, condition and field, nine stars, an unknown label and one named twice, and an unknown thing outside the collections: another
    collection is changed and saved, and the unknown is still all there; the collection cannot be opened
    or changed, and can be removed.
  - A save that fails, for adding, changing and removing: the list and the file are as before. The file
    changed by another program, made by one where there was none, or not readable at the save; the
    file gone; the list closed.
- **Not in this task:** when the file is read and closed, the section, its texts and messages, the
  order in the list (task 4); the window (task 5); a rule that follows a folder (task 6); groups (K10e).
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md`; no new dependency and no changed feature of one.
  The existing tests stay unchanged. No text for the user is written: errors are values that tell the
  causes apart.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only the
  files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 3 of [`plans/k10a-chain.md`](../plans/k10a-chain.md) (its chain review is in the list). Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): nothing stops the task. Written in: stars and labels that today's types take without an error; numbers as text; a file that has appeared or cannot be read at a save; an identity never used again, also after a new reading; a collection without a readable identity or name makes the whole file unreadable. Its one question, two windows saving at the same instant, is already decided: only one window holds the catalog (K-Q26) |
| 2026-12-23 | Ready for review | Added the list, stable identities, rule storage and guarded saves. Ten new tests. `check.ps1` all OK, 5209 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD a4b80eea45fcab973c204d537aa9f5b82f8704b2<br>Tested state: files ae799e453575e506e7bbb5f83ab88174a5f2358dcc762645865ce797eb4fb471<br>Tested state at end:<br>Tested state: HEAD a4b80eea45fcab973c204d537aa9f5b82f8704b2<br>Tested state: files ae799e453575e506e7bbb5f83ab88174a5f2358dcc762645865ce797eb4fb471<br>Tested state: unchanged during the run |
| 2026-12-23 | Open | Sent back after review. `check.ps1` all OK (reviewer: 5209 passed, 170 ignored, 0 failed, same `Tested state`). One thing left, point 2 "A collection may keep its own name when it is changed": when a file holds two collections with equal names, changing the rules of one under its own, unchanged name is refused as a name in use, so its rules cannot be edited without a new name. To do: a change that leaves the name as it is (after trimming) is not checked against the others; a new name still is, also one that differs only in case. Add a test: two equal names in a file, the rules of one changed under its own name, saved and read back, the other as before; adding a third with that name is still refused. Everything else reviewed and approved as it is |
| 2026-12-23 | Ready for review | Point 2 fixed. An unchanged trimmed name allows rule edits even with duplicate names. A regression test verifies both collections after reopening and checks that a case-only rename and a third duplicate are refused. `check.ps1` all OK, 5210 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD a4b80eea45fcab973c204d537aa9f5b82f8704b2<br>Tested state: files dc1b05a63c8ad8cdc85c8fccb2e3b3c55f6d1ce2dddc9de404392d54ab8090e1<br>Tested state at end:<br>Tested state: HEAD a4b80eea45fcab973c204d537aa9f5b82f8704b2<br>Tested state: files dc1b05a63c8ad8cdc85c8fccb2e3b3c55f6d1ce2dddc9de404392d54ab8090e1<br>Tested state: unchanged during the run |
| 2026-12-23 | Done | Review: approved. The one thing sent back is fixed and has its test; the rest was read against every point and test in the first review. No file outside the list. The reviewer's `check.ps1` all OK (5210 passed, 0 failed, 170 ignored), same `Tested state` as the row above, no code warnings. No leftovers. No line in `CHANGELOG.md`: the user notices nothing yet |
