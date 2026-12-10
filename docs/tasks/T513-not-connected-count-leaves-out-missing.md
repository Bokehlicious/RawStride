# T513. Catalog: the count of images on disks not connected leaves out Missing images — Open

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
