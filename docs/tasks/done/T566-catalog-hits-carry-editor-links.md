# T566. ADR 0030 K8b: the catalog's hits carry their editor links and the exports' preserved names — Done

- **Why:** ADR 0030 K-Q135, K-Q136, K-Q140, K-Q148, K-Q149 (§5.9). K8a (T562–T564) stores per image
  the editor links its profiles found (`editor_links`) and per image its `xmpMM:PreservedFileName`
  (`images.preserved_name`). A catalog tab needs both for its hits: the links for the marks,
  Edits and Shift+R, and each linked export's stored value to tell a confirmed export, the only
  kind that is hidden (K-Q135). This task reads them with the hits, in the query's own snapshot,
  so the hits and their links agree. Nothing is shown yet. The chain: T566 (this task) → T567
  (the links per tab file) → T568 (marks, Edits and Shift+R) → T569 (exports hidden), each
  Blocked until the one before is Done.
- **Crates:** `rawstride-catalog`, `rawstride`. **Files:**
  `crates/rawstride-catalog/src/query.rs`, `crates/rawstride-catalog/src/lib.rs`,
  `crates/rawstride-catalog/src/query_tests.rs`, `crates/rawstride/src/catalog_tab.rs` (the
  `Hit` literals in its tests only), `docs/test-inventory.md`.
- **Model:** Opus — two crates; SQL in the query's snapshot for up to 10,000 hits.
- **What:** (find functions by name; line numbers move)
  1. **The type (`query.rs`, exported from `lib.rs`).**
     ```rust
     pub struct HitLink {
         pub link: EditorLink,
         /// The stored `preserved_name` of the export's own image row: `Some("")` read and
         /// absent, `Some(name)` the value; `None` when the link has no export, the export is
         /// not an image row of the catalog, its value is NULL (never read, or unreadable), or
         /// its row is Missing.
         pub export_preserved: Option<String>,
     }
     ```
     (`Debug, Clone, PartialEq, Eq`). `Hit` gets `pub links: Vec<HitLink>`, in `position` order.
  2. **Reading them (`read_hits`).** After the hits are read, in the same transaction, for each
     hit that is not Missing (`i.missing = 0`; a Missing original's links are ignored, K-Q140;
     an unreadable hit keeps its links, since they are counted from the listing, not from a read,
     unlike `VALUES_BY_ID`, which skips it):
     - its links with a prepared statement `LINKS_BY_ID` (`pub(crate) const`, as
       `VALUES_BY_ID`): `SELECT position, program, edit_file, edit_mtime, export_file,
       export_mtime FROM editor_links WHERE image_id = ? ORDER BY position`, served by the
       primary key. Keep each hit's id and Missing flag beside it for this in both branches (with
       and without `limit`; today only the `limit` branch keeps ids);
     - for each link with an `export_file`, the export's row with a prepared statement
       `EXPORT_BY_PATH`: `SELECT i.preserved_name, i.missing FROM images AS i JOIN folders AS f
       ON f.id = i.folder_id WHERE f.volume_id = ? AND f.path = ? AND i.file_name = ?`, served
       by `UNIQUE (volume_id, path)` and `UNIQUE (folder_id, file_name)`. The folder and file
       name come from a new `pub fn export_location<'a>(folder: &str, export_file: &'a str) ->
       (String, &'a str)` (in `query.rs`, exported from `lib.rs`; T567 uses the same function,
       so the catalog and the tab join alike): the hit's folder (`f.path`) joined with the export
       file's subfolder part (the part before its last `\`): `{folder}\{subfolders}`, or
       `{subfolders}` when the hit's folder is `""`; the hit's folder itself when the export has
       no subfolder; and the part after the last `\`. The comparison is exact: T563 stores
       the subfolders and the file name as spelled on disk, as `folders.path` and
       `images.file_name` are. Select the hit's `volume_id` (`f.volume_id`) with the hits for
       this. A row with `missing = 1` gives `None`.
     Both statements run once per hit or link, as `VALUES_BY_ID` does; no temporary B-tree.
  3. **Unchanged:** the hits, their order, the counts (`total`, `not_connected`, `missing`) and
     the cut by `limit`; only the returned hits get links.
  4. **`catalog_tab.rs`:** its tests' `Hit { … }` literals get `links: Vec::new()`; nothing else
     there changes.
- **Tests to add** (`export_location` for no subfolder, one, two levels, and the root folder
  `""`; then in `query_tests.rs`, writing with `Change::SetLinks` and
  `Change::SetPreservedName`, T562; `tests.rs`'s helpers for them are private, so write the
  changes in `query_tests.rs` or add small helpers there; `image()` puts every image in
  `photos`, so the root folder's case needs its own record):
  - An original `IMG_1.ARW` with two links (positions 0 and 2): the hit's `links` in position
    order with every field; an image without links: empty.
  - The export's value: an export `IMG_1_DxO.jpg` in the same folder with `IMG_1.ARW`
    (`Some("IMG_1.ARW")`); one in `Exports\` with `""` (`Some("")`); one whose row has never
    had a value (`None`); one that is not a row (a `.png`, `None`); one marked Missing (`None`);
    an export in a subfolder of an original in the volume's root folder `""`; an export two
    levels down (`Exports\Finished\IMG_1.jpg`); an unreadable original keeps its links.
  - A subfolder spelled differently on disk than in the link (`exports` against `Exports`): not
    found (`None`), shown so the exact comparison is deliberate.
  - The Missing scope (`Scope::Missing`, the only one that returns Missing hits): the Missing
    original's hit has no links.
  - The same links with and without `limit` (a limit below the total, and none), and through
    `query_with_offline` for a hit on a volume not connected.
  - `LINKS_BY_ID` and `EXPORT_BY_PATH` use their indexes without a temporary sort (`EXPLAIN QUERY
    PLAN`, as `values_by_id_use_the_primary_key_without_a_temporary_sort`): `editor_links` by its
    primary key, `folders` and `images` by their unique indexes, no `SCAN` and no `USE TEMP
    B-TREE`.
- **Not in this task:** keeping them with the tab and using them (T567–T569).
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for the cold reads and the chain review) |
| 2026-12-14 | Blocked | Cold read: the named files are enough (three `Hit` literals in the workspace, two in `catalog_tab.rs`'s tests; `f.volume_id` is added to the `hits` CTE, which `kept` passes on through `h.*`). Written out: an unreadable hit keeps its links; the Missing test uses `Scope::Missing`; the tests write `SetLinks` and `SetPreservedName` themselves (the helpers in `tests.rs` are private) and make their own record for the root folder; an export two levels down; the expected plan lines. Seen: T566 looks exports up by path, so `editor_links_export` (T562) is not used here; T567 matches exports among the tab's hits in Rust, so it stays unused in K8b (noted for the chain review) |
| 2026-12-14 | Blocked | Chain review (T566–T569): the order holds and the state between the tasks is sensible (after T568 exports are still cells, as with Show Exports as Own Images on). Fixed in the texts: (1) `catalog_matches` and `catalog_hidden_exports` (T567) take the programs and keep only links of programs with an active profile, so the marks (T568) and the hiding (T569) agree; T568 no longer filters itself and passes an empty slice for a path without links; (2) images noticed Missing while shown (`search.missing`) give no marks and hide nothing (K-Q140); (3) the folder join of an export is one function, `export_location` (T566), used by T567 too; (4) T568's test exports are never confirmed, so T569 changes none of T568's tests; (5) T569 names the known limits for Done (a deleted export keeps the mark until the next check and query; profile changes need Update Catalog and a reload of the tab) and the accepted limit of T477 that no longer holds. Seen, not changed: `editor_links_export` (T562) stays unused in K8b; a catalog tab does not query again after Update Catalog by itself (the hand check reloads the tab) |
| 2026-12-14 | Open | The cold reads and the chain review are done |
| 2026-12-14 | Ready for review | Catalog hits carry ordered editor links and the exports' stored preserved names in the query snapshot. All six new tests passed, including the SQLite plan checks. `check.ps1`: all seven steps OK, 4426 passed, 144 ignored, 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end: `Tested state: HEAD dbe5363440852dd9f862a7b9f7d4712f7b29acc6`, `Tested state: files 2ee1551e0a6a84d497d89988f53b5fd45776506b4bc33ab1e6396e32f9c39d40`. `Tested state: unchanged during the run`. |
| 2026-12-14 | Done | Review: the diff matches every point and test of the task; only the named files changed. The reviewer's `check.ps1` failed once in `checking_an_added_root_keeps_another_roots_fill` (`catalog_index.rs`, not touched: a test folder left by an earlier run with the same process id) and was all OK in the next run (4,426 passed, 144 ignored, 0 failed; no clippy warnings; same tested state as the agent's). Extra code review (`/code-review`, two crates): no blocking findings; four small ones: (1) `export_targets` (`catalog_scan.rs`) keeps its own copy of the folder join; (2) `EXPORT_BY_PATH` relies on the writer leaving `preserved_name` NULL on an unreadable row, as the task's comment says; (3) one `LINKS_BY_ID` call per hit, as the task chose after `VALUES_BY_ID`, to be seen in the hand check; (4) an export subfolder renamed only in case is not found until the original's links are counted again. Where they went: (1) and the failing test in `known-limits.md` (For developers, the catalog; Tests that fail now and then), (4) in T569's known limits for Done, (2) and (3) stay here |
