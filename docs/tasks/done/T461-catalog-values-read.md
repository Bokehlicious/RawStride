# T461. Metadata: the catalog's read and a low-priority read worker (ADR 0030 K3b) — Done

- **Why:** ADR 0030 §5.3: the catalog reads per image the values a folder tab shows and filters on
  (K-Q29), every language of a text (K-Q30), and a position from three places (K-Q29, the step
  plan's note of 2026-11-27); the index has its own read-only ExifTool processes at low priority,
  apart from the window's (K-Q33). This task gives `rawstride-metadata` one batch read of those
  values and a worker that runs it with a low-priority ExifTool. The shell's index that uses them
  is T463. Second of six tasks: T460 → T461 → T462 → T463 → T464 → T465.
- **Crates:** `rawstride-metadata` (and one match arm in `rawstride`). **Files:**
  - `crates/rawstride-metadata/src/catalog_values.rs` (new);
  - `crates/rawstride-metadata/src/lib.rs` (the module, its `pub use`);
  - `crates/rawstride-metadata/src/read.rs` (a batch read that keeps the JSON objects; `exif_fields`
    made `pub(crate)`);
  - `crates/rawstride-metadata/src/reconcile.rs` (`camera_position` and `CameraPosition` made
    `pub(crate)`, nothing else);
  - `crates/rawstride-metadata/src/backend.rs`, `crates/rawstride-metadata/src/exiftool.rs` and
    `crates/rawstride-metadata/src/worker.rs` (points 4 and 5);
  - `crates/rawstride/src/metadata.rs` (one arm in `apply`'s match on `WorkerEvent` for the new
    event, which the window's worker never asks for: it is ignored);
  - `crates/rawstride-metadata/tests/catalog_values.rs` (new);
  - `docs/test-inventory.md`.
- **Model:** Opus — the metadata worker's backend trait, requests and events, and a process start
  flag on Windows; more than one crate.
- **What:**
  1. **The values** (`catalog_values.rs`):
     ```rust
     pub struct CatalogValues {
         pub rating: Rating,                    // stars and label, empty when unrated
         pub xmp_capture_time: Option<String>,  // as FolderValues::capture_times gives it
         pub title: LanguageTexts,
         pub description: LanguageTexts,
         pub copyright_notice: LanguageTexts,
         pub headline: Option<String>,
         pub city: Option<String>,
         pub country: Option<String>,
         pub location: Option<String>,          // Iptc4xmpCore:Location (Sublocation)
         pub keywords: Vec<String>,
         pub person_shown: Vec<String>,
         pub creators: Vec<String>,
         pub position: Option<(f64, f64)>,      // latitude, longitude in signed degrees
     }
     pub struct LanguageTexts { pub shown: Option<String>, pub others: Vec<String> }
     ```
     (`Debug, Clone, Default, PartialEq`). Every text is the reconciled value a folder tab's
     filter takes (`FilterValues::from_metadata`'s properties, blank texts skipped). For a
     language alternative, `shown` is the `x-default` entry when it is not blank, else the first
     entry that is not blank; `others` are the remaining entries that are not blank, in the file's
     order. For a plain text, `shown` is the text and `others` empty. `headline`, `city`, `country`
     and `location` are the first value. The rating, label and XMP capture time are exactly what
     `read_folder_values` gives a folder tab for the image (`ratings`, absent meaning unrated, and
     `capture_times`), so a catalog image sorts and filters as in a folder tab.
  2. **The position** (K-Q29, in this order, the first that gives both coordinates):
     (a) the XMP properties `exif:GPSLatitude` and `exif:GPSLongitude` of the image's XMP: the
     sidecar for a kind that `supports_sidecar`, the embedded XMP otherwise. With the read's
     options (`-G1 -n -api structformat=jsonq`) they are the keys `XMP-exif:GPSLatitude` and
     `XMP-exif:GPSLongitude` of the sidecar's or the file's JSON object, quoted signed decimal
     degrees, parsed to `f64`. The reconciliation does not keep them (the step plan's note).
     (b) the camera's Exif GPS position as `reconcile`'s `camera_position` reads it from the
     file's `exif_fields`; **not** from the reconciled `Iptc4xmpExt:LocationCreated`, into which
     the reconciliation copies or reconciles the camera's position (`reconcile_camera_gps`), so
     that (b) wins over (c) as K-Q29 says.
     (c) the first entry of the XMP's own `Iptc4xmpExt:LocationCreated` (as read, before the
     camera's position is merged) with both `exif:GPSLatitude` and `exif:GPSLongitude`.
     A value that is not a finite number or lies outside ±90 / ±180 is not used, and the next
     place is tried. A DNG whose position is only in a sidecar gets none (Q5; ADR 0030 §5.3).
  3. **The read** (`catalog_values.rs`, `read.rs`, on `ExifTool`):
     `pub fn read_catalog_values(&mut self, images: &[PathBuf]) -> Result<Vec<(PathBuf,
     Result<CatalogValues>)>>`: one entry per image in the order given.
     - **The caller's rule:** every image of one call lies in **one folder** (T463 makes its
       chunks so). `read_folder_values` keys its answers by file name, so two folders' `IMG_0001`
       would collide; the function returns an error (outer) when the images are not all in one
       folder.
     - It makes one `read_folder_values` call and one batch read of the files' and sidecars' JSON
       objects (a new `pub(crate)` function in `read.rs` beside `read_metadata_many`, which keeps
       each image's `MetadataObjects` so (a) and (c) can be read; `read_metadata_many` keeps its
       behaviour), so three ExifTool calls at most, the second and third on files the system has
       just cached. Fewer calls only if a test shows the same values.
     - **Outer `Err`:** `read_folder_values` fails, or the process fails for the whole batch
       (cannot start, crashed, broken stream). The caller then treats no image as unreadable
       (T463).
     - **Inner `Err`:** that image's own read failed (for example it does not exist or ExifTool
       cannot read it); the others keep their values. A RAW without a sidecar is not an error:
       its XMP values are empty.
  4. **The backend** (`backend.rs`): `MetadataBackend` gets `fn read_catalog_values(&mut self,
     images: &[PathBuf]) -> Result<Vec<(PathBuf, Result<CatalogValues>)>>` with a **default body**
     that returns an error ("not supported by this backend"), so the existing fakes
     (`test_support.rs`'s `FakeBackend`, `rawstride`'s `FakeImportBackend`) need no change;
     `ExifTool`'s implementation calls point 3.
  5. **A low-priority worker** (`backend.rs`, `exiftool.rs`, `worker.rs`):
     - `ExifToolFactory` gets a `low_priority: bool` field and `pub fn low_priority(self) ->
       Self`. An ExifTool process it starts is created on Windows with
       `BELOW_NORMAL_PRIORITY_CLASS` (`0x0000_4000`) besides `CREATE_NO_WINDOW`; other platforms:
       unchanged. `ExifTool` keeps the flag, so `restart` starts the new process with the same
       priority. `ExifTool::start_with` keeps its signature and normal priority; the creation
       flags are built by a small pure function (`fn creation_flags(low_priority: bool) -> u32`)
       that the unit test reads.
     - `MetadataWorker::start_low_priority() -> Result<Self>`: `start_with_backend` with
       `ExifToolFactory::shipped().low_priority()` and no `WriteSetup`, so every write it might
       be given fails with `WriteError::NoJournal` (it is read-only).
     - `MetadataWorker::read_catalog_values(&mut self, images: Vec<PathBuf>) ->
       Result<RequestId, SubmitError>` and `Event::CatalogValuesRead { id: RequestId, values:
       Result<Vec<(PathBuf, Result<CatalogValues, String>)>, String> }` (errors as text), made as
       `read_filter_values` and `Event::FilterValuesRead` are, including `id_of`.
     - Windows documents no way to give another process a low disk priority; the index's own
       threads get it in T463. The module comment says that ExifTool's disk reads keep normal
       disk priority.
- **Tests to add** (`tests/catalog_values.rs`, with ExifTool as the crate's other integration tests
  start it (`PW_EXIFTOOL_PL` honoured as in `tests/read.rs`); the RAW stand-ins, sidecars and
  fixtures of `tests/read.rs` and `tests/golden/` copied to a temporary folder):
  1. A JPEG with Title in `x-default` and `sv`, Description, Headline, keywords, Person Shown,
     creators, City, Country, Location, rating 3 and label `Red`: every field as point 1 says,
     Title's `shown` the `x-default` text and `others` the `sv` text. A Title whose `x-default` is
     blank: `shown` the first other entry.
  2. A RAW stand-in of a sidecar kind with a sidecar that has rating 4, `exif:DateTimeOriginal`
     and `exif:GPSLatitude`/`exif:GPSLongitude`: the rating and the XMP capture time equal what
     `read_folder_values` gives for the same file, and the position is the sidecar's.
  3. The same RAW stand-in without a sidecar: `Ok` with empty values.
  4. The position's order: a JPEG with XMP `exif:GPS*` and Exif GPS gives the XMP one; Exif GPS
     and different Location Created coordinates give the Exif one; only Location Created's
     coordinates give those; an XMP latitude of 95 with Exif GPS gives the Exif one (if ExifTool
     refuses to write 95, the test writes the XMP packet by hand).
  5. A missing file among two good ones in the same folder: its inner entry is an error, the
     others have values, in the order given. Images from two folders: an outer error.
  6. A worker made as `start_low_priority` makes it, but over the test's ExifTool
     (`start_with_backend(Arc::new(ExifToolFactory::new(…).low_priority()), None)`), answers
     `read_catalog_values` with `Event::CatalogValuesRead` holding the same values as the direct
     call, and a `write_rating` sent to it fails with `NoJournal`.
  7. (unit test in `exiftool.rs`) `creation_flags(true)` includes `0x0000_4000` and
     `0x0800_0000` on Windows; `creation_flags(false)` only `0x0800_0000`.
- **Not in this task:** using the worker (T463); RawStride's fast Exif read, which the shell does
  (T463); the order of the position if L1 decides another (ADR 0030 K-Q29).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No new dependency and no `Cargo.toml` change. The safe write and the write plan are not touched.
  `docs/tasks/README.md` rules 1–13. A test that seems wrong: stop and ask.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added (ADR 0030 K3, K-Q29–K-Q42 decided by the owner 2026-12-06) |
| 2026-12-06 | Blocked | Cold read: rewritten. Named also `read.rs` (a batch read keeping the JSON objects), `reconcile.rs` (`camera_position` made `pub(crate)`) and `rawstride`'s `metadata.rs` (one arm for the new event); the backend trait gets the read with a default body so the fakes need no change; the position's keys and form said, and (b) taken from Exif before the reconciliation merges it into Location Created; one call's images in one folder, since `read_folder_values` keys by file name; up to three ExifTool calls; an outer error for a failure of the whole batch; a blank `x-default`; the priority kept over a restart and read from a pure flags function; tests use the test's ExifTool and an Exif-against-Location-Created case |
| 2026-12-06 | Open | T460 is Done. |
| 2026-12-06 | Ready for review | Implemented catalog metadata batches, position precedence and the read-only low-priority worker. Added six ExifTool integration tests and one Windows creation-flags test. All five checks passed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 3a84e6c09d2b830531d26a16e8e43ba6b3df5581<br>Tested state: files 757e41ac781294975ca12a66a44f771b33a1501fffd770f2c671fbb3b290fb7d<br>Tested state at end:<br>Tested state: HEAD 3a84e6c09d2b830531d26a16e8e43ba6b3df5581<br>Tested state: files 757e41ac781294975ca12a66a44f771b33a1501fffd770f2c671fbb3b290fb7d<br>Tested state: unchanged during the run |
| 2026-12-06 | Open | Review with one independent reviewer. Ordinary Windows check all OK outside the sandbox with the process locale set to C and `PW_TESTDATA` set. Same tested state as above, 3,624 passed, 135 ignored, 0 failed and no clippy code warnings. **Return for point 3:** a zero-byte JPEG in a batch with a valid JPEG produces `Error: File is empty` on ExifTool 13.64's stderr and a JSON object with only `SourceFile`. The catalog accepts that object. The sibling sidecar read has the same gap. The independent review's example: “With a valid RAW and a zero-byte matching `.xmp`, expect the same SourceFile-only success and empty catalog fields unless both the file and sidecar requests ask for this tag (only on new catalog path if keeping `read_metadata_many` behavior).” Request `-Error` for both catalog JSON reads. Cover the empty JPEG and the empty RAW sidecar with real ExifTool tests asserting an inner error and a successful sibling. Keep the existing `read_metadata_many` behavior.<br>**Needs scope decision:** “For a JPEG with undeclared IPTC City containing legacy byte 0x80, the catalog text is € but the Latin-1 folder filter sees U+0080.” The catalog fixes its encoding to the default while the folder filter uses the user's setting. The explicit T461 API and T463 wiring do not carry the setting. Decide how to pass it and what to do with existing catalog rows after a setting change.<br>**Pre-existing in the shared folder read:** “`[IMG_1.NEF, IMG_1.ARW]` in one folder both use `IMG_1.xmp`, and the `HashMap<String, PathBuf>` overwrites the first owner, so one image's catalog rating and corrected time vanish when batched together but return when read singly/reordered.” T461 is required to match the shared read. Give the shared-reader issue a home before Done. |
| 2026-12-06 | Ready for review | Addressed point 3 by requesting the ExifTool Error tag for both catalog JSON reads. Two ExifTool regression tests verify that an empty JPEG or RAW sidecar fails only its own entry and that the existing metadata batch keeps its behavior. Owner decision (2026-12-06): track the catalog fallback encoding setting and rereading existing catalog rows after a setting change separately from T461. The reviewer also needs to file the pre-existing shared-sidecar rating and capture-time issue before Done.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 3a84e6c09d2b830531d26a16e8e43ba6b3df5581<br>Tested state: files e193c9af08565e96648d957ce6060dd34000729cfb9557eeeb2ccde96719544a<br>Tested state at end:<br>Tested state: HEAD 3a84e6c09d2b830531d26a16e8e43ba6b3df5581<br>Tested state: files e193c9af08565e96648d957ce6060dd34000729cfb9557eeeb2ccde96719544a<br>Tested state: unchanged during the run |
| 2026-12-06 | Done | The reviewer and the same independent reviewer verified that the catalog requests ExifTool's per-file error for both images and sidecars. Both regressions passed, including a successful sibling in each batch and unchanged ordinary metadata reads. The ordinary Windows check was all OK outside the sandbox with the process locale set to C and `PW_TESTDATA` set. Tested state matched the row above. Test inventory verified: 3,626 passed, 135 ignored, 0 failed, eight catalog metadata integration tests and no clippy code warnings. The fallback decision is in ADR 0030 §5.3 with a backlog entry. The shared-sidecar issue is next under Reserved for outside contributors once a slot opens. T462 set Open. |
