# T511. Catalog section: a disk's new name shows after Refresh without a second refresh — Done

- **Why:** the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays).
  `known-limits.md`, "The library's Catalog section", "An old disk name after F5": after Refresh
  or F5 the row of a disk can keep its old name or letter until the next refresh. The library
  summary is requested at once, and the query worker can read `roots()` before `see_volumes`'
  batch has committed; a `SeeVolume` batch asks for no new summary. That last rule was T500's
  ("A `SeeVolume` batch does not ask for a new summary", to avoid a second request); this task
  changes it (owner's decision, this sort).
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_shell.rs`,
  `crates/rawstride/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the order of the writer and the query worker (two threads).
- **What:**
  1. **`CatalogShell::see_volumes` (`catalog_shell.rs` near `:507`)** sends its batch as a
     numbered write through `write` (near `:424`) when the list of changes is not empty, and
     sends nothing when it is empty. It returns the batch's number (`Option<u64>`: `None` when
     nothing was sent, the catalog is not open, or the write failed; a failed write is reported
     through `poll_with_reports().errors` as today). A second summary request at each Refresh
     while a drive has a volume key is accepted.
  2. **`Loupe::poll_catalog` (`main.rs` near `:4070`)** already requests the library summary
     again when a numbered batch commits (`refresh |= result.is_ok()`), so the disk row gets the
     new name then. The first answer may be dropped if the commit comes before it
     (`number == library_catalog_number`, near `:4514`); the second answer shows the letters
     and the name, which is accepted.
  3. **Settings ▸ Catalog's places (`main.rs`).** `catalog_places` can be rebuilt from `roots()`
     before the `SeeVolume` batch commits and is then kept. `Loupe` gets a field
     `catalog_volumes_write_pending: Option<u64>`, set from `see_volumes`' number by its three
     callers (near `:2753`, `:4107`, `:13522`); `poll_catalog` sets `catalog_places = None` when
     that number is reported, as it does for `catalog_root_write_pending` (near `:4074`). The
     callers are otherwise unchanged: the summary asked for at once still comes.
- **Tests to add:**
  - `catalog_shell.rs`: `see_volumes` with one drive with a volume key returns `Some(number)`,
    and a poll until the batch commits reports that number in `batches`; with no drive with a
    volume key it returns `None` and `has_pending_writes()` is false.
  - `main.rs`: after `LibraryAction::Refresh` and the `SeeVolume` batch's commit,
    `catalog_places` is `None` again (set it to `Some` before the commit).
- **Existing test changed (owner's decision, this sort; allowed, not a rewrite under rule 5):**
  `opening_and_drive_refresh_request_rows_on_the_worker_without_a_see_volume_repeat`
  (`main.rs` near `:25874`) is renamed
  `opening_and_drive_refresh_request_rows_again_after_the_see_volume_batch`; its last assertion
  (near `:25901`) becomes `first + 2`. Its check `has_pending_writes()` right after Refresh (near
  `:25895`) now holds only when `read_drives()` gives a drive with a volume key: the test checks
  that first and, without one, prints "Skipped: no drive with a volume key" and returns, as
  `photos()` does (near `:26300–26313`). Nothing else in it changes.
- **Not in this task:** the disk row's text and icon (T510); the section's own Refresh Catalog
  item, which does not read the drives.
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–12. No new dependency. No text the user
  sees changes.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from the backlog sort after K6c's hand check (owner, 2026-12-10: no known limit stays). Cold read: it reverses T500's rule (no new summary after `SeeVolume`), so T500's test is named as changed, with a skip when no drive has a volume key; "a change" is a non-empty list; `catalog_places` is also cleared when the batch commits (point 3, `main.rs` now changes code, not only tests); the first answer may be dropped, accepted |
| 2026-12-11 | Ready for review | Numbered volume writes refresh the library summary on commit and clear cached catalog places when the batch is reported. The ordinary check passed, and both drive Refresh tests ran without skipping.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD e8a0422e9c2c742741cea3d4d2cffafa964bcdd2<br>Tested state: files 7346195a74bc7b28a15770a5faed6a7e2a1efb2aa67ce23cfc518ad258fbcf56<br>Tested state at end:<br>Tested state: HEAD e8a0422e9c2c742741cea3d4d2cffafa964bcdd2<br>Tested state: files 7346195a74bc7b28a15770a5faed6a7e2a1efb2aa67ce23cfc518ad258fbcf56<br>Tested state: unchanged during the run |
| 2026-12-11 | Done | Review: the diff matches points 1–3 and both tests asked for; only the named files changed; T500's test changed only as the task allowed (the skip is placed after its opening part, so that part still runs everywhere). The `main.rs` test opens with `turn_on()`, so the Refresh batch is the only write and the test fails without the fix. Reviewer's `.\tools\check.ps1`: all OK, 3990 passed, 138 ignored, 0 failed, no clippy warnings; same tested state (HEAD e8a0422, files 7346195a…); both drive Refresh tests ran. Noted, not leftovers: the skip checks only for a volume key, not a key shared by two drives (rare; the test then fails instead of skipping); a second Refresh that finds no change drops the first batch's number (places were already cleared at Refresh). Leftovers: none (the known limit was removed at the backlog sort). Change log: one line under Fixed |
