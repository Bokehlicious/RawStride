# T622. ADR 0030 K9: in Catalog, an import into a catalog folder opens Last Import — Blocked: waits for its own cold read

- **Why:** ADR 0030 §5.8 (owner, 2026-12-13), K-Q129: in Catalog an import into a catalog folder
  opens Last Import; one outside the catalog folders opens in Folders as today. Chain: T602 → … →
  T621 → T622 (this task) → T613 → T623.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the import runs on its own thread, and the choice is made on its events while
  the catalog's writes and T609's following fill the tab.
- **What:** (find functions by name; line numbers move)
  1. **K-Q129:** in Catalog mode the choice is made at the import's first `Placed` event, beside
     `import_catalog_place`, from the form's destination: if it lies under a catalog root, the
     Last Import catalog tab is opened (or reused) then, after the first hand-over has written
     `AddToLastImport` (so it does not show the previous import), and T609's following fills it;
     no folder tabs are opened (`open_import_folder` is not called), but folder tabs of the hidden
     Folders set on those folders are still filled (`fill_import_tabs`). Otherwise the program
     switches to Folders and the import goes on as today. In Folders mode the import is as today.
     This replaces T619 point 2 for imports.
- **Tests to add:** in `main.rs`, with the import fixture the existing import tests use:
  - in Catalog mode, an import into a catalog folder opens Last Import after the first hand-over
    and lists the imported images; no folder tab is opened, and a folder tab of the hidden set on
    the destination is filled;
  - one outside the catalog folders switches to Folders and opens as today;
  - in Folders mode an import is as today.
  - A test on the import's own thread waits for its Done event and the catalog writes
    (`wait_for_writes`), and for the follow answer by name (`docs/TESTING.md` §4.8).
- **Not in this task:** Delete Rejected in a catalog tab (T613).
- **Rules:** `docs/tasks/README.md`. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above and
  this task's own.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-19 | Blocked | Split from T611 (owner, 2026-12-19): T611's point 4; its cold read notes (2026-12-18, in T611's log) stand. Waits for T621 and its own cold read |
| 2026-12-19 | Blocked | T621 done; waits for its own cold read |
