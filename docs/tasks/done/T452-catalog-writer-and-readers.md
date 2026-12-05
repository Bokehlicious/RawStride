# T452. Catalog: the writer thread and the readers (ADR 0030 K1b) — Done

- **Why:** ADR 0030 §3.2: one writer thread, readers as needed, WAL. Every later step (K3's index,
  K4's after-write hook) writes through this thread, so a batch must be all or nothing (ADR 0030
  §5.1, edge cases) and a reader must never see half a batch. Second of four tasks: T451 → T452 →
  T453 (the search table and the shared text normalisation) → T454 (the measurement).
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/lib.rs`;
  - `crates/rawstride-catalog/src/schema.rs` (only T451's `#[cfg_attr(not(test),
    allow(dead_code))]` removed, from all five items of T451 point 8: once `Writer` and `Reader`
    exist, all are reached; `from_sqlite`'s is in `lib.rs`);
  - `crates/rawstride-catalog/src/record.rs` (new);
  - `crates/rawstride-catalog/src/writer.rs` (new);
  - `crates/rawstride-catalog/src/reader.rs` (new);
  - `crates/rawstride-catalog/src/tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — concurrency (a writer thread, its queue and its shutdown, readers on other
  threads).
- **What:**
  1. **The record** (`record.rs`): `pub struct ImageRecord` with public fields, one per column of
     T451's `images` table except `id`, `folder_id` and `missing`, plus where it lies and its
     lists:
     `volume_key: String`, `folder: String` (the path from the volume's root, as `folders.path`),
     `file_name: String`, `size: i64` (rusqlite without its `fallible_uint` feature has no
     `u64`; K3 converts a file's length with `i64::try_from`), `mtime_ns: i64`,
     `file_type: Option<String>`,
     `stars: Option<i8>`, `label: Option<String>`, `capture_time: Option<i64>`,
     `camera`, `lens: Option<String>`, `focal_length`, `aperture`, `exposure_time`,
     `iso: Option<f64>`, `title`, `headline`, `description`, `copyright_notice`, `city`,
     `country`, `location: Option<String>`, `latitude`, `longitude: Option<f64>`,
     `keywords: Vec<String>`, `person_shown: Vec<String>`, `creators: Vec<String>`.
     Derive `Debug, Clone, PartialEq`. `pub enum Change { Upsert(ImageRecord), Remove {
     volume_key: String, folder: String, file_name: String } }` (`Debug, Clone, PartialEq`).
     `pub struct WriteReport { pub upserted: usize, pub removed: usize }` (`Debug, Clone, Copy,
     PartialEq, Eq`): `upserted` counts every `Upsert` of the batch, an insert and an update alike
     (the same image twice counts 2); `removed` counts rows that existed (`changes()` of the
     delete, so the cascaded rows are not counted). `Writer` and `Reader` derive `Debug` too (the
     workspace lint `missing_debug_implementations`).
  2. **Storing a record** (one private function in `writer.rs`, used inside the batch's
     transaction): the volume row by `volume_key` and the folder row by `(volume_id, path)` are
     created when missing (a new volume row has only its key; K2 fills the rest). The image row is
     inserted, or updated in place when `(folder_id, file_name)` exists (`ON CONFLICT … DO
     UPDATE … RETURNING id`, so its `id` stays and is known; `last_insert_rowid()` does not change
     on the update path), with `missing = 0`. An `Option<String>` field whose text is empty after
     `trim` is stored as `NULL`; a list entry empty after `trim` is skipped; a number that is not
     finite is stored as `NULL`; texts are stored as given otherwise (not trimmed, not
     lower-cased). The three required texts are stored as given: `folder` may be `""` (the
     volume's root folder), but a `volume_key` or `file_name` that is empty after `trim` fails
     the batch with a new variant `CatalogError::InvalidRecord(String)` naming the field. The
     image's `image_keywords` and `image_texts` rows are deleted and written again from the record
     (`keywords` through `INSERT OR IGNORE INTO keywords`, then the link; a keyword listed twice
     is linked once; `person_shown` and `creators` with `position` 0, 1, … over the entries kept,
     in the record's order, `field` `'person_shown'` and `'creator'`). A keyword no image uses any
     more stays in `keywords` (K5's value lists count through `image_keywords`, so it is not
     shown). `Change::Remove` deletes the image row (its links go with it by `ON DELETE
     CASCADE`) and creates no volume or folder row; a remove of an image the catalog does not
     have is not an error and is not counted. Each statement is prepared once per batch, not per
     record (without rusqlite's `cache` feature there is no `prepare_cached`; T454 writes 250,000
     records).
  3. **The writer** (`writer.rs`): `pub struct Writer`.
     - `pub fn start(path: &Path) -> Result<Writer, CatalogError>` opens the file with T451's
       `open_write` **on the calling thread**, so an error (K-Q18) is returned at once, then moves
       the connection to a thread named `catalog-writer` (`std::thread::Builder`; a spawn error
       becomes a new variant `CatalogError::Thread(String)` with its text). The new variants of
       this task (`Thread`, `Closed`, `InvalidRecord`) are added to T451's enum in `lib.rs`, each
       with a `Display` sentence.
     - `Writer` holds `Option<Sender<…>>` and `Option<JoinHandle<()>>`, since a type with `Drop`
       cannot move fields out; `close` and `drop` both `take()` the sender and **drop it before
       `join`**, or the thread waits in `recv()` for ever.
     - `pub fn write(&self, changes: Vec<Change>) -> Result<Receiver<Result<WriteReport,
       CatalogError>>, CatalogError>` queues one batch (`std::sync::mpsc`) and returns the
       receiver of its answer. The thread applies batches one at a time in the order they were
       queued, each in **one** transaction (`BEGIN IMMEDIATE` … `COMMIT`); any error rolls the
       whole batch back and is the batch's answer, and the thread goes on with the next batch.
       An answer whose receiver is gone is dropped without an error (`let _ = sender.send(…)`).
       If the thread has ended, `write` returns a new variant `CatalogError::Closed` (in practice
       only after a panic; a thread that dies inside a batch leaves that batch's receiver with a
       `RecvError`, which the caller treats as `Closed`).
     - `pub fn close(self) -> Result<(), CatalogError>`: the queue is closed, every batch already
       queued is still applied, then the thread is joined; a panicked thread gives `Closed`.
       `Drop` does the same without a result (it waits for the queued batches; a batch is short,
       and K3 decides how large its batches are).
     - An empty batch is answered with `WriteReport { upserted: 0, removed: 0 }` without a
       transaction.
  4. **Readers** (`reader.rs`): `pub struct Reader` holding one read-only connection from T451's
     `open_read`; `pub fn open(path: &Path) -> Result<Reader, CatalogError>`. A `Reader` is used on
     one thread at a time (it is `Send`, not `Sync`, as `rusqlite::Connection`); a caller needing
     readers on several threads opens one each. Queries (each in one read transaction, so it sees
     one committed state; the methods take `&self`, so a query of more than one statement uses
     `Connection::unchecked_transaction`):
     - `pub fn image_count(&self) -> Result<u64, CatalogError>` (rows of `images`, missing ones
       included; the SQL count converted with `u64::try_from`);
     - `pub fn image(&self, volume_key: &str, folder: &str, file_name: &str) ->
       Result<Option<ImageRecord>, CatalogError>`: the record as stored, its `keywords` sorted by
       text (byte order), `person_shown` and `creators` in `position` order. A row with
       `missing = 1` is returned as well (`ImageRecord` has no `missing` field; K3 decides how
       missing images are read).
     The value lists, filters and the search come in T453 and K5.
  5. **`lib.rs`:** the new modules; `pub use` of `ImageRecord`, `Change`, `WriteReport`,
     `Writer`, `Reader`; the module comment updated.
- **Tests to add** (in `src/tests.rs`, a temporary folder per test as in T451; every `Writer` is
  closed and every `Reader` dropped before the folder is removed, or Windows refuses the removal):
  1. A record with every field set, with values the schema accepts (stars −1–5, latitude and
     longitude in range, texts already trimmed, no keyword twice), is written and read back equal
     through `Reader::image` (keywords given unsorted come back sorted, so the expected record
     has them sorted).
  2. A record with only the required fields reads back with every `Option` `None` and empty
     lists; a record with a title of `"   "`, a keyword `" "` and an `iso` of `f64::NAN` reads
     back with `None`, no keyword and `None`.
  3. Upserting the same image again with other values replaces them: keywords and person shown
     no longer in the record are gone, the image's `id` is the same (read with a plain query),
     and the image count is 1.
  4. A batch of three upserts where the third has `stars: Some(9)`: the answer is an error, the
     image count is as before the batch, and a following good batch is applied (the thread goes
     on).
  5. Removes: an existing image is removed with its `image_keywords` and `image_texts` rows; a
     remove of an unknown image gives `removed: 0` and no error.
  6. Order: two batches queued without waiting, the first sets `stars` 2, the second 4; after
     both answers the stored value is 4.
  7. A reader on another thread never sees half a batch: the `Reader` is opened after
     `Writer::start` has made the file; the writer is given 20 batches of 50 new images each, all
     queued at once, while a reader thread reads `image_count` in a loop until it sees 1,000 (with
     a safety stop of 1,000,000 reads that fails the test); every count it sees is a multiple of
     50. After all 20 answers, a last read gives 1,000. (The test cannot force the reader to see a
     count between 0 and 1,000; it shows only that it never sees half a batch.)
  8. `close` with queued batches: five batches queued, `close` returns `Ok(())`, then a new
     `Reader` counts every image of the five.
  9. `Writer::start` on a file with `user_version` 2 (made as in T451's test 4, with the same
     helper) returns `NewerSchema`; `Reader::open` on a missing file returns an error.
  10. A batch's receiver dropped at once after `write`: the writer goes on (a later batch is
      answered, and the first batch's image is stored). The test passes whether or not the
      receiver was gone before the answer; it shows that a dropped receiver does no harm.
  11. A record with `file_name` `"  "` fails its batch with `InvalidRecord`; a record with
      `folder` `""` is stored and read back.
  12. `WriteReport` of a batch with the same image upserted twice and one remove of an existing
      image: `upserted: 2, removed: 1`.
- **Not in this task:** the search table and its upkeep (T453); the measurement (T454); the
  thread's priority and pausing (K3); validating a record before it is queued, so that one bad
  value does not fail a whole batch (K3, where the records are made, decides); volumes' labels and
  letters (K2).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside
  tests; a lock or channel error is returned, not unwrapped. No `unsafe`. T451's schema is not
  changed; if this task needs a change to it, stop and report. `docs/tasks/README.md` rules
  1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git status --short` shows only the files
  above (the new ones untracked) and this task file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-05 | Blocked | Added; waits for T451, the cold read and the chain review |
| 2026-12-05 | Blocked | Cold read: doable with the named files. Fixed: `size: i64` (no `u64` without `fallible_uint`); the empty-text rule only for `Option` fields and list entries, an empty `volume_key` or `file_name` is `InvalidRecord`, `folder` may be empty; `RETURNING id` on the upsert; the spawn error is `Thread`; readers use `unchecked_transaction`; `Writer` holds `Option`s and drops the sender before `join`; `upserted`/`removed` defined; positions over the kept entries; `Debug` on every type; `image` returns missing rows too; statements prepared once per batch (no `prepare_cached`); test 7 made deterministic, tests 9–10 reworded, tests 11–12 added; temporary folders removed after every `Writer` and `Reader` is gone; `schema.rs` added for removing T451's dead-code attributes; Done when by `git status --short` |
| 2026-12-05 | Blocked: waits for T451 | Chain review (see T451's log): the dead-code attributes of all five items of T451 point 8 removed here |
| 2026-12-05 | Open | T451 done. The cold read and chain review are recorded above. |
| 2026-12-05 | Ready for review | Implemented the catalog writer queue, atomic batches, and read-only snapshots. All 30 catalog tests passed, including the 12 added for T452. All five check steps reported OK.<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 58dcd9253c54dd860f629d4cb7207319d4ce3656`<br>`Tested state: files 35a3e8b11a45c3eafce0f36a058015dc3710e67730be352f3704f5d0649a8a42`<br>`Tested state at end:`<br>`Tested state: HEAD 58dcd9253c54dd860f629d4cb7207319d4ce3656`<br>`Tested state: files 35a3e8b11a45c3eafce0f36a058015dc3710e67730be352f3704f5d0649a8a42`<br>`Tested state: unchanged during the run` |
| 2026-12-05 | Done | Reviewed: the code and the 12 tests match points 1–5; no finding. The reviewer's `.\tools\check.ps1`: all five steps OK, 3554 passed, 134 ignored, 0 failed, no code warning, state unchanged during the run (the same `files` as the agent's). No extra code review (one crate, eight files). No change-log line (nothing a user sees yet). Leftovers: priority and pausing are in K3's plan row, volumes' labels and letters in K2's step, validating a record before it is queued added to the K2–K5 note in the step plan. T453 set Open |
