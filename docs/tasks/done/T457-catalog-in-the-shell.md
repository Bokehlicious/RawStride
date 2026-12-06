# T457. Catalog: turned on and off in the shell, and its errors (ADR 0030 K2c) — Done

- **Why:** ADR 0030 §3.8 and §5.2: the catalog is off by default and no SQLite file is made until it
  is turned on (K-Q22); turned off, its writer finishes and closes and the file is kept (K-Q25); a
  second RawStride window runs without it (K-Q26); a damaged catalog or one of a newer RawStride
  leaves the folder tabs as they are and shows its error in the Tasks list (K-Q27). This task links
  `rawstride-catalog` into the program and gives the shell one plain object that owns the catalog;
  the Settings page that turns it on and off is T458. Third of four tasks: T455 → T456 → T457 →
  T458.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/Cargo.toml` (`rawstride-catalog.workspace = true` under `[dependencies]`:
    the workspace crate, approved by the owner on 2026-12-06; `rusqlite` itself was approved on
    2026-11-19) and `Cargo.lock`;
  - `crates/rawstride/src/settings.rs` (point 1);
  - `crates/rawstride/src/catalog_shell.rs` (new);
  - `crates/rawstride/src/catalog_text.rs` (new);
  - `crates/rawstride/src/lib.rs` (the modules and their `pub use`);
  - `crates/rawstride/src/main.rs` (point 4 only);
  - `docs/test-inventory.md`.
- **Model:** Opus — a state machine over a writer thread (on, off, failed, in use, set aside) and
  more than one crate linked.
- **What:**
  1. **The setting** (`settings.rs`): `Settings` gets `pub catalog: bool`, default `false`, kept in
     `settings.txt` as the line `catalog = true` only when on, exactly as `check_updates_at_startup`
     (a constant `CATALOG` beside `CHECK_UPDATES_AT_STARTUP`, read with the same `parse_bool`:
     absent means off; another value is a problem reported as for that key, and leaves it off).
  2. **The catalog's owner** (`catalog_shell.rs`, plain Rust, no egui): `pub struct CatalogShell`
     holding the catalog path (`Option<PathBuf>`, from `rawstride_catalog::default_path()` in
     `main.rs`, a parameter so tests use a temporary folder), an `Option<Writer>`, an
     `Option<Reader>`, an `Option<CatalogIdentity>` for recovery, the receivers of batches not yet
     answered, and its state:
     `pub enum CatalogState { Off, Open, InUse, NoFolder, Failed(CatalogError) }` (`Debug, Clone,
     PartialEq`).
     - `pub fn new(path: Option<PathBuf>) -> CatalogShell` (state `Off`; it opens nothing).
     - `pub fn turn_on(&mut self)`: from `Off`, `InUse`, `NoFolder` or `Failed` (in `Open`
       nothing). No path:
       `NoFolder`. Otherwise `Writer::start_with_recovery` **first** (it makes or migrates the
       file, T451, T452; the step plan's note for K2), then `Reader::open`. Clear any previous
       recovery identity when starting a new attempt. `CatalogError::InUse` from the writer gives
       state `InUse`. Any other writer error gives `Failed(error)` and stores the identity returned
       with that error, if any. If the reader fails, close the writer first (`close`), then enter
       `Failed` with no recovery identity.
     - `pub fn turn_off(&mut self)`: drops the reader, then `Writer::close` (it waits for the queued
       batches, so the lock file of T455 is free when it returns: the catalog cannot be opened
       again before the old writer is closed, K-Q25); then the answers left in the receivers are
       taken (every batch is answered or disconnected once the thread is joined), so the errors
       of a batch queued just before (T458's Save) are not lost; state `Off`. It returns
       `Vec<CatalogError>`: `close`'s error, if any, and those answers' errors, for the Tasks
       list. The state is `Off` either way. Drop any saved recovery identity.
     - `pub fn can_start_new(&self) -> bool`: true only in `Failed` with `Damaged`, `NotACatalog`
       or `MigrationFailed` and with a recovery identity from that failed attempt (K-Q27).
     - `pub fn start_new(&mut self, date: &str) -> Result<PathBuf, CatalogError>`: when
       `can_start_new`, passes the saved identity to T455's `set_aside(path, date, identity)`. On
       error, return it and keep the state and identity. After a successful rename, drop the
       identity and call `turn_on`. The path the old file was given
       is returned whatever state `turn_on` reaches (the rename happened; the state says the
       rest). When not `can_start_new`, it returns `Err(CatalogError::Closed)` and touches
       nothing.
     - `pub fn state(&self) -> &CatalogState`, `pub fn path(&self) -> Option<&Path>`, `pub fn
       file_size(&self) -> Option<u64>`: the sizes of the main file and its `-wal` added, `None`
       when the main file does not exist.
     - `pub fn roots(&self) -> Result<Vec<RootRow>, CatalogError>`: through the reader in `Open`;
       in `Off` with the file existing, through a `Reader` opened for this call and dropped
       (so T458's page shows the folders of a catalog turned off; a newer, older or damaged file
       gives its error); the same in `InUse` (a reader needs no lock, T455); an empty list in
       `Off` or `InUse` without a file; `Closed` in `NoFolder` and `Failed`. A reader opened in
       `Off` may leave `-wal` and `-shm` files; that is SQLite's own and harmless.
     - `pub fn write(&mut self, changes: Vec<Change>) -> Result<(), CatalogError>`: in `Open`,
       queues the batch and keeps its receiver; `Closed` otherwise.
     - `pub fn poll(&mut self) -> Vec<CatalogError>`: takes the answers that have come
       (`try_recv`), drops answered receivers, and returns the errors; a disconnected receiver
       gives `Closed`, and then the writer thread is gone: the reader and writer are dropped and
       the state becomes `Failed(Closed)` (so `Closed` is reported once, and `turn_on` can try
       again). Never blocks.
     - `pub fn see_volumes(&mut self, drives: &[Drive])`: in `Open`, one batch with a
       `Change::SeeVolume` for each drive with a `volume_key` (T456), its label and letter
       (K-Q20: the disks are read at start and whenever RawStride reads the drives); a drive
       whose key two drives share is left out (K-Q21). Nothing in another state.
     - `Drop` needs no code: `Writer`'s own `Drop` waits for its queue (T452).
  3. **The texts** (`catalog_text.rs`, `docs/tasks/README.md` rule 13): `pub fn
     catalog_error_text(error: &CatalogError) -> String`, one whole sentence per case, for the
     Tasks list and T458's page:
     - `NewerSchema`: "The catalog was made by a newer version of RawStride. Use that version;
       this one leaves the catalog untouched.";
     - `Damaged(message)`: "The catalog file is damaged and cannot be used: {message}.";
     - `NotACatalog`: "The catalog file is not a RawStride catalog and cannot be used.";
     - `MigrationFailed { message, .. }`: "The catalog could not be updated to this version of
       RawStride: {message}.";
     - `OlderSchema`: "The catalog was made by an older version of RawStride and is updated when
       the catalog is turned on." (only `roots()` in `Off` gives it);
     - `InUse`: "The catalog is in use by another RawStride window." (K-Q26);
     - every other variant: "The catalog could not be opened: {detail}.";
     where `{message}` is the variant's own text, and `{detail}` the error's `Display` with its
     last `.` removed, so no sentence ends in `..` (a `{message}` ending in `.` loses it too);
     and `pub fn catalog_write_error_text(error: &CatalogError) -> String`: "The catalog could not
     be updated: {detail}." for `poll`'s and `turn_off`'s errors, and `pub fn catalog_no_folder_text() -> String`:
     "The catalog cannot be used: the program's data folder was not found." A term the glossary
     lacks is added to `docs/glossary.md`; this task adds none (the page's names are T458's), so
     the glossary is not in its list.
  4. **`main.rs`:** the `Loupe` struct gets a field `catalog: CatalogShell`, made in its literal
     in `prepare_loupe` with `default_path()`. In `run()`, the drives are read once into a
     variable, given to `Library::new` as today and carried into `prepare_loupe` as a new field
     `drives: Vec<Drive>` of `LoupeStartup` (the test literal of `LoupeStartup` in `main.rs` gets
     `drives: Vec::new()`). In `prepare_loupe`, after the `Loupe` is built (its `tasks` exist; the
     closure that returns the `Loupe { … }` literal becomes `let mut loupe = Loupe { … }; …;
     loupe`),
     when `settings.catalog` is on: `turn_on`; a state other than `Open` adds its text to the
     Tasks list's errors (`tasks.add_error(&text, ClockTime::now())`, as the other errors), and in
     `Open`, `see_volumes` with those drives. The tests that call `prepare_loupe` have the setting
     off, so they open no catalog. The library's Refresh (`LibraryAction::Refresh`) reads the
     drives into a variable and also calls `see_volumes` with them. In `fn ui`, beside the other
     polls (as `poll_update_check`), `poll`'s errors go to the Tasks list with
     `catalog_write_error_text`. Nothing else in `main.rs` changes; with the setting off nothing
     of the catalog is opened or made (ADR 0030 §3.8, K-Q22).
- **Tests to add** (in `catalog_shell.rs`'s and `settings.rs`'s test modules; a temporary folder per
  test, the `CatalogShell` turned off or dropped before it is removed):
  1. `settings.txt`: `catalog = true` read back on; default off and no `catalog` line written; a
     value `yes` reported as a problem and off.
  2. `new` makes no file; `turn_on` makes `catalog.sqlite` and gives `Open`; `turn_off` gives `Off`
     and keeps the file; `turn_on` again gives `Open` with the same file. A batch that fails
     (an `AddRoot` nested in another, T455) queued just before `turn_off` is among `turn_off`'s
     returned errors.
  3. Two `CatalogShell`s on one path: the second's `turn_on` gives `InUse`; after the first's
     `turn_off`, the second's `turn_on` gives `Open`.
  4. A file of a few random bytes at the path: `turn_on` gives `Failed` with `Damaged` or
     `NotACatalog`; `can_start_new` is true; `start_new("2026-12-06")` returns
     `catalog-damaged-2026-12-06.sqlite`, which exists with the same bytes, and the state is
     `Open` with a new catalog.
  5. A catalog of a newer schema, made without `rusqlite` (which `rawstride` does not have): a
     catalog made by `turn_on` and closed by `turn_off` (the last connection's close checkpoints
     it; the test asserts that no `-wal` file is left), then the file's `user_version`, the
     big-endian 4 bytes at offset 60 of the SQLite header, set to 2: `turn_on` gives
     `Failed(NewerSchema …)`, `can_start_new` false, `start_new` is an error, and the file's bytes
     are unchanged.
  6. `path` `None`: `turn_on` gives `NoFolder`.
  7. `write` of an `AddRoot` (T455) in `Open`, then `poll` until the answer has come (a loop with a
     bounded number of short sleeps that fails the test if exceeded): no errors, and `roots()`
     lists the folder. After `turn_off`, `roots()` still lists it (read from the file) and `write` is
     `Closed`; a `CatalogShell` on a folder without a file gives an empty list.
  8. `see_volumes` with two made-up `Drive`s sharing a key and one with a key the catalog has (added
     first with `AddRoot`, letter `E`, then seen as letter `F`): after `poll`, `roots()` shows
     letter `F` for that volume, and no volume row was made for the shared key.
  9. `catalog_error_text` gives the sentence of each case of point 3 (the variable part checked
     with `contains`), and no text ends in `..`.
  10. `poll` after the writer thread is gone cannot be made without a panic in the writer; this is
      not tested (said in the test module's comment).
  11. On Windows, two shells fail to open the same damaged catalog and can start a new one. The
      first does so, adds a catalog folder, and turns off. The second's original recovery attempt
      fails with `SetAside`. A fresh `turn_on` in the second shell opens the replacement and lists
      the folder. The first backup still holds the original bytes and there is no second backup.
- **Not in this task:** the Settings page, its check box, its list of catalog folders and Start a
  New Catalog's button and question (T458); a writer that closes without blocking the frame (K3,
  whose queue can be long); the first index and the change check (K3); a notice when a disk is
  connected (K3); `THIRD-PARTY-NOTICES.txt`, which the reviewer makes again with
  `.\tools\third-party-notices.ps1` at this task's Done, since the program now links SQLite.
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  The only `Cargo.toml` change is the one line above; no other dependency. `docs/tasks/README.md`
  rules 1–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K2, K-Q20–K-Q28 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: doable with the named files. Changed: the setting written `true`/`false` with `parse_bool` as `check_updates_at_startup`; the error texts use the variants' own message, never end in `..`, and `NotACatalog` and `OlderSchema` have their own sentences; `turn_on` also from `NoFolder`; `start_new`'s results said; a gone writer thread moves the state to `Failed(Closed)`; `roots()` also in `InUse`; `main.rs`'s wiring named (`Loupe`'s field, `LoupeStartup.drives`, after the `Loupe` is built, the poll in `fn ui`); test 5 makes a newer schema by setting header bytes 60–63, since `rawstride` has no `rusqlite` |
| 2026-12-06 | Blocked | T455 review follow-up: retain the file identity returned by `Writer::start_with_recovery` and pass it to `set_aside`. Added test 11 through two shells. |
| 2026-12-06 | Open | T456 done. |
| 2026-12-06 | Ready for review | Catalog setting, shell lifecycle, drive observations, recovery and Tasks errors implemented. All five checks and all 11 new tests passed. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 5ada9f57ac13259cb54ceec320bf8629ce0c44ae<br>Tested state: files a59e7cc5adb96e06cec69a3c2c1e870bf1cde758325fbec197624552110557fd<br>Tested state at end:<br>Tested state: HEAD 5ada9f57ac13259cb54ceec320bf8629ce0c44ae<br>Tested state: files a59e7cc5adb96e06cec69a3c2c1e870bf1cde758325fbec197624552110557fd<br>Tested state: unchanged during the run |
| 2026-12-06 | Done | Reviewed against points 1–4 and tests 1–11; the reviewer's ordinary Windows check was all OK (3,596 passed, 135 ignored, 0 failed, no clippy code warnings; `PW_TESTDATA` set, tested files unchanged). Test inventory verified. Not in the task text: `has_pending_writes` and a repaint in `fn ui` while batches wait, so a write error reaches the Tasks list without user input; approved by the owner 2026-12-06 and recorded in ADR 0030 K-Q27. Independent review (`/code-review`): (1) the repaint, approved as above; (2) `see_volumes` ignores `write`'s error: dismissed, since the thread can only stop during a batch whose reply `poll` then finds; (3) catalog folders compared with exact case in `catalog_volumes.rs` and the writer's `UNDER_ROOT` (T455, T456), and (4) a doubled `\` kept in a stored path: the owner decided 2026-12-06 that they are fixed before T458, in T459. `THIRD-PARTY-NOTICES.txt` made again (rusqlite, libsqlite3-sys). No change-log line: the catalog cannot be turned on from the interface before T458. |
