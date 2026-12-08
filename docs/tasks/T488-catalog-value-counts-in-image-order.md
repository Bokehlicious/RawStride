# T488. Catalog search: the value lists of "Filter…" read in image order (ADR 0030 K-Q60) — Open

- **Why:** ADR 0030 §5.5: a value list of "Filter…" over the catalog takes at most 1 s on 250,000
  images. T484 counts in Rust from the rows in the order of the index `image_values_field
  (field, normalized)`, with no temporary B-tree, but still measured 14.0 s for Keywords and
  1.05 s for Camera: each row costs two lookups at scattered places, one in `images` (missing or
  unreadable) and one in `image_values` for `text`, which the index does not hold. Reading the
  images in id order and each image's values by its primary key `(image_id, field, position)`
  reads both tables nearly in sequence; the order of the list is then made in Rust from about
  1,000 entries.
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/query.rs` (`read_value_counts`, `finish_value_count`,
    `VALUE_COUNT_ROWS`);
  - `crates/rawstride-catalog/src/query_tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Sonnet — one crate, three files, functions and tests named, no design choice left.
- **What:**
  1. **`VALUE_COUNT_ROWS`** reads `image_id`, `normalized` and `text` of the field's rows of images
     neither missing nor unreadable with `images` as the outer loop in id order and `image_values`
     looked up by its primary key: `FROM images AS i CROSS JOIN image_values AS iv ON iv.image_id
     = i.id AND iv.field = ?1 WHERE i.missing = 0 AND i.unreadable = 0 ORDER BY i.id`. Check with
     `EXPLAIN QUERY PLAN` that the plan is `SCAN i` and `SEARCH iv USING PRIMARY KEY (image_id=?
     AND field=?)`, with no `USE TEMP B-TREE`, and paste the plan into the log. The comment above
     `VALUE_COUNT_ROWS` is rewritten to say why this order is used.
  2. **`read_value_counts`** gives exactly what it gives today (the doc comment of
     `Reader::value_counts`, unchanged) and counts in Rust: a map keyed by the normalised value
     holds its count of distinct images and, per spelling, its count of distinct images (rows come
     image by image, so a last-image check per value and per spelling does it). At the end the
     spelling with most images is picked (ties by byte order, as `finish_value_count` does now)
     and the entries are sorted by the normalised value in byte order (`str`'s `Ord`, the same as
     SQL's `COLLATE BINARY`). No new SQL function, no change of the schema, no `PRAGMA`.
  3. **The conversion error** of a column that is not text names the type actually found
     (`ValueRef::data_type()`), not `Type::Text` (T484's code review).
  4. **Run the measurement** once by hand (`docs/TESTING.md` §5) and paste the printed lines into
     the log row: `cargo test --workspace --release -- --ignored --nocapture
     catalog_tab_with_250000_hits`, with what `docs/TESTING.md` §4.6 asks of a measurement. In the
     log, say in so many words whether each value-count median is within 1 s. If one is over,
     report the numbers and change nothing more (the owner chooses).
- **Tests to add** (`query_tests.rs`): T484's four value-count tests and
  `value_counts_cover_the_whole_catalog_and_merge_spellings_per_image` stay unchanged and must pass.
  `value_counts_use_the_field_index_without_a_temporary_sort` is renamed
  `value_counts_read_images_in_id_order_without_a_temporary_sort` and rewritten for the new plan:
  the first line is exactly `SCAN i`, the second starts with `SEARCH iv USING PRIMARY KEY`, and no
  line contains `USE TEMP B-TREE`. It is checked twice: on a fresh catalog, and after `ANALYZE` on
  a catalog of a few images with values in two fields, so that statistics do not change the plan.
  The reader opens read-only, so `ANALYZE` runs on a connection of the test's own
  (`rusqlite::Connection::open` on the catalog file, after `TestDir::write` has closed the writer),
  which is closed before a `Reader` is opened again. No `println!`. Add: values whose images come
  in the opposite order of their normalised values (image 1 has `zebra`, image 2 has `apple`: the
  list is still `apple`, `zebra`), and one value spread over images that are not next to each other
  by id with a missing image between them (`Change::SetMissing` as the existing test does; counted
  once per image that is not missing).
- **Not in this task:** a covering index or any other schema change; keeping counts in the catalog
  as images are written; the shell's value lists and the query thread (`catalog_query.rs`); the
  measurement's code (`catalog_tab_measure.rs` is not changed).
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK, the measurement of point 4 is in the log, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added after T484's measurement (14.0 s and 1.05 s, over 1 s): the owner chose to try reading in image order; waits for T484 and its cold read |
| 2026-12-08 | Blocked | Cold read: the reader opens read-only, so `ANALYZE` runs on the test's own connection; the plan lines given exactly (`SCAN i`, `SEARCH iv USING PRIMARY KEY`); the plan test renamed; the comment above `VALUE_COUNT_ROWS` rewritten; a missing image made with `Change::SetMissing`. Sonnet kept |
| 2026-12-08 | Open | T484 done; opened in its Done commit |
