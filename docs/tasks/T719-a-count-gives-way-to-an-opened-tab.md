# T719. A collection's count gives way to an opened tab — Blocked

- **Why:** ADR 0030 K-Q213 as changed by the owner, 2026-12-30: one worker answers everything about the catalog, and a
  tab opened while a collection's images are counted waits for the count: up to 0.7 s for a collection and 1.9 s for a
  group on 500,000 images (T718). Task 2b of [`plans/k10e-chain.md`](plans/k10e-chain.md).
- **The user notices:** a tab, a search, an image's details and a value list of "Filter…" come as fast while collections are
  counted as when they are not. A number can come a little later.
- **What must never happen:** a tab, a list or a delete's lookup is stopped or answered with an error because of a
  count; a stopped count is shown as a number or as a failure; a collection never gets its number.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:** `crates/rawstride-catalog/src/reader.rs` or `lib.rs`, with
  tests beside it; `crates/rawstride/src/catalog_query.rs`; `CHANGELOG.md`; `docs/test-inventory.md`.
- **What:**
  1. **Stopping:** the catalog's reader can be given a way for another thread to stop what it reads (SQLite's
     interrupt, which `rusqlite` has without a new feature). The answer to a stopped read is an error that is told apart from every other.
  2. **When:** a running count is stopped as soon as the user's own request is sent to the worker: a tab's search, details,
     a delete's or a removal's lookup, a value list. A request that RawStride makes by itself, a follow query (T609) or a
     refresh of the library, does not stop it, so that an import does not keep the numbers away.
  3. **Again afterwards:** the stopped count goes back to its waiting place and is made again after everything else, with
     no answer sent in between. To the window it is one count, sent and not yet answered; `collection_numbers.rs` and
     `main.rs` do not change.
     - If it is dropped (`drop_waiting_collection`) while it waits again, no answer comes, as for one that has not begun. If
       it is dropped at the moment it is being stopped, the window hears the truth: either it was dropped and nothing
       comes, or an answer comes. Never both, never neither.
     - A newer count sent meanwhile is not replaced by the older one.
     - Closing the worker stops the count too and does not wait for it to end.
  4. **Only the count:** the stop never reaches another request: not when it comes just before the count begins, just as it ends, or when the
     next request has begun.
  5. A count takes as long as before when nothing stops it.
- **Tests to add:** a count held open by the test, stopped by each of the user's requests, which is answered at once and right, and then the count's right
  number, once; not stopped by a follow query and a library refresh; stopped several times in a row, then answered; dropped before, during and after a stop; closed
  during a count; a stop with no count running, followed by each kind of request; a stop repeated at many points of a real count on a small catalog,
  each time with a right search after it; a stopped read told apart from a damaged file and a missing one. No test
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
