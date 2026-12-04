# T427. ADR 0032 H1c: the write pool over the backend — Open

- **Why:** the write pool's jobs get an `&mut ExifTool` and its threads start ExifTool themselves
  (`write_pool.rs`: `Job<T>`, `Running`, `start_tool`, `run_job`). For ADR 0032's seam (Q-E2) they
  must use T426's `MetadataBackend` and `BackendFactory`. The behaviour does not change. Third of
  the chain T425 → … → T430.
- **Crates:** `pw-metadata`, `pw-loupe` (one closure). **Files:**
  `crates/pw-metadata/src/write_pool.rs`, `crates/pw-metadata/src/backend.rs`,
  `crates/pw-metadata/src/worker.rs` (only what point 5 names),
  `crates/pw-loupe/src/import_worker.rs` (only what point 5 names), `docs/test-inventory.md`.
- **Model:** Opus — concurrency (the pool's threads), and more than one crate.
- **What** (line numbers as of 2026-12-03, a guide only):
  1. **`Running`** (about line 52): `tool: Box<dyn MetadataBackend>`.
  2. **`start_backend(factory: &dyn BackendFactory, first: Option<&OnceLock<VersionResult>>)
     -> Result<Running, String>`** does what `start_tool` (about line 61) does today, with
     `factory.start()` in place of `ExifTool::start_with`; the start error's text is the same
     (`error.to_string()`). `start_tool(program, pre_args, first)` stays, as
     `start_backend(&ExifToolFactory::new(program, pre_args), first)`, for the worker's own
     process until T428.
  3. **`Job<T>`** (about line 121): `Box<dyn FnOnce(&mut dyn MetadataBackend) -> T + Send>`.
     `JobAnswer` is unchanged (`TooOld` keeps `ToolVersion`, Q-E21).
  4. **The pool over a factory:** `pub fn WritePool::start_with_backend(factory: Arc<dyn
     BackendFactory>, n: usize) -> Result<Self>` holds what `start_with` (about line 200) does
     today; each thread gets an `Arc` clone and `work` and `run_job` use `start_backend`;
     `run_job` gives the job `&mut *process.tool`. `start(n)` and `start_with(program, pre_args,
     n)` stay, as `start_with_backend` over an `ExifToolFactory`.
     **The test hook** `tests::fail_start_if_asked` (about lines 202 and 427) moves into
     `start_with_backend`: `BackendFactory` (`backend.rs`) gets one more method,
     `#[cfg(test)] fn fails_pool_start(&self) -> crate::Result<()> { Ok(()) }`, which
     `ExifToolFactory`'s impl answers by calling `fail_start_if_asked` with its own `pre_args`
     field (as `&[&str]`); `fail_start_if_asked` becomes `pub(crate)`, its text and error stay
     (the worker test at about `worker.rs:3124` expects `"I/O error: the test asks the pool start
     to fail"`). `start_with_backend` calls `factory.fails_pool_start()?` under `#[cfg(test)]`,
     so the worker's tests that make a pool start fail keep working through T428. (A `pw-loupe`
     implementation of the trait, T429, is built without `pw-metadata`'s `cfg(test)` and does not
     see the method.) The module doc comment names the factory where it names ExifTool's start.
  5. **The two callers of `Job<T>`**, nothing else in their files: in `worker.rs` the closure
     given to `pool.submit` (about line 838) takes `tool: &mut dyn MetadataBackend`, and
     `Write::run` (about line 1022) takes `tool: &mut dyn MetadataBackend`; the reads in `handle`
     (about lines 1085–1210) call the trait's methods on `running.tool` (`use
     crate::backend::MetadataBackend;`). In `pw-loupe`'s `import_worker.rs` the closure given to
     `pool.submit` (about line 1076) takes `tool: &mut dyn MetadataBackend` (`use
     pw_metadata::MetadataBackend;`). The import's single process (`write_template`) is T429's.
     If `worker.rs`'s `use crate::{…, ExifTool, …}` (about line 100), or `write_pool.rs`'s
     `use crate::{ExifTool, Result, ToolVersion}` (about line 42; after points 1–4 it names
     `ExifTool` only in doc links and the `start_tool` wrapper, which can take the full path), is
     then used only in doc links and tests, the non-test build must not warn (clippy runs with
     `--all-targets`): move the name to where it is used (a full path in the doc links, or the
     tests' own `use`).
- **Tests to add** (`write_pool.rs`'s tests, with T426's `FakeFactory`):
  - a pool over a `FakeFactory` runs a job with the fake (the log has its call) and answers
    `Done`; with two jobs with different keys that both wait on one `Barrier(2)` (so two threads
    must hold a job at the same time; a thread starts its process only when it takes a job) the
    factory counts two starts;
  - a `FakeFactory` with version 13.00 answers `TooOld(Ok(13.00))` without running the job
    (nothing logged); with a start error, `StartFailed` with the error's text, and the thread's
    next job tries a new start (two starts counted);
  - a `FakeFactory` with `broken_after: Some(1)`: after its first job the instance is dropped,
    and the next job on that thread starts a new one (starts counted);
  - the existing pool tests over the fake ExifTool keep what they show. Their jobs call
    `tool.execute(&[file])` (the helper `command`, about line 463, and about lines 510 and 551),
    which is not on the trait: they call `tool.read_camera_data(Path::new(&file))` instead,
    which sends one command naming the file, so the fake's `SLOW_MARKER` and `EXIT_MARKER` work
    as before. The fake answers no JSON, so its error is ignored: `command` gives `Ok(name)`
    unless `tool.is_broken()` after the call, and then `Err(<the error's text>)`. Nothing else in
    these tests changes; this change of the tests is the task's, not a weakening (README rule
    5). The closures that only take `_tool: &mut ExifTool` (about lines 596–680) change their
    parameter type only;
  - a start error's text in the answer is `"I/O error: <text>"` (`lib.rs:88`); `TooOld(Ok(…))`
    holds `ToolVersion { major: 13, minor: 0 }`. The fake's log holds no `version` line, and
    `version` does not count toward `broken_after` (T426).
- **Not in this task:** the worker's own process and `MetadataWorker`'s start (T428); the import
  (T429); `main.rs` (T430).
- **Rules:** `docs/tasks/README.md`; no change in behaviour (the golden tests and every existing
  test pass with no expected file changed). The golden tests call the trait directly, not the
  pool; what shows the pool unchanged is its own tests and the worker's.
- **Done when:** `.\tools\check.ps1` is all OK, `git diff crates/pw-metadata/tests/golden/` is
  empty, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added; waits for T426 |
| 2026-12-03 | Blocked | Cold read: names and line numbers match; no other crate uses the pool's types. Fixed: the pool tests' `execute` calls (written before the cold read's answer, then confirmed); the test hook made exact (`fails_pool_start` returns `Result<()>`, `fail_start_if_asked` `pub(crate)`, text kept); `start_with_backend` is `pub`; `&mut *process.tool`; a possibly unused `ExifTool` import; T426's fake no longer counts `version`, so `broken_after: Some(1)` works |
| 2026-12-03 | Blocked | Chain review (in T425's log): `write_pool.rs`'s `ExifTool` import handled here, not in T428 (it would warn after this task); the two-starts test made certain with a `Barrier(2)`; the golden tests' limit as proof named |
| 2026-12-04 | Open | T426 Done; cold read and chain review are in the log above |
