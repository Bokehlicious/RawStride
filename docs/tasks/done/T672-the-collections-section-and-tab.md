# T672. K10a1: the section Collections and a collection's tab — Done

- **Why:** ADR 0030 §5.10, K-Q179, K-Q182, K-Q187, K-Q208 and K-Q125. T671 made the list of smart
  collections and its file; this task shows them. Their numbers are the next task.
- **The user notices:** in the mode Catalog, a section Collections below the section Catalog, with one
  row per smart collection. A click opens a tab with its images. Collections are made in a later
  task; until then they are there only if the file has them.
- **What must never happen:** the file is written or made by this task; a tab shows images for other
  rules than those of the collection it names; an unreadable file or collection looks like an
  empty one.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `library_text.rs`,
  `catalog_text.rs`, `catalog_tab.rs`, `catalog_query.rs`, `library_catalog.rs`, `tabs.rs`,
  `settings.rs`, `smart_collections.rs`, `lib.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the rows of the library's Catalog section (`draw_catalog_rows`), without triangle and
  icon, and its heading (`draw_library_band`).
- **What:**
  1. **Reading and letting go.** The file (`smart_collections_path`) is read each time this window gets
     the catalog, also after Start a New Catalog…, and never kept from before. The list is closed
     (T671's point 7) before this window lets go of the catalog; when the catalog is lost by itself
     (its writer has ended), as soon as the window learns of it. Without the catalog open here,
     nothing is read. The path comes in from outside, as the catalog's own does (`LoupeStartup`):
     only the program's start asks for the user's, and no test, old or new, reads that file.
  2. **The section** is shown only in the mode Catalog and only while the catalog is open here. It is
     open at first, folds as the others, and its state is kept in `settings.txt`.
     - The rows are in alphabetical order, as the library orders folders' names; equal names in a
       fixed order. The row of the active tab's collection is highlighted.
     - No collections: a weak text says that there are none yet.
     - The file could not be read: the section says so instead of the rows, with the file's path and
       the reason, and that the file must be mended or moved away and RawStride started again
       (K-Q208). The text wraps.
     - A collection that cannot be opened (T671's point 5): a weak row with its name that says so; a
       click opens nothing, and its hover text says that a newer RawStride may have made it.
  3. **The tab.** A click opens a catalog tab with the collection's images. If one is open for the same
     collection it is shown instead, also when it is in the other mode's tabs, exactly as for All
     Photos (K-Q125). A collection is known by its identity, never by its name: two with equal names
     have a tab each.
     - Its title is the collection's name, with the search text after it as in the other catalog tabs.
     - It behaves as the other catalog tabs: follows the catalog without F5, sorts, shows the map,
       offline and Missing images, hides exports.
     - The search box, the stars, the labels and "Filter…" narrow it and never change the
       collection. Show All clears them and shows the whole collection (K-Q182).
     - The value lists of "Filter…" count the collection's images, not the whole catalog, and are asked
       for again when the active tab's collection or its rules are others.
     - Nothing to show, and no search or filter in the tab: a text of its own says that no image matches
       the collection's rules, only when the tab's latest search has been answered without an error;
       until then that the catalog is being searched. With a search or filter: today's text.
  4. **After every new reading** while tabs are open (the catalog lost while RawStride runs, then OK in
     Settings or Start a New Catalog…; its tabs are then hidden, not closed): an open tab takes its
     collection's name and rules as they now are, and keeps its own search and filter. If the
     collection is gone or cannot be opened, or the file cannot be read, its tab is closed (as
     K-Q210), shown or hidden, active or not, as a deleted folder's tabs are.
     - The old rules' images never stand under the new rules: when the rules are others, the list is
       emptied as the tab takes them, and an answer to a search with the old rules is not shown,
       nor a held one or a follow's.
     - While answers are held (`catalog_answer_held`, for example unsaved changes in the metadata
       window) or a compare is open, the tab keeps its old name, rules and images, and changes or
       closes when that ends. Nothing the user has typed is lost.
- **Tests to add:**
  - Through the drawing and a click: the section in the mode Catalog and not in Folders, nor without
    the catalog; the order; the highlighted row; folded, and kept in the settings; none; an unreadable
    file, its bytes unchanged; a collection that cannot be opened.
  - A click opens the tab with the right images for All, Any and None; a second click, and a click
    while the tab is only in the other mode's tabs, opens no second one; two equal names, two tabs.
  - In the tab: a filter with an Any collection narrows the whole collection; Show All; an image that
    starts to match enters without F5; both texts for nothing to show; the value lists of "Filter…",
    also after a change to another collection's tab.
  - The catalog turned off, the file changed, turned on again: the new collections. The catalog lost
    with a collection's tab open, then opened again, from Settings and by Start a New Catalog…:
    other rules, a removed collection, a file that cannot be read, a late, a held and a follow
    answer to the old rules, and unsaved changes in the metadata window meanwhile. The question of
    Start a New Catalog… cannot be answered by a test: what follows it may be a function of its own.
- **Not in this task:** the numbers and their signal (task 4b); New, Edit and Remove, the plus sign and
  a right-click menu (task 5); the Folder rule following a folder (task 6).
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8 for tests
  that wait for the catalog's worker. The existing tests stay unchanged, except that the new
  section's line or field is added where a test compares the whole of the settings, and a new field
  where a test builds a whole `LoupeStartup` or `CatalogLibraryView`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files
  named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 4a of [`plans/k10a-chain.md`](../plans/k10a-chain.md); task 4 split by the owner the same day. Waits for its cold read |
| 2026-12-23 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code): nothing for the owner, no harm to the files. Written in: `tabs.rs`, needed to close a hidden or inactive tab; the path comes in at the start, so no test reads the user's file; the fields that existing tests must add; a catalog lost by itself; every new reading and not only Start a New Catalog…; the old rules' images under the new rules; the empty text while the search still runs. The reviewer added: the change waits while answers are held, so unsaved metadata is not lost |
| 2026-12-23 | Ready for review | Added the section Collections, a collection's tab and what happens to open tabs after a new reading. 24 new tests. While the catalog is not open, a collection's tab with nothing listed says why the catalog cannot be used, not that it is being searched. `check.ps1` all OK, 5234 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 31066c3576aac670160721a706af7c17ee2537e02a9b9a6955da982938c7e26c<br>Tested state at end:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 31066c3576aac670160721a706af7c17ee2537e02a9b9a6955da982938c7e26c<br>Tested state: unchanged during the run |
| 2026-12-23 | Open | Sent back after review. The reviewer's `check.ps1`: 5233 passed, **1 failed**, 170 ignored, same `Tested state` as the row above; the other steps OK, no code warnings. `late_answers_to_the_old_rules_are_never_shown` failed at `assert!(loupe.catalog.can_start_new())` in the test helper `open_again` (`Again::StartNew`). The likely cause, read in the code and not reproduced: the helper writes over the catalog's file and expects it to be found damaged at once, but the query worker can still have the file open (in this test a query or a follow has just been sent; `catalog_opened` also asks for the library, which `wait_for_answer` does not wait for), so opening can end in another state than damaged. That is a time taken as given (`docs/TESTING.md` §4.8). To do: `open_again` relies only on what the code guarantees, for every test that uses it, and a wait that runs out names the catalog's state it saw; the late answer must still come after the new reading. First confirm the cause; if it is in the program and not in the test, say so. No check is weakened. The rest was read against every point and test: nothing else to change. The independent code review (`reviewing.md` §8, more than about eight files) is still to be done |
| 2026-12-23 | Ready for review | The failure is in the test, not in the program. Reproduced: 33 of 191 runs of the test under load, each with the catalog `Open` instead of damaged. The cause is the one named, narrowed down: a query at work when the catalog is turned off leaves the `-wal` file, and SQLite reads the sound pages in it although the test has written over the main file; a reader that is open and idle did not do it. Changed in the test helpers only: the catalog is lost when its worker has answered everything it was sent (it closes the file before each answer and takes the library's request last); the late answer is left by the worker, counted and not taken, so it still comes after the new reading; the first opening starts no index run; Start a New Catalog… is tried once and not over and over; the new waits and checks name the catalog's state. No check is weakened. After it: 203 runs of the test under the same load and 21 of all 21 tests, no failure. `check.ps1` all OK, 5234 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 88217ec4ea0d2b1bb517844a2a7368940a4ce980b5f80e166ce2919eadae727c<br>Tested state at end:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 88217ec4ea0d2b1bb517844a2a7368940a4ce980b5f80e166ce2919eadae727c<br>Tested state: unchanged during the run |
| 2026-12-23 | Open | Sent back after review, for two tests; the program's code is approved as it is. The fix of the failing test is approved. The reviewer's `check.ps1` all OK (5234 passed, 0 failed, 170 ignored), same `Tested state` as the row above, no code warnings. Independent code review (more than about eight files; a fresh agent, the owner's yes): no fault in the program; the reviewer checked the two points below in the code. To do: (1) `an_open_compare_holds_the_change_and_a_frame_is_asked_for_when_it_closes`: `assert!(ctx.has_requested_repaint())` holds also without the new `collections` part of `repaint_for_held_answers`, since `send_catalog_queries` has already asked for a frame and no pass has run since. Do as `a_held_follow_answer_asks_for_a_frame_when_its_hold_ends`: with the compare open, run passes until none asks for a frame, then close it and check. Show that the test fails without that part. (2) `a_tab_keeps_its_old_rules_while_answers_are_held`: the held answers are from before the catalog was lost, and `catalog_opened` already makes them out of date. Add the case where the old rules are searched after the catalog is opened again and while answers are still held: wait for the reply, check that it is in `catalog_query_deferred`, end the hold, and check that it is never shown. Nothing else is to change. Stays here: an open "Filter…" window whose tab moves when an earlier tab closes has no test (read, right); the new text's check in an existing test of `catalog_text.rs` is accepted |
| 2026-12-23 | Ready for review | The two tests, nothing else. (1) The compare test runs passes until none asks for a frame, closes the compare and checks one pass. The way of the follow test was not enough: closing the compare wakes the second view core, whose thread asks for a frame in the window's context, so the test still passed without the `collections` part. The passes now run in a context of their own. Without that part the test fails at that check. (2) A third case, `Later`, for both ways of opening: the old rules searched after the catalog is opened again, the reply in `catalog_query_deferred` with the old rules' two images and the tab's latest request number, the hold ended, and the reply never shown. With the new query taken out of `follow_collections` the test fails in that case. The program's code was put back exactly after each proof (same SHA-256). 20 runs of all 21 tests under load, no failure. `check.ps1` all OK, 5234 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 132a63e5c5faf5b6a7385e0f291b60b9ee7960e99fd53794f7c6a246be104ee0<br>Tested state at end:<br>Tested state: HEAD 1c6cce242b34612dfd4b301c96d1111ce1ad3862<br>Tested state: files 132a63e5c5faf5b6a7385e0f291b60b9ee7960e99fd53794f7c6a246be104ee0<br>Tested state: unchanged during the run |
| 2026-12-23 | Done | Review: approved. Both tests are right, and the program's code is as it was approved. The reviewer's `check.ps1` all OK (5234 passed, 0 failed, 170 ignored), same `Tested state` as the row above, no code warnings. No file outside the list. Sent back twice, for tests only. No leftovers. A line in `CHANGELOG.md` for the section and the tab, to be rewritten when collections can be made (task 5) |
