# T690. The numbers of smart collections, counted faster — Blocked

- **Why:** ADR 0030 §5.10, K-Q213: a collection's number took 0.13–0.94 s on 500,000 images and all 20
  took 9.6 s, 5.1 s of it before the exports were taken away (T670). The owner accepted that, with "the
  count can be made faster later", and asked for it on 2026-12-23. This task takes up the part that comes
  from the exports.
- **The user notices:** the numbers of the collections are there sooner, and an opened tab waits less behind
  a count. Nothing else changes.
- **What must never happen:** a number other than today's for the same catalog, rules and settings; a
  number put together from two moments of the catalog; a count that writes to the catalog; an error
  answered as a number.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/query.rs`, `src/query_tests.rs`
  and `tests/measure.rs`; `tools/check.ps1` (only the measuring test's name in the list its `-Ignored` run
  skips); `docs/test-inventory.md`.
- **What:**
  1. **Only the collection's own links are looked up.** `smart_exports` today joins the original's image and
     folder for every editor link that has an export, and only then sees whether the original is in the
     collection. An original outside the collection costs no such lookup.
  2. **The collection's images are gathered more cheaply** than in today's hash set, which costs most in a
     collection with hundreds of thousands of images. It is right for every id the
     catalog can hold, also a negative or a very large one, and no memory is taken by the size of an id. A
     collection of every image takes at most as much memory as today.
  3. `smart_count_with_exports` gives the same count and the same links as before, repeated ones too; their order is free, since
     the shell's rule for hidden exports does not use it. Its signature and `SmartExport` stay, so
     `rawstride` is not changed. Everything is still read in one snapshot.
  4. **The measurement,** a new ignored test in `tests/measure.rs` on its made-up catalog with 500,000 images,
     to which editor links are added as in T670: one image in ten has a confirmed export that is another of
     the images. At least: a set that finds every image, one that finds about half, one that finds few, a
     keyword, an empty title, and one each with Any and None. For each: how many images and links, and the
     median and the longest of five of `smart_count` and of `smart_count_with_exports`, both with one reader
     kept open, as T670, and with a reader opened for each count, as the program does it
     (`catalog_query.rs`). It has no limit and
     fails only on a wrong count: the images are compared with the total of the tab's list for the same rules,
     and the set of every image has 50,000 links.
  5. The measurement is run on the code before points 1–2 and after them, on the same computer; both results
     are in the log.
- **Tests to add** (small made-up catalogs, in the ordinary run), each comparing the count and the
  sorted list of links, repeated ones kept, with what is expected: only the original found; only the export found; both; neither; a Missing
  export and a Missing original; an export in a subfolder; the same folder and file name on another disk; two
  originals of one export; an export of an export; two links of one image, also
  with the same program and export; a link with only an edit file; a
  link to a file not in the catalog; no image found; image ids with gaps after removals.
- **Not in this task:** the search itself, `smart_count` and the tabs' lists; a new index or another
  schema change; anything kept in memory between two counts; when and in which order the numbers are counted
  (T673); K-Q213's limits, which stay the owner's choice.
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md` §4.6; no new dependency. The existing tests stay
  unchanged. The work is done on the branch `k10a/faster-collection-numbers` (owner, 2026-12-23).
- **Done when:** `.\tools\check.ps1` is all OK (run on GitHub); the log holds both results of point 5;
  `git diff --stat` and `git status` show only the files above and this task's file. If
  `smart_count_with_exports` is not at least a quarter faster at the median for the set of every image and
  for the one that finds few, stop and report it instead. T670's own measurement
  (`smart_collection_numbers_on_500000`) is run again on the owner's computer when it is at hand, before
  K-Q213 is changed.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added at the owner's request, beside ADR 0028 L7 and on a branch of its own (`k10a/faster-collection-numbers`). Numbered from T690, since L7's branch takes the numbers from T678. Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked it in the code): nothing harms the files, and the order of the links does not change the number. Written in: ids of any size; repeated links kept; what the measurement compares with; how much faster it must be; the branch. Corrected: links without an export are already left out today. Waits for the owner: whether the crate may be checked on its own on Linux (`AGENTS.md` §5), as for L7, and `check.ps1` run on GitHub on this branch |
