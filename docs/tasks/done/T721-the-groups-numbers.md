# T721. K10e: the groups' numbers — Done

- **Why:** ADR 0030 §5.10, K-Q186, K-Q189, K-Q213, K-Q216, K-Q225 and K-Q230. T673 shows the collections' numbers, T718 made a
  group's number, T720 shows the groups. Task 3b of [`plans/k10e-chain.md`](../plans/k10e-chain.md).
- **The user notices:** the number of images in brackets after a group's name, as "Birds (1,234)", the same as its tab shows.
- **What must never happen:** a number of other contents than the group has now, of other settings or of another opening of the
  catalog; a number for a group that leaves a collection out; a collection whose number never comes because of the groups.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `collection_numbers.rs`, `catalog_query.rs`,
  `library_catalog.rs`, `library_view.rs`, `main.rs`, `lib.rs`; `docs/test-inventory.md`.
- **Looks like:** a collection's row with its number (`collection_number_row_text`).
- **What:**
  1. **The number** is `smart_group_number`'s for the contents that `group_kinds` gathers, with the saved editor profiles and Show
     Exports as Own Images: each image once, so it is not the sum of the collections'. The tab's title has none. The
     screen reader's name of the row is its text with the number.
     - A group with a collection that cannot be opened, at any depth, has no number and is not counted (K-Q225).
     - A group without any collection has 0, without asking the worker.
     - A failed count shows no number and is tried again as a collection's, also when the group is too large for SQLite.
  2. **The same rounds** as the collections (`CollectionNumbers`): one count at a time, counted again after the
     same writes and settings, the old number staying meanwhile, the same pace. Of those that are due, collections go
     before groups, and a failed count tried again goes after everything else; each of both is still reached before any is
     counted a second time. A collection without a number waits for no group but the one being counted; one counted again after
     a write can wait for one round, groups included (K-Q230).
  3. **Only rows that are drawn** (K-Q216): a collection or a group inside a folded group is not counted and holds up no
     round. Its number is kept; unfolded again, it is shown and counted again when a write has come since. A count already
     sent is let finish. Folding and unfolding ask for no search and no frame beyond the click's.
     - A folded entry, also one never counted or failed, asks for no frame. Which entries are unfolded is worked out again
       only when the list or the unfolded groups differ from last time. A group's text is kept in its row.
  4. **Changed contents** take the number away at once, also a folded group's: when a collection in the group, at any depth,
     is made, removed, gets other rules, can no longer be opened, is moved in or out, or its Folder rule follows a folder. The same for every group
     above it. An answer to the old contents is thrown away.
     - A new name, or a move within the group, keeps the number of that group and of those above it.
  5. **Everything else as T673 and T719:** a count gives way to the user's requests and is made again; nothing is sent without
     the catalog or while the section is not seen; "Start a New Catalog…" is greyed while a count is not answered.
  6. **A very deep tree** (10,000 groups in each other, all unfolded): the window does not wait. Contents are gathered for the one
     count that is sent, not for every group at once, and after a change of the list the groups that it
     concerns are found without gathering each group's contents.
     - `CollectionNumbers` gives each collection a revision, new whenever its rules or whether it can be opened change. One pass
       from the deepest groups up, without recursion, gives each group a 128-bit sum of hashes of (identity, revision), how
       many collections it holds and how many cannot be opened. A group whose sum or counts differ from before loses its
       number, and its count under way is refused. Moves within and new names leave them equal.
     - Entries are found through a map, and an answer rewrites only its own row.
- **Tests to add:**
  - through the drawing: a group's number equals the images its newly opened tab shows: collections that overlap, an
    export hidden under its original in another collection, groups in groups, 0 for an empty one, none with a collection that
    cannot be opened three levels down;
  - each change of point 4, at the top of the group and three levels down: the numbers of the group and of all above it are gone at once and
    the new come, those beside it stay; a late answer to the old contents is not shown; a new name and a move within keep them;
  - in a folded group: no count is sent, the round goes on without it; unfolded, the old number and then the new;
  - in plain Rust with a made-up clock (as T673's): collections before groups; each reached while writes keep coming; a
    group that fails holds up nothing; folded in the middle of a round;
  - the settings; the catalog turned off and on during a group's count (`leave_count`); in `catalog_query.rs` a group's count
    stopped by a search;
  - 10,000 groups in each other: the first three numbers come, one after the other, no crash.
- **Not in this task:** making, moving, renaming and removing in the program, the glossary, the change log (task 4); a faster
  count.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions,
  except where one compares a group's row text; those that build `CollectionCount` or call `next` and `set_collections` may follow a
  changed type or signature, with the same expected values. In
  `folding_leaves_the_file_of_collections_as_it_is_and_the_numbers_of_folded_rows` the group is unfolded before the counting.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 3b of the chain. Waits for its cold read |
| 2026-12-30 | Blocked | Cold read (a fresh agent; the reviewer checked its findings in the code). Written in: how the groups that a change concerns are found; an old test that counted in a folded group; no endless frames for folded entries; failed counts last; the screen reader's name; the tests. One question to the owner: how long a collection's number may wait for the groups' in a round |
| 2026-12-30 | Open | The owner accepted the wait for one round (K-Q230) |
| 2026-12-30 | Ready for review | Points 1–6 built. **How a change finds its groups:** `set_collections` gets the whole list, gives a collection a new revision when its rules or whether it can be opened differ, and adds the sums and the two counts up from the deepest groups. A row whose sum or counts differ loses its number, and its count under way is refused, also when the old contents come back. **A round:** of the drawn rows, each one that a write has overtaken once, collections first, then groups, then the pause; one without a number goes before the groups if it is a collection; a failed count goes last. A new round also waits until each drawn row without a number has been counted or has failed. The rules of a group are gathered by `group_kinds` when its count is sent. What is drawn is worked out in `CollectionNumbers` from the groups' places, when the list or the unfolded groups differ.<br>Run on Linux: `cargo fmt --all --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; the crate's library tests, 2120 passed and 35 failed, the 35 known on Linux; the program's tests that Linux builds, 818 passed and 61 failed, 60 of them as in T720 and `only_visible_preview_cores_receive_the_channel_view`, which fails now and then without the change too. The tests of connected catalog folders were run in T720's scratch copy with the stand-in drive, where a followed folder now has its letter too: all 23 new ones pass, and the collection, group, number, library and settings tests fail only where they fail without the change. The new tests and those of `collection_numbers.rs` and `catalog_query.rs` 24 times, 12 of them beside eight busy loops: no failure. 26 faults put in one at a time, 25 made a test fail; the last, an answer from before the catalog was off that `close` does not refuse, changes nothing, since the revisions are new then. `check.ps1` not run (Windows).<br>Measured in the test build, median/longest, before and after: the numbers and rows after a change of the list, 10,000 groups in each other 2.4/6.6 and 5.8/8.8 ms, 500 collections in 50 groups 0.28/0.44 and 0.43/0.66 ms; one answer 0.004 and 0.005 ms, 0.06 and under 0.001 ms; the end of a frame with a count on its way, 10,000 groups 0.11/0.18 ms (before: under 0.001), one that sends a group's 2.5/4.3 ms; 500 collections 0.001 and 0.003 ms; the library drawn, 25–28 and 21–23 ms.<br>For the review: three more old tests than the Rules name compare the row of an empty group, which now has "(0)" (`each_level_has_its_groups_first…`, `a_section_with_an_empty_group_alone…`, `a_group_without_images…`); the file of 10,000 groups of T720's test is made by a helper that both tests use; a collection "can no longer be opened" only when the file is read again, which begins a new opening, so that change is tested in `collection_numbers.rs` alone |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code and the new tests against points 1 to 6 and found no fault. The three old tests changed beyond the one named in the Rules follow from an empty group's "(0)" and keep what they prove. `check.ps1` on GitHub (Windows, run 52732739492) all OK, the new tests among them: 6153 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD bb2308411c47a2a7e27e45abfa4449f3de7501ee<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run |
