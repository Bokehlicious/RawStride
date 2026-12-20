# T630. Canon CR3 listed: viewer, import and sidecar — Done

- **Why:** ADR 0036 (owner, 2026-12-20), step CR1, task 2 of §5. T629 lets `rawstride-raw` read a
  CR3 file. This task adds `cr3` to the two lists that decide what RawStride shows, imports and
  rates, as T160 did for RAF:
  - `rawstride_raw::SUPPORTED_EXTENSIONS` (`crates/rawstride-raw/src/lib.rs`): the contact sheet
    and loupe (`is_listed`), the inspector (`exif_supported`), the import's scan, the thumbnail
    cache, deleting and the catalog all use it;
  - `SIDECAR_EXTENSIONS` (`crates/rawstride-metadata/src/lib.rs`): ratings, labels, IPTC, a
    corrected capture time and a rotation go to an XMP sidecar next to the CR3, and the CR3 itself
    is never written (ADR 0036 CR-Q2).
- **Crates:** `rawstride-raw`, `rawstride-metadata` (and tests in `rawstride-ingest`,
  `rawstride`). **Files:** `crates/rawstride-raw/src/lib.rs`,
  `crates/rawstride-metadata/src/lib.rs`, `crates/rawstride-metadata/tests/sidecar.rs`,
  `crates/rawstride-ingest/tests/ingest.rs`, `crates/rawstride/src/lib.rs`,
  `crates/rawstride/src/inspector.rs`, `crates/rawstride/src/deletes.rs`, `docs/test-inventory.md`.
- **What the user notices:** CR3 files appear in the folder, the import and the catalog like the
  other RAW files, with thumbnails, the camera's image in the preview and the camera fields in the
  info panel; a rating or label set on a CR3 lands in `<name>.xmp` beside it.
- **What:**
  1. Add `"cr3"` to `SUPPORTED_EXTENSIONS` and to `SIDECAR_EXTENSIONS`, after `"raf"`.
  2. Nothing else changes. The camera's own XMP inside a CR3 (with its `xmp:Rating`) is read only
     as the existing rule for a RAW file's camera XMP says (ADR 0007 §6.3); the rating comes from
     the sidecar only (ADR 0036 CR-Q3). If a test or a match elsewhere fails because of the new
     extension, stop and report it; do not change that file.
- **Tests to add:**
  - `rawstride` `lib.rs`: a new small test next to `raf_files_are_listed`: `is_listed` is true for
    `a.CR3` and `a.cr3`.
  - `rawstride` `inspector.rs`: `a.CR3` added to the first name list of the test that checks
    "Every listed kind is read".
  - `rawstride-metadata` `tests/sidecar.rs`, in `which_file_holds_the_rating`: `supports_sidecar`
    is true for `a.CR3`, and `sidecar_path` of `x/246A3164.CR3` is `x/246A3164.xmp`.
  - `rawstride-metadata` `tests/sidecar.rs`, a new real-file test (ignored, `PW_TESTDATA`, Windows
    as the other ExifTool tests there): a copy of `246A3164.CR3` in the test's own temporary
    folder, without a sidecar. `read_ratings` gives it no rating. A rating of 3 and a label written through `write_rating_safely` create
    `246A3164.xmp` beside it; `read_ratings` then gives 3 and the label; the CR3 copy's bytes are
    unchanged (compared whole) and no other file appears in the folder.
  - `rawstride-ingest` `tests/ingest.rs`: a new test with its own card, as
    `raf_files_are_scanned_and_planned`: `DCIM/100CANON/246A0001.CR3` with bytes made in the test
    is scanned as one shot and planned for copying.
  - `rawstride` `deletes.rs`: a new test as `a_marked_raw_and_its_jpg_are_one_image_counted_once`
    with `IMG_001.CR3`, its JPG and its `.xmp`: one image, the CR3, three files.
  - With `PW_TESTDATA` set, the existing ignored tests that pick files by these lists (for example
    in `rawstride-thumbcache` and `rawstride-metadata`'s `tests/read.rs`) now also read the three
    CR3 files; they must pass. A failure there is stopped and reported, not fixed.
- **Not in this task:** RAW mode and the LibRaw and view-core tests on CR3 files, and All Camera
  Data on CR3 (the next task); the camera's rating (CR-Q3); `known-limits.md`, `CHANGELOG.md` and
  the README (the reviewer, when CR1 is done).
- **What must never happen to the user's files:** a CR3 file is never written, renamed or deleted
  by a rating, label, IPTC, capture-time or rotation write; only its sidecar is. Tests work only
  on their own temporary copies.
- **Rules:** `docs/tasks/README.md`; `AGENTS.md` §3 and §5. No new dependencies.
- **Done when:** `.\tools\check.ps1` is all OK, the new ignored test passes with `PW_TESTDATA`
  set (`.\tools\check.ps1 -Ignored`, before the last plain run), and `git diff --stat` shows only
  the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-20 | Open | Added (ADR 0036 §5, task 2), after T629 Done. Names read in the code by the reviewer: `is_listed`, `raf_files_are_listed`, `exif_supported`, `which_file_holds_the_rating`, `read_ratings`, `write_rating_safely`, `raf_files_are_scanned_and_planned` |
| 2026-12-20 | Blocked | Cold read: a CR3 rated in the camera (a non-zero `xmp:Rating` in its XMP box) fills the rating in `read_metadata` (`reconcile.rs` 245–251, only 0 skipped at 331), while the contact sheet reads the sidecar only; giving the same stars in RawStride is then `Unchanged` and no sidecar is written (`edit.rs` 737–741, 1166–1170), so the rating is lost at the next reload. Contradicts CR-Q3; asked the owner. Also: a delete test added (ADR 0036 §5 names delete); the `read_ratings` sentence no longer claims to test the camera XMP; the existing ignored tests that now read CR3 named |
| 2026-12-20 | Open | Owner, 2026-12-20: showing the camera's stars goes to `backlog.md`; the fault is recorded in `known-limits.md` ("Metadata", "Stars set in the camera") and in ADR 0036 CR-Q3. The fault is not caused by this task (Sony already has it), so the task goes on unchanged |
| 2026-12-20 | Ready for review | Added CR3 to both lists and tested listing, inspection, import, delete grouping and sidecar storage. The real-file test read back three stars and Red with unchanged CR3 bytes and only the new XMP beside the copy. Both checks OK. Ignored run 130 passed, ordinary run 4899 passed and 159 ignored. `Mode: ignored`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD b4b4053dc57f43d895bf18d8a85fe1416b7b4eb0`<br>`Tested state: files eb7e846594e65cf21872f8f8a68e7aa6217890c61371b5dc399ddab68a0f29f0`<br>`Tested state at end:`<br>`Tested state: HEAD b4b4053dc57f43d895bf18d8a85fe1416b7b4eb0`<br>`Tested state: files eb7e846594e65cf21872f8f8a68e7aa6217890c61371b5dc399ddab68a0f29f0`<br>`Tested state: unchanged during the run`<br>`Mode: ordinary`<br>`PW_TESTDATA: set`<br>`Tested state at start:`<br>`Tested state: HEAD b4b4053dc57f43d895bf18d8a85fe1416b7b4eb0`<br>`Tested state: files eb7e846594e65cf21872f8f8a68e7aa6217890c61371b5dc399ddab68a0f29f0`<br>`Tested state at end:`<br>`Tested state: HEAD b4b4053dc57f43d895bf18d8a85fe1416b7b4eb0`<br>`Tested state: files eb7e846594e65cf21872f8f8a68e7aa6217890c61371b5dc399ddab68a0f29f0`<br>`Tested state: unchanged during the run` |
| 2026-12-20 | Done | Reviewed: no bugs; the diff matches the task (only the listed files; in `docs/tasks/` only the status and the log row). Extra code review (four crates, `reviewing.md` §8.3; owner's yes): `/code-review` found nothing. Same tested state as the agent's ignored run (HEAD b4b4053d, files eb7e8465…), so only the new ignored test was run, by name: `cr3_rating_and_label_are_written_only_to_the_sidecar` passed with `PW_TESTDATA`. The reviewer's plain `.\tools\check.ps1` all OK (4899 passed, 159 ignored, 0 failed), clippy without warnings. Change log: a Canon CR3 line under Added, "Camera files". No leftovers; CR-Q8 (burst files) in `known-limits.md` and the README's camera line wait for the end of CR1 (ADR 0036 CR-Q1, CR-Q8) |
