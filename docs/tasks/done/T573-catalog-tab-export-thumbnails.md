# T573. ADR 0030 K8c: the finished picture as the thumbnail in a catalog tab, offline too — Done

- **Why:** ADR 0030 K-Q137, K-Q142, K-Q145, K-Q146 (§5.9; owner, 2026-12-13 and 2026-12-14). In a
  catalog tab an original's cell shows its confirmed export's picture, as T572 makes a folder tab
  do, from the catalog's links (T566–T568), never from the disk. An image on a disk not connected
  shows the export's thumbnail stored in the catalog (the export is an indexed image with its own
  stored thumbnail, K-Q137); an export not yet indexed gives the original's thumbnail. This is
  K8c's last task; with it the owner hand-checks K8c against §5.9's walkthrough (without its
  sentence on "Filter…"). The chain: T571 (the setting) → T572 (the folder tab and the cell) →
  T573 (this task), each Blocked until the one before is Done.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/editor_files.rs`, `crates/rawstride/src/catalog_thumbs.rs`,
  `crates/rawstride/src/thumbs.rs`, `crates/rawstride/src/lib.rs` (the re-exports only),
  `crates/rawstride/src/catalog_shell.rs` (one test literal, point 5), `docs/test-inventory.md`.
- **Model:** Opus — two background readers answering into the same cells, the catalog tab's
  offline and Missing states, in the shell's largest file and five code files.
- **Looks like:** the catalog tab's cells as they are (`paint_cell` through `cell_picture`, in
  the contact sheet and the filmstrip, with T572's export inputs); nothing new is drawn.
- **What:** (find functions by name; line numbers move)
  1. **Where the stored picture is** (`thumbs.rs`): T572's `ExportPicture` gets `pub stored:
     Option<StoredName>`, with `pub struct StoredName { pub volume_key: String, pub folder:
     String, pub file_name: String }` (derive `Clone, Debug, PartialEq, Eq`) beside it; a folder
     tab's pictures have `stored: None`. `changed_pictures` compares it too. `StoredName` is
     added to `lib.rs`' `pub use thumbs::{…}`.
  2. **The catalog's confirmed export** (`editor_files.rs`): `pub fn
     catalog_thumbnail_export(known_folder: &str, volume_key: &str, image_name:
     &str, links: &[HitLink], programs: &[ExternalProgram]) -> Option<ExportPicture>`: the links
     of programs with an active profile (`active_program_names`, as `catalog_matches`), in
     `link.position` order, the first with an `export_file` whose `catalog_export_link(hit,
     image_name)` is `ExportLink::Confirmed` (K-Q142: never an unread or absent value, so an
     export not yet indexed gives none, K-Q145). From it: `path` is the export's path relative
     to the original's folder (the `export_file` split at `'\\'`, as `catalog_matches`'
     `found_file` splits it); the caller joins it (point 3); `modified` is
     `link.export_mtime_ns` through `time_from_ns`; `stored` is `Some(StoredName { volume_key,
     folder, file_name })` with the folder and name from
     `rawstride_catalog::export_location(known_folder, export_file)` (as
     `catalog_hidden_exports` gets them). Doc comment naming ADR 0030 K-Q142, K-Q145 and T573;
     added to `lib.rs`' re-export beside `catalog_matches`.
  3. **The pictures of a catalog tab** (`main.rs`, T572's `update_export_pictures`): for a tab with
     `catalog`, the same three conditions as T572 point 3 (a profile active,
     `exports_on_thumbnails` on, `exports_as_images` off); then for each tab file that is not in
     `exports_hidden` and not in `search.missing` (K-Q140), with its `known` entry and its
     `links` in the `CatalogSearch`: `catalog_thumbnail_export(&known.folder,
     &known.volume_key, &known.file_name, links, programs)`, its `path` then replaced by
     `export_path(original, &path)` (`main.rs`, T421), as `preview_paths` makes a catalog tab's
     export path (T568). An offline original gets its picture too (only `stored` is used for
     it, point 5). Nothing is read from the disk and `editor_files_index` is not called
     (K-Q136).
  4. **The live picture of a connected image:** the request loops of `draw_grid` and
     `draw_filmstrip` (T572 point 5) already request the export's path for a catalog tab's index
     whose original is not offline (each loop's own offline check, T572 point 5); the export lies on the same volume, so
     an offline original never has its export requested from the disk. **K-Q145 for a connected
     image (owner, 2026-12-14, ADR 0030 §5.9):** a connected image in a catalog tab shows the export as its original is shown there today: the live thumbnail when
     made, the stored one until then; offline, the stored one only. The event routing
     (`poll_thumbnails`, T572 point 6) applies: an export's event never calls `mark_missing` or
     `clear_missing` (an unreadable export does not mark its original Missing; K-Q146: the
     original's thumbnail and a line on standard error).
  5. **The stored pictures** (`catalog_thumbs.rs`, `main.rs`):
     - `CatalogThumbnailRequest` gets `pub export: bool`, and the answer carries it (`type Answer
       = (u64, usize, bool, Rgb8)`; `try_recv`'s filter takes the 4-tuple), so an answer for an
       original and one for its export at the same index are told apart. The reader is not
       changed otherwise: an export without a stored thumbnail (`Ok(None)`) gives no answer
       (K-Q145).
     - New app fields `stored_export_textures: HashMap<usize, egui::TextureHandle>` and
       `stored_exports_asked: HashSet<usize>`, by the original's index, empty in the app's
       constructor literal, and cleared and carried wherever `stored_textures` and
       `stored_thumbnails_asked` are (`clear_stored_thumbnails`,
       `set_stored_thumbnail_generation`, `load_tab`, `active_changed`'s `carried_map`).
     - `request_stored_thumbnails` is not changed except for `export: false` in its literal. A
       new method `request_stored_exports(&mut self, indexes: &[usize], ctx)`, called right after
       it in `draw_grid` (with `visible_files`) and `draw_filmstrip` (with `keep_files`) only, not
       from `request_loupe_stored` (the preview never draws an export, point 7); it returns at
       once when `self.catalog.thumbnail_reader()` is `None`, as `request_stored_thumbnails`
       does; an index with a
       picture whose `stored` is `Some`, that is not in `stored_exports_asked` or
       `stored_export_textures`, and whose `export_grid` state is not `Ready` (else the answer
       would be dropped and asked for again every frame, as the original's request skips a
       `Ready` `thumb_grid`), is asked for with its `StoredName` and `export: true`.
     - `poll_stored_thumbnails` / `update_stored_textures`: an answer with `export: true` goes
       to the export's maps, with the same keep rule; `stored_thumbnail_image`'s "not when the
       live one is ready" is checked against `export_grid` for it. `update_stored_textures`
       takes both texture maps, both asked sets, `thumb_grid` and `export_grid`, `keep`, answers
       of type `(u64, usize, bool, Rgb8)` and `ctx`; `poll_stored_thumbnails` passes the
       export's maps beside the original's. Its texture name is
       `catalog-export-thumbnail-{generation}-{index}`.
     - When `changed_pictures` names an index (T572 point 3), its stored export texture and
       asked mark are dropped too, so a changed `stored` is asked for again. (Every catalog
       answer is applied through `load_tab`, which starts every map anew; `changed_pictures`
       matters at `active_changed`, the toggles, Settings Save and a Missing mark set or
       cleared.)
     - **Existing tests changed mechanically** (asked for here, not a weakening, rule 5): the
       `CatalogThumbnailRequest` literals and answer tuples in `catalog_thumbs.rs`' tests and in
       `catalog_shell.rs`' `turning_off_the_shell_stops_the_thumbnail_reader`, and the calls of
       `update_stored_textures` in `main.rs`'
       `offscreen_stored_textures_and_answers_can_be_requested_again` and
       `a_dropped_answer_and_an_offscreen_request_without_an_answer_can_be_retried`, get
       `export: false`; what they check does not change. Name them in the report.
  6. **The cell** (T572's `cell_picture`): the export's `stored` input is now
     `stored_export_textures.get(&index)` in `draw_grid` and `draw_filmstrip`; the order of T572
     point 7 holds, so an offline cell shows the export's stored picture when there is one, the
     original's otherwise (a Missing original has no picture, point 3), and an export whose live
     thumbnail failed shows the original's (T572 point 7). The hover text names the export (T572
     point 8) when the cell draws either of the export's pictures.
  7. **The preview stays the original's** (K-Q143): `offline_loupe_sides`, the loupe's offline
     placeholder (`stored_textures.get(&index)` where the offline preview is drawn) and the
     compare keep using the original's `stored_textures`; say so in a comment there.
  8. **Edge cases** (K-Q140, K-Q146), shown by the tests, no code of their own: an export deleted
     or Missing gives no confirmed link after the next check and the tab's next query (its
     `export_preserved` is `None`), so the original's picture comes back then; an export written
     again shows its new picture when a new query brings a new `export_mtime_ns`; a confirmed
     export that is itself a hit is hidden (T569) and shown under its original.
- **Tests to add** (in `main.rs`' catalog tab tests with the `SearchWindow` fixture; records,
  links and preserved names written as T569's tests write them, the stored thumbnails with
  `stored_loupe_thumbnail` (a `Change::SetThumbnail`), in a folder of their own with a
  `CatalogKind::Folder` tab; the DxO PhotoLab profile with the export rule `{base}_DxO.jpg` and a
  second program with `Exports\{base}_DxO.jpg`; files on disk copied from the fixture's sample):
  - `editor_files.rs`: `catalog_thumbnail_export`: a confirmed link is given; an absent value, a
    `None` value and a value naming another file give none; with two programs both confirmed, the
    one with the lower `position`; a program without an active profile is skipped.
  - `thumbs.rs`: `changed_pictures` names an index whose `stored` changed.
  - `catalog_thumbs.rs` (or `main.rs`): `update_stored_textures` puts an answer with `export: true`
    in the export's map and one with `false` in the original's, for the same index.
  - A connected catalog tab with `IMG_1.ARW` and its confirmed `IMG_1_DxO.jpg`: the picture's path
    is the export's and its `stored` names the export's row; the cell draws the export's stored
    texture until the export's live thumbnail is ready, then the live one; the hover text names
    `IMG_1_DxO.jpg`.
  - `IMG_3.ARW` with `Exports\IMG_3_DxO.jpg` (K-Q142, a subfolder): the same, `stored` with the
    subfolder in `folder`.
  - Offline (the original and its export on the fake volume key, as T569's offline test, answered
    through `answer_catalog_with_offline`): the cell draws the export's stored texture; no live
    request is made for either path; the offline preview's placeholder is still the original's
    stored texture.
  - The export indexed without a stored thumbnail: the cell draws the original's.
  - An export whose value is `""` or never read: no picture; the original's own.
  - `IMG_1.ARW` marked Missing (`Change::SetMissing`) and the tab reloaded: the export is a cell
    of its own (T569) and draws its own picture; no original cell shows it.
  - A live export event answered with `ThumbError::Unreadable`, the export having a stored
    thumbnail: the original is not marked Missing, the cell draws the original's picture, not the
    export's stored one, and `self.message` is unchanged.
  - The export's live thumbnail ready: no stored export request follows in later frames.
  - The loupe on an offline original (`request_loupe_stored`): no stored export request.
  - Show Exports on Thumbnails turned off and on again in the open tab (no new query): the
    export's stored entry is asked for again and drawn.
  - Show Exports on Thumbnails off, Show Exports as Own Images on, or no profile active: no
    picture in the catalog tab.
  `docs/test-inventory.md`: the `rawstride` row and T573 at the top.
- **Not in this task:** the rows of "Filter…" on exports (`backlog.md`, "Searching on exports");
  a catalog tab following the index by itself (it follows at its next query, as every catalog
  value does). Known limits for Done (the reviewer writes them): an export written again or
  deleted while a catalog tab is open shows only after the next check and the tab's next query
  (K-Q146, as T569's marks); the export's stored thumbnail is the catalog's size, so before the
  live one is made, or offline, a large cell shows a softer picture, as an offline original does;
  a stored answer in flight when the cell's picture changes in the open tab (Settings Save
  changing which program's export comes first) keeps the old export's stored picture until the
  tab's next query or switch; with the catalog turned off while a catalog tab is open, the tab
  keeps showing the exports from its last answer until its next query, as its hidden exports and
  marks do (T569).
- **Rules:** `AGENTS.md`; `README.md` (rule 13: the hover text is T572's; no new text here). No
  `unwrap`, `expect`, `panic!` or unchecked indexing outside tests. No disk access per frame and
  none for the pictures: everything comes from the catalog's answer.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-14 | Blocked | Added (ADR 0030 K8c, last of T571 → T572 → T573; written first, §6). Waits for the cold reads, the chain review, the owner's answer on point 4's reading of K-Q145, and T572 |
| 2026-12-14 | Blocked | Cold read: the fields exist as named (`EditorLink`'s through `hit.link`); `export_location` is reachable from `editor_files.rs`; the offline preview and compare use the original's `stored_textures`. Corrected: the stored export request skips a `Ready` export (it would be asked for every frame), in a method of its own called by the cells only, not by `request_loupe_stored`; a failed live export shows the original's, not the export's stored picture (T572 point 7 corrected to match); the constructor literal; the existing tests changed by the new field named, and `catalog_shell.rs` added for one; stored thumbnails in tests through `stored_loupe_thumbnail`; a Missing cell never has an export picture (point 6); a new query starts every map anew through `load_tab`, so the changed-`modified` test is replaced by a toggle in the open tab. Noted as a risk: T569's and the `sample-alder_DxO` catalog tests now make export requests with the setting on by default; they should hold |
| 2026-12-14 | Blocked | The owner confirmed point 4's reading of K-Q145 (a connected image shows the export as its original is shown in a catalog tab; offline only the stored one); written into ADR 0030 §5.9's K-Q145 row |
| 2026-12-14 | Blocked | Chain review: see T571's log; corrected as noted there |
| 2026-12-14 | Open | T572 done |
| 2026-12-14 | Ready for review | Catalog cells show confirmed exports using stored and live thumbnails. Six tests added. Ordinary Windows check all OK (4477 passed, 144 ignored by default, 0 failed). Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD b24101c46af4ad675520257057d10a8a77e8a827<br>Tested state: files 7636744bb8d14f93cbc8c0a71d2b51b80a367fe01209b5a30f53289eaf35d93d<br>Tested state at end:<br>Tested state: HEAD b24101c46af4ad675520257057d10a8a77e8a827<br>Tested state: files 7636744bb8d14f93cbc8c0a71d2b51b80a367fe01209b5a30f53289eaf35d93d<br>Tested state: unchanged during the run |
| 2026-12-14 | Done | Review: points 1–8 are there as written. `StoredName` and `ExportPicture.stored` (folder tabs `None`), compared by `changed_pictures`; `catalog_thumbnail_export` takes the lowest-`position` confirmed link of an active profile, its path split at `\` and its stored row from `export_location`; `update_export_pictures` checks the three conditions first, then for a catalog tab skips hidden and Missing files and builds the pictures from `known` and `links` only, offline originals included, no disk access. `CatalogThumbnailRequest.export` and the 4-tuple answer; `stored_export_textures` and `stored_exports_asked` cleared and carried beside the original's maps (constructor, `clear_stored_thumbnails`, `set_stored_thumbnail_generation`, `load_tab`, `active_changed`); `request_stored_exports` called after `request_stored_thumbnails` in `draw_grid` and `draw_filmstrip` only, skipping a `Ready` export; `update_stored_textures` routes by `export` with the same keep rule and the export's texture name; `changed_pictures` drops the stored export texture and asked mark; `export_cell` passes the stored export texture; K-Q143 comments at the offline preview and compare. Existing tests changed mechanically (not named in the agent's row): the `CatalogThumbnailRequest` literals and answer tuple in `catalog_thumbs.rs`' tests, the literal in `catalog_shell.rs`' `turning_off_the_shell_stops_the_thumbnail_reader`, and the `update_stored_textures` calls in the two `main.rs` tests the task names; what they check is unchanged. Six tests: the listed cases are gathered in three catalog tab tests plus one each in `editor_files.rs`, `thumbs.rs` and `main.rs`; the connected cell's order and the toggle are checked through `cell_picture` (the function `paint_cell` draws from) rather than the drawing, the offline cell and the loupe through the drawing; the unreadable export is made by deleting the file (`ThumbError::Unreadable`). Reviewer's `check.ps1` all OK: 4477 passed, 144 ignored, 0 failed; no clippy warnings; same tested state as the agent's run (HEAD b24101c, files 7636744b…). `docs/test-inventory.md`: the reviewer restored the T569 count in the Windows note. Leftovers: the four known limits of "Not in this task" in `known-limits.md`, "Exports on thumbnails (ADR 0030 K8c)". `CHANGELOG.md`: the K8c Added line now names catalog tabs and offline images. K8c awaits the owner's hand check against §5.9's walkthrough |
| 2026-12-14 | Hand-checked | The owner hand-checked K8c against ADR 0030 §5.9's walkthrough (without "Filter…"), in folder and catalog tabs, connected and offline: passed. Point 8 (a turn not seen on a cell showing its export) as K-Q147 decided, but confusing: the owner decided a status line text (ADR 0030 K-Q147, 2026-12-14), T574. Point 14 (an export saved again kept its old picture until F5) seen once, not again when retried; `known-limits.md` under K8c. The original's file name under a cell showing a JPEG export reads as wrong: a badge with the export's file type, `backlog.md` |
