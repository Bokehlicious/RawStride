# T428. ADR 0032 H1d: the metadata worker over the backend — Done

- **Why:** the metadata worker keeps a program name and leading arguments, and starts its own
  process and its write pool from them (`worker.rs`: `MetadataWorker::start_with`, `run`,
  `OwnProcess`, `run_pooled`). For ADR 0032's seam (Q-E2) it takes one `BackendFactory` and
  starts both from it, so a second backend (Q-E11) can later be put behind the same worker. The
  behaviour does not change. Fourth of the chain T425 → … → T430.
- **Crates:** `pw-metadata`. **Files:** `crates/pw-metadata/src/worker.rs`,
  `crates/pw-metadata/src/write_pool.rs` (only point 4), `docs/test-inventory.md`.
- **Model:** Opus — the worker's threads, queue and pool (README, Model: concurrency).
- **What** (line numbers as of 2026-12-03, a guide only; `worker.rs` has its tests from about
  line 1422):
  1. **`MetadataWorker::start_with_backend(factory: Arc<dyn BackendFactory>, setup:
     Option<WriteSetup>) -> Result<Self>`** holds what `start_with` (about line 373) does today.
     `start(setup)` is `start_with_backend(Arc::new(ExifToolFactory::shipped()), setup)` and
     `start_with(program, pre_args, setup)` is `start_with_backend` over
     `ExifToolFactory::new(program, pre_args)`; their doc comments say so.
  2. **`run` and `OwnProcess`** (about lines 650–720) hold the `Arc<dyn BackendFactory>` in place
     of `program` and `pre_args`; the first start and every later one use
     `write_pool::start_backend` with the factory and `first_version`, as today.
  3. **`run_pooled`** (about line 816) starts its pool with
     `WritePool::start_with_backend(Arc::clone(&own.factory), processes)`. A failed pool start is
     answered as today (`WriteError::Other`, tried again with the next write).
  4. **`write_pool.rs`:** `start_tool` is removed if nothing calls it any more (no
     `allow(dead_code)`; only `worker.rs` calls it today). Imports left used only in doc links
     must not warn in the non-test build: `exiftool_program` in `worker.rs` (about line 90,
     once `start` uses `ExifToolFactory::shipped()`), and anything `start_tool`'s removal
     leaves unused in `write_pool.rs` (T427 already handled its `ExifTool` import); the doc
     links then use full paths (`crate::exiftool_program`).
  5. `MetadataWorker::exiftool_version`, `EXIFTOOL_TOO_OLD`, `WriteError::ExifToolTooOld` and
     every text keep their names and words (Q-E21). The module doc comment says where the
     factory comes in.
- **Tests to add** (`worker.rs`'s tests, with T426's `FakeFactory`, its start counter and log
  cloned before it is put in the `Arc<dyn BackendFactory>`; the module's helpers `next_event`,
  `write_result`, `read_result` and `wait_for_version`, about lines 1467–1995):
  - a worker over a `FakeFactory` with version 13.64 (`ToolVersion { major: 13, minor: 64 }`)
    and a setup of one process: `read_ratings` is answered `RatingsRead` with `Ok` of an empty
    map and three empty maps, and a `write_rating` is answered `RatingWritten` with
    `Err(WriteError::Other("ExifTool: fake backend: write_rating_safely"))` (what
    `WriteError::from` gives); the fake's log contains both calls; `exiftool_version()` is
    `Some(Ok(13.64))`;
  - the same with four processes: the write goes to the pool (the factory counts exactly two
    starts after the write's event: the worker's own and the first pool thread's) and is answered
    the same way;
  - a `FakeFactory` with version 13.00, once with one process and once with four:
    `exiftool_version()` is `Some(Ok(13.00))`, a write is answered `WriteError::ExifToolTooOld`
    and the fake logs no write, a read is answered;
  - a `FakeFactory` with a start error `text`: `exiftool_version()` is
    `Some(Err("I/O error: text"))`, and a read is answered `Err` with the same text (the read
    tries a new start: the counter goes up);
  - every existing worker test passes unchanged (those over the fake or real ExifTool go
    through `start_with`, now the factory), and the tests that make the pool start fail
    (`FAIL_START_WHILE`) still do.
- **Not in this task:** the import (T429); `main.rs` (T430); a timeout or a caught panic for the
  reads (Q-E15, Q-E21).
- **Rules:** `docs/tasks/README.md`; no change in behaviour (the golden tests and every existing
  test pass with no expected file changed). The golden tests call the trait directly, not the
  worker; what shows the worker unchanged is its own tests.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff crates/pw-metadata/tests/golden/` is
  empty, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added; waits for T427 |
| 2026-12-03 | Blocked | Cold read: doable with the named files; names, line numbers, events and the `FAIL_START_WHILE` flow match; `MetadataWorker::start_with` (pw-imagecheck's example, pw-loupe's tests) keeps its signature. Fixed: exact event fields and texts (`"ExifTool: fake backend: …"`, `"I/O error: …"`), the test helpers named, the counter and log cloned before the `Arc`, too old tested with one and four processes, unused imports after `start_tool` goes |
| 2026-12-03 | Blocked | Chain review (in T425's log): `write_pool.rs`'s `ExifTool` import moved to T427; the golden tests' limit as proof named |
| 2026-12-04 | Open | T427 Done; cold read and chain review are in the log above |
| 2026-12-04 | Ready for review | The worker uses one factory for its own backend, retries and the write pool. The ExifTool constructors and the version and error handling keep their existing behavior. Removed the unused `start_tool` wrapper. Three new tests cover serial and pooled reads and writes, the minimum version and retrying a failed backend start. The existing failed pool-start test passed. The ordinary check passed 3,424 tests with 123 ignored. The 11 ordinary golden tests passed in 1.75 s, and the golden files are unchanged. The test inventory is for the reviewer under the Codex task rules. Ran outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Cargo reported incremental cache hard-link warnings, and Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 00fd1a274ea2f6bbf272d847b5aed220d1c5ffe9<br>Tested state: files 16091222c4a235e7ef36def9dca02bc226489e246a814276faf4daa9e470ca88<br>End<br>Tested state: HEAD 00fd1a274ea2f6bbf272d847b5aed220d1c5ffe9<br>Tested state: files 16091222c4a235e7ef36def9dca02bc226489e246a814276faf4daa9e470ca88<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Done | Review (reviewer, and one fresh review agent at the owner's yes): points 1–5 and every test as written; no change in behaviour (`start_tool` was `start_backend` over `ExifToolFactory::new`, and `WritePool::start_with` already went through `start_with_backend`; first start, retry, dropping a broken instance and the pool's failed start unchanged); the "exactly two starts" cannot race, as pool threads start an instance only at a job. Left as it is: `start`'s doc comment no longer names the program folder or PATH (the `exiftool_program` link says it), a wording note only. `cargo doc`: no new warning (the two redundant-link notes in `write_pool.rs` are T427's). The reviewer's `.\tools\check.ps1`: all OK, 3424 passed, 123 ignored; no clippy warnings. Golden files unchanged. `docs/test-inventory.md` updated by the reviewer (Codex): `pw-metadata` unit row 630/4, its description and the total. Leftovers: none. No change log line. T429 set Open |
