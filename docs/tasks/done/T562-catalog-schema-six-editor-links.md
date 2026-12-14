# T562. ADR 0030 K8a: schema 6, the editor links and the export's preserved name — Done

- **Why:** ADR 0030 step K8a (§5.9, K-Q134, K-Q138, K-Q139; decided by the owner 2026-12-13 and
  2026-12-14). The catalog keeps, per image, the edit files and exports its editor profiles find
  (ADR 0029 §2.1, §2.3.1), and per export its `xmpMM:PreservedFileName`, which confirms or breaks
  the link (ADR 0029 §2.2, P-Q26). This task is the catalog's part: the schema, the changes, the
  writer and the reader. The links are counted by T563 and T564; K8b uses them in a catalog tab.
  The chain: T562 → T563 (the links counted from a listing) → T564 (the index) → T565 (the page
  Catalog's line); each Blocked until the one before is Done.
- **Crates:** `rawstride-catalog`. **Files:** `crates/rawstride-catalog/src/schema.rs`,
  `crates/rawstride-catalog/src/record.rs`, `crates/rawstride-catalog/src/writer.rs`,
  `crates/rawstride-catalog/src/reader.rs`, `crates/rawstride-catalog/src/lib.rs`,
  `crates/rawstride-catalog/src/tests.rs`, `docs/test-inventory.md`.
- **Model:** Opus — a schema migration and the writer's batch; the rows are what K8b's queries
  join on.
- **What:** (find functions by name; line numbers move)
  1. **A sixth migration (`schema.rs`).** `MIGRATIONS` gets, and `SCHEMA_VERSION` becomes 6:
     ```sql
     ALTER TABLE images ADD COLUMN preserved_name TEXT;
                          -- XMP xmpMM:PreservedFileName: NULL not read (a row from before
                          -- schema 6, an image that could not be read, or read again and its
                          -- value not yet stored), '' read and absent
     ALTER TABLE roots ADD COLUMN link_profiles TEXT;
                          -- the editor profiles the folder's links were last counted with,
                          -- NULL never counted (K-Q139)
     CREATE TABLE editor_links (            -- what an editor profile found beside an image
       image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
       position INTEGER NOT NULL CHECK (position >= 0),  -- the program's place in the list
       program TEXT NOT NULL,               -- the program's name in Settings
       edit_file TEXT,                      -- relative to the image's folder, `\` separated
       edit_mtime INTEGER,                  -- nanoseconds since 1970-01-01 UTC, NULL unknown
       export_file TEXT,                    -- relative to the image's folder, `\` separated
       export_mtime INTEGER,                -- nanoseconds since 1970-01-01 UTC, NULL unknown
       CHECK (edit_file IS NOT NULL OR export_file IS NOT NULL),
       PRIMARY KEY (image_id, position)
     ) WITHOUT ROWID;
     CREATE INDEX editor_links_export ON editor_links(export_file);
     ```
     The comment above the migration says what it is for (ADR 0030 §5.9, K-Q134) and that the
     existing rows keep `preserved_name` NULL: T563 and T564 read an export again once when its
     value was never read, so no other image is read again. The index serves K8b's question
     "is this image a linked export of an image in its folder" (`export_file` holds the file
     name alone for an export in the image's own folder).
  2. **The types (`record.rs`, exported from `lib.rs`).** `ImageRecord`, `StoredStamp` and
     `RootRow` are **not** changed: they are built in many places of `rawstride`, outside this
     task. New:
     ```rust
     pub struct EditorLink {
         pub position: u16,
         pub program: String,
         pub edit_file: Option<String>,
         pub edit_mtime_ns: Option<i64>,
         pub export_file: Option<String>,
         pub export_mtime_ns: Option<i64>,
     }
     pub struct StoredLinks { pub folder: String, pub file_name: String, pub links: Vec<EditorLink> }
     ```
     (`Debug, Clone, PartialEq, Eq`), each list in `position` order.
  3. **Three changes (`record.rs`, `writer.rs`).**
     - `Change::SetPreservedName { volume_key, folder, file_name, name: String }` stores the
       value read (`""` when the image was read and has none). T564 sends it right after the
       image's `Upsert`, in the same batch.
     - `Change::SetLinks { volume_key, folder, file_name, links: Vec<EditorLink> }` replaces
       every link of that image with `links` (an empty list removes them).
     - `Change::SetRootProfiles { volume_key, path, profiles: String }` sets the catalog
       folder's `link_profiles`.
     - Each checks its `volume_key` with `validate_volume_key`, as `SetMissing` and
       `RemoveMissing` do. Two links with the same `position` in one `SetLinks` break the
       primary key and fail the batch, as a bad value does; T563 never makes them.
     - An image or catalog folder without a row is left as it is by all three: no row is made,
       and it is not an error (the row may have been removed after the values were counted). A
       link with neither file is refused by the table's check, as a bad value is today; T563
       never makes one. None of them counts in `WriteReport`'s `upserted`, `removed` or
       `missing_changed`.
  4. **The upsert (`writer.rs`).** `upsert_image` sets `preserved_name` to NULL, on insert and on
     a conflict: an image read again has an unknown value until its `SetPreservedName` follows
     (an image that could not be read never gets one). It keeps the image's `id`, so its links
     stay: the links are removed only by `SetLinks` or with the image's row (`Remove`,
     `RemoveMissing`, `RemoveRoot`); `MoveFolder` and `MoveVolume` keep them. A root's
     `link_profiles` is likewise kept by `MoveFolder` and by a second `AddRoot` (`DO NOTHING`).
  5. **The reader (`reader.rs`).**
     - `pub fn links(&self, volume_key: &str, root: &str) -> Result<Vec<StoredLinks>,
       CatalogError>` and `pub fn folder_links(&self, volume_key: &str, folder: &str)`, with the
       same path filters and order as `stamps` and `folder_stamps` (`path_under_root(":path")`
       and `f.path = :path`), only images with a link, each image's links grouped into one
       `StoredLinks` in `position` order; both return `Result<Vec<StoredLinks>, CatalogError>`.
     - `pub fn unread_preserved(&self, volume_key: &str, root: &str) -> Result<Vec<(String,
       String)>, CatalogError>` and `pub fn folder_unread_preserved(…, folder: &str)` with the
       same return type: the
       `(folder, file name)` of every image under the path whose `preserved_name` is NULL and
       which is not `unreadable` (Missing ones included), in the same order.
     - `pub fn root_profiles(&self) -> Result<Vec<(String, String, Option<String>)>,
       CatalogError>`: each catalog folder's volume key, path and `link_profiles`, in `roots()`'s
       order.
     - `IMAGE_SELECT` (`i.*`) and `read_image` also serve the version 3 backfill in `schema.rs`
       (`backfill_values`), which runs before the new column exists; they do not read it, and a
       version 2 catalog still migrates (the test below).
  6. **The tests that expect version 5**
     (`schema_three_migration_preserves_images_and_starts_without_a_last_import` and
     `schema_four_migration_marks_only_images_with_positions_for_rereading`) are updated to the
     new version, and the full `images` rows they compare after the migration (`image_rows`)
     get a NULL for the new `preserved_name` column. Both changes come from the schema change,
     not from a fault; name each test in the report.
- **Tests to add:**
  - A version 5 catalog (built with `migrate_with(&MIGRATIONS[..5], …)` and the same callback
    that `schema_four_migration_marks_only_images_with_positions_for_rereading` uses to make
    `image_values_field` at version 3, since `fill_values` is private) with two images (one
    `unreadable`) and a root migrates to 6: every column of both images is kept, with
    `preserved_name` NULL added; `unread_preserved` gives the readable one only;
    `root_profiles` gives the root with `None`; `editor_links` is empty and has its index.
  - A version 2 catalog through the version 3 backfill: the existing
    `schema_two_migration_fills_the_same_values_as_upsert` already migrates 2 → the current
    version and covers it; no new test.
  - `SetLinks`: two links written for an image, read back by `links` and `folder_links` in
    `position` order; written again with one link, then with none; for an image without a row:
    nothing written, no error, the batch's other changes written; an upsert of the image keeps
    its links; `Remove` of the image removes them; `MoveFolder` of its folder keeps them under
    the new path.
  - `SetPreservedName`: after an upsert the image is in `unread_preserved`; after
    `SetPreservedName` with `"IMG_1.ARW"` or `""` it is not; after another upsert it is again;
    for an image without a row nothing happens.
  - `SetRootProfiles` sets the value read by `root_profiles`; a folder not in `roots` changes
    nothing.
- **Not in this task:** counting the links and reading the value (T563, T564); anything shown
  (T565, K8b, K8c). A RawStride older than this task refuses a version 6 catalog, as it refuses
  every newer one (`known-limits.md` at Done, as after T548).
- **Rules:** `AGENTS.md`; `README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (waits for the cold reads and the chain review) |
| 2026-12-14 | Blocked | Cold read: the named files are enough (the only exhaustive `match` on `Change` is `apply_batch`; `read_image` reads by name; the upsert keeps the id; links follow the cascade). Written out: the two version 5 tests also get a NULL column in their compared rows; the test's callback for `image_values_field`; the existing version 2 test covers the backfill, so no new one; `validate_volume_key` on the new changes; two links with the same position fail the batch; `link_profiles` kept by `MoveFolder` and a second `AddRoot`; the reader functions' return types and grouping. Seen, not this task's: the ignored `tests/measure.rs` builds a schema 2 catalog by dropping objects and is already out of step at version 5 |
| 2026-12-14 | Blocked | Chain review (T562–T565): fixed in the texts: (1) T564, two counts of one folder waiting together are settled by a plan number, not the drain's order; the links read while a `SetLinks` is still on its way are accepted; no signature after a failed batch; (2) T565's line only for a stored value that differs and only for connected folders, and T564 writes the signature even with uncertain images, so Update Catalog can always clear it; (3) T564, an original moved by RawStride loses its links with its row (right for the export, P-Q8; the edit file's link comes back at the next check); (4) T563, "uncertain" uses `lies_under`; positions count every program; `time_ns`'s file. For K8b (not this chain): whether a catalog tab hides an export in a subfolder, which a search finds as an image (K-Q135 does not say); P-Q26's comparison done in Rust, since SQLite's `NOCASE` folds ASCII only; links of a Missing original ignored (K-Q140). The narrower re-read (only exports never read, not every image) is put to the owner |
| 2026-12-14 | Open | The owner approved the narrower re-read, written in ADR 0030 §5.9; the cold reads and the chain review are done |
| 2026-12-14 | Ready for review | Added schema 6, transactional editor links, preserved names and root profile signatures, with six new tests. The ordinary check passed all steps (4394 passed, 144 ignored by default, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 5495dc0de2dfd3f1950b2f568aa5c8c2c7f59a37`<br>`Tested state: files a5ca74f043f30f7af0b9253f60d1d42f03e0e2b67301662e12833213235df734`<br>`Tested state at end:`<br>`Tested state: HEAD 5495dc0de2dfd3f1950b2f568aa5c8c2c7f59a37`<br>`Tested state: files a5ca74f043f30f7af0b9253f60d1d42f03e0e2b67301662e12833213235df734`<br>`Tested state: unchanged during the run` |
| 2026-12-14 | Done | Review: the migration, the three changes, the upsert and the reader follow points 1–6; `MoveFolder`, `MoveVolume` and a second `AddRoot` update rows in place, so links and `link_profiles` stay; the two version 5 tests are changed only as point 6 says. Reviewer's `check.ps1` all OK (4,394 passed, 144 ignored, 0 failed; no clippy warnings). Leftovers: an older RawStride refuses schema 6 (T548's item in `known-limits-accepted.md`, updated); the ignored migration measurement in `tests/measure.rs` is out of step with the schema (its row in `docs/test-inventory.md`). No change log line: nothing is shown yet, and T548's unreleased line already says that an older RawStride cannot open the catalog. |
