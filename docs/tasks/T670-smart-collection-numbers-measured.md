# T670. K10a1: the numbers of smart collections, measured — Open

- **Why:** ADR 0030 §5.10, K-Q186 and K-Q213 (owner, 2026-12-23): each smart collection shows its
  number of images, the same images its tab shows. On 500,000 images one collection's number is to be
  there within 0.5 s, and 20 collections' within 5 s. This task makes that number and measures it
  before anything the user sees is built. A limit not met is the owner's choice, not the task's.
- **The user notices:** nothing yet.
- **What must never happen:** a number that differs from what the collection's tab shows when it is
  newly opened, with no filter of its own; a second copy of the rule that hides exports; a tab of
  today that hides other exports than before; the catalog is written to by a count, or its schema
  changed.
- **Crates:** `rawstride`, `rawstride-catalog`. **Files:** `crates/rawstride/src/catalog_tab.rs`,
  `src/editor_files.rs`, `src/lib.rs` (exports only) and `tests/catalog_tab_measure.rs`;
  `crates/rawstride-catalog/src/query.rs`, `src/query_tests.rs` and `src/lib.rs` (exports only);
  `tools/check.ps1` (only the list of skipped ignored tests); `docs/test-inventory.md`.
- **What:**
  1. **The number as the tab shows it** (`rawstride`, plain Rust, no window): from a set of rules
     (T669), the editor programs of the settings and whether View ▸ Show Exports as Own Images is on.
     It is the number of images the rules find, disks not connected included and Missing images not,
     less the exports a catalog tab with the same images hides under their originals (K-Q135).
     - With Show Exports as Own Images on, or without an active editor profile, nothing is hidden, and
       the editor links are not read.
     - An export is hidden only when its original is also found by the rules: both are looked for
       within the collection. The catalog tab need not be built for it.
     - The number and the exports taken from it are of the same moment: a write between two reads
       never gives a number that was true at no time.
     - Images an open tab has itself noticed as missing are not known to the count, and need not be.
     - A failed read gives an error, never a number.
  2. **One rule for hidden exports:** the count and the catalog tab (`catalog_hidden_exports`) decide by
     the same code. The tab's answers stay as they are.
  3. **The measurement**, a new ignored test in `catalog_tab_measure.rs`, on its made-up catalog of
     500,000 images, both disks connected, with editor links added after the copied part of the file
     (which stays the same as its original): one image in ten has a confirmed export, which is another
     of the 500,000 images. The test says how many links and exports there are.
     - No catalog tab kind for a set of rules exists yet, and none is added here. The tab to compare
       with, here and in the tests below, is built from the catalog's list with the disks not
       connected (`Scope::Smart`), `catalog_files` and `catalog_hidden_exports`: its number is its
       files less the hidden exports.
     - 20 collections of mixed rules: All, Any and None; text of one and of several words, a short word
       too, keywords, dates, "is empty", ratings, labels and a folder; some that find few images and
       some that find most of them. Each has a name in the output.
     - Per collection, the median and the longest of five: the count alone (T669's) and the number of
       point 1, with how many images it finds and how many exports it hides.
     - All 20 one after the other, five times: the median and the longest, for both counts.
     - An opened tab's wait, since one worker does one thing at a time: the time to open All Photos and
       to open a month, alone, and from the start of the slowest number until the tab is open (the
       number first, then the tab). Printed without a limit, as the count alone.
     - The median of point 1's number, per collection and for all 20, is printed with K-Q213's limit
       and "within the limit" or "over the limit", the longest beside it. A limit not met does not fail
       the test. A number that differs from the number of images the tab shows does.
  4. The new test is added to the list of skipped ignored tests in `check.ps1`.
- **Tests to add** (small made-up catalogs, in the ordinary run):
  - The number equals what a catalog tab with the same images shows, compared with the tab's own list
    and hidden exports, for All, Any and None: an original with its export; an export whose original the
    rules do not find; an original whose export they do not find; an export in a subfolder; an export of
    an export; two originals of one export; an unconfirmed link; a program that is not active; an
    original and an export on a disk not connected; a Missing original and a Missing export.
  - Show Exports as Own Images on, and no active profile: nothing is taken away.
  - A set that finds nothing gives 0; a catalog that cannot be read gives an error.
- **Not in this task:** the worker's requests, when numbers are counted again, and anything the user
  sees (task 4); names and the file (task 3); making a slow search faster beyond what point 1 needs:
  report it instead.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.6; no new dependency, no schema change. The
  existing tests stay unchanged.
- **Done when:** `.\tools\check.ps1` is all OK; the new measurement has been run by hand
  (`cargo test --workspace --release -- --ignored --nocapture <its name>`) and the log row holds its
  results with what `docs/TESTING.md` §4.6 asks for; `git diff --stat` and `git status` show only the
  files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 2 of [`plans/k10a-chain.md`](plans/k10a-chain.md) (its chain review is in the list). Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent): nothing harms the files or needs the owner. One gap closed: no tab can be opened from a set of rules yet, so the text says how the tab to compare with is built. Made clear: the number is that of a newly opened tab; which results have a limit, and that the median is compared; that the tab's wait includes the number before it; that the exports are among the 500,000 |
