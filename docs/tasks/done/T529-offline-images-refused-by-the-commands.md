# T529. Offline images and the commands: left out or refused, with "Volume not connected" — Done

- **Why:** ADR 0030 K-Q90 and K-Q108 (owner, 2026-12-09 and 2026-12-11). Since T525 `key_targets`
  leaves offline images out without a word. This task, the last of chain 1, says so: a command on
  a batch that mixes connected and offline images works on the connected ones and the status line
  says how many were skipped; a command with only offline images changes nothing and says
  "Volume not connected."; and the commands that do not use `key_targets` refuse too.
- **Crates:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`,
  `crates/rawstride/src/catalog_text.rs`, `crates/rawstride/src/catalog_query.rs` (the switch only),
  `crates/rawstride/src/lib.rs` (exports only),
  `docs/test-inventory.md`.
- **Model:** Opus — it touches every command that acts on files.
- **What:**
  1. **Two texts (`catalog_text.rs`, exported in `lib.rs`, imported in `main.rs` near 80).**
     `offline_skipped_text(count)`: "N images skipped: their disk is not connected." ("1 image
     skipped: its disk is not connected."), and `volume_not_connected_text()`: "Volume not
     connected." One function each, the number inside (`README.md` rule 13). They end with a full
     stop like `missing_refused_text` and `missing_skipped_text` (near `catalog_text.rs` 477–481);
     their tests go beside those (near 601–609), singular and plural.
  2. **One split of the targets (`main.rs`).** `key_targets` (near 11044) becomes
     `key_targets_split(&self) -> (Vec<PathBuf>, usize)` (the connected paths and how many offline
     ones were left out); `key_targets` stays as a thin wrapper for the callers that need no text.
     A helper `offline_message(skipped: usize, remaining: usize) -> Option<String>`: `None` when
     `skipped` is 0, `volume_not_connected_text()` when `remaining` is 0, else
     `offline_skipped_text(skipped)`. `remaining` is the number of connected targets left after
     `key_targets_split` and, where the command has it, the Missing filter
     (`filter_missing_targets`, which sets `self.message` itself: the offline message is set after
     it and replaces it; the Missing images are skipped as today). So one offline and one Missing
     image marked give "Volume not connected.". Other filters of a command are not counted:
     `move_picked`'s `target_folder` (near 11155) and `template_targets` (near 1595) leave
     `remaining` as it is. The offline test comes before any `symlink_metadata` call. The text is
     set when the command starts; any later status text of the same command replaces it, as every
     status text is replaced (`open_in`'s program-missing and too-long texts, near 12122 and
     12130; `open_wait`'s "waiting for writes", near 12150; a rating's error texts; a delete's own
     result; a capture batch's `capture_end`, near 12985; the template batch's result): accepted.
  3. **The commands that take `key_targets` (found with a search; the report lists each, with
     its callers):** the rating and label keys and `rate` (near 11065), `rotate` (11113),
     `move_picked` (11142), `delete_images` (11683), `open_in` (12103; the offline images are
     taken out before `resolve_paths`, so the program starts on the connected ones only and not at
     all with none) and `open_capture_window` (12439). Each uses the split and the helper: the
     connected targets are handled as today, in one batch; the message is set as the existing
     refusals set theirs (`self.message`, the status line), not a dialog. **Apply Template**
     (`Command::ApplyTemplate` near 12842 and `apply_template_file` near 12852, the two callers
     of `send_apply_template`, near 12862, which takes the targets as a slice): the targets are
     taken at send time, so the split is made in both callers, before the template file dialog
     opens (`pick_file()`, near 12854); with only offline images the status line says "Volume not
     connected." and no dialog opens; with a mixed batch the skipped text is set when the command
     starts and the template's own boxes follow as today. The batch's result text
     (`finish_template_batch`, near 12960) replaces it, as the other later texts do: no change to
     `ApplyTemplateWait` or `finish_template_batch`. For Apply Template `remaining` is counted at
     send time (the Missing filter runs later, in `apply_template_answer`, near 12919, and its
     text replaces the offline one: accepted, and no test of the Missing + offline pair here).
     **Adjust Capture Time:** `command_enabled(AdjustCaptureTime)` (near 12595) uses the split and
     is true when there is any target, connected or not, so the item is enabled for offline-only
     images and the refusal can be reached; `open_capture_window` returns early on zero connected
     targets (it has no empty check today): with only offline images it says "Volume not
     connected." and opens no window; with a mixed batch the window opens on the connected ones,
     its reference image is the current image if it is connected, else the first connected target
     (`capture_window.rs` is not changed), and the skipped text is set when it opens.
  4. **The commands that do not:** Show in File Explorer (`show_current_in_explorer` near 12290),
     Go to Folder (near 12697, `inspector_subject` near 416; the refusal text takes the place of
     T528's no-op) and the Metadata command (near 12738, 12585) and the thumbnail's Metadata…
     button (`thumb_button_click` near 4872; the M key reaches the same function): each refuses an
     offline current image with `volume_not_connected_text()` and starts nothing. The Metadata
     item stays enabled for an offline image: `metadata_subject` (near 323) takes the first
     **connected** marked image when two or more are marked and the current one is unmarked, and
     else the current image even when it is offline (so, with every marked image offline, it
     returns the current one and the refusal is reachable); the refusal is in
     `open_metadata_window_on` (near 8160). `marked_subjects` (near 341) leaves offline images out
     of the marked set (so "Apply to All Marked" never writes one), and `window_neighbour` (near
     8205, its closure near 8218, also called per frame near 8526–8527 for the Previous/Next
     buttons' enabled state) skips them. `follow_catalog_metadata_window` (near 4752–4765), which
     runs after a catalog refresh with the window open and does not go through
     `open_metadata_window_on`, **closes the window** when its image is now offline (no text:
     the window's own write has already finished or been refused) and does not move it onto an
     offline image. Every offline lookup uses `search.is_offline(path)` on the tab's own path:
     offline paths are absolute, so no `matching_file` or cwd resolution is needed (the report
     says so for each of the callers 4757, 4759, 8149, 8166, 12587).
  5. **Not here:** the loupe's own commands (Compare, Hold, Preview, Show Export, Show Crop) are
     T527 and T528. Checked and left as they are, with the reason in the report: Remove from Catalog (the
     Missing tab only), the right-click menu (it only collects commands), Delete Rejected (T525).
     Not found in the code: Copy path, an Export command, drag and drop of images, Update Catalog
     on one image. If the search finds another command that acts on a tab's files, stop and ask.
- **Existing tests:** T525's tests of a rating key and `key_targets` stay valid; they now also see
  a status text. A test that expects `Command::AdjustCaptureTime` to be disabled with only
  offline targets (if one exists) changes, and is named in the report.
- **Tests to add** (each through the key, the menu item or the button, not the inner function,
  `reviewing.md` §6 point 4; a rating, label, X, rotate, Delete, Move to Picked, Open in, Apply
  Template and Adjust Capture Time case each):
  - a mixed batch (two connected, one offline): the two are handled in one batch (for Delete the
    `DeleteStep::Preparing` holds the two, for Move to Picked `queue_moves` gets the two, for Open
    in the program is started with the two) and the status line says "1 image skipped: its disk
    is not connected."; with only offline images: nothing is written, moved or started, and the
    status says "Volume not connected.";
  - Apply Template with only offline images opens no file dialog (the test supplies the template
    file as the existing template tests do); Adjust Capture Time with only offline images is
    enabled, opens no window and says the text; with a mixed batch the window's reference image is
    the connected one;
  - a rating key with one offline image and one connected image that is Missing marked:
    "Volume not connected."; with one offline, one Missing and a fourth, ordinary connected image
    marked: "1 image skipped: its disk is not connected." (the Missing one is skipped as today);
  - `open_in` with a program that is missing: the program-missing text replaces the offline one
    (a second replacing text: the rating's write-error text);
  - rotate through the key (Ctrl+Left/Right) and through the thumbnail's rotate button;
  - Move to Picked with "Move Rejected and Picked Images to Subfolders" switched on in the test;
  - Adjust Capture Time: the Image menu item is enabled with only offline images and gives the
    refusal; the mixed batch's reference image is the connected current image, and the first
    connected target when the current one is offline;
  - Show in File Explorer, Go to Folder, the Metadata command (the M key, the menu item and the
    Metadata... button) on an offline current image: "Volume not connected." and nothing started;
    the Metadata item is enabled, also with every marked image offline and the current one
    unmarked; the metadata window's marked set holds no offline image, and Apply to All Marked
    and Previous/Next skip them; a metadata window open on a connected image whose catalog
    refresh makes it offline is closed;
  - the same keys on a connected image are unchanged (no text);
  - the status text set by a key (`rate`, `delete_images` and the others) is still the status
    line after the frame in which it was set (`self.message` is not reset at the frame's start);
  - the switch: `LIST_OFFLINE_IMAGES` is `true` and `run_query` (the program's own path through
    `run_request`) lists offline images for every kind but `Missing` and `Unreadable`.
- **Switching it on (last step, `catalog_query.rs`, one line: a file the task adds to its list).**
  `LIST_OFFLINE_IMAGES` (T525) becomes `true`, after every test above passes with it still
  `false` through `run_query_with(.., true)`. The report lists the **hand-check points for the
  owner** of K6d: a disk not connected shows its images with the Offline mark and their stored
  thumbnails in All Photos, a month, a folder, Search and the whole-disk folder (the 10,000
  newest, "Showing N of M"); the loupe, the compare view and the inspector on such an image; each
  command of the list above on a mixed batch and on an offline-only one; the disk connected again
  and the tab refreshed.
- **Accepted, for `known-limits.md` at Done:** a Conflict image's refusals say "Volume not
  connected." (K-Q110's "not unique" is in the loupe and inspector only); offline and connected
  images count together under the 10,000 cap (K-Q94, K-Q97).
- **Not in this task:** Locate Folder and This Volume Moved (chains 2 and 3), greying menu items.
- **Rules:** `AGENTS.md` §3; `README.md` rules 11–13.
- **Done when:** `.\tools\check.ps1` is all OK and `git diff --stat` shows only the files above.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-11 | Blocked | Added (K-Q90, K-Q108); waits for T528, its cold read and the chain review. Made from the cold read of the first T526 (who calls `filter_missing_targets`, the commands that do not use `key_targets`, the mixed Missing + offline message) |
| 2026-12-11 | Blocked | Cold read (fresh agent): not doable as first written. Fixed: 7903 was a context menu, the button is `thumb_button_click` (near 4872); 12842 and 12853 are Apply Template, not capture time (capture time is `open_capture_window` and `command_enabled` near 12596, which now counts offline targets so the refusal can be reached); Apply Template is split at send time, before the file dialog, with a new `ApplyTemplateWait` field; `remaining` is counted after every filter; the offline message is set after `filter_missing_targets`'; later texts of the same command replace it (accepted); the Metadata item stays enabled and the refusal is in `open_metadata_window_on`; `metadata_subject`, `marked_subjects` and `window_neighbour` skip offline images; the "already open window" clause removed (the window is modal); tests for each command through the UI added |
| 2026-12-11 | Blocked | Cold read of the rewritten text (fresh agent): not doable as written. Settled: `remaining` is counted after the split and the Missing filter only (not `target_folder` or `template_targets`); Apply Template splits in both callers before the file dialog, counts at send time and its batch result replaces the offline text (no change to `ApplyTemplateWait`; no Missing + offline test for it); Adjust Capture Time's reference is the current image if connected, else the first connected target, and `open_capture_window` returns early on zero connected targets; `metadata_subject` falls back to the current image so the Metadata item stays enabled; `follow_catalog_metadata_window` closes a window whose image became offline; the lookup is `is_offline` on the tab's own path; every later status text replaces the offline one; tests added for rotate by key and button, Move to Picked with its setting on, the metadata paths and the unambiguous Missing case
| 2026-12-11 | Blocked | Chain review (fresh agent): `catalog_query.rs` added (the switch, T525, is turned on as the last step); the hand-check points of K6d listed; `self.message` is not reset the same frame (test); the Conflict refusal text and the shared cap are accepted and go to `known-limits.md` at Done; the K-Q111 re-query leftover is T525's
| 2026-12-12 | Open | T528 is Done; the cold reads and the chain review are noted above. The line numbers in `main.rs` have moved since they were written: find the functions by name. Set Open |
| 2026-12-12 | Ready for review | Done as written; `LIST_OFFLINE_IMAGES` is `true`, set after the whole workspace's tests passed with it `false`. 15 new tests. Existing tests changed: T528's Go to Folder test expects the refusal text instead of no text; three tests in `catalog_query.rs` that cover the connected-only listing ask for it with `run_query_with(.., false)`, their assertions unchanged. `key_targets` has no caller left outside the tests and is `#[cfg(test)]`. For the owner: Open in's "N images opened in …" replaces the skipped text about one frame later. Not tested: Choose File… on a mixed batch (native dialog). `.\tools\check.ps1`: all seven OK, 4119 passed, 0 failed, 140 ignored, no clippy warnings. Mode: ordinary; PW_TESTDATA: set; Tested state: HEAD 9a93cc6245b85f3066e6083d42adb29b1591f511, files b89835a968550af1a26b1d51996f033c10d008b338252d5be13e506c66a45a1f, unchanged during the run |
| 2026-12-12 | Done | Review (reviewer): the diff follows points 1–5 and the switch; only the named files changed. Every command that took `key_targets` now takes the split, and the offline text is set after the Missing one. The changed existing tests are the ones the row above names, each because of the switch or the new refusal. `.\tools\check.ps1` run by the reviewer: all seven steps OK, 4119 passed, 0 failed, 140 ignored, no clippy warnings, `Mode: ordinary`, `PW_TESTDATA: set`, `Tested state: unchanged during the run` (HEAD 9a93cc6, files b89835a9…, the same as the row above). No extra code review (one crate, four code files). Leftovers in `known-limits.md`, catalog area: the refusal text for a disk that is not unique, the shared 10,000 cap, and Open in's own text replacing the skipped count. Choose File… on a mixed batch is not tested (a native dialog): a hand-check point. `CHANGELOG.md`: offline images. **Hand check of K6d chain 1 (owner):** (1) a catalog disk taken out: its images show the Offline mark and their thumbnails in All Photos, a month, a folder, the whole disk and a search, with "Showing N of M" above 10,000; (2) the preview, the compare view and the inspector on such an image; (3) a rating, a label, X, rotate, Delete, Move to Picked, Open in, Apply Template (also Choose File…) and Adjust Capture Time on a mixed batch and on offline images only; (4) Show in File Explorer, Go to Folder and Metadata… on an offline image; (5) the disk connected again and F5: the images are ordinary again |
| 2026-12-12 | Done | **Hand check of K6d chain 1** (owner, 2026-12-12): gone through and approved, points (1)–(5). No fault reported |
