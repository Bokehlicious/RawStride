# T519. The catalog's thumbnails shown, and their size on the page Catalog — Done

- **Why:** ADR 0030 K-Q88, K-Q89, K-Q100 and K-Q104 (1) and (5) (owner, 2026-12-09 and
  2026-12-11). T516 stores the catalog's thumbnails in `thumbnails.sqlite`, T517 and T518 fill it.
  This task shows them: in a catalog tab at once, before the file's own thumbnail is ready, and in
  the Missing tab, where the file is gone and today only the word "Missing" is drawn. The page
  Catalog shows the file's size.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/catalog_thumbs.rs` (new),
  `crates/rawstride/src/main.rs`, `crates/rawstride/src/catalog_shell.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/lib.rs` (module and exports only),
  `docs/test-inventory.md`. (`Decoder` comes from `rawstride_thumbcache`'s re-export, T515; no
  `Cargo.toml` change.)
- **Model:** Opus — a background reader beside the thumbnail worker, and which picture wins in a
  cell while both arrive.
- **Looks like:** a folder tab's contact sheet cell (`paint_cell` in `main.rs`): the stored
  thumbnail is drawn exactly as a file's thumbnail in `CellState::Ready`, fitted into
  `image_rect` the same way. The page Catalog's new line looks like the line `catalog_file_text`
  draws.
- **What:**
  1. **A reader of stored thumbnails (`catalog_thumbs.rs`, new).** A small worker on its own
     thread that takes requests `(generation, index, volume_key, folder, file_name)` and answers
     `(generation, index, Rgb8)` or nothing. For each group of waiting requests it opens a
     `rawstride_catalog::Reader` on the catalog path, reads each with T516's `Reader::thumbnail`
     (which hands out only a current thumbnail), and drops the `Reader` again before it waits, so
     no file is held open while idle (Start a New Catalog and T516's remaking of a damaged
     thumbnails file need that). It decodes the JPEG with `Decoder` and converts it from sRGB to
     the monitor profile the `ThumbWorker` uses (`self.monitor_profile.profile`, passed to
     `ThumbWorker::start_with_monitor_profile`), with a `rawstride_colour::TransformCache`. The
     stored thumbnail is already turned the right way up (K-Q98): it is never turned again. Only
     the newest generation's requests are answered; older ones are dropped, as
     `ThumbWorker::set_generation` does. Nothing is read on the UI thread. No `unwrap`, `expect`
     or unchecked indexing (`AGENTS.md` §3); a read that fails answers nothing. It is started when
     the catalog is open (`CatalogState` open, after `poll_opening`) and stopped when the catalog
     is turned off, held by another window (K-Q85) or Start a New Catalog runs.
  2. **Asked for in a catalog tab (`main.rs`).** Both places that request file thumbnails use the
     same `thumb_grid` and textures: the contact sheet (`draw_grid`, near 7578) and the loupe's
     filmstrip (`draw_filmstrip`, near 10768). In a catalog tab both also send their visible
     indexes to the new reader, with the image's identity from the tab's
     `catalog.known[&tab.files[index]]` (`CatalogFileMetadata`: `volume_key`, `folder`,
     `file_name`). Each index is asked once per generation (a set of asked indexes beside
     `thumb_grid`), not every frame. A folder tab sends nothing (K-Q88).
  3. **Kept apart from the file's textures.** The answers go into a new map
     `stored_textures: HashMap<usize, TextureHandle>` beside `thumb_textures`, with the same
     lifecycle: cleared where `thumb_textures` is cleared on a tab change; carried with
     `carried_map` in `active_changed` as `thumb_textures` is; released with `forget_not_in`; and
     the reader's generation moved on together with `thumb_generation` (also where
     `set_generation_keeping_cache` is used). An answer for an index that has a `Ready` file
     thumbnail is dropped.
  4. **Which picture is drawn (K-Q100, `paint_cell`).** `paint_cell` gets the cell's stored
     texture too:
     - `CellState::Ready`: the file's texture, as today; the stored one is not drawn;
     - `Requested`, `Missing` (not yet asked), `NoPreview` and `Failed`: the stored texture when
       there is one, else as today (nothing, "No preview", the error text);
     - an image marked Missing (`missing` true): the stored texture when there is one, with the
       `missing_cell_text()` drawn over it (in the same place as today, on a dark band so it can
       be read over a picture); without one, as today.
     So a catalog tab shows the stored picture at once and the file's sharper one replaces it;
     when the file's read fails (K-Q76), the stored one stays. A stored thumbnail is about 320 px
     and is drawn scaled into larger cells, as a smaller file thumbnail is.
  5. **The Missing tab.** Every image there is marked Missing, so its stored thumbnail is drawn
     with the mark (K-Q83 "Until K6b they are shown without a picture" ends here). The preview of
     such an image is not changed in this task.
  6. **The size on the page Catalog (K-Q89, `catalog_shell.rs`, `catalog_text.rs`, `main.rs`).**
     A new `CatalogShell::thumbnails_size() -> Option<u64>`: the size of T516's
     `thumbnails_path` plus its `-wal`, or `None` when the file does not exist. A new
     `catalog_thumbnails_text(size: Option<u64>) -> String` gives "Thumbnails: {x.x} MB" in the
     same form as `catalog_file_text`, and "Thumbnails: none yet" for `None`. A new field beside
     `settings_catalog_file_text` holds it; it is computed where that one is (near 2799), cleared
     where that one is (`close_key_page`), computed again while the page is open when T518's fill
     progress changes or ends, and drawn on the line below it in `draw_catalog_page`. No Empty
     Cache command (K-Q103).
- **Tests to add:**
  - `catalog_thumbs.rs`: a stored thumbnail written with T516's writer is answered as an `Rgb8`
    of its size; a request for an image without one, or whose stamp no longer matches, answers
    nothing; a request of an older generation is not answered; a damaged blob answers nothing and
    the worker goes on; while the worker is idle, the catalog file can be renamed (no handle
    held).
  - `main.rs` (the cell choice put in a small function `cell_picture(state, missing, file, stored)`
    that `paint_cell` uses): `Ready` draws the file's; `Requested`, `NoPreview` and `Failed` draw
    the stored one when there is one; a Missing image draws the stored one with the mark, and the
    mark alone without one; a stored answer arriving after `Ready` is dropped.
  - `catalog_text.rs`: `catalog_thumbnails_text` for a size and for `None`.
- **Not in this task:** offline images on a disk not connected (K6d, K-Q90; K-Q88's part for them
  comes with K6d); the preview of a Missing image; Empty Cache or a size limit (K-Q103, K-Q89).
  `latency.ps1` is run at the owner's hand check (K-Q104 (6)).
- **Rules:** `AGENTS.md`; `README.md` rules 13 and 14 (the new text is made in `catalog_text.rs`,
  no string literal in drawing code).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (ADR 0030 K6b, chain T515 → T516 → T517 → T518 → T519) |
| 2026-12-11 | Blocked | Cold read: `Decoder` through T515's re-export; both request places (contact sheet and filmstrip); a map of its own with `thumb_textures`' lifecycle; `paint_cell` changed, since a failed or Missing cell draws text instead of a picture today; where the monitor profile comes from. Chain review: no `Reader` held while idle; the reader started after the catalog opens; the size includes `-wal` and follows the fill; `latency.ps1` at the hand check |
| 2026-12-11 | Open | T518 done |
| 2026-12-11 | Ready for review | Stored thumbnails in the contact sheet and filmstrip, including the Missing tab, and thumbnail storage size on the Catalog page. The owner approved the additional `Scale` re-export in `rawstride-thumbcache`. All 11 new tests passed. `check.ps1` all OK (4,047 passed, 139 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 3fa33a039f994c53c84606bc0cf98a2802c69c9faa0f4646406a50687849f2b4<br>Tested state at end:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 3fa33a039f994c53c84606bc0cf98a2802c69c9faa0f4646406a50687849f2b4<br>Tested state: unchanged during the run |
| 2026-12-11 | Open | Review, sent back. The reviewer's `check.ps1` on the same files (`files 3fa33a03…`) failed: `catalog_search_releases_the_reader_for_starting_a_new_catalog` (`main.rs` near 30246, `can_start_new()` false). It passed in the agent's run, so it depends on timing: the new reader is started when the catalog opens, is stopped only on the `Loupe`'s own paths, and holds the catalog files while it reads a batch; a turn-off through `CatalogShell` (as in that test) leaves it running. Find the cause and fix it in the code, not the test. Left to do: (1) that failure; (2) `stored_thumbnails_asked` keeps an index after `poll_stored_thumbnails` drops its texture (out of `keep`) or drops its answer (not in `keep`), so after scrolling more than the margin away and back the stored picture is not asked for again in that generation; in the Missing tab it is gone until the tab changes. Take the index out of the set in both places, with a test; (3) the line "Thumbnails: none yet" is shown when the catalog has no path (no file line above it): give `None` there, as `settings_catalog_file_text` does; (4) the dark band behind the Missing mark uses new literals (`from_black_alpha(210)`, `18.0`): take them from `image_area`'s palette, or name them there (`README.md` rule 14). Outside the file list: the `Scale` re-export in `rawstride-thumbcache/src/lib.rs` (one line, needed by `Decoder::decode`); approved by the owner during the run, confirmed in the review |
| 2026-12-11 | Ready for review | Addressed all four review findings. CatalogShell joins its thumbnail reader before releasing the catalog; discarded offscreen textures and answers can be requested again; the size line requires a catalog path; the Missing band uses the image-area background and the text's measured height. Three review regression tests added. `check.ps1` all OK (4,050 passed, 139 ignored, 0 failed); the existing catalog recovery regression also passed 20 consecutive runs from the same test binary.<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 13bff1fe1adc53e754dad9911f45703e621c60fa67096dbe906f7f65c47fe4fd<br>Tested state at end:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 13bff1fe1adc53e754dad9911f45703e621c60fa67096dbe906f7f65c47fe4fd<br>Tested state: unchanged during the run |
| 2026-12-11 | Open | Second review, sent back. The four earlier points are fixed; the reviewer's `check.ps1` on the same files (`files 13bff1fe…`) is all OK, no clippy warnings. Extra code review (`reviewing.md` §8.3, two crates), one fresh agent: nothing serious; no panic, deadlock or answer to the wrong image. Left to do: (1) an index stays in `stored_thumbnails_asked` when no texture comes of it: its answer was dropped because the cell was `Ready`, or no answer came (no thumbnail yet, or a failed `Reader::open`). After scrolling past the margin and back it is not asked again in that generation, so a cell whose file read now fails, or a NoPreview/Failed cell whose thumbnail T518's fill wrote later, shows nothing. In `update_stored_textures`, keep only asked indexes that are in `keep`, and take an index out when its answer is dropped; add a test. (2) `draw_filmstrip` calls `request_stored_thumbnails` outside its `thumbnail_gate(...) == ThumbGate::Run` block, so the reader opens SQLite and decodes JPEGs while a loupe step renders (K-Q104's latency check): ask only where the file thumbnails are asked. (3) Point 1 says one `Reader` per group of waiting requests; the worker opens one per batch, and scrolling sends a batch nearly every frame: take every waiting batch (`try_recv`) before opening the `Reader`, keeping only the newest generation's. Not changed, for the Done row: the size line is refreshed only while the fill's progress changes, so later writes or a WAL checkpoint show when the page is opened again (`known-limits.md`, catalog); an image marked Missing whose file thumbnail is `Ready` shows the mark without a picture, as before (`known-limits.md`, catalog); the shell's own `Reader` keeps `thumbnails.sqlite` attached while the catalog is open, so a damaged thumbnails file is remade only at the next open (existing before T519; `known-limits.md`, catalog, for developers) |
| 2026-12-11 | Ready for review | Addressed all three second-review findings. Requests without a texture can be retried after leaving the retained range or after their answer is dropped. The filmstrip asks for stored thumbnails only when it also asks for file thumbnails. The reader drains the waiting queue and opens the catalog once for the batches of the active generation. Three regression tests added. `check.ps1` all OK (4,053 passed, 139 ignored, 0 failed).<br>Mode: ordinary<br>PW_TESTDATA: set<br>Tested state at start:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 522ca2036eec5eaa9c56fe3e430223b15403a53486efdd0d7f90f089d1b64be1<br>Tested state at end:<br>Tested state: HEAD 2978a94042d38c94a665436e02fd05e1c5dcf161<br>Tested state: files 522ca2036eec5eaa9c56fe3e430223b15403a53486efdd0d7f90f089d1b64be1<br>Tested state: unchanged during the run |
| 2026-12-11 | Done | Third review: the three points are fixed (`update_stored_textures` keeps only asked indexes in `keep` and frees a dropped answer's; the filmstrip asks inside its `ThumbGate::Run` block; `next_group` takes every waiting batch before one `Reader` is opened). The reviewer's `check.ps1` on the same files (`files 522ca203…`) all OK: 4,053 passed, 139 ignored, 0 failed, no clippy warnings. Outside the file list: the `Scale` re-export in `rawstride-thumbcache` (owner). Leftovers, all in `known-limits.md`: the size line after the fill and a Missing image whose file is back (catalog, Settings ▸ Catalog and "When the catalog is behind the disk"); the shell's `Reader` holding the thumbnails file, and the stop test without a batch in flight ("For developers", the catalog's thumbnails). `latency.ps1` at the owner's hand check of K6b (K-Q104 (6)) |
