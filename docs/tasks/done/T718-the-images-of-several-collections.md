# T718. K10e: the images of several collections, and their number measured — Done

- **Why:** ADR 0030 §5.10, K-Q189: a group's tab shows the images of every collection in it, each image once,
  and its number counts each image once. This task makes that search and that number, and measures them,
  before the user sees a group (task 2 of [`plans/k10e-chain.md`](../plans/k10e-chain.md)).
- **The user notices:** nothing yet.
- **What must never happen:** a group without collections finds every image; a number that differs from what
  the group's tab shows when newly opened; a part of the images shown or counted as all of them; a
  collection's own tab, number or value lists change; the catalog is written to, or its schema changed.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:** `crates/rawstride-catalog/src/query.rs`,
  `src/query_tests.rs` and `src/lib.rs` (exports only); `crates/rawstride/src/catalog_tab.rs` (the number),
  `src/lib.rs` (exports only) and `tests/catalog_tab_measure.rs`; `docs/test-inventory.md`.
- **What:**
  1. **The search:** the catalog finds the images that at least one of several sets of rules finds, each once,
     in every way it does today for one set: the list with disks connected and not, the list by path, the count, the
     count with its export links in one snapshot, and the value lists of "Filter…".
     - Each set keeps its own All, Any or None, also for an image that lacks a value (T669).
     - A tab's search text, stars, labels and rows narrow the whole, not its last set.
     - No set finds no image, also with a tab's filter on top. It is not an error.
     - One set gives exactly what it gives today, and the same set twice changes nothing.
     - The signatures of `smart_collection_number`, `smart_count` and `smart_count_with_exports` stay as they are, since
       other files call them. `Scope` stays `Copy` and comparable and borrows the sets, so that a tab's kind
       can own them in task 3a.
  2. **The number** (`smart_collection_number`'s rule, not a copy of it): the images found less the exports that
     a tab with the same images hides. An export is hidden when its original is found by any of the
     sets, so a group's number can be lower than one of its collections' numbers.
     Show Exports as Own Images and no active profile: as T670.
  3. **Many collections:** 200 sets of ten rules each are searched, counted and listed. If SQLite cannot take a
     search that is too large, the answer is an error; never a part of the images, and no crash. The error is
     short and never holds the SQL, which SQLite's text for too many parameters does.
  4. **The measurement:** the ignored test `smart_collection_numbers_on_500000` also measures, in the same run and on the
     same catalog, median and longest of five:
     - the number of all 20 collections as one group, and of the 19 without the one that finds every
       image, beside the 20 counted one by one and the slowest single one;
     - three groups in each other (5, 12 and 19 of them): the time for all three numbers;
     - how long All Photos and a month wait behind the slowest group's number, as it does for a collection;
     - how long the group's own list takes, as `tab_counts` reads it, beside the slowest single collection's timed the
       same way. No `CatalogKind` for a group is added.
     - Each number is compared with what the tab's list and hidden exports give; a difference fails the test. A
       time does not. The test's old output stays.
     The task agent runs it once with `--release` on the computer at hand and writes the figures in the
     log, with the same run's figures for single collections, since the owner's computer gave
     K-Q213's. If the slowest group's number makes an opened tab wait more than about a second longer than it
     takes alone, it goes to the owner before the next task. On another computer than the owner's the log
     also gives the group's time as a multiple of the same run's slowest single collection.
- **Tests to add** (small made-up catalogs, in the ordinary run): each kind of answer in point 1 with sets of All, Any and None
  that overlap, with missing values, a Missing image, a disk not connected and a tab's filter; no set; one set, and
  one set twice, against today's; the number against the tab's list and hidden exports, with an original
  and its export found by different sets, an export of an export, and an export whose original no set finds; point 3's
  200; just below and above SQLite's limits for depth of expression and for
  parameters. The sets include a Folder rule, a text rule and a number rule with different values, also for the
  value lists. The tab's filter is tested on the lists, the only answers that take one. With no set, the
  list's counts of images not connected and Missing are 0 too.
- **Not in this task:** the group's tab, the worker's requests, when numbers are counted, any text (tasks 3a and 3b).
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md`; no new dependency; no change to `tools/check.ps1`, since no new ignored
  test is added. Existing tests keep their assertions.
- **Done when:** `.\tools\check.ps1` is all OK, the figures are in the log, and `git diff --stat` shows only
  the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-29 | Blocked | Added, task 2 of the chain (its chain review is in the list). Waits for its cold read |
| 2026-12-29 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): nothing stops the task. Written in: the wait that goes to the owner, as the chain has it; the group's list timed without a tab kind; the signatures that other files call; tests that show a wrong order of parameters and a missing folder join; the limits of SQLite and an error without the SQL. No question to the owner |
| 2026-12-29 | Ready for review | Points 1–4 built. **The search:** `Scope::SmartGroup(&[RuleSet])`, `Reader::smart_group_count` and `smart_group_count_with_exports`. Each set makes the predicate it made before, the predicates are joined with OR in one pair of parentheses, and no set gives `0`; the statement still reads each image once. `Scope::Smart` and the old counts go the same way with one set. The error of a search that SQLite refuses keeps SQLite's message and leaves out the SQL. **The number:** `smart_group_number`; `smart_collection_number` calls it with one set.<br>**Measured** on 500,000 made-up images with `--release` on a cloud computer, 4 cores, Linux; median/longest of five in seconds, every number equal to its tab's:<br>Slowest single collection (Empty title): number 0.58/0.84, list 1.93/2.04<br>20 collections one by one: 5.20/6.97<br>Group of 20: number 0.37/0.47 (0.64 times the slowest single one), list 2.01/2.35<br>Group of 19: number 0.31/0.38 (0.54 times), list 1.92/2.18<br>Group of 12: number 1.32/1.33 (2.26 times), list 2.78/3.09<br>Group of 5: number 0.68/0.70 (1.17 times), list 1.67/1.79<br>Groups of 19, 12 and 5 in each other: 1.86/1.88 for the three numbers<br>All Photos: alone 0.94/1.12, behind the slowest single collection 1.64/2.43, behind the group of 12 2.84/3.00<br>May 2020: alone 0.11/0.11, behind the slowest single collection 0.83/0.85, behind the group of 12 1.37/1.39<br>**For the owner: the slowest group's number makes a tab wait more than about a second longer** (All Photos 1.90 s, a month 1.26 s). The largest group is not the slowest: an image is done at the first set found true, so a group with a set that finds nearly all is fast, and one of many narrow sets costs up to about the sum of its sets. In a trial, other orders of the sets made the count of 12 at most about 12 % faster, so none is built. The wait itself would go away if a tab's request stopped a count that runs, or if the numbers had a worker of their own.<br>The measurement was run twice: the first run timed the groups of 12 and 5 only together, and so measured the waits behind the group of 20, which was not the slowest (All Photos 0.76 s more, a month 0.40 s more).<br>**SQLite's limits:** 986 to 988 sets of one rule, 32,763 or 32,764 values, by the way of searching; one more is an error in every way.<br>**Run on Linux:** `cargo fmt --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; in a scratch copy with stand-ins: `rawstride-catalog` 211 passed; `catalog_tab_measure` 2 passed, 4 ignored; the `--lib` tests of `rawstride` with catalog, collection or smart in the name 256 passed, 5 failed, the same 5 of `catalog_thumbs.rs` as without the change. 10 new tests; 13 faults put in one at a time each made at least one fail. `check.ps1` not run (Windows). For the review: `tab_counts` of the measurement takes a scope instead of a set; no assertion of an old test is changed |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code, the new tests and the measurement against points 1 to 4 and found no fault. The wait over the limit went to the owner, who chose that a running count is stopped when a tab is opened (2026-12-30, K-Q213; task 2b of the chain). `check.ps1` on GitHub (Windows, run 52692640623) all OK: 6089 passed, 0 failed, 176 ignored. The run before it, 52631610918, failed on two things outside this task, both mended in a commit of their own: new advisories for zbus and zvariant, and two metadata tests that shared a folder.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD e0cd6ed3dcd841e9e6d99bd7cbb7b0d219158755<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>No leftovers. No line in `CHANGELOG.md`: the user notices nothing yet |
