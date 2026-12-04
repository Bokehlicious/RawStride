# T426. ADR 0032 H1b: the `MetadataBackend` trait — Open

- **Why:** the seam of ADR 0032 (Q-E2): one trait over the `ExifTool` methods that the metadata
  worker, its write pool and the import use, one instance per process, and a factory that starts
  an instance. This task makes the trait, its implementation for `ExifTool` and an in-process fake
  for the tests; no caller changes yet (T427–T430 move them). T425's golden tests are run through
  the trait, which shows that it gives the same answers. Second of the chain T425 → … → T430.
- **Crates:** `pw-metadata`. **Files:** `crates/pw-metadata/src/backend.rs` (new),
  `crates/pw-metadata/src/lib.rs`, `crates/pw-metadata/src/test_support.rs`,
  `crates/pw-metadata/tests/golden.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the seam for the safe write in `pw-metadata` (README, Model).
- **What:**
  1. **`backend.rs`**, module doc comment: ADR 0032 Q-E2, Q-E21; "one instance is one process of
     the backend; the worker, each pool thread and the import own one each; ExifTool is today's
     only backend". The trait, with exactly these methods and the signatures of the `ExifTool`
     methods of the same names (`read.rs`, `lib.rs`, `focus_point.rs`, `camera_data.rs`,
     `edit.rs`, `capture_time.rs`):

     ```rust
     pub trait MetadataBackend: Send {
         fn version(&mut self) -> Result<ToolVersion>;
         fn is_broken(&self) -> bool;
         fn read_folder_values(&mut self, images: &[PathBuf]) -> Result<FolderValues>;
         fn read_metadata(&mut self, image: &Path, fallback: Fallback) -> Result<MetadataRead>;
         fn read_metadata_many(&mut self, images: &[PathBuf], fallback: Fallback)
             -> Vec<(PathBuf, Result<MetadataRead>)>;
         fn read_focus_point(&mut self, image: &Path) -> Result<Option<FocusPoint>>;
         fn read_camera_data(&mut self, image: &Path) -> Result<CameraData>;
         fn write_rating_safely(&mut self, image: &Path, rating: &Rating, options: &EditOptions,
             checks: &dyn ImageCheck, journal: &Journal) -> Result<WriteReport, EditError>;
         fn write_orientation_safely(&mut self, image: &Path, orientation: u16,
             checks: &dyn ImageCheck, journal: &Journal) -> Result<WriteReport, EditError>;
         fn write_capture_time_safely(&mut self, image: &Path, change: &CaptureTimeChange,
             options: &EditOptions, checks: &dyn ImageCheck, journal: &Journal)
             -> Result<CaptureTimeReport, EditError>;
         fn write_edits_safely(&mut self, image: &Path, edits: &[Edit], options: &EditOptions,
             checks: &dyn ImageCheck, journal: &Journal) -> Result<EditReport, EditError>;
         fn apply_template_file_safely(&mut self, image: &Path, template: &TemplateFile,
             options: &EditOptions, checks: &dyn ImageCheck, journal: &Journal)
             -> Result<EditReport, EditError>;
     }
     ```

     (`Result` is the crate's; the types are where they are today.) Each method's doc comment is
     one line naming the `ExifTool` method it stands for. `version` and the version check stay
     ExifTool's form (`ToolVersion`, `MIN_EXIFTOOL_VERSION`) in H1 (Q-E21).
  2. **The factory:**

     ```rust
     pub trait BackendFactory: Send + Sync {
         /// Starts one instance (today one ExifTool process).
         fn start(&self) -> Result<Box<dyn MetadataBackend>>;
     }
     ```

     and `#[derive(Clone, Debug)] pub struct ExifToolFactory { program: String, pre_args:
     Vec<String> }` with `ExifToolFactory::new(program: &str, pre_args: &[&str])`,
     `ExifToolFactory::shipped()` (the program of `exiftool_program()`, no leading arguments, as
     `ExifTool::start()`). Its `start` is `ExifTool::start_with(&self.program, …)` boxed. (T427
     adds a `pre_args()` getter when it needs one; not here, where nothing would call it.)
  3. **`impl MetadataBackend for ExifTool`**, each method calling the inherent one with the path
     form, for example `ExifTool::read_metadata(self, image, fallback)`, so that a method can
     never call itself. Nothing else in `ExifTool` changes.
  4. **`lib.rs`:** `pub mod backend;` and `pub use backend::{BackendFactory, ExifToolFactory,
     MetadataBackend};`.
  5. **`test_support.rs`:** an in-process fake for the later tasks' tests, `#[cfg(test)]` as the
     module is: `pub(crate) struct FakeBackend` and `pub(crate) struct FakeFactory`.
     - `FakeFactory` holds the fake's settings (its version as `Result<ToolVersion, String>`, a
       start error `Option<String>`, and `broken_after: Option<usize>`), an
       `Arc<AtomicUsize>` counting its starts, and an `Arc<Mutex<Vec<String>>>` call log shared
       by all its instances; `start` fails with the start error when one is set (as
       `Error::Io(std::io::Error::other(text))`), else gives a `FakeBackend`;
     - it is made by `FakeFactory::new(version: Result<ToolVersion, String>)` with
       `with_start_error(text)` and `with_broken_after(n)`, and read by `starts(&self) ->
       Arc<AtomicUsize>` and `log(&self) -> Arc<Mutex<Vec<String>>>`, which give clones, so a test
       keeps them before the factory is put in an `Arc<dyn BackendFactory>`. Each is used by this
       task's own test (no dead-code warning in the test build);
     - every read and write method adds one line to the log, `"<method> <file name>"` (the first
       image's file name for a list, `"<method>"` alone for an empty list), and counts one call;
       `version` and `is_broken` are not logged and not counted; the count is the instance's
       own (a new instance starts at 0); `is_broken` is true once `broken_after` calls were made (a plain counter: `is_broken` takes `&self` and only reads
       it); a broken fake keeps answering as before (the callers drop it); `version` answers the
       settings' version (an `Err(text)` as `Error::ExifTool(text)`);
     - the reads answer `FolderValues::default()`, `Ok(None)` and `CameraData::default()`;
       `read_metadata` and each entry of `read_metadata_many` answer
       `Err(Error::ExifTool("fake backend".to_string()))`; every write answers
       `Err(EditError::Read(Error::ExifTool(format!("fake backend: {method}"))))`.
- **Tests to add:**
  - `backend.rs`: an `ExifToolFactory::new` over the fake ExifTool of `test_support`
    (`fake_exiftool("version=13.64")`; its `Vec<String>` arguments turned into `&[&str]`; the
    `normal` mode does not answer a version) starts a `Box<dyn MetadataBackend>` whose `version`
    is 13.64 and which is not broken; a factory whose program does not exist gives the start error;
  - `test_support.rs` or `backend.rs`: a `FakeFactory` counts its starts, logs a read and a
    write, answers the version it was given, and becomes broken after `broken_after` calls;
  - `tests/golden.rs`: every golden test runs through `Box<dyn MetadataBackend>` from an
    `ExifToolFactory` (`PW_EXIFTOOL_PL` through `perl`, else `shipped()`), not through `ExifTool`
    directly; the listings of point 3 of T425 still use ExifTool itself (`execute`, a second
    process beside the backend; accepted). **No expected file
    changes** (`git diff crates/pw-metadata/tests/golden/` is empty): that is the proof that the
    trait gives the same answers.
- **Not in this task:** any caller (`write_pool.rs`, `worker.rs`, `pw-loupe`): T427–T430. The
  template files (`template_file.rs`, `template_io.rs`), `restart()` and `execute` stay outside
  the trait (Q-E2, Q-E21).
- **Rules:** `docs/tasks/README.md`; no new dependency; no panic path in non-test code.
- **Done when:** `.\tools\check.ps1` is all OK, no file under `tests/golden/` changed, and
  `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added; waits for T425 |
| 2026-12-03 | Blocked | Cold read: all twelve signatures, the types' places, `Send`, object safety and the fake's types match the code; fixed: the fake ExifTool's mode `version=13.64` (`normal` answers no version); `pre_args()` left to T427 (dead code here); `"fake backend".to_string()`; the fake's log, count and broken state made exact; the listings' second process named |
| 2026-12-03 | Blocked | Chain review (in T425's log): the fake's constructor and its `starts()` and `log()` named; `broken_after` counts per instance |
| 2026-12-04 | Open | T425 Done; cold read and chain review are in the log above |
