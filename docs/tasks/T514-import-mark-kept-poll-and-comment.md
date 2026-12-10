# T514. Catalog: an import's mark kept when a folder check's read fails; `poll` for tests only; a comment — Open

- **Why:** the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays).
  Three items of `known-limits.md`, "For developers":
  - "An import's mark taken by a folder check that then fails": a folder check run between an
    import's chunks takes the Last Import mark of a file the import has published but not yet
    read; if the folder check's chunk read fails, the mark is lost, and the import's own later
    read of that file finds none, so the file is stored but not in Last Import.
  - "`CatalogShell::poll` drops the numbered batch reports": only tests call it; a shell caller
    would skip the library refresh.
  - "A doc comment one field off": `ShellSettings`' comment "The library's sections Folders,
    Favourites and Recent" stands above `library_catalog`.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/catalog_shell.rs`, `crates/rawstride/src/settings.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — the catalog index's queue and its worker (concurrency).
- **What:**
  1. **The mark kept (`catalog_index.rs`).** How it moves today: when the import's item starts,
     `process` takes each file's mark (`take_import`, near `:1664`) and puts it in
     `Queue::active_imports` as `path → {path → number}` (`mark_import`, near `:1676`). Between
     the import's chunks a quiet folder check (`read_waiting_quiet`, near `:1703–1716`) runs
     through the same chunk loop; there, with `written` false, `active_imports.remove(path)`
     (near `:1801–1802`) runs for every path of the chunk before it looks whether `results` has
     the path. With a result, the number goes on the folder check's own record (today's
     behaviour, kept). Without one (`DiskGone`, `Tool` or `Start` failures, a path left out by
     `exact_local_file`), the mark is lost. The fix: a path's marks are taken out of
     `active_imports` only when `results` has that path; otherwise they stay, so the import's own
     later chunk finds them. A number is still never attached to a file without a record.
     Marks left behind are cleared as today: `clear_active` in `next_item` (near `:1367`), a
     forgotten root (near `:1062`), a cancelled item.
  2. **`CatalogShell::poll` (`catalog_shell.rs` near `:465`)** becomes `#[cfg(test)]`, with a doc
     comment that the shell uses `poll_with_reports`. Only tests call it (`catalog_index.rs`,
     `catalog_shell.rs`); no test changes.
  3. **The comment (`settings.rs` near `:268`)** stays above `library_catalog` and reads "The
     library's sections Catalog, Folders, Favourites and Recent (T135, U4-Q7; Catalog: ADR 0030
     K6c)."; nothing else changes.
- **Tests to add (`catalog_index.rs`):** modelled on
  `a_running_change_check_marks_the_imported_file_it_reads` (near `:4444`), with `Fixture`'s
  `block`/`release`/`wait_for_reads` (near `:2524–2537`), `fake.set` with a counting closure (as
  near `:3694`), `begin_import`, `import`, `index.check_folder` and `last_import` (near `:2461`):
  import `a` in the root and `b`, `c` in a subfolder (separate chunks); block the reader during
  the first chunk, call `check_folder` on the subfolder, and make the first two reads that hold
  `b` fail (a `Tool` failure of a one-file chunk is turned into an unreadable record and does
  not lose the mark, so the folder check's chunk needs two files and the whole-chunk call and the
  first single-file call must fail); release and finish: `last_import` holds `a`, `b` and `c`.
  The existing `last_import_*` tests stay as they are.
- **Not in this task:** import numbers left in the queue after a cancelled item (removed from the
  known limits: a later import's higher number wins).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency. No text the user
  sees changes.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Cold read: the first text's mechanism was wrong (the import's own marks are taken at its start into `active_imports`, and putting them back into `Queue::imports` would never be found); point 1 now keeps a mark in `active_imports` when the chunk has no result for its path; the test's setup needs two files in the failing chunk (named); `poll` is called only in tests; the comment stays above `library_catalog` with Catalog added |
