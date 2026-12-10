# T507. Catalog: a folder's scope holds the folders below it — Done

- **Why:** at K6c's hand check (2026-12-10) the owner decided that a click on a catalog folder
  shows the images in that folder and in every folder below it (ADR 0030 K-Q97, owner,
  2026-12-10). The catalog's query scope for a folder, `Scope::Folder`, matches the folder only
  (`v.volume_key = ? AND f.path = ?`, `query.rs` near `:511`). This task widens the scope; T508
  makes a click on every catalog folder use it.
- **Crates:** `rawstride-catalog`, and one shell test in `rawstride`. **Files:**
  `crates/rawstride-catalog/src/query.rs`, `crates/rawstride-catalog/src/query_tests.rs`,
  `crates/rawstride/src/main.rs` (one test only), `docs/test-inventory.md`.
- **Model:** Opus — more than one crate (one shell test in `rawstride` changes with the scope);
  the clause and the tests named, no design choice left.
- **What:**
  1. **`Scope::Folder` holds the folder and every folder below it (`query.rs`).** In
     `push_scope` (near `:505`), the clause for `Scope::Folder { volume_key, folder }` matches an
     image whose folder, on that volume, is `folder` itself or lies below it:
     - an empty `folder` (a catalog folder that is a whole disk) matches every folder on the
       volume;
     - otherwise the folder's path equals `folder`, or starts with `folder` followed by `\`
       (a whole component: `Photos2` is not below `Photos`);
     - the comparison is exact, as `lies_under` (`rawstride/src/catalog_volumes.rs` near `:211`)
       is: stored paths use the disk's spelling (ADR 0030 §5.2), so `Photos` and `photos` are
       different folders;
     - no `LIKE`: folder names hold `_` and `%` (for example `2017_06`), so the clause compares
       with `=` and `substr`/`length`;
     - plain `?` only: the query's parameters are one shared positional list (the connected
       volumes' `IN (?, …)` come first, `query.rs` near `:315–329`), so numbered `?1`/`?2` would
       bind to the wrong values. For example
       `v.volume_key = ? AND (? = '' OR f.path = ? OR substr(f.path, 1, length(?) + 1) = ? || '\')`,
       with `volume_key` pushed once and then `folder` four times, in that order.
     The doc comment of `Scope::Folder` (near `:27`) says so. Nothing else changes: the counts of
     missing and not-connected hits, the cap and the sort work as for every scope.
- **Tests (`query_tests.rs`):**
  - **Changed by this task (owner's decision, ADR 0030 K-Q97):** in
    `scopes_apply_before_filters_and_classify_omissions` (near `:1067`), the `photos` folder's
    row (near `:1097`) now also holds `dawn-child.raw` (its folder is `photos\child`), with the
    total raised by one (`(4, 1, 0)`); the `Photos` row (near `:1102`, another spelling) stays
    `dawn-case.raw` alone. The folder scope with the search `"DAWN raw"` (near `:1133–1141`) now
    finds `dawn-child.raw` too: its expected names become `["dawn-child.raw", "dawn.raw"]` (in
    the test's sort order). The rest is unchanged.
  - new: a folder `photos2` beside `photos` is not in `photos`'s scope;
  - new: an empty folder (`""`) holds every folder of its volume and none of another volume;
  - new: a folder named `2017_06` does not hold a folder `2017x06`, and one named `100%` does
    not hold `100x` (no wildcard).
- **Tests (`main.rs`, changed by this task, owner's decision ADR 0030 K-Q97):**
  `catalog_folder_lists_its_own_images_without_subfolders` (near `:26722`) asserts the old scope.
  Rename it `catalog_folder_lists_its_images_and_those_of_the_folders_below`, and assert that
  the tab also lists the fixture's image in the folder below (`SearchWindow::with_folders` puts
  `sample-birch.jpg`, `paths[1]`, in `Photos\Other\Photos`): 3 files, `paths[0]`, `paths[1]` and
  `paths[2]`. The rest is unchanged. Also changed:
  `disconnected_catalog_folders_show_the_disk_message_even_without_images` (near `:26755–26768`)
  expects the offline disk's whole-disk folder `""` to have `not_connected == 0`; with the wider
  scope it holds the `photos` record on that volume, so it expects 1 (the disk message is shown
  as before). If another existing test fails because of the wider scope, stop and explain.
- **Not in this task:** what a click on a connected disk's catalog folder opens (T508); the
  library's rows.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency. No schema change.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from K6c's hand check (owner, 2026-12-10: a catalog folder shows the folders below it; ADR 0030 K-Q97) |
| 2026-12-10 | Open | Cold read: plain `?` parameters in order (the list is shared and positional), not `?1`/`?2`; the scope test's `"DAWN raw"` search and `disconnected_catalog_folders_show_the_disk_message_even_without_images` also change with the wider scope and are named; `with_folders`' image below is `paths[1]`. Other users of `Scope::Folder` (`catalog_tab.rs`, `catalog_query.rs`) are not affected; `measure.rs` (ignored) uses a leaf folder, so its count stays, but it now measures the wider scope. Before T508, the wider scope shows on folders of disks not connected (their counts) |
| 2026-12-10 | Open | Chain review (T507 → T508): no gaps. T507 alone is a consistent state (connected folders still open a folder tab until T508); no texts needed (the cap's and not-connected texts are generic); an open folder tab stays when T508 lands; only the clicked row is selected; no conflicts between the tasks' tests. A whole-disk scope cannot use the folder path index, but the folders table is small and the cost is about All Photos'; not measured. K6d note in `plans/` ("Taken up when a step is written") |
| 2026-12-10 | Ready for review | Folder scopes include descendants and whole volumes. Added boundary, volume and literal-path checks and updated both shell tests. `.\tools\check.ps1`: all checks OK. `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state at start:`; `Tested state: HEAD 826a0c8218abb493d6eda0bbacf4b5ff91ae9b71`; `Tested state: files 42a87b241a79e31b6f97fd437417f1cd36a7d018d3a2f2ed7ad15249e6c2efa8`; `Tested state at end:`; `Tested state: HEAD 826a0c8218abb493d6eda0bbacf4b5ff91ae9b71`; `Tested state: files 42a87b241a79e31b6f97fd437417f1cd36a7d018d3a2f2ed7ad15249e6c2efa8`; `Tested state: unchanged during the run` |
| 2026-12-10 | Ready for review | Review: the clause, the parameter order and the tests as the task says; `check.ps1` all OK (3977 tests, no clippy warnings). Extra code review (`/code-review`, more than one crate), three nits, fixed by the reviewer with the owner's yes: (1) the folder clause now uses `schema::path_under_root("?")` (the same four plain `?` in order; byte prefix, same result on UTF-8 paths) instead of its own copy; (2) `query_tests.rs`: the other volume also holds `photos\child`, so a folder scope that loses its volume check is caught; (3) `main.rs`: `disconnected_catalog_folders_show_the_disk_message_even_without_images` again has a folder without images (`empty`, 0, the disk message), which the task's text had dropped by raising `""` to 1. `test-inventory.md` lines adjusted; no new test. `check.ps1` again all OK, 3977 tests, no clippy warnings; `Tested state: HEAD 826a0c8`, `files 61b47d2a…`, unchanged during the run |
| 2026-12-10 | Done | Committed. No `CHANGELOG.md` line: the catalog is unreleased and a click shows the wider scope only with T508, whose line covers it. Leftovers: none new (the whole-disk scope's cost is in `plans/`, K6d); T508 Open |
