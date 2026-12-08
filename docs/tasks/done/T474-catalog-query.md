# T474. Catalog: a tab's filter and sort as one query, with the common test cases (ADR 0030 K5d) — Done

- **Why:** ADR 0030 §3.6, K-Q54, K-Q55, K-Q57, K-Q58 and K-Q63 (decided by the owner 2026-12-07,
  §5.5): a catalog tab's hit list and every value it filters on come from the catalog in one read,
  with the quick search, the "Filter…" rows and the star and label filter translated to SQL, and
  sorted in SQL as a folder tab sorts. A catalog tab evaluates the same filter in Rust after
  RawStride's own write (K-Q55), so one table of common test cases must give the same hits both
  ways. Hits on a disk that is not connected and Missing images are left out and counted (K-Q57).
  Fourth of eleven tasks: T471 → T472 → T473 → **T474** → T475 → … → T479.
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/query.rs` (new);
  - `crates/rawstride-catalog/src/lib.rs` (the module and its `pub use`);
  - `crates/rawstride-catalog/src/reader.rs` (the quick search's SQL part shared with `search`);
  - `crates/rawstride-catalog/src/query_tests.rs` (new; `tests.rs` is large already);
  - `docs/test-inventory.md`.
- **Model:** Opus — the translation must give the folder tab's hits exactly, for every field and
  condition; it is the core of the catalog search.
- **What:**
  1. **The types** (`query.rs`, `pub`):
     - `pub enum SortBy { Name, Capture, Modified, Type, Rating }` (the shell's `SortKey`, which
       this crate cannot see; T475 maps one to the other);
     - `pub struct Query<'a> { pub filter: &'a rawstride_core::filter::Filter, pub rating: &'a
       rawstride_core::rating_filter::Filter, pub sort: SortBy, pub descending: bool, pub
       connected: &'a [String] }`; `connected` holds the volume keys of the disks connected now;
     - `pub struct Hit { pub volume_key: String, pub folder: String, pub file_name: String, pub
       stars: Option<i8>, pub label: Option<String>, pub orientation: Option<u16>, pub
       xmp_capture_time: Option<String>, pub values: rawstride_core::filter::ImageValues }`;
     - `pub struct Hits { pub hits: Vec<Hit>, pub not_connected: u64, pub missing: u64 }`.
  2. **An image's filter values** (`query.rs`): `pub fn image_values(record: &ImageRecord) ->
     ImageValues`, with both groups set (also for an unreadable image, whose groups are then
     empty: it is found by its name only, K-Q35). Exif: `FileType`, `Camera`, `Lens` as `Text`;
     `FocalLength`, `Aperture`, `ExposureTime`, `Iso` as `Number`; `CaptureDate` as `Date`. IPTC:
     `Headline`, `City`, `Country`, `Location` as `Text`; `Title`, `Description` and
     `CopyrightNotice` the shown text and the other languages, `Text` for one and `List` for more;
     `Keywords`, `PersonShown` and `Creator` as `List`. Blank texts, absent values and numbers
     that are not finite (which the writer stores as `NULL`) are left out. An unreadable image's
     empty groups mean it matches `IsNot` and `HasNo` rows, in SQL and in the model alike; that is
     intended (the catalog read it and found nothing; a folder tab says `Unknown` there). This is the inverse of what `image_record` in the shell (`catalog_index.rs`) stores from
     `exif_values_with_capture` and `CatalogValues`; T475 tests the round trip.
  3. **`Reader::query(&self, query: &Query) -> Result<Hits, CatalogError>`**, in one read
     transaction (as `Reader::image`):
     - **the conditions,** all joined with `AND` in one `WHERE` over `images AS i` (joined to
       `folders` and `volumes`):
       - the quick search: the `search` table's condition `Reader::search` builds today (trigram
         `MATCH` for words of three characters or more, `instr` for shorter ones), moved to a
         function both use that returns the condition with plain `?` placeholders and its values
         in order (to be appended to the statement's other values), as `i.id IN (SELECT rowid
         FROM search WHERE …)`; no condition when the search has no words;
       - each row of `query.filter.rows()`: a text field (`FileName`, `FileType`, `Camera`,
         `Lens`, and the ten IPTC fields) against `image_values` of T472 by its field name:
         `Contains(t)` `EXISTS (… AND instr(v.normalized, ?) > 0)`; `Is(t)` `EXISTS (… AND
         v.normalized = ?)`; `IsNot(t)` `NOT EXISTS (… AND v.normalized = ?)`; `OneOf(ts)`
         `EXISTS (… AND v.normalized IN (?, …))` over the non-blank operands; `HasNo` `NOT EXISTS
         (…)`; every operand passed through `rawstride_core::normalized_text` as the Rust model
         does. A number or date field against its column (`focal_length`, `aperture`,
         `exposure_time`, `iso`, `capture_time`): `AtLeast(b)` `col >= ?`, `AtMost(b)` `col <=
         ?`, `Between(a, b)` `col BETWEEN ? AND ?` (`Row::new` has ordered the bounds). A `NULL`
         column matches no number or date condition (S4-Q4), as `is_some_and` in the model. The
         comparison is exact: the same `f64` the model compares, bound as a parameter, no
         tolerance;
       - the star and label filter, as `rawstride_core::rating_filter::matches` on `i.stars` and
         `i.label` (`NULL` is unrated and no label): `Stars(n)` with `n` clamped to 1–5 and the
         filter's condition (`AtLeast` `stars >= n`; `Exactly` `stars = n`; `AtMost` `stars IS
         NULL OR stars BETWEEN 0 AND n`); `Unrated` `stars IS NULL`; `Rejected` `stars = -1`;
         `NotRejected` `stars IS NULL OR stars <> -1`; a label set that is not all: `label IN
         (…)` of its labels, `OR label IS NULL` when it holds `NoLabel`, and only `label IS NULL`
         when `NoLabel` is its only choice (never an empty `IN ()`);
       - every value is a bound parameter; no text of the user's is put into the SQL string.
     - **left out and counted** (K-Q57): an image whose volume key is not in `query.connected`
       counts in `not_connected`; of the others, one marked Missing counts in `missing`. Both are
       counted only among images that meet every condition, and neither is in `hits`. The
       conditions form a `WITH hits AS (…)` (no temporary table: the reader's connection is read
       only) over connected (`v.volume_key IN (…)`), not-Missing images; one statement counts
       the two left-out groups with the same conditions, one reads the hit rows, one their texts.
     - **the order** (K-Q58), in SQL: the key in `query.descending`'s direction, then, always
       ascending, the folder's path (`COLLATE BINARY`), the normalised file name, the file name
       (`COLLATE BINARY`) and the volume key, so within one folder equal keys come in a folder
       tab's order (`compare` in `sort.rs` ties by the lower-case name):
       `Name` the normalised file name (`image_values`, field `file_name`); `Capture`
       `capture_time`, images without one last in both directions; `Modified` `mtime`; `Type` the
       file name's extension in lower case (the text after the last `.`, empty without one:
       `lower(substr(file_name, length(rtrim(file_name, replace(file_name, '.', ''))) + 1))` when
       the name holds a `.`), then the normalised name; `Rating` the shell's `rating_rank` (`sort.rs`): the stars (0 for
       none) and then the label's rank (`Red` highest, `Purple` lowest, a label outside the five
       below `Purple`, no label lowest), images with neither stars nor a label last in both
       directions. So equal keys come in the same order whichever the direction.
     - **the values:** each hit's `values` as point 2 gives them, not read per hit: the hit rows
       with their columns, then their texts from `image_values` over the same `hits`, merged by
       image id in Rust. A text's `text` (as written), not `normalized`, goes
       into the values. No image id leaves `Reader::query` (`Hit` has none): ids are not stable (no
       `AUTOINCREMENT`; a rename or move is a remove and a new row), so they are used only inside
       the one read transaction, which ends before `query` returns.
     - A query with no condition at all (no search word, no row, the star and label filter all
       and all) gives every image that is not left out; the shell does not ask for it (K-Q53).
  4. **`Reader::search`** keeps its behaviour and its tests, using the shared function.
- **Tests to add:**
  - **The common test cases** (K-Q63): one table of about twelve made-up `ImageRecord`s written
    through a `Writer` (every text field set on some and absent on others; a title in two
    languages; two keywords; `ÅSA`, `åsa` and `asa` in different images; a file name with upper
    case; numbers on and beside each bound used; no capture time; stars 1, 3, 5, −1 and none;
    labels `Red`, `Purple`, `Orange` and none, never a blank label; one unreadable image). The
    Rust side evaluates each record as read back with `Reader::image`, so both sides see what the
    writer stored. For **every** field of
    `Field::ALL` and every kind of its `kinds()`, with operands from a fixed list per field
    (texts that hit one image, several, none, by part of a word, differing only in case, `a`
    against `å`; numbers and dates on a stored value and between two), for the quick search
    (words of one, two, three and more characters, two words, a word only in a second language),
    for every `STAR_FILTERS` choice with every `STAR_CONDITIONS` condition, and for label sets of
    one label, two, `NoLabel` alone and `Red` with `NoLabel`: the hits of `Reader::query` (as
    `(folder, file_name)` pairs, all connected, none Missing) equal the records for which
    `rawstride_core::rating_filter::matches(stars, label)` and
    `Filter::matches(&image_values(record))` hold. A failure names the field, the condition and
    the operand.
  - `image_values`: each field of a full record lands in its group as point 2 says; an unreadable
    record has both groups read and empty; an infinite number is left out. Each `Hit.values` of a
    query equals `image_values` of its record read back with `Reader::image`.
  - Left out: hits on a volume not in `connected` are counted in `not_connected`; a Missing hit
    on a connected volume in `missing`; images that miss a condition in neither.
  - The order: for each `SortBy`, both directions, over records with equal keys in two folders and
    two volumes: equal keys ordered by folder, then name, then volume; no capture time last both
    ways; no rating last both ways; `Type` with `IMG.CR2`, `img.arw` and a name without an
    extension.
  - A search text and an operand holding `'`, `"` and `%` are bound, not put in the SQL.
- **Not in this task:** the shell's catalog tab (T475 and on); the value lists (T478); the
  measurement on 250,000 images (T479). A limit for `known-limits.md` at Done: an unreadable image
  has no file type in the catalog (a folder tab takes it from the path), so a File Type row does
  not find it in a catalog tab.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency and no `rusqlite` feature. No user-visible text. `docs/tasks/README.md`
  rules 1–13. A test that seems wrong, or a case where the SQL and the model cannot give the same
  hits: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-07 | Blocked | Added; waits for T473 |
| 2026-12-07 | Blocked | Cold read: every text, number, search and star/label translation found equal to the model. Changed: the test file fixed (`query_tests.rs`); non-finite numbers left out of the values; an unreadable image matching `IsNot`/`HasNo` stated as intended; the shared search condition with plain `?`; `NoLabel` alone without an empty `IN ()`; no blank label in the test data, the Rust side on records read back; ties within a folder by the normalised name as a folder tab; the `Type` extension expression given; a `WITH hits` CTE (the connection is read only) and a separate count statement; a test of `Hit.values`; a known limit (no file type for an unreadable image) |
| 2026-12-07 | Blocked | From the step plan's leftovers of K1 (chain review of T451–T454): point 3 states that no image id leaves `Reader::query`, since ids are not stable; `Reader::search`'s condition as a shared SQL part was already point 3 |
| 2026-12-08 | Blocked | From T472's review: in `image_values` the keywords' `position` follows the file's order after an upsert and byte order after schema 3's fill, so no condition or order may rest on it; two keywords that differ only in spaces give two equal rows, so a condition counts images (`EXISTS` or `DISTINCT image_id`), never rows |
| 2026-12-08 | Open | T473 done: the index stores each image's XMP turn and XMP capture time (`orientation`, `xmp_capture_time`) |
| 2026-12-08 | Ready for review | Added snapshot queries, shared quick-search SQL, and five tests for SQL/Rust parity, values, omitted counts, sorting, and bound punctuation. All checks OK (3771 passed, 135 ignored). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 8d2c3b2fabe280007dc1b543a3d3e2463c27b719`<br>`Tested state: files 2da2a4c770ba7d364d75d601e4aa3cfed6b79ec87171dd79eda92bb5cae62036`<br>`Tested state at end:`<br>`Tested state: HEAD 8d2c3b2fabe280007dc1b543a3d3e2463c27b719`<br>`Tested state: files 2da2a4c770ba7d364d75d601e4aa3cfed6b79ec87171dd79eda92bb5cae62036`<br>`Tested state: unchanged during the run` |
| 2026-12-08 | Open | Review: sent back for one point. The reviewer's `check.ps1` all OK (3771 passed, 135 ignored, 0 failed; no clippy warnings). Every filter, search and star/label translation checked against the model and found equal, unreadable images included; the tests cover every point of "Tests to add". **Left:** `SortBy::Type`'s key is the lower-case extension *then the normalised name* (point 3), and only then the folder's path; `order_by` puts the path before the name, so across folders `B/a.jpg` comes after `A/b.jpg` instead of before it. Put `normalized_name` (always ascending, as a folder tab ties by name in both directions) right after the extension, and add to `each_sql_sort_orders_keys_in_both_directions_with_fixed_ties` an image in folder `B` whose name sorts before a folder-`A` name with the same extension, in both directions |
| 2026-12-08 | Ready for review | Type sorting now compares the normalised name in ascending order immediately after the extension, before the folder path. Extended the sort test with `B/a.jpg` ahead of the folder-A JPEGs in both directions. All checks OK (3771 passed, 135 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 8d2c3b2fabe280007dc1b543a3d3e2463c27b719`<br>`Tested state: files a0b40be663796206540c2daa8c47cccac0bcd5da588c5043fba2fd737cbd9720`<br>`Tested state at end:`<br>`Tested state: HEAD 8d2c3b2fabe280007dc1b543a3d3e2463c27b719`<br>`Tested state: files a0b40be663796206540c2daa8c47cccac0bcd5da588c5043fba2fd737cbd9720`<br>`Tested state: unchanged during the run` |
| 2026-12-08 | Done | Review: `Type` now ties by the normalised name before the folder, and the sort test has `B/a.jpg` before folder `A`'s JPEGs both ways. The reviewer's `check.ps1` all OK (3771 passed, 135 ignored, 0 failed; no clippy warnings; same `files` state as the agent's run). One crate and five files, so no extra code review (`reviewing.md` §8). No owner decision in this task. Leftover: an unreadable image has no file type in the catalog, so a File Type row does not find it in a catalog tab: `known-limits.md`, "The catalog's filter values (ADR 0030 K5)". No change-log line (no change a user sees yet). T475 Open |
