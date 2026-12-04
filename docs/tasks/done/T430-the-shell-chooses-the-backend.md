# T430. ADR 0032 H1f: the shell chooses the backend in one place — Done

- **Why:** after T428 and T429 the metadata worker and the import each take a `BackendFactory`.
  `main.rs` starts both with their default (`MetadataWorker::start`,
  `ImportWorker::start_with_processes`), so the backend would be chosen in two places. This task
  makes `main.rs` choose it once and give the same factory to both, the place where Q-E11's way
  back between two backends will later go. It also fixes a stale doc comment H0 found
  (`known-limits.md`, "ExifTool leftovers", item (3)). The behaviour does not change. Last of the
  chain T425 → … → T430; the owner's hand check of H1 follows (Q-E22).
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`.
- **Model:** Sonnet — one file, the lines named, no design choice left.
- **What** (line numbers as of 2026-12-03, a guide only):
  1. In the start (about lines 17700–17716): before the metadata worker,
     `let metadata_backend: std::sync::Arc<dyn BackendFactory> =
     std::sync::Arc::new(ExifToolFactory::shipped());` (the name `backend` is taken: the
     `NativeBackend` of the view core and the histogram reader, about line 17680; the file writes
     `std::sync::Arc` out, it has no `use` of it) with the comment "The metadata backend, chosen
     once for the metadata worker and the import (ADR 0032 Q-E2, Q-E11); today ExifTool"; then
     `MetadataWorker::start_with_backend(std::sync::Arc::clone(&metadata_backend), setup)` in
     place of `MetadataWorker::start(setup)`, and `ImportWorker::start_with_backend(
     metadata_backend, journal, …, WRITE_PROCESSES)` in place of
     `ImportWorker::start_with_processes(journal, …, WRITE_PROCESSES)`, the other arguments as
     they are. `BackendFactory` and `ExifToolFactory` are added to the `use pw_metadata::{…}`
     list (about line 184).
  2. The doc comment at `disk_listing_held` (about lines 14988–14989, the phrase split across
     two lines; re-wrap them): "its template written with ExifTool's `-overwrite_original`"
     becomes "its template written by the safe write (a
     temporary copy that then replaces the file)".
  3. Nothing else: the template thread (`TemplateIo::start`), `check_exiftool` and the "ExifTool
     is missing / too old" window stay as they are (Q-E21).
- **Tests to add:** none: nothing a test can see changes (`docs/tasks/README.md` rule 5 asks for
  a test of a behaviour change). The owner's hand check below covers the start.
- **Hand check of H1 (the owner, after this task's Done; ADR 0032 Q-E22),** on copies in a new
  folder opened with Open Folder, the release build:
  1. a rating and a colour label on a RAW and on a JPEG: shown, and kept after F5;
  2. a rotation of a RAW and of a JPEG: shown, and kept after F5;
  3. an edit in the metadata window (a title and a keyword) on a JPEG and on a RAW: kept after
     the image is opened again;
  4. a capture-time correction on one image: the new time shown;
  5. an import with a template (a filled field and a keyword) from a folder of three images:
     all three have the template's values;
  6. the reviewer runs `latency.ps1` once (as at T424) and gives the result.
- **At the Done (the reviewer):** item (3) of "ExifTool leftovers" leaves `known-limits.md`; the
  Done row says that ADR 0001, ADR 0002 §2.5 and ADR 0007 §9 need no change for H1 (Q-E14); the
  plan's order 10a says "awaiting the owner's hand check". At the hand check: ADR 0032's H1 and
  the plan row say done.
- **Rules:** `docs/tasks/README.md`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only `main.rs`.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added; waits for T429 |
| 2026-12-03 | Blocked | Cold read: doable with `main.rs` only; fixed: the name `backend` is taken (`NativeBackend`), so `metadata_backend`; `std::sync::Arc` written out as the file does; the `pw_metadata` `use` list named; the doc comment's two lines named. Line numbers and quoted code matched |
| 2026-12-03 | Blocked | Chain review (in T425's log): the reviewer's steps at the Done named (known-limits item (3), Q-E14, the plan row) |
| 2026-12-04 | Open | T429 Done; cold read and chain review are in the log above |
| 2026-12-04 | Ready for review | The shell now creates one ExifTool factory for the metadata worker and import. Updated the disk-listing comment to describe the safe write. The H1 hand check and latency measurement follow Done as specified. Ran outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Clippy emitted no lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD 9ae2c5e17a548dd34508b66e854a809e106864ec<br>Tested state: files 108fed1df185c6db4648ef63fa72a81413ba723ba3a788d46eea875256caa67c<br>End<br>Tested state: HEAD 9ae2c5e17a548dd34508b66e854a809e106864ec<br>Tested state: files 108fed1df185c6db4648ef63fa72a81413ba723ba3a788d46eea875256caa67c<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-04 | Done | Review (reviewer): points 1–3 as written; no change in behaviour (`MetadataWorker::start` and `ImportWorker::start_with_processes` each started `ExifToolFactory::shipped()`, now one is made and shared; the template thread, `check_exiftool` and its window untouched). Reviewer re-wrapped the doc comment at `disk_listing_held` (a short line was left mid-sentence; comment only). No tests added (rule 5: no behaviour change); `docs/test-inventory.md` unchanged. Reviewer's `.\tools\check.ps1` after the re-wrap: Mode ordinary, PW_TESTDATA set, HEAD 9ae2c5e, files 3710a88e…, unchanged during the run; fmt, personal data, audit, test, clippy all OK; no clippy warnings. Leftovers: `known-limits.md` "ExifTool leftovers" item (3) removed; ADR 0001, ADR 0002 §2.5 and ADR 0007 §9 need no change for H1 (Q-E14: H1 changes no behaviour and no document text); the plan's order 10a says "awaiting the owner's hand check". No `CHANGELOG.md` line (nothing a user sees changes). The owner's hand check of H1 (points 1–5 above) and `latency.ps1` (point 6) follow |
| 2026-12-04 | Done | **The owner's hand check of H1: points 1–5 passed, approved by the owner.** Point 6 (`latency.ps1`, run by the reviewer, release build at ff7e551, `s6/a1` from `TN005960.ARW`, RIGHT 13 × 2500 ms; `pm-study/results/run-log-h1.txt`): median 5.7 ms (T424: 5.9 ms), min 5.3, max 11.5; every step seen (one change each). Passed. ADR 0032 §4 and the plan's order 10a say H1 done |
