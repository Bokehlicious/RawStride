# T436. Show the editor crop — Done

- **Why:** W10b of ADR 0027 §3.10 and §4.9 (W10-Q2–Q7 and Q9–Q10). Assess the saved
  crop while looking at the whole image. Waits for T435.
- **Crate:** `rawstride`. **Files:** `crates/rawstride/src/main.rs`, `metadata.rs`,
  `focus_point.rs`, `lib.rs`, `keymap.rs`, `shell.rs`, `shell_text.rs`, `settings.rs`
  and `preview_text.rs` (all under the same `src/`); `docs/glossary.md`, this task's
  status and log, and `docs/test-inventory.md` where README rule 12 applies.
- **Model:** Opus — the shell coordinates a bounded asynchronous read and its visible lifetime.
- **What:**
  1. Add `Command::ShowCrop`, `KeyAction::ShowCrop` and `PreviewKey::ShowCrop` alongside
     the focus point actions in `shell.rs`, `keymap.rs` and `lib.rs`. Use the default
     Shift+C, the View menu item “Show Crop” and the Loupe action scope, including
     dispatch in compare. Wire both key and menu to the same toggle in `main.rs`,
     with the View menu check mark.
     Offer **View ▸ Show Crop** in the image's right-click menu in the preview and on both
     sides of the compare. Reuse the same command, check mark and current shortcut, including
     when no key is assigned. Keep the menu bar and the contact sheet's right-click menu as
     before (owner, 2026-12-04, ADR 0027 W10-Q4 clarification and ADR 0019 §2.9).
     Use `command_text` in `shell_text.rs` for the label. Save the boolean as
     `show_crop` in shell settings, default off for existing settings files.
  2. Add `EditorCrops` and `CropAnswer` in `focus_point.rs` alongside the existing
     preview mark logic. Use the same inspector wait (200 ms) and poll interval.
     Submit only while Show Crop is on and the preview or compare shows the path.
     Track at most the two unique shown paths, using `Frame::path` for the current
     side and the held frame's path for the held side, never the source of a kept
     transition image or an unseen neighbour. A still-shown path keeps its wait,
     pending request or answer when the other side changes or when both sides
     show the same path. A path that leaves before the delay queues nothing.
  3. Wire T435's `MetadataWorker::read_editor_crop` through `MetadataSubmit` and
     replace the placeholder `EditorCropRead` arm in `MetadataCache::apply`.
     Handle success, absence and error by request id and the path originally
     submitted. Keep all three results while that path stays shown. Invalidate
     when the path leaves both sides, the preview closes, Show Crop is turned off,
     or F5 reloads the view. Start a new wait when the path becomes eligible
     again. Discard invalidated answers even if the same path is shown again.
     Count invalidated requests against the two in-flight slots until they reply
     or the worker disconnects, and keep polling while replies are outstanding.
     Retry a full queue on the normal poll interval. If the worker stops, clear
     its pending slots, fail unanswered shown paths (including any still waiting),
     and fail newly shown paths without submitting or repeatedly requesting a
     repaint. Preserve known answers through worker stoppage until they would
     otherwise be invalidated. Do not retry for a sidecar change while the image
     remains shown. In `main.rs`, update the path set after the compare frames
     are prepared. Track the selected frame identities through render transitions
     so a mode switch on the same path cannot cause a reread. Clear the session
     when leaving the preview or switching the feature off. In
     `reload_active_tab` after a successful F5 reload, invalidate the current
     and held crop sessions before the next draw.
  4. In `focus_point.rs`, reuse the affine `image_uv` mapping from `focus_shape`
     for `crop_shape`, preserving the existing focus point behaviour. Compute the
     four corners before Exif orientation. In the nonzero-angle case use the
     current frame's unturned image dimensions (`Frame::size`, as for the focus
     point). For width `w`, height `h`, and the signed forward angle `a`, the
     rotated bounding box is `w*|cos a| + h*|sin a|` by
     `w*|sin a| + h*|cos a|`. Convert the fractions to positions about that box's
     centre, apply the inverse rotation in x-right, y-down coordinates, then
     divide by the original width and height after shifting back to the original
     top-left origin. Keep the four corners in order. A corner outside the
     source image after the inverse rotation is valid and is clipped at drawing
     time (owner, 2026-12-04). The reader already rejects rectangles going past
     their coordinate box. Treat unusable geometry as a failed crop when a
     current image is drawable. RAW frames use the sensor grid and JPEG frames
     use the JPEG grid. The portrait sample's embedded JPEG is landscape like
     the sensor grid. Check the placement of embedded previews by hand.
  5. In `draw_image_area`, draw the quadrilateral for that side with a white
     two-screen-pixel stroke (`2 / ppp`). Clip the stroke and dimming to
     `rect.intersect(dest)` using the same displayed destination as the focus
     point. Draw only the original frame segments within that clip. Fill the
     part of the displayed image outside the quadrilateral with about 50%
     black, once per pixel. One way is to partition the visible image rect at
     each oriented edge, paint its outside piece and carry the inside piece
     to the next edge, accounting for handedness after a mirrored orientation.
     Draw the dimming before the focus point and keep the other marks usable.
     Show it in preview and independently on each compare side in RAW or JPEG
     mode when the current image has usable draw geometry. Skip the overlay
     during a transition that still shows a previous image and in the contact
     sheet. No change to rendering or to the files.
  6. Put `crop_none_text` (“No crop saved for this image”) and `crop_failed_text`
     (“The crop could not be read”) in `preview_text.rs` and re-export them in
     `lib.rs`. Use the image area's existing `paint_bottom_line` placement,
     stacking with the focus point, rating, adjustment marks and pick line.
     Pending or unknown crops have no line. Suppress both lines in the contact
     sheet and while a transition still draws the previous image. Document the
     terms and actions in `docs/glossary.md`.
- **Tests to add:**
  - Timing and eligibility: 199 ms queues nothing, 200 ms queues once, leaving
    before the delay queues nothing, reordering or deduplicating the two
    compare sides preserves a continuously visible path. Check no repeated
    submits for either side while displayed, including absence and failure.
  - A full queue is retried, a disconnect fails pending, waiting and newly shown
    unanswered paths and leaves no poll loop, and at most two reads stay
    outstanding across rapid changes. Leaving and returning, toggling off/on
    and F5 invalidate earlier answers; an old event before or after a new answer cannot replace
    it. Exercise the submit and event wiring with `FakeSubmit`.
  - Geometry: straight crop at fit and with zoom/borders; orientation 8 and
    a mirrored orientation; a known nonzero negative angle on a nonsquare
    image (independently calculated expected points); a frame corner crossing
    the image boundary stays drawable, with neither a false stroke along the
    image edge nor double shading. Cover unusable geometry and keep existing
    focus point tests.
  - Default, settings round trip and old settings; default Shift+C dispatch in
    preview and compare, action scope and View menu registration/check state;
    the two exact status texts.
  - Verify that the preview and both compare sides offer an enabled, checkable Show Crop
    command through the image's right-click View submenu, including when a saved shortcut
    takes Shift+C. Verify that the contact sheet's right-click menu omits it.
  - Run the F5 regression through the shell's draw path with drawable test images. Verify
    that both compared paths are submitted again and receive their updated crop answers.
- **Owner's hand check after T436 is Done, before W10 is done:** On copies of
  the ADR 0027 §4.9 files, compare at fit and zoom against the supplied exports, including orientation
  8 and the straightened crop with the clipped corner. Test preview and both
  compare sides in RAW and JPEG mode, toggle persistence and other marks on
  together, no contact sheet mark, and the missing and malformed messages.
  Try a sidecar with a virtual copy that has a different crop. Verify that the
  original is the first matching item in the real file and that its crop is
  drawn. Report a different order if observed. Hold image A in compare and
  step the current side to B while it still draws A's old pixels. Only the held
  side keeps A's crop, and the current side shows B's crop or its status when B
  draws. With a malformed sidecar on one side, the crop on the other stays
  visible. Change a crop while shown and verify that leaving and returning or
  F5 reads the new crop.
  Use the owner's external `latency.ps1` on a release build, with Show Crop off
  and on under matching conditions, and record the conditions and results
  according to `docs/TESTING.md` §4.6.
- **Not in this task:** W8 camera crops (they will share the key and drawing,
  with the editor crop winning), other crop formats, and changes to
  `latency.ps1` or to the render pipeline.
- **Rules:** Follow `AGENTS.md`, `CLAUDE.md`, `docs/TESTING.md` and `docs/tasks/README.md`.
  No new dependencies. For Codex, leave `docs/test-inventory.md` to the reviewer
  (the owner's Codex exception to rule 12) and do not commit, add, stash, reset,
  checkout or create branches. On Windows
  run the first and any subsequent `check.ps1` outside the sandbox with
  `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` in that PowerShell process. Record
  this and the check's reported state in the log.
- **Done when:** `.\tools\check.ps1` is all OK, clippy has no code warnings, and
  the changes are limited to the named files. The hand check and latency
  measurement are recorded separately before the step is marked done.

## Log

| Date | Status | Note |
|---|---|---|
| 2026-12-04 | Blocked | Drafted. Waits for T435, the cold read and the chain review. The owner decided to clip the angled frame at the image edge (ADR 0027 §4.9). |
| 2026-12-04 | Blocked | Cold read: clarified worker stoppage for waiting and new paths, stale-image status lines, compare key dispatch and the hand-check order. Clarified the Codex inventory exception. No additional code files identified. |
| 2026-12-04 | Open | T435 is Done. Opened after this task's cold read and the chain review recorded in T435. |
| 2026-12-04 | Ready for review | Added Show Crop (Shift+C), its saved setting, bounded reads for both shown paths, and the clipped frame, shading and status texts. Added tests for reads, invalidation, geometry, painting, keys, menu and settings. Ran `check.ps1` outside the Windows sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` on every run. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end, `Tested state: HEAD 95fbc4f7d025e3e5f56dc22e5f0fc39a02568ab1` and `Tested state: files 07a7311774f2244196a9a6127b55660423eb7e7d23c5487504d2913c5b4656cd`. `Tested state: unchanged during the run`. `cargo fmt --all --check: OK`, `personal data: OK`, `cargo audit: OK`, `cargo test --workspace: OK`, `cargo clippy --workspace --all-targets: OK`. Clippy emitted no code warnings. The owner's hand check and latency measurement remain for W10. |
| 2026-12-04 | Ready for review | Review follow-up: preserved valid saved shortcuts when the new Shift+C default is taken and added a load and save regression test. Exercised Shift+C in an active compare and F5 through the shell's folder reload, verifying both sides read the changed sidecars. Ran `check.ps1` outside the Windows sandbox with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C` on every run. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end, `Tested state: HEAD 95fbc4f7d025e3e5f56dc22e5f0fc39a02568ab1` and `Tested state: files 5714566c7974d4c747f49a029811c9c84eb245a3783ecd4e6916b9d0fa832baa`. `Tested state: unchanged during the run`. `cargo fmt --all --check: OK`, `personal data: OK`, `cargo audit: OK`, `cargo test --workspace: OK`, `cargo clippy --workspace --all-targets: OK`. Clippy emitted no code warnings. |
| 2026-12-04 | Ready for review | Re-review: saved shortcuts keep Shift+C and the compare keyboard and F5 tests pass. The ordinary reviewer run used the same tested HEAD and files fingerprint as the follow-up run. All five checks passed, with 3,485 tests passed, 123 ignored and no Clippy code warnings. Independent review: Show Crop has no enabled menu entry. The menu bar is visible only in the contact sheet, where the command is disabled, and the preview's right-click menu omits it. The F5 test checks shell invalidation, then submits the two paths directly to the cache, so it leaves production scheduling for the held side uncovered. Menu placement awaits the owner's decision before the task goes back for a fix. |
| 2026-12-04 | Open | Sent back after independent review. The owner approved View ▸ Show Crop in the image's right-click menu in the preview and compare. Recorded in ADR 0027 §4.9 and ADR 0019 §2.9. Added regression requirements for menu access without a shortcut and for draw-driven scheduling after F5. |
| 2026-12-04 | Ready for review | Took over from the previous agent, whose uncommitted fix adds View ▸ Show Crop to the image's right-click menu in the preview and compare, a test of it with Shift+C taken by a saved shortcut, and an F5 test that schedules both reads through the draw path. Added the T436 tests to `docs/test-inventory.md` (Claude session, so README rule 12 applies). Ran `check.ps1` with process-local `LC_ALL`, `LC_CTYPE` and `LANG` set to `C`. `Mode: ordinary`. `PW_TESTDATA: set`. At start and end, `Tested state: HEAD 95fbc4f7d025e3e5f56dc22e5f0fc39a02568ab1` and `Tested state: files 90087eaa62edb21e422042917a6871cd317a04fc634e50a75333c02c141a12bd`. `Tested state: unchanged during the run`. `cargo fmt --all --check: OK`, `personal data: OK`, `cargo audit: OK`, `cargo test --workspace: OK` (3486 passed, 123 ignored), `cargo clippy --workspace --all-targets: OK`. No Clippy code warnings. The owner's hand check and latency measurement remain for W10. |
| 2026-12-04 | Done | Reviewed again after the menu fix: View ▸ Show Crop is in the image's right-click menu in the preview and compare, and the F5 test schedules both reads through the draw path. The move of the program's start into `prepare_loupe` (for that test) changes no behaviour. Reviewer's ordinary `check.ps1`: all five OK, 3486 passed, 123 ignored, no Clippy code warnings, tested files `90087eaa…`, unchanged during the run. The independent review is the one in the row above that sent the task back. The owner's hand check and latency measurement follow (plans row 10c), also noting what an export shows with Show Export on. |
| 2026-12-04 | Done | **The owner's hand check: approved.** All points passed; point 4's malformed sidecar on a copy made by the reviewer. With Show Export on, the export's own answer is shown, accepted. `latency.ps1` (run by the reviewer, release build at 2c3d8b4, Windows 11, 1920×1200, copies of the 14 `s6/a1` ARW files each with a synthetic `.dop`, from `TN005960.ARW`, RIGHT 13 × 2500 ms, one series each time, restart per series): median of the first change off 6.1 and 5.6 ms, on 5.9 and 5.7 ms, every step seen. With Show Crop on the frame appears about 306 ms after the step. A later change at about 480–620 ms in some steps is there with Show Crop off too (control series with `-Quiet 900`). Logs: `pm-study/results/run-log-t436.txt`. The owner asked for a sign of a crop in the contact sheet: `backlog.md`. |
