# T718. K10e: the images of several collections, and their number measured — Open

- **Why:** ADR 0030 §5.10, K-Q189: a group's tab shows the images of every collection in it, each image once,
  and its number counts each image once. This task makes that search and that number, and measures them,
  before the user sees a group (task 2 of [`plans/k10e-chain.md`](plans/k10e-chain.md)).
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
