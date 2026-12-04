# T427. ADR 0032 H1c: the write pool over the backend — Done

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
| 2026-12-04 | Ready for review | The pool starts each thread's backend through the shared factory on demand and gives jobs the backend trait. The ExifTool constructors and the test-only pool-start hook preserve their existing behavior. Adapted the worker and import callers and the existing fake ExifTool pool tests. All 17 pool tests passed, including the four added tests. The pooled worker and import tests passed. Ordinary `golden.rs` passed 11 tests in 1.76 s with one ignored, and no files under `tests/golden/` changed. The test inventory is for the reviewer under the Codex task rules. Ran outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Cargo reported incremental cache hard-link warnings, and Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 495852f01d486ef6408b264d1d6477dc616a55e9<br>Tested state: files c1503665a7003e8476c659691327ba4bb08f5b04d8d24e3e893027e97ab77393<br>End<br>Tested state: HEAD 495852f01d486ef6408b264d1d6477dc616a55e9<br>Tested state: files c1503665a7003e8476c659691327ba4bb08f5b04d8d24e3e893027e97ab77393<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Open | Review (reviewer, and one fresh review agent at the owner's yes): the pool, the worker and the import as written, no change in behaviour, the four new tests sound, `check.ps1` all OK (3421 passed, 123 ignored). Sent back for comments only. **Must change:** `worker.rs`'s module doc still links `ExifTool` by its bare name at about lines 14, 19, 26, 31 and 35 (`write_rating_safely`, `version`, `read_metadata`, `write_edits_safely`, `apply_template_file_safely`), which is no longer in scope outside the tests, so `cargo doc` gives broken intra-doc links (point 5): write them as lines 40 and 44 are, `[`ExifTool::…`](crate::ExifTool::…)`. **Also:** comment lines over 100 characters (`write_pool.rs` about lines 5, 11 and 200; `worker.rs` about lines 44 and 520) wrapped; `write_pool.rs` about line 200 as `[`exiftool_program`](crate::exiftool_program)`. Check with `cargo doc --workspace --no-deps` (no `broken_intra_doc_links` warning in `pw-metadata`) and a search for lines over 100 characters in the two files. No code or test changes |
| 2026-12-04 | Ready for review | Qualified the Rustdoc links and wrapped the comments in `worker.rs` and `write_pool.rs`. With the owner's approval, also qualified the existing `WritePlan` link in `edit.rs`. The follow-up changed documentation comments only. `cargo doc --workspace --no-deps` exited successfully with no broken intra-doc links in `pw-metadata`. Rustdoc still reports two redundant link targets in `write_pool.rs` and warnings elsewhere in the workspace. The line-length search found no lines over 100 characters in `worker.rs` or `write_pool.rs`. The golden files are unchanged. The ordinary check passed 3,421 tests with 123 ignored, outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Cargo reported incremental cache hard-link warnings, and Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 495852f01d486ef6408b264d1d6477dc616a55e9<br>Tested state: files 913fb7a56c1ec2777f93f2f62bfe6d750c596702725b93d47b3488a4d064b6ba<br>End<br>Tested state: HEAD 495852f01d486ef6408b264d1d6477dc616a55e9<br>Tested state: files 913fb7a56c1ec2777f93f2f62bfe6d750c596702725b93d47b3488a4d064b6ba<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Done | Second review: the nine `ExifTool` doc links in `worker.rs` have full paths, no line over 100 characters in the two files, `exiftool_program`'s link as before; comments only. `edit.rs`'s `WritePlan` link (broken before this task) qualified as well, outside the file list, on the owner's approval as the agent's row says. Rustdoc's two "redundant explicit link" notes in `write_pool.rs` and the workspace's other rustdoc warnings are not errors and `check.ps1` does not build docs: left. The independent review (first round) found no change in behaviour: `start_backend` is the old `start_tool` body, the panic path, shutdown and key order unchanged, the barrier test cannot hang; the failed-start and broken-instance tests go through `run_job`, the pool path of a failed start stays shown by `a_missing_program_answers_start_failed`. The reviewer's `.\tools\check.ps1`: all OK, 3421 passed, 123 ignored; no clippy warnings. Golden files unchanged. `docs/test-inventory.md` updated by the reviewer (Codex): `pw-metadata` unit row 627/4 and the total. Leftovers: none. No change log line. T428 set Open |
