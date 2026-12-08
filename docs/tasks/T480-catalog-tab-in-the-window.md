# T480. Catalog search: Search the Catalog opens a catalog tab that searches as you type (ADR 0030 K5g) — Open

- **Why:** ADR 0030 §3.6, K-Q52, K-Q53, K-Q56, K-Q57, K-Q58 and K-Q65 (decided by the owner
  2026-12-07, §5.5): the command **Catalog ▸ Search the Catalog** opens a catalog tab with the
  shown tab's search text, and the tab's search box, "Filter…", the star and label filter, the
  sort and F5 run the query on T476's thread and show the hits (T475). Seventh task of the chain:
  T471 → … → T476 → **T480** → T477 → T481 → T478 → T479.
- **Crates:** `rawstride` (library and binary). **Files:**
  - `crates/rawstride/src/main.rs`;
  - `crates/rawstride/src/shell.rs` (the command and the Catalog menu);
  - `crates/rawstride/src/shell_text.rs` (`command_text`);
  - `crates/rawstride/src/keymap.rs` (the action and its default key);
  - `docs/glossary.md` (Search the Catalog, and the line Catalog (menu) names it);
  - `docs/test-inventory.md`.
- **Model:** Opus — concurrency (answers from another thread matched to a tab that may have
  changed or closed), and its cold read found contradictions with the code.
- **What:**
  1. **The command** (`shell.rs`, `shell_text.rs`, `keymap.rs`, `main.rs`):
     `Command::SearchCatalog`, the first entry of the Catalog menu in `MENUS` (`Search the
     Catalog` with its key Ctrl+Shift+K, an inline `KeyChord` as `PreviousTab`'s item has, then a
     separator, then Update Catalog and Read Every Image Again… as today; the test that lists the
     menu's entries is updated), named by `command_text`. A key map action `SearchCatalog`
     (changeable, ADR 0017 U8) in `KeyGroup::File` (it opens a tab, as Open Folder… does; the
     Settings page lists it under File while the menu is Catalog, which the test at
     `shell_text.rs` allows), placed after the File group's last action in `KeyAction::ALL` (62 →
     63), named `search_catalog` in `keys.txt`, default **Ctrl+Shift+K** (free today); its arms in
     `of_command`, `command` and `key_map_action`. The key acts in the grid only, as Open Folder…'s
     key does (U3-Q1: `key_map_action` does nothing for it in the preview); the menu command works
     in both views and leaves the preview (`focus_search` does). `keymap.rs`' `today()` gets a
     Ctrl+Shift+K case for `KeyView::Sheet`, as FilterWindow's was added, so
     `the_default_map_is_todays_keys` holds (an added case, not a rewritten test).
     `command_enabled` greys the command unless the catalog's state is `Open` (K-Q52); with no tab
     open it is enabled and the new tab's search text is empty.
  2. **Running it:** a new catalog tab (`Tabs::open_catalog`, T475, with the empty
     `catalog_files(vec![], &HashMap::new())` until the answer) with the shown tab's applied search
     text (`meta_filter.search()`, a folder tab's or a catalog tab's; text typed in the box but not
     yet applied is not taken), no "Filter…" rows, the star
     and label filter All and All and the current sort; the keyboard focus goes to its search box
     as Ctrl+F puts it there (`focus_search`). With no search word no query is sent and the list
     is empty (K-Q53); with words a query is sent (point 3).
  3. **When a catalog tab sends a query** (a `CatalogQueries` started with a wake that asks the
     window to repaint; its answers taken each frame beside `poll_catalog`): after the search box's
     existing delay (`apply_search_when_due` → `set_search`), on `set_rows` ("Filter…" applied),
     on `set_filter` (stars, label), on View ▸ Filter ▸ Show All (which removes the rows through
     `set_tab_rows`, not `set_rows`), on `set_sort` (key or direction), and on F5
     (`Command::ReloadFolder`, menu and key; `reload_enabled` is true for a catalog tab whatever
     the catalog's state, greyed only while `busy` as for a folder tab; `run_command` branches to
     the search before `reload_active_tab`, which returns early for a tab without a folder; in a
     catalog tab F5 runs the search again, K-Q56). The triggers only mark the active catalog tab
     as wanting a query; it is sent once per frame, so several triggers in one frame send one
     query. Show All leaves no condition, so it sends none (below). The sort is global (`set_sort`, U14-Q3): the active
     catalog tab sends a query at once; another catalog tab sends one when it is next made active
     (its `sorted` differs from the order). The triggers keep calling `refilter_active` as today,
     which filters the shown list in Rust until the answer replaces it. When the tab then has no
     condition (no word, no row, All and All) its list is emptied at once and no query is sent. A
     query is sent only while the catalog's state is `Open`; otherwise the tab keeps its list and
     the status line says `The catalog is turned off.` (through `self.message`, as other one-off
     status texts), or `catalog_state_text` for the other states (K-Q65). Each query gets the next
     request number, kept in the tab's `CatalogSearch::request`. The number is raised at every
     change of the tab's conditions, also when no query is sent (the list emptied, or the catalog
     not `Open`), so an answer still out for the old conditions is dropped and cannot refill the
     tab.
  4. **The answer:** an answer whose `tab` is no open catalog tab's `id`, or whose `number` is not
     that tab's `request`, is dropped. A matching answer sets the tab's `CatalogSearch::answered`
     to its number. A matching answer for the **active** tab waits (kept in the window, the newer
     replacing the older) while a flow holds that tab's list: a move or delete runs (`busy`), the
     delete steps are not `Idle`, or the capture-time window or Compare is open; it is taken when
     they end. A matching `Ok` gives the tab its list (`Tabs::set_catalog_files`, T475); when the
     tab is the active one it is loaded (point 5), and an open metadata window follows the
     current image as after a folder's relist. An `Err` adds `The catalog search failed: {error}`
     to the Tasks list (`tasks.add_error`; the same text as the last such line is not added again:
     a new field keeps the last search error, as `add_catalog_write_error` keeps its own) and
     sets `CatalogSearch::error`, so the tab's empty text becomes `The search could not be run:
     {error}`.
  5. **Loading a catalog tab** (`load_tab`, and every place that calls `begin_load` for the
     active tab, among them the change of mode at the line that calls it today): for a catalog tab
     the metadata cache gets `begin_known` (T475) with its `known` values, never `begin_load`;
     `self.message` is not set to `no_images_text`; the thumbnails, the Exif summary and the
     histograms are asked for as for a folder tab. `capture_requests`, `request_capture_times`
     and `capture_sort_waiting` leave a catalog tab alone (its order comes from its query, so no
     capture time is read from its files), and `sort_status` shows no `Sorting…` for a catalog
     tab (the waiting text of point 6 shows instead). The places that find a tab again by its
     folder compare `CatalogSearch::id` too when the tab is a catalog tab: the filter window's
     `filter_window_tab_matches`, and `sync_search_edit`'s `SearchTab` (a new `id` field beside
     `folder`, so the box reloads when another catalog tab takes a closed one's index). The
     capture-time window's `tab_matches` and the delete and compare flows are T481's; the grid
     anchor (`anchor_from_note`, `draw_grid`'s check) is set only by a folder's relist and stays.
     Name in the log every other `tab.folder` use checked.
  6. **What the window shows** (T476's texts): when a catalog tab shows nothing, the grid's empty
     text is the no-condition text, the no-hits text or the error, in place of the folder's
     (`nothing_shown_text` is never shown for a catalog tab, also not while its first answer is
     out); while a query of the shown tab is out (`request != answered`), `Searching the
     catalog…` in the status line; in the status line, in the grid and in the preview (both places
     the status line is built), the two counts above 0 (K-Q57) and, while
     `catalog_index.running()` is true, the K-Q65 text (`running`, not `counting`: `counting`
     leaves out the quiet items, among them K4's follow of a write and T469's check of an open
     folder, which K-Q65 names).
- **Tests to add** (`main.rs`, `#[cfg(windows)]`, a `Loupe` with a catalog as the K3 and K4 tests
  build one, skipped with a message when the test's drive has no volume key; three made-up images
  stored through the writer in a catalog folder of real files; each test through the command, the
  key or the search box, not the inner function, `docs/tasks/reviewing.md` §6, "Limits and interface tests"; the search
  text typed into the box through `draw_frame` and the delay, the sort through `Command::Sort`
  by `run_command`): (1) the command is greyed while the catalog is off; (2) Search the Catalog
  from a folder tab whose search text is a word of one image opens an active catalog tab that,
  after the answer, lists that image with its path on the drive, and the metadata cache has
  `ratings_ready` at once after the load, with the image's rating and turn, before any worker
  answer (no read sent); (3) Ctrl+Shift+K in the grid does the same, and in the preview does
  nothing; (4) changing the search text sends a new request after the delay and the list
  follows; (5) an empty search empties the list without a request; (6) an answer for an older
  request number is dropped; (7) the tab closed before the answer: the answer is dropped; (8) the
  catalog turned off, then F5: the list stays and the status line has the text; (9) a sort change
  sends a request, the list comes in the new order, and no capture time is read from the files;
  (10) switching to another tab and back loads the catalog tab with `ratings_ready` at once;
  (11) View ▸ Filter ▸ Show All with a row and a search text, while a request is out, empties
  the list at once, sends no request, and that request's answer is dropped; (12) a word
  typed, then the box cleared before the answer: the answer is dropped and the list stays empty;
  (13) an answer that comes while the delete confirmation is open is taken only after it closes;
  (14) Search the Catalog, the catalog turned off and on again, then Start a New Catalog
  succeeds (no `Reader` held).
  `keymap.rs`: the action's default is Ctrl+Shift+K and no other action has it.
- **Not in this task:** the cells' folder names, the inspector's folder, Go to Folder (T477); the
  writes, moves and deletes in a catalog tab (T481); the value lists (T478); the library's
  Catalog section (K6). Not restored at start: no tab is (K-Q53). Search the Catalog is not put on
  the command bar. Limits for `known-limits.md` at Done: a change made outside RawStride reaches a
  catalog tab only at F5 or a new search (K-Q56; a file deleted outside shows as unreadable until
  then); a rating or turn written in a catalog tab can show its old value if the search is changed
  within the few seconds before the catalog has stored the write (owner, 2026-12-07).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. Texts only from `catalog_text.rs` (T476) and `command_text`; drawing code
  holds no user-visible string literal (`docs/tasks/README.md` rule 13). `docs/tasks/README.md`
  rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Split from T476 at its cold read (2026-12-07): the command, key, menu and window part. From that cold read: `shell_text.rs` added (`command_text`); the key group, place, views and `keys.txt` name fixed; the existing triggers named (`set_search` after its delay, `set_rows`, `set_filter`, `set_sort`, F5); the shown list refiltered in Rust until the answer; F5 enabled in a catalog tab whatever the state, so its text can show; the wake and the polling place; the Tasks line and its deduplication; the empty text in the grid and the waiting text in the status line (both places it is built); the capture-time reads and the sort status skipped for a catalog tab; the filter window's tab match by `id`. Waits for T476 |
| 2026-12-07 | Blocked | Cold read: `today()` gets a Ctrl+Shift+K case (else `the_default_map_is_todays_keys` fails); the key acts in the grid only, the menu in both views; the menu item carries its key; View ▸ Filter ▸ Show All named, and one query per frame; the global sort: the active catalog tab at once, others when made active; `sort_status` skipped; F5 branches in `run_command` and stays greyed while `busy`; `sync_search_edit`'s `SearchTab` gets an `id`; the empty `CatalogFiles` named; the error deduplication's own field; the turned-off text through `self.message`; tests observe `ratings_ready`, not a `read_ratings` call; test (11) added; `KeyAction::ALL` 62 → 63 |
| 2026-12-08 | Open | T476 done: `CatalogQueries` (`start(wake)`, `send`, `try_recv`), `QueryRequest`, `QueryAnswer` and `run_query` in `catalog_query.rs`; the texts in `catalog_text.rs` are `catalog_search_hint_text`, `catalog_search_no_hits_text`, `catalog_searching_text`, `catalog_search_not_connected_text`, `catalog_missing_hits_text`, `catalog_search_updating_text`, `catalog_search_off_text`, `catalog_search_error_text` (the tab) and `catalog_search_failed_text` (the Tasks list) |
| 2026-12-08 | Open | The task agent's question: point 3 and test (11) said Show All sends a query, but Show All empties the search, the rows and the star and label filter (`FilterMenuChoice::ShowAll`), so the tab has no condition and K-Q53 and point 3 say no query is sent. Fixed: point 3's sentence on one query per frame no longer names Show All; test (11) checks that Show All empties the list at once, sends no request and drops the answer of a request still out |
