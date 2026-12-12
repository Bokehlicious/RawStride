# T543. An imported image that changes during a catalog reading is left out of the catalog — Done

- **Why:** CI on `5414815` (2026-12-12, the release commit of 0.11.0) failed, and the release waits
  for a green run on `main`. Runs 49017677682 (`main`) and 49017678051
  (`feature/gui-workspace`); `gh run view <id> --log-failed`:
  - `…connected::search::locate::an_import_into_the_new_place_joins_the_catalog_after_the_move`
    (`main.rs`, T533) failed in both: `window.stored(.., "second.jpg")` was false after
    `window.finish()`.
  - `…locate::volume_move::an_import_to_the_new_disk_joins_the_index_after_the_move` (`main.rs`,
    T538) failed the same way in one of the two.
  - `catalog_shell::tests::seeing_drives_updates_a_known_volume_and_skips_shared_keys` failed in one
    of the two: "The catalog writer did not answer" (`poll_all` waits 200 × 5 ms = 1 s).

  All three passed in the local `check.ps1` runs of the same day. T533 and T538 had not been run by
  CI before. None of the three starts ExifTool (the window tests read through a fake).
- **The fault in the program (read in the code, not yet run):** an import that arrives while a
  reading holds the same file is merged into that reading and not queued again
  (`catalog_index.rs`, `enqueue_with_total`; an import already waiting is merged by
  `prune_imports`). When the reading's records are written (`CatalogIndex::poll`,
  `Batch::Records`), a file whose stamp no longer matches gets no `Upsert`, only
  `AddToLastImport` for a row that may not exist, and nothing reads it again. The image then stays
  out of the catalog until the next Update Catalog, without any message.
  - A real import writes the metadata template into the image or its sidecar after the file has its
    final name and before `Placed` (`import_worker.rs`, `finish_shot`), so a reading under way can
    hold the earlier state. It is not special to the catalog moves.
  - The two tests meet it when the reading that follows a move (`catalog_folder_moved` and
    `catalog_volume_moved` in `main.rs` call `start_catalog_index`) stamps `second.jpg` while
    `place_image`'s `std::fs::copy` is still writing it. That this is what happened on CI is
    probable, not shown.
- **What is required** (ADR 0030 K3f: an import into a catalog folder adds its images): an imported
  image ends up in the catalog and in Last Import, also when its file changes between a reading's
  stamp and the write.
- **Crates:** `rawstride`. **Files:**
  - `crates/rawstride/src/catalog_index.rs` (the fix and its tests)
  - `crates/rawstride/src/main.rs` (the two tests and their helpers)
  - `crates/rawstride/src/catalog_shell.rs` (the test helper `poll_all`)
  - `docs/test-inventory.md`
  - this task's own file (status and log)
- **Model:** Opus — concurrency between the catalog's disk thread, its writer and the window.
- **What:**
  1. **Reproduce first**, with a test that forces the order, not with luck. The window tests'
     `reads.blocked` alone is not enough: it holds a reading after the listing and the stamps, and
     a file that does not change is then stored correctly. An order that should fail: a
     `second.jpg` with other content is in the folder before the reading starts; block the reads;
     start the reading; wait until `reads.calls` rises; overwrite `second.jpg`; let the import
     place it (`import_shot_placed`, `import_ended`); unblock. If it cannot be made to fail, stop
     and report what was tried and what the code does instead.
  2. **Fix it in `catalog_index.rs`:** such an image is read again, and keeps its import number.
     It must not loop without end for a file that goes on changing or that disappears, and a
     stopped run, a forgotten root and a disk that is gone still drop it as today. A file that
     changed and is not an import keeps today's behaviour. A fix that needs a new rule for what the
     user sees or what the catalog stores is the owner's: stop and report.
  3. **The two tests in `main.rs`** keep what they assert: `second.jpg` is stored and is in Last
     Import. With point 2 they need no other change; change them only if they can still fail, and
     say why.
  4. **`poll_all`** waits up to 10 s in 5 ms steps (a deadline, as `until` in `main.rs`'s catalog
     index tests) instead of 1 s. It still panics with the same text when the writer never answers,
     and still asserts that no error comes back.
- **Tests to add:** the forced order of point 1, which fails without the fix: the image is stored
  and in Last Import. The same for an import that was already waiting when the reading listed the
  file (`prune_imports`), if the two paths differ. A file that disappears instead of changing ends
  the run without a row and without an error.
- **Not in this task:** other tests' waits; the two search tests in `known-limits.md`, "Tests that
  fail now and then"; anything of the release (`CHANGELOG.md`, versions, `ci.yml`).
- **Rules:**
  - No test is removed, ignored or made to assert less. No retry of a test.
  - No new dependency. No panic paths in non-test code (`AGENTS.md` §3).
- **Done when:** `.\tools\check.ps1` is all OK; the new tests fail without the fix (log how that was
  seen); the three tests of "Why" passed 20 runs in a row (`cargo test --workspace --` with their
  names as filters, from a script in the session's scratchpad folder; log the count); and
  `git status` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-12 | Blocked | Written after the failed CI runs of the 0.11.0 release commit. Open after the cold read |
| 2026-12-12 | Open | Cold read: found the path that loses the image (`catalog_index.rs`: merged into a running reading, then no `Upsert` for a changed stamp), a fault in the program that an import with a metadata template can meet; the reviewer checked `CatalogIndex::poll` and `finish_shot`. Rewritten from "program or test" to fixing that fault; `reads.blocked` alone does not reproduce it; the volume move uses `catalog_volume_moved` |
| 2026-12-12 | Ready for review | Before the fix, `cargo test --workspace -- rereads_ --test-threads=1` failed both forced-order tests at the assertion that `second.jpg` was stored. With the fix, both pass and verify Last Import membership. The removal and repeated-change tests also pass. All three CI regression tests passed 20 consecutive workspace runs with their names as filters, with no fixture skips. `poll_all` now waits up to 10 seconds. `check.ps1` passed every step (4,239 passed, 140 ignored, 0 failed). `Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD e16c0dcf300543e93c844d1c859b16a4abc94b27`<br>`Tested state: files fd8b04ac1571b48ed6621124fe6729a60c8c2c637eb3fe24d23bdc165eb35d90`<br>`Tested state at end:`<br>`Tested state: HEAD e16c0dcf300543e93c844d1c859b16a4abc94b27`<br>`Tested state: files fd8b04ac1571b48ed6621124fe6729a60c8c2c637eb3fe24d23bdc165eb35d90`<br>`Tested state: unchanged during the run` |
| 2026-12-12 | Done | Reviewed: the fix reads an import again, once, when it was folded into another reading whose stamp went stale; non-test code has no panic path; `main.rs` needed no change. The reviewer's `.\tools\check.ps1` with ExifTool 13.68: all OK, no clippy warnings; the 20-run loop is the agent's. Theoretical, not taken further: an image whose file changes again during the second reading, or changes during an import's own reading by another program, waits for the folder watch or the next Update Catalog. No hand check (the order cannot be forced by hand). No `CHANGELOG.md` line: the catalog is new in 0.11.0, whose Added line already says an import adds its images |
