# T597. The tests that fail now and then wait for the right thing — Done

- **Why:** owner, 2026-12-17. Five items under "Tests that fail now and then" in
  `docs/tasks/known-limits.md` (six tests) have each failed once and passed in the next run; one
  failed in CI today. They assume that threads finish in a certain order or within a certain time,
  which a loaded machine does not always meet, so a red CI can no longer be trusted. This task makes
  each test wait for what it means to check, or, where the cause is not known, makes its failure
  say which wait ran out and with what state, so the next failure can be fixed. Runs after T593 and
  before T594.
- **Crates:** `rawstride`, `rawstride-metadata`. **Files:** `crates/rawstride/src/catalog_index.rs`
  (its `tests` module only), `crates/rawstride/src/main.rs` (the `catalog_window::connected`
  test modules only), `crates/rawstride-metadata/src/worker.rs` (its `tests` module only).
- **Model:** Opus — concurrency: tests that follow worker threads and their order.
- **What:** test code only; no non-test code changes. Functions are named, not line numbers.
  1. **`another_disks_change_check_gets_a_slot_between_fill_chunks`** (`catalog_index.rs`). Failed
     in CI on `feature/gui-workspace` (2026-12-17, commit 9f21ebb, run 50059545461): after the
     release, both roots' `20.jpg` (each root's second chunk) came before `third.jpg`. What the
     scheduler guarantees (`DiskThread::run` gives up its slot after a chunk when `waiting_disks`
     is not empty; `start_disks` puts non-fill work first; at most two disks are live,
     `Slot::reserve`) is that the third root **holds a slot** before either root's second chunk
     starts; its thumbnail comes only after a thread start, the folder walk and the read, so a
     one-file chunk of the other root can finish first. Make the test check the guarantee: in the
     `after_thumbnail` hook for each `20.jpg`, record whether `"three"` is in a clone of
     `fixture.index.live` (the `Arc<Mutex<HashSet<String>>>`) or the fake reader's `behavior` has
     already been called for `third.jpg`, and assert that this holds for the **later** of the two
     `20.jpg` events. Keep a real order assertion; do not replace it by "`third.jpg` comes some
     time". Its other assertions (the notices, the thumbnails of both roots' last image) stay. No
     new hook: the hooks on `Shared` are non-test code. If the code shows the guarantee does not
     hold, stop and report: that is a fault in `CatalogIndex`, not in the test.
  2. **`checking_an_added_root_keeps_another_roots_fill`** and every other user of `Fixture::new`
     (`catalog_index.rs`). Failed once (T566 review, 2026-12-14) with `AlreadyExists` at
     `fs::create_dir`: the folder `rawstride-index-<process id>-<n>` is left in the temp folder
     when a test process is killed, and a later process with the same id meets it. `Fixture::new`
     removes such a left folder (`fs::remove_dir_all`, `NotFound` ignored) before `fs::create_dir`.
  3. **`catalog_folder_hides_confirmed_exports_and_keeps_current_on_the_original`,
     `last_import_tab_lists_the_imported_images` and
     `undo_drops_a_catalog_hit_in_the_picked_folder`** (`main.rs`, `connected::search`). Their
     failures' messages were not kept (`catalog index timed out` from the module's 10 s `until`,
     or none). Two assumptions are known from the cold read:
     - `SearchWindow::wait_for_reply` waits only until `catalog_query_running` is `None`; it
       does not check that the reply answers the latest request, as `assert_no_query` does with
       `request == answered`. Make it wait for the latest request's answer.
     - `undo_drops_a_catalog_hit_in_the_picked_folder` reads `search.tab().files` after
       `finish_moves` without waiting for a reply. Make it wait for the catalog's answer first.

     Read each test and the helpers it uses (`open_kind`, `import_named`, `wait_for_reply`,
     `finish_moves`; `Window::finish` and `Window::import` in `connected`, which other tests share
     and whose behaviour does not change for them) for any other such assumption and fix it in
     the test or the `SearchWindow` helper. Then add, inside `connected`, a second wait function
     with the same 10 s limit that takes a `&str` naming what it waits for and puts it in its
     timeout message, and use it in the waits of these three tests and the `SearchWindow` helpers
     they call. `catalog_window`'s `until` stays as it is (about a hundred other tests use it).
     Fixes stay in test code: not in `poll_catalog_queries` or other shell code.
  4. **`interrupt_ends_a_low_priority_process_waiting_for_a_ready_marker`** (`worker.rs`). Failed
     once (T530 review, 2026-12-12); which 5 s wait ran out was not noted. Each of its checks fails
     with its own message: the `wait_for_version` result at the call site (the shared helper, with
     about a dozen callers, stays as it is), the request in the log (already has one), the
     `try_recv` check (the event received), and both `recv_timeout` calls (the timeout, or the
     event or error received). The limits
     stay unless item 5 shows one of them running out under load; then the report says which and
     proposes a limit, and the owner decides.
  5. **Under load:** run each changed test many times while the rest of its test binary runs
     (for example `cargo test --workspace <test name>` in a loop of 30, and the whole
     `connected::search` module 10 times), and report how many runs failed and with what message.
     No other program may be compiling meanwhile.
- **Tests to add:** none; these are fixes to existing tests. A test is never weakened: each one
  still checks what its name says (`AGENTS.md` §5).
- **Not in this task:** non-test code; other tests than these six; `tools/` and CI;
  `docs/tasks/known-limits.md` (the reviewer removes the fixed items at Done).
- **Rules:** `AGENTS.md`, `docs/tasks/README.md`. `docs/test-inventory.md` changes only if a test
  is renamed (none is planned).
- **Done when:** `.\tools\check.ps1` is all OK, item 5's runs are reported, and `git diff --stat`
  shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (owner, 2026-12-17): after T593, before T594. |
| 2026-12-17 | Blocked | Cold read: item 1 checks the scheduler's guarantee (the third root live before the later `20.jpg`) instead of the start of its check, which raced the same way; no new hook. Item 2 safe: the per-process counter means only a dead process's folder is removed. Item 3 names the two known assumptions (`wait_for_reply`; the undo test's read after `finish_moves`), and the described wait is a new function in `connected`, `catalog_window`'s `until` unchanged. Item 4's messages at the call site, the `try_recv` check added. No other files |
| 2026-12-17 | Open | T593 done |
| 2026-12-17 | Ready for review | Test code only, three files. Item 1: the hook records, at each `20.jpg`, whether `three` is in `live` or the fake reader has read `third.jpg`; the later one must see it (the scheduler's guarantee holds in the code). Item 2: `Fixture::new` removes a left folder first. Item 3, deviation accepted by the owner (2026-12-17): `wait_for_reply` changed to wait for the latest answer broke four other `connected::search` tests that wait one reply at a time, so it stays a one-reply wait (named timeout); new `wait_for_latest_reply`/`wait_for_answer` used by `open_kind`, `open_hits` and the three tests; the undo test waits for the answer after `finish_moves`. New `until_named` (10 s) in `connected`, also in `Window::finish` (message only). A first load run showed the export test timing out on "the removed original's cell to be Missing and failed": a thumbnail in flight at the removal lands as ready on the forgotten cell (`ThumbGrid::forget`); the test now waits for the cell to be Ready first. Item 4: each check has its own message, limits unchanged. Item 5, after the fixes, whole test binary each run: lib 30/30 ok, main 30/30 ok, `connected::search` 10/10 ok, metadata 30/30 ok; no limit ran out. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD fa26cc3ee23b3a3247aa90ad3b6e43e41e1b8fd3`, `files c2072cfa8f94d00db82bcb6a97c26f47782361a80bb7d2f5901e5b7b5749b266`, unchanged during the run; all steps OK |
| 2026-12-17 | Open | Review: `check.ps1` all OK by the reviewer (same `files` state); items 2 and 4 approved. Extra code review (`/code-review`, two crates) found what is left, sent back. (a) Item 3, the export test: the new wait for the original's cell to be Ready and its comment rest on a wrong cause. `ThumbGrid::forget` lands a late event as `Ready(None)`, which is asked for again; the likely cause is `ThumbWorker::forget_path` (`rawstride-thumbcache`), which leaves queued and in-flight requests alone and caches their results, so a request still running when the file is removed (also one of an older generation, `set_generation_keeping_cache`) puts the original back in the cache, and the re-request is answered as Ready. Make the test sure no request for the original is left in the worker before the removal (or call `forget_path` again once the in-flight result has come), with a comment giving the right cause; report the product side (a removed original can keep its thumbnail instead of showing as missing) so the reviewer can record it. (b) Item 1: also assert the earlier `20.jpg` event's flag if the code shows it holds (`enqueue` runs `start_disks` at once, so `three` waits before the release); if not, keep the later one only and say why. (c) `wait_for_answer` counts an answer held in `catalog_query_deferred` as answered although `tab().files` is not updated yet: before the three tests and `open_kind`/`open_hits` read the files, require `answered == request` (or assert nothing is deferred). (d) The undo test: `undo_done` drops the hit at once (`drop_from_catalog_tabs`) and asks no query, so `wait_for_answer` there waits for nothing; replace it with `assert_no_query` after `finish_moves`. Then item 5's load runs again for the changed tests. Left in the log only: in item 1 the flag is read and sent in two steps, so two threads may in theory swap order. |
| 2026-12-17 | Ready for review | Review points done, test code only. (a) The export test's wait for Ready before the removal is gone; the cause is as the review says (a late event lands as `Ready(None)`, which is asked for again, and `forget_path` leaves queued and in-flight requests, whose results refill the cache). The test cannot see the worker's queue (`ThumbWorker`'s state is private to `rawstride-thumbcache`), so its wait for Missing and failed calls `forget_path` and `ThumbGrid::forget` again whenever the cell turns Ready after the removal, with a comment giving the cause. Product side for the reviewer: a removed original whose thumbnail request was running at the removal keeps a ready thumbnail from the cache instead of showing as missing, until something forgets it. (b) Item 1 asserts both `20.jpg` events' flags: `enqueue` runs `start_disks` at once, so `three` is in `waiting_disks` before the release, each fill thread gives up its slot after its first chunk and non-fill work is started first. (c) `wait_for_answer` requires `answered == request` for every catalog tab; a deferred answer is no longer counted. (d) The undo test calls `assert_no_query` after `finish_moves` instead of `wait_for_answer`. Item 5 again, whole test binary each run: lib 30/30 ok, main: the three tests 30/30 ok (4 runs failed on `map_view::the_map_view_shows_when_tiles_cannot_be_fetched_and_a_tile_is_missing`, "never: every tile drawn", outside this task, also seen once in the first round), `connected::search` 10/10 ok; metadata unchanged since its 30/30. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD fa26cc3ee23b3a3247aa90ad3b6e43e41e1b8fd3`, `files 60c68add0257a83bbe5415905619eda50a0ecc332f9c50371fc228ef0f27f86c`, unchanged during the run; all steps OK |
| 2026-12-17 | Done | Review of the second round: points (a)–(d) done as asked; the export test forgets the original again while its cell turns Ready after the removal, which still fails if a missing cell keeps turning Ready. Reviewer's `check.ps1` all OK (same `files` state 60c68add…), no clippy warnings. Extra code review (`/code-review`, two crates) in the first round; its four findings are the points (a)–(d). Leftovers: the five fixed items removed from `known-limits.md`, "Tests that fail now and then"; the product side of (a) added to `known-limits.md`, "Searching and filtering in a catalog tab" ("A removed image can keep its thumbnail"); the Map view test that failed 4 of 30 under load added to "Tests that fail now and then". Theoretical, in this log only: item 1 reads the flag and sends it in two steps. No owner decision for an ADR (item 3's deviation is test code only). No change log line (tests only). T594 Open |
