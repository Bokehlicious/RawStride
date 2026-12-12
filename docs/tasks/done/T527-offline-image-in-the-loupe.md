# T527. An offline image in the loupe: the enlarged thumbnail and a text — Done

- **Why:** ADR 0030 K-Q90, K-Q109 and K-Q110 (owner, 2026-12-09 and 2026-12-11). In the loupe an
  image on a disk not connected shows its stored thumbnail enlarged with a text that the disk is
  not connected (or not unique, for a disk that several connected drives claim). This task, the
  fourth of chain 1, does the loupe's image area, its status bar, its requests and its stepping.
  The compare view, the inspector and the editor-file reads are T528.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/catalog_text.rs`,
  `crates/rawstride/src/loupe_text.rs`, `crates/rawstride/src/lib.rs` (exports only),
  `docs/glossary.md` (only if "Not unique" is missing), `docs/test-inventory.md`.
- **Model:** Opus — the loupe's drawing, its status gate and a second texture source.
- **Looks like:** the loupe's Missing image (`draw_image_area` near 14949; `shown.missing` near
  14964, 15092, 15133 draws `missing_image_text` in the centre and returns, with no picture). An
  offline image is drawn the same way and in the same place with `offline_image_text`, **and**
  with the stored thumbnail scaled up under the text (new drawing: the loupe draws no stored
  texture today), fitted into the image area as `paint_cell` fits it into a cell (near
  18517–18521: aspect kept, centred).
- **What:**
  1. **The design (decided here).** The view core keeps the offline paths in its list, so the tab's
     positions and the core's stay the same (`open_loupe_core`, `sync_visible_preview`,
     `loupe_move` and the other `core.go` and `set_files*` calls, near 5567–5628, 4925, 8296, are
     **not changed**). The core tries to load the made-up path in a worker thread and fails
     (no network, no wait: T525's path test shows it); the failure arrives a few frames later,
     and until then the frame is `Preparing` and hands back the previous image's `last_draw`.
     That is why the loupe never trusts the core's frame for an offline image: it asks the tab.
     The prefetch of an offline neighbour fails the same way and is harmless. `mark_missing`
     ignores the path (T525's guard; `preview_missing` near 4060–4080 calls it once).
     **Types (in the library, not the binary):** `OfflineKind { NotConnected, NotUnique }` in
     `catalog_tab.rs`, exported in `lib.rs`; `CatalogSearch::offline_kind(&self, path: &Path) ->
     Option<OfflineKind>` is `Some` for a path in `offline` (T525) and `NotUnique` when
     `known[path].volume_key` is in `not_unique`; no code outside `catalog_tab.rs` reads `offline`,
     `not_unique` or `known` for this. In `main.rs`, `fn offline_current(&self) ->
     Option<OfflineKind>` is `tab.files.get(tab.current)` (when `tab.position()` is `Some`,
     `browse.rs` near 598) asked of `search.offline_kind`; the tab's path is the same key as
     `offline` and `known` (an absolute path stays as it is under `resolve_path`, near 17166).
  2. **Why an image is not unique (K-Q110).** `CatalogFiles` and `CatalogSearch` get
     `not_unique: HashSet<String>` (volume keys). `run_query_with` (`catalog_query.rs`, T525) builds its
     letters map with a `filter_map` that drops every state but `Connected`; the `letters` and
     `connected` it uses stay exactly as they are (a `Conflict` key stays out of both), and the
     same pass also collects the keys whose `root_state` is `Conflict`, returned in `CatalogFiles` (not
     in the answer's tuple, so `QueryAnswer`, the tuple's users near `main.rs` 4725 and the
     tests do not change). `Tab::load_catalog_files` copies and clears it.
  3. **Drawing (`draw_image_area`, `ImageAreaShown` near 14838, two construction sites near 14564
     and 14612).** `ImageAreaShown` gets `offline: Option<OfflineShown>` (a `Copy` struct: the
     kind and a reference to the stored texture); the held side near 14612 sets `None` for now
     (T528). When it is `Some`: the core's picture is not drawn (not `textures.paint`, so
     `last_draw` cannot show), the crop, focus and clipping overlays (`image_shown &&`), the
     adjustment marks (near 15092) and the rating badge (near 15109) are not drawn, and the
     centre texts "Preparing…" and the core's error (near 15133–15165) are not drawn. The stored
     thumbnail is drawn scaled; then `offline_image_text(kind)` ("This image's disk is not
     connected." / "This image's disk is not unique.") and, with no stored thumbnail (K-Q109),
     `offline_no_thumbnail_text()` "No thumbnail." under it; the function returns `rect.max.y`
     as the Missing branch does (`line_bottom`). Texts are in `catalog_text.rs`, exported in
     `lib.rs`.
  4. **Requests that read the core's path (`main.rs` near 14673–14691, 14770–14776).** The crop
     and focus-point requests (`editor_crop_request`, `focus_point_request`, which take
     `frame.path`, the core's made-up path), and the export-marks push (`shown_export` when
     `show_export` is on) are not made when `offline_current()` is `Some`. The statistics, histogram,
     metadata-notice and rating-summary lines (near 14735–14800) are not made from the failed
     frame either.
  5. **The stored texture for the current image.** `stored_textures` (near 2292) is keyed by the
     tab's file index and asked and polled only by `draw_grid` and `draw_filmstrip`;
     `update_stored_textures` (near 18425) evicts everything outside the `keep` it is given and
     the reader's `try_recv` is one shared queue, so **there is exactly one poll per frame**, with
     `keep` the union of the filmstrip's (or the grid's) range and the current index. With the
     filmstrip hidden (it is a bottom panel drawn before `draw`) the loupe makes that poll with
     the current index alone. `request_loupe_stored` is `request_stored_thumbnails(&[index], ctx)`
     (near 7548), which already asks once per generation. The request is **not** behind
     `thumbnail_gate` (`preview.rs` near 39: the gate is the file's own load's, and `Preparing`
     pauses it). It is made with the filmstrip hidden, marks-only with the image unmarked, and
     with the index outside the strip's range. The clears of `stored_textures` (near 4405, 7191,
     the remap near 5481 in `clear_stored_thumbnails` and `set_stored_thumbnail_generation`) stay
     as they are.
  6. **The status bar (`main.rs` near 14741–14799, `loupe_text.rs`).** For an offline current
     image: `offline_loupe_status_text(name, position, shown, total)`, one template "<name> ·
     Offline · <position>" with the position made by the existing `position_text(pos, shown,
     total)` (`loupe_text.rs` near 168: "3 / 12 (of 31)"), taken from the tab (`tab.position()`,
     the visible count and the tab's total), not from `frame.path`, `frame.pos` or
     `frame.count`; no zoom, source or anchor part. The core's `status_line` (near 14768) is not
     used for it.
  7. **Stepping.** From a connected image to an offline one and back, Next, Previous, First, Last
     and a filter change keep the tab's current image and the picture drawn in step. A held key
     (`step_allowed`, `lib.rs` near 458, blocked while `last_frame_status` is `Preparing`) waits
     for the failure to arrive once per offline image and is not blocked after the `Error`; the
     test shows both.
  8. **The compare view's held side, until T528.** `hold_in_second_core` (near 10379) does not
     load an offline path: it returns before `shown_export` and calls `second_core.set_files(
     Vec::new(), 0)` and sets `held_shown_path = None` (the rest of the held side, its drawing
     and text, is T528). So a compare opened on an offline current image does not make the
     second core load the made-up path, and `held_shown_path` is not stale when a connected
     image is held next. The held side's `ImageAreaShown.offline` is `None`; a test shows that
     `..shown` does not copy the current side's `offline` to a connected held image.
  9. **The tab re-queried under the loupe.** The query runs again while the loupe is open on an
     image (the disk is connected, or a connected image's disk disappears): the loupe's current
     image, the core's list and `stored_textures` follow the new paths and the loupe draws the
     image as it now is; a test for each direction.
  10. **Glossary.** `docs/glossary.md` gets "Not unique" (a disk that several connected drives
     claim) if it lacks it; the report says whether any term was added.
- **Tests to add** (the harness exists: `draw_frame_with_input` near 25446 draws `loupe.draw`,
  with `Window::new`, `until(...)` and `SearchWindow::before_first_catalog_grid`; the new part is
  calling `draw_image_area` with hand-made frames):
  - `draw_image_area` with a hand-made `Frame`: `Status::Preparing { indicator: true }` with
    `draw: Some(..)`, an `Error` frame and a `Ready` frame, each with `offline: Some(..)`: no mesh
    with the core's texture id, no adjustment marks, no rating badge, no "Preparing…" or error
    text; the stored thumbnail's rectangle is the fitted one (aspect kept, centred, as
    `paint_cell` fits) with the text over it; a `NotUnique` image the "not unique" text; with no
    stored thumbnail the text and "No thumbnail."; the returned `line_bottom` is `rect.max.y`;
  - through the real worker: an offline current image reaches `Error` and nothing from the core's
    frame is shown; the status bar is not "No folder open" for a tab of only offline images
    (a disconnected disk's folder) and the stored thumbnail is requested;
  - a mixed tab (connected, offline, connected): Next, Previous, First, Last and a filter change
    keep the tab's current image and the drawn picture matching, the status bar's name and
    position are the tab's; a held Next over connected, offline, offline, connected images is
    blocked only while the frame is `Preparing`;
  - the stored thumbnail is requested and kept with the filmstrip hidden, marks-only with the
    image unmarked, and outside the strip's range, **and the strip's own textures survive the
    frame** (the single union poll); no duplicate request;
  - no `exif`, `metadata`, `histograms`, crop, focus or `shown_export` request and no
    `mark_missing` for the offline current image in the loupe, with Show Crop, Focus Point and
    Show Export on; the R key (RAW or JPEG) on an offline image does nothing harmful; a compare
    opened on an offline current image does not crash and the held side is as before (T528 draws
    it);
  - `offline_current` is `None` when the tab has no position (nothing visible); a key in both
    `offline` and `not_unique` is `NotUnique`;
  - `run_query` with an injected drive list in which two drives claim a key: `not_unique` holds
    it and the other disks' keys are not in it; a `Conflict` key with no hits; `Conflict` and a
    disconnected disk in one answer (the test near `catalog_query.rs` 433 still holds);
    `load_catalog_files` clears it on the next answer;
  - the disk connected again (and the reverse: a connected image's disk gone) and the query run
    again **while the loupe is open on the image** (point 9): the loupe draws the image as it now
    is, the status bar and the stored texture follow;
  - a compare opened on an offline current image: `second_core` is emptied, `held_shown_path` is
    `None`, and holding a connected image afterwards loads it;
  - the tests use `run_query_with(.., true)` (T525's switch is off for the program);
  - the texts, and `offline_loupe_status_text`.
- **Not in this task:** the compare view, the inspector, `image_edits`, `preview_paths`, the
  editor-file reads and Go to Folder (T528); refusing commands (T529).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14 (texts from `catalog_text.rs` and
  `loupe_text.rs`; English; the loupe's own drawing, no egui default widget).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (K-Q90, K-Q109, K-Q110); waits for T526, its cold read and the chain review. Made from the cold read of the first T526 (the loupe does not draw a stored texture for a Missing image today; the status gate; the held image; the inspector) |
| 2026-12-11 | Blocked | Cold read (fresh agent): not doable as first written (dropping offline paths from the core's list breaks every position). Rewritten: the core's list is unchanged and the loupe asks the tab; the compare view, the inspector, `image_edits`, `shown_export` and Go to Folder move to T528 |
| 2026-12-11 | Blocked | Cold read of the rewritten text (fresh agent): the design is sound; fixed: `OfflineKind` and `offline_kind` are in the library (`catalog_tab.rs`), not the binary; a point for the crop and focus requests and the export push; one union poll for the stored textures (a second poll would evict the strip's); the core's failure arrives a few frames later and `last_draw` shows through `Preparing`, so the loupe ignores the frame; the status text has a format and its counts; the glossary; tests with hand-made frames, a held-key test, the poll-thrash test and the interim compare case |
| 2026-12-11 | Blocked | Chain review (fresh agent): `hold_in_second_core`'s early return, the tab re-queried under an open loupe (both directions), `letters` and `connected` stay without `Conflict` keys, and the switch `LIST_OFFLINE_IMAGES` (T525) added
| 2026-12-12 | Open | T526 is Done; the cold reads and the chain review are noted above. Set Open |
| 2026-12-12 | Ready for review | The loupe uses the catalog thumbnail and disk status, shares thumbnail polling with the filmstrip, and keeps the selected catalog image across disk changes. Eight tests added. All checks OK with four test threads and the process locale set to C. 4096 passed, 139 ignored, 0 failed.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD bbaa9c4349cd990d71c1c78207139778707c869f<br>Tested state: files f39c38ab28378d83a2da17321cd41aace0d85ddfd17b7eeaa100e85799bad3f7<br>Tested state at end:<br>Tested state: HEAD bbaa9c4349cd990d71c1c78207139778707c869f<br>Tested state: files f39c38ab28378d83a2da17321cd41aace0d85ddfd17b7eeaa100e85799bad3f7<br>Tested state: unchanged during the run |
| 2026-12-12 | Done | Review (reviewer): the diff follows points 1–10 and only the named files changed. One poll per frame holds: the filmstrip polls when it is drawn, else the loupe, each with the current index in `keep`. `load_catalog_files` finds the current image again by volume key, folder and name only when the old or the new path is offline, so nothing changes with the switch off. **Fixed by the reviewer with the owner's yes (2026-12-12):** `offline_image_text` was drawn straight on the enlarged thumbnail (light grey, hard to read on a bright picture; the task named no plate); it now has the dark plate of the other texts over an image (`SIDE_TEXT_PLATE`), none without a thumbnail, and the drawing test checks it. Recorded in ADR 0030 K-Q90. `.\tools\check.ps1` after the fix: all seven steps OK, 4096 passed, 0 failed, 139 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD bbaa9c4, files 7fb3f114…). Before the fix one run of two failed in `rating_a_deleted_raw_from_a_folder_leaves_its_sidecar_bytes_unchanged`, a known unstable test that T527 does not change: the message is in `known-limits.md`, "Tests that fail now and then". No extra code review (one crate, seven code files). Leftover: with an offline current image the compare view asks for no crop or focus point for a connected held image → T528 point 2. Switched off for the user until T529, so no `CHANGELOG.md` line and no hand check. T528 set Open |
