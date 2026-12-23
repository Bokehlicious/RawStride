# T673. K10a1: the numbers of the collections — Done

- **Why:** ADR 0030 §5.10, K-Q186, K-Q213, K-Q215 and K-Q216. T670 made the number of a smart collection and
  measured it; T672 made the section and its rows. This task shows the numbers.
- **The user notices:** each row of the section Collections has its number of images, as "Best (1,234)".
  A number not counted yet is not there; the row has only its name.
- **What must never happen:** a number that belongs to other rules, other editor profiles, the other
  choice of Show Exports as Own Images or another opening of the catalog; a failed count shown as a
  number; an open tab, a value list, the library or a delete that waits for more than one count.
- **Crates:** `rawstride`. **Files:** in `crates/rawstride/src/`: `main.rs`, `catalog_query.rs`,
  `catalog_index.rs`, `library_catalog.rs`, `library_text.rs`, `lib.rs`, and a new module of its own
  for what is counted next, `collection_numbers.rs`; `docs/glossary.md`; `docs/test-inventory.md`.
- **Looks like:** the rows Missing and Could Not Be Read of the library's Catalog section, whose text
  has the number in parentheses (`catalog_row_text`), drawn by `draw_collection_rows`.
- **What:**
  1. **The number** is `smart_collection_number`'s (T670), with the saved editor profiles and Show
     Exports as Own Images. A collection that cannot be opened has none and is not counted. The tab's
     title has no number.
  2. **One at a time, behind everything.** The one worker of the catalog's tabs counts. A count waits
     behind every other request, the library's too, and not among the value lists, which each new
     search clears. At most one is sent at a time; the next one goes when its answer has come. Nothing
     is sent unless the catalog is open here.
     - **Only while the numbers are seen** (K-Q216): the section's rows are drawn, so the mode is
       Catalog, the section is open and the library column is shown. Otherwise nothing is sent and no
       frame is asked for; what is due is remembered and counted when the rows are drawn again, and
       the old numbers stay as point 5 says. A count already sent is let finish.
  3. **When they are counted again.** After every catalog write that can change a number, a signal of
     their own is raised:
     - images added, changed or removed; marked Missing or found again; editor links. From the index
       too, also its batches still on their way when it stops, and the marks this window sends itself.
     - Locate Folder…, This Volume Moved to… and a followed folder move, since the file can already
       have a Folder rule.
     - Not a disk that is seen, nor stored thumbnails. The tabs' signal (`catalog_images_changed`)
       stays as it is (K-Q155).
     - Also when the saved editor profiles or Show Exports as Own Images change, compared by value:
       OK in Settings without such a change counts nothing.
     - The shell does not learn of all of these today. The index's batches of marks (Missing, found
       again, links) reach it nowhere, and those on their way when the index stops are dropped: the
       index gets a second signal beside `take_images_committed`, whose meaning stays. The report of
       Locate Folder… and This Volume Moved to… holds only zeros, as that of a disk that is seen, so
       the signal is raised where each of the two is known to be done.
  4. **A calm pace.** While writes keep coming, as in an import or an update, the numbers are not
     counted again at every commit; when the writes end, all of them are. Every collection is reached
     before any is counted a second time. The pace is a named constant, as `FOLLOW_INTERVAL` is the
     tabs'.
  5. **The old number** stays while its collection is counted again after a write, until the answer; a
     failure takes it away. It is taken away at once when the rules, the editor profiles, Show Exports
     as Own Images or the opening of the catalog are others. A new name alone keeps it.
  6. **An answer** is known by a number that is never used again in this run of the program, also after
     the catalog has been off. One overtaken only by a catalog write is shown, and its collection is
     counted again later. One from before a change in point 5's list is thrown away.
  7. **Never stuck.** The next count is sent also after an answer that was thrown away, came with the
     catalog off or failed. A failed count shows no number, is tried again after a pause and does not
     hold up the others; it adds nothing to the Tasks list. The pause grows to a stated maximum. When a
     count is due and nothing else makes a frame, one is asked for at that time, and none otherwise.
  8. **Letting go of the catalog.** When it is turned off, lost or replaced, the waiting count is
     dropped. A dropped request gets no answer, so dropping it tells whether one was waiting, and that
     one counts as answered; one already running still answers, and the next waits for it.
     - A running count holds the catalog's file open, and Start a New Catalog… renames it. While a
       count is sent and not answered its button is greyed, with `catalog_being_updated_text` as the
       hover text; the worker closes the file before it answers. Nothing waits in the window's thread.
  9. **Where they are sent:** in a method of their own, called from the window's frame after
     `send_catalog_details`, which also asks for point 7's frame. Not from the polls, the other send
     methods, `catalog_opened` or `repaint_for_held_answers`: T672's tests rely on an idle worker there.
- **Tests to add:**
  - Through the drawing: the number in the row, with its thousands separated; 0; none before the first
    answer, for a failed count and for a collection that cannot be opened. The number equals the images
    that a newly opened tab of the collection shows, with an export hidden under its original.
  - Each kind of write in point 3 gives a new number, also from the index and when it is stopped with a
    batch on its way; a disk that is seen and a stored thumbnail send no count. The editor profiles
    and Show Exports as Own Images: the old number is gone at once.
  - In the mode Folders, with the section folded and with the library column hidden: a write sends no
    count and asks for no frame; when the rows are drawn again the new number comes.
  - The worker: a waiting count comes after a query, details, a follow, a value list and the library,
    and is still there after `drop_waiting_counts`.
  - What is counted next, in plain Rust with a made-up clock: the round reaches every collection while
    writes keep coming; an answer overtaken by a write is shown and counted again; one from older rules
    or another opening is thrown away; a failure is tried again after its pause; none is sent twice.
  - The catalog turned off and on again during a count, by Settings and by Start a New Catalog…, with
    the old answer coming late: not shown, and the new numbers come. The answer is left by the worker
    and not taken, as `leave_answer` does; a count still running would hold the file. The greyed
    button while a count is not answered.
  - How they wait: the worker's order with `start_gated`, in `catalog_query.rs`; the index stopped with a
    batch on its way as `a_commit_of_records_in_flight_when_the_run_stops_is_reported`; "sends no count"
    after the write's report has been polled, never after a time; a failed count by an error handed to
    the method that takes the answers.
- **Not in this task:** a faster count (K-Q213); New, Edit and Remove (task 5); the Folder rule in the
  window (task 6); the numbers in the tabs' titles.
- **Rules:** `AGENTS.md` §3, §5 and §7; `README.md` rules 13 and 14; `docs/TESTING.md` §4.8 for tests that
  wait for the catalog's worker. The existing tests stay unchanged, except where one compares a
  collection's row text or builds a whole struct that gets a new field.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` and `git status` show only files
  named above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-23 | Blocked | Added, task 4b of [`plans/k10a-chain.md`](../plans/k10a-chain.md). Waits for its cold read |
| 2026-12-23 | Blocked | Cold read (a fresh agent; the reviewer checked its main findings in the code): it can be done with the named files. Written in: a dropped count that would have stopped the counting for good; the button of Start a New Catalog… greyed while a count holds the file; the writes the shell does not learn of; where counts are sent, so that T672's tests keep an idle worker; the growing pause; a failed recount; settings compared by value; how the tests wait. Waits for the owner: whether the collections are counted also while the section is not shown |
| 2026-12-23 | Open | The owner decided: counted only while the numbers are seen (K-Q216, ADR 0030 §5.10). Written into point 2 and the tests |
| 2026-12-23 | Ready for review | Each collection's row has its number of images. 27 new tests. Values chosen here: 5 s between two rounds of counting (`COLLECTION_COUNT_INTERVAL`); a failed count is tried again after 5 s, doubled for each failure up to 5 min. A change of a program's path, or of a program without a profile, counts nothing, since no number depends on it. No test runs the whole `App::ui`, so the call of `send_collection_numbers` in the frame is only read. With the signal of This Volume Moved to… taken out, its test fails; put back. The tests with `numbers` in their name run 52 times in each of the two test programs under load: no failure. `check.ps1` all OK, 5261 passed, 170 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD ffa365cbad0abac71def81e69ce1db19c81158b6<br>Tested state: files 0d13ee55314d33ab47268883459c6511bcfd0d6c8ac8a83384fb739a639c6253<br>Tested state at end:<br>Tested state: HEAD ffa365cbad0abac71def81e69ce1db19c81158b6<br>Tested state: files 0d13ee55314d33ab47268883459c6511bcfd0d6c8ac8a83384fb739a639c6253<br>Tested state: unchanged during the run |
| 2026-12-23 | Done | Review: approved. Read against each point of What: the signal against every kind of catalog write (`Change`), when the numbers are seen against the drawing of the library, and the tests that follow the worker against `docs/TESTING.md` §4.8. The reviewer's `check.ps1` all OK (5261 passed, 0 failed, 170 ignored), same `Tested state` as the row above, no code warnings. No file outside the list. No independent code review: one crate, seven code files. The call of `send_collection_numbers` in the frame was read and is right; the owner's hand check of K10a1 shows it. No leftovers. The line for the collections in `CHANGELOG.md` now names the numbers; it is rewritten when collections can be made (task 5) |
