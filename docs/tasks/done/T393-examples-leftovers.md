# T393. Three leftovers in the measuring examples — Done

- **Why:** three small faults found in reviews on 2026-11-22 (T272, T273, T275), kept in
  `backlog.md` until the owner's backlog decision of 2026-12-01 made them one task. The examples
  are measuring programs run by hand (`cargo run --release --example …`); the app does not use
  them.
- **What the reviewer checked (2026-12-01, a code read):**
  - `crates/pw-metadata/examples/digest_and_restart.rs`: the module comment (lines 1–18) says in
    the present tense that "the safe write runs a second call `-IPTCDigest=new …`" and describes
    the TIFF restart as if the safe write still made it. Since T272 (ADR 0007 §9.7, Q21 and Q22)
    the safe write makes one call and no restart (`crates/pw-metadata/src/safe_write.rs`, module
    comment lines 19–26); the example still measures whether the two old reasons hold.
  - The work folder: `crates/pw-imagecheck/examples/check_timing.rs` (`run`, about line 166),
    `dng_damage.rs` (`run`, about line 761), `write_timing.rs` (about line 165) and
    `crates/pw-metadata/examples/digest_and_restart.rs` (about line 207) all call
    `fs::create_dir_all(&work)` and only then `refuse_source_folders(&work, …)`, which needs the
    folder to exist (`fs::canonicalize(work)`). A refused folder is therefore left behind, empty,
    among the sources. Each example has its own copy of `refuse_source_folders` (`check_timing.rs`
    about line 242, `dng_damage.rs` about 872, `write_timing.rs` about 228,
    `digest_and_restart.rs` about 266); `check_timing.rs` and `write_timing.rs` compare the folder
    for equality, `dng_damage.rs` and `digest_and_restart.rs` with `starts_with` (a folder inside
    a source folder). `refuse_used_folder` runs inside the `Some` branch in three of them and after
    the `match` in `dng_damage.rs`.
  - `crates/pw-imagecheck/examples/write_timing.rs`: `struct Timed` (about line 80) implements
    `ImageCheck` (`pw_metadata::safe_write`) with `release`, `release_for_move` and `check_copy`
    but not `check_copy_with`, so the trait's default is used. `RawImageCheck::check_copy_with`
    (`crates/pw-imagecheck/src/lib.rs`, about line 121) leaves LibRaw out for a DNG whose
    original has an image data hash (ADR 0007 §9.7 point 4); `RawImageCheck::check_copy` always
    runs it. `crates/pw-imagecheck/tests/real_files.rs` (about line 346) shows the forwarding
    `check_copy_with` of its own `Timed`.
- **Crates:** `pw-imagecheck`, `pw-metadata` (examples only). **Files:**
  `crates/pw-imagecheck/examples/check_timing.rs`, `crates/pw-imagecheck/examples/dng_damage.rs`,
  `crates/pw-imagecheck/examples/write_timing.rs`,
  `crates/pw-metadata/examples/digest_and_restart.rs`, and this task's own file (status and log).
- **Model:** Opus — two crates (README's Model rule), though each change is small and named.
- **What:**
  1. **`digest_and_restart.rs`'s module comment (lines 1–18 only):** say that both steps were the
     safe write's with ExifTool 13.59 (T92) and that since T272 (ADR 0007 §9.7, Q21 and Q22) the
     safe write makes one call and no restart; the example checks whether the two old reasons
     still hold with the ExifTool in use. The present-tense phrases there ("the way the safe write
     writes it", "the way the safe write does") become past ("as the safe write wrote it with
     13.59"). What the example does and how it is run stay as described. The code's other comments
     and its printed labels ("the safe write's digest pass" and similar) stay as they are.
  2. **The work folder checked before it is made**, in all four examples: `refuse_source_folders`
     works on a folder that need not exist yet:
     - it takes the nearest existing ancestor of the work folder (`Path::ancestors`; an empty
       ancestor, as for a relative `--work newdir`, counts as `.`, as the source-folder code
       already does), canonicalizes it, and appends the rest of the path component by component
       (`Path::components`, `push` each), not as one joined string;
     - a missing part that holds `..` is refused with an error that names the folder ("choose a
       folder without `..`"), so `starts_with` cannot be fooled;
     - when no ancestor exists (for example a missing drive) it returns the error
       "The work folder {} cannot be found: {e}" as today, with the last canonicalize error;
     - it compares as today: each example keeps its own comparison (equality or `starts_with`)
       and its error text.

     `run` calls it before `fs::create_dir_all(&work)`, for a `--work` folder and for the default
     folder under the system's temporary folder alike. No `unwrap` or `expect` (rule 4). Nothing
     else in `run` changes; `refuse_used_folder` stays where it is in each example.
  3. **`write_timing.rs`'s `Timed`:** add `check_copy_with`, forwarding to
     `self.check.check_copy_with(original, copy, kind, hash)` and adding its time to `time` in the
     same way as `check_copy`. Import `DataHash` from `pw_metadata::safe_write`. The safe write
     calls only `check_copy_with` (`safe_write.rs`, about line 435), so the example then times the
     check as the app runs it (LibRaw left out for a DNG whose original has an image data hash).
     Update `Timed`'s doc comment (line 78) and the module comment's line 3 ("the image check
     (`RawImageCheck::check_copy`) alone") to say so. The printed labels (`check_copy`,
     `write_safely without check_copy`) stay.
- **Tests to add:** none; the examples have no tests and are not run by `check.ps1`, which builds
  them (`cargo clippy --workspace --all-targets`). The report says whether one example was run by
  hand with a `--work` folder inside a source folder (refused, and no folder left behind); not
  required.
- **Not in this task:** a shared helper for the four copies of `refuse_source_folders`; any other
  change to the examples; the safe write itself.
- **Rules:** `docs/tasks/README.md` rules 1–13; no `Cargo.toml` change.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-01 | Blocked | Added by the reviewer from the owner's backlog decision (2026-12-01: the three review leftovers of `examples/` as one task). The work-folder fault is in four examples, not only the two the backlog named, so all four are listed. Waits for its cold read |
| 2026-12-01 | Open | Cold read: doable with the four named files, `DataHash` reachable, Opus consistent. Fixed: `digest_and_restart.rs` also uses `starts_with`; `safe_write.rs`'s comment lines 19–26; point 1 limited to lines 1–18 with the present-tense phrases made past, other comments and labels kept; point 2's relative path (empty ancestor as `.`), the rest appended by component, `..` in the missing part refused, no ancestor an error; point 3's untrue comments named (line 3, line 78), the labels kept |
| 2026-12-01 | Ready for review | Points 1–3 done in the four named files. The path is worked out by a private `planned_path` in each example, called by its `refuse_source_folders`, which `run` now calls before `create_dir_all`. One addition to point 2: an empty `--work ""` counts as no folder and stays the error it was (only the empty last ancestor of a non-empty path is `.`), since the files would otherwise be written in the current folder. Run by hand (debug examples built by the check, a dummy source file): `dng_damage` and `digest_and_restart` refuse a new folder inside the source folder (absolute, relative, through `missing\..`) and leave no folder behind; all four refuse an existing source folder, a missing drive and an empty path, and accept a new relative folder. Not seen in use: the `..` refusal (Windows resolves `missing\..` before the folder is looked up) and `check_copy_with` on a real DNG. Not changed, as the task says: `check_timing` and `write_timing` compare for equality, so they accept a new folder inside a source folder. No tests added (none asked). `check.ps1`: Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 4971809a153adf9d4416841c88703130e7e4fac9, files 4d195a2e68815aa5cccd34b5eef94e773ff209c657da06c8e52e84bd0f043a85, unchanged during the run. Summary: cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK. No ignored run (the task needs none) |
| 2026-12-01 | Done | Reviewed: the diff against points 1–3; no findings. Independent review by a fresh agent (two crates; the owner's yes, 2026-12-01), which read the code and ran nothing: the four `planned_path` are identical, no must-fix findings. Left, in `known-limits.md` under "The measuring examples": an ancestor that exists but cannot be canonicalized, a source path with `..` through the missing folder (Unix), a part that reads as a drive, a new folder inside a source folder in the two equality examples, and the comments "as the app runs it" in `check_timing.rs` and `dng_damage.rs` (untrue since T275). Not acted on: the colon that ends the module comment's first paragraph in `digest_and_restart.rs` (wording), and the other error text of a drive-relative path on a missing drive. Not seen in use: the `..` refusal and `check_copy_with` on a real DNG. `check.ps1` by the reviewer: Mode: ordinary; PW_TESTDATA: set; the same `HEAD` and `files` as above, unchanged during the run; all OK (3282 passed, 0 failed, 122 ignored); no code warnings (only the failed hard links). No ignored run (none added). No CHANGELOG line and no hand check (the app is unchanged) |
