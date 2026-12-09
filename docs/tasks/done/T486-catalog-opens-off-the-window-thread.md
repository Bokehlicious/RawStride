# T486. Catalog: opened off the window thread at start, so a migration does not hold the window (ADR 0030 K5) — Done

- **Why:** ADR 0030 §5.5, decided by the owner 2026-12-08: schema 3's migration runs in
  `CatalogShell::turn_on` on the window thread (the window's constructor in `main.rs` calls it
  when the catalog is on), so the first start after the update holds the window for the whole
  migration (59 s measured on 250,000 images before T485). At start the catalog is now opened on a
  thread of its own; the window works at once, the catalog is unavailable until it is open, and
  the status line says so. Second of two: T485 → **T486**.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_shell.rs`;
  - `crates/rawstride/src/catalog_text.rs`;
  - `crates/rawstride/src/lib.rs` (the new text function's export only);
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride-catalog/tests/measure.rs` (one printed line only, point 7);
  - `docs/test-inventory.md`.
- **Model:** Opus — a thread, a new state and the window's answers to it.
- **What:**
  1. **A new state** `CatalogState::Opening` (`catalog_shell.rs`). `catalog_state_text` gives
     `None` for it (it is not an error). `CatalogShell::read_roots`, which matches every state,
     returns `Err(CatalogError::Closed)` while `Opening` without opening a reader (the file may be
     in the middle of its migration).
  2. **Opening on a thread** (`catalog_shell.rs`): a new `CatalogShell::begin_turn_on()` does
     what `turn_on` does up to the writer and reader, but runs `Writer::start_with_recovery` and
     `Reader::open` on a thread named `catalog-open` and sets the state `Opening`; it returns at
     once if the state is `Open` or `Opening`. A new `poll_opening(&mut self) -> bool` takes the
     thread's result when it is there, without waiting, and sets the state, writer, reader and
     recovery exactly as `turn_on` does for the same result; it returns `true` only on the call
     that ended `Opening`. If the thread cannot be started, or its channel is disconnected without
     a result (the thread ended without sending), the state becomes
     `Failed(CatalogError::Thread(..))` with a short reason, as `Writer::start_with_recovery` does
     for a thread it cannot start, so `Opening` never lasts for ever. `turn_on` stays as it is (synchronous) for the settings page, Start a
     New Catalog and the tests, and returns at once while `Opening`. `turn_off` while `Opening`
     waits for the thread, then closes what it opened, and the state is `Off`.
  3. **The window's start** (`main.rs`, the window's constructor): where it now calls
     `turn_on()` and, when `Open`, sets `catalog_places`, `see_volumes` and
     `start_catalog_index(None, false)`, and adds `catalog_state_text` to the Tasks list, it calls
     `begin_turn_on()` instead, and that same follow-up (the same steps, with the drives read
     again at that moment) runs in `poll_catalog` (which the window's update calls each frame and
     the tests can call) when `poll_opening()` returns `true`. While `Opening` the window asks for
     a repaint at the interval the catalog's value lists use (`CATALOG_VALUES_POLL_INTERVAL`),
     beside `catalog_needs_poll`, so the answer is taken without user input. The window's
     startup values (`LoupeStartup`) get the catalog's path, filled from
     `rawstride_catalog::default_path()` as today, so a test can give a folder of its own.
  4. **While `Opening`** every place that checks `state() == &CatalogState::Open` treats the
     catalog as not open, as today for `Off` (no catalog search, Update Catalog greyed; writes,
     folder changes and imports are not sent to the catalog, and the change check started when
     the opening ends finds them, as the one at start does today). Check each use of
     `CatalogState::` in `main.rs` and say in the log row which ones needed a change. The
     catalog page of Settings, while `Opening`: shows the text of point 5 instead of its roots and
     any error line, and none of its controls ("Use the catalog" included) can be changed, so
     saving neither turns the catalog off (which would wait for the thread) nor starts a second
     opening; when the opening ends with the page shown, the page is loaded again
     (`load_catalog_draft` and `refresh_catalog_page`, as Start a New Catalog does). The test listing every state for `catalog_list_editable` gets
     `Opening` (not editable).
  5. **The text** (`catalog_text.rs`, `docs/tasks/README.md` rule 13): a function giving
     `Opening the catalog…`, shown as a part of the status line while `Opening` in every status
     line the window draws: the contact sheet's (also with no tab open, where today only the
     index's progress is written) and the preview's, independent of whether the active tab is a
     catalog tab (`add_catalog_search_status` returns early for other tabs, so the part is added
     before or beside it), and on the Settings catalog page (point 4). No catalog tab can exist
     while `Opening` (Search the Catalog is greyed and opening happens only at start), so the
     catalog tab's and the value lists' texts are not changed.
  6. **A program closed while `Opening`:** the window's exit (`on_exit`) does not wait for the
     thread and does not call `turn_off` (and no `Drop` does); the migration is one transaction
     (`migrate_with`), so a closed program leaves schema 2 and the next start migrates again.
     Nothing to change; the log says it was checked.
  7. **The migration measurement's wording** (`measure.rs`, test
     `catalog_schema_3_migration_with_250000_images`): the line that says the window is held for
     the migration's time at the first start says instead that the catalog is unavailable for
     that time at the first start (the window works). Nothing else in the file changes.
- **Tests to add:**
  - `catalog_shell.rs`: `begin_turn_on` on a new catalog: the state is `Opening` or already done,
    and `poll_opening` called until it returns `true` gives `Open` with a reader and writer,
    returning `true` exactly once; on a folder that is not a catalog (as the existing failure
    test), it ends in `Failed` with the recovery identity kept, as `turn_on` gives;
    `begin_turn_on` twice starts one opening; `turn_on` while `Opening` changes nothing;
    `turn_off` while `Opening` ends `Off` and a later `turn_on` opens the catalog (no `InUse`);
    a channel disconnected without a result gives `Failed(Thread)` (through a test-only way to
    end the thread without sending, or the result channel's sender dropped in the test).
  - `catalog_text.rs`: the new text.
  - `main.rs`, through the window: a window made with the catalog on and its catalog path in a
    test folder of its own (never the real `default_path()`), with no tab open: while the state
    is `Opening`, a drawn frame's `next_status.line` contains "Opening the catalog…" and Search
    the Catalog is greyed (`Command::SearchCatalog`'s enabled check); after `poll_catalog` and
    frames until the state is `Open`, the catalog index has started (`catalog_index.running()` or
    its counting, as the index tests read it) and the text is gone. If the opening ends before
    the first frame, the `Opening` checks are skipped and the test says so (a small new catalog
    opens quickly).
- **Not in this task:** a faster migration (T485); progress in numbers during the migration;
  opening off the window thread when the catalog is turned on from Settings or after Start a New
  Catalog (a new or already migrated catalog opens quickly); a second RawStride process started
  during the migration gets `InUse` at once and its Settings page shows an older-schema error until
  the migration commits (as before this task; a known limit, added by the reviewer at Done); a
  folder moved or deleted while `Opening` is found by the change check as missing and new files,
  not as a move (as with `Off`).
- **Rules:** `AGENTS.md` §3 and §5. No new dependency and no change of any `Cargo.toml`.
  `docs/tasks/README.md` rules 1–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-08 | Blocked | Added; waits for T485 |
| 2026-12-08 | Blocked | Cold read: `Writer` and `Reader` are `Send`; `read_roots` and `catalog_state_text` match every state; no test builds the window with the catalog on, so nothing races with `begin_turn_on`. Changed: `read_roots` gives `Closed` while `Opening`; the Settings catalog page shows the opening text, is not editable and is loaded again after (turning off would wait for the thread); the status part is shown with no tab open and in every tab, not only in catalog tabs; the catalog tab's and value lists' texts dropped (no catalog tab can exist while `Opening`); the follow-up runs in `poll_catalog` and the repaint beside `catalog_needs_poll`; `LoupeStartup` gets the catalog path so the window test never touches the real catalog; writes during `Opening` are found by the change check started after it |
| 2026-12-08 | Blocked | Chain review (T485–T486, one fresh agent, the owner's yes; in T485's log): T486 needs nothing T485 adds; nothing else in the process opens the file while `Opening`; a failed migration's identity crosses the thread (`Send`). Changed: a thread that cannot start or ends without a result gives `Failed(Thread)`; the Settings page reloads with `refresh_catalog_page` too; the migration measurement's line no longer says the window is held (`measure.rs` added, one line); a second process's older-schema text and a folder move while opening named as known |
| 2026-12-08 | Open | T485 done; opened in its Done commit |
| 2026-12-08 | Ready for review | Startup opens on the catalog-open thread. In main.rs, startup and poll_catalog changed, and Opening checks were added for the Catalog page and its Restore Defaults and Save paths, status lines and repaint. The catalog_list_editable test now includes Opening. The existing Open checks for search, update, re-reading, writes, folder changes, imports and value lists already kept them unavailable. Checked that on_exit and Drop do not join the opening thread or call turn_off and that migrate_with commits all migration changes in one transaction. Seven new tests passed, including the empty-window opening status and subsequent indexing. `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD f3e8f1f27227413f6c68b1242586cd9fa845290f`<br>`Tested state: files a763c5f7700cfa7ee00b28f4d7090e2427369708b4bcf001bd38babb609d843e`<br>`Tested state at end:`<br>`Tested state: HEAD f3e8f1f27227413f6c68b1242586cd9fa845290f`<br>`Tested state: files a763c5f7700cfa7ee00b28f4d7090e2427369708b4bcf001bd38babb609d843e`<br>`Tested state: unchanged during the run`<br>`Summary:`<br>`cargo fmt --all --check: OK`<br>`personal data: OK`<br>`cargo audit: OK`<br>`cargo test --workspace: OK`<br>`cargo clippy --workspace --all-targets: OK` |
| 2026-12-08 | Done | Reviewed: the diff follows the task. `begin_turn_on`, `poll_opening` and `turn_off` while `Opening` checked; the Settings page, Restore Defaults and Save blocked while `Opening` and loaded again after; the status part in all three status lines; `on_exit` does not wait. Beyond the text, accepted: `LoupeStartup`'s `drives` removed, the drives read when the opening ends (point 3). The reviewer's `check.ps1`: all OK, the same `files` state as above, no code warnings. Code review (`/code-review`, the owner's yes): no bugs; the window test may skip its `Opening` checks on a fast opening (as the task allows). Leftovers in `known-limits.md` (the catalog's filter values, K5): a second process during the migration, a folder moved while opening, the window test's skipped checks. No `CHANGELOG.md` line: the catalog is not released. The step awaits the owner's hand check |
| 2026-12-09 | Done | **K5's hand check** (owner, 2026-12-08–09, K-Q67): OK; the points and results are in ADR 0030 §5.5. Faults made into tasks T489 (Ctrl+Shift+K from the search box), T490 (closing a tab freezes the window) and T491 ("The catalog is turned off." stays). `latency.ps1` run by the reviewer (release build of 64fe8fb, `s6/a1` in the preview, inspector closed, RIGHT 13 ×): median first change 5.6 ms with a 10,000-hit catalog tab open, 5.2 ms without; `pm-study/results/run-log-k5.txt` and `latency-k5.csv`. Not done: RawStride closed while the catalog opens (needs a schema 2 catalog). The narrowing box seen in a catalog tab only |
