# T598. The Map view's failing-tiles test waits for its fetches — Done

- **Why:** owner, 2026-12-17. `the_map_view_shows_when_tiles_cannot_be_fetched_and_a_tile_is_missing`
  (`main.rs`, `map_view`) is in `docs/tasks/known-limits.md`, "Tests that fail now and then": it
  failed 4 of 30 runs under load in T597 and, as its item says, becomes a task when it fails in a
  `check.ps1` run. It did so in T595's review (2026-12-17, `Tested state: files 97dea010…`), with
  "never: every tile drawn" from `frames_until`, on code where the agent's own run was all OK.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs` (the `map_view` test module
  and its helpers only).
- **Model:** Opus — concurrency: a test that follows the tile worker's threads and a fake clock.
- **What:** test code only; no non-test code changes. Functions are named, not line numbers.
  1. **Find the cause.** A likely one, from the reviewer's reading (to be checked, not assumed):
     the test waits only until the fault line shows, which one failed tile is enough for. Other
     fetches of the listed tiles may still be in flight when it sets `net.failing` to false and
     calls `net.advance(61)`. A fetch served while failing whose answer is handled after the
     advance is recorded in `failed_at` (`map_tiles.rs`, `failed`) with the advanced clock, so
     `RETRY_AFTER` keeps it from being asked for again within the test's 10 s, and the tile is
     never drawn. Confirm it from the code (`TileWorker`'s `in_flight`, `failed_at`,
     `blocked_until`, and when `FakeNet` reads `failing`), or name the real cause.
  2. **Make the test wait for what it means.** Before it turns the failures off and moves the
     clock, it waits until no fetch of the listed tiles is in flight and every one has been
     answered as failed, so the advance applies to every failure. The worker's state is private
     (`MapTiles` gives only `status` and `take_ready`; `TileTextures` keeps no trace of a failed
     tile), and `FakeNet::calls` and `wait_for_calls` count a fetch before it reads `failing`, so
     they are not enough: add a counter of answered fetches at the end of `FakeNet::fetch` (or
     match its `paths` against the listed tiles, in case the small map lists tiles too), and wait
     until the coordinator has handled the last answer (for example by counting the clock's reads
     in `fake_start_map_tiles` for two rounds, as `FakeClock::rounds` does in `map_tiles.rs`).
     `FakeNet` is shared by every `map_view` test; their behaviour does not change. The third
     part, "kept tiles drawn while failing", is only checked for the same assumption (with one
     fetch thread and every tile drawn before it, nothing should be in flight); change it only if
     it has one, and say so. The test still checks
     everything its name and comments say: the line while tiles fail and one is missing, the
     built-in map, the retry a minute later ending the line with every tile drawn and the status
     `Working`, and no line while failing with every tile kept.
  3. **Say what ran out.** The two `frames_until` waits of this test fail with a message that
     gives the state: which listed tiles are not drawn, the status, the fake network's calls and
     clock. `frames_until` itself, which other `map_view` tests share, keeps its behaviour; a new
     helper or a message built by the test is fine.
  4. **If the cause is in the tile worker** (a fault a user could meet, not an assumption of the
     test), stop and report it with what you found; do not change non-test code.
  5. **Under load:** run the test 30 times while the rest of its test binary runs (for example
     `cargo test --workspace map_view` in a loop, or the whole `main` test binary), and report how
     many runs failed and with what message. No other program may be compiling meanwhile.
- **Tests to add:** none; this fixes an existing test. It is never weakened: it still checks what
  its name says (`AGENTS.md` §5).
- **Not in this task:** non-test code; other tests; `tools/` and CI;
  `docs/tasks/known-limits.md` (the reviewer removes the item at Done).
- **Rules:** `AGENTS.md`, `docs/tasks/README.md`. `docs/test-inventory.md` changes only if the
  test is renamed (none is planned).
- **Done when:** `.\tools\check.ps1` is all OK, item 5's runs are reported, and `git diff --stat`
  shows only the file above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-17 | Blocked | Added (owner, 2026-12-17): the test failed in the reviewer's `check.ps1` of T595 |
| 2026-12-17 | Open | Cold read: the cause in point 1 matches the code (`FakeNet::fetch` counts the call, then reads `failing`; `Coordinator::run` handles a late answer with the advanced clock; `blocked_until` is set only on 403/418/429, `idle` never runs out). Point 2 rewritten: the worker's state is private and `calls` is counted before `failing` is read, so the test waits on a new answered-fetch counter in `FakeNet` (or its `paths`) and two coordinator rounds; the third part is only checked. Only `main.rs` |
| 2026-12-17 | Ready for review | Cause confirmed as in point 1: a fetch that read `failing == true` and whose `Fetched` was handled in a round after `advance(61)` got `failed_at = T+61`, so `RETRY_AFTER` kept it from being retried within 10 s (an assumption of the test, not a worker fault). `FakeNet` records answered fetches (`answers`: path, failed) at the end of `fetch` and counts the coordinator's clock reads (`clock_reads`, `rounds`); the test waits (`wait_until_all_failed`) until every listed tile was answered failed, no fetch is in the fake network, and two more rounds passed, re-checking `calls` after them. The two waits use `frames_until_tiles`, whose message gives the undrawn tiles, status, calls, answers, clock and clock reads; `frames_until` is unchanged. Third part checked: nothing in flight there (every tile drawn, need `Nothing`), unchanged. Under load: `cargo test --workspace --bin rawstride map_view` 30 times, 30 OK, 0 failed. `check.ps1` all OK; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 0ddb485`, `files 77be8224…`, unchanged during the run |
| 2026-12-17 | Done | Review: the cause and the fix match the code (`Coordinator::run` reads the clock once a round before it handles the answers; the clock is read nowhere else, so `clock_reads` counts rounds). `wait_until_all_failed` waits on every listed tile answered failed, `answers` equal to `calls`, two rounds, and `calls` again; the test's assertions and its third part are unchanged; `frames_until` unchanged; test code only. Theoretical, kept here: an answer recorded in `FakeNet::fetch` but sent to the coordinator only after two rounds (each up to `WAKE`, 1 s) would still be handled after the advance. Reviewer's `check.ps1` all OK (same `files` state 77be8224…, unchanged during the run), no clippy warnings. Leftovers: the item in `known-limits.md`, "Tests that fail now and then", removed; no change log line (tests only); `docs/test-inventory.md` unchanged (no test added or renamed) |
