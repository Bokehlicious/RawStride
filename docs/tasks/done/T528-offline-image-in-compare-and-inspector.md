# T528. An offline image in the compare view and the inspector, and no file read for it — Done

- **Why:** ADR 0030 K-Q90 (owner, 2026-12-09). T527 draws an offline image as the loupe's current
  image. This task, the fifth of chain 1, does the rest of the places that show or read the image:
  the compare view's two sides, the inspector's heading, Folder row and sections (which would show
  the made-up path and wait for reads that never come), the preview column, and the reads of
  editor files and export marks that still look at its folder.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_tab.rs`, `crates/rawstride/src/catalog_query.rs`,
  `crates/rawstride/src/tabs.rs`, `crates/rawstride/src/catalog_text.rs`,
  `crates/rawstride/src/library_catalog.rs`, `crates/rawstride/src/loupe_text.rs`,
  `crates/rawstride/src/lib.rs` (exports only), `docs/test-inventory.md`.
- **Model:** Opus — a second view core, a second texture source and the inspector's signatures.
- **Looks like:** T527's loupe drawing for each compare side (the same `draw_image_area` branch);
  the inspector's Folder row looks like the row of a connected image (`draw_inspector_heading`
  near 19860–19874).
- **What:**
  1. **The disk's name travels with the query.** The inspector is drawn every frame and has no
     roots or drive list. `library_catalog.rs`' `disk_name(root: &RootRow, state: &RootState,
     drives: &[Drive])` (near 241–254) becomes `pub(crate)`. `run_query` (`catalog_query.rs`) has
     the `Reader` and the drives: for each volume key that has an offline hit it takes the
     `RootRow` from `reader.roots()` (`reader.rs` near 164), makes the state with `root_state`
     and the name with `disk_name` (it returns `(String, bool)`: the name is the first part), and returns them in `CatalogFiles.disk_names:
     HashMap<String, String>` (T527 sent `not_unique` the same way); `Tab::load_catalog_files`
     copies and clears it into `CatalogSearch.disk_names`. A key with no root row gets
     `catalog_library_disk_name(None, None, volume_key)`, the volume key itself: the last known
     letter is not read and `rawstride-catalog` is not changed (a key with a root row uses
     `disk_name` as written, with its last known letter). The name is as
     old as the query: a relabelled disk shows its old name until the tab's query runs again
     (accepted).
  2. **Both sides of the compare view.** The held side is a second core (`hold_in_second_core`
     near 10379, called by `open_compare`, `hold_current_image`, `swap_images` (near 10442) and
     `refresh_held_export`) drawn by a second `draw_image_area` call (near 14612) with `..shown`.
     For a held path in `search.offline` (T525; `hold_in_second_core` receives only a path and
     asks the active tab's `catalog.offline` with the tab's own path):
     - T527 already does the early return for an offline held path (before `shown_export`, `set_files(Vec::new(), 0)`, `held_shown_path = None`); here the held side draws its own picture and text, and the tests below cover it, also a swap from an offline held image to a connected one;
     - `ImageAreaShown.offline` is set **explicitly** for each side (`..shown` would copy the
       current side's): the held side gets its own kind and its own stored thumbnail;
     - T527's single stored-texture poll and its `request_stored_thumbnails` get both indexes, the current one and the held one
       (found by position in `tab.files` each frame, since indexes move on refilter, near 5481),
       and both are added to the `keep` of `update_stored_textures` (near 7583, 10938) without
       a duplicate of the filmstrip's request;
     - the side line under each image comes from `offline_side_text(name)` for an offline side
       (a new function in `loupe_text.rs`, one template: the file name and "Offline"; the
       existing `compare_side_text` is not changed, about twelve tests use it), also for the
       current side, whose core frame is the failed load of the made-up path;
     - `preview_missing` and `held_missing` need no step (an empty core has no `held_frame.path`
       and it returns false); the report names that `last_held_path` becomes `None` for an
       offline held image, so `core.reset_exposure_steps` runs once on the switch and no
       `ImageChanged` event fires every frame (a test).
     - the crop and focus-point requests in `draw` (`editor_crop_request`, `focus_point_request`),
       which T527 skips altogether when `offline_current()` is `Some`, are made for each side that
       is connected: an offline current image does not stop them for a connected held one, and no
       offline path is asked for.
  3. **`shown_export` (near 5885), `preview_paths` (near 5904), `image_edits` (near 5857).**
     `image_edits` and `shown_export` return nothing for an offline path (the gate sits inside
     `image_edits`, which also covers the status bar near 14771 and the inspector's Edits band;
     the cells already skip catalog tabs near 7787 and 10835). `preview_paths` leaves every path
     in its list (the core's positions stay) but takes the folder to read from the first path
     that is **not** offline. Both are given the resolved path (`metadata_key`): the test shows
     the tab's path and the resolved one are equal for an offline path (they are absolute).
  4. **The inspector (`draw_inspector` near 19758, one caller near 13932; the heading and the
     Folder row in `draw_inspector_heading`, near 19860–19874, called near 10658 and 19776;
     `catalog_folder` near 19844, called near 10566 and 13913).** For an offline current image,
     in the right column (every mode, also the grid) and in the preview column:
     - the heading and the "Folder" row show `offline_folder_text(disk, folder)`
       (`catalog_text.rs`), from `search.disk_names[volume_key]` and `known[path].folder`: one
       template with placeholders, "Archive: 2019\May" and, for a disk's top (empty folder), the
       disk name only; never the made-up path;
     - the sections that need the file are not drawn: the Edits band (the edits are `None`, not
       `Some(empty)`, so "No edits" is not said), Info, All Camera Data, the histogram, and the
       preview column's Zoom and Clipping; in their place one line `offline_image_text(kind)` (T527),
       so no section waits for a read that never comes (`exif.shown`, `metadata.camera_data`,
       `histograms.shown` near 19819–19829, 13905 are not asked);
     - the sections the catalog does supply keep their rows as for a connected image where that
       needs no file: the report lists which those are (the rating, the label and the capture
       time from `known`); where it cannot be done without a read, the section is hidden.
  5. **Go to Folder** (near 12697; `command_enabled` near 12618): on an offline current image
     `run_command` does nothing (no `open_with_mode` on the made-up path; the test is made on the
     resolved path `inspector_subject` returns, near 416). T529 gives the refusal text.
- **Tests to add:**
  - compare through `open_compare`, `hold_current_image` and `swap_images`: held offline + current
    connected, held connected + current offline, both offline; for each side the shapes (the
    stored thumbnail and the text), the side line from `offline_side_text`, `second_core` empty for
    an offline held image, `held_shown_path` `None`, a held offline image that does not inherit the
    current side's `offline` (the `..shown` case), a swap from an offline held image to a connected
    one loads it again, no `ImageChanged` event each frame;
  - held connected + current offline with Show Crop and Focus Point on: both are requested for the
    held image and neither for the offline one;
  - the held offline image's stored thumbnail is requested with the filmstrip hidden, and its index
    is kept when the list is refiltered;
  - no `image_edits`, `editor_files_index`, `shown_export` or folder read for an offline path with
    an editor profile active and Show Export on; `preview_paths` with an offline first path in a
    mixed list reads no made-up folder and keeps every path and position;
  - the inspector's heading and Folder row in the grid's right column and in the loupe's preview
    column: disk and folder, a disk's top (empty folder) shows the disk name only, a disk with no
    root row shows the volume key, a `Conflict` disk shows its name, never `RawStrideOffline`;
    the hidden sections are not drawn and no read is requested; a connected image's rows are
    unchanged; `offline_folder_text` is one template (an example string is asserted);
  - `run_query` with an offline hit makes `disk_names` for that key only; `load_catalog_files`
    clears it;
  - Go to Folder on an offline current image starts nothing and changes no tab;
  - the disk connected again and the query run again, also while the compare view or the inspector is open on the image: the compare view and the inspector draw
    normally.
- **Not in this task:** the loupe's image area and status bar (T527), the refusal texts and the
  other commands (T529).
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–14 (texts from `catalog_text.rs` and
  `loupe_text.rs`; English; glossary terms).
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added from the cold read of T527 (the held image, `image_edits`, `shown_export`, `preview_paths`, the inspector and Go to Folder); waits for T527, its cold read and the chain review |
| 2026-12-11 | Blocked | Cold read (fresh agent): not doable as written. Fixed: the disk's name travels in `CatalogFiles.disk_names` (the inspector has no roots or drives; `disk_name` becomes `pub(crate)`, `run_query` reads `reader.roots()`); the current side's compare line needs `offline_side_text` (the old function is kept, about twelve tests use it); the held side sets `offline` explicitly; `held_shown_path` is reset; `request_loupe_stored` takes the held index too; the inspector's Edits, Info, camera, histogram and the preview column's Zoom and Clipping are hidden for an offline image; `preview_paths` skips offline paths only when choosing the folder; `read_editor_files` needs no edit; the caller lists are corrected; files added: `catalog_tab.rs`, `catalog_query.rs`, `tabs.rs`, `library_catalog.rs`; tests added (the grid's inspector, swap, hold, the `..shown` case) |
| 2026-12-11 | Blocked | Chain review (fresh agent): the early return of `hold_in_second_core` for an offline path moved to T527 (a compare on an offline current image must not load the made-up path between the commits); `disk_name` returns `(String, bool)`; a test with the compare view or the inspector open while the query runs again
| 2026-12-12 | Open | T527 is Done; the cold read and the chain review are noted above. Added from T527's review: the crop and focus-point requests for a connected held image beside an offline current one (point 2, with a test). Set Open |
| 2026-12-12 | Open | The task agent stopped at point 1 before changing anything: `Reader::roots()` gives only volumes with a root, so the last known letter of a disk without one needs a change in `rawstride-catalog`. Settled with the owner's yes: such a disk is named by its volume key alone. `remove_root` deletes the volume's images and its row with the last root, so the case arises only when an image is written just after its root was removed, and that new row has no letter until the disk is seen connected. Point 1 and its test corrected; the file list is unchanged |
| 2026-12-12 | Ready for review | Both compare sides use their own stored thumbnail and status. The columns show the catalog's folder, rating, label and XMP capture time. The workspace check was all OK (4,102 passed, 139 ignored). `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 4b8fd1faa4188c1218b6be8c26c419790bbe1301`. `Tested state: files 475b4bbf14d220e8e7ddd89be8a3a4251886ab1d674a44f1f79e58d5c435017e`. `Tested state: unchanged during the run`. |
| 2026-12-12 | Open | Review (reviewer): sent back. `.\tools\check.ps1` run again: all seven steps OK, 4102 passed, 0 failed, 139 ignored, no clippy warnings, the same `Tested state: files` as above. Points 1, 3, 4 and 5 are done as written, only the named files changed, and the Folder row uses the connected image's drawing function. The findings below are read in the code, not reproduced. **Left to do, all in `main.rs`:** **(1) Manual exposure steps when the held side goes from offline to connected.** `CompareOpen::follow_held_frame` resets the current core's steps only when `last_held_path` was `Some`; for an offline held image it is `None`. Hold an offline image, step the current RAW image +1/3 EV, press K: the current side keeps +1 and the held side starts at 0, though it is the same image. The same happens when the query reconnects the held image. ADR 0027 W5-Q3: the steps are the same offset on both sides and are reset when either side's image changes. Tell "no held frame followed yet" (the compare just opened: no reset) from "the held side was offline" (reset once). Tests, with a RAW file: K after an offline held image, and the held image reconnected, both give 0 steps on both cores; an unchanged offline held image does not reset them each frame. **(2) `compare_reconnections` searches the whole answer every frame.** While an answer is deferred and a side is offline, `poll_catalog_queries` and the end of the frame each call it, and for each offline side it does a path lookup in `offline` and one in `known` for up to 10,000 paths. Rating the connected side beside an offline held image is enough to leave such an answer waiting until the compare closes. Find the image first by volume key, folder and name over `files.known`'s entries, without a path lookup for each, and look in `offline` only for the one found; and search at most once a frame for each deferred answer. **(3) Disks swapped while comparing.** When the answer connects the current image's disk and the held image's disk is now the one not connected, the answer is applied, the held path is no longer in the tab and `follow_compare` closes the compare. `load_catalog_files` finds the current image again in both directions; do the same for the held one, so it stays held, now offline. Test: both directions of a swap keep the compare open on the same two images. **(4) Tests for the changed deferral.** The compare is no longer part of `catalog_answer_held`, and no test covers the new rule: an answer is still deferred while two connected images are compared, and while a side is offline and the answer does not reconnect it, and is applied when the compare closes. Name this change in the report too; the row above does not |
| 2026-12-12 | Ready for review | The review's four points are done, in `main.rs`. **(1)** `CompareOpen.held_frame_followed` tells a compare just opened (no reset) from a held side that was offline (both cores reset once). The ignored test with `P7310404.ORF` fails with the old condition (1 step left, 0 expected). **(2)** `catalog_answer_action` replaces `compare_reconnections`: one pass over `files.known` by volume key, folder and name, `offline` looked up only for the images found, once a frame for each deferred answer. **(3)** The held image is found again in both directions of a disk swap and stays held. **(4)** Changed deferral: the compare is no longer part of `catalog_answer_held`. While comparing, an answer waits until the compare closes, unless it reconnects an offline side; then it is applied at once. Tests cover a swap in both directions, and the deferral with two connected images and with an offline side not reconnected. Ordinary run: all seven steps OK, 4104 passed, 0 failed, 140 ignored, no clippy warnings. `Mode: ordinary`. `PW_TESTDATA: set`. `Tested state: HEAD 4b8fd1faa4188c1218b6be8c26c419790bbe1301`. `Tested state: files 3006c4a4ad489328453bc392d5bc3c5dced7a655613faf9c82265ae30df965b8`. `Tested state: unchanged during the run`. Ignored run: all seven steps OK, 124 passed, 0 failed. `Mode: ignored`. `PW_TESTDATA: set`. The same `HEAD` and `files`, `unchanged during the run` |
| 2026-12-12 | Done | Review (reviewer): the four points sent back are done and points 1–5 hold; only the named files changed. The held image's path is in the second core's first frame, so opening a compare on a connected image does not reset the steps, and an offline held side resets them once. `catalog_answer_action` goes through the answer once and asks `offline` only for the images found. The Folder row and the catalog's rows use `draw_label_value_rows`, as a connected image's. `.\tools\check.ps1` run by the reviewer: all seven steps OK, 4104 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD 4b8fd1f, files 3006c4a4…, the same as the row above). The ignored run was not repeated (same code); the new ignored test was run by name: passed. No extra code review (one crate, eight code files). Recorded: ADR 0030 K-Q90 (a disk without a catalog folder is named by its key). Leftovers in `known-limits.md`, catalog area: a query's answer waits while comparing, and a relabelled disk's old name. Switched off for the user until T529, so no `CHANGELOG.md` line and no hand check. T529 set Open |
