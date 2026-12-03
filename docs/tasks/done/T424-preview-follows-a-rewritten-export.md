# T424. Editor profiles: the preview follows an export written again under the same name — Done

- **Why:** with Show Export (Shift+R) on in the preview, an export that its program writes again
  under the same name keeps its old picture until Reload Folder (ADR 0029 §2.3.2, P-Q30; T421's
  point 4, accepted then). The owner made it a task at the backlog sort after ADR 0029 P4
  (2026-12-03): a new export over the old one is the common case. The watch already sees the
  rewrite (a listed file's size or write time, ADR 0026 §3.2), and the editor-file names are read
  again after each watch event (`forget_editor_files`, T415) with each file's modification time
  (`FoundFile::modified`, T413). This task compares that time with the one of the picture the view
  core holds and, when it differs, has the core make the export again with T423's
  `set_files_reloading`. Last of the chain T423 → T424.
- **Crates:** `pw-loupe`. **Files:** `crates/pw-loupe/src/main.rs`, `docs/test-inventory.md`.
- **Model:** Opus — the watch events, the editor-file cache, `exports_stale` and the two view cores
  follow each other in time (the README's state case).
- **What** (the line numbers are as of 2026-12-03 and only a guide):
  1. **The times of the exports given** (`main.rs`): a new app field
     `shown_export_times: HashMap<PathBuf, Option<SystemTime>>` (doc comment: ADR 0029 §2.3.2,
     T424): for each export path in `shown_files`, the `FoundFile::modified` of the export it was
     made from (added also where the app is built, about line 17852, next to `shown_files`). `preview_paths` (about line 3986) gives it besides the list: it returns
     `(Vec<PathBuf>, HashMap<PathBuf, Option<SystemTime>>)`, the map empty when it returns the
     originals (Show Export off, no active profile, no folder). The time comes from the same
     `first_export` match that gives the path, so no extra disk access. `shown_paths` (about line
     14471) may become generic over what `export_of` returns, or a second free function may be
     added; its existing test is not changed.
  2. **Which exports were written again:** a free function `fn rewritten_exports(given:
     &HashMap<PathBuf, Option<SystemTime>>, now: &HashMap<PathBuf, Option<SystemTime>>) ->
     Vec<PathBuf>` (doc comment: T424): the paths in both maps whose times differ (`None` against
     `Some` counts as differing; `None` against `None` does not). A path in only one of them is not
     returned (it came into or left the list, which `set_files` already handles).
  3. **The view core's list** (`open_loupe_core`, about line 3660, and `sync_visible_preview`,
     about line 3688): `open_loupe_core` stores the map with the list. `sync_visible_preview`
     takes `changed = rewritten_exports(&self.shown_export_times, &times)`; when the list differs
     from `shown_files` **or** `changed` is not empty, it stores both and calls
     `self.core.set_files_reloading(list, position, changed)` (T423; with `changed` empty it is
     `set_files` as today); otherwise `go` as today. Every place that clears `shown_files` (about
     lines 3662, 3696, 5195 and 5332) also clears `shown_export_times`.
  4. **When it is checked:** nothing new per frame. A watch event of any watched folder already
     calls `forget_editor_files` (`poll_folder_watcher`), which sets `exports_stale`. In `ui`'s
     order (`poll_folder_watcher` → `follow_disk_changes` → `follow_hidden_exports`, about lines
     17178–17182): for a rewrite the names are the same, so `follow_disk_changes` changes nothing;
     `follow_hidden_exports` (about line 4097) runs `update_hidden_exports`, which reads the
     folder's names anew through `editor_files_index` (with the new times), then
     `sync_visible_preview` and `refresh_held_export` while Show Export is on. When files also
     came or went in the same event, `follow_relisted_active` may run `sync_visible_preview`
     first, with the cache already forgotten, so it reads anew too. The comparison therefore runs
     at every `sync_visible_preview` call. The reviewer, the cold read and the chain review traced
     this path; if the agent finds a frame in which the new times are not yet read when
     `sync_visible_preview` runs, stop and report.
  5. **The compare's held side** (`hold_in_second_core`, about line 8111): `CompareOpen` (about
     line 1614) gets `held_shown_modified: Option<SystemTime>` next to `held_shown_path`, set
     where `held_shown_path` is set (about lines 8067 and 8122). `shown_export` (about line 3971)
     also gives the export's `FoundFile::modified` (a fourth tuple element,
     `first_export(&matches)?.export.as_ref()?.modified`); its other caller, the status line
     (about lines 12148–12150), gets a fourth `_` in its pattern and is otherwise unchanged. When the held
     path is unchanged but its time differs, the second core gets
     `set_files_reloading(vec![path.clone()], 0, vec![path])`, with `open.held_size_known = false`
     (the new export's size may differ, so a locked view is sent again) and the new time stored.
     A changed path stays as today (`set_files`).
  6. **What stays as it is:** Show Export off (the list holds the originals, the map is empty,
     nothing is made again), also an export's own entry with Show Exports as Own Images on and
     Show Export off (it keeps its old picture until Reload Folder); the contact sheet; an
     original written again (not asked for); an export in a subfolder of the image folder
     (`Exports\{base}.jpg`): the watch does not see subfolders, but `read_editor_files` reads
     them again at any event of the image folder, so it is followed at the next such event or
     at Reload Folder. While its program still writes the file, the core may read half a file
     (the preview's ordinary error or a part of the picture); the times are the folder entries'
     times, so the end of the write normally gives one more watch event with a new time, and it
     is made again. If an event during the write (the watch's 2 s maximum) already read the
     final time, the half picture stays until Reload Folder: accepted. The reviewer puts in
     `known-limits.md` at Done: the own-image entry with Show Export off, the subfolder case, a
     write whose final time was read during the write, and a rewrite that keeps its write time.
- **Tests to add** (`main.rs`):
  - `rewritten_exports`: a path with a later time is returned; an equal time is not; `None`
    against `Some` and `Some` against `None` are returned; `None` against `None` is not; a path in
    only one map is not; two changed paths are both returned.
  - the map of point 1 through the free function that makes it (`shown_paths` made generic, or
    the new free function point 1 allows), as `shown_paths`' test does: an export's time is in
    the map under the export's path; an original without an export is not in the map.
  The behaviour as a whole is checked by the owner's hand check below. `docs/test-inventory.md`:
  the `pw-loupe` row and T424 at the top.
- **Not in this task:** `pw-viewcore` (T423); `editor_files.rs`, `watcher.rs`, `metadata.rs`,
  `settings.rs`; the thumbnails (an export is hidden under its original; with Show Exports as Own
  Images on, its cell's thumbnail is made anew only when the export came after the listing,
  `added_files` (T254), otherwise not, as an original written again); the preserved-name value
  of an export written again (read again only when it was `Absent`); originals written again.
- **Rules:** `docs/tasks/README.md` rules 1–13. No `unwrap`, `expect`, `panic!` or unchecked
  indexing outside tests. No disk access per frame or per step beyond what `preview_paths` already
  does. Existing tests are not changed; stop and report if one would have to.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above
  (and this task's file).
- **The owner's hand check (after T424 is Done)**, in a new copy of
  `D:\PhotoWorkflowData\P0-dxo` opened with Open Folder, with DxO PhotoLab's profile on its
  program (export rule `{base}_DxO.jpg`):
  1. Open `TN005701.ARW` in the preview and press Shift+R: `TN005701_DxO.jpg` is shown and the
     status line says "Export: TN005701_DxO.jpg (DxO PhotoLab)".
  2. In DxO PhotoLab, change the image so the change is easy to see (for example black and
     white) and export it again under the same name, overwriting `TN005701_DxO.jpg`. Within a few
     seconds, without a step or Reload Folder, the preview shows the new picture; the zoom (try
     100 %) is kept.
  3. The same in the compare (C, then K on `TN005701.ARW`, step to another image): after a new
     export of `TN005701.ARW`, the held side shows the new picture.
  4. Shift+R off, export once more: nothing visible changes in the preview (the original is
     shown); Shift+R on: the newest export is shown.
  5. Step with the arrow keys while DxO PhotoLab exports `TN005701.ARW` again: stepping stays
     smooth, and back on `TN005701.ARW` the new picture is shown. DxO PhotoLab's overwrite never
     fails while RawStride shows the export.
  6. A batch: mark about 10 images in DxO PhotoLab, export them all (the first time, then once
     more over the same names) while the preview with Shift+R is open on one of them: stepping
     stays smooth, and afterwards no image shows an old picture.
  7. Reload Folder after a new export: the newest picture is shown, as before this task.
  8. `latency.ps1` in `s6/a1` with the DxO PhotoLab profile and Show Export on, once, as in P4's
     point 12: every step seen, the median near the baseline (6.05 ms).

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-03 | Blocked | Added (the backlog sort after ADR 0029 P4: the known-limits item "an export rewritten under the same name keeps its old picture" made a task by the owner). Last of T423 → T424. Waits for T423 |
| 2026-12-03 | Blocked | Cold read: point 4's path holds in `ui`'s order (a rewrite gives `Changed`; the names are read anew before `sync_visible_preview`); the places clearing `shown_files` are complete; `first_export` gives the time without disk access. Fixed: the new field also where the app is built (about line 17852); `shown_export`'s status-line caller (about lines 12148–12150) named; `held_shown_path`'s two places named; the frame order written into point 4; the map's test tied to point 1's free function. Opus kept |
| 2026-12-03 | Blocked | Chain review (with T423): point 4's order corrected (the times are read anew by `update_hidden_exports` before the sync; any watched folder's event forgets the cache); point 6: the subfolder export is followed at the image folder's next event, the own-image entry with Show Export off is not followed, a write whose final time was read during the write keeps its half picture (all for `known-limits.md` at Done); the thumbnail and preserved-name wording in "Not in this task" corrected; hand check points 5–7 added (a rewrite while stepping and DxO PhotoLab's overwrite not failing, a batch, Reload Folder). The batch cost is handled in T423 (a path the core holds nothing for is ignored) |
| 2026-12-03 | Open | T423 Done: `ViewCore::set_files_reloading(files, current, changed)` is in `core.rs` as point 4 expects |
| 2026-12-03 | Ready for review | The preview and the compare’s held side reload exports whose modification times change. Added two tests for the timestamp map and rewrite detection. The ordinary check passed outside the sandbox with the C locale (3402 passed, 122 ignored, 0 failed). `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: HEAD 9f7a3126c0e889e60c0a683beab9b4461c88c125`, `Tested state: files 9b1bcb54c5aa7e03949ed0faf4ee459a9c78bc3eea7e12956287991929e8d85c`, `Tested state: unchanged during the run`, `cargo fmt --all --check: OK`, `personal data: OK`, `cargo audit: OK`, `cargo test --workspace: OK`, `cargo clippy --workspace --all-targets: OK`. |
| 2026-12-03 | Done | Review: points 1–6 done as written (`preview_paths` gives the map through the new free function `shown_paths_with_export_times`, `shown_paths` and its test unchanged; `rewritten_exports`; `sync_visible_preview` calls `set_files_reloading`, which with an empty list is `set_files`; all four places clearing `shown_files` also clear the map; `held_shown_modified` in `CompareOpen`, `shown_export`'s fourth element); both tests as asked; no panic paths, no new disk access. The reviewer's `check.ps1`: all five steps OK, 3402 passed, 0 failed, 122 ignored; clippy only the incremental cache's hard-link notes. Leftovers: point 6's four cases in `known-limits.md` (Editor profiles); `CHANGELOG.md` (Fixed); the plan's P4 row. The owner's hand check follows |
| 2026-12-03 | Done | **The owner's hand check: points 1–7 passed, approved by the owner.** Point 8 (`latency.ps1`, run by the reviewer at the owner's request, release build at cd57309, `s6/a1` from `TN005960.ARW` with the DxO PhotoLab profile, Shift+R once, then RIGHT 13 × 2500 ms; `pm-study/results/run-log-t424.txt`): median 5.9 ms (baseline 6.05 ms), min 5.7, max 11.3; every step seen (one change each). Passed |
