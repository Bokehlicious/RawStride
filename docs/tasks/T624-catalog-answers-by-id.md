# T624. ADR 0030 K9: catalog answers find their tab by id, in either set — Blocked: waits for its cold read

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13) and K-Q125: T610 gave each mode its own set of tabs.
  The catalog's query worker answers tabs that may be hidden, so an answer must find its tab by
  catalog id, never by an index that may belong to the other set. Nothing new is drawn. Chain:
  T602 → … → T610 → T624 (this task) → T619 → T620 → T611 → T621 → T622 → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/tabs.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — answers from the query worker arriving for a tab that may be hidden or closed
  while the user works.
- **What:** (find functions by name; line numbers move)
  1. **Catalog answers by id:** `catalog_request_tab`, `apply_ready_catalog_answer` (and the
     answer it applies), `update_catalog_search` and `set_catalog_files`, T607's Details answers
     and T609's follow answers and merge find their tab by its catalog id in both sets (a
     `catalog_tab_by_id(_mut)`), and "is it the active tab" is decided by that id, never by an
     index that may belong to the other set. `update_catalog_search` does not `activate` a hidden
     tab.
  2. **A hidden tab is never active:** it sends no Details request and no follow until it is
     shown, and `switch_mode` makes the shown active catalog tab due a follow.
  3. **Late answers:** an answer for a catalog tab that arrives after the catalog was turned off or
     the tab closed is dropped.
- **Tests to add:**
  - in `tabs.rs`: `catalog_tab_by_id_mut` finds a hidden tab whose index equals the shown active
    index;
  - in `main.rs` (the shell's test fixture, through T610's switch function): a catalog answer for
    a hidden catalog tab whose index equals the shown active index lands in that hidden tab and not
    in the shown view; switching back to Catalog sends the shown tab a follow (with
    `catalog_follow_interval` 0, or the wait covering it); an answer arriving after its tab was
    closed is dropped (the tab closed while `catalog_query_running` is set, then waited until it is
    not). The test helper `wait_for_answer` waits over both sets (`tabs_all()`), so a test of a
    hidden tab's answer does not end before it lands. Every wait names what it waits for
    (`docs/TESTING.md` §4.8).
- **Not in this task:** the switch drawn and when it is held (T619); the mode at start, Search the
  Catalog and the View menu (T620).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T610 after its cold read 1 (owner, 2026-12-19): T610's old point 2 and its `main.rs` tests; the cold read's notes on the waits (`wait_for_answer` over both sets, the follow interval, a closed tab) written in. Waits for T610 and its own cold read |
| 2026-12-19 | Blocked | T610 done; waits for its cold read. From T610's review, for point 1: `send_catalog_queries` takes a hidden tab's mark from `catalog_query_dirty` and then skips it (`index` is `None` for a plain search) or queues a request that `catalog_request_tab` drops, so the hidden tab is never asked again; finding the tab by id must keep its request. The comment in `open_catalog_kind` says its load is `show_library_mode`'s, but that one uses `load_activated_tab` and this one `load_active_tab`; correct the comment or the load |
