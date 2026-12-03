# T422. Editor profiles: the preview with Show Export follows a new export — Done

- **Why:** found in the owner's hand check of ADR 0029 P4 (T421's point 10, 2026-12-03). With
  Show Export (Shift+R) on in the preview, a first export of the shown image, written by DxO
  PhotoLab while the folder is open, is not followed: the preview keeps the original, and back in
  the contact sheet (G) the new export is neither a cell of its own nor hidden under its original,
  and the original has no export mark, until Reload Folder (F5). In the contact sheet the same
  export is followed at once (T421's point 5 passed: "1 new image", the export goes under its
  original with the mark). ADR 0026 F3 (`docs/adr/0026-a-folder-that-follows-changes-on-disk.md` §3.2): the active tab follows its
  folder on disk at once, in any view.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`,
  `crates/pw-loupe/src/metadata.rs`, `crates/pw-loupe/src/watcher.rs` and
  `crates/pw-loupe/src/tabs.rs` (each only if the cause is there), `docs/test-inventory.md`.
- **Model:** Opus — the cause is not known; the watcher, the disk relist, the metadata answers
  and the preview's view core work together in time (the README's state case).
- **What happened** (owner, release build at 4e994e9, a copy of `D:\PhotoWorkflowData\P0-dxo`,
  DxO PhotoLab's profile active: `{file}.dop`, export `{base}_DxO.jpg`; Show Exports as Own Images
  off):
  1. `_TN06420.ARW` (no export yet, a `.dop` beside it) shown in the preview, Shift+R on: the
     status line says there is no export and the original is shown.
  2. In DxO PhotoLab the image was edited (its `.dop` and `.XMP` written at 14:57:28) and exported
     as `_TN06420_DxO.jpg` (written 14:57:56–57; `xmpMM:PreservedFileName` = `_TN06420.ARW`).
  3. The preview did not switch to the export. After G, the contact sheet had no cell
     `_TN06420_DxO.jpg` and `_TN06420.ARW` had its pencil but no arrow. Reload Folder: the arrow
     came and the export was hidden under the original. Whether the status line said "1 new
     image" in the preview is not known.
- **What:**
  1. **Find the cause** by following the path from a watch event to the preview while
     `show_export` is on and the tab is in `ViewMode::Loupe`. In `ui` one frame calls
     `poll_folder_watcher` (`forget_editor_files`; `Tabs::note_changed_on_disk` in `tabs.rs`) →
     `follow_disk_changes` → `list_active_from_disk` (the method `disk_listing_held` and the free
     function of the same name; the editor-file cache is forgotten again after listing) →
     `follow_relisted_active` (`metadata.add_files` for the new files; `refilter_active` and
     `active_changed(false)`, which reach `loupe_follows_visible` → `sync_visible_preview` →
     `preview_paths`) → `follow_tab_folders` → `follow_hidden_exports` / `update_hidden_exports`
     (the fields `editor_files_read` and `shown_files`, the local `read_anew`). Compare with the
     contact sheet's path, which works. The symptom after G (no cell, no mark) fits two states:
     the export never listed, or listed but **hidden while its value is `Unread`** (`hidden_exports`
     hides an `Unread` export; T421's preview and mark then wait for the value). The cold read's
     lead, to be confirmed or ruled out first: the new export is read once through `add_files`
     (state `Loading`); `request_preserved_values` skips a `Loading` path; `update_hidden_exports`
     asks again for a same-folder export only when `reread` and its value is `Absent`, never
     `Unread`; `MetadataCache::begin` (through `begin_load`, for example on a mode switch) clears
     `added_reads` and `pending_added`, so an answer can be lost; and the watcher's 500 ms quiet
     time can let the read meet a file DxO PhotoLab is still writing. Other ways to rule in or
     out: a watch `Ended` (only written to stderr, then the folder is left out of
     `folders_to_watch`); a listing held by `dialog_open`.
  2. **Fix it** with the smallest change in the files above, so that in the preview with Show
     Export on: the new export is listed in the tab, hidden under its original (P-Q27) once its
     value confirms it, the original gets its mark, and the preview switches to the export
     (T421's point 4: a changed list goes to the core through `shown_files`). Show Export off, the
     contact sheet and the compare behave as today.
  3. If the cause cannot be found from the code, **stop and report** what was ruled out and what
     a debug run by the owner would show; do not change code on a guess.
- **Tests to add:** a test of the part where the cause lies, as a free function if it is logic
  (for example the order of the relist and the editor-file cache, or a hold rule), with the case
  "a new export appears while Show Export is on in the preview". If the cause is only in the
  frame order of `ui` and cannot be tested without a window, say so in the report; the owner's
  hand check (below) covers it. `docs/test-inventory.md`: the `pw-loupe` row and T422 at the top.
- **Not in this task:** an export rewritten under the same name (accepted, `known-limits.md`,
  Editor profiles); the right-click menu; `editor_files.rs`, `settings.rs` and `pw-viewcore`.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No disk access per frame. Existing tests are not changed; stop and
  report if one would have to.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).
- **The owner's hand check (after T422 is Done):** T421's point 10 again, in a copy of
  `D:\PhotoWorkflowData\P0-dxo` with an image without an export (for example `_TN06433.ARW`):
  with Shift+R on in the preview, export it in DxO PhotoLab: the preview switches to
  `_TN06433_DxO.jpg` without Reload Folder; G: the export is under the ARW, which has the arrow.
  Then T421's point 5 once more in the contact sheet (it must still work).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Open | Added from the owner's P4 hand check (T421's point 10) |
| 2026-12-03 | Open | Cold read: `tabs.rs` and `metadata.rs` added to the files (`note_changed_on_disk`; the lead is in `add_files` / `begin` / `request_preserved_values`); the path in point 1 corrected (fields named as fields, `refilter_active` and `active_changed(false)` added, the one-frame order in `ui` stated, the wrong guess of a cache read between the event and the relist removed); the symptom's second reading (hidden while `Unread`) and the cold read's lead added. Opus kept |
| 2026-12-03 | Open | Could not reproduce on disposable copies with working ExifTool. A first export of `_TN06433.ARW` in the debug build and of `_TN06420.ARW` in the release build both switched the preview to the JPEG without F5. The release run used a copy of the source folder and opened the editor from RawStride. In both runs G showed the arrow on the RAW with no separate JPEG cell. Adding a confirmed export while in the contact sheet also showed the arrow and kept the JPEG under the RAW. `Unread` allows the arrow and preview substitution, and returning with G does not restart the metadata read. On a recurrence, trace the watch event, listing hold and result, profile match, and path passed to the view core. No production change. Baseline check outside the sandbox: all five steps OK. `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD ead2ef2ccdc3e513276d9f599c28dc9896417caa`, `Tested state: files e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855`, start and end equal, `Tested state: unchanged during the run`. |
| 2026-12-03 | Open | Review: the agent's check run confirmed (all five steps OK at `ead2ef2`, files unchanged); its exports in `release-export` and `live-export` are real DxO PhotoLab exports; its reading that an `Unread` export is hidden and linked matches `ExportLink::hides` and `linked` in `editor_files.rs`. An earlier run of the same agent failed in its sandbox (ExifTool os error 623, `cargo audit` lock, `mklink /J`), not in the code. The owner's retries: (1) the export was named `_TN06433_DxO_1.jpg` (exported from a second version in the `.dop`), which the profile `{base}_DxO.jpg` does not match, so it was rightly an image of its own; (2) with the right name, the status line kept "1 image opened in DxO.PhotoLab." and nothing was followed: the owner had deleted the test folder in File Explorer and made a new copy under the same name while its tab was open, which ends the watch and marks the tab unwatched until F5 or Open Folder (ADR 0026 F-Q3; `poll_folder_watcher`, `Tabs::folders_to_watch`). F5 brought the export under the ARW with its arrow. The owner said the first failure was the same case |
| 2026-12-03 | Done | No code change; nothing to test. Leftover: the deleted-and-remade folder in `known-limits.md` (the folder watcher, ADR 0026 F2). The P4 plan row awaits point 10 again in a newly made folder opened with Open Folder. No CHANGELOG line (nothing changed for users). No `check.ps1` by the reviewer: documents only |
