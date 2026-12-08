# T472. Catalog: schema 3, the filter's texts kept normalised and the turn kept (ADR 0030 K5b) — Done

- **Why:** ADR 0030 K-Q54, K-Q60 and K-Q63 (decided by the owner 2026-12-07, §5.5): a catalog
  tab's filter runs in one SQL query and gives a folder tab's hits. A folder tab compares each
  text with `rawstride_core::normalized_text` (case ignored, å, ä and ö kept apart); SQLite's
  `LOWER()` and `NOCASE` know only ASCII, and the bundled SQLite has no Rust functions (the
  `rusqlite` feature `functions` is off). So the catalog keeps every text a filter row compares,
  normalised in Rust, beside the text as written. The same schema change keeps the image's XMP
  turn (the owner, 2026-12-07, writing K5's tasks: a catalog tab shows a turned image turned
  without reading the file; images read before schema 3 have no turn until they are read again)
  and, for the same reason, the XMP capture time as read (a catalog tab's inspector shows a
  corrected time as a folder tab's does).
  Second of eleven tasks: T471 → **T472** → T473 → … → T479.
- **Crates:** `rawstride-catalog` (and one line in `rawstride`). **Files:**
  - `crates/rawstride-catalog/src/schema.rs`;
  - `crates/rawstride-catalog/src/writer.rs`;
  - `crates/rawstride-catalog/src/record.rs`;
  - `crates/rawstride-catalog/src/reader.rs`;
  - `crates/rawstride-catalog/src/tests.rs`;
  - `crates/rawstride-catalog/tests/measure.rs` (the new field in its records only);
  - `crates/rawstride/src/catalog_index.rs` (`orientation: None` and `xmp_capture_time: None`
    in the record it builds; T473 fills them);
  - `docs/test-inventory.md`.
- **Model:** Opus — a schema migration with a fill in Rust inside its transaction, on a catalog
  the owner already holds (about 180,000 images).
- **What:**
  1. **Schema 3** (`schema.rs`): `SCHEMA_VERSION = 3`; a third entry of `MIGRATIONS`:
     ```sql
     ALTER TABLE images ADD COLUMN orientation INTEGER CHECK (orientation BETWEEN 1 AND 8);
                                           -- the XMP turn (tiff:Orientation), NULL none or not read
     ALTER TABLE images ADD COLUMN xmp_capture_time TEXT;
                                           -- XMP exif:DateTimeOriginal as read, NULL none or not read
     CREATE TABLE image_values (           -- every text a filter row compares (ADR 0030 K-Q63)
       image_id INTEGER NOT NULL REFERENCES images(id) ON DELETE CASCADE,
       field TEXT NOT NULL CHECK (field IN ('file_name', 'file_type', 'camera', 'lens', 'title',
         'headline', 'description', 'keywords', 'person_shown', 'creator', 'copyright_notice',
         'city', 'country', 'location')),
       position INTEGER NOT NULL,
       text TEXT NOT NULL,                 -- as written, trimmed
       normalized TEXT NOT NULL,           -- rawstride_core::normalized_text(text)
       PRIMARY KEY (image_id, field, position)
     ) WITHOUT ROWID;
     CREATE INDEX image_values_field ON image_values(field, normalized);
     ```
  2. **What a record puts in `image_values`** (`writer.rs`, a function used by `store_record`
     and by point 4): per field, in this order, each text trimmed, blank ones left out, positions
     from 0 per field: `file_name` the file name; `file_type`, `camera`, `lens`, `headline`,
     `city`, `country`, `location` their column's text; `title`, `description` and
     `copyright_notice` the shown text first, then the other languages in their order (as
     `language_texts`); `keywords` the list's entries in order, an entry equal to an earlier one
     (exact text) left out, as `image_keywords` keeps each keyword once; `person_shown` and
     `creator` the list's entries in order. The function takes `&ImageRecord`. So
     an image's texts per field are the ones `ImageValues::texts` compares in a folder tab
     (`FilterValues` holds every language of a text, K-Q30). `normalized` is
     `rawstride_core::normalized_text` of the text. `store_record` clears the image's rows and
     writes them anew, as it does `image_texts`.
  3. **The turn and the XMP capture time** (`record.rs`, `writer.rs`, `reader.rs`): `ImageRecord`
     gets `pub orientation: Option<u16>` (1–8, the XMP turn; `None` when the file has none or it
     was not read) and `pub xmp_capture_time: Option<String>` (the XMP capture time as
     `CatalogValues::xmp_capture_time` holds it, the form the metadata cache keeps; `None` when the
     file has none or it was not read; a blank text is stored as `NULL`). `clear_invalid` clears
     an orientation outside 1–8 and names `"orientation"`. The upsert writes both; `Reader::image`
     reads both. Every `ImageRecord { … }` literal in the files above gets the fields (`None`
     where nothing else is meant). A catalog tab needs the XMP time as it is, not only
     `capture_time`: the inspector shows it, and a folder tab's metadata cache keeps it
     (`mark_ready`).
  4. **The fill of an existing catalog** (`schema.rs`): `migrate_with` gets a third parameter,
     `after: &dyn Fn(&Transaction<'_>, i64) -> Result<(), CatalogError>`, called inside the
     migration's transaction after each migration's SQL with the version it reached (before
     `PRAGMA user_version` is set); an error from it becomes `MigrationFailed { from, to, message }`
     as an SQL error does. `open_write` passes `fill_values`, which acts only for version 3: it
     fills `image_values` for every image already stored. Per image, in `images.id` order, it
     builds an `ImageRecord` from the stored rows (the columns; the keywords in `k.text COLLATE
     BINARY` order, as `Reader::image` reads them; `image_texts` and `image_languages` by
     `position`) and writes point 2's rows for it; the insert statement is prepared once. A
     catalog from version 1 or 2 is filled; a new catalog has no images. The existing tests pass a
     closure that does nothing; the failed-fill test passes one that returns an error (that is the
     test hook). A failure rolls the whole migration back, as K-Q18 says (the catalog stays at its
     old version and is refused as `MigrationFailed`). No image is read from disk; `orientation`
     and `xmp_capture_time` stay `NULL` for every image already stored.
  5. **Comments:** the comment in `search_text` names `rawstride_core::filter::SEARCH_FIELDS`
     (T471) instead of the shell's file.
- **Tests to add** (`tests.rs`):
  - a new catalog is at version 3 with both new parts (`image_values` and `images.orientation`);
  - an upsert writes `image_values` per point 2: a record with every text field, a title in two
    languages, two keywords, a blank keyword and an `ÅSA` city gives the expected rows in order,
    `normalized` `åsa`; a second upsert of the same image with fewer texts leaves only its rows;
    a remove and a root removal leave no rows (the cascade);
  - `orientation` 6 and `xmp_capture_time` `2024:02:03 04:05:06` are written and read back; an
    orientation of 9 or 0 is cleared by `clear_invalid`; a blank XMP time is read back as `None`;
  - a version-2 catalog with two images, made as the existing tests make an older catalog (the
    SQL of `MIGRATIONS[0]` and `[1]` run directly, `user_version` 2, the rows inserted by hand
    with SQL, since a `Writer` would migrate to 3; keywords unique and in byte order) is migrated
    to 3 by `Writer::start`: each image's `image_values` rows equal those an upsert of the same
    record writes, and `orientation` and `xmp_capture_time` are `NULL`;
  - a fill that fails (`migrate_with` called with a closure that returns an error for version 3)
    leaves the catalog at version 2 with no `image_values` table, refused as `MigrationFailed`.
  The existing tests that name version 2 as the latest are updated: `schema_one_migrates_with_its_image_intact`
  (it now reaches 3) and `reopening_schema_two_preserves_schema_and_data` (renamed for version 3);
  say in the log what changed in each.
- **Not in this task:** reading the turn from the file (T473); the query (T474); a full re-read
  for the images stored before schema 3 (the owner runs Read Every Image Again… when it suits);
  the migration's time on a large catalog (T479 measures it). A limit for `known-limits.md` at
  Done: the catalog keeps one value of Headline, City, Country and Location, and of a Title,
  Description or Copyright Notice stored as a plain list rather than in languages (K3,
  `catalog_values.rs`), where a folder tab keeps every value, so a filter row on the second value
  of such a list finds the image in a folder tab and not in a catalog tab. Two more limits at
  Done: the migration runs when the catalog is turned on at start (`turn_on`, on the window
  thread), so the first start after the update holds the window for the time T479 measures; and
  a catalog at schema 3 is refused by an older RawStride (0.10.0 and before: `NewerSchema`).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency, no change of any `Cargo.toml`, no `rusqlite` feature. No user-visible text.
  `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T471 |
| 2026-12-07 | Blocked | Cold read: `migrate_with` takes only SQL, so point 4 names an `after` closure (the fill for version 3, a do-nothing closure in the tests, an erring one as the failure hook); the fill rebuilds an `ImageRecord` per image with keywords in byte order, and point 2 drops repeated keywords, so an upsert and the fill agree; the version-2 catalog of the test made with raw SQL; the two tests that name version 2 named; a known limit added (one value of Headline, City, Country, Location in the catalog, all in a folder tab) |
| 2026-12-07 | Open | T471 done: the filter model is in `rawstride-core` (`rawstride_core::filter`, `SEARCH_FIELDS` public) |
| 2026-12-08 | Ready for review | Added five schema 3 tests. `schema_one_migrates_with_its_image_intact` now reaches schema 3 and checks the backfilled values. Renamed `reopening_schema_two_preserves_schema_and_data` to `reopening_schema_three_preserves_schema_and_data` and added a check that reopening preserves filter values. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state: HEAD e92b2d6f78bcecfbf5e7e13c7c4015b5b163b69c<br>Tested state: files cea80d808d7930da88ceff0e2ab96c3e903dc3d253c0330c7975cf5b8cc6f503<br>Tested state: HEAD e92b2d6f78bcecfbf5e7e13c7c4015b5b163b69c<br>Tested state: files cea80d808d7930da88ceff0e2ab96c3e903dc3d253c0330c7975cf5b8cc6f503<br>Tested state: unchanged during the run |
| 2026-12-08 | Reviewed | Review: every point of What and every test of Tests to add is there; `git diff --stat` shows only the named files; `docs/tasks/` changed only in status and log. Beyond the text: `Reader::image` and the fill share `IMAGE_SELECT` (`i.*`), `read_image` and `ImageLists`, so the fill reads an image as `Reader::image` does. The reviewer's `check.ps1` all OK on the same files hash as the agent's run. Independent review (`/code-review`, the owner's yes; two crates): no bug, four nits, none changed: (1) an orientation outside 1–8 not cleared fails the batch on the CHECK, as `stars` does; `catalog_index.rs` calls `clear_invalid` (noted in T473); (2) keyword positions follow the file's order after an upsert and byte order after the fill (accepted at the cold read; noted in T474); (3) keywords that differ only in spaces give two equal rows, as `image_keywords` keeps them (the task's "exact text"; noted in T474); (4) `ImageLists::read_into` appends `other_languages` rather than replacing them, harmless with today's fresh records (`known-limits.md`) |
| 2026-12-08 | Done | `.\tools\check.ps1` all OK: 3,765 passed, 135 ignored, 0 failed (before plus five); no clippy warnings. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run`. Leftovers: the task's three limits (one value of a plain list in the catalog; the migration on the window thread at the first start; schema 3 refused by 0.10.0 and before) and nit 4 in `known-limits.md` under "The catalog's filter values (ADR 0030 K5)"; nits 1–3 as log rows in T473 and T474. `CHANGELOG.md`: the upgrade line names schema 3 |
