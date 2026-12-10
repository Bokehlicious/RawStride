# T498. An import's files become the catalog's Last Import — Done

- **Why:** ADR 0030 K-Q82 (§5.7): Last Import is the files of RawStride's latest import into a
  catalog folder (K-Q38), kept in the catalog so it lasts over a restart; files a change check
  finds do not count, and only the latest import is kept. T496 added `BeginImport` and
  `AddToLastImport`; this task sends them. The tab and the row come in T499 and T500.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_index.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the index's queue merges and prunes imported files across its workers
  (`enqueue`, `prune_imports`), and the mark must follow a file whichever item reads it.
- **What:**
  1. **An import number (`main.rs`).** Each import that hands files to the catalog gets a number,
     one higher than the last one used in this session (it starts at 1; `BeginImport` always
     replaces the stored number, so a number used in an earlier session does no harm). At the
     import's **first** `Placed` event that hands at least one file to the catalog
     (`import_shot_placed`, only while the catalog is `Open`, as today), the shell writes
     `Change::BeginImport { number }` with `self.catalog.write`, before it calls `add_files`. A
     write error is handled as in `catalog_after_write` (`add_catalog_write_error`, then
     `self.catalog_index.stop()`). The number is kept with `import_catalog` once `BeginImport` was
     handed to the writer, and dropped in `import_ended`; after a write error it is not kept, so
     the next `Placed` tries again. A catalog write error that arrives later through `poll`
     during the import, and the catalog turned off during it, drop the kept number too (the
     shell cannot yet tell which batch failed; T500 adds that), so the next `Placed` begins Last
     Import anew with the files from there on. `BeginImport` is written even when the index later drops every
     file of that `Placed`. `self.catalog.write` and the index's batches
     (`write_with_receipt`, `catalog_index.rs:1127`) go through the catalog's one writer in the
     order sent, so `BeginImport` is applied before the import's marks; check this in
     `catalog_shell.rs`, and stop and ask if it does not hold.
  2. **The number goes with the files (`catalog_index.rs`).** `add_files` takes the import's
     number, and `FileInputs::Imported` carries it. When the index stores an imported file, the
     same write batch has, after the file's `Upsert`, a `Change::AddToLastImport` with that number
     and the file's volume key, stored folder spelling and file name, as the `Upsert` has them.
     The `Upsert`s are made in `poll` (near `catalog_index.rs:1110–1120`, on the window's thread);
     the mark is added there, or the worker carries the number in `Batch::Records`. This holds:
     - whichever item reads the file. `enqueue` (near `catalog_index.rs:745–775`, on the window's
       thread, with only the unverified `import_path`) drops an imported input in two cases: (a)
       its path is in `active_files` or `chunk`, being read by another item; (b) the same
       `(letter, folder, source)` is in another waiting import. `prune_imports` (near `:1389`, on
       a worker, with verified paths) removes inputs a running item has published. In each case
       the item that does read the file must add the mark with the **newest** import number the
       file was given, or the writer refuses it. A map in the shared queue state does this: keyed
       by the unverified `import_path` at `enqueue` (verification stays on the workers, as the
       comment at `:767` says) and looked up by the verified path where the item writes; when a
       path has several numbers, the highest wins. The map is emptied with the queue: at `stop`
       (`:1003`), `forget_root` (`:1014`, for that root) and the `Run` reset (near `:1086`), and an
       entry is removed once its mark is sent;
     - when the import names the folder in another case than the stored one (the stored spelling
       is used, as `indexes_imports_with_different_directory_case_using_the_stored_spelling`
       shows for the upsert);
     - for a file stored as unreadable (it gets an `Upsert` with `unreadable`): it is in Last
       Import too;
     - when `poll` drops a record because its stamp changed since the read (`:1114`): the mark is
       still sent; the writer adds it only if the row exists.

     `Work::Files` reads every verified file and always makes an `Upsert` (`plan` gives `None` for
     it, `:1792`), so a stored file with the same stamps needs nothing more. A file that is not
     verified (`verified_import_path` gives `None`), or whose read fails (`ReadFailure`, near
     `:1706`), gets no record and no mark. A change check's own files and the quiet `Written`
     items get none. Files of an earlier import read after a later import began are refused by the
     writer (T496).
  3. **What the user sees.** Nothing new in this task: the status line, the Tasks list and the
     import's texts are as today.
- **Edge cases (approved with this text):**
  - an import that fails or is cancelled halfway: Last Import holds the files handed over so far;
  - an import with no file inside a catalog folder: no `BeginImport`, Last Import stays as it was;
  - an import while the catalog is off, in use by another window, or failed: nothing is written,
    as today;
  - a file of the import renamed, moved or deleted later: it leaves Last Import (its row is removed
    and a new one made, T496);
  - two imports in a row while the index is still reading the first: only the second's files are
    in Last Import;
  - a catalog write error or the catalog turned off and on during an import: Last Import holds
    the files handed over after it; the error shows in the Tasks list as other write errors.
- **Tests to add:**
  - `catalog_index.rs`, with the module's fixture and a temporary catalog:
    - two imported files: after the index finishes, both are in Last Import (read with T497's
      `Scope::LastImport` or by SQL in the test), with the stored folder spelling;
    - an imported file that a running change check of the same folder reads first: it is in Last
      Import (the worker held with the module's existing means of holding a read, as its other
      queue tests do);
    - the same file named by two imports while the first still waits: it is in Last Import with
      the second's number;
    - the folder named in another case than the stored one: in Last Import;
    - an imported file that cannot be read: in Last Import, and unreadable;
    - a second import's `BeginImport` written while the first import's files wait: only the
      second's files are in Last Import;
    - a file found by a change check, not imported: not in Last Import.
  - `main.rs`, through the shell's import tests (as
    `an_imported_image_in_a_catalog_folder_is_stored_with_its_folder` does):
    - an import into a catalog folder: Last Import holds its files after the index finishes;
    - an import into a folder outside every catalog folder after one inside: Last Import still
      holds the first import's files;
    - a second import into a catalog folder: Last Import holds only its files;
    - the catalog turned off and on between two `Placed` events of one import: the files of the
      second `Placed` are in Last Import.
- **Not in this task:** the Last Import row and tab (T499, T500); the library's counts (T500).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Blocked | Written from ADR 0030 K-Q82 and K-Q38; waits for T497, the owner's approval of the text and the edge cases, the cold read and the chain review (T496–T502) |
| 2026-12-10 | Blocked | Cold read: `enqueue`'s second drop (the same input in another waiting import) named; the map keyed by the unverified `import_path` at `enqueue`, the newest number wins, emptied at `stop`, `forget_root` and the `Run` reset; the mark added where `poll` makes the `Upsert`s, also when the stamp recheck drops one; the "same stamps, no `Upsert`" case removed (it does not occur: `Work::Files` always reads and upserts); read failures get no mark; the writer's order checked in `catalog_shell.rs`; `BeginImport` kept only when written; tests for two imports of one file and another case added |
| 2026-12-10 | Blocked | The owner approved the text and the edge cases; waits for T497 |
| 2026-12-10 | Open | T497 is Done |
| 2026-12-10 | Ready for review | Implemented persistent Last Import membership, including deduplicated reads, unreadable files, and recovery after a catalog write error or disabling the catalog. All seven checks in `tools/check.ps1` passed with process-local C locale. 3915 tests passed, 138 ignored, 0 failed.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD ec90a7197b237b8345156bdedcedc20c0b24ac6b`<br>`Tested state: files 95f9035edbd374d12fb085276a3e1e27050bbf6e1a477874d27050a8e42e8b8b`<br>`Tested state at end:`<br>`Tested state: HEAD ec90a7197b237b8345156bdedcedc20c0b24ac6b`<br>`Tested state: files 95f9035edbd374d12fb085276a3e1e27050bbf6e1a477874d27050a8e42e8b8b`<br>`Tested state: unchanged during the run` |
| 2026-12-10 | Done | Review: the diff covers every point and test (8 index tests, 5 shell tests; 3902 → 3915); only the listed files changed. `BeginImport` and the index's batches share the catalog's one writer in order sent (`catalog_shell.rs` `submit`). The number map is keyed by the unverified path and the source, merged to the highest, moved to `active_imports` when a read is verified, and attached where the worker builds the record; emptied at `stop`, `forget_root`, `discard_queue` and each `next_item`. Beyond the text, and accepted: a folder check now also drops waiting imports it has read (`prune_imports` for quiet items that are not `Written`), so the file is read once and marked by the folder check; `upsert_batches` counts `Upsert`s, not changes, so the marks do not change the batch-size tests. `.\tools\check.ps1` all OK by the reviewer (same tested state as the agent's run), no clippy warnings. Leftovers: a mark taken by a folder check whose chunk read fails, and numbers left in the queue for a cancelled item, in `known-limits.md` "For developers", the catalog. No user-visible change, so no change-log line. T499 Open |
