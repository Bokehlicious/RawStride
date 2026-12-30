# T720. K10e: the groups in the list, and a group's tab — Done

- **Why:** ADR 0030 §5.10, K-Q188, K-Q189, K-Q191 and K-Q225–K-Q227. T717 keeps the groups in the file, T718 finds
  their images; this task shows them. Task 3a of [`plans/k10e-chain.md`](../plans/k10e-chain.md).
- **The user notices:** in a file that has groups: they stand first in the section Collections, with a triangle that folds
  and unfolds them; a click on a group's name unfolds it and opens a tab with the images of every collection in it.
  Groups cannot be made in the program yet (task 4).
- **What must never happen:** a group's tab shows images of contents other than those it names, since Delete Rejected acts
  on what a tab shows; folding writes the file of collections; a collection that cannot be opened, or
  a group with one, looks complete.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `library_catalog.rs`, `library_view.rs`,
  `catalog_tab.rs`, `catalog_text.rs`, `library_text.rs`, `collection_window.rs`, `smart_collections.rs`, `settings.rs`,
  `lib.rs`; `docs/test-inventory.md`.
- **Looks like:** the rows with triangles of the Catalog section (`draw_catalog_rows`); a collection's tab (T672).
- **What:**
  1. **The rows.** At each level groups first, then collections, each ordered as `collection_rows` does today, at any
     depth (K-Q191), indented as the Catalog section's rows. A group has a triangle, also an empty one, and its name; no
     number yet (task 3b). A collection's row, its menu and its number are as today; a group has no menu yet.
     - `ReadCollections::rows` still holds every collection at any depth, whether its group is folded or not; what is
       drawn is worked out separately. So folding never closes a tab or takes a number away.
  2. **Folding.** The triangle folds and unfolds. A click on the name unfolds and opens the tab, and never folds
     (K-Q189). Nothing is unfolded by itself, also not for the active tab's row in a folded group.
     - The unfolded groups are kept in `settings.txt`, in one line, by identity: a field of `ShellSettings`, left out when
       empty; a bad identity is skipped with a problem. With two windows the last to save wins, as for every setting. A group is taken from it only when the
       file of collections has been read and does not have it: not while the catalog is off or in another window, or the
       file cannot be read.
  3. **The tab** is a kind of its own, known by the group's identity: clicked again, or open in the other mode's tabs, it
     is shown and not opened twice, as a collection's. Its images are those of every collection in the group at
     any depth (`Scope::SmartGroup`), its title the group's name; search, stars, labels, rows, the value lists of
     "Filter…", sorting, exports and following the catalog work as in a collection's tab.
  4. **Changed contents** are taken only in `follow_collections`, as a collection's rules are: the list is emptied first, then
     searched, and an answer to the old contents is refused, also a held one or a follow's. A click on the row never puts
     new contents on old images (`open_catalog_kind_on`).
     - The contents are others when a collection in the group, at any depth, is made, removed, gets other rules,
       is moved in or out, or its Folder rule follows a folder. A new name, or a move within the group, changes no image: the
       tab takes the name and is not searched again. So the contents are gathered in the order of
       `SmartCollections::collections()`, never in the rows' or the tree's order.
     - A group that is gone, or a file that cannot be read when the catalog is opened again: its tab is closed, shown or hidden (K-Q227), as a removed collection's.
     - The contents of a group are gathered when a tab needs them, not kept for every row.
  5. **What is left out** (K-Q225). With a collection that cannot be opened in the group, the tab's status line
     says how many are left out, also when images are shown. The number is kept in the tab and taken together with its
     contents in `follow_collections`, so it stays while the catalog is off or a change is held; when only the number
     changes, the tab takes it without a new search. Nothing to show and no search or filter in the tab: a
     text for an empty group, one for a group where no collection can be opened, and one for no match; before the answer,
     and without the catalog, the texts of a collection's tab.
  6. **Save as Smart Collection…** is greyed in the tab, and says why (K-Q226): an answer of its own in `tab_rules`.
  7. **A very deep tree** (as T717's tests make) is read, unfolded, drawn and opened without a crash and without
     waiting. The rows are flat with a depth; making them, gathering contents and dropping them use no recursion and find what a
     group holds through one map. A group's rules are shared (`Arc<[RuleSet]>`), not copied each frame.
- **Tests to add:** through the drawing and clicks:
  - the order at each level, equal names, an empty group; the triangle and the name, folded and unfolded; the highlighted
    row, also when folded away; keyboard focus and the screen reader's names, unfolded or not;
  - kept over a restart; not forgotten with the catalog off, with an unreadable file, and a removed group forgotten; the file of
    collections has the same bytes after folding;
  - the tab's images with All, Any and None mixed, an image in two collections once, a group in a group; a second click;
    open only in the other mode's tabs; a group and a collection with one name;
  - each change of point 4 at the top of the group and three levels down, also during a compare, with held answers and with the tab in the
    other mode, each followed by a click on the row: never an old image under new contents; no new search for a name or a move within;
  - the catalog lost with a group's tab open, then opened again with other contents, without the group, and with an unreadable
    file; the number left out meanwhile;
  - the texts of point 5; the greyed command; 10,000 groups in each other, the deepest opened through `library_action` and
    unfolded from the settings. Rows with equal names are clicked by position.
- **Not in this task:** the groups' numbers and leaving folded rows uncounted (3b); making, moving, renaming and removing in the
  program, the glossary and the change log (4). Tests change groups through `smart_collections.rs`.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8. Existing tests keep their assertions,
  except that the new line or field is added where a test compares the whole of the settings or builds a whole struct.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 3a of the chain. Waits for its cold read |
| 2026-12-30 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): nothing stopped the task. Written in: the list of every collection stays whole when a group is folded, else its tabs would close; the number left out belongs to the tab; an unreadable file; the order of the contents; no recursion; the settings; the tests. No question to the owner |
| 2026-12-30 | Ready for review | Points 1–7 built. **The rows:** `CollectionTree` holds the groups and what each level holds in one map; the drawn rows are worked out from it and the unfolded groups in each frame, with a list of open levels and no recursion. **How a change in a group reaches an open tab:** every read and save ends in `collections_changed`; `follow_collections`, which waits while answers are held or a compare is open, gathers the contents of the groups that have a tab (`group_kinds`) and compares them with the tab's. Other rules empty the tab, give its search a new number, so that every answer to the old one is refused, and drop held answers; a name or a number left out is only taken. A click never changes an open tab's contents. **The settings:** `unfolded_collection_groups = 3, 12`.<br>Run on Linux: `cargo fmt --all --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; the crate's library tests, 2108 passed and 35 failed, the 35 known on Linux; the program's tests that Linux builds, 819 passed and 60 failed, which fail without the change too. The tests of connected catalog folders, the new ones among them, are for Windows only: they were run in a scratch copy where a stand-in gives the disk a letter and a volume key. There all 23 new ones pass, and the collection, library, settings and filter tests fail only where they fail without the change. 35 faults put in one at a time each made a test fail. `check.ps1` not run (Windows).<br>10,000 groups in each other in the test build, on a normal test thread: read 44 ms, the deepest opened 3 ms, a change followed 11 ms; the first frame with all unfolded 100–328 ms, each later one 28–57 ms, since every row is laid out, as in the section Catalog. For the review: that frame time, and the new texts in `catalog_text.rs` and `library_text.rs` |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code and the new tests against points 1 to 7 and looked at the picture of the section, and found no fault. An extra review by a fresh agent (ten files of code) found none either. Its notes: a group of more than about 1,000 collections is past SQLite's depth of an expression and gives an error, never a part of the images (`known-limits-accepted.md`); in the test of a late answer, the half with the change three levels down takes the answer after a click, which asks anew, so only the other half proves the refusal by itself; the test of the deep tree proves that it does not crash and prints its times. `check.ps1` on GitHub (Windows, run 52717631306) all OK, the new tests among them: 6130 passed, 0 failed, 176 ignored.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 3891236eda20fe0aa961f9b4444499b9afa9fbbb<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run |
