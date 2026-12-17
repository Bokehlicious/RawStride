# T597. The tests that fail now and then wait for the right thing — Open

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
