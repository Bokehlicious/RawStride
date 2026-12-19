# T624. ADR 0030 K9: catalog answers find their tab by id, in either set — Done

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
     tab. A request is never lost because its tab is hidden: `send_catalog_queries` keeps a hidden
     tab's request (today its mark is taken and the request dropped), a Details answer for a tab
     hidden since its request ends that request (`state.running`), a follow answer for one ends its
     follow (`follow_sent`), and the deferred answers and follows in `poll_catalog_queries` are
     found by id too. The comment in `open_catalog_kind` says its load is `show_library_mode`'s,
     which uses `load_activated_tab`, not `load_active_tab`: make the comment and the load agree.
  2. **A hidden tab is never active:** it sends no Details request and no follow until it is
     shown. A catalog change marks hidden tabs due a follow as it marks shown ones
     (`catalog_images_changed`); switching modes sends no follow of its own (owner, 2026-12-19,
     ADR 0030 K-Q125).
  3. **Late answers:** an answer for a catalog tab that arrives after the tab was closed is
     dropped. One that arrives after the catalog was turned off or can no longer be used is
     dropped too, and its tab is marked answered and shows the text a search shows then
     (`catalog_unavailable_message`, as `send_catalog_queries` does when the catalog is not open),
     never "Searching…" (owner, 2026-12-19, ADR 0030 K-Q133).
- **Tests to add:**
  - in `tabs.rs`: `catalog_tab_by_id_mut` finds a hidden tab whose index equals the shown active
    index;
  - in `main.rs` (the shell's test fixture, through T610's switch function): a catalog answer for
    a hidden catalog tab whose index equals the shown active index lands in that hidden tab and not
    in the shown view; a hidden catalog tab marked by a catalog change sends no follow while
    hidden and sends it once shown (with `catalog_follow_interval` 0, through `follow_fixture`;
    first checked that none is due before the change); an answer arriving after its tab was
    closed is dropped (the tab closed while `catalog_query_running` is set, then waited until it is
    not); an answer arriving after the catalog was turned off is dropped and its tab is answered
    with the catalog-off text (turned off while `catalog_query_running` is set, then waited until
    it is not). The test helper `wait_for_answer` waits over both sets (`tabs_all()`), so a test of a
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
| 2026-12-19 | Blocked | Cold read 1 (names checked against the code by the reviewer first): nothing harms files; the files named are enough. Written in (checked against the code by the reviewer): point 1, no request lost for a hidden tab (`send_catalog_queries`, a Details answer ending `state.running`, a follow answer ending `follow_sent`, the deferred answers in `poll_catalog_queries`) and the `open_catalog_kind` comment, moved from the log row above; point 2 names `Tabs::switch_mode`; the follow test through `follow_fixture`, the "wait covering it" struck (`docs/TESTING.md` §4.8). Two questions to the owner: what a tab shows when its answer is dropped because the catalog was turned off, and whether the follow at a switch is kept although a catalog change already marks hidden tabs due. Estimated 70–90 minutes |
| 2026-12-19 | Open | Owner, 2026-12-19, recorded in ADR 0030: the late answer after the catalog was turned off is dropped and the tab shows the catalog-off text (K-Q133); no follow of its own at a switch, since a catalog change already marks hidden tabs (K-Q125). Points 2 and 3 and their tests written in (checked against the code by the reviewer: `catalog_images_changed` marks both sets through `catalog_tabs_mut`, `catalog_unavailable_message`). Cold read 1 found nothing more that stops it; no second cold read |
| 2026-12-19 | Ready for review | Agent: `Tabs::catalog_tab_by_id(_mut)`, `active_catalog_id`, `set_catalog_files_by_id`, `follow_catalog_files_by_id`; every catalog answer, Details answer, follow answer and deferred answer finds its tab by id in both sets and decides "active" by that id; `update_catalog_search` takes an id and activates nothing; a hidden tab's request is kept; the K-Q133 drop is made where a worker's answer arrives (`poll_catalog_queries`), so answers applied directly by tests without a catalog are not dropped; `open_catalog_kind` loads a tab shown from the hidden set with `load_activated_tab`. One test in `tabs.rs`, four in `main.rs`; `wait_for_answer` over `tabs_all()`. `.\tools\check.ps1` all OK: 4816 passed, 0 failed, 151 ignored. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 8f0e8c863922abfd5420fbb98757226420301e8b, files 3ed35faf08e782ed3f7444109680f2bbfd07fb09ddcabc709aeddb72ed7bb00d, unchanged during the run |
| 2026-12-19 | Done | Reviewed against the task, `README.md` and `AGENTS.md`: every catalog answer, Details answer, follow answer and the deferred ones find their tab by id in both sets; "active" is decided by `active_catalog_id`; `update_catalog_search` activates nothing; a hidden tab's request is kept; the K-Q133 drop and the `open_catalog_kind` load as the task says. The waits name what they wait for (`docs/TESTING.md` §4.8). One crate, four files: no extra code review. Reviewer's `.\tools\check.ps1` all OK: 4816 passed, 0 failed, 151 ignored; no clippy warnings. Owner decisions K-Q125 and K-Q133 are in ADR 0030. Left in this log as theoretical, no home needed: a follow answer (not a search) that arrives after the catalog was turned off is still merged (K-Q133 names a search); the index-based `Tabs::set_catalog_files`, `follow_catalog_files` and `tabs_all_indexed` remain, now used only by tests; the test helper `wait_until_no_query_runs` repeats `until_named`'s loop. No change log line (nothing new a user sees in a released feature). T619 waits for its cold read |
