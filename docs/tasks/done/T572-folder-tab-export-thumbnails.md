# T572. ADR 0030 K8c: the finished picture as the thumbnail in a folder tab — Done

- **Why:** ADR 0030 K-Q142–K-Q144, K-Q146, K-Q147 (§5.9; owner, 2026-12-14). In a folder tab an
  original's cell in the contact sheet and the filmstrip shows its confirmed export's picture
  instead of its own, while View ▸ Show Exports on Thumbnails (T571) is on, a profile is active and
  Show Exports as Own Images is off. The export's thumbnail is made as any thumbnail; until it is
  ready the original's is shown, so the cell is never empty. The export mark is drawn as before;
  its hover text names the export file. The preview shows the original until Shift+R, as today.
  This task makes the cell's second picture and fills it for a folder tab; T573 fills it for a
  catalog tab. The chain: T571 → T572 (this task) → T573.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/thumbs.rs`, `crates/rawstride/src/editor_files.rs`,
  `crates/rawstride/src/shell_text.rs`, `crates/rawstride/src/lib.rs` (the re-exports only),
  `docs/test-inventory.md`.
- **Model:** Opus — a second picture per cell kept in step with the tab's files, the thumbnail
  worker's answers and the profile's values in time (state across frames), in the shell's largest
  file and five code files.
- **Looks like:** the contact sheet's and the filmstrip's cells as they are (`paint_cell` through
  `cell_picture`, `paint_fitted_thumbnail`, `paint_edit_marks`); only which texture is drawn and
  the marks' hover text change.
- **What:** (find functions by name; line numbers move)
  1. **The confirmed export** (`editor_files.rs`): `pub fn thumbnail_export(matches:
     Vec<ProfileMatch>, image_name: &str, preserved_of: impl Fn(&FoundFile) -> Preserved) ->
     Option<FoundFile>`: in program order, the first match with an export whose
     `export_link(&preserved_of(export), image_name)` is `ExportLink::Confirmed` (K-Q142: the
     value names the original; `Unread`, `ByName` and `Broken` give none, so a camera's JPEG is
     never shown as the finished picture). An export in a pattern subfolder counts (K-Q142). Doc
     comment naming ADR 0030 K-Q142 and T572; re-exported in `lib.rs` beside
     `confirmed_matches`.
  2. **The picture and its change** (`thumbs.rs`): `pub struct ExportPicture { pub path:
     PathBuf, pub modified: Option<SystemTime> }` (derive `Clone, Debug, PartialEq, Eq`; T573
     adds a field), and `pub fn changed_pictures(old: &HashMap<usize, ExportPicture>, new:
     &HashMap<usize, ExportPicture>) -> Vec<usize>`: the indexes, ascending, whose entry was
     added, removed or differs. Both re-exported in `lib.rs`' `pub use thumbs::{…}`.
  3. **The pictures of a folder tab** (`main.rs`): new app fields `export_pictures:
     HashMap<usize, ExportPicture>` (by the original's file index in the active tab),
     `export_grid: ThumbGrid`, `export_textures: HashMap<usize, egui::TextureHandle>` (both by
     the original's index), each with a doc comment naming ADR 0030 K-Q142–K-Q144 and T572, set
     empty in the app's constructor literal. A method `fn update_export_pictures(&mut self)`,
     called in `follow_hidden_exports` right after `update_hidden_exports` (so it runs whenever
     `exports_stale` is set: a tab load or switch, `active_changed`, a listing or watch event
     through `forget_editor_files`, a preserved value read, Settings Save, the two View toggles):
     - the new map is empty unless `self.profiles_active()`,
       `settings.shell.exports_on_thumbnails` (T571) and not `settings.shell.exports_as_images`
       (K-Q141, K-Q147: with exports as own images the original shows its own picture);
     - for a tab with `folder`: for each tab file not in `exports_hidden`, its folder's names
       through `editor_files_index` (as `image_edits` gets them; it reads a folder once, not per
       frame), `image_matches`, then `thumbnail_export` with `preserved_of` resolved as
       `image_edits` resolves it (`metadata.preserved(&export_key(path, &found.relative,
       cwd))`); the picture's `path` is `export_path(path, &found.relative)` and `modified` is
       `found.modified`. The subfolder exports' values are already asked for by
       `update_hidden_exports` (T418); this method asks for nothing;
     - a tab with `catalog` gets an empty map in this task (T573);
     - for each index of `changed_pictures(&old, &new)`: `export_grid.forget(index)` and
       `export_textures.remove(&index)` (the cell shows the original's picture until the new
       export's is ready, as K-Q144), and `thumb_worker.forget_path` of the old entry's path when
       there was one and of the new entry's path when there is one, so a picture the worker kept
       for an export since deleted and written again, or for a file that came back, is never
       shown again (K-Q146); then the new map is stored. Accepted, said in a comment: an export
       written again while its own thumbnail is being made may keep the old picture until its
       next change; a View toggle that removes and adds every picture makes the exports'
       thumbnails anew instead of taking them from the worker's cache.
  4. **Kept in step with the tab's files:** `export_grid` and `export_textures` follow
     `thumb_grid` and `thumb_textures` everywhere those are made, carried or cleared, so
     `export_grid` always has `thumb_files.len()` entries: the constructor, `load_tab` (both
     branches: with no tab `ThumbGrid::new(generation, 0)`, else `ThumbGrid::new(generation,
     tab.files.len())`; textures and `export_pictures` cleared in both), `active_changed`
     (`export_grid.carried(…)` with the same `thumb_files` and files, before `thumb_files` is
     replaced; `carried_map` for `export_textures` **and** `export_pictures` with
     `thumb_grid`'s moves), and `forget_not_in(keep_files)` in `draw_grid` and `draw_filmstrip`.
     `made_anew_if_stale`, the `added_files` re-make in `poll_thumbnails` and the write answer in
     `draw` act on the original's own entry only. `follow_orientations` forgets the original's own
     entry for its path as today (K-Q147: a turn of the original is not seen on the export's
     thumbnail), and forgets the `export_grid` entry of every index whose picture's path,
     resolved as the changes are (`resolve_paths`), is among the changed paths (the export's own
     orientation read).
  5. **The requests:** in `draw_grid`'s and `draw_filmstrip`'s request loops, after the
     original's own requests (unchanged), `export_grid.to_request_indexes(visible or keep
     files, cell)` for the indexes in `export_pictures`, each requested with the **original's
     index** (so the worker's visible span holds it) and the picture's path, its orientation by
     `read_orientation` of the export's path, then `export_grid.mark_requested`. Skip an index
     whose original is offline by the same check the original's request uses in that loop
     (`draw_grid`: the active tab's `search.is_offline`; `draw_filmstrip`:
     `is_catalog_offline`). The original's own thumbnail is always made too (K-Q144: it is shown
     until the export's is ready), so a folder where every image is exported decodes both:
     accepted, said in a comment. The
     worker compares requests by generation, index, cell and orientation, not path: while the
     original's own request of the same index is queued or in flight the export's is refused,
     and asked for again at a later frame (a requested entry is asked for again, `Entry::wants`);
     say so in a comment; `rawstride-thumbcache` is not changed. The checks that keep repainting
     while a cell is requested (`thumbs_waiting`, in both functions) also look at
     `export_grid`.
  6. **The answers** (`poll_thumbnails`): before `thumb_grid.apply`, an event whose `path` is
     `export_pictures.get(&event.index)`'s path is the export's: after the same orientation check,
     `export_grid.apply(&event)`; `Ok` loads a texture into `export_textures` (its name
     `export-thumbnail-{generation}-{index}`); `Err`, and an `Ok` whose `color_image` gives
     `None` (its entry stays `Ready` without a texture, which point 7 passes over), remove it and
     write one line to standard error, `eprintln!("rawstride: the export's thumbnail could not be made: {path}: {error}")`
     with the path's `display()`, and sets no `message` (K-Q146). An export's event never reaches
     `mark_missing`, `clear_missing` or the `added_files` check. An event whose `path` is neither
     its index's export picture nor the active tab's file at that index is dropped (a picture
     changed while it was made).
  7. **The cell** (`cell_picture`, `paint_cell`): `cell_picture` gets the export's state, live
     texture and stored texture (`None` until T573) and returns which texture to draw, the mark,
     and whether it is the export's. The order, for a cell without a Missing or Offline mark:
     the export's live texture when its state is `Ready` and the texture is there; else, unless
     the export's state is `Failed` or `NoPreview`, the export's stored texture; else today's
     rule (the original's live texture when `Ready`, else its stored one). With a Missing or
     Offline mark: the export's stored texture, else the original's stored one. So the
     original's picture is shown until the export's is ready (K-Q144), and an export that failed
     leaves the original's (K-Q146). `paint_cell` takes the three export inputs as one
     argument (a small struct, for example `ExportCell<'a> { state: CellState, texture: Option<&'a
     egui::TextureHandle>, stored: Option<&'a egui::TextureHandle> }`, `None` when the index has
     no picture) and returns whether the export was drawn beside the marks' rect. Both callers
     (`draw_grid`, `draw_filmstrip`) pass `export_grid.state(index)`,
     `export_textures.get(&index)` and `None`. **Existing tests changed mechanically** (asked for
     here, not a weakening, rule 5): the test calls of `cell_picture` (about ten, and
     `crate::cell_picture` in a catalog test) and of `paint_cell` get the new argument (no export)
     and read the new return; what they check does not change. Name them in the report.
  8. **The hover text** (K-Q143, `shell_text.rs`, `README.md` rule 13): `pub fn
     export_thumbnail_hover_text(marks: EditMarks, export_name: &str) -> String`, one whole
     sentence pair per case from one template each: edited, exported and the export older:
     "Edited and exported; the export is older than the edit. The thumbnail shows the export
     {export_name}."; edited and exported: "Edited and exported. The thumbnail shows the export
     {export_name}."; exported only: "Exported. The thumbnail shows the export {export_name}.".
     Doc comment naming ADR 0030 K-Q143 and T572; re-exported in `lib.rs` beside
     `edit_marks_hover_text`. Where a cell draws the export (point 7), its marks' hover text is
     this one with the picture's file name (`path.file_name()`, lossy); the cases without an
     export mark (which a cell showing an export does not have) give `edit_marks_hover_text`'s
     text, so the `match` is whole; otherwise `edit_marks_hover_text` as today. The hover text is
     over the marks, so with Edit Marks on Thumbnails off nothing names the export: the owner's
     decision (K-Q150).
  9. **Not changed:** the preview, the compare and the loupe's own placeholders (they show the
     original until Shift+R, K-Q143); Rating, label, Delete and Rotate (they act on the original,
     K-Q147); the hidden exports (T420, T569).
- **Tests to add:**
  - `editor_files.rs`: `thumbnail_export`: a confirmed export is given (with its subfolder in
    `relative`); `Unread`, `Absent` and a value naming another file give none; with two programs
    whose exports are both confirmed, the first program's; the first program's export unconfirmed
    and the second's confirmed: the second's; a value differing only in case or with spaces
    around it is confirmed (as `export_link`).
  - `thumbs.rs`: `changed_pictures` names an added, a removed and a changed entry (path, and
    `modified` alone), not an equal one, in ascending order.
  - `shell_text.rs`: the three hover texts with a file name.
  - `main.rs`, `cell_picture`: the export's live texture when ready; the original's live texture
    while the export's is requested or failed; the export's stored texture before the original's
    stored one with an Offline mark; no export: today's results unchanged.
  - `main.rs`, a folder tab (files on disk, the DxO PhotoLab profile with the export rule
    `{base}_DxO.jpg` and a second program with `Exports\{base}_DxO.jpg`; the preserved values
    stored in the metadata cache as the T420/T421 tests store them): `IMG_1.ARW` with
    `IMG_1_DxO.jpg` (value `IMG_1.ARW`) and `IMG_3.ARW` with `Exports\IMG_3_DxO.jpg` (value
    `IMG_3.ARW`): `export_pictures` holds both originals' indexes with the exports' paths; an
    answered export thumbnail is drawn in the original's cell (through `draw_grid`, as the
    thumbnail tests draw a frame) and the hover text names the export; `IMG_2.ARW` whose export's
    value is unread or absent has no picture.
  - The same tab with Show Exports on Thumbnails turned off through `Command::ExportsOnThumbnails`
    (T571), with Show Exports as Own Images on, and with no profile active: `export_pictures` is
    empty and the cells draw their own pictures.
  - The export's file removed and the folder listed again (`forget_editor_files`): the picture is
    gone and the cell draws the original's texture. The export's `modified` changed: its entry is
    asked for again.
  - An export answered with an error: the cell draws the original's texture, `message` is
    unchanged, and no request for it follows while the cell stays in view and its picture does
    not change.
  - A turn of `IMG_1.ARW` (`follow_orientations` with its path) forgets the original's own entry
    and not the export's; an orientation change of `IMG_1_DxO.jpg`'s path forgets the export's.
  - The export removed and listed, then written again and listed: the worker's kept picture of
    its path is forgotten (`forget_path` called for it), so the new one is made.
  - Before the export's answer the cell draws the original's texture (K-Q144).
  `docs/test-inventory.md`: the `rawstride` row and T572 at the top.
- **Not in this task:** a catalog tab (T573). Known limits for Done (the reviewer writes them):
  an export in a pattern subfolder written again shows its new picture only at the next listing
  of the folder (a watch event in the folder itself, Reload Folder), since the watcher does not
  list subfolders; an export listed while the editing program is still writing it keeps the
  picture made then until a later watch event brings a new modification time (the hand check
  exports, waits, and then looks). With several programs' exports the thumbnail shows the first
  program whose export is confirmed, while Shift+R shows the first program's linked export: the
  owner's decision (K-Q151), so it goes to `known-limits-accepted.md`.
- **Rules:** `AGENTS.md`; `README.md` (rule 13 for the hover text, rule 14). No `unwrap`,
  `expect`, `panic!` or unchecked indexing outside tests. No disk access per frame: the names are
  read only where `editor_files_index` reads them, and `update_export_pictures` runs only when
  `exports_stale`.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0030 K8c, second of T571 → T572 → T573). Waits for the cold reads, the chain review and T571 |
| 2026-12-14 | Blocked | Cold read: doable; the routing by path works with the worker as it is (requests carry the tab's path, the visible span holds the original's index, a refused request stays requested and is asked for again); the trigger reaches every case before drawing; Opus kept. Corrected: `load_tab`'s no-tab branch and the constructor; `export_grid` carried with `thumb_grid`'s moves and always `thumb_files.len()` long; `forget_path` for every old and new picture path that changes (an export deleted and written again, a file that came back); `follow_orientations` forgets an export's entry when its own orientation is read; a `Ready` export without a texture and an `Ok` without an image fall through to the original; a failed export does not show its stored picture (also for T573); the `cell_picture` and `paint_cell` test calls named as changed; the hover text's whole `match`; the failed-export test stays in view. Accepted and said: the hover text is over the marks, so with Edit Marks off nothing names the export; a rewritten export shows the original until the new picture is made; the filmstrip exists in the preview only |
| 2026-12-14 | Blocked | Chain review: see T571's log; corrected as noted there. The owner decided K-Q150 (the export shown also with Edit Marks off) and K-Q151 (the first program whose export is confirmed), so point 8 and the known limits now cite them |
| 2026-12-14 | Open | T571 done |
| 2026-12-14 | Ready for review | All points under What done; 13 new tests. `check.ps1` all OK: 4471 passed, 144 ignored, 0 failed; no clippy warnings. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD a38f87e6c0a2484ea39fc136b205916357829c2d; Tested state: files e0d70d8d5893f7adf602e1628b64cc634135f70f7d91a4006db98d3838b9d237 (unchanged during the run). Existing test calls given the new argument and answer: the five `cell_picture` tests in `catalog_thumbnail_cells` (one of them the `paint_cell` test) and the `crate::cell_picture` call in a catalog test. Not hand-checked in the running program |
| 2026-12-14 | Done | Review: points 1–9 are there as written. `thumbnail_export` takes the first confirmed export in program order; `changed_pictures` as named; `update_export_pictures` runs from `follow_hidden_exports`, is empty unless a profile is active, the setting is on and exports as own images is off, skips hidden exports and catalog tabs, forgets the grid entry, the texture and the worker's picture of the old and new path of each changed index. `export_grid` follows `thumb_grid` in the constructor, both branches of `load_tab`, `active_changed` (carried with `thumb_grid`'s moves, as the textures and pictures) and `forget_not_in`; `follow_orientations` forgets an export's entry by its resolved path. The requests go with the original's index after its own, skipping offline cells; `thumbs_waiting` looks at both grids. An answer with the export's path goes to `take_export_thumbnail` (a line on standard error, no message); one whose path is neither the export nor the tab's file is dropped, safe since both loops request the tab's own path. `cell_picture` follows point 7's order; the hover text names the export only where it is drawn. The `forget_path` of every new picture at `load_tab` costs nothing, since `set_generation` empties the worker's cache there anyway. The 13 tests cover the list, plus a late answer after the toggle and the pictures moving with their originals; the six existing calls changed mechanically. Only the named files changed. No extra code review (one crate, five code files, §8 point 3). The reviewer's `.\tools\check.ps1`: all OK, 4471 passed, 144 ignored, 0 failed, no clippy warnings; same tested state as the agent's run. Leftovers: the export listed while still being written and the subfolder export written again to `known-limits.md`, "Exports on thumbnails"; the thumbnail and Shift+R showing different programs' exports (K-Q151) to `known-limits-accepted.md`, "Editor profiles". CHANGELOG: an Added line. T573 Open |
