# T505. Catalog: a real import into a catalog folder fills Last Import — Open

- **Why:** at K6c's hand check (2026-12-10) the owner imported 53 files with the import dialog into
  a catalog folder (`C:\Users\…\Desktop\P0-dxo`, a catalog folder of its own on the system drive;
  the source was a folder on another disk, itself inside another catalog folder). 52 images were
  copied into subfolders made by the folder template (`P0-dxo\2026-10-16 Xiaomi\Xiaomi\Rear tele`,
  `…\Rear ultrawide`, `…\rear wide`). Last Import stayed empty. The reviewer read the catalog file
  afterwards: the images were stored (found by the catalog some other way, most likely by
  following the open folder), but `last_import_number` and `last_import` had no rows at all, so
  `begin_catalog_import` never wrote `Change::BeginImport`. No error was shown. The tests of T465
  and T498 (`last_import_holds_the_files_placed_in_a_catalog_folder` and the others near
  `main.rs:30030`) call `import_shot_placed` directly with a hand-made `import_destination`; none
  goes through a real import, its worker's events and `poll_import_worker`. The cause is not
  known.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/import_worker.rs`, `crates/rawstride/src/catalog_volumes.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — the cause is not known, and the import worker's events and the catalog's
  writes meet in time (an event loop).
- **What:**
  1. **Reproduce first, in a test (`main.rs`).** A shell test that runs a real import through
     the `Window`'s own import worker (`loupe.import_worker.run(form, …)`, as `run_import` near
     `:5602` calls it; `run_import` itself needs the dialog's private preview state, so it is not
     used), sets `import_destination` exactly as `run_import` does (`:5636–5637`, the form's
     destination trimmed), from a source folder into a destination that is a catalog folder, with
     a literal folder template that makes subfolders below it (for example `a/b`), and calls
     `poll_import_worker` until the import has ended (`import_destination` is `None` again,
     `:6228`), then `finish()`. The catalog is open, the destination is stored as a catalog folder
     (`Window::store`, as the T465 tests do), and the source lies inside another stored catalog
     folder. The test asserts that Last Import holds every copied image. Two runs of it: without a
     metadata template (the unpooled `Placed`, `import_worker.rs` near `:1099`), and with one (the
     pooled `place_ready`, near `:977`; the owner's settings have an import template, so the
     owner's import most likely took this path), the second following `docs/TESTING.md`'s rule for
     tests that need ExifTool. Run them before any fix and write in the log whether they failed,
     and how.
  2. **Find the cause.** Follow the path from `ImportEvent::Placed` to `Change::BeginImport`:
     `poll_import_worker` (near `:6208`), `import_shot_placed` (near `:6287`),
     `import_catalog_place` (near `:6337`: `import_destination`, `catalog_place`,
     `self.catalog.roots()`, `connected_catalog_root`), `import_catalog_files` (near `:2606`:
     `strip_prefix` of `import.directory`, `lies_under`) and `begin_catalog_import` (near `:6304`).
     Each of them can end without a word; find which one does in this case, and why. Write the
     cause in the log. The cold read's candidates, none confirmed: `catalog_place` or
     `catalog.roots()` failing (`:6346–6351`) after `import_catalog_looked` is already set
     (`:6341`, no retry); `connected_catalog_root` dropping the root when no single drive has its
     volume key (`catalog_volumes.rs` near `:281`); `strip_prefix`/`lies_under` comparing text
     that differs from the stored root's spelling (a junction, a link or a redirected folder);
     any `Done` clearing `import_destination` without checking its id (`:6224–6229`).
     **If point 1's tests pass** (the T465 tests already cover subfolders, near `:30159`), the
     cause is in one of these cases or in the owner's surroundings, not in the common path: test
     each candidate that can be made in a test, and report which can and cannot be the cause;
     then stop and explain before any fix.
  3. **Fix it** in the files above, so the test of point 1 passes, with the smallest change. If
     the cause lies outside these files (for example in `library.rs`'s `read_drives` or
     `catalog_shell.rs`'s `roots`), or the fix needs a design choice (for example what the
     user is told when the destination's catalog place is refused), stop and explain instead.
- **Tests to add (`main.rs`):** point 1's test; and, if the cause is a case the T465/T498 tests
  could have shown, one such test of that case through `import_shot_placed` as they are written.
  The existing tests keep passing unchanged.
- **Not in this task:** telling the user when an import's images cannot be handed to the catalog
  (a design choice for the owner if it is needed); Could Not Be Read (T506).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency. If ExifTool is
  needed by the import's test, the test follows the import tests' own rule for it
  (`docs/TESTING.md`).
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from K6c's hand check (owner, 2026-12-10: an import into a catalog folder left Last Import empty; reproduced by reading the catalog file: no `BeginImport` written) |
| 2026-12-10 | Open | Cold read: the test runs the `Window`'s import worker directly and sets `import_destination` as `run_import` does (the dialog's preview state is private); it waits until `import_destination` is `None`; two runs, without and with a metadata template (pooled path; the owner had a template); the candidates listed in point 2; if the tests pass, each candidate is tested and the agent stops before a fix. The hand-check build (`target\release`, HEAD 5ed727c) holds T465 and T498 |
