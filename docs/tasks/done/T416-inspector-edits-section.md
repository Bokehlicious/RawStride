# T416. Editor profiles: the inspector's section Edits — Done

- **Why:** ADR 0029 step P3 (`docs/adr/0029-editor-profiles.md` §2.3, §2.3.1, P-Q24). The
  inspector names, for the current image, each program whose edit file or export was found, with
  the files' times, and says when the export is older than the edit. The last task of the chain;
  the owner's hand check of P3 follows it.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/inspector_text.rs`, `crates/pw-loupe/src/settings.rs`,
  `crates/pw-loupe/src/tasks.rs`, `crates/pw-loupe/src/lib.rs`, `docs/glossary.md`,
  `docs/test-inventory.md`.
- **Model:** Opus — seven files (the README's Sonnet case allows about four), and the cold read
  found contradictions with the code (the library's private `tasks` module).
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The section's state** (`settings.rs`), as `inspector_histogram`: a key
     `inspector_edits`, a field `pub inspector_edits: ColumnState` in `ShellSettings` after
     `inspector_info`, **`ColumnState::Open`** by default, read with `parse_column` and the same
     problem rule, written after the `inspector_info` line. Doc comment: ADR 0029 §2.3.1, P-Q24,
     T416.
  2. **The local time** (`tasks.rs`, `lib.rs`): `tasks` is a private module of the library and
     `inspector_text.rs` belongs to the program (`main.rs`' `mod inspector_text;`), so
     `local_offset_seconds` (both the Windows version, about line 46, and the other, about line
     81) becomes `pub`, with a doc comment naming T416, and is added to `lib.rs`'
     `pub use tasks::{…}` (about line 240); the program calls `pw_loupe::local_offset_seconds`.
     Nothing else there changes.
  3. **The texts** (`inspector_text.rs`, `docs/tasks/README.md` rule 13), new `InspectorText`
     variants and their texts:
     - `Edits` → "Edits" (the section's heading);
     - `EditFile { name: String, time: Option<String> }` → "Edit file: {name}, changed {time}"
       with a time, "Edit file: {name}" without;
     - `Export { name: String, time: Option<String> }` → "Export: {name}, changed {time}" with a
       time, "Export: {name}" without;
     - `ExportOlder` → "The export is older than the edit.";
     - `NoEdits` → "No edit file or export found.".
     And `pub(crate) fn file_time_text(time: SystemTime) -> String`: the local time as
     `YYYY-MM-DD HH:MM:SS` (the form `shown_time_text` gives a capture time): the seconds since
     the Unix epoch (a time before it gives the epoch), plus
     `pw_loupe::local_offset_seconds(seconds)`, through `pw_ingest::CaptureTime::from_unix`
     (written with that full path: `main.rs` imports another `CaptureTime` from `pw_loupe`),
     formatted with zero padding. `name` is `FoundFile::relative` shown with `display()`.
     `docs/glossary.md`: one row with the heading and the sentences, "added by T416".
  4. **The section** (`main.rs`):
     - `BandSection::InspectorEdits` after `InspectorInfo`, with the same arm as the other
       inspector sections in `band_menu` and every other `match` over `BandSection`;
     - `draw_inspector` (about line 16323) gets a parameter `edits: Option<&[ProfileMatch]>`
       (after `metadata`) and returns `[bool; 5]`; the sections in the order Info, **Edits**,
       Metadata, All Camera Data, Histogram (P-Q24: after Info). The Edits band is drawn only
       when `edits` is `Some`; when it is `None` its slot in the result is `false`. Its contents
       (a new `fn draw_inspector_edits(ui: &mut egui::Ui, edits: &[ProfileMatch])`): with no
       match, `column_note(ui, &inspector_text(&InspectorText::NoEdits))`; otherwise for each
       match in order: the program's name as a strong label (data, not a text), then a wrapped
       label for the edit file and one for the export when found (`time` from
       `file_time_text` when `modified` is `Some`), then, when `export_older()`, the line
       `ExportOlder` in `ui.visuals().warn_fg_color`; `PANEL_ROW_SPACING` between programs. The
       doc comment of `draw_inspector` names the new section;
     - the caller (about line 11119): `edits` is computed before the column is drawn and before
       the borrows of `self` it takes (`exif`, `metadata`, …): `None` when
       `!self.profiles_active()` (T415) or there is no image, otherwise
       `Some(self.image_edits(path))` (T415) kept in a local `Vec`, passed as
       `edits.as_deref()`. It goes right after `image` is made (about line 11094, before the
       `histogram` value) and before
       `let (exif, metadata) = (&self.exif, &self.metadata);` (about line 11103);
       `let mut toggled = [false; 4];` (about line 11104) becomes `[false; 5]`; the comment
       that lists the sections (about lines 11091–11092) names Edits;
     - `draw_inspector` builds its bands from a fixed array mapped to `[bool; 4]` (about lines
       16346–16394); it is reworked so the Edits band is left out when `edits` is `None` and
       the result is still `[bool; 5]` in the order above; the early return without an image
       (about line 16336) gives `[false; 5]`;
     - only `band_menu` (about line 15587) matches `BandSection` without a `_` arm; the other
       matches are left as they are;
     - the toggles (about line 11139): `let [info, edits, metadata, camera_data, histogram] =
       toggled;` and `inspector_edits` flipped as the others are.
- **Tests to add:**
  - `settings.rs`: `inspector_edits` defaults to open; written and read back for both states;
    a file without it gives open and no problem; a bad value keeps open and names the line;
    two existing tests are extended and no other changes: `saved_file_has_the_comment_line_and_every_key`
    (about line 1546; the new line between `inspector_info` and `inspector_metadata`) and the
    struct literal `changed_shell()` (about line 1727; `inspector_edits: ColumnState::Collapsed`)
    (stop and report if another existing test would have to change);
  - `inspector_text.rs`: in a new test (`every_text_of_the_inspector` stays as it is), each new
    text, both forms of `EditFile` and `Export`, a name with a
    subfolder (`Exports\IMG_1.jpg`); `file_time_text` of a fixed time with offset 0 (through a
    private `fn file_time_text_at(time: SystemTime, offset_seconds: i64) -> String` that
    `file_time_text` calls, so the test needs no time zone): `UNIX_EPOCH + 1_764_756_000 s` with
    offset 0 gives `2025-12-03 10:00:00`, with offset 3600 `2025-12-03 11:00:00`, and a time
    before the epoch with offset 0 gives `1970-01-01 00:00:00`.
  The drawing is checked by the owner's hand check. `docs/test-inventory.md`: the `pw-loupe`
  unit-test row (about line 21: the description and the count) and T416 added to the task list
  at the top (line 3).
- **Not in this task:** the marks and the names per folder (T415); the preview's own right
  column is not changed (ADR 0029 §2.3 names the inspector); P4.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No text in drawing code except the program's name (data). Existing
  tests are not changed except as the tests above allow.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.
- **The owner's hand check (P3, after T416 is Done)**, in a copy of a folder from
  `D:\PhotoWorkflowData\P0-dxo` with DxO PhotoLab's profile on its program (from P2):
  1. An image edited and exported in DxO PhotoLab shows the pencil and the arrow at the right
     end of its name row; an image never edited shows none; the tooltip over the marks says
     what they mean. The filmstrip in the preview shows the same.
  2. The `_DxO.jpg` export is still its own cell (P4 changes that), and the ARW's marks show;
     with a RAW+JPEG pair (a camera JPEG beside the ARW, copied in if the folder has none) both
     files show the arrow (P-Q21).
  3. At least a minute after the export, make a real change to the image in DxO PhotoLab (not
     only viewing): without Reload Folder the arrow turns to the warning colour with a "!", and
     the tooltip says the export is older. Export again: the warning goes away.
  4. A new edit of an image never edited: the pencil comes without Reload Folder. Also with
     another tab active while editing: switch to the folder's tab, the pencil is there.
  5. Delete the export to the Recycle Bin in RawStride: the arrow goes away.
  6. In a folder of about 2,000 images, scrolling stays smooth, also while DxO PhotoLab saves.
  7. The inspector's section Edits, after Info: the program's name, the edit file and the
     export with their times, and the older-export line when it applies; an image without
     files: "No edit file or export found."; the section's open or collapsed state is kept
     after a restart.
  8. View ▸ Edit Marks on Thumbnails off: no marks; on again: they come back; kept after a
     restart.
  9. Remove both rules of the program in Settings and Save: no marks and no section Edits.
     Fill them in again (Use DxO PhotoLab Profile) and Save: the marks come back, and a new
     edit is followed without a restart.
  10. An export rule with a subfolder (for example `Exports\{base}.jpg`) and a file there: the
     arrow shows after Reload Folder.
  Not checked by hand (tests or accepted): the watcher unavailable, a subfolder that cannot be
  read (a log line), reserved names, two names differing only in case.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P3, last of T413 → T414 → T415 → T416). Waits for T415 |
| 2026-12-03 | Blocked | Cold read: `local_offset_seconds` lives in the library's private `tasks` module and `inspector_text.rs` is the program's, so it is made `pub` and re-exported (`lib.rs` added to the files); `pw_ingest::CaptureTime` by its full path; the caller's place and `[false; 5]`; `draw_inspector`'s band array reworked; only `band_menu` needs the new arm; `changed_shell()` named as the second settings test to extend; the text test new, not an extension. Opus kept (seven files, contradictions found). Waits for T415 |
| 2026-12-03 | Open | T415 Done (e618c5a); `profiles_active` and `image_edits` as this task uses them, `ProfileMatch` imported in `main.rs`. Cold read above, chain review in T413's log. The anchors checked again and their line numbers updated (`main.rs` moved about 220 lines; `lib.rs` 240; `settings.rs` 1546, 1727); the early return without an image named (`[false; 5]`); `image_edits` placed before the `histogram` value. Searched for existing tests that fix a list this task changes (after T415's two whole-menu tests were missed): the settings file is fixed whole only in `saved_file_has_the_comment_line_and_every_key`, the `ends_with` tests start after the inspector lines; `band_menu`'s test lists sections one by one; `every_text_of_the_inspector` is not exhaustive. None beyond the two named |
| 2026-12-03 | Ready for review | Added the inspector Edits section, its saved state, file times and warning, and six tests. cargo fmt --all --check: OK; personal data: OK; cargo audit: OK; cargo test --workspace: OK; cargo clippy --workspace --all-targets: OK. Mode: ordinary; PW_TESTDATA: set; Tested state at start:; Tested state: HEAD 6b10c537fdfc18ee5082bcc3686954ca627b640d; Tested state: files 7c8c4af7e1f2662f4534558d0a41fde21dc02f8f645f46eac4288f58e94a3dfe; Tested state at end:; Tested state: HEAD 6b10c537fdfc18ee5082bcc3686954ca627b640d; Tested state: files 7c8c4af7e1f2662f4534558d0a41fde21dc02f8f645f46eac4288f58e94a3dfe; Tested state: unchanged during the run. |
| 2026-12-03 | Done | Review: points 1–4 and every test as written (six new tests; `saved_file_has_the_comment_line_and_every_key` and `changed_shell()` extended by the new line, nothing else changed). `inspector_edits` open by default, after `inspector_info`; `local_offset_seconds` `pub` in both versions and re-exported; the five texts in `inspector_text.rs` with `file_time_text` through `file_time_text_at`, `pw_ingest::CaptureTime` by its full path (negative seconds handled by `from_unix`); `edits` computed before the borrows, `None` without an active profile or image; the band left out and `false` when `None`, `[bool; 5]` in the order Info, Edits, Metadata, All Camera Data, Histogram; "No edit file or export found." shown correctly, since `image_matches` drops programs with neither file. Glossary row added. Reviewer's `.\tools\check.ps1` (ordinary, PW_TESTDATA set, HEAD 6b10c53, files 7c8c4af7…, unchanged during the run): all five steps OK, 3351 passed; `^warning` lines only the incremental cache's hard-link notes. Minor, not changed: the four new `InspectorText` variants after `Edits` have no doc comment of their own. No leftovers. CHANGELOG: one Added line. Next: the owner's P3 hand check (the ten points above) |
