# T476. Catalog search: the query thread and the catalog tab's texts (ADR 0030 K5f) — Done

- **Why:** ADR 0030 §3.6, K-Q53, K-Q56, K-Q57 and K-Q65 (decided by the owner 2026-12-07, §5.5):
  a catalog tab's query (T474) runs off the window's thread, so a sleeping disk or 250,000 hits
  never stop the window, and the answers are matched to the tab that asked. This task is the
  thread and every text the catalog tab shows, in the library, without the window; T480 puts them
  in the window. Sixth task of the chain: T471 → … → T475 → **T476** → T480 → T477 → T481 → T478 →
  T479.
- **Crates:** `rawstride` (library). **Files:**
  - `crates/rawstride/src/catalog_query.rs` (new);
  - `crates/rawstride/src/lib.rs` (the module and its `pub use`);
  - `crates/rawstride/src/catalog_text.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — a worker thread whose answers may come late and whose requests replace each
  other.
- **What:**
  1. **The request and the answer** (`catalog_query.rs`, `pub`): `QueryRequest { path: PathBuf
     (the catalog file), tab: u64 (the tab's `CatalogSearch::id`), number: u64 (the tab's
     request number), meta_filter: MetaFilter, filter: Filter, sort: SortBy, descending: bool }`,
     all owned; `QueryAnswer { tab: u64, number: u64, result: Result<(CatalogFiles, u64, u64),
     CatalogError> }` (the files, `not_connected` and `missing`).
  2. **One request, run** (plain function, `pub fn run_query(reader: &Reader, request:
     &QueryRequest, drives: &[Drive]) -> Result<(CatalogFiles, u64, u64), CatalogError>`):
     `letters` and `connected` from the drives whose volume key is on exactly one drive (a key on
     two drives is a conflict, not connected, as `root_state` says); `Reader::query` (T474);
     `catalog_files` (T475), whose own `not_connected` is added to the query's.
  3. **The thread** (`CatalogQueries`): `start(wake: Box<dyn Fn() + Send>)` starts one thread, as
     `FolderWatcher::start` takes its wake (`watcher.rs`); `send(request)`; `try_recv() ->
     Option<QueryAnswer>`. Per request the thread reads the drives (`library::read_drives`), opens
     a `Reader` on the path (a failed open is the answer's error), calls `run_query`, drops the
     `Reader`, sends the answer and calls `wake`. No `Reader` is kept between requests: an open
     one makes `set_aside` fail (`set_aside_fails_with_an_open_reader`), so Start a New Catalog
     would fail after a search, and the file would stay held while the catalog is off. Dropping it
     also frees its page cache (each `Reader` has its own, up to 32 MiB), and its read transaction
     lasts only one query, so it holds the WAL's checkpoint back only while that query runs and the
     WAL does not keep growing between searches. A request sent while
     another runs replaces any request still waiting, so typing sends one query per pause, not per
     letter (T480 debounces the search box as a folder tab's). The thread ends when
     `CatalogQueries` is dropped (the sender closed). For the tests, a `#[cfg(test)]` constructor
     takes a gate (a `Receiver<()>`) the thread waits on before each request, so a test can hold a
     request while it sends more.
  4. **The texts** (`catalog_text.rs`, each a whole sentence from one template, the counts'
     singular and plural in the same function):
     - `Search the Catalog` is a command name and is made by `command_text` (T480); not here;
     - a catalog tab without a condition: `Type in the search box, or open Filter…, to search the
       catalog.` (K-Q53);
     - no hits: `No images in the catalog match the search.`;
     - while a query of the shown tab is out: `Searching the catalog…`;
     - `{n} images not shown: their disk is not connected` and `{n} images not shown: their file
       is missing` (K-Q57; `1 image …` for one);
     - `The catalog is being updated; the search may not find every image.` (K-Q65);
     - `The catalog is turned off.` (K-Q65; the other states use the page Catalog's
       `catalog_state_text`);
     - `The search could not be run: {error}` (the tab) and `The catalog search failed: {error}`
       (the Tasks list).
     No glossary change here: catalog tab is T475's, Search the Catalog T480's.
- **Tests to add** (every platform; a catalog made in a temporary folder through `Writer`):
  - `run_query` with made-up `Drive`s: a hit on a volume on one drive gets that drive's letter; a
    volume on two drives counts as not connected; a volume on no drive likewise.
  - the thread, with the gate: an answer for one request comes with its `tab` and `number` and
    `wake` is called; three requests sent while the first is held give answers for the first and
    the third only; a path that is not a catalog gives an `Err` answer; dropping `CatalogQueries`
    ends the thread (`join` within a few seconds).
  - each text, with 1 and 12 for the counts.
- **Not in this task:** the command, the key, the menu and anything in `main.rs` (T480).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T475 |
| 2026-12-07 | Blocked | Cold read: the task was too big (ten files, a thread, the key map, the menu and the window) and is split: this task is the thread and the texts in the library; the command, key, menu and window are T480. Changed here: a wake-up as `FolderWatcher`'s; the run as a plain function over given drives (the thread tests do not depend on the machine's drives); a test gate so the replacement of waiting requests can be tested without a race; the answer names the tab by `CatalogSearch::id` (T475); the Tasks text given |
| 2026-12-07 | Blocked | From the step plan's leftovers of K1 (chain review of T451–T454): point 3 states why no `Reader` is kept also for its 32 MiB page cache and the WAL, which a long-held read transaction would keep growing |
| 2026-12-08 | Open | T475 done: `CatalogSearch` (with `id`, `request`, `answered`, `error`, the counts, `labels`, `known`), `catalog_files`, `folder_labels`, `sort_by`, `Tabs::open_catalog`/`set_catalog_files`/`drop_from_catalog_tabs`, `TabValues::record_known`, `MetadataCache::begin_known` and `catalog_tab_title_text` are in place |
| 2026-12-08 | Ready for review | Added the catalog query worker and tab texts. All five checks passed, with 3788 tests passed and 135 ignored. `Mode: ordinary` · `PW_TESTDATA: set` · `Tested state at start:` `Tested state: HEAD 537048ecca8a374f3773cff572f5cf348993f0a8` `Tested state: files 743d7614aa93d2b92dd2910982f83798f54c1eea26435e8d5aea84fb48ad6b5c` · `Tested state at end:` `Tested state: HEAD 537048ecca8a374f3773cff572f5cf348993f0a8` `Tested state: files 743d7614aa93d2b92dd2910982f83798f54c1eea26435e8d5aea84fb48ad6b5c` · `Tested state: unchanged during the run` |
| 2026-12-08 | Done | Review: every point of What and every test of Tests to add found as written. The thread keeps one waiting request (`Inbox`, a mutex and condvar), drops each `Reader` before the answer is sent and `wake` called (the test sets the catalog aside after an answer), and ends when `CatalogQueries` is dropped; the test gate also reports when a request is taken, so the test shows that the replaced request never ran. `run_query` gets letters through `root_state`, so a key on two drives is a conflict. Wording chosen for one image: `1 image not shown: its disk is not connected` / `its file is missing`. The reviewer's `check.ps1` all OK (3788 passed, 135 ignored, 0 failed; no clippy warnings; same `files` state as the agent's run). One crate and four files, so no extra code review (`reviewing.md` §8). No owner decision in this task. Leftovers: none. No change-log line: nothing in the window yet (T480) |
