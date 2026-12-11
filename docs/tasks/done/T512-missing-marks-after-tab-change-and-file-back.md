# T512. Catalog: Missing marked after a tab change, and cleared when the file is back — Done

- **Why:** the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Two
  items of `known-limits.md`, catalog area:
  - "A deleted file not marked Missing after a tab change": Delete on an image whose file is gone,
    then a tab change at once, leaves it unmarked, because `delete_prepared` returns before the
    mark when the delete's tab is no longer active.
  - "A file that came back, in the Missing tab": a file put back on the disk still shows
    "Missing" in the Missing tab after F5, although a rating on it is written; each reload of the
    Missing tab marks it again until the catalog clears its own mark, which happens only when the
    index reads the file again after the write (`add_written` → `Upsert`) or at a change or folder
    check.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the cold read found gaps in the tests (timing of the frame and of the index's
  own clearing); one file, the functions named.
- **What:**
  1. **`delete_prepared` (`main.rs` near `:11698`).** The loop that marks an answer refused with
     `DeleteRefusal::Missing` (`mark_missing_after_failure`, near `:11723–11728`) runs first,
     before the `delete_tab_active` check and the Delete Rejected filtering (`still_rejected`), so
     the mark is made whichever tab is active. That Delete Rejected now also marks a gone file
     that is no longer rejected is wanted (the file is gone either way). Nothing else in the
     function changes.
  2. **`refused_missing` (`main.rs` near `:3946`).** When the file of a Missing mark is back on
     the disk (the branch near `:3965–3969` that takes it out of every catalog tab's `missing`
     set), the catalog's own mark is cleared at once, with the same guards `mark_missing` (near
     `:3860`) uses before its write:
     - only when the catalog is open, the active tab's `search.known` holds the file (clone it
       before the `&mut` loop), and no safe write is pending for it (`tab_pending`, as near
       `:3862`); otherwise nothing is written (the index's later read clears it, as today);
     - only when the disk on the file's letter is the file's volume (`window_disk` and
       `volume_matches` on an `IndexRoot` built as near `:3884–3896`);
     - then write `Change::SetMissing { volume_key, folder, file_name, missing: false }` from
       `known`, with write errors handled as `mark_missing` handles them (near `:3925–3931`). The
       write does not count in `catalog_missing_writes` (that counter is for marks).
- **Tests to add (`main.rs`, through the commands):**
  - Delete in a catalog tab on an image whose file was removed, with a second tab of the same
    search (`open_hits`, `add_same_search_tab`, `PreviousTab`, as near `:27940`): switch tabs
    before the prepare's answer is polled (assert the delete is still preparing after the switch),
    then `poll_moves_and_deletes` (near `:27759`): the image is marked Missing and the catalog's
    mark is stored (`assert_missing_stored`, near `:27748`).
  - With `two_missing` (near `:27010`; `paths[1]` is marked but present) in the Missing tab: give
    `paths[1]` a rating and, before the index has read the file again (check
    `root_counts()[0].missing` right after the key and after polling only the catalog's writes),
    the catalog's mark is cleared; then F5: the Missing tab no longer lists it. A file on a disk
    whose volume does not match is not cleared (if the fixtures allow it; otherwise say so in the
    log).
- **Not in this task:** Move, Delete and Open in (they do not call `refused_missing`); Undo Move
  in a catalog tab (K-Q64, accepted).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency. No text the user
  sees changes.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Cold read: the catalog's mark is already cleared when the index reads the file after the write (`Upsert`), so the test checks before that; the clearing write uses `mark_missing`'s guards (open catalog, no pending safe write, the volume on the letter) and does not count as a mark; Delete Rejected's extra mark accepted; the delete test switches tabs before the answer is polled; fixtures named. Model Sonnet → Opus (gaps in the tests) |
| 2026-12-11 | Ready for review | Stored Missing before discarding an inactive tab's delete preparation and cleared a returned file's mark before the index rereads it. Three command regressions cover the tab switch, rating followed by F5, and a stale tab whose drive letter now points to a different volume. All seven checks OK, 3993 tests passed, 138 ignored, 0 failed. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 757fe756ac3b8040bb001841a03001548d3483af`. `Tested state: files 2f28cc0783d045da9d543f76e6fa604c1500689f20c47927103f71d4661045b5`. `Tested state: unchanged during the run`. |
| 2026-12-11 | Done | Review: the diff matches points 1–2 and the tests asked for, the different-volume case included (a stale tab's `known` on another volume, so `volume_matches` refuses the write); only the named files changed. Point 2 uses `mark_missing`'s guards (open catalog, no pending safe write for `path` or `file`, the volume on the letter), handles write errors the same way and leaves `catalog_missing_writes` alone. The delete test is deterministic: `follow_deletes` takes answers before it sends the prepare, so the first poll cannot answer it. Reviewer's `.\tools\check.ps1`: all OK, 3993 passed, 138 ignored, 0 failed, no clippy warnings; same tested state (HEAD 757fe75, files 2f28cc07…). Leftovers: none (both known limits were removed at the backlog sort). Change log: one line under Fixed |
