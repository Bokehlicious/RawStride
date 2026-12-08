# T478. Catalog search: value lists over the whole catalog, and a box that narrows a long list (ADR 0030 K5j) — Open

- **Why:** ADR 0030 §3.6 and K-Q60 (decided by the owner 2026-12-07, §5.5): in a catalog tab,
  the "is one of" lists of "Filter…" (camera, lens, keywords, city, country) count over the whole
  catalog, Missing images left out, so spelling variants stand out and nothing waits for reads;
  values that differ only in case count as one (S4-Q6). A list of more than 30 values gets a box
  that narrows it, in both kinds of tab, since the window is the same. Tenth of eleven tasks:
  T471 → … → T477 → T481 → **T478** → T479.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:**
  - `crates/rawstride-catalog/src/query.rs` (`Reader::value_counts`; or `reader.rs`, name it in
    the log);
  - the catalog test file T474 used;
  - `crates/rawstride/src/catalog_query.rs` (a second kind of request);
  - `crates/rawstride/src/filter_window.rs` (the narrowing);
  - `crates/rawstride/src/filter_text.rs` (the box's hint);
  - `crates/rawstride/src/main.rs` (the filter window's value list);
  - `docs/glossary.md`;
  - `docs/test-inventory.md`.
- **Model:** Opus — two crates, and the counts come from a thread into a window drawn every
  frame.
- **What:**
  1. **The counts** (`rawstride-catalog`): `Reader::value_counts(&self, field:
     rawstride_core::filter::Field) -> Result<Vec<(String, u64)>, CatalogError>` for a field with
     `has_value_list()` (any other field gives an empty list): over `image_values` of T472, images
     marked Missing left out, images on disks not connected included (K-Q60 says the whole
     catalog); one entry per `normalized` value, counting each image once (an image with two
     spellings of a value counts once for the value, and once for each spelling below); the
     spelling shown is the one the most images have, ties by byte order (`COLLATE BINARY`); the
     entries in the order of `normalized`, as a folder tab's list (`TabValues::value_counts`
     orders by the normalised key). A folder tab shows the first spelling in its files' order;
     the catalog has no such order, so the two kinds of tab may show a value in different case.
     That is intended; the folder tab is not changed.
  2. **The request** (`catalog_query.rs`): a second kind of request on T476's thread,
     `ValueCounts { field }`, answered with the field and `Result<Vec<(String, u64)>,
     CatalogError>`. `send` takes a `CatalogRequest { Query(QueryRequest), ValueCounts { field }
     }` and `try_recv` gives a `CatalogAnswer { Query(QueryAnswer), ValueCounts { field, result }
     }`; T480's `main.rs` match on the answer and its `send` calls are changed to them (the
     tests of T476 too). A value-count request is never replaced by another: each field's
     request is run once, in the order sent (at most the five fields with a list); a waiting
     query is run before them.
  3. **The window** (`main.rs`): the counts are kept for the whole catalog, not per tab, in a
     `Loupe` field: per field none, asked, the counts, or an error. They are emptied whenever a
     catalog tab gets a query answer or F5 runs, and when the catalog is turned off or on. In
     `draw_filter_window`, before the rows are drawn, each draft row of the active catalog tab
     with "is one of" on a field with a value list whose counts are none sends one request and
     marks the field asked. `draw_filter_operand` gets the counts to show as a parameter (it holds
     only `&Tab` today). In a catalog tab the list shows the catalog's counts, converted to
     `usize` without a panic path (a count above `usize::MAX` shown as `usize::MAX`); while asked,
     `Reading the values…`, with a repaint asked for every 100 ms until the answer; on an error,
     `The values could not be read: {error}`; with no entries, `No values in the catalog.`; while
     the catalog is not `Open`, `The catalog is turned off.` (T476's text) and no request. In a
     catalog tab no `value_list_progress_text` is shown: its known entries (T475) start no
     reads per image, which a test checks. A folder tab's lists do not change, except for point 4.
  4. **The narrowing box** (`filter_window.rs`, `main.rs`, both kinds of tab): when a row's list
     has more than 30 entries, a one-line text box above it, hint `Narrow the list`
     (`filter_text.rs`); the list then shows only the entries whose value contains the box's text
     compared as the filter compares (`normalized`), plus every picked entry whatever the text;
     when nothing but the picked entries is left, under them the text `No values match.`. The
     text is kept in the `DraftRow` (`narrow_mut()`), not in the filter; `set_field` clears it (it
     rebuilds the row) and `set_kind` clears it when the kind changes. The box shows when the
     list without narrowing has more than 30 entries; with 30 or fewer there is no box and a text
     left in the row narrows nothing. A new plain function in `filter_window.rs`,
     `narrow_entries(entries: Vec<(String, usize, bool)>, text: &str) -> Vec<(String, usize,
     bool)>`, applied to `list_entries`' result, which stays as it is.
- **Tests to add:**
  - `Reader::value_counts`: `Fiskgjuse` in two images and `fiskgjuse` in one count as one value of
    3, shown `Fiskgjuse`; a keyword twice in one image counts once; a Missing image's values are
    not counted; an image on a disk not connected is; a field without a value list gives nothing.
  - `catalog_query.rs`: `ValueCounts` requests for two fields sent at once are both answered,
    each with its field.
  - `filter_window.rs`: `narrow_entries` with `gjus` leaves the matching entries and every
    picked one; the text is cleared by a field change and by a kind change, not by setting the
    same kind.
  - `main.rs` (`#[cfg(windows)]`, the catalog `Loupe` of T480's tests): "Filter…" in a catalog tab
    with a Keywords and a City "is one of" row shows the catalog's counts for both after the
    answers, also a keyword of an image that is not among the tab's hits; no IPTC read per image
    is sent; a query answer empties the kept counts and they are asked again.
- **Not in this task:** value columns (K-Q61, `backlog.md`); the K-Q6 report of keywords that
  break the lower-case rule (K7). A limit for `known-limits.md` at Done: the kept counts are not
  emptied by RawStride's own keyword or text writes, so they show the old counts until the next
  query answer, F5 or the catalog turned off and on.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. Every text from `filter_text.rs`; terms in `docs/glossary.md`
  (`docs/tasks/README.md` rule 13). `docs/tasks/README.md` rules 1–13. A test that seems wrong:
  stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T481 (formerly T477, before the split) |
| 2026-12-07 | Blocked | Cold read: the counts are kept per catalog in a `Loupe` field, not per tab (no change of `catalog_tab.rs`), emptied at a query answer, F5 and the catalog turned off or on; requests sent from `draw_filter_window` (the operand function holds only `&Tab`), one per field and never replaced (two lists at once would otherwise wait for ever); texts for waiting, an error, no values and the catalog off; a repaint while waiting; the `u64` counts converted; the spelling difference between the tab kinds stated as intended; the narrowing as `narrow_entries` after `list_entries`, its box only above 30 entries, a no-match text, cleared by `set_kind` too |
| 2026-12-08 | Open | T481 done |
