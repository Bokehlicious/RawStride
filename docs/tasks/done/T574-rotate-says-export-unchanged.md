# T574. ADR 0030 K8c: a turn on a cell showing its export says so — Done

- **Why:** ADR 0030 K-Q147 (owner, 2026-12-14, K8c's hand check). Rotate Left or Rotate Right
  turns the original (K-Q147); in the contact sheet a cell that shows its export (Show Exports on
  Thumbnails, T572, T573) then does not change, which looks as if nothing happened. The status
  line now says that the original was turned and that the export's picture is unchanged. The
  export file is never turned.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/shell_text.rs`, `crates/rawstride/src/lib.rs` (the re-export only),
  `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Sonnet — one layer, functions and texts named, tests specified, no design choice
  left.
- **What:** (find functions by name; line numbers move)
  1. **The text** (`shell_text.rs`, beside `export_thumbnail_hover_text`): `pub fn
     rotated_export_unchanged_text(count: usize, export_name: &str) -> String`, one template per
     number (rule 13): for 1, `"The original was rotated. The thumbnail shows its export
     {export_name}, which is not rotated."`; for more, `"{count} originals were rotated. Their
     thumbnails show their exports, which are not rotated."` (`export_name` unused then). Doc
     comment naming ADR 0030 K-Q147 and T574. Added to `lib.rs`' re-export beside
     `export_thumbnail_hover_text`.
  2. **Whether a cell shows its export** (`main.rs`, beside `export_cell`): `fn
     cell_shows_export(&self, index: usize) -> bool`, the third value of `cell_picture` with the
     same inputs `paint_cell` gets for the active tab's cell `index` (`thumb_grid.state(index)`,
     `CellMark::for_path` with the tab's `catalog` and `files[index]`, `thumb_textures`,
     `stored_textures`, `export_cell(index)`), so it is true exactly when the cell draws one of the
     export's pictures (as the hover text decides it, T572 point 8); `false` without an active
     tab or with `index` out of range (`get`, no indexing).
  3. **The turn** (`main.rs`, `rotate`): before `writable_targets`, take `let (all, skipped) =
     self.key_targets_split();` (the selection does not change between the two calls). When
     `self.metadata.turn` returns `Ok`, the active tab's `mode` is `ViewMode::Grid`, `skipped` is
     0 and `targets.len() == all.len()` (no target was left out as offline or Missing, so the
     message of `say_offline` or of `filter_missing_targets` stands as it is today), count the
     targets whose cell shows its export (point 2; a target's index is its position in the active
     tab's `files`, found with `position(|file| file == target)`: `writable_targets` returns the
     tab's own paths). If the count is above 0,
     `self.message` is `rotated_export_unchanged_text(count, name)`, `name` the first such
     target's export file name (`export_pictures[index].path.file_name()`, as
     `cell_marks_hover_text` takes it). Otherwise nothing changes. In the preview
     (`ViewMode::Loupe`) nothing is said, also for the filmstrip's cell that shows the export:
     the preview shows the original turned (K-Q143), so the turn is seen.
  4. **Glossary** (`docs/glossary.md`): one row for the two texts, after the row of Show Exports
     on Thumbnails, in the form of the rows around it, naming ADR 0030 K-Q147 and T574.
- **Tests to add:**
  - `shell_text.rs`: both texts, for 1 (with the name) and for 3.
  - `main.rs`, in `export_thumbnails` (T572's folder tab fixture), through the command
    (`Command::RotateRight`, as the user gives it; README rule on interface tests): with the
    current image's cell showing its export's ready thumbnail, the message is the text for 1
    with the export's name; with two marked images both showing their exports, the text for 2;
    a marked image without an export and one with: the text for 1; no image with an export: the
    message is unchanged (the marking set directly on the tab, as the module has no helper for
    it); the same turn in the preview (`ViewMode::Loupe`): unchanged; Show
    Exports on Thumbnails off: unchanged; an export whose live thumbnail failed (the cell shows
    the original's picture, T572 point 7): unchanged.
  - `docs/test-inventory.md`: the `rawstride` row and T574 at the top.
- **Not in this task:** a target of a mixed set whose file type cannot be turned (`turn` drops it
  and returns `Ok`) still counts if its cell shows an export; Show Export (Shift+R) in the preview showing the export while the image is
  turned; turning the export file (never, K-Q147).
- **Rules:** `AGENTS.md`; `README.md` (rule 13: the texts only through point 1's function; the
  glossary row of point 4). No `unwrap`, `expect`, `panic!` or unchecked indexing outside tests.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added after K8c's hand check (point 8; ADR 0030 K-Q147, owner, 2026-12-14). Waits for the cold read |
| 2026-12-14 | Open | Cold read: the functions, the fixture `export_thumbnails` and the three ways to rotate in the contact sheet (keys, Image menu, the cell's buttons) are as named; `writable_targets` returns the tab's own paths. Corrected: how point 3 knows that no offline or Missing message was given (`key_targets_split` taken first; `skipped` 0 and no target dropped), the filmstrip in the preview left out on purpose, the marking set directly in the tests, and a mixed set with a type that cannot be turned noted under "Not in this task". Model kept Sonnet: the mechanism is now named, no design choice left |
| 2026-12-14 | Ready for review | Added the rotation status for targets whose grid cells draw their exports, with text and command tests. Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 38caf70320bc4f13fc34edb8c05262d328b6e003<br>Tested state: files f2fe825df5fa1955beaa7e8f3daa7b08d6bed91a32a425b260d47b60322db753<br>Tested state at end:<br>Tested state: HEAD 38caf70320bc4f13fc34edb8c05262d328b6e003<br>Tested state: files f2fe825df5fa1955beaa7e8f3daa7b08d6bed91a32a425b260d47b60322db753<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>commit message hooks: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK<br>cargo doc --workspace --no-deps: OK |
| 2026-12-14 | Done | Review: the diff has only the named files and follows points 1–4 (`cell_shows_export` gives `cell_picture` the inputs `paint_cell` gets; `rotate` checks `skipped`, the target count and the contact sheet before naming the first export); the keys, the Image menu and the cell's buttons all reach `rotate`; the seven command cases and the two text cases are tested. Reviewer's `check.ps1` all OK, 4481 passed, 144 ignored, 0 failed, no clippy warnings. Noted, not changed: the new doc comment in `shell_text.rs` is 109 characters wide. No ignored tests added; ADR 0030 K-Q147 already holds the decision. Leftovers: none (the "Not in this task" cases stay theoretical). CHANGELOG.md: the K8c Added line; plan row 11a: T574 awaiting the owner's hand check |
| 2026-12-14 | Hand-checked | The owner hand-checked the status line after a turn on cells showing their exports in the contact sheet: passed |
