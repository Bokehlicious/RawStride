# T721. K10e: the groups' numbers — Blocked

- **Why:** ADR 0030 §5.10, K-Q186, K-Q189, K-Q213, K-Q216 and K-Q225. T673 shows the collections' numbers, T718 made a
  group's number, T720 shows the groups. Task 3b of [`plans/k10e-chain.md`](plans/k10e-chain.md).
- **The user notices:** the number of images in brackets after a group's name, as "Birds (1,234)", the same as its tab shows.
- **What must never happen:** a number of other contents than the group has now, of other settings or of another opening of the
  catalog; a number for a group that leaves a collection out; a collection whose number never comes because of the groups.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `collection_numbers.rs`, `catalog_query.rs`,
  `library_catalog.rs`, `library_view.rs`, `main.rs`, `lib.rs`; `docs/test-inventory.md`.
- **Looks like:** a collection's row with its number (`collection_number_row_text`).
- **What:**
  1. **The number** is `smart_group_number`'s for the contents that `group_kinds` gathers, with the saved editor profiles and Show
     Exports as Own Images: each image once, so it is not the sum of the collections'. The tab's title has none.
     - A group with a collection that cannot be opened, at any depth, has no number and is not counted (K-Q225).
     - A group without any collection has 0, without asking the worker.
     - A failed count shows no number and is tried again as a collection's, also when the group is too large for SQLite.
  2. **The same rounds** as the collections (`CollectionNumbers`): one count at a time, counted again after the
     same writes and settings, the old number staying meanwhile, the same pace. Of those that are due, collections go
     before groups; each of both is still reached before any is counted a second time.
  3. **Only rows that are drawn** (K-Q216): a collection or a group inside a folded group is not counted and holds up no
     round. Its number is kept; unfolded again, it is shown and counted again when a write has come since. A count already
     sent is let finish. Folding and unfolding ask for no search and no frame beyond the click's.
  4. **Changed contents** take the number away at once, also a folded group's: when a collection in the group, at any depth,
     is made, removed, gets other rules, can no longer be opened, is moved in or out, or its Folder rule follows a folder. The same for every group
     above it. An answer to the old contents is thrown away.
     - A new name, or a move within the group, keeps the number of that group and of those above it.
  5. **Everything else as T673 and T719:** a count gives way to the user's requests and is made again; nothing is sent without
     the catalog or while the section is not seen; "Start a New Catalog…" is greyed while a count is not answered.
  6. **A very deep tree** (10,000 groups in each other, all unfolded): the window does not wait. Contents are gathered for the one
     count that is sent, not for every group at once, and after a change of the list the groups that it
     concerns are found without gathering each group's contents.
- **Tests to add:**
  - through the drawing: a group's number equals the images its newly opened tab shows: collections that overlap, an
    export hidden under its original in another collection, groups in groups, 0 for an empty one, none with a collection that
    cannot be opened three levels down;
  - each change of point 4, at the top of the group and three levels down: the numbers of the group and of all above it are gone at once and
    the new come, those beside it stay; a late answer to the old contents is not shown; a new name and a move within keep them;
  - in a folded group: no count is sent, the round goes on without it; unfolded, the old number and then the new;
  - in plain Rust with a made-up clock (as T673's): collections before groups; each reached while writes keep coming; a
    group that fails holds up nothing; folded in the middle of a round;
  - the settings, the catalog turned off and on during a group's count, and a count stopped by a search;
  - 10,000 groups in each other: one number after the other, no crash.
- **Not in this task:** making, moving, renaming and removing in the program, the glossary, the change log (task 4); a faster
  count.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions,
  except where one compares a group's row text or builds a whole struct that changes.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 3b of the chain. Waits for its cold read |
