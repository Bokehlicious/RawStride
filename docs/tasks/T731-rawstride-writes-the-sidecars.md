# T731. H2: RawStride writes the sidecars; turned on — Open

- **Why:** ADR 0032 H2 (Q-E4, Q-E11, Q-E24, Q-E26, Q-E31, Q-E33, Q-E40); the last part of 4c in `plans/h2-chain.md` (owner, 2026-12-31). T724–T730 made the write, what follows a refusal and the notices; the app still chooses ExifTool.
- **The user notices:** ratings, labels, rotations, capture times, metadata and templates on a manufacturer RAW are saved as before. What another program saved in a changed place, person or artwork is now kept, and T730's lines are shown when something was kept or left. It is not faster (Q-E13).
- **What must never happen:** a RAW file is written; a JPEG, TIFF or DNG is written in another way than today; `sidecar_writer = exiftool` in `settings.txt` no longer gives every write to ExifTool; one kind of write or the import goes on with ExifTool because it gets its options elsewhere.
- **Crates:** `rawstride`; in `rawstride-metadata` comments and one test only. **Files:** `crates/rawstride/src/settings.rs`; `src/metadata.rs` and `src/import_worker.rs` for tests only; `crates/rawstride-metadata/src/sidecar_write.rs` and `src/sidecar_changes.rs` (module comments), `src/sidecar_write/takeover_tests.rs` (one test);
  `CHANGELOG.md`, `docs/architecture.md`, `docs/glossary.md`, `docs/tasks/known-limits.md`, `docs/test-inventory.md`.
- **What:**
  1. **`Settings::edit_options()` gives RawStride as the writer,** and ExifTool when the settings file has the line `sidecar_writer = exiftool`. Another value gives RawStride, with the problem in the log as today. `EditOptions::default()` stays ExifTool: the golden files and the tests of `rawstride-metadata` are made with it, and the
     comparison of the two writers is the chain's 5.
  2. **The way back is read in any letter case** (`ExifTool`, `EXIFTOOL`) and saved as `exiftool`. (Owner, 2026-12-31.) Today such a line is a wrong value and is gone after the next save; that was harmless while ExifTool wrote anyway.
  3. **No other place chooses the writer.** The app's options come only from `edit_options()`: at the metadata worker's start, when the settings are saved, and at the import's start, all in `main.rs` (read by the cold read). Nothing is changed there; if another place is found, stop and say so.
  4. **Comments and documents that say it is off** are made true: `sidecar_write.rs` ("The app chooses ExifTool until H2's part 4c"), `sidecar_changes.rs` ("Nothing uses it yet"), the comment in `edit_options()`, the one of the test `the_sidecar_writer_line_is_kept_only_when_it_was_there`, `rawstride-metadata`'s row in `docs/architecture.md`, the row "kept, was not saved" in
     `docs/glossary.md`, and "chooses nothing yet" in `docs/test-inventory.md`.
  5. **`known-limits.md`:** "from when ADR 0032 H2 is turned on … nothing before that" goes from the three items that have it. "Extra details in a place or a person can be lost" is from now on about JPEG, TIFF and DNG, and about a RAW file when `settings.txt` gives the writing to ExifTool. "A product's Identifier is not saved" is about the same files, and
     about a RAW file whose sidecar RawStride cannot write, since ExifTool then makes the write; this only if the test of one Identifier below passes. If it does not, stop and say so.
  6. **`CHANGELOG.md`,** under `[Unreleased]`. The texts, approved by the owner, 2026-12-31:
     - Changed: `RawStride writes the XMP sidecars of RAW files itself, and ExifTool checks each one before it is put in place. Everything you did not change then stays exactly as it was in the file. A sidecar that RawStride cannot write is written by ExifTool, as before.`
     - Fixed: `Details that another program saved in a place, a person or an artwork, and that RawStride does not know, are no longer lost from a RAW file's sidecar when you change that entry or set a position. RawStride says what it kept. If it cannot be sure to keep such a detail, that change is not saved, and RawStride says so and why. In JPEG, TIFF and DNG files such details can still be lost.`
- **Edge cases:** the settings saved while a write waits (as today for `create_iim`; nothing new); the settings file missing (RawStride writes), or there but not readable (the defaults, so RawStride writes, and the problem is in the log as today); an import that runs while the settings are changed (it keeps what it started with, as today); a RAW without a sidecar;
  a sidecar in `.XMP`.
- **Tests that change:** the three in `settings.rs` that pin ExifTool as the writer (`the_sidecar_writer_line_is_kept_only_when_it_was_there`, `another_sidecar_writer_is_a_problem_and_gone_after_a_save`, `edit_options_carry_both_settings`). They pin today's answer on purpose (T728), so changing that answer here is the task, not a weakened test; with
  point 2, `ExifTool` moves from the wrong values to the right ones. No other test may be changed.
- **Tests to add** (the safe write needs Windows, so those that write run there, with ExifTool, on made-up files in a temporary folder):
  - **each kind of write through the metadata worker** with `Settings::default().edit_options()`: a rating and a label, a rotation, a capture time, a changed text in a place, a position, a template with one plain text such as Headline. The place's text is sent as the metadata window sends it, with the numbers of the entries it was read from (`Edit::Numbered`);
    without them the list is rightly left as it is. The sidecar holds a place with a made-up `Venue` in a namespace of its own, an unknown property with a comment inside it (a comment in a property that is changed makes RawStride refuse), and the capture time that the change expects. Afterwards the new value is there, `Venue` is in the same place, the
    unknown property and the comment are byte for byte as they were, the RAW file is unchanged, and the event's note says RawStride made the file;
  - **the import** of a RAW with such a sidecar and a template with one plain text (as `a_raw_with_a_card_sidecar_gets_the_template_in_the_copied_sidecar`). Its events do not say who wrote, so it is shown by the bytes: ExifTool would have written the whole file in its own form;
  - **the way back:** one write with the line read from a settings file, and the note says ExifTool made it; the line in other letter cases, read and saved;
  - **a JPEG** edited with the default settings: the note says ExifTool made it;
  - **one Identifier** in a product, in `rawstride-metadata` with RawStride as the writer: it is written, by RawStride, and read back. Today only a product with several is tested.
- **Not in this task:** any new text in the program; the comparison of both writers on real sidecars, the count for Q-E33, the independent code review, the time a write takes and the owner's hand check (the chain's 5), **which all come before a release that has this**. Until then the owner's own builds write real sidecars with RawStride: run them on copies, or
  with `sidecar_writer = exiftool`. The root `README.md`'s table is true until H9.
- **Rules:** `AGENTS.md` §3, §4 (clean room: ExifTool's source is not to be opened), §5, §7; `docs/TESTING.md` §4.8: wait for each write's own answer and for the import's `Done`. No new dependency. The work is on `h2/keep-unknown-details` or a branch from it, as for T724–T730.
- **Done when:** `.\tools\check.ps1` is all OK on Windows, and `git status` shows only the files above and this task's file.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-31 | Blocked | Written by the reviewer from the chain's list, T728 and T730, and the code of the settings and the app's writes |
| 2026-12-31 | Blocked | Cold read by an agent that had not seen the task, by reading only; the reviewer checked its main findings against the code. Corrected: the import's events do not say who wrote; a place's text without entry numbers, and a template with places, are left as they are; the capture time and the comment's place in the test; one Identifier is not tested today; the Identifier's limit after a refusal; two claims in the change log that were too strong; the stale text in the test inventory. Found sound: every write of the app gets its options from `edit_options()`, and no other test pins ExifTool. Waits for the owner: point 2, and the texts in point 6 |
| 2026-12-31 | Open | The owner approved point 2 and the texts in point 6 |
