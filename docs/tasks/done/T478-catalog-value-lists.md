# T478. Catalog search: value lists over the whole catalog, and a box that narrows a long list (ADR 0030 K5j) — Done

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
| 2026-12-08 | Ready for review | `Reader::value_counts` in `query.rs` (test in `query_tests.rs`); unreadable images left out as well as Missing ones, since the filter never matches their values. `CatalogRequest::ValueCounts` also carries the catalog `path` (the worker has no other way to know it). `lib.rs` re-exports `CatalogRequest` and `CatalogAnswer` (owner approved, 2026-12-08). Texts: `filter_text` variants `NoCatalogValues`, `ReadingValues`, `NarrowHint`, `NoMatches` and `values_error_text`. Counts also emptied by Start a New Catalog. Tests: 1 catalog, 4 `rawstride` (1 `catalog_query`, 2 `filter_window`, 1 `main.rs` window test). `check.ps1` all OK, 3824 passed, 136 ignored, 0 failed. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD 43067ca864316ca2b657e95b94becf2bfb3ca74b, files 52bfc427ad75ebd072d9496366afe3076b3234810cfeef9b9bef34811653fa41, unchanged during the run |
| 2026-12-08 | Open | Review: points 1–4 and the tests match the task; the reviewer's `.\tools\check.ps1` all OK (3824 passed, 0 failed, no warnings). Accepted: unreadable images left out (a row on any field but File Name requires `i.unreadable = 0`, so their values could never match); the counts also emptied by Start a New Catalog; `lib.rs` outside the list, approved by the owner (confirmed to the reviewer 2026-12-08). The query's time: 31 s for Keywords on 250,000 synthetic images, nearly all in SQLite's temporary B-trees on disk (3–4 s with `temp_store = MEMORY`); not this task's, taken up at T479. Independent code review (`/code-review`, `reviewing.md` §8 point 3, the owner's yes): five findings. Sent back for two. (1) A stale answer is kept: `record_catalog_values` takes any answer for a field that is `Asked`, so after the lists are emptied and asked again, the older request's answer is kept and the newer one dropped (also after Start a New Catalog: the old catalog's counts). Give each value-count request a number from a `Loupe` counter, carried in `CatalogRequest::ValueCounts` and `CatalogAnswer::ValueCounts` and kept in `Asked`; keep an answer only when its number is the one asked. (2) Requests pile up: a value-count request for a field and path already waiting in `Pending::value_counts` is not queued again; the waiting one takes the new number. Tests: in `main.rs`, an answer with an older number is not kept and the newer one is; in `catalog_query.rs`, two requests for the same field and path sent while a query runs give one answer, with the second number. Not changed, leftovers at Done: the lists are not emptied by the catalog's own reading (Update Catalog, a removed folder), as a catalog tab's hits are not (K-Q56), until a query answer, F5 or the catalog turned off or on; "The catalog is turned off." is shown also when the catalog is on but could not be opened (the task's text); a picked value shows `(0)` while the counts are read or after an error, as in a folder tab. Then `.\tools\check.ps1` again |
| 2026-12-08 | Ready for review | Both points done. (1) `CatalogRequest::ValueCounts` and `CatalogAnswer::ValueCounts` carry a `number` from the `Loupe` counter `catalog_value_number`, kept in `CatalogValueList::Asked(number)`; `record_catalog_values` keeps an answer only when its number is the one asked. (2) `CatalogQueries::send` gives a waiting request for the same field and path the new number instead of queuing another. Tests: `catalog_query.rs` `a_value_count_request_already_waiting_takes_the_newer_number` (two requests for one field and path while a query runs give one answer with the second number; a third for another catalog is answered on its own, and no further request waits); the T478 window test in `main.rs` now checks that an answer with the older number is not kept and the newer one is. `test-inventory.md` updated (rawstride 2176). `check.ps1` all OK, 3825 passed, 136 ignored, 0 failed. Mode: ordinary. PW_TESTDATA: set. Tested state: HEAD 43067ca864316ca2b657e95b94becf2bfb3ca74b, files 3aa6c7b0ed7edfad07d39aa8d2f01301f2a6e9609ad608588b5dd015b7d77a1b, unchanged during the run |
| 2026-12-08 | Done | Second review: both points done (a number per value-count request, kept in `Asked`; a waiting request for the same field and path takes the new number), with their tests. The reviewer's `.\tools\check.ps1`: fmt, personal data, audit, tests, clippy all OK, 3825 passed, 136 ignored, 0 failed, no warnings; Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 43067ca864316ca2b657e95b94becf2bfb3ca74b, files 3aa6c7b0ed7edfad07d39aa8d2f01301f2a6e9609ad608588b5dd015b7d77a1b, unchanged during the run. `lib.rs` outside the list, approved by the owner (`reviewing.md` §8 point 4). The exclusion of unreadable images follows T474's filter rule; no owner decision to record. Leftovers in `known-limits.md`, "The catalog's filter values (ADR 0030 K5)": the kept value lists after a change of the catalog (the task's limit, with Update Catalog and a removed folder), "The catalog is turned off." when it could not be opened, a picked value's `(0)` while the counts are read. The value counts' time goes to T479 (points 3 and 5, added). Next: T479 Open |
