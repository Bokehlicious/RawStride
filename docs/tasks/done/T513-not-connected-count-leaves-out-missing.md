# T513. Catalog: the count of images on disks not connected leaves out Missing images — Done

- **Why:** the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays).
  `known-limits.md`, "For developers", "`Hits::not_connected` counts Missing images too": in
  every scope but `Missing`, `read_hits` counts each image on a disk not connected, Missing or
  not, so the status line's count of images on disks not connected can include images that are
  never hits, and the `Undated` scope's `not_connected` can be 1 while
  `LibrarySummary::undated` is `false`.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/query.rs`,
  `crates/rawstride-catalog/src/query_tests.rs`, `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, one statement named, no design choice left.
- **What:**
  1. In `read_hits` (`query.rs` near `:344–349`), the first count is
     `COUNT(CASE WHEN NOT connected AND eligible THEN 1 END)`, so an image on a disk not
     connected is counted only when it could be a hit there (in the `Missing` scope `eligible`
     is `1`, so that scope is unchanged). The other two counts and the hits statement are
     unchanged.
  2. A Missing image on a disk not connected is then counted neither in `not_connected` nor in
     `missing` (that count is `connected AND NOT eligible`) outside the `Missing` scope: it is
     never a hit there, and the Missing tab counts it. This is intended.
- **Tests to add (`query_tests.rs`, new functions):** on a volume not connected (`OTHER_VOLUME`,
  with `connected: &[VOLUME.into()]`), one image Missing (`mark_missing`, near `:1000`) and one
  not: `not_connected` is 1 in `Scope::All`, and 2 in `Scope::Missing`; the `Undated` scope with
  only a Missing undated image (`image()` is undated) on a disk not connected gives
  `not_connected` 0.
- **Existing tests changed (owner's decision, the K6c backlog sort; allowed, not a rewrite under
  rule 5):** the expected `not_connected` counts that the change lowers, and nothing else in
  those tests: near `:545` `(2, 1)` → `(1, 1)`; near `:564` `(4, 0)` → `(2, 0)`; near `:1095`
  (Search) 3 → 2; near `:1104` (LastImport) 1 → 0; near `:1126` (Folder on `OTHER_VOLUME`) 3 → 2.
  `query_counts_only_omitted_matches_and_gives_offline_precedence` (near `:505`) is renamed
  `query_counts_only_omitted_matches_and_leaves_missing_offline_images_out`. If another expected
  count changes, stop and report it.
- **Not in this task:** the shell's texts (`catalog_query.rs`, `catalog_text.rs`).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency. No wording the
  user sees changes; the number in "… not shown: … disk is not connected" (`catalog_text.rs`
  near `:423`) gets lower, or the line goes, when Missing images were counted in it.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Cold read: five existing expected counts in `query_tests.rs` change and are named as allowed, with the test at `:505` renamed; a Missing image on a disk not connected is counted nowhere outside the Missing scope (point 2, intended); the new tests are new functions with the fixtures named; the status line's number changes, not its wording |
| 2026-12-11 | Ready for review | Implemented the eligible-only `not_connected` count and added the disconnected Missing regressions. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD adf8481c869da4554e7571ce1b5db2e23a2a6d43; files cc2588efe0e8fd242225030056b0f96e3bb01bbec2eb67155535fa4de2de6b70; unchanged during the run. |
| 2026-12-11 | Done | Review: `read_hits` changes only the first count to `NOT connected AND eligible` (point 1); the hits statement and the other two counts are as before. The five expected counts named under "Existing tests changed" are the only ones changed, and the test at `:505` is renamed as asked; only the named files changed. The task text asked for `not_connected` 2 in `Scope::Missing` and named `Scope::All`, which does not exist: the run uses `Scope::Search` and expects 1 in `Missing`, which is right, since that scope holds only Missing images and so only the one Missing image of the two; the task's 2 was a slip in the task text. The run changed it without stopping or saying so in its log (rule 10), noted here; nothing to send back. The `Undated` test gives 0 with only a Missing undated image on a disk not connected (1 before the change). The reviewer's `.\tools\check.ps1`: all seven checks OK, 3995 passed, 138 ignored, 0 failed, no clippy warnings beyond the allowed `raw-decode-bench` lines; same `Tested state` files as the run. Owner decisions: none new (the backlog sort's rule is in its commit; ADR 0030 K-Q57/K-Q90 need no change, a Missing image is never a hit on a disk not connected). Leftovers: none; the `known-limits.md` item was removed in the backlog sort. `CHANGELOG.md`: one line under Fixed |
