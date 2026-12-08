# T482. Catalog search: a limit on the query's hits, and the total found (ADR 0030 K-Q59) — Done

- **Why:** ADR 0030 K-Q59, decided by the owner 2026-12-08 (§5.5): a catalog tab lists at most
  10,000 hits. T479 measured 5.3 s of 6.2 s in `Reader::query`, which reads every hit's row and
  every hit's values from `image_values`. This task lets the query stop after a number of hits in
  the sort order, reading values only for those, and say how many hits there are in all. T483
  uses it in the shell. First of two: **T482** → T483.
- **Crates:** `rawstride-catalog`, `rawstride` (two callers only). **Files:**
  - `crates/rawstride-catalog/src/query.rs`;
  - `crates/rawstride-catalog/src/query_tests.rs`;
  - `crates/rawstride/src/catalog_query.rs` (`limit: None` in `run_query`'s `Query` only);
  - `crates/rawstride/tests/catalog_tab_measure.rs` (`limit: None` in its `Query` only);
  - `docs/test-inventory.md`.
- **Model:** Opus — more than one crate, and the catalog's SQL.
- **What:**
  1. **`Query`** gets a field `limit: Option<usize>`: `None` lists every hit, as today;
     `Some(n)` lists the first `n` hits in the query's sort order (`order_by` with its
     tie-breakers, which make the order total, so the same `n` hits every time; a hit equal to the
     `n`-th in the primary key but after it is not listed). `n` is turned into SQLite's `i64` with a
     checked conversion; a value too large for it lists every hit, as `None`.
  2. **`Hits`** gets a field `total: u64`: the number of images that meet the filter on a
     connected disk with their file not missing, all of them, also those past the limit. It is
     counted in the statement that already counts `not_connected` and `missing` (one more
     `COUNT(CASE …)`), so no third pass over the images is added. `not_connected` and `missing`
     stay as they are.
  3. **`read_hits`**: with `Some(n)`, the statement that reads the hits' rows orders and limits
     in SQL (the limit bound as a parameter, never formatted into the text), and the statement
     that reads `image_values` reads values only for those `n` hits (for example a common table
     of their ids, ordered and limited the same way), so the values of hits past the limit are not
     read. `order_by` uses `normalized_name`, which today is a column only of the outer `SELECT`
     (a subquery), not of the `hits` table; with `Some(n)` it is computed inside a common table (in
     `hits` or a new one) so both statements can order by it. The parameters are positional:
     the limit's comes after the filter's. With `None` both statements are built with exactly
     today's SQL text.
  4. **The callers** in `rawstride` (`run_query` in `catalog_query.rs` and the test
     `catalog_tab_with_250000_hits`) pass `limit: None`; nothing else in them changes (T483 sets
     the limit). The three existing tests in `query_tests.rs` that build a `Query` get
     `limit: None` in it and nothing else.
- **Tests to add** (`query_tests.rs`; new tests; the existing ones change only as point 4 says):
  - for each `SortBy` in both directions, over the images of the sort test
    (`each_sql_sort_orders_keys_in_both_directions_with_fixed_ties`, built again in the new test):
    the query with `Some(n)` lists exactly the first `n` of the same query with `None`, in the
    same order, with `n` chosen per sort and direction so that it cuts between two images with an
    equal primary key (the cut differs between sorts);
  - over images of its own that have keywords and a text field (for example `full_image`), with
    a limit that leaves some out: the listed hits' values (`Hit::values`; `ImageValues` compares
    with `==`), stars, label and turn are equal to those of the same images in the query with
    `None` (`Hit` has no `PartialEq`: compare field by field);
  - `total` equals the number of hits with `None`, with `Some(1)` and with `Some(0)` (which lists
    nothing), over at least three hits on a connected disk, plus an image on a disk not connected
    and a missing file; `not_connected` and `missing` are the same as with `None`;
  - a limit above the number of hits lists the same as `None`.
- **Not in this task:** the shell's limit, the status line's text and the measurement (T483);
  page-by-page fetching (not chosen, K-Q59); `Reader::value_counts`.
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added |
| 2026-12-08 | Blocked | Cold read: every `Query { .. }` is in a listed file and `Hits` is built only in `query.rs`. Added: `normalized_name` exists only in the outer `SELECT`, so a limited table of ids computes it in a common table; the limit's parameter comes after the filter's and is converted with a check; "ties included" said as the tie-breakers; with `None` today's SQL text exactly; the sort test's images have no keywords, so the values test uses images of its own (`full_image`); the cut chosen per sort and direction; the omitted-counts test's single hit too few for `total`, so the test has at least three hits of its own |
| 2026-12-08 | Open | Chain review (T482–T483, one fresh agent, the owner's yes): the workspace builds after T482 alone once the three existing `Query` literals in `query_tests.rs` get `limit: None` (added to point 4); the count and the hits come from one transaction with the same conditions, so without a limit the hits equal `total`. Changed in T483: `listed` and `found` defined so a disk losing its letter after the query does not contradict the "not shown" part; the known limits widened (a running search, the Rating sort). Set Open with the owner's yes |
| 2026-12-08 | Ready for review | Added a bound SQL hit limit and the full count of connected, present matches. Both limited statements use the same sort keys. The four new tests passed, including sort ties, hit values, counts, and limits above the result count. All five checks OK. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state at start:` `Tested state: HEAD 12ea32971e3b69ccff0ed8712c2979c7c6405f0a`, `Tested state: files f0e9203be2a1b35f29c27c2042babea706c02e507cd7c0d46ec29b0210efc471`. `Tested state at end:` `Tested state: HEAD 12ea32971e3b69ccff0ed8712c2979c7c6405f0a`, `Tested state: files f0e9203be2a1b35f29c27c2042babea706c02e507cd7c0d46ec29b0210efc471`. `Tested state: unchanged during the run`. |
| 2026-12-08 | Ready for review | Review: only the listed files; with `None` both statements' SQL text is byte-identical to before; the limit is bound last in both limited statements, which share one `ORDER BY … LIMIT ?`; `total`'s condition equals the hits' (`missing` is NOT NULL, 0 or 1); every cut in the sort test falls inside a tie of the primary key (all ten checked). `.\tools\check.ps1` run by the reviewer: all five OK, no hidden warnings, same `files` state as the agent's run. Extra code review (two crates; one fresh agent, the owner's yes): no bugs; noted that with a limit the sort runs twice (once per statement), which affects time only |
| 2026-12-08 | Done | Approved. Leftover: the doubled sort's cost is measured by T483's measurement (its "What"), not a separate item. No change log line (nothing a user sees until T483). T483 set Open |
