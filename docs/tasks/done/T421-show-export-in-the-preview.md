# T421. Editor profiles: Show Export in the preview — Done

- **Why:** ADR 0029 step P4 (`docs/adr/0029-editor-profiles.md` §2.3, §2.3.2, P-Q7, P-Q30). With
  Show Export (Shift+R, T419) on, the preview shows each image's export instead of the
  original, with RawStride's own view and zoom, and the status line says which export is shown.
  The last task of the chain T417 → T418 → T419 → T420 → T421; the owner's hand check of P4 and
  `latency.ps1` follow it.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/loupe_text.rs`, `crates/pw-loupe/src/lib.rs` (the two new texts added to the
  `pub use loupe_text::{…}` list, about line 160), `crates/pw-loupe/src/metadata.rs` (point 10
  only), `docs/glossary.md`, `docs/test-inventory.md`.
- **Model:** Opus — the preview's view core and the compare's second core follow a state that
  changes with steps, the watcher and the metadata answers (the README's state case), and the
  cold read found contradictions with the code.
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The export shown for an image** (`main.rs`): `fn shown_export(&mut self, original: &Path)
     -> Option<(PathBuf, PathBuf, String)>` (doc comment: ADR 0029 §2.3.2, P-Q30, T421): the
     export's path, its `FoundFile::relative` and the program's name; `None` when
     `!self.show_export` or the image has no export (then the original is shown, P-Q30).
     Otherwise `let matches = self.image_edits(original);` (the matches confirmed since T420),
     then `first_export(&matches)` (T417; bound first, so no reference into a temporary); the
     path is `original.parent()` joined with `relative`, in the same form as `original`.
  2. **The view core's list** (`open_loupe_core`, about line 3651, and `loupe_follows_visible`,
     about line 3672): the shown paths given to `core.open_folder` and `core.set_files` are each
     replaced by its export's path when `shown_export` gives one, so the positions stay the
     same (one path per shown image). **Only while `show_export` is on**; otherwise the list is
     given as today, with no extra work. The tab borrow ends first: the originals are collected
     into an owned `Vec`; then the folder's `EditorFiles` is found once (T420's
     `editor_files_index`) and the matches of each original are made from it with
     `image_matches` and `confirmed_matches`, the current folder taken once — not one
     `image_edits` call per path (2,000 images would cost several ms at every list change) —
     and given to `shown_paths` (point 9's free function). The core's paths are already
     resolved (`resolve_paths`), so `export_path` gives them in that form; T420's `export_key`
     is the same join on the resolved path and may be reused. The list given is kept in a new app field
     `shown_files: Vec<PathBuf>` (doc comment: T421), set wherever the core gets a list
     (also the empty ones). These two functions are the only places the core gets a non-empty
     list (checked by the cold read: tab loads, Reload Folder, the import, opening the preview,
     filters, ratings, moves and deletes all go through them); a step with an unchanged list
     uses `go` on the list the core already holds. `set_files` keeps the zoom and the centre,
     so **zoom and position are kept at the switch** (P-Q30); the centre is normalised, so it is
     the same point of the picture only when the export has the original's size and crop. A
     path that changes resets that image's exposure steps and grey point, as a step does
     (accepted).
  3. **The switch** (`toggle_show_export`, T419): after the flip, `loupe_follows_visible()`, and
     in the compare the held side is given again (point 5). **Turned off when the preview
     closes:** `switch_mode` sets `show_export = false` when it goes to `ViewMode::Grid`, and
     once per frame, at the start of T420's `follow_hidden_exports` (its point 5),
     `if self.show_export && !self.in_preview() { self.show_export = false; }` (a tab switch to
     a tab in the contact sheet, a new folder). A switch to another tab that shows the preview
     keeps it on (`load_tab` → `open_loupe_core` maps that tab too). Not saved. The preview draws
     no menu bar, so in the preview Show Export is reached by its key; the menu item is seen,
     greyed, in the contact sheet (T419): accepted.
  4. **Following the disk:** in T420's `follow_hidden_exports` (point 5 of T420), after
     `update_hidden_exports` has run, while `show_export` is on and the tab shows the preview: the
     mapped list is made again from the tab's shown originals; only when it differs from
     `shown_files` is `loupe_follows_visible()` called (a `set_files` with the same list calls
     `go`, which restarts the view core's wait for the full render; repeated during DxO
     PhotoLab's writes it could keep the image from finishing). The same for the held side
     (point 5). So a new export, or one whose value turns out not to confirm, is followed. An
     export written again **under the same name** keeps its old pixels until the next step,
     Reload Folder or a new list (the core keeps views by path): accepted, the reviewer puts it
     in `known-limits.md` at Done.
  5. **The compare** (P-Q30: both sides switch, as with R): `hold_in_second_core` (about line
     8015) becomes `&mut self` and gives the second core the held image's export path when
     `shown_export` gives one; its callers (`open_compare`, `hold_current_image`,
     `swap_images`) end their borrows of `open` before the call. `toggle_show_export` and
     point 4 give the held image again while the compare is open, with `open.held_size_known
     = false` (so a locked view is sent again for the export's size) and `view_pending` left
     as it is (the zoom is kept). When the held side's path changes, the existing code resets
     the current side's exposure steps (`last_held_path`, about lines 11881–11887): accepted.
     `follow_compare`'s `still_valid(&tab.files)`, the filmstrip's held cell and the swap keep
     using the originals.
  6. **What stays on the original** (P-Q30: "the export is only shown"), while `show_export` is
     on and only when `frame.path` is `Some` (an empty frame gets no rating part):
     - the status line's rating part (`self.metadata.rating_summary(…)`, about line 12034) and the
       metadata notice and its loading check (`metadata_path`, about line 12000) take the
       **original's** path (the tab's current image, resolved as `inspector_subject` resolves
       it) instead of `frame.path`;
     - **the rating badge on the image** (`draw_image_area`, about lines 12304–12311, on the
       current side and the held side): a new field `rating_path: Option<&Path>` in
       `ImageAreaShown`, the original's path when `show_export` is on (the held side: the held
       original), used instead of `frame.path` when it is `Some`.
     Ratings, labels, Delete, the metadata window and the right-click menu already act on the
     tab's current image (`inspector_subject`, `key_targets`, `metadata_subject`). The preview
     column's file name, Info and All Camera Data stay on the original (`inspector_subject`,
     about line 8176). What describes the shown pixels stays on `frame.path`: the clipping and
     focus marks, the exposure pick, the focus point (an export without one shows none), and the
     **Histogram** section of the preview column: `draw_preview_column` (about lines 8176–8178)
     compares the statistics with the shown path (`last_preview_path`) instead of the inspector
     subject while `show_export` is on, so it shows the export's histogram, not "Reading …".
  7. **The status line** (P-Q30, `docs/tasks/README.md` rule 13), new functions in
     `loupe_text.rs` with doc comments naming ADR 0029 §2.3.2 and T421:
     - `pub fn export_shown_text(name: &Path, program: &str) -> String` →
       "Export: {name} ({program})", `name` shown with `display()` (so `Exports\IMG_1.jpg` for a
       subfolder);
     - `pub fn no_export_text() -> String` → "No export of this image; the original is shown."
     While `show_export` is on in the preview and `frame.path` is `Some`, one of them is pushed
     right after `let mut parts = vec![…]` (about line 12006, before the unreadable part):
     `export_shown_text(&relative, &program)` when `shown_export` of the tab's current image
     gives `Some`, otherwise `no_export_text()`. The `status_line` part itself is unchanged (its
     file name is the shown file's, as the view core gives it).
     `docs/glossary.md`: the two sentences added to T419's "Show Export" row, "texts added by
     T421".
  8. **What is accepted, not changed:** an export that cannot be read gives the preview's
     ordinary error; with Show Exports as Own Images on, an original and its export's own cell
     both map to the export's path, so the core's list holds that path twice and the second
     copy is decoded again at a list change; a turn of the original (Rotate Left or Right) is
     not seen on its shown export (`set_orientation` is keyed by the original's path); R on a
     shown JPEG export changes only the control (a JPEG is always shown as itself); with Show
     Exports as Own Images on, an export's own cell says "No export of this image; the original
     is shown." (it has no export of its own). The
     reviewer puts these in `known-limits.md` at Done.
  9. **Free functions for the tests** (`main.rs`): `fn shown_paths(paths: Vec<PathBuf>,
     export_of: impl FnMut(&Path) -> Option<PathBuf>) -> Vec<PathBuf>` and `fn
     export_path(original: &Path, relative: &Path) -> PathBuf`.
  10. **A leftover of T420** (`metadata.rs`): the four
     `#[cfg_attr(not(test), allow(dead_code))] // Used by T420.` lines (about lines 778, 785, 840
     and 849, on `request_export_values`, `read_values_again`, `preserved` and
     `take_preserved_changed`) are removed: T420 uses those functions. Nothing else in
     `metadata.rs` is changed.
- **Tests to add:**
  - `loupe_text.rs`: both texts, the first with `IMG_1_DxO.jpg` and with
    `Path::new("Exports").join("IMG_1.jpg")`.
  - `main.rs`: `shown_paths` keeps the order and the length, and an image without an export as
    it is; `export_path` for a file in the image's folder and one in a subfolder, with an
    absolute original; the rule of point 4 ("a list equal to `shown_files` sends nothing")
    through a free function (for example `fn list_changed(new: &[PathBuf], given: &[PathBuf])
    -> bool`) if it is more than `!=`, otherwise none.
  The switch as a whole is checked by the owner's hand check below. `docs/test-inventory.md`:
  the `pw-loupe` row and T421 at the top.
- **Not in this task:** the right-click menu (P-Q30 names the View menu); a mark in the filmstrip
  for the shown export; reloading an export rewritten under the same name. `editor_files.rs`,
  `settings.rs` and `pw-viewcore` are not changed, and `metadata.rs` only as point 10 says. The preview's count is T420's
  (its point 6).
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No text in drawing code. No disk access per frame beyond what
  `image_edits` already does (it reads a folder's names only when they are not kept). Existing
  tests are not changed; stop and report if one would have to.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).
- **The owner's hand check (P4, after T421 is Done)**, in a copy of a folder from
  `D:\PhotoWorkflowData\P0-dxo` with DxO PhotoLab's profile on its program:
  1. The `_DxO.jpg` export is no longer a cell of its own; its ARW has the arrow; the status line
     counts without it ("3 / 12", no "(of …)" without a filter), in the contact sheet and the
     preview. Open the folder by double-clicking the `_DxO.jpg` file in Explorer (or dropping
     it): its ARW is the current image (P-Q33).
  2. A RAW+JPEG pair (a camera JPEG beside the ARW): the export is under the ARW only; the camera
     JPEG is its own cell without the arrow. Then the export rule `{base}.jpg` in Settings: the
     camera JPEG stays a cell of its own (it may disappear for a moment while its value is read)
     and the ARW shows the arrow. Put the rule back (Use DxO PhotoLab Profile).
  3. Copy `IMG_1_DxO.jpg` to `IMG_2_DxO.jpg` beside `IMG_2.ARW`: `IMG_2.ARW` gets no arrow and no
     Edits line for it, and `IMG_2_DxO.jpg` is a cell of its own.
  4. View ▸ Show Exports as Own Images on: the exports are cells again, the marks stay; select an
     export cell and turn it off: the exports go under their originals and the export's original
     becomes the current image (P-Q33); the choice is kept after a restart.
  5. Export an image again in DxO PhotoLab, and a new one, while the folder is open: the new
     export disappears under its original once listed, without Reload Folder, and the original
     gets the arrow.
  6. Delete an original with an export to the Recycle Bin in RawStride: its export appears as a
     cell of its own. Move one with P (Move to Subfolders on): the same.
  7. Ctrl+A marks only the shown images (the status line's count); Open in DxO PhotoLab with all
     marked sends no export; Delete Rejected Images leaves the exports alone.
  8. In the preview, Shift+R: the export is shown, the status line says "Export: IMG_1_DxO.jpg
     (DxO PhotoLab)", the preview column's Histogram shows the export's; with an export at full
     size and without a crop, at 100 % the position is kept at the switch; step to the next
     image: still the export; an image without an export: "No export of this image; the original
     is shown." R on an image without an export still switches RAW ↔ JPEG. A rating key rates
     the original: the rating badge on the image and the status line show the original's
     rating. G to the contact sheet and back, and Escape: Show Export is off. A switch to
     another tab that shows the preview keeps it on. In the contact sheet the menu item View ▸
     Show Export is greyed. Settings ▸ Keys lists Show Export with Shift+R. After a restart it
     is off.
  9. The compare (C, K): Shift+R switches both sides; K and Shift+K keep the exports on both
     sides; the zoom is kept on both sides.
  10. With Shift+R on, export the shown image for the first time in DxO PhotoLab: the preview
     switches to the export without Reload Folder. Exporting it again under the same name keeps
     the old picture until the next step (accepted).
  11. An export rule with a subfolder (`Exports\{base}.jpg`) and a DxO export there: the arrow
     after Reload Folder, Shift+R shows it, and the status line names `Exports\…`.
  12. `latency.ps1` in `s6/a1`, once without a profile and once with the DxO PhotoLab profile
     active (P-Q31): every step seen, the median near the baseline (6.05 ms); and once more with
     the profile and Show Export on, as a check of the list's cost (chain review).
  Not checked by hand (tests or accepted): a value read failing, an unsupported export kind, a
  name differing only in case, an unreadable export (the ordinary error), Shift+R with Show
  Exports as Own Images on, the filter window's value lists counting hidden exports (T420).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (ADR 0029 P4, last of T417 → T418 → T419 → T420 → T421). Waits for T420, its cold read and the chain review |
| 2026-12-03 | Blocked | Cold read: rewritten from its findings. Added: the rating badge on the image (current and held side) stays on the original through `ImageAreaShown::rating_path`; the preview column's Histogram compares with the shown path, so it shows the export's; the core's list kept in `shown_files` and given again only when it differs (a repeated `set_files` restarts the full render's wait); the borrow order when the list is built; `shown_export` returns the relative name for the status line; the status part's place and only with a frame; `hold_in_second_core` becomes `&mut self` and re-sends a locked view; `switch_mode` turns Show Export off; a tab switch in the preview keeps it on. Accepted and named for `known-limits.md`: an export rewritten under the same name keeps its old pixels, duplicate paths with Show Exports as Own Images, a turn not seen on the export, R on a JPEG export. The preview draws no menu bar, so Show Export is reached by its key there. Hand check: points 8–10 sharpened and added to. Opus kept |
| 2026-12-03 | Blocked | Chain review (T417's log): the export list built once per folder and only while Show Export is on; a third `latency.ps1` run. The owner answered P-Q33 as proposed: a folder opened on an export, or the setting turned off on an export, makes its original current (hand checks 1 and 4) |
| 2026-12-03 | Blocked | T420 Done: point 10 added (its four `allow(dead_code) // Used by T420` lines in `metadata.rs`, which T420 could not touch), with `metadata.rs` in the file list for that point only. T420's `editor_files_index` returns `(usize, bool)` (the index and whether the names were read anew), not `Option<usize>`: point 2 uses its index |
| 2026-12-03 | Open | T420 Done (4cf5b96). Anchors rechecked against T420's code: `follow_hidden_exports`, `editor_files_index`, `export_key` and `confirmed_matches` in `image_edits` exist as named; the line numbers moved by 9–155 and are updated (`open_loupe_core` 3651, `loupe_follows_visible` 3672, `hold_in_second_core` 8015, `last_held_path` 11881–11887, `metadata_path` 12000, the status `parts` 12006, `rating_summary` 12034, the badge 12304–12311, `inspector_subject` in `draw_preview_column` 8176–8178); "Not in this task" now allows `metadata.rs` for point 10. Cold read and chain review done (above) |
| 2026-12-03 | Ready for review | Implemented Show Export in the preview and compare, with the original's ratings and metadata and the displayed image's histogram. Added three tests. The ordinary check passed with 3392 passed, 122 ignored and 0 failed. The owner's P4 hand check and latency runs remain. <br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 32c454adc2598ee3c3ddb9132530937e9abcd3ac<br>Tested state: files 67670393b8bd88a697262afa5a71e6a0c292050e689044597dfcb5417fb61bc2<br>Tested state at end:<br>Tested state: HEAD 32c454adc2598ee3c3ddb9132530937e9abcd3ac<br>Tested state: files 67670393b8bd88a697262afa5a71e6a0c292050e689044597dfcb5417fb61bc2<br>Tested state: unchanged during the run<br>Summary:<br>cargo fmt --all --check: OK<br>personal data: OK<br>cargo audit: OK<br>cargo test --workspace: OK<br>cargo clippy --workspace --all-targets: OK |
| 2026-12-03 | Done | Reviewed: every point as written; no `list_changed` function (the rule is `!=`), so no test for it. Three choices kept, not in the log of the agent: (1) a new field `editor_files_read`, because `preview_paths` can read a folder's names before `update_hidden_exports` does, and T420's reread of exports listed while being written would otherwise be lost; (2) `update_hidden_exports` returns whether the hidden set changed, and `follow_hidden_exports` makes the list follow (a `go` only when the position changed while Show Export is on, point 4); (3) `shown_files` is also compared while Show Export is off, a step with an unchanged list sending `go` instead of `set_files` with the same list (the same in the view core), and `hold_in_second_core` gives the second core a path only when it differs from `held_shown_path`. `open` (a new folder) also turns Show Export off. While a step's new frame is not drawn yet, the status line's rating is the new current image's (it follows the tab, point 6). One crate, six files: no extra code review. Reviewer's `check.ps1`: fmt, personal data, audit, test (3392 passed, 0 failed, 122 ignored), clippy all OK, no code warnings; `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 32c454a`, files `67670393…` (the same as the agent's). Leftovers: point 4's export rewritten under the same name and point 8's five items in `known-limits.md` (Editor profiles); P4's hand check and `latency.ps1` in `plans/adr-0018-0025-steps.md` |
| 2026-12-03 | Done | Hand check of P4 by the owner (release build, a copy of `P0-dxo`): points 1–9 and 11 passed. Point 1 first failed because the DxO PhotoLab row's export rule was still `exports\{base}_DxO.jpg` from P3; with the profile's `{base}_DxO.jpg` it passed. Point 2 was checked with `TN006331.ARW` + `TN006331.JPG` (the folder's only camera JPEG; `_TN06367.JPG` is a DxO PhotoLab export with `PreservedFileName`): the camera JPEG stays a cell of its own under both rules, and the ARW gets the mark under `{base}.jpg`. Point 5 passed in the contact sheet ("1 new image"). **Point 10 failed:** with Shift+R on in the preview, a first export of the shown image (`_TN06420_DxO.jpg`) was not followed: the preview did not switch, and back in the contact sheet the export was neither a cell nor under its original, and the original had no export mark, until Reload Folder. Fix: T422. Point 12 (`latency.ps1`, run by the reviewer at the owner's request, release build at 4e994e9, `s6/a1` from `TN005960.ARW`, RIGHT 13 × 2500 ms, restart per series; `pm-study/results/run-log-p4.txt`): without a profile median 6.0 ms, with the DxO PhotoLab profile 6.3 ms, with the profile and Show Export on 5.9 ms (baseline 6.05 ms); every step seen (one change each), max 13.7 ms. Passed |
