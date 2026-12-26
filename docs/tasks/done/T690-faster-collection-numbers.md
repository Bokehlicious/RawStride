# T690. The numbers of smart collections, counted faster — Done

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
| 2026-12-23 | Open | The owner allowed both, as for L7: the crate checked on its own on Linux, and `check.ps1` run on GitHub on this branch |
| 2026-12-23 | Ready for review | The found ids are kept in a sorted list, and only links from a found original are looked up; an export in its original's own folder takes one lookup instead of two. The seven new tests also pass on the old counting code, so the answers are the same. On Linux: 200 tests passed, no clippy warnings; `check.ps1` not run yet. **Measured** with `cargo test -p rawstride-catalog --release --test measure -- --ignored --nocapture smart_counts_with_500000_images`, before and after on the same computer: a cloud machine, Intel Xeon 2.30 GHz, 4 threads, 15 GB RAM, Linux 6.18; 500,000 made-up images, 50,000 links. `smart_count_with_exports`, median/longest of five in seconds, before → after with one reader kept open; then with a reader opened for each count.<br>Every image 0.6135/0.6350 → 0.4145/0.4214; 0.6879/0.7051 → 0.4198/0.4211<br>Half 0.4383/0.4572 → 0.3092/0.3163; 0.4297/0.4447 → 0.3133/0.3180<br>Few 0.0854/0.0904 → 0.0185/0.0188; 0.0857/0.0862 → 0.0217/0.0219<br>Keyword 0.3442/0.4095 → 0.3736/0.3751; 0.3442/0.4430 → 0.3765/0.3820<br>Empty title 0.8004/0.9273 → 0.6181/0.6353; 0.8285/0.8480 → 0.5754/0.6072<br>Any of keyword and red 0.4343/0.5448 → 0.4132/0.4648; 0.5434/0.5693 → 0.2928/0.3958<br>None of red and five stars 0.4415/0.4953 → 0.2773/0.2815; 0.4365/0.4729 → 0.2450/0.2707<br>Sum of the medians 3.1577 → 2.4244; 3.3559 → 2.2444. The count alone, not changed, sums to 1.4498 and 1.5293; 1.4288 and 1.4976. Its own time varies between the runs (Keyword 0.2549 and 0.3621), which hides the gain there. Every image is 32 % faster and Few 78 % |
| 2026-12-23 | Done | Review, by the same session that wrote the code: approved. The diff was read against each point of What and each test; the same answers as the old count also for links in the original's own folder, since `export_location` gives such a link the original's folder and volume. No file outside the list. No independent code review: one crate, three code files and a name in `check.ps1`. `check.ps1` on GitHub (Windows, run 51407132260) all OK: 5354 passed, 0 failed, 171 ignored; no code warnings; the numbers are read from the job's log.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD cb621f3108b2450010c0c63f7e7317226bfc2535<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>Left: T670's measurement again on the owner's computer, before K-Q213 is changed (`plans/k10a-chain.md`, task 2). No line in `CHANGELOG.md`: smart collections are not released yet |
| 2026-12-23 | Done | Independent code review afterwards (a fresh agent; asked for by the owner, since the code and its first review were by the same session): no wrong number found for any catalog the program can write. **Fixed:** no ordinary test noticed when the sorting of the found ids was taken out, which loses links; one is added, and it fails without the sorting while the others pass.<br>**What the measurement does not show:** (1) every measured link has an export, in the original's own folder; an export in a subfolder takes as many lookups as before once its original is found. (2) All links are now read, also those with only an edit file, which the old count skipped by an index: with 500,000 links and 100 exports about 18 ms against 0.3 ms, by the reviewer's own model in memory, not RawStride's measurement. Accepted: too little to notice, and with 50,000 exports the new way is the faster. (3) With a reader opened for each count, as in the program, every image takes 39 % less time and a few images 75 % less; 32 % and 78 % are with one reader kept open.<br>On Linux: 201 tests passed, no clippy warnings; `check.ps1` on GitHub runs on this commit after it |
| 2026-12-23 | Done | `check.ps1` on GitHub for 608cce9, with the added test (Windows, run 51417082364) all OK: 5355 passed, 0 failed, 171 ignored; no code warnings.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 608cce9aa2ee00010156c3907272f54eab20af02<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run |
