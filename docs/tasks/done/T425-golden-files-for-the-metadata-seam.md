# T425. ADR 0032 H1a: golden files for the metadata seam — Done

- **Why:** ADR 0032 replaces ExifTool step by step behind one seam (H1–H9). Before the seam is
  made, a set of golden files and their expected answers must show what RawStride gets from
  today's ExifTool code, so that every later step (the seam itself in T426–T430, the Rust code of
  H2–H8) is checked against the same bytes and the same answers (ADR 0032 §3 point 1, Q-E3,
  Q-E16–Q-E19). No product code changes. First of the chain T425 → T426 → T427 → T428 → T429 →
  T430 (ADR 0032 H1a–H1f, `plans/adr-0018-0025-steps.md` order 10a).
- **Crates:** `pw-metadata` (tests and an example only). **Files:**
  `crates/pw-metadata/examples/make_golden.rs` (new), `crates/pw-metadata/tests/golden.rs` (new),
  `crates/pw-metadata/tests/golden/` (new: the golden files, `expected/`, and a `.gitattributes`
  of its own with `* -text`, since the repository's normalises line endings of every file it
  does not name, `.NEF` and `.xmp` among them; not `* binary`, which would hide every change to
  `expected/*.txt` from `git diff`), `docs/TESTING.md` (§9, one paragraph),
  `docs/test-inventory.md`.
- **Model:** Opus — the expected answers' form and what is left out of a listing are choices
  made in the task, and the safe write's answers are what is recorded.
- **Read first:** `docs/adr/0032-replacing-exiftool.md` §5 (Q-E2, Q-E3) and §5.1;
  `crates/pw-metadata/tests/edit.rs` and `tests/edits.rs` (their `SMALL` JPEG, `FAKE_RAW`,
  `exiftool()` and `temp_dir` helpers; `tiny_tiff` is in `tests/edit.rs` and
  `tests/safe_write.rs`, and how they build `Edit`, `EditOptions`,
  `NoImageCheck` and `Journal`); `tests/capture_time.rs` (a `CaptureTimeChange`);
  `tests/template.rs` (a `TemplateFile`); `tests/focus_point.rs` (the Sony files of
  `PW_TESTDATA`).
- **What:**
  1. **The example `make_golden.rs`** (run by hand: `cargo run -p pw-metadata --example
     make_golden -- <folder>`, normally `crates/pw-metadata/tests/golden`; usage in its doc
     comment). It finds ExifTool as the tests do (`PW_EXIFTOOL_PL` through `perl`, else
     `ExifTool::start()`), refuses to overwrite an existing file unless `--force` is given, and
     makes these files, each from bytes made in the example (the `SMALL` JPEG, the 2×2 `tiny_tiff`
     and `FAKE_RAW` copied from the tests) and then written with ExifTool:
     - `empty.jpg`: the JPEG with no metadata at all;
     - `full.jpg`, `full.tif`, `full.dng`: one and the same set of values in XMP, IIM and Exif
       where each belongs: rating 3, label `Red`, `dc:title` with `x-default` and a second
       language (`sv`), `dc:description`, `dc:subject` with three keywords (one with å, ä and ö)
       and the same in IIM Keywords, `lr:hierarchicalSubject` `Places|Sweden|Stockholm`, City in
       XMP and IIM, Headline, `dc:creator` `Example Photographer`, a copyright notice in XMP, IIM
       and Exif, `DateTimeOriginal` `2026:05:17 10:20:30` with `OffsetTimeOriginal` `+02:00`,
       IFD0 Orientation 6, a PLUS code (`plus:ModelReleaseStatus`) and an
       `Iptc4xmpExt:DigitalSourceType` URI (both are URI values in the property table). The
       DigitalSourceType is written as the whole URI with `#`. The model release status is
       written as its code, `-XMP-plus:ModelReleaseStatus#=MR-NON`, as `src/write_plan.rs`
       does: ExifTool adds the vocabulary prefix itself, and a whole URI ends up with the prefix
       twice. Check the stored value in the file's bytes. The
       hierarchical subject is not a property of the table and is not flat, so it is kept as it
       is by the writes (`XmpPresent::flat_hierarchical_subject`): that is what it shows.
       **The DNG** is the TIFF with `DNGVersion` (tag 50706, BYTE ×4, `1 4 0 0`) and
       `UniqueCameraModel` (tag 50708, ASCII at an offset) added to IFD0, which needs the TIFF's
       layout made anew (the eight-entry IFD ends at byte 110, BitsPerSample's values and the
       strip follow; ten entries move them, and the entries stay sorted by tag): ExifTool must give
       its `File:FileType` as `DNG` and RawStride's safe write must accept it (check with one
       `write_rating_safely` on a copy). If it does not, stop and report: the DNG is then covered
       only by `PW_TESTDATA`;
     - `raw.ARW` (the `FAKE_RAW` bytes) with `raw.xmp`: rating, label, title, the keywords, an XMP
       capture time and `tiff:Orientation` 6 in the sidecar;
     - `bare.NEF` (the `FAKE_RAW` bytes) with no sidecar.

     No real name, e-mail address, place of the owner's or user folder in any value (`AGENTS.md`
     §2; `example.com` if an address is needed). Each real image file (`empty.jpg`, the three
     `full.*` and `raw.xmp`) is checked with ExifTool's `-validate -warning -a` after it is made:
     no warning (as the safe write requires); the stand-in RAWs are not images and are not
     checked. The example prints
     each file's size; all together are under 100 kB (Q-E16). The files it made are committed;
     the example is not run by any test.
  2. **The test file `tests/golden.rs`**, which never changes a file in `tests/golden/`: each test
     copies the files it needs to its own new temporary folder. ExifTool is found as in
     `tests/edits.rs`. Writes use `NoImageCheck`, a `Journal` in the temporary folder and
     `EditOptions::default()` where the method takes options (`write_orientation_safely` takes
     none); reads use `EditOptions::default().fallback`. The tests, each comparing with its
     expected file (point 3):
     - **reads:** `read_folder_values` of all six images in one call; `read_metadata` of each
       image; `read_metadata_many` of all six in one call (the batch; each entry must also equal
       the single read, asserted on the unwrapped `MetadataRead` or on both answers' text, since
       `Error` has no `PartialEq`); `read_camera_data` of `full.jpg`, `full.tif` and `full.dng`;
       `read_focus_point` of every image (a JPEG is asked too, `reads_focus_point` is true for
       it; all `None` here);
     - **writes,** each on a fresh copy: `write_rating_safely` (4 stars, label `Green`) and
       `write_orientation_safely` (8) on `full.jpg`, `full.tif`, `full.dng`, `raw.ARW`,
       `bare.NEF` (a new sidecar) and `empty.jpg`; `write_capture_time_safely` (one correction)
       on `full.jpg` and `raw.ARW`; `write_edits_safely` with typed values (the title replaced,
       a Lang Alt other language kept, City set, the keyword list replaced, the description
       cleared) on `full.jpg`, `full.tif`, `full.dng`, `raw.ARW` and `empty.jpg`, and the same
       edits a second time on the written `full.jpg`, which answers unchanged;
       `apply_template_file_safely` with a template holding a replacing field, a + list and a
       variable on `full.jpg` and `raw.ARW`;
     - **a failed write:** `write_rating_safely` on a read-only `full.jpg` and on `raw.ARW` with a
       read-only `raw.xmp`: an error, and the file's bytes (and the sidecar's) equal to before.
       Its expected answer is the error's kind, not its text (Q-E17): the `EditError` variant,
       and for `EditError::Write` its `stage` and the `WriteError` that `WriteError::from` gives
       (as `tests/edit.rs` about lines 735–742 does; `ReadOnly` here);
     - **the focus point** on real files: one `#[ignore]` test, `#[cfg(windows)]` as
       `tests/focus_point.rs` is, over
       the Sony ARW files of `PW_TESTDATA` for which `reads_focus_point` is true, with
       `expected/sony.focus_point.txt` (file name and answer per file; no image is committed).
  3. **The expected answers** in `tests/golden/expected/`, one text file per test and image (for
     example `full.jpg.read_metadata.txt`, `all.folder_values.txt`,
     `raw.ARW.write_rating.txt`). They are made by functions in `golden.rs` and must not differ
     between two runs or two machines:
     - a read's answer, and a write's report and notices, as `{:#?}`, with the temporary folder
       replaced by `<dir>` and `\` by `/` in every path (`{:#?}` doubles a backslash: replace
       in that form too, or make the paths relative before formatting); a map (`FolderValues`
       holds four `HashMap`s) is written sorted by its key;
     - `read_camera_data`'s answer without the groups `System`, `ExifTool` and `File` (except
       `File:FileType`), whose file times, folder and permissions change from run to run,
       without the group `Composite` (derived values that differ between ExifTool versions, so
       between this machine and CI), and without `XMP-x:XMPToolkit`; the same rule as the
       listing below;
     - after every write, the listing of the written file (and of the sidecar for a RAW) from
       ExifTool's `-j -a -G1 -n`, sorted by key, without: the groups `System`, `ExifTool` and
       `Composite`, the group `File` except `File:FileType`, `XMP-x:XMPToolkit`,
       `IFD0:StripOffsets` (where ExifTool lays out the file, which changes with its version, not
       metadata), and any value holding the temporary folder. Anything else left out (a value that changed between two runs) is
       named with its reason in the log row;
     - **the update mode:** with `PW_GOLDEN_UPDATE=1` each test writes its expected file and
       passes. Without it, a missing or different expected file fails the test with the file's
       path, the expected text and the text it got.
  4. **`docs/TESTING.md` §9** (Test data): one paragraph: what the golden files are (ADR 0032
     Q-E16), that they are made by `make_golden` and never by hand, that the expected answers are
     made with `PW_GOLDEN_UPDATE=1`, and that every change to them is reviewed as a change of
     behaviour. It names the ExifTool version the expected answers were made with (the one
     `.\tools\check.ps1` and CI use, 13.64 or as found), and says that an expected file that
     differs only under another ExifTool version is a fault of the filter of point 3, not a
     reason to make the answers anew.
- **Tests to add:** those of point 2. The ordinary run (`.\tools\check.ps1`) runs all of them
  except the focus point's; give their time in the log row (all of `golden.rs`, about how long).
- **Not in this task:** the trait (T426); any change to `src/`; a test of `PW_TESTDATA` files
  other than the focus point (they stay in the existing tests, Q-E3).
- **Rules:** `docs/tasks/README.md`; no new dependency; no change to `src/`; the expected files
  hold no user folder and no session path (`check.ps1`'s personal-data step must pass).
- **Done when:** `.\tools\check.ps1` is all OK; the focus point's test was run once with
  `PW_TESTDATA` and its result is in the log row; `git diff --stat` and `git status` show only the
  files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Open | Added (ADR 0032 H1a; Q-E16–Q-E22 decided by the owner 2026-12-03) |
| 2026-12-03 | Open | Cold read: the names, signatures, fixtures and property-table entries exist. Fixed: a `.gitattributes` in `tests/golden/` (`.NEF` and `.xmp` would be normalised); `Fallback` and the orientation write's missing options named; the batch compared without `PartialEq` on `Error`; the failed write's kind as `stage` + `WriteError`; `read_camera_data` filtered like the listing (file times); `{:#?}`'s doubled backslashes; the DNG's new TIFF layout; `-validate` only on real images; the focus test `cfg(windows)`; URI values; the hierarchical subject kept, not followed. `cargo run -p … --example` kept: AGENTS §5 names only `test` and `clippy`, and the crate's examples document it so |
| 2026-12-03 | Open | Chain review (one fresh agent, the owner's yes): the order holds, each task leaves the workspace building; threads unchanged (the factory `Send + Sync` behind an `Arc`, each instance started and dropped on its own thread); stopping after any task leaves the program consistent. Fixed: here, `Composite` left out of the listings and camera data (differs between ExifTool versions, so between this machine and CI) and the ExifTool version named in `TESTING.md`; T426 the fake's constructor, `starts()`, `log()` and a per-instance count; T427 `write_pool.rs`'s `ExifTool` import (it would warn one task early) and a `Barrier(2)` for the two-starts test; T427 and T428 say the golden tests do not prove the pool and worker; T429 and T430 name the known-limits items (1) and (3) for the reviewer at Done; T429 accepts that the program is found once by the factory. **The write chain's check question** (`reviewing.md` §6): (1) what reads the file again after a write: unchanged, every event and text stays; (2) images of a tab not shown: unchanged, no UI change; (3) a write's cost in a worker's queue and its limit: unchanged (`outstanding >= processes` holds writes back, the channels stay bounded); Q-E20 adds at most one process start after a write that broke the process, only with one write process, which the app does not use. Set Open |
| 2026-12-03 | Ready for review | Added the fixture generator, seven inputs (17,890 bytes), 47 expected answers, 12 integration tests, and the Testing §9 paragraph. ExifTool 13.64 validation passed for the images and XMP sidecar, and the DNG accepted the safe rating write. Added required format tags for warning-free validation. No additional tags were excluded from the answers. Ran outside the sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. Ordinary `golden.rs`: 11 passed, 1 ignored, 1.58 s. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files e1a536dcae0545e6c7d2ff70e6bac68634008a876f7931d08a6d2a7b59a66b45<br>End<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files e1a536dcae0545e6c7d2ff70e6bac68634008a876f7931d08a6d2a7b59a66b45<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>Targeted Sony focus-point comparison (`cargo test --workspace --test golden sony_focus_point -- --ignored --exact`): 1 passed in 1.48 s (24 ARWs). <br>Mode: ignored (targeted)<br>PW_TESTDATA: set<br>Start and end<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files e1a536dcae0545e6c7d2ff70e6bac68634008a876f7931d08a6d2a7b59a66b45<br>Tested state: unchanged during the run |
| 2026-12-04 | Open | Review (reviewer, and one fresh review agent at the owner's yes): `check.ps1` all OK (golden.rs 11 passed, 1 ignored, 1.38 s); every point is there, no personal data, the answers hold on CI (ExifTool 13.64). Sent back. **Must change:** (1) `plus:ModelReleaseStatus` is stored with the prefix twice in `full.jpg`, `full.tif` and `full.dng` (`http://ns.useplus.org/ldf/vocab/http://ns.useplus.org/ldf/vocab/MR-NON`; ExifTool reads it as "Unknown"): write `#=MR-NON` (point 1, text fixed); (2) `tests/golden/.gitattributes` `* -text`, not `* binary`, so that `git diff` shows changes to `expected/*.txt` (the task's text was wrong, fixed); (3) `IFD0:StripOffsets` left out of the listings and camera data (point 3, text added); (4) `Scratch::debug` replaces `\` by `/` only in paths (make them relative or normalise them before formatting), not in the whole `{:#?}` text, where it would turn an escape such as `\"` or `\n` into `/`; (5) the second, unchanged `write_edits_safely` on `full.jpg` also asserts the file's bytes equal to before; (6) `Scratch::new` removes a folder left by an aborted run first, as `tests/edit.rs` does; (7) `TESTING.md` §9 says outright that the files and answers are never made by hand. Then `make_golden --force`, the answers anew with `PW_GOLDEN_UPDATE=1`, and the focus test once more. **The log row names** every tag added to or removed from the fixtures beyond the task's list and why (RowsPerStrip, 9 and 11 entries; XResolution/YResolution, FlashpixVersion, ComponentsConfiguration removed, ExifImageWidth/Height), and whether an answer depends on the `LC_ALL=C` locale. `docs/test-inventory.md` stays the reviewer's (Codex) |
| 2026-12-04 | Ready for review | Fixed all seven review items. ExifTool 13.64 regenerated and validated the inputs (17,794 bytes). Verified one PLUS vocabulary prefix in the bytes of each `full.*` file, and the DNG passed the safe rating write. For warning-free validation, the TIFF and DNG seed IFDs add `RowsPerStrip` for the one two-row strip (9 and 11 entries), `XResolution` and `YResolution` for required TIFF resolution, and `FlashpixVersion` for the required Exif tag. Their RGB TIFF/DNG IFDs omit the JPEG-specific `ComponentsConfiguration` auto-added by ExifTool. The JPEG sets `ExifImageWidth` and `ExifImageHeight` to the actual 16 × 8 dimensions to satisfy validation. Regenerated all 47 answers. Excluded `IFD0:StripOffsets` from listings and camera data because it is a layout offset. Used process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` outside the sandbox. The ordinary answers also matched with all three variables unset (11 passed, 1 ignored in 1.51 s). The regenerated Sony focus answer matched the previous bytes. The root ignore rules match `full.dng` and `raw.ARW`, so the reviewer must include them explicitly when staging. The tested-state fingerprint omits these untracked files. Their SHA-256 digests are respectively `5217c1b7ba62db9e5d269708783e524d56f51fb134c7d2abace57d192da74019` and `1840b881bd2c23aa0f05dfaca6bb24b178484e16813bb42c7e2f62a1a6be4894`. Ordinary `golden.rs` took 1.50 s (11 passed, 1 ignored). Cargo reported incremental cache hard-link warnings; there were no Clippy lint diagnostics. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Start<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files f38d37e8dc68ae7a8a87592bfebaa63cb87b1c29f607cd994ec6f8a2961887b8<br>End<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files f38d37e8dc68ae7a8a87592bfebaa63cb87b1c29f607cd994ec6f8a2961887b8<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>Targeted Sony focus-point test (`cargo test --workspace --test golden sony_focus_point -- --ignored --exact`, `PW_GOLDEN_UPDATE=1` with a byte-for-byte comparison after regeneration) passed in 3.66 s (24 ARWs). <br>Mode: ignored (targeted)<br>PW_TESTDATA: set<br>Start and end<br>Tested state: HEAD abc0f04a10a9de577ab33e904f1bdc8af46d70ea<br>Tested state: files f38d37e8dc68ae7a8a87592bfebaa63cb87b1c29f607cd994ec6f8a2961887b8<br>Tested state: unchanged during the run |
| 2026-12-04 | Done | Second review: all seven points fixed. The PLUS value is stored once with its prefix (checked in the bytes of the three `full.*`) and reads as `MR-NON`; `.gitattributes` `* -text` (`git diff` shows the answers); `StripOffsets` left out; paths made `<dir>/…` before formatting (no temporary path in `expected/`); the unchanged write's bytes asserted; a left folder removed first; `TESTING.md` says never by hand. The reviewer's `.\tools\check.ps1`: all OK, `golden.rs` 11 passed, 1 ignored, 1.49 s; whole run 3413 passed, 123 ignored; no clippy warnings (only the incremental cache's hard-link lines). The focus test not run again: the code is the same as the agent's targeted run (`files f38d37e8…`, HEAD `abc0f04`). `full.dng` and `raw.ARW` match the root `.gitignore` (`*.dng`, `*.arw`) and are added with `git add -f`; once tracked they stay. Leftovers: a matching or mismatching IPTC digest and "no sidecar for the embedded formats" not covered, both in `docs/test-inventory.md`'s row; `docs/test-inventory.md` updated by the reviewer (Codex). No change log line (tests only). T426 set Open |
