# T506. Catalog: a file whose content is not an image could not be read — Done

- **Why:** at K6c's hand check (2026-12-10) a text file named `trasig.jpg` in a catalog folder was
  stored as a readable JPEG without values, so Could Not Be Read stayed empty. ExifTool reports no
  error for it: it reads the content as `TXT`, MIME type `text/plain`. Today an image is
  unreadable only when ExifTool reports `ExifTool:Error` for it (`read_metadata_objects_many`,
  `read.rs` near `:200`) or reads nothing. The owner decided that a file whose content ExifTool
  does not take for an image could not be read as well (ADR 0030 K-Q73, owner, 2026-12-10).
  ExifTool's MIME type for every real RAW, DNG, JPEG and TIFF test file starts with `image/`
  (`image/x-sony-arw`, `image/x-canon-cr3`, `image/x-adobe-dng`, `image/jpeg`, …). The RAW
  fixture of `tests/catalog_values.rs`, `golden/bare.NEF`, is not one: it is 21 bytes of text,
  which ExifTool reads as `TXT`, `text/plain`, so it must change (point 4).
- **Crates:** `rawstride-metadata`. **Files:** `crates/rawstride-metadata/src/read.rs`,
  `crates/rawstride-metadata/tests/catalog_values.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the cold read found a contradiction with the test fixtures (§6 of
  `reviewing.md`); one crate, the read only, not the safe write.
- **What:**
  1. **The MIME type asked for (`read.rs`).** `read_metadata_objects_many` (near `:200`) asks
     ExifTool for `-MIMEType` besides `-Error` (`read_metadata_batch(images, &["-Error",
     "-MIMEType"])`).
  2. **A file that is not an image is an error.** In the same closure as the `ExifTool:Error`
     check, the image's own object (`file`, not the sidecar: a sidecar's MIME type is not an
     image's) whose `File:MIMEType` is present and does not start with `image/` gives
     `Err(Error::ExifTool(format!("{}: not an image ({mime})", image.display())))`. A missing
     `File:MIMEType` is not an error. `ExifTool:Error` is checked first, as today.
  3. Nothing else changes: `read_metadata_many` and the single reads do not get the check, and the
     catalog's index (`catalog_index.rs`) already stores an `Err` as unreadable.
  4. **The RAW fixture (`tests/catalog_values.rs`, changed by this task, owner's decision ADR 0030
     K-Q73).** `const RAW` (`:16`) becomes `include_bytes!("golden/empty.jpg")`, with a comment:
     a small real image without metadata, kept under its RAW name (`.NEF`, `.ARW`) so the read
     treats it as a RAW with a sidecar, while ExifTool reads its content as an image
     (`image/jpeg`); `golden/bare.NEF` is text and is now unreadable. Checked by the reviewer:
     ExifTool 13.64 gives a copy of `empty.jpg` named `.NEF` `File:MIMEType` `image/jpeg`. No
     assertion of the RAW tests changes. If one of them then fails for another reason (for
     example a write into the RAW file itself), stop and explain. `golden/` and
     `examples/make_golden.rs` are not changed.
- **Tests to add (`tests/catalog_values.rs`, as `empty_jpeg_fails_only_its_catalog_entry` near
  `:305`):**
  - a text file named `text.jpg` beside a good JPEG: `read_catalog_values` gives an
    `Err(Error::ExifTool(reason))` for the text file, its reason containing `not an image`, and
    the good JPEG's values (its rating) as before;
  - a text file named `text.ARW` beside a good RAW fixture (point 4's `RAW`), the same;
  - `golden/bare.NEF`'s bytes under a `.NEF` name give `Err`, reason containing `not an image`;
  - a RAW with its XMP sidecar (point 4's `RAW` and `SIDECAR`) is still read with the sidecar's
    rating, so a sidecar's MIME type does not make the RAW unreadable.
- **Not in this task:** the shell's texts (Could Not Be Read's tab and mark are unchanged); files
  the catalog stored before this task (they are read again when their stamp changes or at Catalog
  ▸ Read Every Image Again…; Update Catalog alone does not read an unchanged file again).
- **Rules:** `AGENTS.md`; `docs/tasks/README.md` rules 1–14. No new dependency. These tests need
  ExifTool, as the file's other tests do.
- **Done when:** `.\tools\check.ps1` is all OK, and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-10 | Open | Added from K6c's hand check (owner, 2026-12-10, option A: a file whose content ExifTool does not take for an image could not be read; ADR 0030 K-Q73) |
| 2026-12-10 | Open | Cold read: the RAW fixture `golden/bare.NEF` is text (`text/plain`), so the new rule would make the RAW tests' files unreadable; point 4 replaces it with `empty.jpg`'s bytes under the RAW name (checked with ExifTool: `image/jpeg`), one more test for `bare.NEF`. `File:MIMEType` is the key (`-G1`); only `catalog_values.rs` calls `read_metadata_objects_many`. Moved to Opus (a contradiction found) |
| 2026-12-10 | Ready for review | `read.rs`: `-MIMEType` asked for, the image's own non-`image/` MIME type is an `Err` after `ExifTool:Error`; `RAW` is `empty.jpg`'s bytes; four tests added (`catalog_values.rs` 9 → 13, all pass). `check.ps1`: Mode ordinary, PW_TESTDATA set, Tested state HEAD 9643e24, files 3f50bba5…, unchanged during the run; all steps OK except `cargo test --workspace` (3988 passed, 4 failed, 138 ignored): the failures are in the owner's uncommitted T504 work in `main.rs` and timing under a second concurrent `check.ps1` run; three pass on a rerun, `distinct_months_get_distinct_tabs_and_reopening_puts_back_the_month_row` (being edited) still fails |
| 2026-12-10 | Done | Review: the check sits in `read_metadata_objects_many` only, on the image's own object, after `ExifTool:Error`; a missing MIME type passes; every extension the viewer lists (`SUPPORTED_EXTENSIONS`) has an `image/` MIME type in ExifTool, so no real image becomes unreadable. The four tests as the task lists them; no RAW test's assertion changed. Reviewer's `check.ps1` on the three tasks' joint tree: all OK, 3976 passed, 0 failed, 138 ignored, no clippy warnings; `Tested state: files f480c3fd…, unchanged during the run`. The earlier failures in the log were T504's test while it was being edited. Nothing left |
