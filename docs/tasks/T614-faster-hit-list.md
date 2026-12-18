# T614. ADR 0030 K9: the hit list within 1.5 s on 500,000 images — Open

- **Why:** T602 measured `Reader::hit_list` on 500,000 made-up images (median / slowest of five):
  Search by capture time descending 1.605 / 1.638 s, by name 1.783 / 1.966 s, the search text `a`
  2.500 / 2.531 s, one whole volume 0.725 / 0.727 s. A catalog tab must open in at most 2 s
  (K-Q126), and the list alone took more. The owner decided (2026-12-18, ADR 0030 §5.8) that the
  hit list gets at most 1.5 s of the 2 s, so the tab keeps 0.5 s. This task makes the hit list
  fast enough before T608 measures the whole tab. Chain: T602 → T603 → … → T607 → T612 → T614
  (this task; it may run beside T603–T612, since it changes only `rawstride-catalog`) → T608 → T609
  → T610 → T611 → T613.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/query.rs`,
  `crates/rawstride-catalog/src/query_tests.rs`, `crates/rawstride-catalog/tests/measure.rs`,
  `crates/rawstride-catalog/src/schema.rs` (only point 4's reader settings, if used),
  `docs/test-inventory.md`.
- **Model:** Opus — the SQL of a query over 500,000 rows within a time limit the owner decided,
  with the results unchanged.
- **What:** (find functions by name; line numbers move)
  1. **Find where the time goes first, then change.** On the measurement's catalog (T602's
     `hit_list_with_500000_images`) and with `EXPLAIN QUERY PLAN`, find what each part of
     `hit_list` costs: the counts statement, the hits statement (with and without the
     `normalized_name` subquery; for the search text `a`, which is shorter than three characters and
     so searched with `instr` by `reader.rs`' `search_condition`, not with `MATCH`), reading the
     rows into `HitList`, and the links statement. Timing added to the code for this is temporary
     and taken out before the report; the figures and the plans go in the log row.
  2. **Make every `hit_list` the measurement runs take at most 1.5 s as the median of five**
     (Search by capture time descending, by name ascending, the search text `a`, one whole volume).
     The figures before and after are measured on the same machine in the same sitting, since
     capture time descending is only 7 % over. Change how `rawstride-catalog` reads the list: the
     statements, how many times the filter and the search are evaluated (for example the counts
     taken from the same pass as the hits), the sort keys (for example the tie keys not built where
     they are not needed), and how the rows are read. Allowed and not:
     - `hit_list`, `hit_list_with_offline` and `hit_details` keep their signatures and give the
       same results: the same hits in the same order, the same counts, flags, positions and links;
     - **the order stays SQL's**, by `order_by`; the hits are not sorted again in Rust;
     - every statement runs inside the existing transaction, so the list is one snapshot;
     - a `TEMP` table or temporary view inside that transaction is allowed if it works on the
       reader's read-only connection; it is no schema change;
     - `HitList::heap_bytes()` of the first list is at most T602's 34,235,085 bytes.
  3. **`Reader::query` and `query_with_offline`** give the same results as before. They may use
     the same improvement where it is shared (`HitsSql`), but are not changed for their own sake.
  4. **No schema change, no new index and no new dependency.** The reader's connection settings in
     `schema.rs` (`temp_store`, `cache_size`) may change only if point 1 shows the sort spilling to
     disk, with the figures with and without it and the memory it costs in the log; they apply to
     every reader connection, so say which other readers that touches. If only an index or a
     schema change reaches 1.5 s, stop and report the figures with and without it: that is the
     owner's choice. Likewise if a query cannot reach 1.5 s at all: report the best figures and
     what takes the time; do not cut what the list holds.
  5. **The measurement:** `hit_list_with_500000_images` stays as T602 made it (each `hit_list` and
     `hit_details` as the median and the slowest of five, `heap_bytes()`, "within"/"over" 1.5 s).
     Nothing is asserted. Run it by hand as T602 says, before and after, and put both sets of lines,
     the parts of point 1, the CPU, the memory and Windows' version in the log row
     (`docs/TESTING.md` §4.6).
- **Tests to add:** in `query_tests.rs`, T602's tests unchanged and passing, and `query`'s own
  tests of the order and the counts unchanged and passing (a change in the shared `HitsSql` that
  broke both `query` and `hit_list` alike would pass the comparison, but not those). A new test
  comparing `hit_list` with `query` as T602's does, for the cases T602's does not hold: a search
  word of three or more characters (`MATCH`), two words, a search word only an unreadable image's
  file name holds, an empty `connected`, and a group of hits with the same capture time and folder
  but different names. For each statement whose SQL changes, an `EXPLAIN QUERY PLAN` test of the
  shape the change relies on, named in the log (for example the capture index used for the sort
  with a temporary B-tree only for the right part of the `ORDER BY`), as
  `hit_details_use_the_unique_indexes_without_a_scan` does.
- **Not in this task:** any change in the shell (`rawstride`); the tab's own time and memory
  (T608); `query`'s speed for its own sake; links, Missing, unreadable and offline images in the
  measurement (the made-up images have none; the tests cover them).
- **Rules:** `docs/tasks/README.md`, `AGENTS.md` §3. No new dependencies; no schema change.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement (before and after, and the parts)
  is in the log, and `git diff --stat` shows only the files above and this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-18 | Blocked | Added after T602's review (the hit list over 1.5 s; owner, 2026-12-18); placed before T608. Its public interface is T602's unchanged, so the chain review's answers (T602–T613) still hold |
| 2026-12-18 | Open | Cold read: the search text `a` searched with `instr`, not `MATCH`, named; the parts measured temporarily, not printed for good (`measure.rs` cannot reach the private functions); before and after in one sitting; the heap limit T602's figure, no tolerance; the order stays SQL's, no sort in Rust; a `TEMP` table allowed inside the transaction; `schema.rs`' reader settings allowed only on a measured spill; the impossible plan examples (no temporary B-tree with the tie keys, the full-text table searched once) replaced; a new comparison test for `MATCH`, two words, an unreadable image's name, an empty `connected` and ties; `query`'s own order tests named as the guard for shared changes |
