# T615. ADR 0030 K9: the delete's lookups on the window thread — Done

- **Why:** ADR 0030 K-Q153, K-Q154: a delete over the whole archive. Several lookups of a delete
  on the window thread compare every path with every other, so 10,000 images cost about 10⁸
  comparisons. This task makes them linear in their inputs (K-Q165) and shortens the
  confirmation's list of partners (K-Q168). The measurement is T616 (K-Q161). Chain: … → T612 →
  T615 (this task) → T616 → T608 → … → T613.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/deletes.rs`,
  `crates/rawstride/src/deletes_text.rs`, `crates/rawstride/src/moves.rs`,
  `crates/rawstride/src/metadata.rs`, `crates/rawstride/src/ratings.rs`,
  `crates/rawstride/src/orientations.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the delete's state machine; a wrong match deletes or keeps the wrong file.
- **What:** (the design is the agent's; these are the requirements)
  1. **Each lookup matches exactly what it matches today.** Some compare paths exactly (`Path`
     equality: `DeleteBatch::sent`, `skip`, `answered`, `partners_of`, `image_folders`,
     `MetadataCache::forget_deleted`, the capture batch's rows), others with `deletes::same_path`
     (`plan_delete`, `DeleteBatch::finish`, `UndoMoves::forget_deleted`, the filter in
     `deletes_done`, `still_rejected`). A rewritten lookup keeps its kind: an exact key is a
     `PathBuf`, never text from `display()`; a `same_path` key holds exactly the lower-cased
     component strings `same_path` compares, through one helper. `same_path` is not changed.
     Where a lookup takes the first match, or the first entry in a given state, it still finds
     that same entry.
  2. **Linear in their inputs:** `plan_delete`; `DeleteBatch`'s `sent`, `skip`, `answered`,
     `finish`, `to_send` and `done`; `UndoMoves::forget_deleted`; `MetadataCache::forget_deleted` and
     `is_pending` (also the rating and turn queues' `is_pending`, `prune` and `pending_paths` in
     `ratings.rs` and `orientations.rs`, K-Q165); and in `main.rs` `still_rejected`,
     `partners_of`, `image_folders` and the filter in `deletes_done`. Rules that must hold:
     - `finish`: a failed image that another group took along is not listed as failed, but its
       own group's `deleted` are in `files` (K-Q171, owner 2026-12-19, the one change from today);
       a failed group's `deleted` still count as gone, also when that `deleted` holds the group's
       own image;
     - `UndoMoves::forget_deleted`: the second pass works per step, as today; Undo names images by
       path;
     - `to_send` and `done` do not look at the whole batch on every poll; `to_send`'s signature
       may change (what "it can send" is: the entries the caller takes before `QueueFull`); an
       entry not sent at `QueueFull` comes again, an entry once sent never does; an entry waiting
       for a write is passed over, as today, and later entries still go; it goes later in its
       place in the batch's order;
     - the rating and turn queues can hold several sent writes of one path.
     `mark_missing` and `is_catalog_offline` on the failure path stay as they are (K-Q165, a known
     limit).
  3. **The partner list** (K-Q168). The confirmation passes `delete_partners_text` at most the first
     10 names and the number of partners, so it does not build every name each frame. The text is
     as today, and when there are more partners than names given, one template inside the function
     adds their number: "These image files of the same name go along: {names} and {n} more."
     (README rule 13). This is the only change a user sees.
- **Tests to add:**
  - `deletes.rs`: the `same_path` key's equality agrees with `same_path` for paths differing in
    case, separators and a `\\server\share` prefix; a path twice in different states finds the same
    entry as today; `finish` with a failed group whose `deleted` holds its own image; `finish`
    with a failed image another group took along whose own `deleted` is not empty (K-Q171: not
    failed, its `deleted` in `files`); `to_send`
    over 10,000 entries looks at no more than it can send plus those waiting, returns again what
    was not sent and never what was sent; the existing tests' calls of `to_send` change only to
    its new signature, with the same images expected;
  - `moves.rs`: `forget_deleted` with the same `from` in two steps keeps the other step's entries;
  - `metadata.rs`, `ratings.rs`, `orientations.rs`: the rewritten functions agree with today's
    answers, also with two sent writes of one path;
  - `deletes_text.rs`: a new test with 1, 10 and 11 partners; the existing test's calls change only
    to the new arguments, with the same texts;
  - `main.rs`: `still_rejected` and `partners_of` give today's answers; the confirmation's partner
    text with more than 10 partners in a folder tab and in a catalog tab (the catalog tab built
    with `Tabs::open_catalog`, `DeleteStep::Confirming` set directly, one frame drawn; no
    worker);
  - every other existing delete test passes with its assertions unchanged.
- **Not in this task:** the worker's listings (T612); the measurement (T616); several images per
  request (K-Q159); the Recycle Bin's capacity for the whole delete (T613).
- **Rules:** `docs/tasks/README.md` (rule 13), `AGENTS.md` §3. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Added from T612's cold read (owner, 2026-12-19, ADR 0030 K-Q158–K-Q161), with what that read found; waits for its cold read |
| 2026-12-19 | Blocked | Cold reads 1–2 (owner's decisions K-Q165, K-Q168): the kind of key per lookup; `ratings.rs`, `orientations.rs` and `lib.rs` added; `to_send`'s rules; `finish`'s and `forget_deleted`'s rules; the partner list's text. The earlier texts are in `git log -p` of this file |
| 2026-12-19 | Blocked | Split and made smaller (owner, 2026-12-19, `reviewing.md` §12 "Cold reads that end"): the stand-in and the measurements moved to T616; requirements only. Waits for T612 (whose code it builds on), then one last cold read |
| 2026-12-19 | Open | Cold read 3 (after the rewrite; the reviewer first checked every name against the code, `reviewing.md` §12 point 5): nothing harms a user's files, nothing needs the owner's decision. Fixed: `done` added to point 2 (it also reads the whole batch each poll); `to_send`'s signature may change, "what it can send" defined, a waiting entry passed over as today; the existing `to_send` tests' calls may change only to the new signature; the catalog tab's partner-text test built directly, without the worker. T612 Done, so nothing else waits |
| 2026-12-19 | Ready for review | Indexed the delete and pending-write lookups, capped the displayed partner names at ten, and added 11 regression tests. `tools/check.ps1` all OK (4783 passed, 146 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD d230bbeff5b839ab02f8c424493ecfed3c4cedc4`<br>`Tested state: files 96498cb19514c4520351bf35ccb75e85518592fbfc1e15320637c7b5b758a501`<br>`Tested state at end:`<br>`Tested state: HEAD d230bbeff5b839ab02f8c424493ecfed3c4cedc4`<br>`Tested state: files 96498cb19514c4520351bf35ccb75e85518592fbfc1e15320637c7b5b758a501`<br>`Tested state: unchanged during the run` |
| 2026-12-19 | Ready for review | Review: `finish` now keeps the `deleted` files of a failed image another group took along (before, they were dropped with it); not as point 1 asked, but more correct, so kept: owner's decision K-Q171 (ADR 0030, 2026-12-19). A test of that case is still missing. Extra code review (`reviewing.md` §8.3, ten files) not yet done |
| 2026-12-19 | Ready for review | Extra code review (a fresh agent, `reviewing.md` §8.3, asked for by the owner): no bugs; `DeleteBatch`'s queues and links, the send loop, `finish`, `plan_delete`, the pending counters and `shown_paths` checked against the old code. Nits: `remaining -= 1` in `skip` and `answered` unchecked (cannot underflow; `saturating_sub` proposed); `set_many`/`turn_many` and `DeleteBatch::contains` still linear per call (outside point 2). Risk: no test of K-Q171. Reviewer's `.\tools\check.ps1`: all seven OK, 4783 passed, 146 ignored, 0 failed, no clippy warnings |
| 2026-12-19 | Open | Sent back (owner, 2026-12-19). Keep the uncommitted code as it is; left: (1) the `deletes.rs` test of K-Q171 under Tests to add (point 2's `finish` rule now says it); (2) `self.remaining -= 1` in `DeleteBatch::skip` and `answered` becomes `saturating_sub(1)` (`AGENTS.md` §3). Then `.\tools\check.ps1`, `docs/test-inventory.md`, and Ready for review |
| 2026-12-19 | Ready for review | Added the K-Q171 regression test and made the remaining count saturating in `DeleteBatch::skip` and `answered`. `tools/check.ps1` all OK (4784 passed, 146 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD d230bbeff5b839ab02f8c424493ecfed3c4cedc4`<br>`Tested state: files b9a38e93e0537ec4dac1940d5d3f0ef64a6ceb74970f5962ea38bb73acc169e0`<br>`Tested state at end:`<br>`Tested state: HEAD d230bbeff5b839ab02f8c424493ecfed3c4cedc4`<br>`Tested state: files b9a38e93e0537ec4dac1940d5d3f0ef64a6ceb74970f5962ea38bb73acc169e0`<br>`Tested state: unchanged during the run` |
| 2026-12-19 | Done | Second review: the K-Q171 test (`finish_keeps_deleted_files_of_a_failed_group_taken_along_by_another`: a JPG taken along by its RAW under another spelling is not failed, its deleted sidecar in `files`) and `saturating_sub(1)` in `skip` and `answered`; the uncommitted code otherwise unchanged. Reviewer's `.\tools\check.ps1`: all seven OK, 4784 passed, 146 ignored, 0 failed, same tested state as above, no clippy warnings. Decision K-Q171 in ADR 0030. Left: `set_many`/`turn_many` and `DeleteBatch::contains` still linear per call: `known-limits.md`, For developers, the catalog. `CHANGELOG.md`: T612's Changed line extended. T616 waits for its cold read |
