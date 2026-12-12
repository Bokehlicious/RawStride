# T541. Catalog tabs: a value list is counted once, after the tab's query — Done

- **Why:** at T540's hand check (2026-12-12) the value list in "Filter…" stood still for some
  seconds when the owner changed folder in the catalog. It could not be made to happen again, but
  the code does work that is thrown away: (a) a list asked for while the tab's query runs is counted
  at once, emptied when the query's answer comes (`apply_catalog_answer`), and counted again;
  (b) counts still waiting for a folder the user has left are run before the new folder's. Measured
  on a catalog of 257,971 images: for a disk of 166,835 images the query takes about 1.8 s and the
  Keywords count about 1.5 s, on one worker.
- **Crate:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_query.rs`; `docs/test-inventory.md`.
- **Model:** Opus — the order of requests to a thread while tabs change.
- **What:** (find functions by name; line numbers move)
  1. **No count while a query is on its way (`main.rs`).** `ask_catalog_values` sends no
     `CatalogRequest::ValueCounts` while any catalog tab's query is dirty, queued or running
     (`catalog_query_dirty`, `catalog_query_queue`, `catalog_query_running`). One function on
     `Loupe` answers that, and point 2 uses it too. Every query answer empties the lists, whichever
     tab it is for, so the test is for all tabs, not only the active one. An answer that is held
     (`catalog_query_deferred`) does **not** make the lists wait: it can be held for long.
     - The comparison with `catalog_value_kind`, which empties the lists, is still made first,
       before the wait.
     - Nothing is put in `catalog_value_lists` while waiting. A field without an entry is already
       drawn as "Reading the values…" (`draw_filter_operand`), and lists already counted stay shown
       until the answer comes, as today.
  2. **No frames in a loop while waiting (`main.rs`).** `draw_filter_window` asks for a new frame at
     once when a list is not asked for (`unasked`). While point 1 holds the request back, that would
     draw frame after frame for seconds. Then, and only then, it asks for the next frame with
     `request_repaint_after(CATALOG_VALUES_POLL_INTERVAL)`. A change of `list_groups` still asks for
     a frame at once.
  3. **Counts nobody waits for are dropped (`catalog_query.rs`, `main.rs`).** A new method
     `CatalogQueries::drop_waiting_counts` removes all waiting value counts. A running one is not
     stopped, and a waiting query and library refresh stay. `main.rs` calls it in two places:
     - (a) in `ask_catalog_values`, where a changed `catalog_value_kind` empties the lists;
     - (b) in `send_catalog_queries`, just before a `CatalogRequest::Query` is sent to the worker.
       The worker takes a waiting count directly after the query, before the window can ask for the
       new folder's, so (a) alone comes too late.

     No list stays at "Reading the values…": in (a) the lists are emptied at the same time, in (b)
     the query's answer empties them. `CatalogQueries::send` is unchanged.
  4. **Comments** on `CatalogRequest::ValueCounts`, `drop_waiting_counts`, `ask_catalog_values` and
     `send_catalog_queries` say the new behaviour.
- **Tests to add:**
  - `main.rs`, through the window, beside
    `catalog_value_lists_follow_folder_tabs_when_switching_with_tab_actions`: with a catalog
    folder's tab open and its query sent but not polled (`catalog_query_running` is `Some`), open
    "Filter…" and add a Keywords "is one of" row. Over several frames "Reading the values…" is drawn,
    `catalog_value_lists` is empty and `catalog_value_number` is unchanged. After the query's answer
    is polled and the counts have come, the list is drawn and `catalog_value_number` has risen by
    exactly one. Open the folder with `open_catalog_kind` and one `draw_frame`, not with
    `SearchWindow::open_kind`, which waits for the answer.
  - `main.rs`: while the request is held back, no immediate frame is asked for once the window has
    settled. Read it with `ctx.requested_repaint_last_pass()` after a further frame (`draw_frame`
    does not return egui's output), with `until`, since the worker's wake can add a frame or two.
  - `catalog_query.rs`: while a query runs, two fields wait for one folder; `drop_waiting_counts` is
    called, then a second query and a count for another folder are sent. The answers are the two
    queries and the new folder's count, and no further request starts (shown as in
    `a_value_count_request_already_waiting_takes_the_newer_number`).
- **No existing test is changed.**
- **Not in this task:** stopping a query or a count that already runs; faster SQL; drawing only the
  visible rows of a long value list; folder tabs. Accepted: a list counted while an answer is held is counted
  again when that answer is applied; with several catalog tabs queued (the catalog was just opened)
  a list waits for all their queries.
- **Rules:** `AGENTS.md` §3; `README.md` rules 5, 11 and 12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task file.
- **The owner's hand check:** change to a large folder in the library's Catalog section and open
  "Filter…" at once with Keywords is one of: "Reading the values…" is shown until the list comes, and
  the window can be used meanwhile.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Added after T540's hand check (owner's yes, 2026-12-12). Waits for its cold read |
| 2026-12-12 | Open | Cold read (fresh agent): the named files are enough, no list can wait for ever, and the frame loop of point 2 is real. One gap, checked by the reviewer against the code and fixed: the worker would run a left folder's waiting count directly after the new folder's query, so point 3 now drops waiting counts also when a query is sent, through a method of its own; no existing test changes. Also made clear: how the window tests open the folder and read the repaint, and the two accepted cases. Set Open |
| 2026-12-12 | Ready for review | Value lists wait for pending catalog queries, with delayed repaints while waiting. Counts still waiting are discarded when the shown kind changes or a query is sent. Three regression tests passed (4235 passed, 140 ignored, 0 failed in the ordinary run). <code>Mode: ordinary</code> <code>PW_TESTDATA: set</code> <code>Tested state at start:</code> <code>Tested state: HEAD 93d9f052d7e0aad3360805fd29523440f1ce2125</code> <code>Tested state: files cefdcc571a533843e11d6aa1271568225b168ee4ab249572897202de11a173a0</code> <code>Tested state at end:</code> <code>Tested state: HEAD 93d9f052d7e0aad3360805fd29523440f1ce2125</code> <code>Tested state: files cefdcc571a533843e11d6aa1271568225b168ee4ab249572897202de11a173a0</code> <code>Tested state: unchanged during the run</code> All seven checks OK. Owner's hand check pending. |
| 2026-12-12 | Done | Review (reviewer): points 1–4 are done as written and the three named tests are there; no existing test is changed, and only the files of the task's list are changed. Read against the code: every answer to a query empties the lists before it is applied, held or thrown away, so a count dropped when a query is sent leaves no list at "Reading the values…". Reviewer's `.\tools\check.ps1`: all seven steps OK, 4235 passed, 0 failed, 140 ignored, no code warnings, `Tested state: unchanged during the run` (HEAD 93d9f05, files cefdcc57…, the same as the agent's run). Not covered: no test through the window shows the two places in `main.rs` that drop waiting counts, only the worker's test of the method; noted in `docs/test-inventory.md`. No line in `CHANGELOG.md`: the value lists are not released yet and their line still holds. No new known limits. **Awaiting the owner's hand check**, the point above. |
| 2026-12-12 | Done | **Hand check** (owner, 2026-12-12): done and OK. |
