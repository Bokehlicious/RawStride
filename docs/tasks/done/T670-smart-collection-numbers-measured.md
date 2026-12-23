# T670. K10a1: the numbers of smart collections, measured — Done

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
| 2026-12-23 | Blocked | Added, task 2 of [`plans/k10a-chain.md`](../plans/k10a-chain.md) (its chain review is in the list). Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent): nothing harms the files or needs the owner. One gap closed: no tab can be opened from a set of rules yet, so the text says how the tab to compare with is built. Made clear: the number is that of a newly opened tab; which results have a limit, and that the median is compared; that the tab's wait includes the number before it; that the exports are among the 500,000 |
| 2026-12-23 | Ready for review | The count and the tab share the export decision. All 20 numbers matched the tab. K-Q213 needs owner review. **10 of 20 over 0.5 s, all 20 over 5 s**. Ran `cargo test --workspace --release -- --ignored --nocapture smart_collection_numbers_on_500000` on Windows 11 Home 10.0.26300, i7-9700K (8 threads), 32 GB RAM, KINGSTON SNV3S1000G, release with thin LTO. Synthetic 500,000 images in 5,000 folders, both volumes connected, 50,000 links to 50,000 confirmed exports among the images. Wall time with Instant, same open reader for counts, median/longest of five in seconds. Each entry gives shown+hidden, plain count, collection number. Entries marked “over” exceeded 0.5 s on the number's median.<br>All images 450000+50000, 0.2263/0.2291, 0.6265/0.6284 over<br>One word 29331+178, 0.0812/0.0818, 0.2383/0.2398<br>Several words 51+0, 0.0093/0.0144, 0.1395/0.1424<br>Short word 310037+22070, 0.3769/0.3782, 0.6863/0.6919 over<br>Keyword 3365+1, 0.4393/0.4415, 0.5593/0.5638 over<br>May 2020 900+100, 0.1251/0.1266, 0.2437/0.2475<br>Empty title 409338+40387, 0.5487/0.5492, 0.9395/0.9426 over<br>Five stars 82017+1382, 0.0975/0.0988, 0.2911/0.2953<br>Red 49516+501, 0.1112/0.1127, 0.2843/0.2866<br>2005 folder 5490+610, 0.0008/0.0025, 0.1303/0.1306<br>Red five stars 8402+7, 0.0989/0.0996, 0.2327/0.2340<br>Rated in May 469+37, 0.2977/0.2988, 0.4134/0.4167<br>Keyword or red 52459+569, 0.4605/0.4866, 0.6340/0.7252 over<br>Month or folder 6390+710, 0.1888/0.1931, 0.3133/0.3187<br>Empty or five 416099+41865, 0.5345/0.5722, 0.9039/0.9266 over<br>Word or keyword 8148+8, 0.4854/0.4912, 0.6214/0.6259 over<br>Neither red nor five 346845+28148, 0.1250/0.1265, 0.4541/0.4605<br>Outside month and folder 443610+49290, 0.1907/0.1922, 0.5854/0.5917 over<br>Title without keyword 49434+495, 0.5739/0.5844, 0.7603/0.7643 over<br>Neither word 442405+48095, 0.1821/0.1853, 0.5757/0.5772 over<br>All 20 in sequence, plain 5.1291/5.1469, numbers 9.5789/9.6514. Tab wait from reader open through Tabs::open_catalog alone and with the slowest number (Empty title) first, including its time. All Photos 1.3947/1.3974 and 2.3223/2.3274. May 2020 0.1487/0.1498 and 1.0766/1.0777. The measurement preceded a Clippy fix to grouping the fixture in tens outside the timed code. Ordinary check all OK (5199 passed, 170 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 29acf88684dfce6fc15181c62dae0743af4bc1bb<br>Tested state: files 2a6aec18615917d2ef65f40d2eed84a97338022ae9d9f8bdde73c694b1b9cc08<br>Tested state at end:<br>Tested state: HEAD 29acf88684dfce6fc15181c62dae0743af4bc1bb<br>Tested state: files 2a6aec18615917d2ef65f40d2eed84a97338022ae9d9f8bdde73c694b1b9cc08<br>Tested state: unchanged during the run |
| 2026-12-23 | Done | Review: approved. The diff read against every point and test; no file outside the list. The reviewer's `check.ps1` all OK (5199 passed, 0 failed, 170 ignored), same `Tested state` as the row above, no code warnings; the measurement was not run again. Independent code review (more than one crate; a fresh agent, the owner's yes): nothing to fix, four notes. Two requirements are tested only on the catalog's reader, not through `smart_collection_number`; noted in `docs/test-inventory.md`. About the measurement: a tab's time ends when the tab is open, before its exports are hidden in the next frame, and every time is with the catalog already read once, so the first count after a start may be slower (not measured). Every export link is looked up before it is known whether its original is in the collection, about 0.13 s per collection. K-Q213's limits are not met; the owner's choice and these notes wait in [`plans/k10a-chain.md`](../plans/k10a-chain.md), tasks 2 and 4. No line in `CHANGELOG.md`: the user notices nothing yet |
