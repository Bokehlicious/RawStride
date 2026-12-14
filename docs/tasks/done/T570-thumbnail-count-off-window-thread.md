# T570. The missing thumbnails are counted off the window thread — Done

- **Why:** In the hand check of ADR 0030 K8a and K8b (owner, 2026-12-14) the program stood still
  for some seconds just when Update Catalog was done. When a catalog folder's change check has
  drained, `Run::queue_fills` (`catalog_index.rs`, T518) opens a `Reader` and runs
  `count_needing_thumbnails` for each catalog folder. It is called from `CatalogIndex::poll`, so on
  the window thread. The count looks up every image's row in `thumbnails.sqlite`, whose rows hold
  the pictures. The same query run on a copy of the owner's catalog (257,991 images,
  `thumbnails.sqlite` 2.6 GB, five catalog folders, nothing missing) took 1.3 s with the files in
  Windows' cache and 13.6 s without. After this task the window never waits for that count.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — concurrency (`reviewing.md` §6).
- **What:** (find functions by name; line numbers move)
  1. **The count runs on a thread of its own, all waiting catalog folders in one go.** `Run` gets a
     field `fill_count`, `None` or the `Receiver` of one answer: a list with, for each root
     counted, its `ItemId`, its `IndexRoot` and a `Result<u64, CatalogError>`. The thread is named
     `catalog thumbnail count`, calls `background_priority()`, opens one `Reader` on the catalog's
     path, runs `count_needing_thumbnails` for each root in order, **closes the `Reader`**, and
     then sends the whole list. A `Reader` that cannot be opened gives its error for every root.
     Before each root it looks at `Shared::stop` (then it ends without an answer) and at the id's
     `forgotten` and `skip_fill` (then the root is left out of the list). It holds no lock while it
     counts and takes no disk `Slot`. Nothing joins it, as with the disk threads.
  2. **`queue_fills`** does this at each call, without ever waiting:
     - **First the running count, before `fill_roots` is touched.** `try_recv` without an answer:
       return, and leave `fill_roots` as it is. A disconnected channel: clear `fill_count` and
       return `CatalogError::Thumbnails("The count of missing thumbnails ended early".into())`
       (shown only as the detail of `IndexNotice::ThumbnailsFailed`).
     - **An answer:** clear `fill_count`. An entry whose id is `forgotten` or `skip_fill` is
       dropped, **whether it is `Ok` or `Err`**: an old count's error must not stop the fill of a
       newer check of the same folder. The first `Err` left is returned. For each `Ok(total)` not
       0, the volume check and `local_dir` of the root are made again (the disk can have gone
       during the count); when they pass, `enqueue_with_total(root, Work::Fill, total)`. All
       roots of an answer are queued in the same call, so that the total is complete at once.
     - **Then a new count:** it goes through `fill_roots` with today's checks in today's order: a
       forgotten or skipped root is dropped, a root whose `counted` is still held stays in the
       list, a root that is not connected is dropped. All roots that pass go to one new thread.
       None: no thread. A thread that cannot be started is
       `CatalogError::Thumbnails(error.to_string())`, as in `start_disks`.
  3. **The run lives until the count is answered.** In `CatalogIndex::poll`, `self.run = None`
     also requires `run.fill_count.is_none()`. `needs_poll` is also true while `fill_count` is
     `Some`, whether the fill is paused or not; otherwise no frame is asked for and the answer is
     never taken.
  4. **`stop_fill`** also sets `fill_count` to `None`. `forget_root` and `start` need nothing new:
     the ids are held by the thread and then by the answer, so `items` (`Weak`) still reaches them
     and sets `forgotten` or `skip_fill`.
  5. **What the user sees:** as today, but the window answers during the count. A count can start
     while another disk is still being checked, as today; once all checks have drained, `Finished`
     has come and `running()` and `counting()` are false while a count runs. `progress()` is then
     `None` unless a fill is active, so for some seconds nothing shows that a count runs; that is
     accepted. When nothing is missing, no thumbnail progress is shown at all.
  6. **Accepted, not to be solved here:** after `stop` or `stop_fill` a running query goes on to
     its end, beside a new count if one starts, and keeps the two catalog files open until then.
- **Tests to add** (in `catalog_index.rs`, beside T518's fill tests, with their `Fixture`,
  `seed_without_thumbnails` and `poll_fill`). A `#[cfg(test)]` hook in `Shared`, kept and set as
  `after_thumbnail` is, of the type `dyn Fn() + Send + Sync`: the count's thread gets a clone and
  calls it once, **before `Reader::open`**. The tests use it to hold the count, to count the threads
  and to see which thread it runs on.
  - The count held: polling gives `Finished`, with `running()` and `counting()` false,
    `progress()` `None` and `needs_poll()` true; more polls return and change nothing; the hook ran
    on another thread than the test's. Released: the thumbnail is made and `needs_poll()` becomes
    false.
  - `forget_root` for the root while its count is held: after the release no thumbnail is made, no
    notice comes and `needs_poll()` becomes false.
  - `start` for the same root while its count is held: after the release, the new check's fill
    makes each thumbnail once.
  - **An old error:** an answer with an `Err` for a root that was started again, and for one that
    was forgotten, put straight into `fill_count`: no `ThumbnailsFailed` comes, and the new
    check's fill runs.
  - The root's disk gone while its count is held: after the release nothing is made and no notice
    but `Finished` comes. `volume_check` is set before the start, with an `AtomicBool`, as in
    `disconnected_roots_are_not_filled_and_a_removed_fill_disk_is_silent`.
  - Two catalog folders on one disk, both lacking thumbnails: the first fill progress seen has
    both folders' images in its total, and both are filled. A root that becomes ready while a count
    is held is counted after it, not lost.
  - `stop` while the count is held: `needs_poll()` is false at once, and a later `start` after the
    release fills the root.
  - The count fails: while it is held, the catalog turned off, the thumbnails file replaced by a
    folder and the catalog turned on, as in
    `refused_fill_batch_reports_one_failure_and_indexing_continues`: one
    `IndexNotice::ThumbnailsFailed`, and `needs_poll()` becomes false.
  - Nothing missing: no fill progress is ever seen, and the run ends (`index.run` is `None`).
- **Existing tests:** a test that expects the fill in the same poll as `Finished` may need more
  polls. Put such a wait in the test's helper; change no assertion. If that is not enough, stop
  and explain.
- **Not in this task:** the query itself and `rawstride-catalog`; `root_counts` on the page
  Settings ▸ Catalog (accepted, `known-limits-accepted.md`); the fill's own query for each chunk,
  which already runs on the disk's thread.
- **Rules:** `AGENTS.md`, `README.md`'s rules, `docs/TESTING.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this one. Then the owner's hand check on the real catalog: after a fresh start of the computer,
  Catalog ▸ Update Catalog, and the window answers the whole time, also when the update ends.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added after the hand check of K8a and K8b (waits for its cold read) |
| 2026-12-14 | Open | Cold read: the named files are enough; by reading, no existing test breaks. Corrected: an old count's error is dropped as its total is (it would have stopped a newer check's fill); the answer is taken before `fill_roots` is touched, so no root is lost; all waiting folders are counted in one go and queued together (one at a time, the total would have grown folder by folder and the progress come and gone); the `Reader` closed before the answer is sent; the test hook before `Reader::open`, and how the failing count is set up; the exact error text; what the user sees during the count; a query left running after a stop accepted |
| 2026-12-14 | Ready for review | Moved the thumbnail count to a background thread, added nine tests and waited for the prior run before replacing the volume check in three existing tests. The ordinary check passed with 4452 passed, 144 ignored and 0 failed. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>Tested state at start:<br>`Tested state: HEAD 22d7b73627510d6383fe611774a2dffb27362dec`<br>`Tested state: files f756346db2f8dafbdf531093eea22bc2fe8e992e0b9d37be6b007e49dda54fef`<br>Tested state at end:<br>`Tested state: HEAD 22d7b73627510d6383fe611774a2dffb27362dec`<br>`Tested state: files f756346db2f8dafbdf531093eea22bc2fe8e992e0b9d37be6b007e49dda54fef`<br>`Tested state: unchanged during the run` |
| 2026-12-14 | Done | Review: points 1–6 are there as written. The count runs on `catalog thumbnail count`, the answer is taken with `try_recv` before `fill_roots`, a forgotten or skipped id is dropped with its `Ok` or `Err`, the volume check and `local_dir` are made again, all roots of an answer are queued together, the `Reader` is dropped before the send; `needs_poll`, `poll` and `stop_fill` as written. A restart during the count is caught by `skip_fill` on the earlier ids (`Run::enqueue`'s marking of a previous check). The nine tests cover the list. Only the named files changed. Not to the letter but accepted: three existing tests set their volume check earlier, after a new helper `set_volume_check_after_fill` that waits for the fill; no assertion changed (the run now lives until the count answers, so a volume check set later would not reach it). The reviewer's first `check.ps1` failed in one test outside this task, T569's `catalog_folder_hides_confirmed_exports_and_keeps_current_on_the_original` (`catalog index timed out`); the second, on the same tested state (`f756346d…`), was all OK: 4,452 passed, 144 ignored, 0 failed; no clippy warnings. No extra code review (one crate, one code file). Where the leftovers went: no progress during the count, `known-limits.md` "Updating the catalog"; the failed test, `known-limits.md` "Tests that fail now and then"; a query left running after a stop (point 6) stays here. Change log: a Fixed line. Next: the owner's hand check on the real catalog (Done when) |
| 2026-12-14 | Done | The owner's hand check on the real catalog: approved |
