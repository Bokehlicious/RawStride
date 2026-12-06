# T465. Catalog: an import into a catalog folder adds its images (ADR 0030 K3f) — Done

- **Why:** ADR 0030 §3.4 and K-Q38: an import into a place inside a catalog folder hands its
  verified files to the catalog at once, so they are found without waiting for the next change
  check. T463's `CatalogIndex::add_files` reads given files; this task finds, for an import, which
  of its placed images lie in a catalog folder and hands them over. Last of six tasks: T460 → T461
  → T462 → T463 → T464 → T465.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/main.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — the cold read found contradictions with the code (the import knows no drives,
  paths in the form's spelling), and the work feeds T463's running threads.
- **What:**
  1. **Once per import** (`main.rs`): the `Loupe` gets `import_catalog: Option<ImportCatalog>`, a
     small private struct holding the import's destination as a catalog sees it: its `volume_key`,
     its stored path (the disk's spelling, from the volume's root), its directory as the import
     writes to it (`self.import_destination`), and the catalog folders on that volume as
     `IndexRoot`s (connected ones only). It is made at the import's **first**
     `ImportEvent::Placed`, in the event loop, only when the catalog's state is `Open` (not at
     `Planned`: the destination folder may not exist before the first copy, and `catalog_place`
     needs it to exist; a field remembers that this import has been looked at, so a refusal is
     not tried again at each `Placed`):
     `catalog_volumes::catalog_place(destination)` once (one disk call per import, not per image;
     a refusal, for example a network drive or a relative path, gives no `ImportCatalog`, and the
     next Update Catalog finds the images), then `read_drives()` once and the catalog's
     `roots()` with `root_state` (only `Connected`; a disk in `Conflict` is skipped, K-Q21). It is
     cleared where `import_tabs` is: at `ImportEvent::Done` and when the import worker
     disconnects.
  2. **At each `ImportEvent::Placed { images, .. }`**, in the event loop (not inside
     `import_placed`, which returns early without `import_tabs`): with an `ImportCatalog`, for each
     image, its folder's stored form is the destination's stored path joined with `\` to the
     image's parent's path below the destination directory (`Path::strip_prefix` of the import's
     own paths; those subfolders were named by the import, so their spelling is the disk's); an
     image whose parent does not lie under the destination directory is skipped. The catalog
     folder it lies in is the stored root on the same volume whose path the stored folder equals
     or `lies_under` (`catalog_volumes`); an image under no catalog folder is skipped. The rest are
     given to `catalog_index.add_files(root, files)` grouped by root, with `(stored folder, path)`
     per file. Nothing here waits for a read, so the import is not slowed.
  3. The run this starts shows T464's Tasks row and status part and greys the Catalog menu's
     commands while it lasts; that is intended (T464 point 2). While the index is paused, the
     import's images wait for Resume (T463). In a second RawStride window (the catalog `InUse`,
     K-Q26) nothing is handed over; the next Update Catalog finds the images.
- **Tests to add** (`main.rs`'s test module, `#[cfg(windows)]` since `catalog_place` and
  `read_drives` do nothing elsewhere; a `Loupe` built as T464's tests build one, with a test
  `CatalogShell` and a `CatalogIndex` over a fake `CatalogReads`; the two steps called through
  the functions the event loop calls for `Planned` and `Placed`, with an `egui::Context` as the
  existing import tests make one; skipped with a message when the test's drive has no volume
  key):
  1. A destination inside a catalog folder that does not exist at `Planned` and is made before
     the first `Placed` (as the import makes it), then a `Placed` of one image in a subfolder: the
     image is stored with its folder in stored form.
  2. A destination typed in another case than the disk's (`photos` for `Photos`): the stored
     folder has the disk's spelling.
  3. A `Placed` of one image under a catalog folder and one outside every catalog folder: only the
     first is stored.
  4. The catalog `Off`: no `ImportCatalog`, nothing started. After `Done`, `import_catalog` is
     `None`.
- **Not in this task:** "Last Import" (K6); the watcher of open folders (K4, K-Q38); RawStride's
  own writes (K4).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency. `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: rewritten. `add_files` and its queue moved to T463, so this task is `main.rs` only; the drives, the destination's place and the roots read once per import at `Planned` and cleared at `Done` and on a disconnect; each image's folder built from the destination's disk spelling, not the form's; the code in the event loop, not after `import_placed`'s early return; the visible run said as intended; tests Windows-only, through the event loop's functions |
| 2026-12-06 | Blocked | Chain review: the destination looked up at the first `Placed`, not at `Planned` (the folder may not exist yet; test 1 makes it late); a paused index and a second window said |
| 2026-12-06 | Open | T464 is Done. Changed there in its review: the empty tab keeps its status parts with the catalog part last; a write failure from the index or a queued batch is reported once; a paused run asks for no periodic repaint. Three limits went to `known-limits.md`, "The catalog's index", among them that a folder added at Save is read from the draft before its `AddRoot` batch is answered. |
| 2026-12-06 | Ready for review | `ImportCatalog` made at the first `Placed` (`import_catalog_place`), images handed over by `import_catalog_files` and `add_files` in `import_shot_placed`, cleared in `import_ended` (`Done`, disconnect); four Windows tests. `check.ps1` all OK, 3707 passed, 135 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d2f9ad9ea33907bdf3452499f45200196aca7f40, files 220168962d87db7c00236b1203df5238b3f793c5b67d127800b837d8bdc82365, unchanged during the run |
| 2026-12-06 | Open | Review: sent back (owner). Reviewer's `check.ps1` all OK, 3707 passed, 135 ignored, 0 failed; the four tests ran. Left: (1) the catalog turned off during an import (Settings, `catalog_index.stop()` and `turn_off`) leaves `import_catalog` set, so the next `Placed` calls `add_files`, which starts a run and its disk reads, stopped only at the next `poll_catalog` (`stop_if_catalog_failed`); the same when the catalog becomes `InUse` or fails during the import. `import_shot_placed` hands nothing over unless `self.catalog.state()` is `Open` at that `Placed`, not only at the first. Add a test in the same module: an import whose first `Placed` is handed over, the catalog then turned off, then a second `Placed`: `catalog_index.running()` stays false and the second image is not stored. Update `docs/test-inventory.md`. Kept for the Done row (reviewer, `known-limits.md`, "The catalog's index"): a subfolder below the destination that already exists in another case than the one the import names is stored in the import's spelling, not the disk's, until the next Update Catalog. |
| 2026-12-06 | Ready for review | Review point (1): `import_shot_placed` hands images over only while `self.catalog.state()` is `Open` at that `Placed`; new test `a_catalog_turned_off_during_an_import_gets_none_of_its_later_images` (first `Placed` stored, the catalog turned off through `save_catalog_page`, a second `Placed`: no run, the second image not stored); `docs/test-inventory.md` 2111. `check.ps1` all OK, 3708 passed, 135 ignored, 0 failed. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD d2f9ad9ea33907bdf3452499f45200196aca7f40, files b57c4e1ec73bb7b0f5c444d9ff73ccac47ddc665bc9501fbde9a2040a80e4ffb, unchanged during the run |
| 2026-12-06 | Done | Review: sent back once (the catalog turned off, in use or failed during an import: nothing handed over at a later `Placed`; one test added). Reviewer's `check.ps1` all OK, 3708 passed, 135 ignored, 0 failed, no clippy code warnings. Leftover: an import's subfolder that exists in another case is in `known-limits.md`, "The catalog's index". CHANGELOG.md line; plan K3 row: T460–T465 done, awaiting the owner's hand check. |
