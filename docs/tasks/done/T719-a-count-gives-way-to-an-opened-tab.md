# T719. A collection's count gives way to an opened tab — Done

- **Why:** ADR 0030 K-Q213 as changed by the owner, 2026-12-30: one worker answers everything about the catalog, and a
  tab opened while a collection's images are counted waits for the count: up to 0.7 s for a collection and 1.9 s for a
  group on 500,000 images (T718). Task 2b of [`plans/k10e-chain.md`](../plans/k10e-chain.md).
- **The user notices:** a tab, a search, an image's details and a value list of "Filter…" come as fast while collections are
  counted as when they are not. A number can come a little later.
- **What must never happen:** a tab, a list or a delete's lookup is stopped or answered with an error because of a
  count; a stopped count is shown as a number or as a failure; a collection never gets its number.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:** `crates/rawstride-catalog/src/reader.rs` and `lib.rs` (the error), with
  tests beside them; `crates/rawstride/src/catalog_query.rs`; `CHANGELOG.md`; `docs/test-inventory.md`.
- **What:**
  1. **Stopping:** the catalog's reader can be given a way for another thread to stop what it reads (SQLite's
     interrupt, which `rusqlite` has without a new feature). The answer to a stopped read is an error that is told apart from every other.
     - SQLite forgets an interrupt that comes while no statement runs, also inside a transaction. So the stop is also
       remembered in a flag set before the interrupt, and the count holds a small unfinished statement open on its
       connection from before it reads the flag until it ends. A stop at any moment, also while the file is being
       opened, then ends the count.
  2. **When:** a running count is stopped as soon as the user's own request is sent to the worker: a tab's search, details,
     a delete's or a removal's lookup, a value list. A request that RawStride makes by itself, a follow query (T609) or a
     refresh of the library, does not stop it, so that an import does not keep the numbers away.
     By kind: `Query` without `follow`, `Details`, `Partners`, `FolderImages` and `ValueCounts` stop a count, also when
     RawStride sends them by itself; `Query` with `follow`, `Library` and `CollectionNumber` do not.
  3. **Again afterwards:** the stopped count goes back to its waiting place and is made again after everything else, with
     no answer sent in between. To the window it is one count, sent and not yet answered; `collection_numbers.rs` and
     `main.rs` do not change.
     - It goes back only after its reader has closed the file. If it is dropped (`drop_waiting_collection`) while it waits
       again, no answer comes, as for one that has not begun.
     - Dropped between the stop and that moment: `drop_waiting_collection` returns false, the count is not put back, and
       one answer comes after the file is closed: its number if it had finished, else the error for a stopped
       read. The window has let go of the catalog then and shows neither; "Start a New Catalog…" stays greyed until the file is closed.
     - A running count that nobody has stopped is dropped as today: false, and it answers.
     - A newer count sent meanwhile is not replaced by the older one.
     - Closing the worker stops the count too and does not wait for it to end.
  4. **Only the count:** the stop never reaches another request: not when it comes just before the count begins, just as it ends, or when the
     next request has begun.
     The worker takes the count and marks it as running in one step under the inbox's lock, before the file is opened;
     `send` and `Drop` ask for the stop under the same lock; ending the mark and putting the count back is one step too. It is
     put back only when its own stop was asked for, the answer is the error for a stopped read, the worker is
     not closed and no newer count waits. One that finished anyway is answered; any other error is answered as today.
  5. A count takes as long as before when nothing stops it.
- **Tests to add** (the worker gets a second hold for tests, inside the count, after the file is opened; "at once" is
  shown by order: the user's answer comes before the count's): a count held open by the test, stopped by each of the user's requests, which is answered at once and right, and then the count's right
  number, once; not stopped by a follow query and a library refresh; stopped several times in a row, then answered; dropped before, during and after a stop; closed
  during a count; a stop with no count running, followed by each kind of request; a stop repeated at many points of a real count on a small catalog,
  each time with a right search after it; a stopped read told apart from a damaged file and a missing one; in
  `rawstride-catalog`, an endless query stopped from another thread, and a stop before the first statement and between two. No test
  measures time to decide right or wrong (`docs/TESTING.md` §4.8).
- **Also:** `smart_collection_numbers_on_500000` is not changed: it counts and opens one after the other and knows no worker. The task agent
  measures once by hand, on a made-up catalog of 500,000 images, how long a month's tab waits behind a count
  through the worker, before and after, and writes both in the log.
- **Not in this task:** groups in the worker, the list or the numbers (tasks 3a and 3b).
- **Rules:** `AGENTS.md` §3 and §5; `docs/TESTING.md`; no new dependency and no changed feature of one. Existing tests keep their
  assertions.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-30 | Blocked | Added, task 2b of the chain, by the owner after T718's measurement. Waits for its cold read |
| 2026-12-30 | Open | Cold read (a fresh agent; the reviewer checked its findings in the code and in SQLite's source): two things would have failed and are written in: an interrupt between two statements is lost, and a count dropped while it is being stopped must not open the file again. Also written in: the steps under the inbox's lock, which requests stop a count, a hold for the tests, the files. No question to the owner |
| 2026-12-30 | Ready for review | Points 1–5 built. **How a stop travels:** `CatalogQueries::send` puts the user's request in the inbox and, under the same lock, asks for the stop of the count marked as running (`ReadStop::ask`): a flag is set, then SQLite's interrupt is sent if the count has its file open. The count reads inside `Reader::stoppable`, which holds an unfinished `SELECT 1` from before the flag is read until the count ends and then takes the interrupt's handle back; a stopped read is `CatalogError::Stopped`. When the reader has closed the file, `Inbox::count_ended` ends the mark and puts the count back in one step, or answers it. Each count that is taken has a stop of its own.<br>**Two cases that the text leaves open:** a count that is dropped first and stopped after that is not put back either and answers with the error for a stopped read; so does a stopped count when a newer one waits (the window never sends one meanwhile).<br>**Measured** by hand through the worker, on 500,000 made-up images with `--release` on a cloud computer, 4 cores at 2.1 GHz, Linux; the request sent 30 ms after the count; median/longest of five in seconds, the second of two runs taken in turn with the old and the new code (the first run agrees):<br>May 2020 alone: before 0.07–0.08, after 0.06–0.07<br>May 2020 behind the count of All images: before 0.38/0.38, after 0.07/0.07<br>Behind Empty title: before 0.57/0.60, after 0.07/0.08<br>Behind Title without keyword: before 0.43/0.43, after 0.08/0.08<br>All Photos alone 0.99–1.12 before, 1.03–1.08 after; behind Empty title: before 1.54/1.55, after 1.04/1.06<br>The number of Empty title after the month's request: before 0.48/0.52, after 0.58/0.58; after All Photos' request: before 0.47/0.48, after 1.58/1.70<br>A count that nothing stops, in both runs: before 0.27 and 0.27, 0.51 and 0.41, 0.36 and 0.32; after 0.34 and 0.31, 0.50 and 0.50, 0.33 and 0.32. The runs differ by as much as the code does, so a small difference would not be seen.<br>**Run on Linux:** `cargo fmt --all --check`; clippy for the Windows target with the tests, no warning but the known one about rc.exe; in a scratch copy with stand-ins: `rawstride-catalog` 214 passed; the `--lib` tests of `rawstride` with catalog or collection in the name 269 passed, 5 failed, the 5 of `catalog_thumbs.rs` known to fail there without the change. 16 new tests (3 and 13). The tests of `catalog_query.rs` and of the stop 710 times: 200 with many test threads, 200 with one in four copies at once, and with eight busy loops beside them 210 with many and 100 with one; none failed or hung. 28 faults put in one at a time each made at least one test fail. `check.ps1` not run (Windows).<br>For the review: that the file is closed before the count waits again is shown by renaming it, which only Windows refuses for an open file; on Linux the fault was caught with a look at the open files, added in the copy only. The test of 300 stops reads the computer's drives for each search, so its time on Windows is not known. The tests' own `run_request` keeps the calls of two old tests as they were; no assertion of an old test is changed |
| 2026-12-30 | Done | Review: approved. The reviewer read the program code and the new tests against points 1 to 5 and found no fault; both choices in the cases that the text left open are right, since the window has let go of the catalog, or never sends a newer count, and shows neither answer. `check.ps1` on GitHub (Windows, run 52704741588) all OK: 6105 passed, 0 failed, 176 ignored; there the test that renames the file ran for real.<br>Mode: ordinary<br>PW_TESTDATA: not set<br>Tested state: HEAD 2065259a7e70d60f098625d8243319fe92663d57<br>Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855<br>Tested state: unchanged during the run<br>No leftovers |
