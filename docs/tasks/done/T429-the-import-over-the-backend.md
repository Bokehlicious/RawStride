# T429. ADR 0032 H1e: the import over the backend — Done

- **Why:** the import worker writes a template to each copied image with ExifTool, which it
  starts itself from a program name (`import_worker.rs`: `WriteContext`, `ExifToolProgram`,
  `IptcRuntime::exiftool`, `ShotWriter::write_template`, `submit_template`). For ADR 0032's seam
  (Q-E2) it takes one `BackendFactory`, as the metadata worker does since T428. And (Q-E20) its
  single process, never replaced once broken (H0; `known-limits.md`, "ExifTool leftovers", item
  (1)), is dropped after a write that broke it, as the worker's is, so the next write starts a
  new one. The app uses four processes, so a user sees no change. Fifth of the chain T425 → … →
  T430.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/import_worker.rs`,
  `docs/test-inventory.md`.
- **Model:** Opus — the import's thread and its write pool (README, Model: concurrency).
- **What** (line numbers as of 2026-12-03, a guide only; the tests start at about line 1196):
  1. **`WriteContext`** (about line 37) holds `backend: Arc<dyn BackendFactory>` in place of
     `exiftool_program: Option<ExifToolProgram>`; `ExifToolProgram` and `exiftool_args` go.
  2. **`ImportWorker::start_with_backend(backend: Arc<dyn BackendFactory>, journal:
     Option<Journal>, checks: Arc<dyn ImageCheck + Send + Sync>, write_processes: usize) ->
     io::Result<Self>`** is the one constructor that builds the `WriteContext`.
     `start_with_processes` uses `ExifToolFactory::shipped()` (what `ExifTool::start()` and
     `WritePool::start` use today); `start`, `start_with_exiftool`, `start_with_exiftool_args` and
     `start_with_exiftool_args_and_processes` stay for the tests, each over
     `ExifToolFactory::new(program, args)` or `shipped()`, with unchanged behaviour.
  3. **`IptcRuntime`** (about line 680) holds `backend: &mut Option<Box<dyn MetadataBackend>>`
     (the import thread's single instance, kept across imports as today) and no
     `exiftool_program`; the import thread's own variable (about line 354) and `run_import`'s
     parameter (about line 523) follow.
  4. **`write_template`** (about line 1117) starts the instance with
     `self.runtime.write.backend.start()`; the version check and its texts
     (`exiftool_too_old_text`, `exiftool_unavailable_text`, the start error's line) stay as they
     are. **New (Q-E20):** after `apply_template_file_safely`, if the instance `is_broken()`, it
     is dropped (`*self.runtime.backend = None`), so the next write of this import, or of a
     later one, starts a new one. The write's own result is listed as today.
  5. **`submit_template`** (about line 1052) starts its pool with
     `WritePool::start_with_backend(Arc::clone(&self.runtime.write.backend), processes)`.
  6. The doc comments that name "the ExifTool program" of these items say "the backend's
     factory" where the program is meant; user-visible texts do not change (Q-E21).
  7. **The `use` lines:** the product code no longer names `ExifTool` (`use pw_metadata::{ExifTool,
     …}`, about line 18); the tests, which still use it (`required_exiftool`,
     `imported_headline`), get their own `use`. To keep the factory (`runtime.write.backend`) and
     the instance apart, the instance field may be named `backend_instance` or similar.
  8. **The tests' setup** builds the private structs directly and must follow points 1 and 3
     (their assertions stay as they are; this is the task's change, not a weakening, README rule
     5): `WriteContext { exiftool_program: … }` (about lines 2192, 2247, 2293, 2414, 3040, 3083,
     3153), the helper `write_context` (about line 2711), `IptcRuntime { exiftool,
     exiftool_program, … }` (about lines 2202, 2853, 3219, 3273, 3339, 3442),
     `write.exiftool_program.as_ref().unwrap().program` (about lines 3211, 3265, 3331, 3434) and
     `import_events`' parameter (about line 2668) use `ExifToolFactory::new(program, args)` (or
     `shipped()` where the program was `None`). The test at about line 2181, whose runtime named
     `"missing-exiftool"` while its context had none, gets `ExifToolFactory::new(
     "missing-exiftool", &[])`.
- **Tests to add** (`import_worker.rs`'s tests; a small fake of the tests' own implementing
  `pw_metadata::MetadataBackend` and `BackendFactory`, since `pw-metadata`'s `FakeFactory` is
  not public: version 13.64; `apply_template_file_safely` answers `Ok` with an unchanged report
  and logs the image's file name; `is_broken` true after its first write when the test asks;
  every other method an error, and `read_metadata_many` one error per image; `ToolVersion {
  major: 13, minor: 64 }` and `EditReport { report: WriteReport::Unchanged, notices: vec![] }`
  can be built outside `pw-metadata`; the tests' helpers `import_events`, `creator_template`,
  `TempDirs::write_image` and `test_journal`):
  - **Q-E20:** an import of two images with a template and one write process over a fake whose
    first instance breaks after its first write: both images are written (the log has both
    names), the factory counts two starts, and the import's `iptc_errors` is empty;
  - the same with an instance that does not break: one start for both images, and one start in
    all for two imports in a row (the instance is kept across imports, as today). The second
    import copies new images (other files, or another destination): an import of the same card
    to the same destination copies nothing and would show nothing;
  - with four write processes the pool is started over the same factory (the fake's log has
    both images);
  - every existing import test passes unchanged.
- **Not in this task:** `main.rs` (T430); the template thread `template_io.rs` (H3b, Q-E21).
  The reviewer removes item (1) of "ExifTool leftovers" from `known-limits.md` at this task's
  Done (Q-E20).
- **Accepted (chain review):** `ExifToolFactory::shipped()` finds the program when the factory is
  made, while the import today finds it at each start: an `exiftool.exe` put into or taken out of
  the program folder while RawStride runs is no longer seen until the next start of RawStride.
- **Rules:** `docs/tasks/README.md`; no other change in behaviour; no user-visible text changes.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added; waits for T428 |
| 2026-12-03 | Blocked | Cold read: doable with the named files; line numbers match; only `main.rs` calls a constructor outside the tests; every trait type is public, so a fake in `pw-loupe` works; T427's `cfg(test)` method is not seen. Fixed: the tests' setup that builds `WriteContext` and `IptcRuntime` named as part of the task (point 8), the `use` lines (point 7), the fake's `read_metadata_many` and constructible types, the second import needs new images |
| 2026-12-03 | Blocked | Chain review (in T425's log): the known-limits item's removal at Done and the program found once by the factory (accepted) named |
| 2026-12-04 | Open | T428 Done; cold read and chain review are in the log above |
| 2026-12-04 | Ready for review | The import uses one backend factory for serial writes and its write pool. A broken serial instance is dropped after its write, so the next write starts another instance. Healthy instances are reused across imports. The ExifTool constructors and existing error texts remain, with the accepted program lookup at factory creation. Adapted the existing test setup and added three tests for replacement, reuse and pooled writes. All 51 import worker tests passed. The ordinary check passed 3,427 tests with 123 ignored. All 11 ordinary golden tests passed and the golden files are unchanged. The test inventory and ExifTool leftovers item (1) are for the reviewer. Ran outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 4bd104414c347a9981d2921ae28cf9a61700ef31<br>Tested state: files bfea03b402d93ac41cbb49c8065fb7c77361bb1d025449150651b2cb34280b50<br>End<br>Tested state: HEAD 4bd104414c347a9981d2921ae28cf9a61700ef31<br>Tested state: files bfea03b402d93ac41cbb49c8065fb7c77361bb1d025449150651b2cb34280b50<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Done | Review (reviewer, and one fresh review agent at the owner's yes): points 1–8 and every test as written; apart from Q-E20 and the accepted program lookup no change in behaviour (`shipped()` starts what `ExifTool::start()` did, and `WritePool::start`/`start_with` already went through `start_with_backend`; the version check, its texts and the kept instance unchanged). The Q-E20 drop sits after `apply_template_file_safely` and before the result is listed; the first new test fails without it. Existing tests: setup only (point 8), no assertion changed. The two lines over 100 characters in the tests were there before. The reviewer's `.\tools\check.ps1`: all OK, 3427 passed, 123 ignored; no clippy warnings. `docs/test-inventory.md` updated by the reviewer (Codex): `pw-loupe` row 1938/1, its description and the total. `known-limits.md`: "ExifTool leftovers" item (1) removed (Q-E20), the numbers kept since T430 names item (3). Leftovers: none. No change log line (the app uses four processes). T430 set Open |
