# T491. "The catalog is turned off." cleared when the catalog opens (ADR 0030 K5) — Done

- **Why:** the owner's hand check of K5 (2026-12-08, point E14): the catalog turned off, F5 in a
  catalog tab, the catalog turned on again in Settings, then a filter in the catalog tab: the hits
  came, but the status line still said "The catalog is turned off.". The text is put in
  `self.message` by `catalog_unavailable_message` (`main.rs`, from `send_catalog_queries`), and
  nothing removes it when the catalog opens again or when a later query answers; it stays until
  another message replaces it. The catalog tabs also keep the hits they had when the catalog was
  turned off until F5 or a new search.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the catalog's Opening/Open states, the query queue, deferred answers and
  request numbers (cold read).
- **What:**
  1. **Remember the text shown** (`main.rs`): `catalog_unavailable_message` also keeps the text
     it set in a new field of the window (for example `catalog_unavailable_shown:
     Option<String>`); when it sets `self.message` to `None` (the state `Opening`, for which
     `catalog_state_text` gives `None`), the field is `None` too. A helper clears `self.message`
     only if it still holds that text (another message written since is left), and clears the
     field. This covers every text `catalog_unavailable_message` sets, also the
     `catalog_state_text` ones (in use, no folder, failed).
  2. **When the catalog becomes `Open`**, at each of the three places it can: in
     `save_catalog_page` after `self.catalog.turn_on()`, in `start_new_catalog` after
     `self.catalog.start_new(..)` (which turns the catalog on from `Failed`), and in
     `poll_catalog` when `poll_opening()` returns `true` (the opening at start); each time only
     when the state is then `Open`. There the helper of point 1 runs, and every catalog tab,
     active or not (`Tabs::catalog_tabs_mut`), gets a new query exactly as `mark_catalog_query`
     gives the active tab one: its `request` counted up, its `error` set to `None`, its id
     removed from `catalog_query_deferred` and put in `catalog_query_dirty`. So its hits come from
     the open catalog without F5.
  3. **When a query answers** (`apply_catalog_answer`, inside the `Ok` branch's `if active`; an
     answer held by `catalog_answer_held` reaches it later through `poll_catalog_queries`): the
     helper of point 1 runs.
- **Tests to add** (in the `SearchWindow` tests of `main.rs`, beside
  `f5_while_the_catalog_is_off_keeps_hits_and_shows_the_status`):
  - The owner's order: a catalog tab with hits, the catalog turned off (`catalog.turn_off()`, as
    that test), F5 (the status line holds the text, as that test checks), the catalog turned on
    through `save_catalog_page(CatalogDraft::new(true, &stored), &stored, false)` with `stored`
    from `catalog.roots()`, as `saving_a_catalog_folder_starts_the_update_from_the_draft` does
    (not `catalog.turn_on()` directly, which would bypass the change; it also starts the catalog
    index): the status line no longer holds "The catalog is turned off.", and a query is sent and
    answered without F5.
  - A second catalog tab, not active (two tabs as the `NextTab` tests of the same module open
    them), also gets its query after the catalog is turned on. Only one query runs at a time and
    the order of `catalog_query_dirty` is not fixed, so the test waits for one answer, draws a
    frame, and waits for the second.
  - Another message written after the off text (Undo with nothing to undo sets one) is not
    cleared when the catalog opens.
- **Not in this task:** the catalog's value lists in "Filter…" (already cleared at turn-on).
- **Rules:** `docs/tasks/README.md`; no new user-visible text.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-09 | Open | Added from the owner's hand check of K5 (point E14) |
| 2026-12-09 | Open | Cold read: Start a New Catalog added as a third place the catalog becomes `Open`; the field's value while `Opening` said; the new query for every tab also clears `error` and the deferred answer, as `mark_catalog_query`; the helper placed inside the active branch of `apply_catalog_answer`; the test's way to turn the catalog on (`save_catalog_page`), the second tab's order of answers and the other message (Undo with nothing to undo) named; Model Opus |
| 2026-12-09 | Ready for review | Catalog opening clears its unavailable message and schedules a fresh search for every catalog tab. The active answer keeps a newer status message through a successful tab load. Three regression tests added. `tools/check.ps1`: all five steps OK, 3863 passed, 138 ignored, 0 failed. `Mode: ordinary`; `PW_TESTDATA: set`; at start and end, `Tested state: HEAD 87b8c0ee0d9023257015734f2dc7c7d0115e632e` and `Tested state: files cd036043d2ee6e9e5f5e4a92e10c39fb990a9d87962f0485358616951a4116fb`; `Tested state: unchanged during the run`. |
| 2026-12-09 | Done | Review: points 1–3 and the three tests as written; only the named files changed. Beyond the points, `apply_catalog_answer` now keeps the status message through a successful load of the active catalog tab (before, `load_tab` emptied it at every answer): without it the answer that follows the opening would clear the Undo text of the third test; a catalog tab now keeps a message through a search as a folder tab does. The reviewer's `check.ps1`: all OK, 3,863 passed, 138 ignored, 0 failed, no code warnings. No leftovers. No CHANGELOG line: the catalog is not released yet, and its Added lines describe it. |
| 2026-12-09 | Done | Hand-checked by the owner: the catalog turned on again in Settings clears "The catalog is turned off." and the hits come without F5. |
