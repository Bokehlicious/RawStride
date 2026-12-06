# T455. Catalog: volumes, catalog folders and the lock file (ADR 0030 K2a) — Done

- **Why:** ADR 0030 §3.5 and §5.2 (K-Q20–K-Q27). The shell (T457, T458) needs to keep the catalog
  folders the owner chooses, the disks they lie on, remove a catalog folder with its images, refuse a
  second writer on the same file, and set a damaged catalog aside. First of four tasks: T455 →
  T456 (reading a disk's key in the shell) → T457 (the catalog in the shell, turned on and off) →
  T458 (the Settings page Catalog).
- **Crates:** `rawstride-catalog`. **Files:**
  - `crates/rawstride-catalog/src/lib.rs`;
  - `crates/rawstride-catalog/src/record.rs`;
  - `crates/rawstride-catalog/src/writer.rs`;
  - `crates/rawstride-catalog/src/reader.rs`;
  - `crates/rawstride-catalog/src/tests.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — concurrency (a lock held for the writer thread's life, two writers on one file)
  and SQL deletes that must keep the FTS5 table in step.
- **What:**
  1. **Paths of catalog folders.** A catalog folder's path is kept as `folders.path` is (T451): from
     the volume's root, backslash separated, no drive, no leading or trailing backslash; `""` is the
     whole volume. A folder path `f` lies **under** a catalog folder path `r` when `r` is `""`, or
     `f == r`, or `f` starts with `r` followed by `\`. The comparison is exact (byte for byte); the
     shell gives both from the same source (T456). In SQL the rule is one condition over columns,
     kept as one private `const` SQL fragment in `writer.rs` and used by both points 2's checks,
     for example for "folder `f` lies under no catalog folder of its volume": `NOT EXISTS (SELECT
     1 FROM roots r WHERE r.volume_id = f.volume_id AND (r.path = '' OR f.path = r.path OR
     substr(f.path, 1, length(r.path) + 1) = r.path || '\'))`; no `LIKE`, since `_` and `%` are
     allowed in folder names. A path given in `AddRoot` that starts or ends with `\`, or holds
     `/` or `:`, fails the batch with `InvalidRecord("path")`.
  2. **New changes** (`record.rs`), added to `pub enum Change`:
     - `AddRoot { volume_key: String, label: Option<String>, letter: Option<char>, path: String }`:
       the volume row by `volume_key` is created when missing; its `label` and `last_letter` are set
       from the change (a `None` keeps the stored value; a letter is stored as one ASCII upper-case
       letter, and one that is not an ASCII letter is stored as `NULL`) and `last_seen` to the time
       of the batch (seconds since 1970-01-01 UTC, read once per batch in `apply_batch` from
       `SystemTime`; a clock before 1970 stores `NULL`, no error); then the `roots` row is inserted. Adding a
       catalog folder that exists already is not an error and changes nothing but the volume row. A
       path that lies **under** another catalog folder of the same volume (point 1; not the same
       path) fails the batch with a new variant `CatalogError::NestedRoot { path: String }` (the
       path asked for). A path **above** existing catalog folders of the volume is allowed; the
       shell removes those in the same batch (K-Q23, T458). A `volume_key` empty after `trim`
       fails the batch with `InvalidRecord` as in T452, in all three new changes.
     - `RemoveRoot { volume_key: String, path: String }`: deletes the `roots` row (an unknown one
       is not an error), then, on that volume, every `folders` row that lies under **no** remaining
       catalog folder of the volume, with its images: first those images' `search` rows (the FTS5
       table has no foreign key, T453), then the image rows (their `image_keywords` and
       `image_texts` go by `ON DELETE CASCADE`), then the folder rows. If the volume has no catalog
       folder left, its `volumes` row is deleted too (after its folders). Removing a catalog folder
       that a remaining one covers deletes no folder (the replaced child of K-Q23). This sweep is
       intended and runs on every `RemoveRoot`, an unknown path included: the catalog keeps only
       folders under a catalog folder, so images `Upsert` put on a volume outside every catalog
       folder (T452 allows it) leave with it.
     - `SeeVolume { volume_key: String, label: Option<String>, letter: Option<char> }`: for a volume
       the catalog has, sets `label` (a `None` keeps it), `last_letter` (a `None` stores `NULL`: not
       connected under a letter) and `last_seen`; a volume the catalog does not have is ignored (no
       row is made).
     `WriteReport` gets a third count `pub roots_removed: usize` (the `roots` rows deleted);
     `removed` also counts the images `RemoveRoot` deletes. A keyword no image uses stays, as in
     T452. The existing `WriteReport { … }` literals (`writer.rs`, and two in `tests.rs`) get
     `roots_removed: 0`; this mechanical addition is the only change allowed to existing tests.
  3. **The lock file** (`writer.rs`): `Writer::start(path)` first opens a lock file beside the
     catalog, named the catalog's file name with `.lock` added (`catalog.sqlite.lock`), opened
     with `read(true)`, `write(true)`, `create(true)` and `std::os::windows::fs::OpenOptionsExt::
     share_mode(0)`, **before** `open_write`, so a second writer neither migrates nor touches the
     file. A sharing violation (`raw_os_error() == Some(32)`) gives a new variant
     `CatalogError::InUse`; another error opening the lock gives a new variant `CatalogError::Lock(String)` with the error's text. The `File` is kept in the `Writer` and
     dropped only **after** the thread is joined (in `close` and in `Drop`), so the lock lasts
     until the last batch is written. The lock file is never deleted (deleting it while another
     process holds it would fail, and an empty file costs nothing). Outside Windows there is no
     share mode: `start` opens no lock file there, and a comment says so.
  4. **Setting a damaged catalog aside** (`lib.rs`): `pub fn set_aside(path: &Path, date: &str,
     expected: &CatalogIdentity) -> Result<PathBuf, CatalogError>` for K-Q27's Start a New Catalog.
     `Writer::start_with_recovery` returns the identity on a recoverable failure when it can be
     read while the writer lock is held. Checks in this order: `date`
     (empty, or a character outside `0-9` and `-`: a new variant `CatalogError::InvalidDate`);
     `path` missing: a new variant `CatalogError::NoFile`; then it takes the lock as point 3
     (`InUse` if another writer holds it), returns `SetAside` if the identity differs and holds
     the lock while it renames `path` to
     `catalog-damaged-<date>.sqlite` in the same folder (the stem of `path`, then
     `-damaged-<date>`, then its extension), or with `-2`, `-3`, … before the extension. A name is
     taken when its main file, its `-wal` or its `-shm` exists; the first name of which none
     exists is used. `std::fs::rename` replaces an existing target on Windows, so this check is
     the only guard: a file of that name made by another program between the check and the
     rename is a known limit (a comment says so). An open `Reader` on `path` makes the rename
     fail (SQLite opens without `FILE_SHARE_DELETE`): that is a `SetAside` error, and T457 calls
     `set_aside` only with no reader open. The `-wal` and `-shm` files
     of `path`, when present, are renamed to the new name with the same suffix, so SQLite still
     finds them beside the moved file (a main file without its `-wal` loses the writes not yet
     checkpointed). Order: the main file, then `-wal`, then `-shm`; if a rename fails, the files
     already renamed are renamed back, in reverse order, and the first error is returned as a new
     variant `CatalogError::SetAside(String)` with its text, so the three files stay together
     under one name; if a rename back fails too, its text is added to the same message ("…; the
     file {name} could not be renamed back: …"). It returns the new main file's path. It never
     opens the file with SQLite and never deletes anything. `date` is given by the caller
     (`YYYY-MM-DD`, local date).
  5. **Reading the catalog folders** (`reader.rs`): `pub struct RootRow { pub volume_key: String,
     pub label: Option<String>, pub last_letter: Option<char>, pub last_seen: Option<i64>, pub
     path: String }` (`Debug, Clone, PartialEq, Eq`) in `record.rs`, and `pub fn roots(&self) ->
     Result<Vec<RootRow>, CatalogError>`, sorted by `volume_key`, then `path` (byte order). A
     stored `last_letter` that is not one ASCII letter reads as `None`.
  6. **`lib.rs`:** each new variant gets a `Display` sentence (`InUse`: "The catalog is in use by
     another RawStride window."; `NestedRoot`: "{path} lies inside a catalog folder already.";
     `Lock`: "Could not open the catalog's lock file: {message}."; `NoFile`: "The catalog file
     does not exist."; `SetAside`: "Could not rename the catalog file: {message}."; `InvalidDate`: "The date for the
     renamed catalog file is not valid."). These are the crate's own sentences for logs and tests; the shell makes the
     texts the user sees in T457 and T458. `pub use` of `RootRow` and `set_aside`; the module
     comment updated.
- **Tests to add** (in `src/tests.rs`, a temporary folder per test as in T451, every `Writer` closed
  and `Reader` dropped before the folder is removed):
  1. `AddRoot` on a new catalog: `roots()` returns it with the label, letter and a `last_seen`
     within a minute of now; adding it again keeps one row.
  2. `AddRoot` of `Foto\2024` after `Foto` on the same volume fails with `NestedRoot` and the
     catalog is unchanged; `AddRoot` of `Foto` on another volume key succeeds; `AddRoot` of `Foto`
     after `Foto2` succeeds (`Foto2` is not under `Foto`); `AddRoot` of `""` after `Foto` succeeds.
  3. `RemoveRoot`: two catalog folders `A` and `B` on one volume, images upserted in `A`, `A\x`,
     `B` and `AB` (`AB` is not under `A`; it is inserted with `Upsert`, which T452 allows without a
     root); `RemoveRoot` of `A` deletes the images of `A` and `A\x`, their `search` rows (checked
     with a plain `SELECT count(*) FROM search WHERE rowid = ?` for each removed id) and their
     folders, and keeps `B`; `AB` is deleted too, since no catalog folder covers it; the report's
     `removed` is 3 and `roots_removed` 1; a search (`Reader::search`) for a word only in a removed
     image finds nothing.
  4. `RemoveRoot` of the last catalog folder of a volume deletes the `volumes` row; of a volume
     with another catalog folder left keeps it.
  5. K-Q23's replacement in one batch: catalog folder `A\x` with an image; one batch `AddRoot(A)`,
     `RemoveRoot(A\x)`: the image is kept, `roots()` shows only `A`.
  6. `SeeVolume` updates label, letter and `last_seen` of a known volume; `letter: None` stores no
     letter; a `SeeVolume` for an unknown key makes no row.
  7. The lock: a second `Writer::start` on the same path while the first is open returns `InUse`
     and does not change the file (its bytes, read before and after, are equal); after the first's
     `close`, a new `start` succeeds. A `Reader::open` while a writer is open still works.
     `#[cfg(windows)]` (there is no lock elsewhere).
  8. `set_aside`: a catalog with an image is closed, `set_aside(path, "2026-12-06")` returns
     `catalog-damaged-2026-12-06.sqlite`, `path` no longer exists, and a `Reader` on the returned
     path counts the image; a second catalog set aside the same date gets `…-2.sqlite`; a third,
     with only a file `catalog-damaged-2026-12-06-3.sqlite-wal` lying there, gets `…-4.sqlite`;
     a `set_aside` while a `Writer` is open returns `InUse` and renames nothing (this part
     `#[cfg(windows)]`); a missing `path` returns `NoFile`; a `date` of `"2026/12/06"` or `""`
     returns `InvalidDate`.
  9. `set_aside` keeps the `-wal` file with the main file: beside a closed catalog the test writes
     a file `catalog.sqlite-wal` of a few known bytes; after `set_aside` the file
     `catalog-damaged-2026-12-06.sqlite-wal` exists with the same bytes and `catalog.sqlite-wal`
     does not.
- **Not in this task:** reading a disk's key, letter and label (T456); the shell, the settings and
  every text the user sees (T457, T458); the folder listing and indexing (K3); a notice when a disk
  is connected (K3); Locate Folder and This Volume Moved (K6).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency, no `Cargo.toml` change. No change to the schema (`MIGRATIONS`); if one seems
  needed, stop and report. Existing tests change only as point 2 allows (`roots_removed: 0`).
  `docs/tasks/README.md` rules 1–12.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K2, K-Q20–K-Q28 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: doable with the named files. Changed: the "under" rule as one SQL fragment over columns (not a `?r` parameter); the sweep of uncovered folders on every `RemoveRoot` said to be intended; `AddRoot`'s path form and letter checked, `last_seen` read once per batch and `NULL` before 1970; an empty key fails all three changes; the existing `WriteReport` literals get `roots_removed: 0` (allowed); the lock file `catalog.sqlite.lock`, opened with `read`/`write`/`create`; the lock tests `#[cfg(windows)]`; `set_aside`: the order of its checks, a new `InvalidDate` (not `InvalidRecord`), a name taken when any of its three files exists, `rename` replacing on Windows (a known limit), an open `Reader` giving `SetAside`, a failed rename back reported |
| 2026-12-06 | Open | Chain review (T455–T458): the interfaces match. Changed: T458's `changes()` removes a stored folder not under an added one first (stored `A` removed and `A\x` added would fail `NestedRoot`), with a test; T457's `turn_off` takes the answers left after closing, so the errors of a batch queued just before are not lost, with a test; T458 greys the list in `InUse`, `NoFolder` and `Failed` (the second window), lets Save turn the catalog on again after a failure, refuses a folder on a disk whose key two connected disks share (K-Q21), gives a failed rename its own sentence, says the folders must be added again after Start a New Catalog (they lived in the damaged file), and holds the steps of the owner's hand check (K-Q28). Kept as they are: the second window's Save writes the shared `settings.txt`, as every setting does today; a disk connected after the page opened shows "not connected" until it is opened again; with the catalog off, a damaged file shows its error but Start a New Catalog… only after it is turned on. These go to `known-limits.md` at T458's Done if the hand check does not change them. Model: Opus for all four (FFI, concurrency, more than one crate) |
| 2026-12-06 | Ready for review | Added catalog folder and volume changes, transactional image and FTS cleanup, the Windows writer lock, and renaming a catalog with its SQLite sidecars. 12 new tests passed on Windows. <br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 9b5d585131d03855603d14c61504d90dd079a997`<br>`Tested state: files a8aba3b102aaf02d62f7f4b46ac95663e2a6d9c31b666f69b5c20d81913c5f8b`<br>`Tested state at end:`<br>`Tested state: HEAD 9b5d585131d03855603d14c61504d90dd079a997`<br>`Tested state: files a8aba3b102aaf02d62f7f4b46ac95663e2a6d9c31b666f69b5c20d81913c5f8b`<br>`Tested state: unchanged during the run` |
| 2026-12-06 | Open | Returned after review. The reviewer's ordinary Windows check was all OK (3,574 passed, 135 ignored, 0 failed, no clippy code warnings). T457 would call `set_aside` from a saved open error. If two windows see the damaged catalog, the first can set it aside, create a new catalog, add roots and close. The second can then take the lock and move the healthy replacement. Extend point 4 so T457 can bind the recovery request to the file it diagnosed and verify that identity under the same lock used for the rename, before any file is moved. Return an error if the file changed. Adjust the public recovery API as needed within T455's named files and report what T457 must pass or retain. Add a Windows regression test with two recovery requests for the same damaged file. After the first succeeds and a new catalog with a root is created and closed, the stale request must fail, the new catalog and its root must remain readable at the original path, and no second backup may be created. Preserve the existing recovery cases and rerun the ordinary Windows check. |
| 2026-12-06 | Ready for review | The recovery rename now checks the diagnosed file's identity under the Windows catalog lock. T457 retains the identity from `Writer::start_with_recovery` and passes it to `set_aside`. The two-request Windows regression passed. All ordinary checks OK (3,575 passed, 135 ignored, 0 failed).<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD 9b5d585131d03855603d14c61504d90dd079a997`<br>`Tested state: files 827cc197f405a8ec098e070a41ecb5f0d11ad83b7c5f67e4cae5685cb6f54bf4`<br>`Tested state at end:`<br>`Tested state: HEAD 9b5d585131d03855603d14c61504d90dd079a997`<br>`Tested state: files 827cc197f405a8ec098e070a41ecb5f0d11ad83b7c5f67e4cae5685cb6f54bf4`<br>`Tested state: unchanged during the run` |
| 2026-12-06 | Done | Reviewed the Windows lock, transactional catalog-folder changes and recovery. The stale recovery regression passed. The reviewer's ordinary Windows check was all OK with the process locale set to C (`PW_TESTDATA` set, tested files unchanged). Test inventory verified against 3,575 passed, 135 ignored, 0 failed, including 50 catalog tests. The recovery requirement is recorded in ADR 0030 and the shell contract and test are in T457. K2's hand check comes after T458. |
