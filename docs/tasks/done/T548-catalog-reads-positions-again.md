# T548. The catalog reads its images with a position again (schema 5) — Done

- **Why:** ADR 0028 L1-Q3: the catalog takes the same order as the rest of RawStride and reads its
  images again (ADR 0030 K-Q29). T546 changed the catalog's order (`catalog_values.rs`); rows read
  before still hold the old one. Only rows with a position can be wrong: no new order gives a
  position to an image that had none, since the old order looked at every place the new one
  does (and more). A row whose position was only in a later entry of Location Created loses it.
- **Crates:** `rawstride-catalog`, `rawstride` (a test only). **Files:**
  `crates/rawstride-catalog/src/schema.rs`, `crates/rawstride-catalog/src/tests.rs`,
  `crates/rawstride/src/catalog_scan.rs` (a test only), `docs/test-inventory.md`.
- **Model:** Opus — two crates; a migration whose effect is seen only through the change check
  of another crate.
- **What:** (find functions by name; line numbers move)
  1. **A fifth migration (`schema.rs`).** `MIGRATIONS` gets
     `UPDATE images SET sidecar_size = 0, sidecar_mtime = NULL WHERE latitude IS NOT NULL;` and
     `SCHEMA_VERSION` becomes 5. `size` and `mtime` are not touched: the thumbnails are compared
     with them (ADR 0030 K6b), and an image's thumbnail is not to be made again. The comment
     above the migration says why it is there (ADR 0028 L1-Q3) and how it works: the change
     check (`changed` in `catalog_scan.rs`) counts a stamp with only one of
     `sidecar_size`/`sidecar_mtime` as changed, and reads the image at its next check.
  2. **The test that expects version 4**
     (`schema_three_migration_preserves_images_and_starts_without_a_last_import`) is updated to
     the new version because the schema changed, not because of a fault; say so in the report.
- **Tests to add:**
  - `rawstride-catalog`: a version 4 catalog with three images (one with a position and a
    sidecar stamp, one with a position and no sidecar, one without a position) migrates to 5:
    the first two get `sidecar_size = 0` and `sidecar_mtime = NULL`, the third is unchanged;
    every other column of all three is kept, `size` and `mtime` among them. Build the version 4
    catalog with `migrate_with(&MIGRATIONS[..4], …)` and the same index-creating closure as the
    existing schema three test.
  - `catalog_scan.rs`: a listed JPEG without a sidecar whose stored stamp is
    (`sidecar_size = Some(0)`, `sidecar_mtime = None`) is changed, and so is a RAW with a sidecar
    and the same stored stamp.
- **Not in this task:** when the read happens: at the root's next change check, at low priority,
  as every changed image (ADR 0030 K3); an image on a disk that is not connected is read when the
  disk is back. A RawStride older than this task refuses a version 5 catalog as it refuses every
  newer one; that goes to `known-limits.md` at Done.
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-13 | Blocked | Added (waits for T547) |
| 2026-12-13 | Blocked | Cold read: the claims hold (the change check, the stamp read, the thumbnails, RawStride's own writes read through `CatalogValues`); the test's build of a version 4 catalog and "every other column" written out. A row read again keeps its thumbnail unless its orientation reads differently; nothing to change |
| 2026-12-13 | Open | T547 is done; the cold read and the chain review (T546's log) are done |
| 2026-12-13 | Ready for review | Added the schema 5 migration and tests for row preservation and the next change check. All checks OK (4293 passed, 141 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD efc3c411ede74647828da5d30289d8fd0d4d6ab3`<br>`Tested state: files e3d0d53e44e914b58afc4095889c1879155654eb3a2053f5e22654ae2ca27289`<br>`Tested state at end:`<br>`Tested state: HEAD efc3c411ede74647828da5d30289d8fd0d4d6ab3`<br>`Tested state: files e3d0d53e44e914b58afc4095889c1879155654eb3a2053f5e22654ae2ca27289`<br>`Tested state: unchanged during the run` |
| 2026-12-13 | Done | Review: the migration, its comment and the tests are as the task says; nothing to change. `schema_three_migration_preserves_images_and_starts_without_a_last_import` expects version 5 because the schema changed, and its row reader is now shared with the new test. The reviewer's `.\tools\check.ps1` on the agent's tested state (files `e3d0d53e…`), before the document changes: all OK, 4293 passed, 0 failed, 141 ignored, no clippy warnings. No ignored run: the task names none. Independent review (a fresh agent, `reviewing.md` §8.3, two crates): the mechanism is sound, also when interrupted; three findings. (1) "Why" is wrong that only rows with a position can be wrong: the old read did not look at a RAW file's embedded XMP, so one whose only position is in Location Created there has none stored and is not read again. (2) An image that cannot be read during the new read loses its values in the catalog, as any changed image (K-Q35). (3) A disk that is back is read at the next check, not at once; corrected in `CHANGELOG.md`. The owner accepted 1 and 2 as known limits; the code is unchanged. The decisions are in ADR 0028 L1-Q3 and ADR 0030 K-Q29. Leftovers: `known-limits.md`, "The catalog and its search" (an older RawStride refuses the catalog; findings 1 and 2). `CHANGELOG.md`: the new read added to the line on the position's order. The hand check comes after T552 |
