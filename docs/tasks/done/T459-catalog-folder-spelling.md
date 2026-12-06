# T459. Catalog: a catalog folder stored with the disk's own spelling (ADR 0030 K2) — Done

- **Why:** ADR 0030 §5.2, the note of 2026-12-06 (owner, T457 review): Windows does not tell
  `Photos` from `photos`, but the catalog compares catalog folders exactly (`lies_under` and
  `nesting` in `catalog_volumes.rs`, the writer's `UNDER_ROOT` in `rawstride-catalog`). A folder
  typed as `photos\2024` beside a catalog folder `Photos` is taken as a separate folder, and the
  same images would be listed twice. A doubled `\` (`E:\Photos\\2024`) is stored as it is and
  gives a second spelling of one folder. The fix: `catalog_place` stores the spelling the disk
  gives each folder name, and `relative_path` reads a doubled `\` as one, so one folder always has
  one stored path. Comes between T457 and T458, so the Settings page (T458) adds folders this way
  from the start.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_volumes.rs`;
  - `docs/test-inventory.md`.
- **Model:** Opus — an unsafe Win32 call (FFI: `FindFirstFileW` and `FindClose`).
- **What:**
  1. **`relative_path`:** after the volume root is removed, empty components are dropped, so
     `E:\Foto\\2024` gives `Foto\2024` (`E:\\Foto` already gives `Foto` through today's
     `trim_matches`; only an inner doubled `\` is new). The refusal of `.` and `..` components
     stays as it is. The doc comment says so.
  2. **`catalog_place` (Windows):** after the existing directory check, the stored path is replaced
     by the disk's spelling, through a new private function
     `fn disk_spelling(root: &str, path: &str) -> Result<String, PlaceRefusal>` (`#[cfg(windows)]`,
     `root` the volume root `X:\` from `GetVolumePathNameW`, `path` from `relative_path`):
     - an empty `path` (the volume root) gives an empty string, with no call;
     - otherwise, for each component in order, `FindFirstFileW` on `\\?\` + the root (which
       already ends in `\`, so no second `\` is added after it) + the components found so far and
       this component, joined with one `\`, as NUL-terminated UTF-16. The `\\?\` prefix lets a
       path longer than `MAX_PATH` through, as `std::fs::metadata` does; it is safe here because
       the path is absolute, uses `\` only and has no empty, `.` or `..` component (point 1). The
       component is replaced by the returned `WIN32_FIND_DATAW.cFileName` up to its first NUL (the
       existing `volume_text` helper does this). Every handle that is not `INVALID_HANDLE_VALUE` is
       closed with `FindClose` before the next step, on success and on error;
     - `INVALID_HANDLE_VALUE` gives `PlaceRefusal::Unreadable` with `io::Error::last_os_error()`'s
       text (the folder disappeared between the checks);
     - a component holding `*` or `?` is refused with
       `PlaceRefusal::Unreadable("path holds a wildcard character".into())` before any call,
       since `FindFirstFileW` reads them as wildcards (Windows file names cannot hold them;
       `catalog_place` already refuses such a path at its `std::fs::metadata` check, so this guards
       `disk_spelling` itself);
     - the components are joined with `\`.
     A component given as a short 8.3 name becomes its long name; that is the same folder. Each
     `unsafe` block has a `// SAFETY:` comment as the existing ones. The `windows-sys` features
     already in `crates/rawstride/Cargo.toml` (`Win32_Foundation`, `Win32_Storage_FileSystem`)
     hold these items; `Cargo.toml` does not change.
  3. **Doc comments:** `lies_under` and `nesting` say that the comparison is exact because a stored
     path has the disk's spelling (ADR 0030, the note of 2026-12-06). Their code does not change.
- **Tests to add** (in `catalog_volumes.rs`'s test module; existing tests stay as they are):
  1. `relative_path` with doubled `\`: `E:\Foto\\2024` → `Foto\2024`; `E:\\Foto` → `Foto`;
     `e:/Foto//2024/` → `Foto\2024`; `E:\Foto\\..\x` still `None`.
  2. Windows: in a new folder under `std::env::temp_dir()` (removed at the end, also when an
     assertion fails: a test-local `struct TempDir(PathBuf)` whose `Drop` calls
     `fs::remove_dir_all`, as in `catalog_shell.rs`'s tests), make `Photos\Åland 2024`.
     `catalog_place` of `<folder>\photos\åLAND 2024`, of `<folder>\PHOTOS\\Åland 2024` and of the
     real spelling give three equal `CatalogPlace`s, whose `path` ends with `Photos\Åland 2024`.
     With `catalog_place` of `<folder>\Photos` as the existing catalog folder, `nesting` of the
     lower-case place (same key) is `Nesting::Inside` with that folder's path.
  3. Windows: `disk_spelling` called directly from the test module with the system drive's root
     (`X:\` from `SystemRoot`, skipped as in `catalog_place_reads_the_system_volume` when unset) and
     `Pho*os` is `Unreadable("path holds a wildcard character")`; with an empty path it is `Ok("")`.
- **Not in this task:** the writer's `UNDER_ROOT` and the catalog's schema (unchanged: the stored
  paths are now one spelling per folder); `lies_under`'s and `nesting`'s code; the Settings page
  (T458).
- **Rules:** `AGENTS.md` §3: no `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
  No `Cargo.toml` change. `docs/tasks/README.md` rules 1–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-06 | Blocked | Added at T457's review (owner, 2026-12-06: the disk's spelling, ADR 0030 §5.2 note) |
| 2026-12-06 | Open | Cold read: doable with the named files; the Win32 items exist under the enabled features. Changed: point 1 says only an inner doubled `\` is new; the lookup uses `\\?\` so long paths are not refused, with no second `\` after the root; the wildcard refusal's text given; test 3 calls `disk_spelling` directly, since `catalog_place` refuses `*` earlier; the temp-folder guard named; test 2's `nesting` checks `Inside` instead of a trivial `Same` |
| 2026-12-06 | Ready for review | Catalog folder paths use the disk's spelling on Windows and collapse repeated separators. Three new tests passed. `check.ps1` all OK (3599 passed, 135 ignored, 0 failed). `Mode: ordinary`; `PW_TESTDATA: set`; `Tested state: HEAD 7568c20920067e392b40b79d54b2a5e33470386b`; `Tested state: files d1f485de544b4d57b3008ee6ee2939fdcd48d64cfe8516526116e493d0d1a38d` (same at start and end); `Tested state: unchanged during the run`. |
| 2026-12-06 | Done | Reviewed against points 1–3 and tests 1–3: `relative_path` drops empty components; `disk_spelling` looks each name up through `\\?\`, closes every handle once and refuses wildcards first; the doc comments of `lies_under` and `nesting` name the rule. The reviewer's ordinary Windows check was all OK (3,599 passed, 135 ignored, 0 failed, no clippy code warnings; `PW_TESTDATA` set, tested files unchanged). Test inventory verified. No independent review needed (one crate, two files, no C++ shim). Noted: a typed name ending in a dot or a space is refused, since the `\\?\` lookup does not strip it; recorded in ADR 0030's note of 2026-12-06. No change-log line: the catalog cannot be turned on from the interface before T458. T458 set Open. |
